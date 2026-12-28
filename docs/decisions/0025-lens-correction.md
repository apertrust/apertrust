# 0025. Lens correction

## Context

darktable corrects lenses from two sources: the corrections many raws embed (Sony, Fujifilm, DNG opcodes, Olympus and OM System, and Panasonic from 5.8.0), and lensfun's database. The port follows darktable 5.8.0, ahead of the rest of the project (0166). lensfun is a C library that needs GLib ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)). How does Apertrust correct lenses, and how close to darktable's result?

## Decision

**Both of darktable's sources, embedded corrections first.** The tool is darktable's lens correction, its method choosing the source ([0029](0029-a-tool-is-darktables-page.md)).

**Embedded corrections, as darktable reads and applies them:**

- **The reader** is Apertrust's own in `apertrust-raw`, over rawler's public parsers with no new dependency. Built: Fujifilm's, the FujiIFD and CropMode from its maker note; Sony's by `GenericTiffReader` (0x7032, 0x7035 and 0x7037 from the first SubIFD, else IFD0); and DNG's by the same parse (OpcodeList3 from the first SubIFD, else IFD0) and a port of 5.8.0's `dt_dng_opcode_process_opcode_list_3`, which validates every opcode's size; Olympus's by `orf::parse_makernote` inside `catch_unwind`, since it slices the maker note unchecked (0x150a and 0x150c of its ImageProcessing directory); and Panasonic's by `GenericTiffReader` (an RW2's IFD0 0x0119, else a TIFF's 0xf119, 0166). The camera's shading compensation is read beside them, for Lensfun's warning (0166): Panasonic's maker-note 0x008a and Olympus's CameraSettings 0x050c. A zero SRATIONAL denominator reads as 0, as Exiv2 reads it. The corpus test pins the values against Exiv2's dump. The values reach the operation through the image context ([0024](0024-the-cameras-data-in-the-image-context.md)).
- **The arithmetic** is darktable 5.8.0's, in two passes (0167): the manual vignette's gain and the vignetting's divisor per input pixel into scratch, then the warp, each in darktable's order and rounding. The derivative entry points, the warp pass's, read the scratch and recompute each tap's vignetting brightness and its tangent, so the four fine-tunes' derivatives are exact and no tangent image is held; the image scale is not differentiated.
- **The bounds** are darktable's: positions clamped to the input region of the untiled output's requirement and taps mirrored at its edges, the same in every tile and pipe, through the geometry interface rotate and perspective brings first: `ImageContext::output_region`, the instance's output region at the pipe's scale in its stage; `ImageDesc::bounds`, the untiled input region its kernel clamps and mirrors at; and `Geometry::tile_region(input, output, bounds)`, a tile's input region holding every tap clamped to the bounds, by default `input_region` of the tile clipped to them ([0016](0016-geometry-for-operations-that-move-pixels.md)).
- **The interpolator** is the warp interpolator setting's, read from `ImageContext::warp_interpolator` as every warp reads it ([0123](0123-the-warp-interpolator-a-setting.md)). Built: bicubic, the setting's default; a correction under any other setting is refused as not ported until they join (planned).
- **Fujifilm's vignetting table** is ported literally, 16 entries with zeros past `ncin` and the divisor's floor at 1e-4; a test holds that no corpus raw reaches past its last knot.
- **Only manual vignette** comes with the manual vignette, its gain then a copy, with no geometry. Both are built in the operation.
- **Corrections done:** the operation crate offers a pure port of `_check_corrections_md`; the session computes it when the tool's values or the photo change and reports it with the tool's state.
- **The tool is switched** ([0032](0032-tools-off-until-first-touched.md)): off on a new photo, as darktable's lens correction is, and on with darktable's `reload_defaults` values, every correction, at its first change.
- **Golden cases** take raws from darktable's tests and from the raw.pixls.us corpus, so all five types are compared with darktable, rendered by 5.8.0's darktable-cli (0166): Fujifilm's, Sony's, a DNG's, Olympus's and Panasonic's cases built, their input what darktable's module reads (0168).

**lensfun's database** (its reader, its files beside the program, its lookup, its interpolation and modifier, and its render in correct mode without a projection built, held to darktable 5.8.0 by golden cases; its projections and distort mode planned): its lookup and interpolation ported to Rust, its database shipped as files beside the program and read directly, its models in a Slang kernel, the lens named from rawler's EXIF ([0165](0165-the-lensfun-method-its-database-beside-the-program-and-the-lens-from-rawlers-exif.md)).

## Options considered

- lensfun through FFI: C and GLib compiled in.
- A lens-profile system of Apertrust's own: a database to build and maintain.
- exiftool-rs for the embedded tags: a large dependency that compiles C, names neither Olympus tag and leaves OpcodeList3 a blob.
- Waiting for rawler to expose each format's IFDs and maker notes: a request is drafted; the reader works without it.
- The image's edges for the warp's clamping: differs from darktable in the last columns and rows.
- One pass for the render, the gains at every tap: about 2.7 times as slow as two passes on the M4 (0167).
- Fujifilm cases only: four of the five types never checked against darktable.

## Consequences

- Lens correction's embedded method needs the geometry's warp step and its bounds; its spec is `docs/ports/lens.md`, on darktable 5.8.0 (0166).
- `apertrust-raw`'s `LensCorrection` gains Panasonic's type, and `apertrust-plugin`'s `Camera` the shading compensation flag (0166).
- The lens's identity, focal length, aperture and distance join the image context with lensfun's method, as `Camera::exif_lens` ([0165](0165-the-lensfun-method-its-database-beside-the-program-and-the-lens-from-rawlers-exif.md)); its spec is `docs/ports/lens-lensfun.md`.
