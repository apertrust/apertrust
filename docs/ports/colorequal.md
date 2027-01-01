# Port spec: color equalizer

Source: darktable (the reference release, commit 20891f6c6f), `src/iop/colorequal.c` `commit_params()`, `_prepare_process()`, `process()`, `_prefilter_chromaticity()` and `_guide_with_chromaticity()`, with the least-squares solve from `src/iop/choleski.h` (`pseudo_solve`). It also uses darktable's recursive Gaussian from `src/common/gaussian.c` and `gaussian.h` (`dt_gaussian_mean_blur`, `dt_gaussian_blur`, `dt_gaussian_blur_4c`, `_compute_gauss_params`). The bilinear resampling is from `src/common/fast_guided_filter.h` (`interpolate_bilinear`). The gamut table and mapping are from `src/common/darktable_ucs_22_helpers.h` (`dt_UCS_22_build_gamut_LUT`, `lookup_gamut`, `gamut_map_HSB`, `soft_clip`). The darktable UCS conversions are from `src/common/colorspaces_inline_conversions.h`. `scharr_gradient` and `deg2radf` are from `src/common/math.h`. The OpenCL path is `process_cl` with `data/kernels/colorequal.cl`. The reference is darktable's CPU path.

Status: ported, in Slang (`crates/op/colorequal`), as an operation with its manifest, schema and `prepare` (`ColorEqual`). Every parameter is ported, with and without the guided filter; nothing is `NotPorted`. The mask displays of darktable (its "show mask" quads) are its GUI's and stay behind. darktable's Gaussian and bilinear resampling are shared, in the colour library (`crates/color/slang/gaussian.slang`, `bilinear.slang`, and `src/gaussian.rs`, `bilinear.rs`). Up to a σ of 1.75, the Gaussian runs as the short blur, the recursion's own impulse response as a filter of a few taps (GPU plan, The Gaussians). The tone equalizer's EIGF is to use them too. The gamut table of darktable UCS is shared as well (`apertrust_color::ucs::gamut_lut`), and colour balance rgb builds it too (decision 65; Choices, 1). It is in `OPERATIONS` with `default_enabled` off (decision 28). Its guide filter's whole-image work freezes through a slow drag upstream, in a scratch layout of its own; its prefilter never does (decision 176; The frozen layout). Checked on one GPU so far.

Golden results (mire1.cr2, 3908×2602, Apple M4, a one-instance plan of the engine):

| Case | darktable test | ΔE2000 mean | p95 | max | over 2.3 | Module effect (mean, p95, max) |
| --- | --- | --- | --- | --- | --- | --- |
| `colorequal` | 0159-coloreq-guided-filter | 0.0000 | 0.0001 | 0.0006 | 0 | 8.149, 24.214, 46.723 |
| `colorequal-no-filter` | 0158-coloreq-no-guided-filter | 0.0001 | 0.0002 | 0.0347 | 0 | 11.325, 40.783, 66.836 |

## Purpose

The colour equalizer changes hue, saturation and brightness by hue, darktable's successor to color zones: eight nodes from red to magenta on each of three curves, so the photographer can turn greens towards yellow, deepen blues or brighten skin.

Algorithmically, each pixel's hue in darktable UCS reads three periodic curves, interpolated through their nodes by radial basis functions. They give a hue offset and gains on saturation and brightness. A guided filter, on by default, first smooths the chromaticity the hue is read from. It then spreads the saturation and brightness corrections over areas of one colour, weighted by saturation so greys and soft edges stay put. The result is gamut-mapped and converted back. Its tool is the Adjust tab's Colour equalizer (`docs/tools/README.md`) in the first pass, on layers too once layers are built (planned, Phase 4).

## Pipeline

- **darktable position:** 41.2 in the v5.0 order (`v50_order`), after colorbalance (41.0), before color balance rgb (41.5); the same in v3.0, where tests 0158 and 0159 run it (their sidecars' `iop_order_version` 2). A scene-referred colour module before the tone mappers.
- **Apertrust slot:** working space 41.2, darktable's place and number: after rgb primaries (28.9), before colour balance rgb (41.5) (decision 22; `docs/engine.md`, Order).
- **Domain:** scene-referred. darktable's description: "linear, RGB, scene-referred" in, "quasi-linear, RGB" processing, "quasi-linear, RGB, scene-referred" out.
- **Input and output:** working RGB, linear Rec2020 (`default_colorspace` is `IOP_CS_RGB`). The kernel converts to XYZ D65 through the working profile and CAT16 (`XYZ_D50_to_D65_CAT16 · matrix_in`), then darktable UCS, and back (`matrix_out · XYZ_D65_to_D50_CAT16`), with `WorkingProfile::linear_rec2020`'s matrices. Alpha passes through.
- **Assumes earlier modules:** none; white balance and colour calibration make its hues meaningful.
- **Layer support:** yes. The whole-image passes see the operation's whole input, as darktable's module processes its whole region before blending; a layer's mask (Phase 4) blends the output.

## Operation

| Manifest field | Value |
| --- | --- |
| `id` | `colorequal` |
| `version` | 1 |
| `slot` | working space, 41.2 |
| `domain` | scene |
| `layers` | true |
| `differentiable` | true: `colorequal_backward` and `colorequal_forward_diff`, the derivatives of `main`, the pass that writes the output (Gradients) |
| `radius` | 0: the guided filter's passes see the whole image (`PassKind::Reduction`, decision 15's whole-image kind under its code name), and `main` reads only its own pixel and scratch |
| `default_enabled` | false (decision 28) |
| `provenance` | darktable, commit 20891f6c6f; the sources above |

`tiles_whole_image_passes` is true: the one pass that reads the input, `sample`, writes exactly the pixels of the tile it runs in, at their place in the whole image (Neighbourhood and scale).

## Parameters

darktable params version 4, 128 bytes: `threshold`, `smoothing_hue`, `contrast`, `white_level`, `chroma_size`, `param_size` (floats), `use_filter` (gboolean, 4 bytes), the 24 nodes (floats), `hue_shift` (float). The schema (version 1) has darktable's field names, in its order, with its introspection's ranges and defaults; `Settings::default` holds them, and a test checks the schema against it.

| Name | darktable field | Type | Range | Default | Meaning | Owner |
| --- | --- | --- | --- | --- | --- | --- |
| `threshold` | `threshold` | float | 0 to 0.3 | 0.1 | "saturation threshold": the saturation weights' inflection, `−0.015 + 0.3 · (5 · threshold)²`, 6% at the default | Colour equalizer: Saturation threshold |
| `smoothing_hue` | `smoothing_hue` | float | 0.05 to 2 | 1 | "hue curve": the hue curve's sharpness, its basis width `π / smoothing_hue` | Colour equalizer: Curve smoothing |
| `contrast` | `contrast` | float | −1 to 1 | 0 | "contrast": the saturation weights' steepness, `60 + 40 · contrast` | Colour equalizer: Threshold sharpness |
| `white_level` | `white_level` | float | −2 to 16 | 1 | "white level", in EV: the luminance `2^white_level` whose L* is UCS's white | Colour equalizer: White point |
| `chroma_size` | `chroma_size` | float | 1 to 10 | 1.5 | "hue analysis radius", pixels at full resolution: the prefilter's σ is half of it | Colour equalizer: Hue radius |
| `param_size` | `param_size` | float | 1 to 128 | 1 | "effect radius", pixels at full resolution: the guide's σ is half of it | Colour equalizer: Effect radius |
| `use_filter` | `use_filter` | boolean | | true | "use guided filter" | Colour equalizer: Follow colour areas |
| `sat_red` … `sat_magenta` | `sat_red` … | float | 0 to 2 | 1 | The saturation curve's eight nodes, gains (1 none) | Colour equalizer: Saturation tab |
| `hue_red` … `hue_magenta` | `hue_red` … | float | −180 to 180 | 0 | The hue curve's eight nodes, offsets in degrees | Colour equalizer: Hue tab |
| `bright_red` … `bright_magenta` | `bright_red` … | float | 0 to 2 | 1 | The brightness curve's eight nodes, gains (1 none) | Colour equalizer: Lightness tab |
| `hue_shift` | `hue_shift` | float | −23 to 23 | 0 | "node placement", degrees: every node's hue moved by it | Colour equalizer: Range shift |

The nodes sit at hues `k · 45° + hue_shift + 20°` in darktable UCS, red first (`ANGLE_SHIFT`: sRGB red lies at 20°).

## Parameter versions

| Version | Change | Migration (`legacy_params`) |
| --- | --- | --- |
| 1 | No `hue_shift`, 124 bytes; the threshold's inflection was 0.1 | `hue_shift` 0 |
| 2 | `hue_shift` | the threshold 0.024; every saturation and brightness node `1 + 0.75 · (v − 1)` (their sliders' range grew by 4/3); `hue_shift` not copied |
| 3 | | the threshold raised by 0.1; `contrast = −5 · max(0, threshold − 0.024)`; `hue_shift` not copied |
| 4 | current | |

Both tests are version 1. In darktable, migrations from version 2 copy all but the struct's last field, so from version 2 on they leave `hue_shift` uninitialised, whatever `malloc` returns (a darktable bug). From version 1, `legacy_params`' first step writes 0 into a block the third step's `malloc` most likely reuses. `ports/colorequal.rs` migrates version 1 with `hue_shift` 0, which the golden cases confirm (a mean of 0.0001). It reads version 4 as it is, and refuses versions 2 and 3, which no case holds and whose migration is undefined.

## Setup on the CPU (`commit_params`, `_prepare_process`)

`prepare` (`crates/op/colorequal/src/setup.rs`) computes, with `s` darktable's `roi_in->scale / piece->iscale`, the pipe's scale, 1 in an export:

1. **The curves** (`commit_params`, `_periodic_RBF_interpolate`): for each of the three, a periodic interpolation through its eight nodes by radial basis functions, `φ(d) = exp(Σ_{l<m} exp(−l²/c) · cos(l · |d|))` with `m = ⌈3√c⌉` terms. The 8×8 matrix of `φ` between nodes is solved for the weights by `pseudo_solve` (the normal equations, Choleski-Banachiewicz, triangular descent and ascent, all f32; where it fails darktable leaves the nodes as the weights). The table is the weighted bases at 512 hues from −π. `c` is π for saturation and brightness, `π / smoothing_hue` for hue, whose nodes are in radians. Saturation and brightness are clipped at 0. At the defaults the curves through eight 1s dip to 0.99854 between the nodes (Tool binding notes).
2. **The gamut table** (`dt_UCS_22_build_gamut_LUT`): the working gamut's boundary in darktable UCS, its colourfulness squared per hue, 512 entries, from the working space's RGB to XYZ D65; built once in `apertrust_color::ucs::gamut_lut`.
3. **The saturation weights** (`_init_satweights`): 8193 entries of `1 / (1 + exp((−60 − 40 · contrast) · i / 8192))` for `i` from −4096 to 4096, computed in double and stored as f32, as darktable's static table.
4. **The values** (`_prepare_process`): `white = Y_to_dt_UCS_L_star(2^white_level)`; `sat_shift = −0.015 + 0.3 · (5 · threshold)²`; `max_brightness` the largest brightness node, at least 1; `bright_shift = sat_shift + 0.01 · max_brightness · min(5, √param_size)`; `gradient_amp = 4 · √max_brightness · s²`; the σ of the prefilter `0.5 · chroma_size · s`, of the guide `0.5 · param_size · s`, of the saturation's blur and of its gradient's `max(0.5, s)`.
5. **The grids** (`_get_scaling`): each guided filter downsamples by `max(1, min(4, ⌊σ − 1.5⌋))`, its grid `(int)(width / scaling)` across and down, its Gaussians' σ `max(0.2, σ / scaling)` on it; darktable calls a grid smaller than the image `resized`.
6. **The feathering**: the prefilter's `10⁻⁵`, the guide's `10⁻⁶`.

## Per pixel and over the image (`process`)

With `in` the module's input, darktable's steps:

1. **STEP 1**: per pixel, `XYZ = M_in · rgb`, xyY (`dt_D65_XYZ_to_xyY`, negative XYZ clipped to 0), the chromaticity `UV = xyY_to_dt_UCS_UV` and `L* = Y_to_dt_UCS_L_star(Y)`. Also per pixel, the saturation `(max − min) / max` of the channels (0 where `max` or `max − min` is under `NORM_MIN`). Then the saturation blurred (`dt_gaussian_mean_blur`, σ `max(0.5, s)`).
2. **STEP 2, the prefilter** (`_prefilter_chromaticity`, with the guided filter): a guided filter of UV by itself on its grid. The steps are:
   - the covariance `[[UU, UV], [UV, VV]]` of the (downsampled) UV, both blurred;
   - the covariance finished (`cov −= mean · mean`);
   - `a = cov · (cov + ε I)⁻¹` (0 where the determinant is within `4 · FLT_EPSILON` of 0) and `b = mean − a · mean`, both blurred and upsampled;
   - each pixel's UV mixed towards `a · UV + b` by the weight of its blurred saturation less `sat_shift`.

   Where the grid is the image, darktable blurs UV in place, so the mix starts from the blurred UV.
3. **STEP 3**: per pixel, `JCH` from `L*`, `white` and the (prefiltered) UV (`dt_UCS_LUV_to_JCH`), HSB (`dt_UCS_JCH_to_HSB`), which darktable writes to its output buffer. With the filter, the saturation's gradient (`scharr_gradient` of the blurred saturation, clamped one pixel inside the image's edges), `gradient_amp · max(0, g − 0.02)²`, replaces L*. Where the chroma is above `NORM_MIN`, the corrections are the hue curve at the hue, the saturation curve at the hue, and the saturation times the brightness curve less 1; otherwise 0, 1 and 0.
4. **STEP 4, the guide** (`_guide_with_chromaticity`, with the filter):
   - the saturation's gradient blurred (σ `max(0.5, s)`);
   - on the guide's grid, the (downsampled) UV, the corrections and the brightness correction, the UV's covariance and its correlations with the saturation and brightness corrections, all blurred, the brightness correction at a tenth of the σ;
   - the covariance and correlations finished, `a` and `b` as above with the correlations in place of the covariance, both blurred and upsampled;
   - then per pixel the saturation correction `1 + (a₀ · UV + b₀ − 1) · w(sat − sat_shift)` and the brightness correction `(a₁ · UV + b₁) · (1 − clip(gradient)) · w(sat − bright_shift)`.

   Where the grid is the image, darktable blurs UV and both corrections in place, so the hue correction ends blurred too and the filter applies to the blurred UV.
5. **STEP 5**: per pixel, `H += hue correction`, `S = max(0, S · (1 + 2 · (saturation correction − 1)))` and `B = max(0, B · (1 + 8 · brightness correction))`. The saturation is soft-clipped at constant brightness from 0.8 of the gamut boundary at that hue and lightness (`gamut_map_HSB`). Then HSB goes to XYZ D65 (`dt_UCS_HSB_to_XYZ`) and back to working RGB.

**In the kernel** (`crates/op/colorequal/slang/colorequal.slang`): without the filter, `main` alone does steps 1, 3 and 5 per pixel. With it, `sample` writes each pixel's UV, saturation and lightness into scratch laid out as the whole image at the pipe's scale. The Gaussians run as the short blur up to a σ of 1.75, and above it as line passes, one invocation per column then per row, each walking its line as darktable's loop does (the shared `gaussian.slang`; GPU plan, The Gaussians). `main` recomputes each pixel's lightness from its input, bit for bit what `sample` wrote, reads its prefiltered UV and guided corrections from scratch, and does step 5.

## GPU plan

Every pass is `[numthreads(16, 16, 1)]` but the recursion's row passes, `[numthreads(32, 1, 1)]`, and the short blur's two passes, `[numthreads(64, 4, 1)]` (below). With the filter, `prepare` gives, in order (33 passes for darktable's defaults on mire1, 37 for test 0159). Each blur is the short blur's passes or the recursion's, by its σ (The Gaussians):

| Pass | Kind | Size | Reads | Writes |
| --- | --- | --- | --- | --- |
| `sample` | whole-image | the operation's input | the pixel | UV, saturation, L* at its place |
| the saturation's blur | whole-image | the image | the saturation | the saturation, blurred |
| `prefilter_init` | whole-image | the prefilter's grid | UV | its grid's UV and covariance products |
| 3 blurs | whole-image | the prefilter's grid | the grid's UV, P1, P2 | the same, blurred |
| `prefilter_coefficients` | whole-image | the prefilter's grid | the grid | `a` (P1, P2), `b` (C1) |
| 3 blurs | whole-image | the prefilter's grid | `a`, `b` | the same, blurred |
| `prefilter_apply` | whole-image | the image | UV, the grid, the saturation, the weights' table | UV |
| `corrections_pass` | whole-image | the image | UV, L*, the saturation, the curves and weights | the corrections, the saturation's gradient (over L*), the two saturation weights |
| the gradient's blur | whole-image | the image | the gradient | the gradient, blurred |
| `guide_downsample` (where the guide does not blur in place) | whole-image | the guide's grid | the corrections | their grid copy |
| `guide_init` | whole-image | the guide's grid | UV, the corrections | the grid's UV, covariance and correlations |
| 7 blurs | whole-image | the guide's grid | the grid's buffers | the same, blurred, the brightness correction at σ / 10 |
| `guide_coefficients` | whole-image | the guide's grid | the grid | `a`, `b` |
| 3 blurs | whole-image | the guide's grid | `a`, `b` | the same, blurred |
| `guide_apply` | whole-image | the image | the UV it applies to, `a`, `b`, the weights, the gradient | the saturation and brightness corrections |
| `main` | per pixel | the image | the pixel, UV and the corrections at its place | the pixel |

**The Gaussians.** Each of darktable's `dt_gaussian_mean_blur` calls runs one of three ways, by its σ on its grid (`blurs` in `setup.rs`):

- **Up to σ 1.75, the short blur**: the recursion's own impulse response, cut where the weight left on both sides is below 1e-7, about f32's precision near 1 (`apertrust_color::gaussian::short_blur_weights`). Its radius is 2 at σ 0.25, 5 at 0.5, 8 at 0.75, 11 at 1 and 19 at 1.75. The recursion's tails are heavier than a sampled Gaussian's, so it needs about twice a sampled Gaussian's radius. Each value read is clamped to ±10⁹, as the recursion clamps it. darktable's recursion starts each line as if its edge pixel repeated for ever, so the short blur clamps each line's reads to its edge pixel. It is then darktable's blur up to f32's rounding: within a few ulps of the f32 recursion, on images with hard edges, some narrower than the radius, at σ 0.02 to 1.75 (`crates/color`'s tests).
  - **Up to radius 4**, one pass of 16 × 16 tiles (`short_tile1`, `short_tile2`, `short_tile2x2`, `short_tile2x3`). It blurs the tile's columns, widened by the radius on both sides and clamped to the grid's edge, into workgroup memory, then the rows from there. Its stage is sized for radius 4, 16 × 24 values: 3 KiB for float2 and 1.5 KiB for float. Every element is written before the barrier, those a smaller radius leaves unread with 0 (decision 80). Each tile blurs its halo's columns again, so above radius 4 the tile loses to two passes: at radius 11 it is about twice as slow.
  - **Above radius 4**, two passes (`short_columns*`, `short_rows*`), in workgroups of 64 × 4, so that each read covers 64 neighbours in a row: down the columns into a free buffer, then along the rows back.
  - A radius of 0 with a weight of 1, below a σ of about 0.08, changes nothing and runs no pass.
- **Above σ 1.75, darktable's recursion** (`blur_columns*`, `blur_rows*`), each line walked by one invocation: down the columns into a free buffer, then along the rows back.

The short blur hands over to the recursion with no jump. At σ 1.75 the two give the same output within f32's rounding, and the step from the short blur at 1.75 to the recursion at 1.76 is no larger than the steps between neighbouring σ on either side (a test). The rule is the σ on the grid at the pipe's scale, so a view takes the short blur wherever the export at its scale does. At darktable's defaults at full size, every σ is 1 or less, so no blur runs the recursion. Test 0159's guide, σ 3.125 on its grid a fourth of the image, does. At the viewport's scale at Fit, 0.36 for mire1, every blur of both is the short blur, test 0159's guide at σ 1.52 and radius 16 in two passes.

**Free buffers.** The short blur reads one buffer and writes another. So `prepare` plans where each buffer's contents are at each pass (`Places` in `setup.rs`). A buffer is free before the contents a pass writes there, and after their last read. The tile writes the blur into a free buffer, and the passes after bind the blurred contents there; the two passes write a free buffer and come back. Float2 contents of one σ are blurred two or three to a pass (`*x2`, `*x3`), as many as there are free buffers for, and otherwise one at a time. Contents move only into a free buffer at least as large as their own, so the short blur takes the recursion's buffers and adds none (a test over 36 plans). At darktable's defaults, where both grids are the image, the prefilter's six blurs run three to a pass. The guide's first six run one at a time, since only one float2 buffer is free then, and its last three two and one. A second test runs each plan on values instead of pixels: every pass must read the latest value of what it binds, blurred as often as darktable blurs it.

**The recursion's row passes are staged through workgroup memory.** A column pass's invocations, a column each, read neighbouring addresses, which the GPU coalesces; a row pass walked the same way, a row each, reads addresses a row apart, which it cannot. So `blur_rows2` and `blur_rows1` take 32 rows a workgroup, 16 values of each at a time. The chunk is loaded across the workgroup, coalesced. Each invocation walks its own row through it. The chunk is then stored across the workgroup, the anticausal sweep loading the causal sums back to add to them. Each row's sums are `dt_gaussian_blur()`'s in its order, so the output is the same, bit for bit. A row pass uses 8.5 KiB of workgroup memory for float2 and 4.25 KiB for float, each element written before it is read (decision 80), every barrier outside the walks' branch.

One run (decision 15): `sample` reads the input, every later whole-image pass only scratch. The scratch holds:

- the image's UV, corrections and weights (float2);
- saturation, L* and brightness correction (float);
- one more buffer, free at first, for the Gaussians' columns or the short blur's output;
- the grids' buffers, `GRID_UV`, `P1`, `P2`, `C1`, `C2`, each float2, the 4×2 covariance, correlations and coefficients in float2 halves as the line passes need (decision 15);
- the guide's corrections on its grid, where it does not blur in place.

It takes 84 bytes a pixel where both filters blur in place (darktable's defaults), and about 77 with test 0159's downsampled guide: 0.85 GB for mire1, 5.1 GB at 61 MP, beside the operation's input and output. The short blur adds nothing to it (Free buffers). Each pass binds at most eight storage buffers (`setup.rs`'s test). The passes' uniforms hold only what they read (decision 15). The prefilter's hold neither the curves nor the effect radius (a unit test). Every parameter but the node placement's effect through the curves feeds some whole-image pass, so a change of any reruns the filter, and only `main`'s gradient slots' values are its own.

Without the filter, there is one per-pixel pass, `main`, binding three 16-byte placeholders where the guided `main` reads its scratch. So both end in the same entry point with the same bindings, and the derivative entry points serve both, as local contrast's two modes do.

## The frozen layout

During a slow slider drag of a tool before it, the colour equalizer keeps the results of its guide filter's whole-image work from the gesture's first frozen step. Each later step reruns only its other passes (decision 176). `prepare` marks these passes `Pass::frozen_in_drag`, the same in both layouts:

- **Frozen:** `guide_coefficients`, the blurs of its `a` and `b`, the blurs of the means of the guide's correlations, and `guide_downsample`. `guide_init` and the blur of its mean of the chromaticity freeze only where the guide does not blur in place.
- **Rerun:** `sample`, the saturation's and the gradient's blurs, the whole prefilter (`prefilter_init`, its blurs, `prefilter_coefficients` and `prefilter_apply`), `corrections_pass`, `guide_apply` and `main`. Where the guide blurs in place, `guide_init`, the blur of its mean of the chromaticity and the blurs of the image's own corrections rerun too.
- **Why the prefilter never freezes:** it is a guided filter of the chromaticity by itself, so it smooths the image itself, not a correction derived from it. Its `b = m − a·m` holds the local mean chromaticity `m`. In flat areas the covariance is far below ε (`chroma_feathering`, 10⁻⁵), so `a` is close to 0 and the output close to `b`. Frozen, `b` would keep the first frozen step's colours, and a drag of White Balance or Colour Calibration would change only the textured areas until the release. Rerunning its coefficients and the blur of its `a` and `b` costs about 1.4 ms of the colour equalizer's 8.8 ms on the RTX 5060 at 2400×1600 (Time).
- **Why less of the guide in place:** a guide that blurs in place applies its coefficients to the blur of the chromaticity, which `guide_init` copies, not to the chromaticity itself (Neighbourhood and scale). The decision asks that a frozen step's picture follow the drag, its coefficients applied to the current guide, so those passes rerun. In place, the guide's blur of the hue correction is the hue correction `main` applies, and `guide_apply` writes the saturation correction beside it in the same buffer, so that blur reruns as well. So does the brightness correction's, in the buffer `guide_apply` writes the new brightness correction into.
- **What the frozen guide does to a change of colour:** its `b` holds the first frozen step's corrections, so a frozen step applies them to the new colours. At darktable's defaults the curves correct nothing, and a frozen step after a change of colour is within a ΔE2000 mean of 0.016 of the exact render. With a steep hue curve the frozen guide filter does not follow a Hue drag. Test 0159's curve turns steeply near the synthetic raws' colours: a custom light's hue turned 90° leaves a mean of 5.5 and at most 7.3 (`tests/drag_freeze.rs`), more than the 3.7 the turn itself moves the exact render. After a white balance that moves it 10.8, the frozen step is 3.3 from it, 3.7 at most. **Open:** whether the guide filter reruns through a drag of colour. On `mire1.cr2` at darktable's defaults, a drag of White Balance's red coefficient from 2.2 to 2.8 ends 0.015 from the release, 0.090 at most; with the prefilter frozen it would end 5.7 from it, 13.9 at most.
- **A blur of several contents** in one pass (`*x2`, `*x3`) freezes only where every one of them does.
- **How many:** at darktable's defaults, 7 of the 23 passes freeze at mire1's Fit, a 1424×949 frame, and 13 of 33 at full size; with test 0159's settings, 12 of 25 at Fit and 22 of 37 at full size.

**The layout.** With `ImageContext::drag_freeze`, `Places` lays the same passes out with other scratch bindings, the short blur's groups taken from the ordinary layout. A buffer that holds a frozen pass's result when a pass not frozen reads it is kept: no later pass writes it or takes it as free. A frozen pass takes for new contents only a buffer that no pass not frozen writes. A blur that may not write its result back where it read it moves it to a free buffer. So a frozen step finds every frozen result where the full render left it. With `drag_freeze` false, `prepare` gives the ordinary layout, unchanged.

**Memory.** At darktable's defaults, where both filters blur in place, the frozen layout takes 124 bytes a pixel against the ordinary 84, so 40 more. That is about 154 MB at 2400×1600 and 54 MB at mire1's Fit. The guide's coefficients stay apart from its working buffers and from the prefilter's, which the rerun passes write. With test 0159's settings it takes 5.3 bytes a pixel more at Fit (78.2 to 83.5) and 2.5 more at full size (77.25 to 79.75).

**Time.** An Exposure drag of `mire1.cr2` at 2400×1600 at darktable's defaults with Follow colour areas on (`-d perf preview FILE --changes 20 --change exposure.exposure=0:1`), by the frozen cost `preview --change` prints beside the exact one. On the RTX 5060 a frozen step would take 8.1 ms against 10.3 exact. The colour equalizer's passes take 8.8 ms of the exact step, a label's time split evenly between its dispatches: the guide's frozen passes take about 2.2 ms, and the prefilter's coefficients and the blur of its `a` and `b`, which rerun, about 1.4 ms. Both are within decision 132's budget, so that drag freezes nothing. On the Radeon 780M it is 49 to 58 ms against 61 to 74, still past the budget: such a drag is lowered, and frozen too only where freezing lowers it less (decision 176, The choice). The M4's is not measured with this layout.

## The zoomed interim

While a zoomed detail's round runs, the session first shows an interim frame (decision 99; [engine.md](../engine.md#the-zoomed-view)). Its round's results are taken from the fitted pipeline's, resampled to the detail's scale. With the guided filter, `prepare` declares an interim for the three buffers `main` reads (`Scratch::interim`):

- the prefiltered chromaticity, UV, `Interim::Resample` with 2 channels;
- the hue and saturation corrections, with 2 channels;
- the brightness correction, with 1.

Each is a grid of the whole image at the pipe's scale, so the engine resamples it bilinearly from the fitted grid to the detail's. Every other buffer is the filter's own working space, which `main` never reads, and keeps `Interim::None`. Without the filter there are no whole-image passes and no round, so nothing is declared.

The interim differs from the exact frame where the filtered chromaticity or the corrections change faster than the fitted grid can hold them, at colour edges, which come out softer. That difference is measured as ΔE2000 against the exact frame of the same change, over the rendered region with its margin. The change is an exposure change done, with the colour equalizer moved off its defaults: green hue 30, blue saturation 40, red saturation −50 and white point 1.5. On the session tests' synthetic photos, 84×62, at 100%, 57% and 50%, upright and with a quarter turn, the mean is at most 0.02 and the largest at most 0.13 on the Bayer photo, and 0.49 and 4.79 on the X-Trans one. On the 7R IVA's 61 MP photo on the M4, 3072×1920 at 57% and at 100%, the mean is 0.67 and 0.72, the 99th percentile 2.9, the largest 19.0 and 12.2, and 2.6% of the pixels are over 2.3. Those two frames were written as 16-bit PNGs by a one-off patch to `preview --zoom` and read by `apertrust-golden compare`.

`the_interim_stays_within_its_bound_of_the_exact_frame` (`crates/engine/src/session/tests/interim.rs`) holds the synthetic photos to a mean of 0.6 and a largest of 6.0, a quarter over the largest measured.

## Neighbourhood and scale

- **Neighbourhood radius or reach** (decision 13): where a Gaussian takes the recursion, every pixel depends on its whole row and column, and the guide's on the whole grid; the short blur, darktable's defaults' at every scale, does not (below). Without a declared reach it is the whole image: the guided filter is whole-image passes, and the reach is 0 (the manifest's radius 0, the default of the planned `Operation::reach`). Where every Gaussian is the short blur, a direct sum within its radius, the guided filters' results at a place reach only a bounded distance. `Operation::whole_image_reach` (decision 99) declares that distance, `whole_image_reach` in `src/setup.rs`, so a zoomed round runs area by area, the part the detail reads first. It sums each chain of blurs and grid steps: the saturation's blur, the prefilter's two blurs on its grid, the gradient and its blur, and the guide's two blurs on its grid. A grid smaller than the image counts each of its cells as its downsampling and one more pixel, and adds three cells for its downsampling's and upsampling's nodes. That is 26 pixels at darktable's defaults at 100% and 14 at 57%. Its held results, the three buffers `main` reads, stay laid out as the whole image. A `store` pass writes them only in the area, from working scratch laid out as the area's window, the area grown by the reach; its grids keep the whole image's cells over the window. Where any Gaussian takes the recursion, whose every value depends on its whole line, as test 0159's guide does at 100%, it answers `None` and the round covers the whole image. In darktable, `tiling_callback` asks for an overlap of `16 + max(chroma_size, param_size)` ("safe feathering"), so darktable's tiled result differs from its untiled one near tile edges. It tiles only when memory runs short, and the golden renders do not tile.
- **Scale dependence:** darktable scales every σ by `s` (`hue_sigma`, `par_sigma`, and `max(0.5, s)` for the saturation and its gradient), `gradient_amp` by `s²`, and derives each grid's downsampling from its scaled σ. Apertrust follows the scaled σ at every pipe's scale, unrounded, as darktable does: no rounding to whole pixels enters until the grid's downsampling, which keeps darktable's (decision 15).
- **What Apertrust computes at each scale** (decision 15; principle 2): the guided filter over the whole image at the pipe's scale, in every pipe. One choice is not darktable's at a smaller scale: **whether a filter blurs in place.** In darktable, where a grid is not downsampled, the image's own UV and corrections are blurred in place. The code makes this a behaviour: the prefilter then mixes towards the blurred UV, and the guide blurs the hue correction and applies to the blurred UV. Its export takes that path only for a σ under 3.5 pixels at full resolution. Its preview, with σ scaled down, takes it at larger radii too. Test 0159's effect radius of 25, downsampled by 4 in the export, is in place below a scale of about 0.28, where the hue correction, ±45° on that test, becomes a blur of itself. Apertrust takes the in-place choice from the export's σ, at full resolution, and the grid's geometry from the pipe's (`Grid::scaled`), so a view at 1/4 or 1/8 does the export's processing at its scale. At scale 1 it is darktable's exactly. This is decision 15 (3)'s rule for every port. A branch darktable takes on a length scaled to the pipe follows the full-resolution length, as darktable-cli's export does at any size. A size derived from the scaled length keeps darktable's derivation at the pipe's scale. On test 0159 the viewport's gap is a mean of 0.81 ΔE2000 at 1/4 and 0.62 at 1/8 (Results), where darktable's preview's choice would leave 1.86 and 1.32.
- **Tile overlap needed:** none for `main`.
- **Tiling in Apertrust:** the colour equalizer opts in to a first round of tiles (`Operation::tiles_whole_image_passes`, decision 15). `sample`, the one pass that reads the input, writes the tile's own pixels at their place in the whole image; every filter pass then runs once over the whole scratch, and the second round's `main` reads it. Without the filter, there are no whole-image passes and `main` tiles as any per-pixel pass. `a_tiled_export_with_the_colour_equalizer_equals_the_whole_one` (`crates/engine/tests/tiles.rs`) holds a tiled export bit-identical to the whole one, in two rounds, at darktable's defaults and with test 0159's radii and curves.
- **lavapipe's 128 MiB binding:** every image-shaped scratch buffer binds whole, the float2 ones at 8 bytes a pixel. So above about 16.8 MP (2²⁴ pixels) no tile plan fits lavapipe's binding, and an export with the guided filter is refused (`auto_tile`, `ExportError::NoTiles`), as bloom's is above 33.5 MP. So is the 100% view above 16.8 MP. Decision 15's strips cannot lift it alone: the per-pixel passes over scratch could bind windows, but a column's recursion walks the whole column in darktable's order. The refusal is accepted, an exception on decision 7's list (decision 15). The remedy is decision 7's transposed line passes after a block transpose, with darktable's sums unchanged.
- **Region-of-interest changes:** none (darktable's defaults).

## Precision and special values

- **fp64 in darktable:** only the saturation weights' table, computed in double and stored as f32; `prepare` computes it in f64 too. Everything else is f32 in darktable and in the port.
- **`-ffast-math`:** darktable's release builds compile with it (`colorequal.c` itself leaves `extra_optimizations.h` out, "results in crashes"), which may reorder the solve's sums and the bilinear's divisions, and makes `scharr_gradient`'s `dt_fast_hypotf` `√(x² + y²)`, which the kernel computes. Nothing magnifies these last bits; the cases' means are 0.0000 and 0.0001.
- **The curves' solve** runs in Rust's f32 in darktable's order; Rust's `exp` and `cos` may differ from the C library's by an ulp, which the tables carry into values well under the cases' rounding.
- **Divisions:** UCS's divisions are the colour library's, guarded as darktable's (`FLT_MIN`); the white's L* is above 0 for any white level; `soft_clip` at a zero-width boundary returns the boundary, as darktable's arithmetic does through an infinity; the 2×2 inverse is 0 where darktable's determinant test fails, as darktable sets it.
- **The short blur** (GPU plan, The Gaussians) is darktable's recursion up to f32's rounding, both of them sums of the same response. On images with hard edges at values up to 5, it is within 2.4e-6 of the f32 recursion, and within 1.5 times the f32 recursion's own distance from the recursion in f64, or 1.5e-6 where that is smaller. The cases' ΔE are those of the recursion at every σ.
- **NaN and infinity:** darktable checks for neither. The Gaussian clamps every value it reads to ±10⁹, darktable's `dt_gaussian_mean_blur` bounds, so an unbounded value cannot run along a line. **A guard, not darktable's: each input channel is bounded at ±10³⁰** (`MAX_INPUT` in `sample` and `main`), so no infinite pixel reaches the colour maths; it changes no finite value a photo has. Output stays finite for black, 10⁻³⁰, negative, 10⁶ and saturated input at every parameter's ends (a GPU test).
- **Small images:** darktable's gradient reads outside an image under three pixels across or down, and its grid of `(int)(width / scaling)` can be 0 wide. The kernel clamps the gradient's neighbours to the image, and the grid is at least one pixel. Neither changes an image of three pixels or more.

## CPU and OpenCL differences in darktable

- **The saturation's gradient's square**: OpenCL's `process_data` computes `gradient_amp · k · k`, the CPU `gradient_amp · (k · k)`, a last bit; the port follows the CPU.
- **The Gaussian** on OpenCL is `dt_gaussian_blur_cl_buffer`, the same recursion in another order of work; not compared.
- Everything else, the in-place blurs included, is the same on both paths. The port follows the CPU path; the references are rendered on the CPU.

## Deliberate differences

- **The in-place blurs at smaller scales follow the export's σ** (Neighbourhood and scale): principle 2's same processing at each scale, not a departure from darktable's export, where the scale is 1.
- **The Gaussians up to σ 1.75 run as the short blur** (GPU plan, The Gaussians), the recursion's own response as a short filter instead of its walk along each line. It is an fp32 redesign within the cases' tolerance, which decision 63 counts as no departure.
- **`lookup_gamut`'s branch for a hue on an entry is gone**, as in colour balance rgb: its weight is 0 there, so no value changes, and Slang's backward pass would recompute it.
- **`main` reads the three curves for every pixel and then chooses**, where darktable reads them only above the neutral threshold (`C > NORM_MIN`). A branch around the reads would let Slang's backward pass, recomputing the chroma, read table entries the forward pass never saved (the `slang-kernels` trap). The outputs of both cases are bit-identical to the branching kernel's.
- **The colour library's JCH to xyY takes its white as a constant**, so `main` passes J and C already multiplied by the white and a white of 1. These are darktable's own products, `J · L_white` and `C · L_white`, so no value changes, and the white level's derivative reaches them.
- **Version 1's migrated `hue_shift` is 0** where darktable leaves it uninitialised (Parameter versions).
- **Guards:** inputs bounded at ±10³⁰; the gradient's neighbours and the grids' sizes for images under three pixels (Precision). None changes an image a photo makes.
- **The gradient slots' derivative tables** (Gradients), which change no value.

## Choices

1. **darktable's Gaussian, bilinear resampling and UCS gamut table in the colour library** (decision 65): the colour equalizer is the second port to call `dt_gaussian_blur` and `interpolate_bilinear`, after the tone equalizer's EIGF. It is also the second to build `dt_UCS_22_build_gamut_LUT`, after colour balance rgb. Decision 65 rules out copies once a second user exists. So the earlier copies move onto the shared ones, with the same names, in planned refactoring that leaves the golden cases bit for bit unchanged:
   - the EIGF's: built for its Rust Gaussian and `Deriche`, which `apertrust_color::eigf` takes from `gaussian`. Planned for its kernel's bilinear taps and Deriche recursion in `crates/color/slang/eigf.slang` and its Rust bilinear resampling, which are to call `gaussian.slang`, `bilinear.slang` and `bilinear`. The generated WGSL changes in names though not in arithmetic;
   - colour balance rgb's `ucs_gamut_lut`, to call `apertrust_color::ucs::gamut_lut`: on the CPU, changing no kernel.
2. **The guided filters' 2×2 matrices in float2 halves**, P1 and P2, C1 and C2: the line passes walk whole lines, so each buffer must fit one binding (decision 15). The covariance in darktable holds `UV` twice, which the halves keep, so the arithmetic is darktable's.
3. **Pass bindings within eight storage buffers.** The guide's apply would need nine, so `corrections_pass` writes the two saturation weights per pixel (`w(sat − sat_shift)` and `w(sat − bright_shift)`), which `guide_apply` reads; they are darktable's same products in the same order.
4. **`main` recomputes each pixel's L* and reads the prefiltered UV**, where darktable keeps HSB in its output buffer. The output is not a whole-image pass's to write (decision 15), and L* and UV take 8 bytes a pixel against HSB's 12. Where darktable's guide blurs UV in place, the port blurs a copy (`GRID_UV`), so `main`'s UV is the prefiltered one darktable computed HSB from.
5. **Both modes end in `main`** with the same bindings, so the derivative entry points serve both. Without the filter its three placeholders keep Phase 2's fuser, which fuses only passes binding nothing but input, output, uniforms and tables, from fusing it. When the fuser is built, each mode gets its own bindings, with no placeholders. A fuser that lets derivative entry points follow each output pass stays in the plan for later.
6. **The short blur up to σ 1.75** (GPU plan, The Gaussians; #702). The recursion walks each line in order with one invocation, so it runs as fast as the GPU walks a line, not as fast as it reads memory, and nothing that keeps darktable's sums reaches a drag's frame budget. The short blur reads each value a few times from neighbouring invocations instead. darktable itself blurs small σ with a short filter elsewhere, `dt_gaussian_fast_blur`'s 9 × 9 in the details mask, capture sharpening, dual demosaic and highlight reconstruction. That filter is a sampled Gaussian, and this one is the recursion's own response, so the output stays the colour equalizer's. Up to σ 1 it covers darktable's defaults at every scale, and up to 1.75 also test 0159's guide at Fit. Above it the filter passes 19 taps a side and its cost passes the recursion's. Larger radii stay on the recursion: the effect radius goes up to 128 and the hue analysis radius to 10.
7. **Several contents to a short blur only where buffers are free.** Blurring the guide's first six three to a pass would need two buffers more, 16 bytes a pixel at darktable's defaults (480 MB at 30 MP), for no gain measured on the M4. Grouped three to a pass with buffers of their own, at darktable's defaults on the M4, measured interleaved with the plan as built, the colour equalizer took 28 to 37 ms at Fit and 166 to 177 ms at full size, and as built 27 to 33 and 151 to 182 (Results). At Fit a tile of one buffer takes 0.5 ms and a tile of three 1.8 to 2.1. The recursion's passes take one buffer each, as darktable's loops do.

## Tool binding notes

In the first pass (decision 2) the Colour equalizer tool is darktable's and owns every parameter (`docs/tools/README.md`), its labels in photographers' words (decision 134, rule 5; `docs/tools/colour-equalizer.md`). It has:

- content tabs Hue, Saturation and Lightness, each with its eight nodes (`red_hue` … for `hue_<c>` in degrees; `red_saturation` … and `red_lightness` … for `sat_<c>` and `bright_<c>`, shown as percentages less 100, so 1 is 0 %; Purple for darktable's lavender), shown as darktable's curve graph or as sliders (Show as);
- Range shift (`range_shift` for `hue_shift`, in degrees, its picker to come) under it on every tab;
- the Options group:
  - White point (`white_point` for `white_level`, EV, soft range −2 to +2, its picker in the definition, drawn once its pick is built);
  - Curve smoothing (`curve_smoothing` for `smoothing_hue`, shown on the Hue tab only);
  - Follow colour areas (`follow_colour_areas` for `use_filter`);
  - Hue radius (`hue_radius` for `chroma_size`, px);
  - Saturation threshold (`saturation_threshold` for `threshold`, %, its show-mask quad to come);
  - Threshold sharpness (`threshold_sharpness` for `contrast`);
  - Effect radius (`effect_radius` for `param_size`, px, its show-mask quad to come).

The last four options are shown only with the guided filter.

darktable's presets, all version 4 and with the guided filter: bleach bypass, Kodachrome 64 like (effect radius 19), Kodak Portra 400 like (node placement −23°), teal & orange (hue curve 0.52).

- **What is an identity:** none. At darktable's defaults the guided filter's prefilter smooths the chromaticity the output is rebuilt from, wherever the saturation is past the threshold (up to half a pixel's largest channel on a test image of patches). Without the filter three effects remain: the curves through nodes at 1 still dip to 0.99854 between the nodes, the gamut mapping compresses every saturation past 0.8 of the boundary, and negative XYZ is clipped (`no_setting_is_an_identity`). So the Colour equalizer tool is switched (decision 32): untouched while off, its controls at darktable's defaults, any change turning it on with them and its reset turning it off.
- **Derivatives:** the hue, saturation and brightness curves' red nodes and the white level are the gradient slots (Gradients).

## Presets

darktable's four presets (`init_presets`, `colorequal.c`) are built in as the Colour equalizer's (decision 106; `data/presets/colour_equalizer/<id>.appreset`), every control written, as each preset sets every field. Each has White point 1, Hue radius 1.5 and Follow colour areas on; a saturation or lightness node shows darktable's gain less 1 as a percentage (`1.0f - 0.2215f` is −22.15 %), a hue node darktable's degrees:

| Preset | id | darktable's preset | Saturation threshold, Threshold sharpness, Effect radius, Curve smoothing, Range shift |
| --- | --- | --- | --- |
| Bleach bypass | `bleach-bypass` | bleach bypass | 0 %, 0, 1, 1, 0 |
| Kodachrome 64 like | `kodachrome-64` | Kodachrome 64 like | 19.3 %, −0.345, 19, 1, 0 |
| Kodak Portra 400 like | `kodak-portra-400` | Kodak Portra 400 like | 19.9 %, −0.375, 1, 1, −23 |
| Teal & orange | `teal-and-orange` | teal & orange | 18.4 %, −0.3, 1, 0.52, 0 |

- **The nodes** are darktable's, every one of the 24 written; the fixture in `crates/app/src/testing/darktable.rs` lists them as `init_presets` does.
- **Every parameter has its control,** so a preset leaves nothing to the operation's defaults.

## Actions

darktable's actions for the module (decision 98), with their Apertrust ids. Built: the tool's own actions, its cursors and `tool-<tool>-enable`; the control, row, group, tab, picker, view and setting actions, and the tool node's elements, come with decision 98's generated actions (planned):

| darktable | Its default | Apertrust |
| --- | --- | --- |
| `page`, the notebook: `hue`, `saturation`, `brightness`, `options` | none | `tool-colour_equalizer-tabs`, Hue, Saturation and Lightness, with the options as a group (`docs/tools/colour-equalizer.md`) |
| `graph`, the curve, its elements `red` to `lavender` and `magenta`, each of the `value` effect, moving that hue's node on the page shown | none | not ported: the curve (`Widget::HueCurve`) has no action of its own; each node is its slider's control |
| `sliders`, the stack of the three pages' sliders, with no elements | none | not ported: the page's sliders are each an action of their own |
| the sliders of `hue`, `saturation` and `brightness`, one for each of the eight colours | none | `tool-colour_equalizer-control-<colour>_hue`, `-<colour>_saturation` and `-<colour>_lightness` for `red`, `orange`, `yellow`, `green`, `cyan`, `blue`, `purple` and `magenta` (`lavender` is `purple`) |
| `hue shift`, a slider whose quad picks a point or an area | none | `tool-colour_equalizer-control-range_shift`; its picker is not ported (`docs/tools/colour-equalizer.md`) |
| `white level`, a slider with an area picker in its quad | none | `tool-colour_equalizer-control-white_point` and its picker `tool-colour_equalizer-picker-white_point` |
| `smoothing hue`, `chroma size`, `threshold`, `contrast`, `param size`, the sliders, and `use filter`, a toggle, of `options` | none | `tool-colour_equalizer-control-curve_smoothing`, `-hue_radius`, `-saturation_threshold`, `-threshold_sharpness`, `-effect_radius` and `-follow_colour_areas` |
| the `blend` section's widgets | none | not ported: blending is a layer's (`docs/layers.md`, planned) |

The module's own `show`, `reset` and `presets` elements are the node `tool-colour_equalizer`'s, and `enable` is `tool-colour_equalizer-enable` (decision 98); `focus` is not ported. `data/shortcutsrc` gives the eight colours F1 to F8, the scroll on its saturation, a horizontal move on its hue and a vertical move on its brightness.

## Gradients

The derivative entry points are those of `main`, the pass that writes the output, over the scratch the forward render left (decision 15), against four slots, in this order: `hue_red` (degrees), `sat_red`, `bright_red`, `white_level` (EV). The curves are linear in their nodes. So a curve's derivative with respect to its red node is the curve through a 1 at red and 0 elsewhere, per degree for the hue's, and 0 where the saturation or brightness curve is clipped. `prepare` tabulates it beside the curves, and `main`'s per-pixel function adds `table · (slot − value)`, which is 0 in value and carries the derivative, as RGB curve substitutes its slots. The white level goes through `Y_to_dt_UCS_L_star(2^white_level)` in the kernel.

- **Without the guided filter** every slot is exact: `main` is the operation. The case names the three node slots (`ports/colorequal.rs`) at a step of 1e-2: at 1e-3 the hue node moves each pixel by about 1e-7 of its value, f32 rounding of two renders. The white level, exact too, is not named. In exact arithmetic the white cancels in UCS's round trip and acts only through the corrections and the gamut mapping. So its total on test 0158 (160 for 10 MP) is what is left of per-pixel terms of both signs. Also, darktable's neutral threshold (chroma above `NORM_MIN`, which the white divides) switches near-grey pixels' corrections as it moves. Finite differences see this and no derivative does, so they are 2% to 70% off at steps from 1e-3 to 0.2, while forward and reverse mode agree within 3.8e-5. It passes on the synthetic sweep at 1e-2, and `the_slots_derivatives_are_the_whole_renders_without_the_filter` checks all four on an image away from that threshold.
- **With the guided filter** every slot feeds a whole-image pass as well as `main` (the corrections the guide spreads, and the white through the saturation the brightness correction takes). So none is exact and the case names none (decision 11). The derivative entry points then give `main`'s share with the guided corrections held: 0 for the nodes.

Results (Apple M4, the sum of output RGB as the loss, step 1e-2):

| Parameter | Case `colorequal-no-filter`: relative error | Forward vs reverse | Synthetic: relative error | Forward vs reverse |
| --- | --- | --- | --- | --- |
| `hue_red` | 2.6e-3 | 1.1e-6 | 1.4e-3 | 1.2e-6 |
| `sat_red` | 4.5e-4 | 1.8e-6 | 1.1e-4 | 1.4e-6 |
| `bright_red` | 1.8e-5 | 1.4e-7 | 2.3e-4 | 1.8e-7 |
| `white_level` (not named; measured by hand) | 0.20 | 3.8e-5 | 1.4e-3 | 4.9e-6 |

On the GPU test's saturated image (64×48, step 1e-2), every slot's reverse mode is within 1% of finite differences and within 1e-4 of forward mode.

Known non-smooth spots:

- the neutral threshold (`C > NORM_MIN`);
- the clipping of saturation, brightness and the saturation and brightness curves at 0;
- the gamut's soft clip's start at 0.8 of the boundary;
- with the filter, the 2×2 inverse's determinant test.

## Results

**Golden** (Apple M4, a one-instance plan of the engine): the table at the top.

**Speed**, a render of the plan with the slider moved before it (`sat_red` by 1e-3), so the whole-image passes rerun as in a drag: GPU timestamps, each figure the median of three rounds of 30 renders, in ms. Fit is mire1 resampled to 3904×5205 and shown at 1424×1899, the viewport's scale 0.36; full size is the export at 3908×2602. The M4's rows are this build, two to five runs each, interleaved with the recursion's; the MacBook Air throttles, so they are ranges. The Radeon 780M's and the RTX 5060's are from issue #702, the mean of two runs, on Linux through Vulkan (Mesa 26.2.4's RADV; NVIDIA 595.112.13). Their short blur rows have the same weights and passes, with every three float2 buffers of one σ grouped in one pass in buffers of their own, where the plan built groups them as its free buffers allow; the two measured the same on the M4 (Choices, 7).

| GPU | Blur | Fit, defaults | Fit, test 0159 | Full size, defaults | Full size, test 0159 |
| --- | --- | --- | --- | --- | --- |
| Apple M4 | the recursion at every σ | 81 to 86 | 48 to 52 | 250 to 259 | 141 to 143 |
| Apple M4 | the short blur up to σ 1.75 | 27 to 33 | 19 to 28 | 147 to 182 | 106 to 127 |
| Radeon 780M | the recursion at every σ | 78.9 | 46.1 | 268.9 | 144.2 |
| Radeon 780M | the short blur, grouped by three | 26.9 | 17.7 | 149.6 | 120.2 |
| RTX 5060 | the recursion at every σ | 45.3 | 25.4 | 117.4 | 63.4 |
| RTX 5060 | the short blur, grouped by three | 5.4 | 4.0 | 27.0 | 25.3 |

At Fit with darktable's defaults on the M4, the blurs take about 12 ms of 26 in the fastest runs, and the per-pixel passes the rest, `guide_init`, `guide_coefficients` and `guide_apply` about 2 ms each. A single tile of the guide's blurs takes 0.5 ms. At full size the blurs are the short blur's two passes (radius 5 to 11), but for test 0159's guide, the recursion at σ 3.125 on its 977×650 grid, and its brightness correction's blur at σ 0.31, a single tile. On Windows through Vulkan the 780M and the RTX 5060 measured within about 1 ms of these, the RTX by the wall clock, its timestamps there missing the recursion's passes. Direct3D 12 is not measured yet. Without the filter, test 0158: 4 to 8 ms a render, one per-pixel pass.

The recursion's row passes, which run above σ 1.75, are staged through workgroup memory (GPU plan). On the Radeon 780M (RADV, Linux, on battery), an export through the default pipeline with test 0159's colour equalizer and the recursion at every σ (`apertrust-golden export --add colorequal -d perf -d verbose`), measured with GPU timestamps, two runs each. The rows were walked one invocation a row before staging and staged after:

| Raw | Export, before | Export, staged | `blur_rows2` (15×), before → staged | `blur_rows1` (3×), before → staged |
| --- | --- | --- | --- | --- |
| Pixel 4a, 4016×3008 | 449 to 452 ms | 266 to 269 ms | 205 to 210 → 74 ms | 57 to 64 → 12 ms |
| Nikon D5100, 4928×3264 | 646 to 682 ms | 342 to 346 ms | 341 to 357 → 96 to 99 ms | 73 to 93 → 14 ms |
| Canon 5D Mark III DNG, 5760×3840 | over 2 s: the driver resets the GPU | 448 ms | → 116 ms | → 18 ms |
| Canon 5D Mark IV, 6720×4480 | not run | 595 ms | → 144 ms | → 23 ms |

These exports ran as one submission, and this kernel driver resets a GPU whose submission runs past 2 s (amdgpu's `lockup_timeout`), as the 22 MP DNG's did before staging; an export's renders now run in bounded submissions (decision 112). The exports' pixels before and after staging are the same.

**In the live frame's chunks** (decision 112) each blur of the recursion is a pass of its own, one dispatch of one invocation a line, so the chunks are cut between the blurs by their last times. At Fit on the Radeon 780M at 1680×1528, with an effect radius of 19, `blur_columns2` takes about 1.3 ms and `blur_rows2` about 1.8 ms a pass. By their sizes they would take a fiftieth to a hundredth of that. So a render with no times for them would group `guide_init` and the twelve blurs after it into one chunk of about 20 ms. Through a geometry drag they keep their times scaled by their lines, taken in place, and a rebuilt pipeline takes them from the pipelines before it, so the release after a lowered drag, whose short blur has other entry points, takes them from the fitted pipeline that ran before the lowering ([engine.md](../engine.md#the-live-frame-in-bounded-submissions)).

**On the GPU, needing no darktable** (`crates/golden/tests/colorequal.rs`): the operation equals darktable's `process()` restated on the CPU (`apertrust_op_colorequal::reference`, loop by loop with its buffers blurred in place as darktable's are). It agrees within 7.3e-6 of each pixel's largest channel on a 64×60 image of every hue at five saturations and four values, in four settings:

- without the filter;
- at darktable's defaults (both grids the image);
- at test 0159's radii (the guide's grid a fourth);
- with both grids a third.

Alpha passes through. At a fourth of a 256×240 image, with test 0159's effect radius and a hue analysis radius of 10, the export downsamples by 4 and 3 while the view's grids are the image. There the operation equals the restatement whose filters blur copies as the export's do within 6.5e-6. It is 0.22 from darktable's preview, which blurs in place (`a_smaller_view_does_the_exports_processing_at_its_scale`).

**The viewport against the export** (decision 15's target; `the_viewport_is_within_decision_80s_target_of_the_export` on mire1 and `the_viewport_is_within_decision_80s_target_on_the_corpus`, both ignored, run by hand): the operation on the fitted image against the export downscaled by the viewport's box filter, mean ΔE2000, less decision 15 (2)'s baseline, the per-pixel gap stated per step. In that baseline every value a pixel reads from other pixels is held at the export's. These are the saturation's and the gradient's blurs, the prefilter's and the guide's coefficients, and whatever a filter blurs in place (`reference::whole`, at full resolution, downscaled by the viewport's box filter). Every value from the pixel's own is computed at the viewport's (`reference::held`: `sample`, the prefilter's apply, the curves' lookups and the saturation weights, the guide's apply and `main`). A test run in CI holds `held` at full resolution to `process`, with no gap.

Measured on the Radeon 780M, at darktable's defaults and test 0159's settings, on mire1 (test 0159's input, darktable's render before the module) and the Nikon D5100 (16 MP), its default pipeline up to the module exported at full resolution. Each cell is the whole-image passes' share, the viewport's mean in brackets:

| Image, settings | 2400×1600 | 1/2 | 1/4 | 1/8 |
| --- | --- | --- | --- | --- |
| Target | 0.15 | 0.15 | 0.4 | 0.4 |
| mire1, defaults | **0.405** (0.444) | **0.584** (0.640) | **0.505** (0.655) | −0.035 (0.265) |
| mire1, test 0159 | **0.250** (0.316) | **0.267** (0.366) | **0.513** (0.812) | 0.008 (0.615) |
| D5100, defaults | **0.261** (0.270) | **0.244** (0.253) | 0.245 (0.273) | 0.031 (0.098) |
| D5100, test 0159 | 0.139 (0.154) | 0.122 (0.136) | 0.289 (0.340) | 0.065 (0.190) |

**The target is missed** on mire1 at both settings at 2400×1600, 1/2 and 1/4, and on the D5100 at darktable's defaults at 2400×1600 and 1/2, which reopens the tolerance (decision 15). The baseline is small above 1/8, 0.01 to 0.30, so nearly all of the gap is the guided filters' whole-image passes run at the viewport's scale. The viewport stays within `Tolerance::DARKTABLE`'s mean at 2400×1600 everywhere.

Not measured yet: the Canon 5D Mark III DNG (22 MP) and the Canon 5D Mark IV (30 MP), Their full-resolution renders reset the 780M's GPU, its driver timing out a submission. Neither fits lavapipe: the test holds the input in one buffer larger than lavapipe's 128 MiB binding. The corpus has no Olympus of 16 to 30 MP: its E-M1 Mark III raw is an 80 MP high-resolution shot.

### On the Radeon 780M

On the AMD Radeon 780M (Vulkan through RADV, Linux, a Ryzen 7 8845HS), against references rendered by darktable's official `Darktable-5.6.2-x86_64.AppImage` (decision 103): `apertrust-golden run` with one round of one iteration and no warm-up, so each time is a single render's GPU time, not a median, and `gradient`. The `colorequal` row is the short blur grouped by three (Results, Speed), its time the median of the harness's rounds. Every case passes its tolerance with no pixel over its max.

| Case | ΔE2000 mean | p95 | max | Pixels over max | GPU time, one render | Gradient check |
| --- | --- | --- | --- | --- | --- | --- |
| `colorequal` | 0.0000 | 0.0001 | 0.0015 | 0 | 120 ms, 37 passes | none: no gradient port |
| `colorequal-no-filter` | 0.0001 | 0.0002 | 0.0025 | 0 | 5.8 ms, 1 pass | passes, 3 parameters, relative error ≤ 2.6e-3, forward mode within 1.8e-6 a pixel |

## Test plan

- **Golden cases:** `colorequal`, darktable's test 0159-coloreq-guided-filter, and `colorequal-no-filter`, test 0158-coloreq-no-guided-filter (the second of its two entries), both on mire1.cr2, unchanged, version 1 migrated, sigmoid off after them. `Tolerance::DARKTABLE`, one-instance plans of the engine (decision 15).
- **Unit tests** (`crates/op/colorequal`):
  - the schema's defaults are darktable's, in darktable's order, and every parameter reaches its setting and round-trips;
  - the default curves are flat but for the ripple (1.5e-3);
  - hue nodes at 0 give 0 exactly;
  - a curve passes through its nodes;
  - the curves are linear in their nodes, so the derivative tables equal finite differences of the curves;
  - the solve solves and fails on a singular matrix;
  - the weights are darktable's logistic;
  - the process values are darktable's at scale 1 and 1/2;
  - the grids downsample as darktable (test 0159's 977×650 at σ 3.125);
  - a smaller view blurs in place only where the export does (`Grid::scaled`):
    - test 0159's σ 12.5: a fourth and not in place at scale 1, the image and still not in place at 0.25;
    - a σ under 3.5: in place at every scale, 3.5 itself not;
  - without the filter one pass;
  - with the filter every pass within eight storage buffers, binding no buffer twice, only `main` per pixel and writing the output, only it and `sample` reading the input, `main` binding the same in both modes;
  - over 36 plans, six settings at five scales and an image narrower than the radii: the short blur adds no buffer to the recursion's; every pass reads the latest value of what it binds, blurred as often as darktable blurs it; the short blur runs up to σ 1.75, its tile up to radius 4 and its two passes above it; none of the recursion's passes runs at darktable's defaults, and test 0159's guide runs them;
  - the prefilter's passes hold neither the effect radius nor the curves;
  - `prepare` follows the pipe's scale and lays a tile's scratch out as the whole image;
  - the frozen layout (The frozen layout), over the 36 plans and the golden cases' settings and darktable's defaults at five scales:
    - its passes are the ordinary layout's, in the same order, with the same kinds, flags, sizes, uniforms and tables, only their scratch buffers others, and `ImageContext::drag_freeze` chooses it;
    - the passes that freeze, and those that rerun, as listed;
    - on values, a frozen step over an unchanged input reads at every pass what the full render read, and so does a second, where the ordinary layout's does not;
    - no pass not frozen, and no pass after it, writes a buffer a frozen result is read from;
    - at darktable's defaults it takes 124 bytes a pixel, against the ordinary 84.
  - the zoomed interim (The zoomed interim), over the same plans in both layouts: with the filter, each buffer `main` binds declares a resample of a grid of the whole image with its binding's channels, the buffer's whole size; every other buffer, and every one without the filter, declares none;
- **The shared helpers** (`crates/color`):
  - the Gaussian's coefficients have unit gain;
  - a constant image stays constant;
  - an impulse spreads symmetrically with unit mass;
  - values are clamped as darktable's `CLAMPF` does;
  - the short blur is the recursion within a few ulps, on images with hard edges, some narrower than the radius, at σ 0.02 to 1.75;
  - its radius at each σ, its weights positive, falling and of unit mass, and none above σ 1.75;
  - it hands over to the recursion at σ 1.75 with no jump;
  - the bilinear resampling decimates a downscale by four and interpolates and clamps an upscale.
- **In `ports/colorequal.rs`:** tests 0158 and 0159 read as version 1 with darktable's migration; 0158 names the three node slots and 0159 none; each gradient parameter moves its own setting; versions 2 and 3 are refused.
- **On the GPU** (`crates/golden/tests/colorequal.rs`, run in CI):
  - the operation against its restatement on the CPU in four settings, and at a fourth against the restatement with the export's in-place choice (Results);
  - no setting is an identity, with the filter or without;
  - output stays finite for extreme input at every parameter's ends;
  - the four slots' reverse mode against finite differences of whole renders and against forward mode, without the filter.

  Ignored, run by hand: the viewport's target on mire1 and on the corpus (Results). Run in CI: the per-step baseline at full resolution against the restatement. In `crates/engine/tests/tiles.rs`, run in CI: a tiled export through the default pipeline and the colour equalizer changes the image and equals the whole one bit for bit at every tile size, in two rounds. In `crates/engine/tests/drag_freeze.rs`, run in CI, at darktable's defaults and the golden cases' settings after the default pipeline, on the synthetic Bayer and X-Trans raws: the two layouts render the same frame bit for bit; a frozen step over an unchanged input equals the full render; a frozen step after an exposure change runs only the passes not frozen; a frozen step after a change of White Balance's coefficients or of Colour Calibration's light is within a ΔE2000 stated for its settings and colour of the exact render of the same edit; where it follows, it is also far nearer the exact render than the first step's frame, which a frozen prefilter fails, and where the frozen guide lags, at test 0159's hue, that bound only limits the lag; and the exact render after a frozen step equals a fresh pipeline's.
