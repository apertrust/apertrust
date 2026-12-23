# 0125. Rotate and Perspective's geometry on the CPU, in apertrust-color

## Context

Rotate and Perspective's operation builds darktable's homography (`_homography`, `ashift.c:755-981`) for its setup, its `Geometry` and its point maps. Its tool needs the same homography for its follow writes: every change of a control refits the automatic crop (`do_crop`, `ashift.c:2644-2806`) through darktable's crop fitness and its Nelder–Mead simplex (`ashift_nmsimplex.c`), writing the four margins into the edit ([0027](0027-both-of-darktables-white-balances.md)'s follow writes). `apertrust-tools` may not depend on an operation crate ([0028](0028-tools-bound-to-operations.md)), and the engineering rules keep pixels on the GPU with no CPU path ([0007](0007-a-software-gpu-instead-of-a-cpu-path.md)).

darktable's simplex runs in double, and its trigonometry calls the C library's, whose results differ between platforms in the last bits. The margins are stored, so a fit that differed by a bit between computers would give two edits from one set of controls.

## Decision

**`apertrust_color::perspective` holds the homography and, for the automatic crop's follow writes, the crop fit and Nelder–Mead,** shared by the operation crate and the tool (rotate and perspective's sub-issues 6 and 13, #515 and #522). This extends [0065](0065-names-and-crates.md)'s shared helpers, which two ports share, to geometry an operation and its own tool share, since the tool cannot depend on the operation's crate.

- **The homography** in f32 in the order of arithmetic darktable's macOS arm64 build compiles it to, fused multiply-adds included. darktable's x86-64 builds otherwise round a few positions on the photo's edge, which the golden cases allow ([0127](0127-a-golden-case-may-allow-a-few-pixels-over-its-max.md)). Its inverse goes through darktable's `mat3inv`, with the determinant guard 1e-7. The operation's setup packs it, its `Geometry` maps regions and points by it, and the tool's crop fit and Freehand rotation read it.
- **The crop fit:** `crop_fitness` in f32, `crop_constraint` and the simplex in f64, as darktable computes them (`ashift.c:2541-2636`, `ashift_nmsimplex.c`), with darktable's `NMS_CROP_*` constants and failures ([docs/ports/ashift.md](../ports/ashift.md#the-automatic-crop)).
- **The `libm` crate** gives every transcendental function in the module, in f32 and f64, rather than the platform's, so the homography's uniforms and the margins written into the edit are bit for bit the same on every platform. It is a pure Rust port of musl's maths (MIT), already in `Cargo.lock` through other crates; it becomes a direct dependency of `apertrust-color`.
- **Geometry, never pixels:** each function takes the controls and a size, and reads no image: the homography the operation's input stage at full resolution, the crop fit the same scaled so its longer side is 1500 pixels, never up. So the follow writes stay on the CPU with no exception to the GPU rule.
- **Not here:** line detection, RANSAC and the model fit of Structure's Auto read pixels; they run on the GPU with the 0.2 follow-up ("Rotate and Perspective: automatic mode and drawn lines", #526), LSD written from its paper.

## Options considered

- **The homography in the operation crate, the crop fit in the tool:** the tool cannot depend on the operation crate, so the homography would be written twice and could drift.
- **The crop fit on the GPU:** a simplex of up to 100 iterations on a handful of numbers, each step a dispatch and a readback, for no gain; it reads no pixels.
- **The engine computing the margins and reporting them:** the tool's follow writes are pure functions of its values and the photo ([0028](0028-tools-bound-to-operations.md)); a session round trip per change would break that and the CLI's `edit`, which runs no engine.
- **`std`'s maths:** calls the platform's library, so two computers could store different margins for the same controls.
- **The simplex in f32:** darktable's is double, and its stopping rule on an area in pixels would stop elsewhere.

## Consequences

- `apertrust-color` gains `perspective` and the `libm` dependency; `docs/crates.md` lists them as planned.
- Rotate and Perspective's operation crate and its tool depend on it; the tool's `follow` calls the crop fit ([docs/tools/rotate-and-perspective.md](../tools/rotate-and-perspective.md), Follow writes).
- The fit runs on the operation's input scaled so its longer side is 1500 pixels. That size is fixed and the same everywhere. It is near darktable's preview buffer, whose size depends on the window. darktable's `NMS_CROP_EPSILON` is an area in pixels, so at full resolution its simplex often runs out of iterations and the fit fails. At that size it does not (37 of 2001 rotations over ±10° at 6000 × 4000, none at 1500 × 1000; [docs/ports/ashift.md](../ports/ashift.md#deliberate-differences)). Its margins may differ from darktable's GUI's by up to 1.7e-2 on the crop tests' cases, because that build also compiles the fit with `-ffast-math`. This is a deliberate difference the port spec records. The edit stores the margins, so darktable-cli and Apertrust render one edit alike.
