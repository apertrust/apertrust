# 0016. Geometry for operations that move pixels

## Context

Four operations change an image's geometry, all after demosaic: lens correction (camera RGB 13), rotate and perspective (15), orientation (16) and crop (24.5). How does an operation declare its geometry, how are buffers sized and tiles reached through it, where does it run against the viewport's downscale, how does it interpolate identically on every GPU, and how are points mapped for pickers, the crop frame and layers' masks? darktable answers each with `modify_roi_out`, `modify_roi_in`, `distort_transform`, `distort_backtransform` and `distort_mask`.

## Decision

**An operation that moves pixels returns a `Geometry`** from `Operation::geometry(params, image)`: darktable's region and point maps as pure CPU functions in f32, each a port of its module's, so sizes match darktable's.

- `extent`: the output from the input at full resolution (`modify_roi_out` at scale 1).
- `input_region`: the input region an output region needs at the pipe's scale, the interpolator's margin included (`modify_roi_in`).
- `forward` and `backward` point maps. The kernel evaluates the same map per pixel; a test holds the two together on a grid.

**The planner** finds every stage's extent forward through each geometry, as `dt_dev_pixelpipe_get_dimensions` does, sets the pipe's scale from the output extent, and works regions backward through every pass and geometry to the viewport's downscale or an export tile's copy. Buffers are sized to regions. `ImageDesc` carries its stage's extent and origin, and the pass header's origin and full size are the instance's own, so vignette after a crop sees the cropped image, as darktable's does. A geometry that is a translation of its input region (crop, any geometry at its identity) runs no pass. **An export at a size resamples around a geometry of whole pixels** (`Geometry::whole_pixels`, orientation's turns and mirrors) in the stage its place gives, as darktable's does: without high quality after demosaic in the photo's own stage, its sides the output's taken back through the turns after it, each stage's size at the export's scale the output's taken back exactly; with high quality at finalscale's place in the turned image. **Through a geometry that interpolates or crops** (built with rotate and perspective), as darktable's `dt_imageio_export_with_flags` takes the processed size through every `modify_roi_out` and each `modify_roi_in` back at `roi->scale`: the output's size is `apertrust-export`'s `size` of the output extent after every geometry, darktable's double floor. Without high quality and below 1, the resample after demosaic works on the stage the geometry's input is in, at that stage's `Extent::scaled`; the geometry's region at the scale comes back through `input_region` from its output region at the scale, its bounds are those at that scale, and each stage after it is its extent at the scale, the output's as `size` floors it taken back through the turns after the geometry, the walk the viewport takes after its downscale. With high quality, or above 1, every geometry runs at full resolution before finalscale's place, its bounds what the untiled resample reads. Tiles go back through the resample and the geometry. Where darktable's `buf × scale` truncations make a stage a pixel off `Extent::scaled`, the planner's rounding is kept, a deliberate difference measured against darktable-cli in the port's spec, as orientation's.

**In the viewport, geometry runs after the downscale**, at the pipe's scale, as darktable processes its distortion modules at `roi.scale`. A geometry drag re-plans and restarts from demosaic's full-resolution cache point. While an Adjust photo mode whose view is `uncropped` is on, Rotate and perspective's Straighten (planned with #524; the engine's side built) and Crop's frame once ported, the viewport shows the uncropped image, as darktable's does while the module has focus ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)). Spike G1 times a rotation drag on a 61 MP raw on the M4 and WARP.

**No strips:** a warp's input rows vary per strip, and a quarter turn reads every input row. The export's tiles, regions of the output image, reach their inputs back through the geometry, halving until every region fits, bit-identical to untiled ([0013](0013-tiled-exports-equal-to-untiled-ones.md)).

**Interpolation in the kernel, never hardware filtering:** darktable's warp interpolators, bilinear, bicubic, lanczos2 and lanczos3, in a shared Slang module of `apertrust-color`, fp32 from storage buffers, the one chosen by the setting `processing.warp_interpolator`, bicubic by default, which every warp reads from `ImageContext::warp_interpolator` ([0123](0123-the-warp-interpolator-a-setting.md)). Hardware filtering's weights differ between GPUs (Vulkan guarantees 4 bits of sub-texel precision, Direct3D 12 requires 8), it gives only bilinear, and WebGPU filters `rgba32float` only with `float32-filterable`.

**Bounds:** darktable's lens correction clamps each position to its input region and mirrors taps at its edges, and rotate and perspective mirrors there too, the region taken from the untiled output's requirement. The geometry interface gives each instance those bounds, the same in every tile and pipe, and a tile's region holds every tap clamped to them (built before the first warp's kernel; [0025](0025-lens-correction.md)):

- `ImageContext::output_region`: the instance's output region at the pipe's scale in its stage, darktable's `roi_out`, which a warp's positions start from;
- `ImageDesc::bounds`: on the input's description, the untiled input region of the same pipe and scale, the whole output's requirement or a later crop's window, which the kernel clamps and mirrors at; the image's own region where nothing tiles;
- `Geometry::tile_region(input, output, bounds)`: a tile's input region with the bounds in hand, every tap its pixels read once clamped to them, by default `input_region` of the tile clipped to the bounds, right for a map without interpolation.

**Points:** the engine composes each geometry's maps between the original image, any instance and the frame, as darktable's `dt_dev_distort_transform_plus`. A command answers point queries; each frame carries the output extent, its region and scale; while an Adjust photo mode is on, the `PhotoMode` fact carries its marks, its tool's controls on the photo mapped by the session from its operation's output through the geometries after it (planned, #524; Apertrust has no focused tool, [0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)), so they follow every geometry, lens correction's included, and the app draws them with no tool code; its gestures come back the same way, mapped by the session to the operation. A picker's area is kept in the original image's coordinates and mapped to its operation's input by its four corners, sorted, the two lowest and the two highest averaged on each axis, as darktable's `dt_color_picker_box` does ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)). Layers' masks are kept in the original image's coordinates and mapped forward, a raster warped by the geometry's own kernel.

**Order of work**, smallest first: the engine's geometry with test-only operations (built); orientation, on by default from the EXIF orientation as darktable's flip is; crop, with no pass; rotate and perspective; lens correction. Each deferral goes to the first card that needs it:

- `prepare` told its output region: a geometry's with the bounds, every other operation's with the reach ([0013](0013-tiled-exports-equal-to-untiled-ones.md)).
- A whole-image pass before a geometry that keeps part of its stage (crop's window) covers only that window, `ImageContext::window`, where its operation says so (`Operation::whole_image_covers_window`): built for haze removal, which rotate and perspective's crop follows, but for the zoomed view's detail, refused there, planned; the tone equalizer's is refused until crop's card.
- The downscale makes the whole developed image at the scale, and a copy cuts the region, until crop's card makes it write only the region.

## Options considered

- Geometry as a closed list of transforms the engine evaluates: every tool's region rules rewritten in the engine.
- A coordinate map computed on the GPU: planning would read it back.
- Warps at full resolution before the downscale: a 61 MP warp on every drag.
- Hardware bilinear sampling, or unfiltered textures unless measured faster with identical results on every backend.
- Strips with windows computed from the geometry: useless for a quarter turn.
- Maps computed in the app: two implementations of each tool's geometry.
- A warp at full resolution in every export at a size, resampled after it: a 61 MP warp for a small export, where darktable runs it at the export's scale.
- Exports at a size refused through a warp: the Export tool's default sizes would fail on every straightened photo.
- The bounds as an argument of `prepare` of its own, or `modify_roi_in` of the tile alone: the first changes every operation crate's signature, the second stops one tap short (sweep extremes 10.9 and 20.1 give a last column of 21 where bicubic's last tap is 22).

## Consequences

- `apertrust-plugin` holds `Geometry`, `Extent` and `ImageDesc`'s extent, origin and scaled extent ([0015](0015-whole-image-passes.md)), `ImageContext::output_region`, `ImageDesc::bounds` and `Geometry::tile_region` ([0025](0025-lens-correction.md)), and `ImageContext::window` and `Operation::whole_image_covers_window`, for whole-image passes before a geometry that keeps part of its stage.
- Plans without geometry, and their keys, are unchanged.
- Open: spike G1.
