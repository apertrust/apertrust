# Port spec: rotate and perspective (ashift)

Source: darktable 5.8.0, tag `release-5.8.0`, commit f3d053079a, ahead of the reference release (decision 3; [darktable 5.8.0](#darktable-580)), `src/iop/ashift.c` (`commit_params()`, `_homography()`, `_isneutral()`, `process()`, `modify_roi_out()`, `modify_roi_in()`, `distort_transform()`, `distort_backtransform()`, `reload_defaults()`, `gui_init()`, the crop fit and, for the 0.2 follow-up, the structure and the fit). It also reads `src/iop/ashift_nmsimplex.c` (`simplex()`, MIT). The warp interpolators are from `src/common/interpolation.c`. `mat3inv()` is from `src/common/matrices.c`. `mat3mulv()` and `mat3mul()` are from `src/common/math.h`. The photo's focal length and crop factor are from `src/common/exif.cc`. darktable's preferences are from `data/darktableconfig.xml.in`. The OpenCL kernels are `ashift_bilinear`, `ashift_bicubic`, `ashift_lanczos2` and `ashift_lanczos3` in `data/kernels/basic.cl`. The reference is darktable's CPU path. Line numbers are at the reference release's tag, `release-5.6.2` (commit 20891f6c6f), whose code this spec was written from.

**Never read:** `src/iop/ashift_lsd.c` and the IPOL reference code it comes from, both AGPL-3.0-or-later. The line segment detector of the 0.2 follow-up is written fresh from the published paper (Grompone von Gioi, Jakubowicz, Morel and Randall, "LSD: a Line Segment Detector", Image Processing On Line, 2012) by an implementer who has read neither. This spec names LSD as a dependency and describes nothing of its code: only the constants `ashift.c` passes and the values it reads back.

Status: kernel built (`crates/op/ashift`, the homography in `apertrust_color::perspective`), its golden cases and gradient check run, not yet **ported**. Its 9 cases render with darktable 5.8.0. They pass on the Radeon 780M against 5.8.0's Linux AppImage within three pixels over the max a case, where darktable's x86-64 build and the GPU's fusing of `fma` put a few edge positions the other way from the macOS arm64 build whose order of arithmetic the homography follows ([Golden results](#golden-results)). The M4 and the RTX 5060 are to be measured against 5.8.0. Its derivatives are checked per pixel inside the photo, the whole image's gradient check naming no slot ([Gradients](#gradients)). The manual tool, its operation and the automatic crop are 0.1's (#135); automatic mode and the structure cursors are the 0.2 follow-up's, "Rotate and perspective: automatic mode and drawn lines" (#526).

Golden results: [below](#golden-results). The cases are darktable's tests 0018, 0110, 0111 and 0112 on `mire1.cr2`, and five edited sidecars ([Test plan](#test-plan)).

## Purpose

Levels a tilted photo and straightens lines that converge, as a shift lens or a view camera would have kept them parallel: buildings that lean back, a horizon that slopes, a facade shot from one side. Algorithmically, it is one homography built from a rotation about the centre, a shear, vertical and horizontal lens shifts with their compressions, an aspect scale and an offset. Its inverse maps every output pixel to the input, which the warp interpolator samples. Four stored margins crop the result. The automatic crop and, from the 0.2 follow-up, the automatic fit of the rotation, the lens shifts and the shear to lines in the photo are CPU and GPU computations that write those parameters. It is the Geometry tab's Rotate and perspective tool ([../tools/rotate-and-perspective.md](../tools/rotate-and-perspective.md)), after Crop and before Orientation (decision 38).

## Pipeline

- **darktable position:** 15.0 in the v5.0 order (`src/common/iop_order.c`), after haze removal (14.0) and before orientation (16.0), enlarge canvas (16.5) and crop's predecessor clipping (17.0).
- **Apertrust slot:** camera RGB 15, darktable's place, between haze removal (14) and orientation (16) (decision 22; `docs/engine.md`, Order).
- **Domain:** scene-referred: it moves linear values.
- **Input and output:** RGBA in camera RGB (`default_colorspace` 153, `IOP_CS_RGB`); all four channels are interpolated, alpha included.
- **Assumes earlier modules:** demosaic. darktable's `IOP_TAG_DISTORT` (`operation_tags` 142): every later operation sees the warped and cropped image, its size and its positions.
- **Layer support:** background only, as darktable's `IOP_FLAGS_ONE_INSTANCE` (`flags` 130): it changes the image's geometry, which a layer cannot.

darktable's other flags (`flags` 130-135): `ALLOW_TILING` with `TILING_FULL_ROI` (it has no `tiling_callback`; Apertrust's tiles go back through the geometry, [Neighbourhood and scale](#neighbourhood-and-scale)); `ALLOW_FAST_PIPE` (no counterpart); `GUIDES_SPECIAL_DRAW` and `GUIDES_WIDGET` (darktable draws the composition guides over the crop area itself and adds a show guides row; Apertrust's tool has no guides row, the Toolbar's Guides action showing them). `operation_tags_filter` 147 (`DECORATION | CROPPING`) switches later cropping and framing modules off while darktable's module has focus, so the whole image shows; that filter comes with crop's port (Phase 3).

## Operation

| Manifest field | Value |
| --- | --- |
| `id` | `ashift` |
| `version` | 1 |
| `slot` | camera RGB, 15 (decision 22) |
| `domain` | scene |
| `layers` | false |
| `differentiable` | true: four parameters ([Gradients](#gradients)) |
| `radius` | 0: a gather whose reach is the geometry's |
| `default_enabled` | false, darktable's `reload_defaults` (`ashift.c:5662`) |
| `provenance` | darktable 5.8.0, commit f3d053079a; `src/iop/ashift.c`, `src/iop/ashift_nmsimplex.c`, `src/common/interpolation.c`, `src/common/matrices.c`, `src/common/math.h`, `src/common/exif.cc` |

## Parameters

darktable params version 5 (`DT_MODULE_INTROSPECTION(5, dt_iop_ashift_params_t)`, `ashift.c:108`; the struct at 271-290). The range constants are at 53-58: darktable's names are the other way round from their use, `ROTATION_RANGE_SOFT` (180) being the hard range and `ROTATION_RANGE` (10) the soft one, and so for the lens shifts and the shear.

| Name | darktable field | Type | Range (hard; soft, `gui_init`) | Default | Meaning | Owner |
| --- | --- | --- | --- | --- | --- | --- |
| `rotation` | `rotation` | f32 | −180 to 180; −10 to 10 | 0 | rotation about the centre, degrees; shown with factor −1, format "°" (`gui_init` 5962-5965) | Rotate and perspective |
| `lensshift_v` | `lensshift_v` | f32 | −2 to 2; −1 to 1 | 0 | vertical lens shift, "lens shift (vertical)"; 3 digits (5986-5988) | Rotate and perspective |
| `lensshift_h` | `lensshift_h` | f32 | −2 to 2; −1 to 1 | 0 | horizontal lens shift, "lens shift (horizontal)"; 3 digits (5990-5992) | Rotate and perspective |
| `shear` | `shear` | f32 | −0.5 to 0.5; −0.2 to 0.2 | 0 | shear along one diagonal (5994-5995) | Rotate and perspective |
| `f_length` | `f_length` | f32 | 1 to 2000; 10 to 1000, a log curve | 28 (`DEFAULT_F_LENGTH`); the photo's (`reload_defaults`) | focal length, 0 digits, " mm" (6001-6005) | Rotate and perspective |
| `crop_factor` | `crop_factor` | f32 | 0.5 to 10; 1 to 2 | 1; the photo's | crop factor of the sensor (6007-6008) | Rotate and perspective |
| `orthocorr` | `orthocorr` | f32 | 0 to 100 | 100 | "lens dependence", format "%", its widget never shown (`gtk_widget_set_no_show_all`, 6010-6017) | fixed at 100 (rule 12: darktable never shows it) |
| `aspect` | `aspect` | f32 | 0.5 to 2; none, `log2_curve` | 1 | "aspect adjust" (6019-6020; `log2_curve` 5844-5856) | Rotate and perspective |
| `mode` | `mode` | choice | generic (0), specific (1) | generic | "lens model" | Rotate and perspective |
| `cl`, `cr`, `ct`, `cb` | `cl`, `cr`, `ct`, `cb` | f32 | 0 to 1 | 0, 1, 0, 1 | the crop margins, fractions of the output's width and height | Rotate and perspective: controls with no row, written by follow writes and the crop drag |

Not in the operation's schema, since `commit_params` never reads them. The crop mode is the tool's control `automatic_cropping`, stored in the edit and bound to nothing (decision 126; [Tool binding notes](#tool-binding-notes)); the drawn lines and the quad have no control in 0.1 and are stored nowhere, the 0.2 follow-up's (#526; [Open questions](#open-questions), 2):

| darktable field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `cropmode` | choice: off (0), largest area (1), original format (2) | largest area (`$DEFAULT: ASHIFT_CROP_LARGEST`) | "automatic cropping" |
| `last_drawn_lines[200]`, `last_drawn_lines_count` | f32 × 200, i32 | 0, 0 | up to `MAX_SAVED_LINES` (50, `ashift.c:93`) drawn segments, x1, y1, x2, y2 each, in the original image's coordinates (`_draw_save_lines_to_params` 3037-3063) |
| `last_quad_lines[8]` | f32 × 8 | 0 | the drawn rectangle's two vertical edges, p1 and p2 of each, in the original image's coordinates (`ashift.c:3018-3035`); its horizontal edges join their ends (3101-3111) |

**`f_length` and `crop_factor` do nothing in the generic model,** nor in the specific model at `orthocorr` 0: they enter `_homography` only through the compressions `r_v` and `r_h`, which `orthocorr` 0 holds at 1 ([The homography](#the-homography)).

## Parameter versions

`legacy_params` (`ashift.c:453-649`) migrates every older version straight to version 5:

| Version | Fields | Migration to version 5 |
| --- | --- | --- |
| 1 | `rotation`, `lensshift_v`, `lensshift_h`, `toggle` | shear 0, focal length 28, crop factor 1, `orthocorr` 100, aspect 1, generic, crop mode off, margins full, no lines |
| 2 | version 1 less `toggle`, then `f_length`, `crop_factor`, `orthocorr`, `aspect`, `mode`, `toggle` | its fields kept; shear 0, crop mode off, margins full, no lines |
| 3 | version 2, then `cropmode`, `cl`, `cr`, `ct`, `cb` | its fields kept; shear 0, no lines |
| 4 | version 3 with `shear` after `lensshift_h` | its fields kept, `toggle` dropped; no lines |
| 5 | version 4 less `toggle`, plus the drawn lines and the quad | current |

The `toggle` field of versions 1 to 4 was the GUI's and is dropped. darktable's tests hold version 4 (0018, 0110 to 0112). So the golden harness's `ashift_values` (`crates/golden/src/ports/ashift.rs`) decodes versions 4 and 5 as `legacy_params` migrates them and refuses any other. The operation has no `darktable_params`, and the import of darktable's edits will need every version (decision 51, planned).

## The photo's focal length and crop factor

`reload_defaults` (`ashift.c:5659-5765`) gives a new instance the photo's: `exif_focal_length` where it is in (0, 1e6], else 28; `exif_crop` where it is in (0, 1000], else 1. darktable reads them as the photo loads (`src/common/exif.cc` 1481-1610):

- **Focal length:** Exiv2's `focalLength` (Canon's four-value `Exif.Canon.FocalLength` read at its second value).
- **Crop factor,** each way tried only while it is still 0: `Exif.Photo.FocalLengthIn35mmFilm` over the focal length; the sensor's diagonal from `FocalPlaneXResolution`, `YResolution` and `ResolutionUnit` with the pixel dimensions (`PixelXDimension`, else a DNG's primary SubImage1, else `ImageWidth`), full frame's 43.27 mm over it, snapped to 1 or 2 within 0.1; Olympus's `FocalPlaneDiagonal`; then `dt_cropfactors` (`exif.cc:90`) overriding it by model.

`apertrust-raw` reads both as the raw decodes, the focal length in `crates/raw/src/exif.rs` and `tags.rs`, the crop factor in `cropfactors.rs`, and the engine copies them into the image context as `Camera::focal_length` and `Camera::crop_factor`, 0 for none. `crates/raw/tests/exif.rs` holds every corpus raw that opens to darktable's arithmetic over Exiv2 0.28.9's dump of the tags (`tests/corpus/focal-exiv2.txt`): all 36 match.

## The homography

`_homography` (`ashift.c:755-978`) builds one 3 × 3 matrix in f32 from the rotation φ (degrees), the shifts, the shear, `f_length_kb`, `orthocorr`, the aspect and the input stage's size `u = W`, `v = H` at full resolution (`piece->buf_in`). It follows ShiftN, whose matrices take (y : x : 1), so Steps 2 to 5 work with x and y exchanged.

Scalars, in darktable's order:

- `φ = deg2radf(rotation)` (`rotation · π_f / 180`), `cosi = cos φ`, `sini = sin φ`, `ascale = √aspect`;
- `horifac = vertifac = 1 − orthocorr / 100`;
- `e_v = exp(shift_v)`, `fdb_v = f_length_kb / (14.4 + (v / u − 1) · 7.2)`, `rad_v = fdb_v · (e_v − 1) / (e_v + 1)`;
- `α_v = clamp(atan(rad_v), −1.5, 1.5)`, `rt_v = sin(0.5 α_v)`, `r_v = max(0.1, 2 (horifac − 1) rt_v² + 1)`;
- `e_h`, `fdb_h` (with `u / v`), `rad_h`, `α_h`, `rt_h`, `r_h` likewise with `vertifac`.

Each step multiplies the matrix so far on the left, `M ← S_k · M`, by `mat3mul` (`math.h:213`: each entry a sum of three products in order):

1. **Swap x and y:** `[[0, 1, 0], [1, 0, 0], [0, 0, 1]]`.
2. **Rotation about the centre:** `[[cosi, −sini, −0.5 v cosi + 0.5 u sini + 0.5 v], [sini, cosi, −0.5 v sini − 0.5 u cosi + 0.5 u], [0, 0, 1]]`.
3. **Shear:** `[[1, shear, 0], [shear, 1, 0], [0, 0, 1]]`.
4. **Vertical lens shift:** `[[e_v, 0, 0], [0.5 (e_v − 1) u / v, 2 e_v / (e_v + 1), −0.5 (e_v − 1) u / (e_v + 1)], [(e_v − 1) / v, 0, 1]]`.
5. **Horizontal compression:** `[[1, 0, 0], [0, r_v, 0.5 u (1 − r_v)], [0, 0, 1]]`.
6. **Swap x and y back:** as Step 1. From here vectors are (x : y : 1).
7. **Horizontal lens shift:** Step 4's matrix with `e_h`, and `v / u` for `u / v`: `[[e_h, 0, 0], [0.5 (e_h − 1) v / u, 2 e_h / (e_h + 1), −0.5 (e_h − 1) v / (e_h + 1)], [(e_h − 1) / u, 0, 1]]`.
8. **Vertical compression:** `[[1, 0, 0], [0, r_h, 0.5 v (1 − r_h)], [0, 0, 1]]`.
9. **Aspect:** `diag(ascale, 1 / ascale, 1)`.
10. **Offset:** the four corner pixels `x ∈ {0, W − 1}`, `y ∈ {0, H − 1}` (the loops `x += width − 1`, 932-943) through the matrix so far by `mat3mulv`. `umin` and `vmin` are the least of `x / w` and `y / w`. The step's matrix is `[[1, 0, −umin], [0, 1, −vmin], [0, 0, 1]]`.

The result is the forward map, input to output at full resolution. **The inverse** (`ASHIFT_HOMOGRAPH_INVERTED`) is `mat3inv` (`matrices.c:85`, its body at 53-80). It takes the determinant by cofactors of the first column in f32. Where `|det| < 1e-7` it fails and `_homography` returns the identity. Otherwise `invDet = 1.0 / det` in double, stored as f32, and each entry is `invDet · (cofactor)` in f32. The double quotient rounded to f32 equals f32's correctly rounded division (53 ≥ 2 · 24 + 2), so `prepare`'s f32 division reproduces it.

At rotation 0, shifts 0, shear 0 and aspect 1 every step is exact and the matrix is the identity, whatever the focal length, crop factor or `orthocorr`.

**As darktable 5.6.2's macOS arm64 build computes it,** the order `apertrust_color::perspective` follows ([Precision and special values](#precision-and-special-values)): `-ffast-math` lets the compiler fold the ten steps into one expression per entry and contract it into fused multiply-adds; the products by 0 and 1, exact, are left out below (`libashift.so`'s `__homography` and `libdarktable.dylib`'s `mat3inv_float`, disassembled). With X the matrix so far:

- **Folded constants:** `φ = rotation · (π_f · (1 / 180))`, 0x3c8efa36, where `π_f / 180` rounds to 0x3c8efa35; `2 (horifac − 1)` as `orthocorr · −0.02`; `rad = (e − 1) f_length_kb / ((7.2 v / u + 7.2) (e + 1))`, `u / v` for `rad_h`; `r = max(fma(rt², orthocorr · −0.02, 1), 0.1)`.
- **Steps 1 to 3:** the rotation's offsets `fma(−½ v, cosi, fma(½ u, sini, ½ v))` and `fma(−½ v, sini, −(½ u · cosi)) + ½ u`; the shear's entries each one product fused onto the other term.
- **Steps 4 and 7,** a lens shift with middle row `[p, q, c]` and bottom-left `d`. Row 0 is `e · X₀ⱼ`, and row 2 is `fma(X₀ⱼ, d, X₂ⱼ)`. Row 1 is `fma(X₂ⱼ, c, fma(X₀₀, p, X₁₀ · q))` in the first column and `fma(X₂ⱼ, c, fma(X₁ⱼ, q, X₀ⱼ · p))` in the others. Here `p = ((e − 1) · along · ½) / across` and `c = ((e − 1) · along · −½) / (e + 1)`.
- **Steps 5, 8 and 9:** a compression's row 1 `fma(X₂ⱼ, (1 − r) · ½ side, X₁ⱼ · r)`; the aspect `X₀ⱼ · ascale` and `X₁ⱼ · (1 / ascale)`.
- **Step 10:** each corner's row `fma(m₀, x, fma(m₁, y, m₂))`, divided correctly rounded; then rows 0 and 1 `fma(−umin, X₂ⱼ, X₀ⱼ)` and `fma(−vmin, X₂ⱼ, X₁ⱼ)`.
- **`mat3inv`:** each cofactor `a · b − c · d` as `fma(a, b, −(c · d))`, the entry's sign folded into which product is fused; the determinant `fma(c₁₃, a₃₁, fma(c₁₁, a₁₁, c₁₂ · a₂₁))`; `1 / det` in f32.

Over 20,000 random corrections and sizes, this order with the system's `sinf`, `cosf`, `expf` and `atanf` gives the build's matrices bit for bit, a zero's sign apart; with musl's, which Apertrust takes, 88.5% of them ([Deliberate differences](#deliberate-differences)).

## Setup on the CPU (`commit_params`)

`commit_params` (`ashift.c:5590-5628`) gives the data the render reads:

- `rotation`, `lensshift_v`, `lensshift_h` and `shear` as they are;
- `f_length_kb`: 28 (`DEFAULT_F_LENGTH`) in the generic model, else `f_length · crop_factor`;
- `orthocorr`: 0 in the generic model, else the parameter; `aspect`: 1 in the generic model, else the parameter;
- the margins: full (0, 1, 0, 1) while the module has focus (`dt_iop_has_focus`) or any margin is NaN, else the parameters.

**Apertrust has no focused tool.** The margins are full while an Adjust photo mode whose view is `uncropped` is on, Freehand rotation in 0.1 (decision 124), in the viewport alone. The manifest lists `uncropped` in `photo_mode_views`, and `geometry` takes the margins full where `ImageContext::photo_mode_view("ashift")` gives it (`docs/engine.md`, Geometry, The interface). An export always crops. The NaN check becomes a check on finite values: a margin that is not finite gives full margins.

`prepare` then:

1. **The identity** (`_isneutral`, 984-998): rotation, both shifts and the shear within 1e-4 of 0, the aspect after `commit_params` within 1e-4 of 1 (so the generic model's is 1), and each margin within 1e-4 of full (`feqf`: `|a − b| < 1e-4`). darktable then copies its input, maps no point and keeps its size; Apertrust's operation returns no pass and its output its input, and the planner leaves it out of the plan (`docs/engine.md`, Geometry, What is built), as orientation at no rotation.
2. **The inverse homography** `H⁻¹` on the input stage's extent W × H at full resolution, and its tangents for the four parameters the derivative entry points take ([Gradients](#gradients)).
3. **The clip offset** at the pipe's scale s is darktable's `cx = s · (W_out / (cr − cl)) · cl` and `cy = s · (H_out / (cb − ct)) · ct` (`process` 3530-3533). Here `W_out × H_out` is the output stage's extent at full resolution (`piece->buf_out`, `modify_roi_out` at scale 1). In its macOS arm64 build's order it is `((cl · s) · W_out) / (cr − cl)` and `((ct · s) · H_out) / (cb − ct)`, as `process` and `modify_roi_in` compute it there.
4. **The uniforms** (`Uniforms`, 304 bytes after the pass header): `H⁻¹`, `cx`, `cy`, s, the output region's origin, the input region's origin and size, the interpolator, 0 (the masked split's run-time zero, decision 175), the bounds (below), then the four slots' tangents of `H⁻¹`. The tangents are uniforms, not a table: `main` reads none of them, and a pass binds only what its entry point uses, which the derivative entry points share with it.

## Geometry (`modify_roi_out`, `modify_roi_in`, `distort_transform`, `distort_backtransform`)

At the identity each is the identity, as darktable's return early.

- **`extent`, `modify_roi_out` at scale 1** (1141-1210): the four corner pixels `(0, 0)`, `(W − 1, 0)`, `(0, H − 1)`, `(W − 1, H − 1)` through the forward homography by `mat3mulv` (`math.h:195`), each divided by its w. With `xm`, `xM`, `ym`, `yM` their least and greatest, the width is `⌊(xM − xm + 1) · (cr − cl)⌋` and the height `⌊(yM − ym + 1) · (cb − ct)⌋`, products in f32.
  - **Under 4 pixels** either way, darktable's "insane data" bypass (1195-1209): the output is the input's size, the piece disabled, and the full pipe logs "module '%s' has insane data so it is bypassed for now". Apertrust's operation then runs no pass and changes nothing, reported on `-d pipe` ([Deliberate differences](#deliberate-differences)).
- **`input_region`, `modify_roi_in`** (1212-1284), at the pipe's scale s, `orig_w = s · W`, `orig_h = s · H`:
  1. the output region's four corner pixels, `x ∈ {X0, X0 + w − 1}` and `y ∈ {Y0, Y0 + h − 1}`, plus the clip offset (`cx`, `cy` as in [Setup](#setup-on-the-cpu-commit_params)). Each is divided by s, put through `H⁻¹`, multiplied by s and divided by w (darktable's build's order, [Precision and special values](#precision-and-special-values)). Their box is `xm`, `xM`, `ym`, `yM`;
  2. grown by the interpolator's width `iw1` (1 bilinear, 2 bicubic and lanczos2, 3 lanczos3) and `iw2 = 2 · iw1`: `x = xm − iw1`, `y = ym − iw1`, `width = xM + iw2 − xm + 1`, `height = yM + iw2 − ym + 1`, each truncated toward zero as C assigns a float to an int;
  3. clamped by GLib's `CLAMP`, `x > high ? high : (x < low ? low : x)` (where the bounds cross, the upper wins only for a value above it, else the lower: `width` 3 against `[4, 3]` gives 4, where `min(max())` gives 3): `x` to `[0, ⌊orig_w⌋]`, `width` to `[4, ⌊orig_w⌋ − x]`, and `y` and `height` likewise.
- **`forward`, `distort_transform`** (1001-1036), at full resolution: `H · (x, y, 1)`, divided by w, less `(W_out / (cr − cl)) · cl` and `(H_out / (cb − ct)) · ct`.
- **`backward`, `distort_backtransform`** (1039-1074): the same offsets added, then `H⁻¹`, divided by w.
- **`distort_mask`** (1076-1139), for layers' masks: the per-pixel map with `dt_interpolation_compute_sample` on one channel, clipped to [0, 1]. Phase 4.

**What the operation needs from the engine's geometry,** as decisions 16 and 25 record it (sub-issue 4, #513):

- `ImageContext::output_region`: the instance's output region at the pipe's scale in its stage, darktable's `roi_out.x`, `.y`, `.width` and `.height`, which the per-pixel position starts from;
- `ImageDesc::bounds`: the untiled input region the kernel clamps and mirrors at, darktable's `roi_in` of an untiled pipe (below);
- `Geometry::tile_region(input, output, bounds)`: a tile's input region with the bounds in hand, by default `input_region` of the tile clipped to the bounds.

The kernel takes both origins, the bounds and the input buffer's size in its own uniforms (decision 16).

## Per pixel (`process`)

`process` (3436-3568). For each output pixel (i, j) of the output region, in darktable's order and in f32:

1. **To the original image** (3545-3549): `pout = ((X0 + i + cx) / s_out, (Y0 + j + cy) / s_out, 1)`, the integer sum `X0 + i` converted to f32 before `cx` is added, `s_out = roi_out->scale`.
2. **Through the inverse homography** (3552): `pin = mat3mulv(H⁻¹, pout)`, each component a sum of three products in order.
3. **To the input region** (3555-3560): `pin.x / pin.w`, `pin.y / pin.w`, each times `s_in = roi_in->scale` (equal to `s_out`: `modify_roi_in` copies the region), less the input region's origin `(x_in, y_in)`; the kernel computes `(s_in · pin.x) / pin.w`, as darktable's build does ([Precision and special values](#precision-and-special-values)).
4. **Sample** (3563-3565): `dt_interpolation_compute_pixel4c(itor, in, out, x, y, roi_in.width, roi_in.height, ch · roi_in.width)` (`interpolation.c:582`), below.

At the identity darktable copies its input (3515-3519); Apertrust's plan leaves the operation out.

### `dt_interpolation_compute_pixel4c`

With the interpolator's width w (taps `2w` per axis), the bounds' width and height `bw`, `bh`, and the position (x, y) in the bounds' coordinates:

- **The taps** (`_compute_upsampling_kernel`, 414): `f = (int)floorf(t) − w + 1`. The first tap's offset `t − f` is in [w − 1, w). There are `2w` weights `k(t − f − n)` for n = 0 … 2w − 1 by the interpolator's `maketaps`, which returns the kernel's norm. The norm is 1 by construction for bilinear and bicubic and the taps' sum for lanczos, divided out as `1 / (normh · normv)`.
- **The index is `(int)floorf(x)`,** the taps' own, in 5.8.0 (`79439b5d81`; 600-601 at 5.6.2, which truncated it). So for x in (−1, 0) the taps' pixels from `−w` are read, mirrored. 5.6.2 read the pixels from `−w + 1`, one pixel off its taps.
- **Inside** (`ix ≥ w − 1`, `iy ≥ w − 1`, `ix < bw − w`, `iy < bh − w`; 603-626): `Σ_i kv[i] · Σ_j kh[j] · I(ix − w + 1 + j, iy − w + 1 + i)`, rows outer, each channel summed in that order, then times `1 / (normh · normv)`.
- **Mirrored** (`−1 ≤ ix < bw` and `−1 ≤ iy < bh` but not inside, 5.8.0's bounds; 627-651): the same sums with each index through `_mirror` (492): `−i` below 0, `2 · max − i` above `max = bw − 1` (or `bh − 1`), the edge pixel not repeated.
- **Outside** (`ix` or `iy` outside −1 to the last pixel, that is x < −1 or x ≥ bw; 652-657): 0 in all four channels.
- **Four channels,** alpha included, each the same weighted sum.

### The warp interpolators

`dt_interpolation_new(DT_INTERPOLATION_USERPREF_WARP)` (686) takes darktable's preference "pixel interpolator (warp)" (`plugins/lighttable/export/pixel_interpolator_warp`, `data/darktableconfig.xml.in` 2670): bilinear, bicubic or lanczos2 listed, bicubic the default. The lookup is by name over darktable's whole table (387-408), so a configuration naming lanczos3 gets it: test 0112 sets it. The table:

| Interpolator | Width | Taps (`maketaps`) |
| --- | --- | --- |
| bilinear | 1 | `1 − abs(t)` (`_maketaps_bilinear`, 161); norm 1 |
| bicubic | 2 | Keys' cubic with a = −0.5 (`_maketaps_bicubic`, 193): `((3t² − 5 abs(t)) · abs(t) + 2) · 0.5` for `abs(t) ≤ 1`, else `(abs(t) · (5 abs(t) − 8 − t²) + 4) · 0.5`; norm 1 |
| lanczos2, lanczos3 | 2, 3 | `(w · sign · sin̂(π r) · sin̂(π t / w) + ε) / (π² t² + ε)` (`_maketaps_lanczos`, 304), `a = (int)t`, `r = t − a`, `sign` −1 where `a` is odd, `ε = 1e-9`, and `sin̂` darktable's `dt_vector_sin` (`math.h:765`): `y = (4 / π²) · x · (π − abs(x))`, then `y · (0.225 · (abs(y) − 1) + 1)`; the norm is the taps' sum |

Apertrust reads the interpolator from the warp interpolator setting, `processing.warp_interpolator`, all four listed, bicubic the default. It reads it through `ImageContext::warp_interpolator`, which the session and the CLI set from the setting and the golden harness per case. So every warping tool reads one value (decision 123; sub-issues 5 and 16, #514 and #525). The interpolators are shared with lens correction in `apertrust-color` (decisions 65 and 123).

## Neighbourhood and scale

- **Neighbourhood:** each output pixel gathers `2w × 2w` input pixels at its warped position, anywhere in the input region: no fixed radius. The manifest's radius is 0; the geometry's `input_region` gives the reach.
- **The bounds** are decision 25's: positions mirrored at, and 0 outside, the untiled input region of the same pipe and scale, the whole output's requirement, or crop's window when a crop follows. This holds in every tile and pipe alike (`docs/engine.md`, Geometry, The bounds).
- **No strips** (decision 16): a warp's input rows vary from strip to strip. An export's tiles go back through the geometry by `tile_region`, each holding every tap its pixels read once clamped to the bounds.
- **Drags re-plan:** a rotation, shift, shear, aspect or margin change moves the extent, and so the scale and every region upstream (decision 16; spike G1, #518). The viewport holds its fitted scale through such a drag and pads its first region, at Fit and zoomed, so most steps keep the downscale (#1135; `docs/engine.md`, Geometry, Drags).
- **Scale dependence:** only through `roi->scale`: the homography is built on the full-resolution stage, positions are divided by the scale and multiplied back, and nothing else depends on it. So every pipe computes the export at its scale (principle 2). darktable's preview pipe runs the same maths at its scale.
- **At a size** (decision 56): a geometry that interpolates and crops, which decision 16 plans at the export's scale without high quality and at full resolution with it, or above 1. Without high quality the resample after demosaic makes the stage the warp reads at its `Extent::scaled`. The warp's region and bounds come back through `input_region` from the output's at the export's scale. The stage it writes is the output's, `size`'s double floor of its extent, taken back through orientation's turn after it. With high quality its bounds are what the untiled finalscale reads, from which it makes the whole stage before finalscale, as it makes any region of its output (`Geometry::makes_any_region`, decision 153). Tiles go back through the resample and the warp, bit for bit the untiled export ([Golden results](#golden-results), At a size).

## Precision and special values

- **f32 throughout,** as darktable's: no fp64 in the render. Only `mat3inv`'s `1.0 / det` is a double, whose f32 result f32 division reproduces ([The homography](#the-homography)).
- **darktable's `-ffast-math`:** its release build contracts products and sums into fused multiply-adds, and at a photo's edge the last bit of a position decides whether it falls inside the photo, where a pixel jumps between the photo and 0. darktable 5.6.2's macOS arm64 build (`libashift.so`, `_process.omp_outlined`) computes `process`'s `mat3mulv` of (x, y, 1) with the first row from its third entry, `fma(y, m1, fma(x, m0, m2))`. The other two rows are `fma(m4, y, m3 x) + m5` and `fma(m7, y, m6 x) + m8`. It divides correctly rounded. The kernel spells out that order with `fma`, not 5.8.0's `_mat3mulv_fma` ([Deliberate differences](#deliberate-differences)), and divides by w with one Newton step on the remainder, correctly rounded, where WGSL's division is within 2.5 ulps. The remainder `a − q · w` comes from the masked split of q and w, `quotient_remainder` in `exact_product.slang`, not from an `fma`, which a driver may split (decision 175): the halves' products are exact and pass through the uniforms' run-time zero, and `product_less`'s sums but the last are exact since q · w lies within 2⁻²⁰ of a. The corrected sum `q + remainder / w` passes through the run-time zero too: Metal's fast math otherwise regroups it with the bounds' corner subtracted after it, which rounds twice. The remainder is correctly rounded, and exact only where it is an f32: so it is for q within an ulp of a / w, but a quotient a step from the nearest may leave one that is not, and its correction still gives the nearest away from halfway between two f32s. `crates/color/tests/exact_product.rs` measures it, with the bounds' corner subtracted after it as here, on the RTX 5060, the Radeon 780M, lavapipe and the M4 on Metal. On RADV the compiler factors the step's two divisions by w into one, `(a + remainder) / w`, which rounds much of the correction away: on a 3908 × 2602 photo a position is still an ulp off at about 4% of the positions there, against 28% uncorrected, and at none with the correction divided by 2w. The build also scales before it divides, `(scale_in · x) / w` rather than darktable's source's `(x / w) · scale_in`, in `process` and `modify_roi_in` alike. The kernel and `input_region` follow the build, the same at scale 1. `fma` is fused on Metal. HLSL's `mad` and SPIR-V's `Fma` may be split into a multiply and an add, so on another GPU a position on the photo's edge may round the other way. The homography, `mat3inv` and the clip offset follow the same build's order too, `mul_add` where it fuses and its folded constants ([The homography](#the-homography), [Setup](#setup-on-the-cpu-commit_params)). So the golden cases' matrices are the build's bit for bit and their positions on the photo's edge land where its do ([Golden results](#golden-results)). That is darktable's macOS arm64 build. Its x86-64 builds, Intel macOS's among them, are compiled for a baseline without FMA and call Apple's, glibc's or Windows' functions. They may contract otherwise or not at all, and round `sinf`, `cosf`, `expf` and `atanf` differently. That puts a few of these pixels the other way: against 5.8.0's Linux AppImage, up to three a case on the Radeon 780M ([Golden results](#golden-results)). The build's `modify_roi_out` and `modify_roi_in` have orders of their own beyond that, which Apertrust's `extent` and `input_region` do not follow. In `modify_roi_out` the corners are `fma(x, m₀, m₁ y) + m₂`, scaled before dividing, and the sides are `((xM + 1) − xm)` and `((1 − ym) + yM)`. In `modify_roi_in` the corners are `fma(m₀, x, m₂) + m₁ y`, divided by the scale through its reciprocal, and the sides likewise. Every case's size is darktable's, and `ashift-crop`'s input region starts at y 66 in either order. The same build compiles `src/common/exif.cc` with it, so its `dt_fast_hypotf` is `sqrtf(x · x + y · y)` where `apertrust-raw`'s crop factor (`cropfactors.rs`) and its corpus test take `hypot`. A crop factor from the focal plane's resolution that is not snapped to 1 or 2 may differ from darktable's in the last bit, which no test can catch.
- **Clamps and thresholds:** `atan`'s clamp to ±1.5 and the compressions' floor 0.1, both only in the specific model with `orthocorr` above 0; the identity band of 1e-4; the extent's floor; `mat3inv`'s determinant guard 1e-7, beyond which the inverse is the identity.
- **Special values:** WGSL may assume no NaN or infinity, so `prepare` checks the margins are finite (darktable's NaN check) and sanitises the parameters at the boundary; the kernel relies on no NaN test.
- **w reaches 0 inside the output,** within the hard ranges and even the soft ones (rotation −10°, both lens shifts −1, shear −0.2 on a 3:2 photo). The output's box reaches past the horizon, the line the photo's points at infinity map to, outside the warped photo. darktable divides by w unguarded. Where w is 0 the homogeneous x or y is far from 0: at least about 50 over the hard ranges' extremes on 3:2 photos of either orientation (`where_w_reaches_0_darktables_pixel_is_0` in `crates/op/ashift/src/tests.rs`). So where |w| ≤ 1e-6 darktable's position lies more than a million pixels away, outside the bounds, and its pixel is 0 (on x86 `(int)` of an infinity is `INT_MIN`, outside too). The kernel writes 0 there without dividing, so it never divides by 0. It holds every position to 8 pixels around the bounds before its taps, still outside, so no position is a huge number. Elsewhere, negative w included, it divides as darktable does. So no bypass of the operation is needed: at the extremes the test samples, the photo renders as darktable's.
- **Negative values and overshoot:** bicubic and lanczos overshoot at edges, giving small negatives near high contrast, which are kept, as darktable keeps them (no clamp in `process`).

## CPU and OpenCL differences in darktable

In 5.8.0, `process_cl` runs `ashift_bilinear`, `ashift_bicubic`, `ashift_lanczos2` or `ashift_lanczos3` (`basic.cl`), each through `_interpolation_pixel4`: the CPU path's taps, `floorf` index, mirrored borders and −1 bound, bilinear included (`79439b5d81`), and the homography as `_mat3mulv_fma` computes it, with correctly rounded divisions (`499769e72f`). 5.6.2's OpenCL path sampled bilinear by hardware and took its taps and index both from `(int)rx`.

Apertrust follows the CPU path (decision 2); the golden harness renders darktable-cli with OpenCL off.

## The automatic crop

Built in 0.1, on the CPU (geometry from the controls and the photo's size, never pixels), as the tool's follow writes. In darktable `gui_changed` (5273-5297) runs `do_crop` on every change of a control of the module, and `cropmode_callback` (5310-5321) on a change of the crop mode.

**`do_crop`** (2644-2806), on the size `wd × ht` of the buffer the fit uses ([Deliberate differences](#deliberate-differences): Apertrust's is the operation's input scaled to a longer side of 1500 pixels):

1. Crop mode off: full margins, done.
2. The forward homography from the parameters as `commit_params` reads them, the four corners `(0, 0)`, `(0, ht)`, `(wd, ht)`, `(wd, 0)` (not `W − 1`) through it, divided by w; `owd = xmax − xmin` and `oht = ymax − ymin` (their starting values `FLT_MAX` and `FLT_MIN`, the latter harmless as Step 10 makes the corners non-negative), and the four edges `E_n = V_n × V_(n+1)` normalised (`vec3prodn`, 653).
3. The start: centre (0.5, 0.5) of the input, and the diagonal's angle `α = atan2(ht, wd)`. Largest area fits all three (`params = (0.5, 0.5, α)`); original format fits the centre alone with α fixed.
4. **`simplex`** (`ashift_nmsimplex.c:80`, Nelder–Mead in double) on `crop_fitness`, with `crop_constraint`, `NMS_CROP_EPSILON` 100, `NMS_CROP_SCALE` 0.5 and `NMS_CROP_ITERATIONS` 100. A returned count of 100 or more fails.
5. The area `A = |crop_fitness(params)|`; 0 fails. The half diagonal is `d = √(A / (2 sin 2α))`. The centre is P = H · (x · wd, y · ht, 1) divided by w. Then `cl = clamp((P.x − d cos α) / owd, 0, 1)`, `cr` with `+`, `ct = clamp((P.y − d sin α) / oht, 0, 1)`, `cb` with `+`.
6. `cr − cl ≤ 0` or `cb − ct ≤ 0` fails.
7. **On failure** (2796-2805): full margins, the crop mode set to off, and darktable's log "automatic cropping failed".

**`crop_fitness`** (2558-2636), in f32 on the double parameters. The centre is P as above. Two points `P + 10 (cos α, ±sin α)` give the diagonals `D_l = P × Pa_l`. For each edge and diagonal the intersection is `I = E_k × D_l`. All null (P on the edge) gives `d²min = 0` and leaves the diagonal loop. `I.w = 0` (parallel) is skipped. Otherwise `d² = |P − I / I.w|²`. The least `d²min` gives the area `A = 2 d²min sin 2α`, and the function returns −A.

**`crop_constraint`** (2541-2550): each parameter made non-negative, then `1 − p` for a centre coordinate above 1 and `π/2 − α` for an angle above π/2. `simplex` applies it to each new vertex, and at its start to the last vertex of the initial simplex alone (its index left at n by the loop before), which is darktable's and is reproduced.

**`simplex`** (80-414): the initial simplex is the start and n vertices. Each vertex is moved from the start by `scale (√(n + 1) − 1 + n) / (n √2)` on its own axis and `scale (√(n + 1) − 1) / (n √2)` on the others. The steps are reflection 1, expansion 2, contraction 0.5 (`NMS_ALPHA`, `NMS_GAMMA`, `NMS_BETA`, `ashift.c:83-85`), outside and inside contractions, and a shrink towards the best vertex `vs` (319-339). In the shrink every other vertex is halved towards it, then only the worst and second worst, `vg` and `vh`, are constrained and evaluated again. So with n = 3 the third shrunk vertex keeps its old value, which is darktable's and is reproduced. It stops when the standard deviation of the vertices' values, over n, is under ε, and returns the iterations used.

**The crop drag** (`crop_adjust`, 2809-2939; original format only): a press on the photo while darktable's module has focus and no structure is drawn (4829-4850) moves the crop area's centre with the pointer. α is fixed at `atan2(ht, wd)`. The rectangle is the largest at that centre, by the same intersections as `crop_fitness` in output coordinates. A rectangle under 1% of `wd · ht` is refused (the margins stay). Released, it is one history step (5113-5121). Any later change of a control runs `do_crop` again, which starts at the centre.

**In Apertrust** the crop fit and Nelder–Mead are restated in `apertrust_color::perspective` with the homography. The simplex is in f64 with the `libm` crate (already in `Cargo.lock`) and `crop_fitness` is in f32 as darktable's. The operation and the tool share it (decisions 65 and 125). The tool's `follow` calls it on every change of rotation, a lens shift, the shear, the lens model, the focal length, the crop factor, the aspect or the crop mode. It also calls it after the Freehand rotation cursor's and Apply's writes, in the same change.

## Automatic mode and drawn lines (the 0.2 follow-up)

Not ported in 0.1: Structure's Vertical, Horizontal and Rectangle cursors and Auto are drawn disabled until the 0.2 follow-up (#526). It builds them on the GPU: the structure found at a fixed analysis size, LSD written from the paper, RANSAC with its own seeded generator, and the fit in fp32.

### darktable's structure (`_get_structure`, 1670-1740; `line_detect`, 1476-1667)

darktable keeps a copy of the preview pipe's input to the module (`process` 3485-3509) and analyses it:

1. **Gamma** (`gamma_correct`, 1460-1472), on a raw only: each colour channel to the power `LSD_GAMMA` 0.45.
2. **Detail enhancement** (`detail_enhance`, 1410-1456), with Shift: linear Rec. 709 to Lab, a bilateral grid with `sigma_s = 0.02 · min(width, height)`, `sigma_r = 5` and detail 10, back to linear RGB.
3. **Grey** (`rgb2grey256`, 1289-1303): `(0.3 R + 0.59 G + 0.11 B) · 256`, in double.
4. **Edge enhancement** (`edge_enhance`, 1373-1406), with Ctrl: Sobel in both directions (`edge_enhance_1d`, 1306-1370, its border filled from the row or column one in), the gradient's magnitude.
5. **LSD,** called with `LSD_SCALE` 0.99, `LSD_SIGMA_SCALE` 0.6, `LSD_QUANT` 2.0, `LSD_ANG_TH` 22.5°, `LSD_LOG_EPS` 0.0, `LSD_DENSITY_TH` 0.7 and `LSD_N_BINS` 1024 (`ashift.c:61-67`, 1530-1533). It returns seven values per segment; `ashift.c` reads the first six: the end points x1, y1, x2, y2, the width and the angle precision p.
6. **Each segment** (1544-1624): one lying along a border (within 1 pixel of parallel to it and within 2 pixels of the image's edge) is dropped. Its ends are moved to the absolute position and divided by the buffer's scale. Its line is `L = p1 × p2` normalised so that `L.x² + L.y² = 1`. It also has its length, its width over the scale and its weight `length · width · p`. It is vertical where its angle is within `MAX_TANGENTIAL_DEVIATION` 30° of ±90°, horizontal within 30° of 0° or 180°, and relevant only longer than `MIN_LINE_LENGTH` 5 pixels. A relevant one is selected.

### Outliers (`_remove_outliers`, 1992-2094; `ransac`, 1806-1987)

For the selected vertical lines, then the horizontal ones, with more than two of a kind:

- A model is two lines and their intersection V, a vantage point; one that is null or inside the image is no model.
- Each other line is in where `|V · L| < ε`, V normalised to unit length. It adds `0.33 / n + 0.33 wᵢ / W + 0.33 (1 − d / ε) n wᵢ / W` to the model's quality (n lines, W their total weight).
- ε starts at `10^−RANSAC_EPSILON` (10⁻²) and is tuned in `RANSAC_OPTIMIZATION_STEPS` 5 rounds of `RANSAC_OPTIMIZATION_DRY_RUNS` 50 shuffles. Below a 60% elimination ratio (`RANSAC_ELIMINATION_RATIO`) it falls by a step. Above that ratio it rises. The step starts at `RANSAC_EPSILON_STEP` 1 decade and halves each round.
- Then `RANSAC_RUNS` 400 shuffles (Fisher–Yates on `rand()`), or every permutation (`quickperm`, n! of them) at most `RANSAC_HURDLE` 5 lines; the best model's lines stay selected.

### The fit (`nmsfit`, 2254-2459; `model_fitness`, 2123-2251)

- **The parameters fitted,** each mapped to (−∞, ∞) by `logit` over its range (`2 atanh(2p − 1)`, p clamped to [1e-6, 1 − 1e-6]) and back by `ilogit`. The ranges are rotation over ±180, the lens shifts over ±2 and the shear over ±0.5 (the `*_RANGE_SOFT` constants, set in `gui_init` 5943-5946).
- **The fitness:** each selected line's ends through the forward homography, their line normalised, and its scalar product s with the reference axis `ashift.c` names (`Ah` = (0, 1, 0), the y component, for a vertical line; `Av` = (1, 0, 0), the x component, for a horizontal one: L's normal, so 0 where the line is upright or level); `v = Σ s² w / Σ w · n_v / n` over the vertical lines and h likewise; the function returns `√(1 − (1 − v)(1 − h)) · 10⁶`.
- **`simplex`** with `NMS_EPSILON` 1e-3, `NMS_SCALE` 1.0 and `NMS_ITERATIONS` 400.
- **Fewer than `MINIMUM_FITLINES` 2** lines in a direction it needs: "not enough structure for automatic correction / minimum 2 lines in each relevant direction". **No convergence**, or a result whose four corners span more than four times the image's area (`NMS_INSANE`, 2443): "automatic correction failed, please correct manually". Then `do_crop`.
- **Where `isflipped` holds** (`process` 3452-3476: the image's diagonal through the later modules, turned by 90° ± 45°) swaps the vertical and horizontal lens shift in a fit of one of them (2293-2301).

The fit's variants, darktable's Fit buttons (`_event_fit_*_button_clicked`, 5323-5467):

| Button | Click | Ctrl | Shift | Ctrl+Shift |
| --- | --- | --- | --- | --- |
| Fit vertical | rotation and vertical lens shift, on the vertical lines | rotation, on the vertical lines | vertical lens shift | as Ctrl (Ctrl is tested first) |
| Fit horizontal | rotation and horizontal lens shift, on the horizontal lines | rotation, on the horizontal lines | horizontal lens shift | as Ctrl |
| Fit both | rotation, both lens shifts and the shear | rotation, on both | both lens shifts | rotation and both lens shifts |

Structure's auto (`_event_structure_auto_clicked`, 5469-5534) runs the structure: Ctrl adds the edge enhancement, Shift the detail enhancement, both both. Its other messages: "could not detect structural data in image", "could not run outlier removal", "data pending - please repeat" (while the preview has not run).

### darktable's drawn structure

- **Rectangle** (`_do_get_structure_quad`, 3300-3386): four corners at 0.2 and 0.8 of the preview's width and height, or `last_quad_lines` when its first four values are positive. They make two vertical and two horizontal lines of weight 1 each, retyped by their angle (`_draw_retrieve_line_type`, 2942: horizontal where `|dx| > |dy|`).
- **Lines** (`_do_get_structure_lines`, 3253-3297): `last_drawn_lines` read back, each a line of weight 1, typed by its angle; a left press on the photo away from a line draws a new one, up to 50 saved ("only %d lines can be saved in parameters").
- **Saving** (`_draw_save_lines_to_params`, 3008-3064): on each release, the lines taken back through every module before this one to the original image's coordinates (`DT_DEV_TRANSFORM_DIR_BACK_EXCL`), stored, and one history step.
- **The fit** then runs on these lines alone, two per direction being enough.

### What Apertrust builds instead

The structure cursors (the tool's page, On the photo): Vertical with two upright lines, Horizontal with two level lines, Rectangle with four corners, each placed at the thirds as commercial raw editors do, each fitting its own direction with Apply. Auto is darktable's structure, outliers and fit for the kind chosen or last used, its failure messages the tool's notices. The lines are kept in the original image's coordinates, as darktable's are, and stored in the edit ([Open questions](#open-questions), 2).

## Deliberate differences

- **Stage sizes at the pipe's scale** from the planner's `Extent::scaled`, as orientation's, not darktable's `buf_in × roi_out->scale` truncated. Wherever the scale is not 1, the input region can move by a pixel: in the viewport, and in an export at a size without high quality. That export runs the warp at the export's scale (decision 16; measured against darktable-cli's export at the same size, [Golden results](#golden-results), At a size). An export at full size agrees with darktable.
- **The automatic crop fitted on the operation's input scaled so its longer side is 1500 pixels,** never scaled up. The size is fixed and the same on every computer and in every pipe, near darktable's preview buffer, whose size depends on the window. `NMS_CROP_EPSILON` is an area in pixels, so at full resolution the simplex often takes all its iterations and the fit fails. Over rotations from −10° to 10° in steps of 0.01° (2001, generic model, Largest area), 37 fail at 6000 × 4000, 97 at 4000 × 6000 and 49 at 8256 × 5504. None fail at a longer side of 1500, and none in Original format at any size. At full size Automatic cropping would turn Off in the middle of a drag. darktable's own `do_crop` at 6000 × 4000 and at 1500 × 1000 gives margins up to 2.4e-3 apart on ten settings, most a few 1e-4. The settings are rotations of 1° to 10°, lens shifts up to 0.5 and both crop modes. So the fit's size moves the margins that much. darktable's own depend on its window. The crop fit and its simplex follow darktable's source order, unfused, around the build's homography. darktable's build compiles them with `-ffast-math` too. Its fit then takes other paths through the simplex, up to 1.7e-2 away on the crop tests' cases. Apertrust does not follow that order, since the edit stores the margins. The edit stores the margins, so darktable-cli and an Apertrust export of one edit agree. Only a fit in each app of the same controls differs.
- **The crop mode's default is never remembered per computer:** darktable's new instance takes `plugins/darkroom/ashift/autocrop_value` (`reload_defaults` 5692), which `cropmode_callback` writes on every change; Apertrust's is Largest area on every new edit, darktable's configuration default (`autocrop_value` 1, `darktableconfig.xml.in` 4063), the mode stored in the edit (rule 13: session memory is not mirrored).
- **Full margins while Freehand rotation is on,** the Adjust photo mode's `uncropped` view, in the viewport alone, in place of darktable's focus (decision 124).
- **The crop drag starts inside the crop area,** while Freehand rotation is on, where darktable's press anywhere on the photo moves it in original format; **a drag outside it rotates the photo** about its centre, a gesture darktable's module does not have (decision 124).
- **The crop drag moves the crop centre by the pointer's move in the operation's output:** darktable takes the pointer's move back through ashift into its input (`mouse_moved` 4574-4579, `button_pressed` 4838-4843); Apertrust moves the centre by the move in ashift's output, where the margins are, so the crop area follows the pointer exactly.
- **The page's order:** the structure first, the sliders it sets after (the tool's page), where `gui_init` puts the manual perspective section before the structure; and no Fit row, each structure cursor fitting its own direction.
- **The structure cursors:** two lines per direction placed for the person at the thirds, as commercial raw editors do (darktable's fit needs two, `MINIMUM_FITLINES`). They replace darktable's free drawing of up to 50 lines and its rectangle at 0.2 and 0.8. Many found lines and their least-squares fit stay Auto's.
- **The Viewer shows the photo uncorrected while a structure cursor is chosen,** its Adjust photo mode's `uncorrected` view, which `geometry` is to read as its identity (planned, #526), with its lines. darktable draws its lines over the corrected photo. Once the cursor is left, the photo is corrected.
- **For the 0.2 follow-up:**
  - LSD written from the paper and run on the GPU;
  - RANSAC's generator seeded and Apertrust's own, where darktable's `rand()` makes its own fits spread from run to run, so Auto's checks against darktable take a tolerance;
  - the fit in fp32 on the GPU;
  - the structure found at a fixed analysis size, not the preview's.
- **The focal length's maker-note fallbacks after Canon's are not read:** Exiv2's `focalLength` tries, after the Exif IFD's and IFD0's FocalLength and Canon's maker note's, Nikon's lens data (`NikonLd2`, `NikonLd3`), Minolta's, Pentax's, a Pentax DNG's and Casio's; Apertrust stops after Canon's, giving no focal length, so the operation's default of 28 mm. darktable takes those tags' stored numbers, not millimetres (Pentax's 1/100 mm, Nikon's an encoded byte), and only for a raw whose EXIF has no FocalLength, which no corpus raw lacks. A CRW's focal length, CIFF tag 0x5029, which Exiv2 reads as `Exif.Canon.FocalLength`, is not read either: rawler's CIFF parser finds only the tags its `CiffTag` names, and its CRW decoder gives no EXIF at all; the corpus has no CRW.
- **Olympus's FocalPlaneDiagonal only from a newer maker note:** Apertrust reads it from the Equipment directory (0x0103) of an `OLYMPUS\0` or `OM SYSTEM\0` note. darktable, through Exiv2, also reads an old `OLYMP\0` note and `Exif.Olympus.FocalPlaneDiagonal` (0x0205 in the note's main directory). An old E-series ORF that records neither the 35 mm focal length nor the focal plane's resolution gets no crop factor, so the operation's default of 1, where darktable's is the sensor's.
- **The default focal length and crop factor held to the schema's range:** darktable's `reload_defaults` takes the photo's where they lie in (0, 1e6] and (0, 1000], past its sliders' 1 to 2000 mm and 0.5 to 10; Apertrust's parameters are checked against those ranges, so a photo past them starts at the nearer end. Only the specific model reads either.
- **`input_region` cut at the input's edge:** darktable's clamp can leave a width of 4 past its input where the region's corner lies within 4 pixels of the edge; Apertrust's planner has no pixel there, so the region ends at the edge. A region wholly past the right or bottom edge, of an output region off the photo, which darktable starts at the edge with no width, keeps the edge's last pixel, as a tile wholly outside the bounds does (below). That is because the planner refuses an empty region. Every position lies outside it, so the kernel reads none and the pixels are darktable's 0.
- **A tile's region a pixel wider** than its taps need, on each side within the bounds, for the kernel's fused sums. They differ in the last bits from the plain f32 sums of the CPU's restatement, which the region is worked out with. A tile whose every position lies outside the bounds is given one pixel of them, which it never reads, since the planner refuses an empty region. Tiles render the same pixels either way.
- **0 where |w| ≤ 1e-6,** without dividing, where darktable divides and lands more than a million pixels outside the bounds, also 0 ([Precision and special values](#precision-and-special-values)). It is the same pixel, barring a position where |w| ≤ 1e-6 and the homogeneous x and y are both small, which the unit test finds at none of the extremes it samples.
- **A fitted margin that is not a number fails the fit:** darktable's `do_crop` would store it, its `CLAMP` passing a NaN through, and its `commit_params` then crop nothing; Apertrust's crop fit writes full margins and Automatic cropping Off, as for any failed fit, so no edit holds a margin that is not a number.
- **The insane-data bypass is no change, reported by `-d pipe`:** darktable disables the piece and keeps the input's size, with a log message in the full pipe; Apertrust's operation runs no pass, which is the same render.
- **darktable 5.6.2's macOS arm64 build's order of arithmetic,** not its source's. The homography, `mat3inv`, the clip offset and the kernel's `mat3mulv` are fused and folded as that build compiles them, where the source's order is plain f32 sums ([Precision and special values](#precision-and-special-values)). darktable's x86-64 builds, Intel macOS's and Linux's, round differently. A GPU's fusing of `fma` decides some edge pixels too. Against 5.8.0's Linux AppImage up to three edge pixels a case fall the other way on the Radeon 780M, which the cases' tolerance allows (decision 127; [Golden results](#golden-results)).
- **5.8.0's `_mat3mulv_fma` not followed** (`499769e72f`): 5.8.0's `process` applies the inverse homography as `fma(m1, y, m0 x) + m2` in every row, in every build, where the kernel keeps 5.6.2's arm64 build's first row, `fma(y, m1, fma(x, m0, m2))`. On the Radeon 780M against 5.8.0's Linux AppImage the cases pass either way, and 5.8.0's order puts more pixels over the max: two in each of test 0018's five cases where the kernel's order puts one, two in `ashift-rotate` where it puts three, and means of 0.0002 to 0.0004 where the kernel's are 0.0001 to 0.0003. Those pixels are set by the matrix, which follows the arm64 build's order and not the x86-64 build's, so the order to keep is to be measured on the M4 against 5.8.0's macOS arm64 build.
- **musl's `sinf`, `cosf`, `expf` and `atanf`** (the `libm` crate) on every platform, so the uniforms and the tool's margins are the same everywhere, where darktable calls its platform's. Over 20,000 random corrections, 11.5% of the matrices have an entry a bit or so from the macOS arm64 build's. The golden cases' are the build's bit for bit.

In the golden cases, darktable-cli's export at full size agrees ([Golden results](#golden-results)). Every difference above is in the GUI's computations, which darktable-cli never runs, within the cases' tolerance (decision 63), or the stage sizes above in an export at a size.

## Tool binding notes

The Rotate and perspective tool owns every parameter but `orthocorr`, fixed at 100 ([../tools/rotate-and-perspective.md](../tools/rotate-and-perspective.md)).

- **Control ids** are the labels' English words in snake_case (decision 136), bound to darktable's field names: `rotation`; `lens_shift_vertical` (`lensshift_v`) and `lens_shift_horizontal` (`lensshift_h`); `shear`; `lens_model` (`mode`); `focal_length` (`f_length`); `crop_factor`; `aspect_adjust` (`aspect`); `automatic_cropping`, the tool's alone (`cropmode`); and the margins `left_edge`, `right_edge`, `top_edge` and `bottom_edge` (`cl`, `cr`, `ct`, `cb`), 13 controls in all, `orthocorr` fixed. The margins have no row, and the crop mode binds nothing; the margins are written only by follow writes and the crop drag, which `check` accepts for a control the tool's `follow` writes, declared in `ProcessingDefinition::followed` (decision 126). The drawn lines and the quad have no control in 0.1; the 0.2 follow-up (#526) adds them as tool controls with no row ([Open questions](#open-questions), 2).
- **Units:** the rotation is shown times −1, in degrees ("°"); every other value as it is, the focal length in mm.
- **What is an identity:** `_isneutral`: rotation, lens shifts and shear within 1e-4 of 0, the aspect within 1e-4 of 1 after `commit_params` (so any aspect in the generic model), and the margins full. The operation then leaves the plan.
- **darktable's defaults for a new instance:** off (`default_enabled` false), so the tool is switched (decision 32). On, every value is the params' default but the focal length and crop factor, the photo's ([The photo's focal length and crop factor](#the-photos-focal-length-and-crop-factor)), and the crop mode, Largest area, darktable's `autocrop_value` default. At these defaults the homography is the identity and the crop fit starts at its optimum, the whole image. So its margins are expected full within 1e-4, and the tool on and untouched is expected to render as no edit. The tool's row J1 holds it.

**The page,** in the tool's own order, a deliberate departure from `gui_init`'s (#135's Scope):

| Row | darktable's | When | Tooltip (darktable's) |
| --- | --- | --- | --- |
| Rotation, its end item Freehand rotation | `rotation`, its right-drag on the photo | always | "rotate image / right-click and drag to define a horizontal or vertical line by drawing on the image" |
| Automatic cropping | `cropmode` | always | "automatically crop to avoid black edges" |
| Structure: Vertical, Horizontal, Rectangle, Auto | structure's lines, rectangle and auto; fit's vertical, horizontal and both | always, drawn disabled until the 0.2 follow-up | auto's "automatically analyse line structure in image / ctrl+click for an additional edge enhancement / shift+click for an additional detail enhancement / ctrl+shift+click for a combination of both methods"; rectangle's "manually define perspective rectangle"; the fits' (6089-6103) on Apply |
| Manual perspective, a collapsible group, closed at first | `plugins/darkroom/ashift/expand_values`, false | always | |
| Lens shift (vertical), Lens shift (horizontal) | `lensshift_v`, `lensshift_h` | always | "apply lens shift correction in one direction" |
| Shear | `shear` | always | "shear the image along one diagonal" |
| Lens model | `mode` | always | "lens model of the perspective correction: generic or according to the focal length" |
| Focal length | `f_length` | specific model (`gtk_widget_set_visible(g->specifics, …)`, 5295, 5651) | "focal length of the lens, default value set from EXIF data if available" |
| Crop factor | `crop_factor` | specific model | "crop factor of the camera sensor, default value set from EXIF data if available, manual setting is often required" |
| Aspect adjust | `aspect` | specific model | "adjust aspect ratio of image by horizontal and vertical scaling" |

Not shown: Lens dependence (`orthocorr`, never shown), darktable's "perspective" section label, its fit row, its show guides row (the Toolbar's Guides), and no count of lines.

**The lens shifts' labels swap** by darktable's test, reproduced. The tool's input diagonal, (0, 0) to (W, H), is mapped through every later module (`dt_dev_distort_backtransform_plus`, forward). `isflipped` holds where the angle α between the two is within 90° ± 45°, `|((α + π) mod π) − π/2| < π/4`. So on a 3:2 photo the quarter turns and both mirrors swap them and transpose, transverse and the half turn do not. The threshold aspect is 1 + √2, about 2.414:1. darktable sets "lens shift (%s)" to horizontal for `lensshift_v` and vertical for `lensshift_h` while `isflipped` holds (`reload_defaults` 5699-5708 from the photo's orientation, a quarter turn alone, then `_event_draw` 5792-5819 from `process`'s test, `ashift.c:3452-3476`). The control ids stay.

**No presets:** darktable's module has no `init_presets`.

**Actions and default shortcuts** (decision 98), each `tool-rotate_and_perspective-…`:

| Action | Id | darktable's | Default keys |
| --- | --- | --- | --- |
| The Rotation slider | `tool-rotate_and_perspective-control-rotation` | `rotation`'s shortcuts (5966-5969): Alt+[ up, Alt+] down, Alt+R the slider's default effect | on the Mac Option+[, Option+] and Option+R, darktable's; on Windows and Linux Ctrl+[, Ctrl+] and Ctrl+R, where Alt with a letter opens the menus (decision 98, deviations 10 and 21; roadmap Phase 2, step 9) |
| Every other control | `tool-rotate_and_perspective-control-<id>` | the module's sliders and comboboxes | none |
| The Freehand rotation cursor | `tool-rotate_and_perspective-cursor-freehand_rotation` | the right-drag on the photo | none |
| The Vertical, Horizontal and Rectangle cursors | `tool-rotate_and_perspective-cursor-vertical`, `-horizontal`, `-rectangle` | structure's lines and rectangle (6139-6144) | none |
| Apply, the chosen structure cursor's fit of its own direction | `tool-rotate_and_perspective-apply`; Ctrl `tool-rotate_and_perspective-apply_rotation`; Shift `tool-rotate_and_perspective-apply_lensshift`; Rectangle's Ctrl+Shift `tool-rotate_and_perspective-apply_rotation_lensshift` | fit's vertical, horizontal and both with their modifiers (6133-6138, 5323-5467) | Enter, while a structure cursor is chosen |
| Auto, finding lines and fitting the current kind | `tool-rotate_and_perspective-auto`, with `_edges` (Ctrl), `_detail` (Shift) and `_edges_detail` (Ctrl+Shift) | structure's auto with its modifiers (5469-5537) | none |
| Auto of a kind | `tool-rotate_and_perspective-auto_vertical`, `_horizontal`, `_rectangle`, each with `_edges`, `_detail` and `_edges_detail` | the same, then fit vertical, horizontal or both | none |

None of the cursors has a default key; a person may assign one in Settings › Shortcuts. Each modifier variant is an action of its own (decision 107, rule 5).

**darktable's mouse actions** (`mouse_actions`, 6164-6186), each to its cursor's gesture:

| darktable's | Apertrust's |
| --- | --- |
| Right-drag: "define/rotate horizon" | Freehand rotation's right-drag |
| Left on a segment: "select segment"; right on a segment: "unselect segment" | none in 0.1: Auto's found lines are not shown ([Open questions](#open-questions), 6) |
| Shift+left-drag: "select all segments from zone"; Shift+right-drag: "unselect all segments from zone" | the same |
| Not listed: a left-drag of the crop area in original format | Freehand rotation's drag inside the crop area, in Original format |
| None | Freehand rotation's drag outside the crop area, a rotation about the photo's centre (decision 124) |
| Not listed: a drawn line's ends and middle dragged, a new line drawn, a right-click removing one | the structure cursors' ends and middles dragged; their right-click resets their lines (decision 107's exception to decision 91) |

## Actions

darktable's actions for the module (decision 98), with their Apertrust ids. Built: the tool's own actions, its cursors and `tool-<tool>-enable`; the control, row, group, tab, picker, view and setting actions, and the tool node's elements, come with decision 98's generated actions (planned):

| darktable | Its default | Apertrust |
| --- | --- | --- |
| `rotation`, a slider | Alt+[ up, Alt+] down, Alt+R, the slider's default effect (`ashift.c:5967-5969`) | `tool-rotate_and_perspective-control-rotation`; its keys are not set yet, and are Option on the Mac and Ctrl on Windows and Linux ([Tool binding notes](#tool-binding-notes)) |
| `automatic cropping`, `lens model`, dropdowns | none | `tool-rotate_and_perspective-control-automatic_cropping`, `-lens_model` |
| `lens shift (vertical)`, `lens shift (horizontal)`, `shear`, `focal length`, `crop factor`, `aspect adjust`, sliders | none | `tool-rotate_and_perspective-control-lens_shift_vertical`, `-lens_shift_horizontal`, `-shear`, `-focal_length`, `-crop_factor`, `-aspect_adjust` |
| `lens dependence`, a slider | none | not ported: fixed at darktable's value, owned with no control |
| `fit`: `vertical`, `horizontal`, `both`, buttons | none | planned with the Structure line (#526): `tool-rotate_and_perspective-apply`, with Ctrl `-apply_rotation`, Shift `-apply_lensshift` and Ctrl+Shift `-apply_rotation_lensshift`, fitting the chosen structure cursor's direction |
| `structure`: `lines`, `rectangle`, toggles | none | planned with the Structure line (#526): the cursors `tool-rotate_and_perspective-cursor-vertical`, `-horizontal` and `-rectangle` |
| `structure`: `auto`, a toggle | none | planned with the Structure line (#526): `tool-rotate_and_perspective-auto`, with `-auto_vertical`, `-auto_horizontal` and `-auto_rectangle`, each with `_edges`, `_detail` and `_edges_detail` |
| `mouse_actions` | | the cursors' gestures, [Tool binding notes](#tool-binding-notes) |

The module's own `show`, `reset` and `presets` elements are the node `tool-rotate_and_perspective`'s, and `enable` is `tool-rotate_and_perspective-enable` (decision 98); `focus` is not ported. `data/shortcutsrc` gives the module `r` with the scroll on `rotation`.

## Gradients

The derivative entry points take four parameters, called slots below, in this order: `rotation`, `lensshift_v`, `lensshift_h` and `shear`. None is declared a gradient slot of a case: decision 11 declares one only where the output pass's derivative entry points equal finite differences of whole renders, which the photo's moving edge prevents in every case (below).

- **Structure:** `prepare` builds `H⁻¹` and its tangent per slot by forward-mode dual numbers through the same f32 arithmetic, Steps 1 to 10 and `mat3inv`, and passes the four tangent matrices in the uniforms. A slot's derivative of the homogeneous point is its tangent times the original position, which depends on no slot. The kernel's per-pixel function, `warp`, takes it through the projective division and the interpolator's weights by Slang's forward mode, the taps' indices `no_diff`. `ashift_forward_diff` takes the direction's sum of the four; `ashift_backward` dots each slot's forward derivative with dLoss/dOutput (RGB), four forward sweeps rather than reverse mode through the taps' loops, as lens correction's are to.
- **Smoothness:** bicubic (Keys' cubic) is C¹ in the position; bilinear kinks at whole pixels; lanczos's taps jump where a tap's offset crosses 0, darktable's fast sine's slope being 0.987 there, which its norm divides most of.
- **Not differentiated:**
  - the aspect, the focal length and the crop factor (the generic model ignores all three, and a slot is taken by the four above);
  - the margins, which move the extent;
  - the choices;
  - the input image (a gather's reverse mode is a scatter, `port-module`, Spatial modules).
- **Non-smooth spots:** Step 10's corner minimum switching corner; the extent's floor, and the clip offset through `W_out` and `H_out`; positions crossing the bounds' edge, where 0 takes over; the identity band, where the operation leaves the plan; in the specific model `atan`'s clamp and the compressions' floor.
- **`--synthetic`:** the sweep, through a one-instance plan whose input is the sweep image.
- **The whole image's check names no slot** (`ports::gradient_parameters` gives every case none, so `gradient` and `gradient --synthetic` pass, reporting "no gradient port"). Every case's output shows the warped photo's edge, past which a pixel is 0, and so does the sweep's. Moving a slot moves the edge. The pixels it crosses jump between the photo and 0, a term the sum's finite differences see at any step (about the edge's length times its speed, whatever the step) and no per-pixel derivative carries. Measured with the four slots declared, forward and reverse mode agreed per pixel within 2.8e-8 on every case and the sweep where the GPU compiles the two entry points alike. On the RTX 5060 they differ by their own rounding, below. Reverse mode against finite differences of the whole image missed on every case, by 5% to 200%. For test 0018's rotation it gave −3.71e4 against 2.59e4, at a step of 1e-5, the largest that kept every case's extent. A step of 1e-3 moves the extent by a pixel or more for a lens shift or the shear. `ashift-crop`'s margins still show black corners (367,477 pixels), so no case's output lies inside the photo.
- **Checked per pixel instead,** as the golden-tests skill checks a parameter the loss cannot resolve. `the_derivatives_are_finite_differences_inside_the_photo` (`crates/op/ashift/tests/gpu.rs`) holds each slot's forward derivative to central differences of `main`, per pixel and within 1% summed, on a smooth image, wherever the position lies 3 pixels inside the photo. It holds reverse mode to forward mode per pixel, within 2e-6 of the position's speed (|∂x| + |∂y| in pixels, the forward derivative of a coordinate image) times the image's largest sum of R, G and B. A check of the whole image would need a loss that leaves out the pixels a step moves across the edge, or a case cropped inside the photo; both are open.
- **Reverse against forward mode is a matter of f32 rounding,** in units of that speed times the largest sum, not of the derivative. Each entry point sums the taps' terms, a weight's derivative times the speed times a pixel. These terms cancel to a derivative up to 12,000 times smaller than their sum of magnitudes. Against a float64 model of the warp and its bicubic taps, from the uniforms' own f32 inverse and tangents, over the test's 4,826 pixels:

  | GPU | Slot | Forward, reverse against float64 | Reverse against forward | The same, in units of 1 + the derivative |
  | --- | --- | --- | --- | --- |
  | RTX 5060 (Vulkan, driver 595.112.07) | `rotation` | 4.5e-7, 4.8e-7 | 3.7e-7 | 4.6e-6 |
  | | `lensshift_v` | 4.0e-7, 5.4e-7 | 4.0e-7 | 4.3e-5 (180 pixels over 1e-5) |
  | | `lensshift_h` | 3.1e-7, 3.1e-7 | 3.7e-7 | 4.7e-5 (233 pixels over 1e-5) |
  | | `shear` | 4.3e-7, 4.3e-7 | 0 | 0 |
  | lavapipe | every slot | 3.7e-7 to 5.7e-7 | 4e-9 to 5e-9 | 1.4e-7 at most |

  Each entry point is as far from float64 on both GPUs, about ten times f32's epsilon in that unit. Neither derivative is wrong, as one would be by orders of magnitude more. Where a GPU compiles the two entry points alike, as lavapipe does and the RTX 5060 does for `shear`, their roundings coincide. The RTX 5060 compiles `lensshift_v`'s and `lensshift_h`'s differently, so they differ by the rounding itself, up to 1.0e-4 in absolute terms. An example is output pixel (79, 2), `lensshift_v`'s reverse −0.40594 against forward −0.40598, 9e-5 of the derivative. The bound, 2e-6, is the two entry points' worst together, 1.14e-6, with room. A reverse mode dropping a channel misses it thousands of times over. No finite difference enters this comparison, so the steps do not matter to it.

## Golden results

`cases::ASHIFT`: darktable's tolerance (mean ΔE2000 ≤ 0.767, max ≤ 2.3) but for up to three pixels over the max. Each case's size equals darktable's exactly. The references are darktable 5.8.0's.

On the Radeon 780M (RADV, Vulkan), against darktable-cli 5.8.0 from the official Linux AppImage, an x86-64 build:

| Case | Size | Mean | p95 | Max | Over 2.3 | Pixels over | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `ashift`, `-bilinear`, `-lanczos2`, `-lanczos3`, `-v5` | 4085×2752 | 0.0002 to 0.0003 | 0.0012 to 0.0013 | 38.85 to 38.88 | 1 | (404, 2465) | PASS |
| `ashift-crop` | 3595×2559 | 0.0003 | 0.0014 | 0.0291 | 0 | | PASS |
| `ashift-specific` | 4523×2444 | 0.0003 | 0.0013 | 0.0316 | 0 | | PASS |
| `ashift-rotate` | 4685×4207 | 0.0002 | 0.0012 | 47.69 | 3 | (4318, 1741), (1814, 3301), (3536, 3944) | PASS |
| `ashift-xtrans` | 6630×4406 | 0.0001 | 0.0006 | 0.1068 | 0 | | PASS |

**The photo's edge** is where darktable's own pixel turns on the last bit of its arithmetic: a position inside the photo or a hair outside it, where the pixel is 0. Each pixel over is such a position a whole pixel apart. There the x86-64 build, compiled for a baseline without fused multiply-adds and with glibc's functions, rounds the other way from the arm64 build Apertrust follows, and the GPU's fusing of `fma` decides which side the kernel's position falls on. The output's corner (0, 0) of every uncropped case but the rotation alone, where Step 10's offset puts the photo's corner and the position lies a hair below 0 on both axes, no longer turns so: with the index from `floorf` such a position reads the photo's (0, 0), as one a hair above 0 does.

The Apple M4 against 5.8.0's macOS arm64 build, and the RTX 5060, are to be measured; no one order matches every build on every GPU, so the tolerance allows three such pixels a case (decision 127).

**`ashift-crop`'s input** is darktable's input to the module (decision 168): it reads 3877 × 2536 at (0, 66) of the 3908 × 2602 image, and darktable's demosaic renders that region's edge otherwise than the whole image's. On the whole off render its max was 2.03 in row 0, from x 3418 to the last column, whose bicubic taps read the input's rows 67 to 72, a few rows below the region's top. The difference faded row by row, from 9.9e-3 in a channel in row 0 to under 1e-6 from row 3. On the region's render the max is 0.0291 on the Radeon 780M.

**Timing** (`apertrust-golden run`, GPU timestamps, median per render at 10 MP, a pass of `main` plus the region copy where the crop needs one): bilinear 4.0, bicubic 4.5, lanczos2 5.1, lanczos3 10.1 ms. At 61 MP, `apertrust-golden -d perf -d verbose export` of the Sony ILCE-7RM5's (the α7R V's) `7RM5-LosslessCompressedLarge.ARW` with `--add ashift` (test 0018's correction, its parameters set on the instance) shows the following. The warp's passes take 24.8 ms of GPU time over its 6 tiles, 9936×6702 out, bicubic. The export takes 1.20 to 1.36 s and 374 to 404 ms of GPU time, against 0.97 to 1.04 s and 320 ms without the operation, its output 9504×6336. So most of the difference is the later operations' larger image.

**The exit test:** `apertrust-golden pipeline` on the Sony ILCE-7RM5's `7RM5-LosslessCompressedLarge.ARW` and the Fujifilm X-T5's `DSCF0021.RAF` passes as before without the operation (mean 0.001 and 0.001, 0.0000% and 0.0003% over 2.3). With `--add ashift-crop`, both sides crop the raw to its declared image and warp it:

| Raw | Size | Mean | p95 | p99 | Max | Over 2.3 |
| --- | --- | --- | --- | --- | --- | --- |
| ILCE-7RM5, 6 tiles | 8744×6233 | 0.001 | 0.002 | 0.002 | 22.03 | 0.0005% |
| X-T5, 12 tiles | 7110×5068 | 0.001 | 0.002 | 0.003 | 4.64 | 0.0002% |

Both within the exit test's bound (decision 62). Their maxima, 22.03 on the ILCE-7RM5, are not traced.

**At a size** (decision 16): `apertrust-golden pipeline RAW --width 2048 --height 2048 --hq BOOL --add ashift-crop`, against darktable-cli with the same flags, measured without a bound:

| Raw | High quality | Size | Mean | p95 | p99 | Max | Over 2.3 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ILCE-7RM5, 4 tiles | false | 2048×1459 | 0.001 | 0.002 | 0.003 | 0.47 | 0.0000% |
| X-T5, 4 tiles | false | 2048×1459 | 0.002 | 0.003 | 0.006 | 1.26 | 0.0000% |
| ILCE-7RM5, 4 tiles | true | 2048×1459 | 0.001 | 0.002 | 0.003 | 10.75 | 0.0004% |
| X-T5, 12 tiles | true | 2048×1459 | 0.001 | 0.002 | 0.004 | 0.87 | 0.0000% |

Without high quality these are the raws' own numbers at that size without the operation (mean 0.001 and 0.002, max 0.40 and 1.81): the warp runs at the export's scale as darktable's does. Every size is darktable's. The output is `size`'s double floor of the cropped extent, 8744×6233 and 7110×5068 at full size. The stage the warp reads at the export's scale, its `Extent::scaled`, is 2226×1484 on both, which is darktable's `buf_in × scale` truncated there too. So the deliberate difference moves no pixel on these raws. The resample of the warp's input region follows darktable's resample of a region of interest, from the region's corner (`docs/ports/finalscale.md`, The resample); planned from the whole stage it was 0.709 and 0.285 mean, 4.1% and 0.74% of pixels over 2.3. The ILCE-7RM5's maximum with high quality, 10.75, one of 0.0004% of its pixels over 2.3, is not traced, as its maximum at full size is not.

## Test plan

- **Golden cases** (`crates/golden/src/cases.rs`, base curve off in each, since it does not commute with the warp's interpolation), each with these values, in version 4's layout but for `ashift-v5`'s. The values are rotation 1.14, lens shift (vertical) 0.087, lens shift (horizontal) −0.111, shear 0.06, focal length 100, crop factor 1, `orthocorr` 100, aspect 1, generic, crop mode off, margins full:
  - `ashift`: test 0018-perspective-corr on `mire1.cr2`, bicubic, darktable's default;
  - `ashift-bilinear`, `ashift-lanczos2`, `ashift-lanczos3`: tests 0110 to 0112, whose `CONFIG` sets `plugins/lighttable/export/pixel_interpolator_warp`, which the case's `conf` passes to darktable-cli (`--conf`) and its plan reads as the image context's warp interpolator;
  - edited sidecars for what the tests lack:
    - `ashift-crop`, margins cl 0.05, cr 0.93, ct 0.04 and cb 0.97 with crop mode largest area, so the extent's floor and the clip offset;
    - `ashift-specific`, the specific model at 24 mm, crop factor 1.6 and aspect 1.25;
    - `ashift-rotate`, −30° alone, the box's corners outside the photo;
    - `ashift-xtrans`, test 0018's sidecar on `mire1-xtrans.raf`;
    - `ashift-v5`, test 0018's values in version 5's layout;
  - left out, with the cases sub-issue 7 settled on:
    - an original-format crop's margins, which go through the same extent floor and clip offset as `ashift-crop`'s, other numbers in the same arithmetic;
    - the lens shifts at their soft ends, ±1, where the output's box reaches past the horizon and w reaches 0 inside it. `where_w_reaches_0_darktables_pixel_is_0` and `zero_where_w_is_0` cover these without darktable. Their extent with both at an end can run to many times the photo's;
  - `crates/golden/src/ports/ashift.rs` decodes versions 4 and 5 as `legacy_params` migrates them, the toggle, the crop mode and the drawn lines dropped, a unit test holding both to test 0018's values.
- **Tolerance:** `cases::ASHIFT`, `Tolerance::DARKTABLE` (mean ΔE2000 ≤ 0.767, max ≤ 2.3) but for up to three pixels over the max (`Tolerance::over_max`, decision 127). That is because darktable's arm64 and x86-64 builds, and GPUs fusing `fma` differently, put a few positions on the photo's edge on either side of it ([Golden results](#golden-results)).
- **The exit test:** `apertrust-golden pipeline` still passes 27 of 29, the tool off on a new photo.
- **CPU tests** (`apertrust_color::perspective`, `crates/op/ashift`):
  - the homography and its inverse against a flat restatement of darktable's macOS arm64 build on a grid of parameters, including the determinant guard;
  - test 0018's and three other corrections' matrices against the macOS arm64 build's own, from its `__homography` called through `dlopen` at its offset from `distort_transform` in `libashift.so`, by a harness run from the app's layout so its libraries load;
  - `extent`, `input_region`, `forward` and `backward` against darktable's arithmetic, `forward` and `backward` each other's inverse;
  - the identity runs no pass;
  - the insane-data case runs no pass;
  - the crop fit's margins for given controls, every failure path giving full margins and the mode off;
  - the tangents against finite differences.
- **The kernel** (`crates/op/ashift/tests/gpu.rs`, on any adapter, lavapipe in CI):
  - `the_kernels_positions_are_backward`: a coordinate image through bilinear taps gives each output pixel's position, held within 1e-3 pixels to `backward` at scales 1 and 0.5, with the margins' clip offset. The bounds are those of an output region away from the corner, and the input is either the bounds or the whole stage;
  - `the_kernel_is_pixel4c`: an affine inverse with dyadic entries, exact in f32, on seeded noise, each interpolator within 2e-6 of `pixel4c` on the CPU, the interpolation module's own bound. Its positions cover the bounds' edges, the (−1, 0) band and the outside, and the input buffer starts elsewhere than the bounds;
  - `zero_outside_the_bounds`: a rotation of −30° on a white photo, 0 in all four channels past the bounds, white well inside them;
  - `zero_where_w_is_0`: a projective inverse whose dyadic w row is exactly 0 at one output column, 0 in all four channels there, `main` and both derivative entry points finite over every column;
  - `finite_for_zero_negative_and_bright_input`: each interpolator, `main` and both derivative entry points;
  - `the_derivatives_are_finite_differences_inside_the_photo` ([Gradients](#gradients));
  - `neutral_leaves_the_plan`: at the identity, whatever the generic model's focal length, crop factor and aspect, the plan with the operation before a quarter turn prints as the plan without it, keys included, in the export and the viewport.
- **In the engine** (`crates/engine/tests/geometry.rs`):
  - `a_window_wholly_off_the_warped_photo_is_the_exports_corner`, a window of a 45° rotation's corner off the photo, planned and rendered as the export's corner, bit for bit;
  - `a_tiled_ashift_export_equals_the_untiled_one`, Bayer and X-Trans, rotation 3°, test 0018's shifts and shear, the margins cropped, and rotation −20°, both lens shifts −1 and shear −0.2 uncropped, where the horizon crosses the output's top-left 24 × 20 pixels. Those pixels read the photo and lie in every tiling's first tile, as the test asserts. The export is bit for bit the same in tiles of 24 × 20, 37 × 29 and 64 × 1000;
  - `ashift_then_orientation`, the half turn, transpose's and the quarter turn's bits after it, as darktable's buffer flip turns the warped export, bit for bit;
  - `an_export_at_a_size_through_ashift_plans_and_tiles_as_it_runs_whole`, at 0.5, 1/3 and 2, with and without high quality, Bayer and X-Trans, the photo as it is, turned after the warp, and with margins keeping its middle. The warp runs after the resample without high quality and before it with. The stage it reads is at its `Extent::scaled`. Its untiled region is its bounds, which without high quality the resample makes from their start over the scale, truncated. Tiles of half and a third of the output are bit for bit the same;
  - `haze_removal_before_a_cropping_ashift_tiles_at_a_size_as_it_runs_whole`, haze removal before margins keeping the middle, at full size, at 0.5 and 1/3 without high quality and at 0.5 with it. It is told as its window the part of its stage it makes untiled, and its tiled export equals the whole one bit for bit;
  - `the_size_at_a_size_is_the_exports`, the output's size `size`'s of the cropped extent, darktable's double floor, which the export makes;
  - `a_picker_area_maps_through_ashift`, a colour picker's area back through orientation and the warp, each corner both maps' `backward`, and forward again within 1e-3.
- **w at 0:** `where_w_reaches_0_darktables_pixel_is_0` (`crates/op/ashift/src/tests.rs`, [Precision and special values](#precision-and-special-values)).
- **Invariants:** a tool that is off is a no-op (decision 32); finite output for very bright, zero and negative input; the tool's rows ([../tools/rotate-and-perspective.md](../tools/rotate-and-perspective.md#invariants)).

## darktable 5.8.0

The port follows 5.8.0 ahead of the reference release (decision 3), its cases rendered by 5.8.0's darktable-cli. What 5.8.0 changes in the code it reads (`git log release-5.6.2..release-5.8.0 -- src/iop/ashift.c src/common/interpolation.c`):

- **Followed:** `79439b5d81` "Fix dt_interpolation_compute_pixel4c() mirror" and `7e49ff48ec` for `dt_interpolation_compute_sample()`: the index from `floorf`, the taps' own, and the border path from −1, so a position in (−1, 0) reads its taps' pixels mirrored. Built in the shared `apertrust_color::interpolation` and its Slang module, and in the geometry's `taps`.
- **Not followed:** `499769e72f` "ashift: match OpenCL and CPU source coordinate computation", `process`'s homography as `_mat3mulv_fma` ([Deliberate differences](#deliberate-differences)).
- **Not this port's:** `db680f38c2`, `8c67c82bb5` and `ad6eabcf72`, the scaling interpolators and tiled resampling (`docs/ports/finalscale.md`); `b0031b6c03`, `9d2c99816e` and `3e949045dc`, the deferred crop in the GUI; `4a72794c59`, the portrait test for the GUI's labels and fit, from the pipe's final size; `efd77b42de`, the drawn lines' count held to their saved array, the 0.2 follow-up's.

## Open questions

1. [x] **The crop drag's cursor:** settled by decision 124, Freehand rotation's drag inside the crop area, in Original format ([the tool's page](../tools/rotate-and-perspective.md#freehand-rotation)).
2. **How the structure cursors' lines are stored.** Proposed: Vertical's and Horizontal's in `last_drawn_lines`, told apart by darktable's angle rule, Rectangle's corners in `last_quad_lines`, all in the original image's coordinates. Still open: an imported darktable edit with more than two drawn lines of a kind (decision 51), and whether Auto's found lines are ever stored.
3. **A line's drag and history.** darktable adds a history step on each release of a drawn line (`_draw_save_lines_to_params`). Is each drag of a line's end a step of its own, or does it merge into the Apply that follows?
4. [x] **The uncorrected view's command:** settled by decision 124. Each structure cursor is an Adjust photo mode declaring the view `uncorrected`, which the manifest lists and `geometry` reads, through the same `PhotoModeCommand::On` as Freehand rotation's `uncropped` ([Deliberate differences](#deliberate-differences)). Where the structure lines are kept for each photo is settled with the 0.2 follow-up.
5. **Loupe's home:** a row of the tool, as the wireframe draws it, or the Geometry group's settings in the well.
6. **Auto's found lines:** shown on the photo and editable, as darktable's are, with darktable's segment selection (left and right clicks, Shift-drags) and Delete for a focused one, or not shown?
7. **Apply with lines of both kinds.** The wireframe has Vertical's and Horizontal's Apply fit both directions, with all the lines, where the photo holds lines of both kinds: darktable's Fit both, shear included, or rotation and the lens shifts alone?
8. **The label swap's source:** the tool reads the turn after it, Orientation's shown orientation, which is another tool's value; a fact Orientation publishes (decision 107, rule 3) or the photo's context?
9. **Automatic cropping and Crop:** does Largest area write Crop's margins once crop is ported, or crop on its own before Crop, as darktable's does?
10. **Snapping and partial correction** (the wireframe): snapping a dragged end to the nearest edge, Alt turning it off; an amount slider leaving a little convergence. darktable has neither; not in the first pass.
