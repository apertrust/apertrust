# 0016. Geometry for operations that move pixels

## Context

Four operations change an image's geometry, all after demosaic: lens correction (camera RGB 13), rotate and perspective (15), orientation (16) and crop (24.5). How does an operation declare its geometry?

- How are buffers sized and tiles reached through it?
- Where does it run against the viewport's downscale?
- How does a drag keep to the frame?
- How does it interpolate identically on every GPU?
- How are points mapped for pickers, the crop frame and layers' masks?

darktable answers each with `modify_roi_out`, `modify_roi_in`, `distort_transform`, `distort_backtransform` and `distort_mask`.

## Decision

**An operation that moves pixels returns a `Geometry`** from `Operation::geometry(params, image)`: darktable's region and point maps as pure CPU functions in f32, each a port of its module's, so sizes match darktable's.

- `extent`: the output from the input at full resolution (`modify_roi_out` at scale 1).
- `input_region`: the input region an output region needs at the pipe's scale, the interpolator's margin included (`modify_roi_in`).
- `forward` and `backward` point maps. The kernel evaluates the same map per pixel; a test holds the two together on a grid.

**The planner** finds every stage's extent forward through each geometry, as `dt_dev_pixelpipe_get_dimensions` does, sets the pipe's scale from the output extent, and works regions backward through every pass and geometry to the viewport's downscale or an export tile's copy. Buffers are sized to regions. `ImageDesc` carries its stage's extent and origin, and the pass header's origin and full size are the instance's own, so vignette after a crop sees the cropped image, as darktable's does. A geometry that is a translation of its input region (crop, any geometry at its identity) runs no pass.

**An export at a size resamples around a geometry of whole pixels** (`Geometry::whole_pixels`, orientation's turns and mirrors) in the stage its place gives, as darktable's does:

- Without high quality, after demosaic: in the photo's own stage. Its sides are the output's taken back through the turns after it, and each stage's size at the export's scale is the output's taken back exactly.
- With high quality: at finalscale's place in the turned image.

**Through a geometry that interpolates or crops** (built with rotate and perspective), the export follows darktable's `dt_imageio_export_with_flags`, which takes the processed size through every `modify_roi_out` and each `modify_roi_in` back at `roi->scale`. The output's size is `apertrust-export`'s `size` of the output extent after every geometry, darktable's double floor.

Without high quality and below 1:

- the resample after demosaic works on the stage the geometry's input is in, at that stage's `Extent::scaled`;
- the geometry's region at the scale comes back through `input_region` from its output region at the scale;
- its bounds are those at that scale;
- each stage after it is its extent at the scale, the output's as `size` floors it taken back through the turns after the geometry, the walk the viewport takes after its downscale.

With high quality, or above 1, every geometry runs at full resolution before finalscale's place, its bounds what the untiled resample reads. Tiles go back through the resample and the geometry. Where darktable's `buf × scale` truncations make a stage a pixel off `Extent::scaled`, the planner's rounding is kept, a deliberate difference measured against darktable-cli in the port's spec, as orientation's.

**In the viewport, geometry runs after the downscale**, at the pipe's scale, as darktable processes its distortion modules at `roi.scale`. A geometry drag re-plans at each step and restarts from demosaic's full-resolution cache point; it holds the viewport's scale (below). While an Adjust photo mode whose view is `uncropped` is on, Rotate and Perspective's Freehand rotation and Crop's frame, the viewport shows the uncropped image, as darktable's does while the module has focus ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).

**A geometry drag holds the viewport's scale and pads its first region** (#1135). The fitted scale follows the output extent, which a geometry drag moves at every step, and the downscale's key holds the scale and the first region it writes, so without a hold the downscale reruns at every step. Spike G1 measured a rotation drag from 0.5° to 3° in 20 steps on the Sony 7R V's 61 MP raw in a fitted viewport of 2400×1600. The scale goes from 0.249 to 0.234 uncropped and from 0.268 to 0.261 with the margins cropped. On the M4 (Metal) a step takes 19.4 to 19.5 ms at the median, the downscale 10.5 ms of it. Cropped, a step takes 27.7 to 28.1 ms, where the downscale's image grows at every step and so rebuilds the pipeline. The release, which keeps the downscale, takes 8.5 to 8.9 ms. On WARP a step takes 1,812 ms, on lavapipe 4,275 ms. Every one misses the 16.7 ms frame.

- **When:** the live viewport during a gesture, at Fit and at any zoom.
  - At Fit the fitted pipeline holds its scale and pads its first region.
  - Zoomed, the detail's scale is the zoom's, which a geometry drag never changes. So the detail only pads its first region, its `region` copy at 100% and above or its box downscale between Fit and 100%. It renders the visible rectangle alone, without [0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)'s margin, which the release grows back, and stays as sharp as a fresh render.
  - Below 100%, where the rounding of its stages' sizes from the moving extent would move their scale a little at each step, the held detail's stages are at the zoom's scale itself.
  - The fitted pipeline beside it, which the overview, the scopes and the pickers read, holds its scale as at Fit.
  - The hold starts at the first step whose plan would change a pipeline's scale or its first region, so a drag that changes neither keeps today's plans.
- **The held scale:** the scale on screen as the hold starts, kept while the fitted scale stays within 0.8 to 1.1 of it. Outside that band the hold restarts at the current fitted scale, one downscale. A held frame carries its scale in `Frame::place` (`FramePlace`) and is drawn resampled to the fitted size; the release (`done: true`) renders sharp at the fitted scale.
- **The padded region:** the first region grows by a sixteenth of the stage's longer side at the held scale, or zoomed at the detail's, about 150 pixels at 2400. Each edge is snapped outward to the 64-pixel grid (`GRID`, [0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)) and clipped to the stage.
- **Reuse through the existing keys:** the downscale is kept while every pixel the first geometry reads, its interpolator's taps included, lies inside the padded region. When that footprint escapes it, the region is centred on it again at the same size: one downscale, no rebuild.
- **Headroom:** the buffers the geometry and the operations after it write are a quarter larger on each side, so a drag that grows its images, the cropped drag and a drag back towards 0°, stops rebuilding the pipeline. Their scratch buffers grow with the pixels too, so a whole-image result that grows with the image is taken in place as well. About 100 MB more at 2400×1600, and about 180 MB more with the colour equalizer on, counted in the memory budget.
- **Fallback** to today's plan, the fitted scale and the tight region, where the held plan would pass the memory budget and today's plan would not, or would pass a binding, or would tile a viewport that is not tiled. A viewport whose plan passes the budget tiles ([0014](0014-row-strips-for-images-over-one-binding.md)), but a tiled plan may pass it still, where the raw stage at full resolution fills the budget alone; a hold beside it is taken.
- **The hold ends** with the gesture, its cancel, any other command, a resize, another photo or a render that fails. A `View` of the view the session holds, which a client sends again as the drag moves the photo's extent, moves nothing and ends nothing. Exports, stills and thumbnails never hold.
- **Scopes and pickers** read the held frame, which is of the current edit; the frame at the release replaces it.
- **Measured on the M4,** spike G1's drag:
  - At Fit a held step takes 8.4 to 12.5 ms at the median, within the 16.7 ms frame but for the cropped drag's last step, which rebuilds, 16.9 ms, where every step took 18.3 to 25.1 ms.
  - The hold's first step and the release each rerun the downscale, 19 to 34 ms.
  - Zoomed a held step took 28 to 31 ms, where it took 42 to 52, both pipelines rendering in each step. With the detail first, below, it took 20.5 to 23.0 ms to the detail's frame.
- **Zoomed, the detail first** ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)): a held step's fitted plan writes an image of another size at each step, in a display pair of its own. Its detail's frame still goes out first, the fitted frame following once no command waits or after 100 ms.
  - On the Radeon 780M the detail's frame takes 26.0 to 26.6 ms from the command at 100% and 50% with the margin, 18.4 to 19.2 ms of it on the GPU. Both pipelines took 37.1 to 39.3 ms. The fitted frame follows at 39.5 to 41.5 ms.
  - On the RTX 5060 the detail's frame takes 7.8 to 8.5 ms, where both pipelines took 9.9 to 11.4. The fitted frame follows at 11.5 to 12.7.
  - On the M4 it takes 20.5 to 23.0 ms, 14.8 to 15.9 ms of it on the GPU, where both pipelines took 30.8 to 35.7. The fitted frame follows at 32.3 to 37.0.
  - Without the margin the 780M's detail frame takes 20.0 to 20.8 ms, 13.0 to 13.6 ms of it on the GPU, and the fitted frame follows at 33.4 to 35.9. The 5060's takes 6.3 to 6.8 ms, with the fitted frame at 10.1 to 10.8. The M4's takes 14.8 to 16.1 ms, 9.8 to 10.1 ms of it on the GPU.
  - The hold's first step is about 30 ms sooner on the 780M. The release, its region grown back, is 8 to 13 ms later in most cases.
  - The 780M stays 3 to 4 ms past the 16.7 ms frame. The M4 meets it at the median without the margin; with the margin it stays 4 to 6 ms past.

A lower scale for a slow drag ([0132](0132-a-lower-scale-while-a-slow-slider-drag-lasts.md), [0112](0112-the-live-render-in-bounded-submissions.md)'s B) lowers this same held scale during a geometry drag, never a second one. The hold is handed the lowered plan as the fitted one, and holds its scale within the band. While the scale is lowered, the scopes read the held frame and a tool's picker measures nothing (decision 132).

**No strips:** a warp's input rows vary per strip, and a quarter turn reads every input row. The export's tiles, regions of the output image, reach their inputs back through the geometry, halving until every region fits, bit-identical to untiled ([0013](0013-tiled-exports-equal-to-untiled-ones.md)).

**Interpolation in the kernel, never hardware filtering:** darktable's warp interpolators, bilinear, bicubic, lanczos2 and lanczos3, in a shared Slang module of `apertrust-color`, fp32 from storage buffers. The setting `processing.warp_interpolator` chooses one, bicubic by default, and every warp reads it from `ImageContext::warp_interpolator` ([0123](0123-the-warp-interpolator-a-setting.md)). Hardware filtering's weights differ between GPUs (Vulkan guarantees 4 bits of sub-texel precision, Direct3D 12 requires 8), it gives only bilinear, and WebGPU filters `rgba32float` only with `float32-filterable`.

**Bounds:** darktable's lens correction clamps each position to its input region and mirrors taps at its edges, and rotate and perspective mirrors there too, the region taken from the untiled output's requirement. The geometry interface gives each instance those bounds, the same in every tile and pipe, and a tile's region holds every tap clamped to them (built before the first warp's kernel; [0025](0025-lens-correction.md)):

- `ImageContext::output_region`: the instance's output region at the pipe's scale in its stage, darktable's `roi_out`, which a warp's positions start from;
- `ImageDesc::bounds`: on the input's description, the untiled input region of the same pipe and scale, the whole output's requirement or a later crop's window, which the kernel clamps and mirrors at; the image's own region where nothing tiles;
- `Geometry::tile_region(input, output, bounds)`: a tile's input region with the bounds in hand, every tap its pixels read once clamped to them, by default `input_region` of the tile clipped to the bounds, right for a map without interpolation.

**Points:** the engine composes each geometry's maps between the original image, any instance and the frame, as darktable's `dt_dev_distort_transform_plus`.

- A command answers point queries. Each frame carries the output extent, its region and scale.
- While an Adjust photo mode is on, the `PhotoMode` fact carries its marks: its tool's controls on the photo, mapped by the session from its operation's output through the geometries after it (Apertrust has no focused tool, [0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)). So they follow every geometry. The app is to draw them with no tool code, and its gestures come back the same way, mapped by the session to the operation.
- A picker's area is kept in the original image's coordinates and mapped to its operation's input by its four corners, sorted, the two lowest and the two highest averaged on each axis, as darktable's `dt_color_picker_box` does ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)).
- Layers' masks are kept in the original image's coordinates and mapped forward, a raster warped by the geometry's own kernel.

**Order of work**, smallest first: the engine's geometry with test-only operations (built); orientation, on by default from the EXIF orientation as darktable's flip is; crop, with no pass; rotate and perspective; lens correction. Each deferral goes to the first card that needs it:

- `prepare` told its output region: a geometry's with the bounds, every other operation's with the reach ([0013](0013-tiled-exports-equal-to-untiled-ones.md)).
- A whole-image pass before a geometry that keeps part of its stage (crop's window) covers only that window, `ImageContext::window`, where its operation says so (`Operation::whole_image_covers_window`). It is built for haze removal, which rotate and perspective's crop follows, and the tone equalizer, which crop's window follows, except for the zoomed view's detail, which is refused there and planned.

## Options considered

- Geometry as a closed list of transforms the engine evaluates: every tool's region rules rewritten in the engine.
- A coordinate map computed on the GPU: planning would read it back.
- Warps at full resolution before the downscale: a 61 MP warp on every drag.
- A geometry drag's padded region without the held scale: the scale changes at every step and the downscale's key holds it, so the region would never be reused.
- Reprojecting the last finished frame during a geometry drag in place of the hold: wrong for vignette, local filters and masks after the warp, and it leaves empty corners, so it cannot replace the exact frames. Built beside the hold, as an interim the exact frames replace ([0181](0181-a-geometry-drag-moves-the-last-frame-in-the-viewer.md)).
- A half-size copy of demosaic's image kept for drags: about 245 MB more for about 12 ms a step.
- Accepting the miss: every rotation drag misses the frame on the M4, by about 3 ms at the median uncropped and 11 ms cropped.
- Hardware bilinear sampling, or unfiltered textures unless measured faster with identical results on every backend.
- Strips with windows computed from the geometry: useless for a quarter turn.
- Maps computed in the app: two implementations of each tool's geometry.
- A warp at full resolution in every export at a size, resampled after it: a 61 MP warp for a small export, where darktable runs it at the export's scale.
- Exports at a size refused through a warp: the Export tool's default sizes would fail on every straightened photo.
- The bounds as an argument of `prepare` of its own, or `modify_roi_in` of the tile alone. The first changes every operation crate's signature. The second stops one tap short (sweep extremes 10.9 and 20.1 give a last column of 21 where bicubic's last tap is 22).

## Consequences

- `apertrust-plugin` holds `Geometry`, `Extent` and `ImageDesc`'s extent, origin and scaled extent ([0015](0015-whole-image-passes.md)), `ImageContext::output_region`, `ImageDesc::bounds` and `Geometry::tile_region` ([0025](0025-lens-correction.md)), and `ImageContext::window` and `Operation::whole_image_covers_window`, for whole-image passes before a geometry that keeps part of its stage.
- Plans without geometry, and their keys, are unchanged.
- The held scale is built in the session and the planner (`pipeline/hold.rs`, #1135). Its tests:
  - small rotation or perspective changes within the band and the padded region hit the downscale's cache with no buffer rebuilt, in both directions, cropped and uncropped;
  - misses at the band's and the region's edges;
  - a held frame bit-identical to a fresh render at the held scale, the release to a fresh fitted render;
  - the hold restarting outside the band;
  - the hold ending on a cancel, another command, a resize, another photo and a render that fails, but not on a `View` of the view held sent with each step (one that moves the view ends it);
  - zoomed, a held fitted plan that would tile beside the detail falling back, both holds within the one budget.
- The hold is measured before and after on the Radeon 780M and the M4, at Fit and zoomed, and in a tiled viewport on lavapipe, where a downscale's rerun reruns demosaic's tiles too (`docs/engine.md`, Drags).
- Decision [0132](0132-a-lower-scale-while-a-slow-slider-drag-lasts.md), decision 112's B, lowers the held scale during a geometry drag rather than holding one of its own.
