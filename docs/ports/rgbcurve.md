# Port spec: rgb curve

Source: darktable (the reference release, commit 20891f6c6f), `src/iop/rgbcurve.c` `commit_params()`, `_generate_curve_lut()` and `process()`, with helpers from:

- `src/common/curve_tools.c`: the interpolators and `CurveDataSample`;
- `src/gui/draw.h`: `dt_draw_curve_calc_values`;
- `src/develop/imageop_math.h`: `dt_iop_estimate_exp`, `dt_iop_eval_exp`;
- `src/common/rgb_norms.h`: `dt_rgb_norm`;
- `src/common/iop_profile.h`: `dt_ioppr_uncompensate_middle_grey`, `dt_ioppr_get_rgb_matrix_luminance`;
- `src/common/colorspaces_inline_conversions.h`: `dt_Lab_to_XYZ`.

The OpenCL kernel is `data/kernels/rgbcurve.cl`, with `color_conversion.h` and `rgb_norms.h`. The reference is darktable's CPU path.

## Status

Ported. Every mode is in Slang (`crates/op/rgbcurve`), with its manifest and schema: linked and independent channels, the three interpolations, all seven ways of preserving colours, and middle grey compensated or not.

The operation is in `OPERATIONS` with `default_enabled` off. An unedited photo does not run it, and the session plans it only while a tool's binding sets one of its parameters (decision 28). Curves runs it as up to three instances, one for each of darktable's setups (decision 140; [Tool binding notes](#tool-binding-notes)), at working 42 or, where Curves' Works on chooses Final tones, all three at the second slot, working 46.2, right after the tone mapper (decision 151).

Golden result: nine cases on test 0060's mire1.cr2, 3908×2602, on the Apple M4, with ΔE2000 mean 0.0007 to 0.0038 and max 0.47 at most. A tenth case has two instances, the engine's several instances of one operation (decision 140). It runs on an RTX 5060 with mean 0.0055, max 1.83 (Results). Curves' cases add five more, `curves-final-tones` among them, with rgb curve right after AgX as Works on Final tones runs it. On the M4 the mean is 0.0022 and the max 0.462 ([Curves' tabs](#curves-tabs)).

## Purpose

Tone and colour curves for the photographer: lift shadows, add contrast, warm the highlights or cross-process a channel, by dragging points on a curve.

- **Linked:** one curve drives every channel, applied to each channel or, to keep hues, to a norm of the pixel that then scales all three.
- **Independent:** red, green and blue each have their own curve.

Algorithmically, each curve is an interpolating spline through up to 20 nodes, extended past its last node by a fitted power law. In the first pass it is the operation of Curves, darktable's rgb curve on a page of Apertrust's own, its five curves applied at once by up to three instances (decisions 135 and 140).

## Pipeline

- **darktable position:** 42.0 in the v5.0 order (and the v3.0 order test 0060 uses), after color balance rgb (41.5), before rgb levels (43.0), sigmoid (45.3), AgX (45.5) and filmic rgb (46.0).
- **Apertrust slot:** darktable's, working space 42, after color balance rgb and before RGB levels (43) and the tone mapper (decision 22; `docs/engine.md`, Order). The manifest has working space 42 and the scene domain, and its second slot (`Manifest::second_slot`) at working 46.2, right after the tone mapper, before rgb levels' second (46.3), where Curves' Works on chooses Final tones (decision 151).
- **Domain:** either. darktable's description calls its input display-referred ("linear, RGB, display-referred" in, "non-linear, RGB" out). Its manual calls it incompatible with a scene-referred workflow. Yet its v3.0 and v5.0 orders place it before the tone mappers, and its legacy order after them. The maths is the same in both: a per-channel table on linear working RGB, values above 1 meeting the extrapolation past the last node, as in darktable. So Curves' Works on chooses the place: Captured light, the default, darktable's v5.0 place, or Final tones, right after the tone mapper (decision 151).
- **Input and output:** RGBA in the working space, linear Rec2020, scene-referred before the tone mapper, or display-referred after it on Final tones (decision 151); alpha passes through.
- **Assumes earlier modules:** demosaic and the input profile. The luminance norm and middle grey compensation read the working space's matrices.
- **Layer support:** yes: per pixel, no statistics of the image.

## Parameters

darktable params version 1, 516 bytes: `curve_nodes[3][20]` (x, y pairs of f32), `curve_num_nodes[3]` (i32), `curve_type[3]` (i32), `curve_autoscale` (enum), `compensate_middle_grey` (gboolean), `preserve_colors` (enum). Curve 0 is red, or the linked curve; 1 green; 2 blue.

| Name | darktable field | Type | Range | Default | Meaning | Owner |
| --- | --- | --- | --- | --- | --- | --- |
| `curve_nodes_<c>_<k>_x`, `_y` | `curve_nodes[c][k].x`, `.y` | float | 0 to 1 | node 1 (1, 1), others (0, 0) | Node k of curve c; only the first `curve_num_nodes_<c>` count, in strictly increasing x | Curves |
| `curve_num_nodes_<c>` | `curve_num_nodes[c]` | int | 2 to 20 | 2 | Nodes in curve c | Curves |
| `curve_type_<c>` | `curve_type[c]` | choice | `cubic_spline`, `catmull_rom`, `monotone_hermite` | `monotone_hermite` | Curve c's interpolation | Curves |
| `curve_autoscale` | `curve_autoscale` | choice | `linked_channels`, `independent_channels` | `linked_channels` | One curve for every channel, or one each | Curves |
| `compensate_middle_grey` | `compensate_middle_grey` | bool | | false | Nodes are lightness, Lab L / 100, so middle grey sits at 0.5 | Curves |
| `preserve_colors` | `preserve_colors` | choice | `none`, `luminance`, `max_rgb`, `average_rgb`, `sum_rgb`, `norm_rgb`, `basic_power` | `luminance` | Linked only: the curve on each channel, or on this norm, scaling all three | Curves |

The defaults are darktable's (`init`): an identity curve per channel, (0, 0) to (1, 1), monotone Hermite, linked, preserving colours by luminance, middle grey not compensated. darktable gives `curve_num_nodes` no range; 2 is the fewest it can interpolate and 20 its `MAX_ANCHORS`.

## Parameter versions

| Version | Change | Migration |
| --- | --- | --- |
| 1 | The only version (`DT_MODULE_INTROSPECTION(1, …)`); no `legacy_params` | None |

`Operation::darktable_params` reads version 1 (`src/darktable.rs`, decision 51), every field as darktable stores it, and refuses any other version or size. The golden harness reads its cases' sidecars through it.

## Setup on the CPU (`commit_params`, `_generate_curve_lut`)

### darktable

darktable defers the setup to `_generate_curve_lut`, which `process` calls:

1. **Middle grey** (`dt_ioppr_uncompensate_middle_grey`), when compensated: each node's x and y, a lightness v, becomes Lab (100 v, 0, 0), then XYZ D50 (`dt_Lab_to_XYZ`), then working RGB's red channel: `v' = (row 0 of XYZ→RGB · D50) · f⁻¹((100 v + 16) / 116)`, with `f⁻¹(t) = t³` above 6/29 and `(116 t − 16) / κ` below, κ = 24389/27. 0.5 becomes 0.1842.
2. **The table**, per curve (`dt_draw_curve_calc_values(curve, 0, 1, 0x10000)`, `CurveDataSample`): the interpolation's setup (`interpolate_set`), then 65536 samples, sample i at `x = i / 65535`:
   - below the first node (`i < (int)(x₀ · 65535)`), `(int)(y₀ · 65535)`;
   - past the last, `(int)(y_{n−1} · 65535)`;
   - otherwise the curve rounded, `(int)(curve(x) · 65535 + 0.5)` clamped to [0, 65535].

   The table holds sample / 65536. The interpolations (`curve_tools.c`), all in f32:
   - **Cubic spline** (`spline_cubic_set`, natural: zero second derivative at both ends): the second derivatives from a tridiagonal system solved without pivoting (`d3_np_fs`), evaluated by `spline_cubic_val`.
   - **Catmull-Rom** (`catmull_rom_set`): tangent `m_i = (y_{i+1} − y_{i−1}) / (x_{i+1} − x_{i−1})`, one-sided at the ends; evaluated as cubic Hermite segments (`catmull_rom_val`).
   - **Monotone Hermite** (`monotone_hermite_set`, Fritsch–Carlson): secants δᵢ, with δ_{n−1} = δ_{n−2}; tangents `m_i = (δ_{i−1} + δᵢ) / 2`, one-sided at the ends. Then for i = 0 to n − 1 in order: if |δᵢ| < 2·FLT_MIN, mᵢ = m_{i+1} = 0. Otherwise, with α = mᵢ/δᵢ, β = m_{i+1}/δᵢ, τ = α² + β², if τ > 9, mᵢ = 3αδᵢ/√τ and m_{i+1} = 3βδᵢ/√τ. Each step sees the tangent the previous one left. Evaluated by `catmull_rom_val`.
   - Every evaluation picks the first segment whose right node lies above x, or the last.
   - `interpolate_set` fails with one node or x not strictly increasing. `dt_draw_curve_calc_values` then still copies the curve's 16-bit samples into the table: those of its last successful build, uninitialised memory before the first (`dt_draw_curve_new` mallocs them). With no nodes, `CurveDataSample` draws the identity line, and the extrapolation reads node −1.
3. **The extrapolation** (`dt_iop_estimate_exp`), per curve. With x₀ the last node's x, the table at `0.7 x₀, 0.8 x₀, 0.9 x₀` and `x₀` (index `(int)(x · 65536)` clamped) gives y₀ (the last) and the exponent g. The exponent g is the mean of `ln(y_k/y₀) / ln(x_k/x₀)` over the samples with `y_k/y₀ > 0`, or 1 without one. Coefficients `(1/x₀, y₀, g)`.

### Apertrust

`prepare` is in `crates/op/rgbcurve/src/setup.rs`. The curve maths, a port of darktable's `curve_tools.c` with the extrapolation's fit, is in `apertrust-color` (`crates/color/src/curve.rs`), which the tool's panel shares to draw the curve.

1. The same uncompensation, in f32 (`WorkingProfile::uncompensate_middle_grey` in `apertrust-color`).
2. For each curve the mode uses, the tangents darktable's interpolation gives each node, by darktable's own code in f32. For a cubic spline, darktable's second derivatives become each node's slope, `mᵢ = (y_{i+1} − yᵢ)/hᵢ − hᵢ(2 ypp_i + ypp_{i+1})/6`, the last node's from the last segment's right end, in f64 rounded once. Every interpolation is then cubic Hermite segments through (x, y, m): on each segment the same cubic darktable samples.
3. The extrapolation by darktable's fit, sampling the curve itself at the same four points, so y₀ is the last node's y. A non-finite exponent becomes 1.
4. A curve the mode does not read (green and blue when linked) becomes the identity.
5. The kernel's inputs are a uniform and a table. The uniform holds the working space's luminance row, each curve's node count, end value y₀ and end power g, the mode and the norm, and four gradient slots (Gradients). The table, at binding 3, holds 3 × 20 knots, (x, y, tangent, 0).

## Per pixel (`process`)

darktable (`rgbcurve.c:process`), with `C(v) = v < x₀ ? table[clamp((int)(v · 65536), 0, 65535)] : y₀ · (v/x₀)^g` per curve:

1. **Independent channels:** `out_c = C_c(in_c)`.
2. **Linked, preserve colours none:** `out_c = C_0(in_c)`.
3. **Linked with a norm** (`dt_rgb_norm`): if the norm n > 0, `out = in · C_0(n)/n`; otherwise the pixel is left as it is. The norm is one of:
   - luminance (the Y row of working RGB → XYZ D50, `dt_ioppr_get_rgb_matrix_luminance`);
   - max;
   - average (r + g + b)/3;
   - sum;
   - norm √(r² + g² + b²);
   - basic power (r³ + g³ + b³)/(r² + g² + b²).
4. Alpha passes through.

```mermaid
flowchart TD
    P[pixel r, g, b] --> M{curve_autoscale}
    M -- independent --> I["out_c = C_c(in_c)"]
    M -- linked --> N{preserve_colors}
    N -- none --> L["out_c = C_0(in_c)"]
    N -- a norm --> Q{"n = norm(rgb) > 0?"}
    Q -- yes --> S["out = in · C_0(n) / n"]
    Q -- no --> U[pixel unchanged]
```

The kernel (`slang/rgbcurve.slang`) does the same with `C(v) = v < x₀ ? clamp(H(max(v, x_first)), 0, 1) : y₀ · (v/x₀)^g`. H is the cubic Hermite segment v falls in: flat at the first node's y below it, clamped to [0, 1] as darktable clamps its table. The segment, the sides of the first and the last node, the norm and the mode are found first (`locate_pixel`), outside the differentiable function, which gets them as arguments.

## Neighbourhood and scale

- **Neighbourhood radius:** none: per pixel.
- **Scale dependence:** none.
- **Tile overlap needed:** 0.
- **Region-of-interest changes:** none; no `modify_roi_*` or `tiling_callback`.

## Precision and special values

- **darktable's table quantises twice.** Its samples are 16-bit (±7.6e-6, and read back as sample/65536, so 1 becomes 1 − 1.5e-5). A value v reads entry `(int)(v · 65536)`, which holds the curve at `floor(65536 v) / 65535`: within 1/65535 of v on either side, below it near 0 and above it near 1. The kernel evaluates the cubic at v in f32.
- **No fp64** in darktable's per-pixel path; `catmull_rom_val`'s constants are double literals, f32 here.
- **The basic power norm** divides by r² + g² + b². darktable gets NaN for black, whose `n > 0` is false, so the pixel stays; Apertrust's norm is 0 there, with the same result.
- **Negative values:** a channel below the first node takes its y (darktable clamps the table index at 0), so in the channel modes the identity curve turns a negative channel to 0, in darktable too. A norm at or below 0 leaves the pixel unchanged, negative channels included.
- **NaN and infinity:** the extrapolation's exponent, a mean of logarithms, is checked finite on the CPU. A curve ending at 0 gives darktable an exponent of −∞; Apertrust's is 1, with the same output, 0.

## CPU and OpenCL differences in darktable

- OpenCL's `lookup_unbounded` (`color_conversion.h`) switches to the extrapolation at v ≥ 1, the CPU at the last node's x. For a curve whose last node is below 1, OpenCL reads the table between the two, flat at the last node's y, where the CPU extrapolates. Test 0060's green curve ends at 0.903, 0.769 uncompensated. Apertrust follows the CPU.
- OpenCL reads the tables as 256×256 images: the same values.

## Deliberate differences

- **A second place, working 46.2** (decision 151): after filmic rgb, where Curves' Works on Final tones runs every instance, neither darktable's v5.0 place (42) nor its legacy order's (50.5, after colisa, tone curve and levels, which Apertrust leaves out). With no operation between AgX and filmic rgb on, it is the pipe darktable runs with rgb curve moved right after agx in an edit's `iop_order_list`.
- **No table: the curve is evaluated at the pixel's value.** darktable's 16-bit table makes the curve a staircase, with no derivative with respect to its nodes or its input; the kernel evaluates the cubic darktable samples. They differ by about 1e-5 of the curve's range, more where the curve is steep. That is visible in one place, a norm within a table step or two of the first node, where a spline leaves 0 steeply. There `C(n)/n` of very dark saturated colours differs by up to a factor of two (case `rgbcurve-luminance`'s max, 0.47; Results). The kernel needs no 768 KB table upload per change, and keeps a 960-byte one.
- **The cubic spline in Hermite form:** the same cubic, with the slopes taken from darktable's second derivatives; rounding differs by under 2e-6 (`the_hermite_form_is_darktables_cubic_spline`).
- **The extrapolation fitted to the curve, not to its table:** y₀ is the last node's y rather than its 16-bit sample. So the curve is continuous at the last node, and the identity curve stays the identity above 1 within 1e-6.
- **A degenerate extrapolation exponent is 1** (a curve ending at 0, where darktable's is −∞): same output.
- **Nodes darktable cannot interpolate** (fewer than 2, more than 20, x not strictly increasing): darktable's table keeps the samples of the curve's last successful build, undefined before the first (Setup). `prepare` returns `NotPorted`, since there is no behaviour to port. Unused curves are not checked: darktable builds all three but reads only red's when linked. Curves' `unbind`, which the import of darktable's edits is to run (decision 51, planned), takes only two to twenty nodes, each coordinate from 0 to 1, x increasing by at least 0.0025. It reports any other as a value no control holds (`Unbound`), which that import will leave out. `prepare` keeps its refusal as a last guard.
- **The basic power norm of black** is 0, not NaN: same output.
- **No picker or GUI:** the curve editor and its pickers are interface, for Curves: its Point and Area pickers, darktable's show color picker's two modes, and the "create curve from area" picker left out (`docs/tools/curves.md`).
- **The histograms are a readout** (decision 19), in place of darktable's histogram request on the preview pipe. `input_histogram` counts the instance's input into eight histograms of 256 bins: red, green, blue and luminance on the curve's linear axes, then the same middle grey compensated as the request's are by `compensate_middle_grey`, whatever the instance's own setting. So a tab of Curves draws the set on its curve's axis. Dispatched in the viewport alone, never by an export, a golden case or a derivative, it leaves `main` and the gradients as they were. `main`'s uniforms hold zeros in the readout's words. Curves reads it at its input, the first instance planned, and draws it ([docs/tools/curves.md](../tools/curves.md#the-graph)).

## Tool binding notes

In the first pass (decision 2) Curves runs this operation as up to three instances at its place. The place is working 42, or 46.2 where its Works on chooses Final tones (decision 151). Each instance is one of darktable's setups, in a fixed order (decision 140; `docs/tools/curves.md`):

| Instance | Curves' tab | `curve_autoscale` | `preserve_colors` | Curves read |
| --- | --- | --- | --- | --- |
| 0 | Luma | `linked_channels` | Curves' `preserve_colours`, luminance by default | curve 0 |
| 1 | RGB | `linked_channels` | `none` | curve 0 |
| 2 | Red, Green, Blue | `independent_channels` | not read | curves 0, 1 and 2 |

- **Each instance's processing is this port's, unchanged:** Curves sets an instance's parameters as darktable's GUI holds them for that setup. Each setup is compared with darktable's rgb curve set up the same way, the golden cases below among them.
- **Which instances run:**
  - instance 0 while Curves is on, every value of it bound, so a straight curve keeps its `curve_type`, `compensate_middle_grey` and `preserve_colors`, and at the operation's defaults where every value is at its default;
  - instances 1 and 2 only while one of their values is off its default: a curve off the straight line, a `curve_type` or `compensate_middle_grey` changed.
  - A curve is straight while its first node is at (0, 0) and every node on the diagonal.
- **The ends are nodes like the rest** (decision 31): each curve starts with two, at (0, 0) and (1, 1), both movable, as darktable's are. A curve has 2 to 20 nodes, x 0.0025 or more apart, darktable's editor's `DT_IOP_RGBCURVE_MIN_X_DISTANCE`, each coordinate 0 to 1. A black end moved off (0, 0) lifts black in the channel setups. The norm setup, Luma's, leaves a pixel whose norm is 0 unchanged ([Per pixel](#per-pixel-process), 3), so black stays black there (Curves' T21). An end is never removed: a double-click resets it to its corner, as darktable's right-click on an end node does (`rgbcurve.c:1406-1416`).
- **Interpolation:** Curve shape, Smooth, Balanced and No overshoot, darktable's cubic spline, centripetal spline (Catmull-Rom) and monotonic spline (monotone Hermite), one a tab: `luma_curve_shape` instance 0's `curve_type[0]`, `rgb_curve_shape` instance 1's, `red_curve_shape`, `green_curve_shape` and `blue_curve_shape` instance 2's three. No overshoot is the default, darktable's, the only one that never overshoots between monotone nodes. darktable's interpolation list writes an instance's three `curve_type`s at once (`interpolator_callback`); Curves writes the shown tab's.
- **compensate_middle_grey:** Middle grey in the centre, off by default, darktable's, one an instance: `luma_middle_grey_in_centre`, `rgb_middle_grey_in_centre` and `channels_middle_grey_in_centre`, whose row Red, Green and Blue share. It puts middle grey at 0.5 of the curve's axes. Turning it on or off moves every node of the instance's three curves to the new scale, as darktable's `gui_changed` does, so the render keeps.
- **Presets:** darktable's (`init_presets`) are Curves' built-in presets (Presets).
- **Preserve colours:** Luma's is luminance; the other five norms are kept with no row (decision 126), for darktable's edits, each checked by a golden case.
- **Values a setup never reads are not kept** (decision 51): a linked instance's green and blue curves, their nodes, node counts and `curve_type`s, and the independent instance's `preserve_colors`. The binding writes darktable's defaults there, and the import's round trip compares the values the setup reads. RGB levels has the same `preserve_colors` with the same seven norms, darktable's shared `dt_rgb_norm`, here `rgb_norm` in `color.slang` and `RgbNorm` in `apertrust-color`, which both ports use.
- **Left out:** darktable's mode, which the tabs replace, and the "create curve" picker.
- **The identity curve is not a no-op in every mode.** It changes no pixel within 1e-5 when linked with a norm. In the channel modes, independent and linked with `none`, it turns negative channels to 0, as darktable does: a channel below the first node's x reads the table at index 0 (`rgbcurve.c:1902-1918`; `crates/golden/tests/rgbcurve.rs`). So Curves never runs instances 1 and 2 at their defaults, and instance 0, linked with a norm, runs at darktable's defaults while the tool is on, darktable's new instance (decision 32); the no-op invariant test is the binding's. Instance 1 or 2 with straight curves runs only while its `curve_type` or `compensate_middle_grey` is changed, and then turns negatives to 0, as darktable's does. A darktable instance on in a channel setup at every default, its curves straight, imports as its tab at the defaults, which Curves does not run: a departure that keeps negative channels where darktable's sets them to 0 (decision 51; `docs/tools/curves.md`).

## Presets

darktable's ten presets (`init_presets`, `rgbcurve.c`) are built in as Curves' (decision 106; `data/presets/curves/<id>.appreset`). Each is one rgb curve instance, linked (`DT_S_SCALE_AUTOMATIC_RGB`), preserving colours by luminance, with middle grey compensated, its green and blue curves straight through seven nodes, which a linked instance never reads. The tool's own `unbind` reads it as Luma's instance (decision 140): its first curve as the Luma curve, its `curve_type` as Curve shape, Middle grey in the centre on, preserve colours luminance. Every other control is at its default, so a preset leaves the RGB, Red, Green and Blue tabs straight, as `SetTool` sets the whole tool.

| Preset | id | darktable's preset | Luma's curve | Curve shape |
| --- | --- | --- | --- | --- |
| Contrast \| Compression | `contrast-compression` | contrast \| compression | Six nodes from Samsung NX's −2 contrast | Smooth (cubic spline) |
| Linear (gamma 1.0) | `linear` | linear (gamma 1.0) | The diagonal through 0, 0.08, 0.17, 0.5, 0.83, 0.92 and 1 | Smooth |
| Contrast \| Medium (linear) | `contrast-medium-linear` | contrast \| medium (linear) | The same, its second and sixth nodes 0.02 and its third and fifth 0.03 off the diagonal, darkening below the middle and lightening above | Smooth |
| Contrast \| High (linear) | `contrast-high-linear` | contrast \| high (linear) | The same at 0.04 and 0.06 | Smooth |
| Contrast \| Medium (gamma 2.2) | `contrast-medium-gamma` | contrast \| medium (gamma 2.2) | The medium curve's inner nodes raised to the power 2.2, x and y | Smooth |
| Contrast \| High (gamma 2.2) | `contrast-high-gamma` | contrast \| high (gamma 2.2) | The high curve's, the same | Smooth |
| Non-contrast curve \| Gamma 2.0 | `gamma-2` | non-contrast curve \| gamma 2.0 | The seven xs, each inner y x² | No overshoot (monotone Hermite) |
| Non-contrast curve \| Gamma 0.5 | `gamma-0-5` | non-contrast curve \| gamma 0.5 | The same, √x | No overshoot |
| Non-contrast curve \| Logarithm (base 2) | `logarithm` | non-contrast curve \| logarithm (base 2) | The same, log₂(x + 1) | No overshoot |
| Non-contrast curve \| Exponential (base 2) | `exponential` | non-contrast curve \| exponential (base 2) | The same, 2ˣ − 1 | No overshoot |

- **The names** are `Group | Name`, as darktable's submenus. The pull-down groups them at the last ` | `:
  - under the title Contrast, Compression, Medium and High (linear and gamma 2.2);
  - under Non-contrast curve, Gamma 2.0 and 0.5, Logarithm and Exponential;
  - Linear in no group (`docs/gui.md`, A tool's presets).
- **darktable's arithmetic:** `y -= 0.020` computes in double and narrows to float; `powf` and `logf` are taken correctly rounded from f64, so every platform writes the same nodes (`crates/app/src/testing/darktable.rs`).
- **The blend colour space,** darktable's display RGB for these presets, has no counterpart until blending comes; a preset holds the tool's controls alone.
- **T29** (`docs/tools/curves.md`) holds each preset applied over an edit: every control the preset's.

## Actions

darktable's actions for the module (decision 98), with their Apertrust ids. Built: the tool's own actions, its cursors and `tool-<tool>-enable`; the control, row, group, tab, picker, view and setting actions, and the tool node's elements, come with decision 98's generated actions (planned):

| darktable | Its default | Apertrust |
| --- | --- | --- |
| `channel`, the tabs `R`, `G` and `B` (`dt_action_def_tabs_rgb`) | none | `tool-curves-tabs`, its five tabs, Luma, RGB, Red, Green and Blue (`docs/tools/curves.md`) |
| `mode` (`curve autoscale`), a dropdown | none | not a control: each of the tool's instances holds its own, the Luma and RGB tabs' linked and the Red, Green and Blue tabs' independent, whichever tab is shown |
| `interpolation method`, a dropdown | none | `tool-curves-control-luma_curve_shape`, `-rgb_curve_shape`, `-red_curve_shape`, `-green_curve_shape`, `-blue_curve_shape`, one for each tab |
| `preserve colors`, a dropdown | none | `tool-curves-control-preserve_colours` |
| `compensate middle gray`, a toggle | none | `tool-curves-control-luma_middle_grey_in_centre`, `-rgb_middle_grey_in_centre`, `-channels_middle_grey_in_centre` |
| `curve`, the graph, with no elements | none | the curve has no action of its own |
| `pickers`: `show color`, a toggle, with a point and an area mode | none | `tool-curves-picker-point` and `-area` |
| `pickers`: `create curve`, a toggle | none | not ported (`docs/tools/curves.md`) |
| the `blend` section's widgets | none | not ported: blending is a layer's (`docs/layers.md`, planned) |

The module's own `show`, `reset` and `presets` elements are the node `tool-curves`'s, and `enable` is `tool-curves-enable` (decision 98); `focus` is not ported.

## Gradients

The derivative entry points differentiate against four of the kernel's own values, named by the uniform's gradient slots: a knot's x, y or tangent (linear values, the tangent dy/dx), or a curve's end value or end power. The harness moves each slot's value directly, as AgX's check moves its power.

`main` ignores the slots: it passes `slots` as a literal false, which Slang emits as a run-time argument, and the comparisons then cost nothing measurable. With `--repeat 32`, test 0060's case takes 2.47 ms a pass and the luminance case 1.48 ms, the same as a kernel without slots (2.47 and 1.50 ms).

In darktable's units a node's y also moves the tangents (all of them for a cubic spline, its neighbours' for Catmull-Rom, a cascade through the monotone limiter) and the extrapolation. The kernel's gradients are with respect to its own knots, tangents and ends. So an optimiser over node positions needs either the setup in the kernel, as planned for AgX's curve (`docs/ports/agx.md`, Gradients), or the setup's Jacobian chained on the CPU, at most 20 nodes per curve. That choice is made with reference matching in Phase 3, when the derivative interface takes more than four parameters per pass.

Slots per case, knots in the range most pixels fall in and an end the brightest reach:

| Case | Slots |
| --- | --- |
| `rgbcurve` | R4 y, G2 tangent, B2 x, G end power |
| `rgbcurve-independent` | R2 y, G1 tangent, B1 x, B end value |
| Linked, uncompensated | the red curve's knot 2's y, knot 3's tangent and x, its end power |
| Linked, compensated | the red curve's knot 4's y and x, knot 5's tangent, its end power |

Results, Apple M4, step 1e-3, relative error of reverse mode against central finite differences per slot, and the largest per-pixel difference between forward and reverse mode over the four:

| Case | Slot 1 | Slot 2 | Slot 3 | Slot 4 | Forward vs reverse |
| --- | --- | --- | --- | --- | --- |
| `rgbcurve` | 2.0e-6 | 4.7e-5 | 6.8e-6 | 3.7e-5 | 1.4e-7 |
| `rgbcurve-independent` | 1.3e-5 | 1.2e-5 | 1.1e-5 | 1.8e-5 | 1.2e-7 |
| `rgbcurve-luminance` | 2.0e-6 | 1.6e-5 | 2.4e-5 | 2.5e-5 | 1.4e-7 |
| `rgbcurve-none` | 1.3e-5 | 4.4e-5 | 3.8e-5 | 6.9e-7 | 8.1e-8 |
| `rgbcurve-max` | 2.0e-6 | 1.2e-5 | 1.8e-5 | 2.2e-5 | 1.7e-7 |
| `rgbcurve-average` | 1.3e-5 | 1.4e-5 | 4.3e-5 | 6.4e-5 | 2.1e-7 |
| `rgbcurve-sum` | 2.0e-6 | 1.4e-5 | 1.0e-5 | 1.2e-5 | 1.5e-7 |
| `rgbcurve-norm` | 1.3e-5 | 4.7e-5 | 1.3e-5 | 1.3e-5 | 1.7e-7 |
| `rgbcurve-power` | 2.0e-6 | 4.3e-6 | 2.2e-5 | 8.7e-5 | 1.4e-7 |

With `--synthetic`, every slot passes at 1.2e-4 or better and forward and reverse agree within 2.5e-7, the Curves cases' too, except `rgbcurve-max`'s R5 tangent at 2.8e-3. That gap is the finite differences' own. Every pixel is off by the same 6e-5, since adding ±1e-3 to a tangent near 1.5 in f32 moves it by 1e-3 ± 6e-8. The knot's two segments pull in opposite directions, so the total nearly cancels and the relative error grows. It shrinks as the step grows (1.4e-2 at 1e-4, 2.3e-4 at 1e-2), as such an error does.

Known non-smooth spots, where finite differences straddle a kink, and what an optimiser would use instead, with `s(t) = log(1 + e^{kt}) / k` a softplus of sharpness k (around 10³ for values in [0, 1]):

- **The clamp to [0, 1]** stops the derivative where a spline overshoots: `y − s(y − 1) + s(−y)` instead.
- **Flat below the first knot** (`max(v, x_first)`): `x_first + s(v − x_first)` instead.
- **The change to the extrapolation at the last knot** is continuous in value, not in slope: a smoothstep blend of the cubic and the power law over a band of a few table steps around the knot.
- **A knot's x crossing pixels' values** moves them to the next segment. With the knot's tangent held, the curve's value is continuous there, and so is its derivative with respect to the knot's x, minus the tangent on both sides; only the second derivative jumps, so an optimiser needs nothing smoother.

A value exactly on a knot takes the segment that starts there, and the kernel floors a value below the first knot by the point's side, found with the segment, rather than by `max(v, a.x)` against its segment's start knot. That `max` ties at every knot a value sits exactly on. At a tie Slang's `max` gives each argument half the derivative, which would halve the derivative with respect to the knot's x of every value on it. `curves-rgb`'s R2 x, its knot at 0.6, has 739 of the sweep's channels exactly on it, 363 each at level 1 and saturation 0.4 and at level 2 and saturation 0.7. Halving each one's −0.854, minus the knot's tangent, would put the total 739 × 0.427 = 315 off, a relative error of 1.6e-2. It passes at 1.8e-7.

## Results

Apple M4, every case `Tolerance::DARKTABLE`. A single pass takes about 3.8 ms over 10 MP (exposure's 3.9 ms: memory-bound). With `--repeat 32`, 2.5 ms a pass for three independent curves and 1.5 ms for a linked one with a norm (colorbalancergb: 3.0 ms).

| Case | Module effect (mean ΔE) | ΔE2000 mean | p95 | max |
| --- | --- | --- | --- | --- |
| `rgbcurve` | 21.9 | 0.0038 | 0.0153 | 0.156 |
| `rgbcurve-independent` | 20.4 | 0.0036 | 0.0141 | 0.080 |
| `rgbcurve-luminance` | 8.6 | 0.0020 | 0.0098 | 0.472 |
| `rgbcurve-none` | 10.9 | 0.0028 | 0.0085 | 0.109 |
| `rgbcurve-max` | 7.2 | 0.0015 | 0.0062 | 0.108 |
| `rgbcurve-average` | 10.5 | 0.0013 | 0.0045 | 0.155 |
| `rgbcurve-sum` | 3.0 | 0.0007 | 0.0021 | 0.142 |
| `rgbcurve-norm` | 6.9 | 0.0008 | 0.0031 | 0.068 |
| `rgbcurve-power` | 8.0 | 0.0016 | 0.0078 | 0.094 |

The largest, `rgbcurve-luminance`'s 0.47, is in very dark saturated blues (luminance 0.0062 to 0.0063, blue 0.07). Their luminance sits a table step or two above the first node, 0.0062 linear, where the cubic spline rises from 0 steeply. A simulation of darktable's table on the CPU reproduces the expected render there (mean 3e-7), and the continuous curve's value at these pixels' luminance is up to twice the table's, which the ratio carries into their chroma.

### Two instances

`rgbcurve-instances` runs two instances of the operation, numbered 0 and 1, one after the other at its slot, as the engine plans a tool's instances (decision 140), against darktable's two instances of rgb curve in one history. On the NVIDIA GeForce RTX 5060 (Vulkan, Linux), three runs alike, `Tolerance::DARKTABLE`:

| Case | Module effect (mean ΔE) | ΔE2000 mean | p95 | max | Pixels over max | GPU time, one render |
| --- | --- | --- | --- | --- | --- | --- |
| `rgbcurve-instances` | 21.8 | 0.0055 | 0.0210 | 1.83 | 0 | 1.69 ms, 2 passes |

The same run gives `rgbcurve` and `rgbcurve-luminance`, its two instances alone, the ΔE2000 the Apple M4 gives above, at 0.85 ms a pass each. The two instances in the other order miss darktable's render by a mean of 10.1, so the case checks their order. Its max is above either instance's alone: the first instance's small differences pass through the second's steep curves.

### Curves' tabs

`curves-luma`, `curves-rgb` and `curves-channels` are Curves' three setups as darktable sets them up, each with its curves' ends moved off the corners, and `curves-tabs` all three as instances 0, 1 and 2 (decisions 31 and 140; [Golden cases](#golden-cases)). Curves' `unbind` then `bind` gives back each case's parameters (`ports::rgbcurve`'s tests), so their ΔE is Curves'. On the NVIDIA GeForce RTX 5060 (Vulkan, Linux), two runs alike, `Tolerance::DARKTABLE`:

| Case | ΔE2000 mean | p95 | max | Pixels over max | GPU time, one render | Gradient check |
| --- | --- | --- | --- | --- | --- | --- |
| `curves-luma` | 0.0015 | 0.0046 | 0.0369 | 0 | 0.85 ms, 1 pass | passes, 4 parameters, relative error ≤ 1.3e-5 |
| `curves-rgb` | 0.0036 | 0.0103 | 0.0523 | 0 | 0.84 ms, 1 pass | passes, 4 parameters, relative error ≤ 4.1e-5 |
| `curves-channels` | 0.0029 | 0.0082 | 0.0280 | 0 | 0.85 ms, 1 pass | passes, 4 parameters, relative error ≤ 4.7e-5 |
| `curves-tabs` | 0.0039 | 0.0115 | 0.0990 | 0 | 2.53 ms, 3 passes | the single cases' |

`curves-final-tones` is Curves' Works on Final tones (decision 151): the Luma setup right after AgX, at darktable's defaults, the sidecar's `iop_order_list` darktable's v3.0 order with rgb curve moved after agx. On the Apple M4 (Metal), two runs alike, `Tolerance::DARKTABLE`: a mean ΔE2000 of 0.0022, p95 0.0079, max 0.462, no pixel over the max, 3.5 ms a pass. Its gradient check passes, 4 parameters, relative error ≤ 8.8e-5, and with `--synthetic` ≤ 3.4e-5. `curves-luma`, `curves-rgb`, `curves-channels` and `curves-tabs` give the same ΔE2000 on the M4 as above.

### On the Radeon 780M

On the AMD Radeon 780M (Vulkan through RADV, Linux, a Ryzen 7 8845HS), against references rendered by darktable's official `Darktable-5.6.2-x86_64.AppImage` (decision 103): `apertrust-golden run` with one round of one iteration and no warm-up, so each time is a single render's GPU time, not a median, and `gradient`. Every case passes its tolerance with no pixel over its max.

| Case | ΔE2000 mean | p95 | max | Pixels over max | GPU time, one render | Gradient check |
| --- | --- | --- | --- | --- | --- | --- |
| `rgbcurve` | 0.0038 | 0.0153 | 0.1563 | 0 | 5.0 ms, 1 pass | passes, 4 parameters, relative error ≤ 4.9e-5, forward mode within 1.6e-7 a pixel |
| `rgbcurve-independent` | 0.0036 | 0.0141 | 0.0804 | 0 | 4.9 ms, 1 pass | passes, 4 parameters, relative error ≤ 1.7e-5, forward mode within 1.1e-7 a pixel |
| `rgbcurve-luminance` | 0.0020 | 0.0098 | 0.4715 | 0 | 4.9 ms, 1 pass | passes, 4 parameters, relative error ≤ 2.4e-5, forward mode within 1.6e-7 a pixel |
| `rgbcurve-none` | 0.0028 | 0.0085 | 0.1094 | 0 | 4.9 ms, 1 pass | passes, 4 parameters, relative error ≤ 4.6e-5, forward mode within 1.1e-7 a pixel |
| `rgbcurve-max` | 0.0015 | 0.0062 | 0.1084 | 0 | 4.6 ms, 1 pass | passes, 4 parameters, relative error ≤ 2.1e-5, forward mode within 2.0e-7 a pixel |
| `rgbcurve-average` | 0.0013 | 0.0045 | 0.1546 | 0 | 4.5 ms, 1 pass | passes, 4 parameters, relative error ≤ 1.2e-4, forward mode within 2.9e-7 a pixel |
| `rgbcurve-sum` | 0.0007 | 0.0021 | 0.1419 | 0 | 4.9 ms, 1 pass | passes, 4 parameters, relative error ≤ 1.4e-5, forward mode within 1.5e-7 a pixel |
| `rgbcurve-norm` | 0.0008 | 0.0031 | 0.0678 | 0 | 4.6 ms, 1 pass | passes, 4 parameters, relative error ≤ 4.8e-5, forward mode within 2.3e-7 a pixel |
| `rgbcurve-power` | 0.0016 | 0.0078 | 0.0936 | 0 | 4.5 ms, 1 pass | passes, 4 parameters, relative error ≤ 4.7e-5, forward mode within 1.6e-7 a pixel |

## Test plan

### Golden cases

All in `crates/golden/src/cases.rs`, on mire1.cr2, `disable: &[]` (no later module in the sidecar changes the image), no mask. `rgbcurve` is test 0060 (rgbcurve-indep) unchanged. The other eight are test 0060's sidecar with the rgbcurve entry's curve types, mode, compensation and preserve colours edited and its nodes kept; the linked ones use the red curve's nine nodes, whose first sits above 0.

| Case | Mode | Interpolation | Middle grey compensated |
| --- | --- | --- | --- |
| `rgbcurve` | independent; monotone Hermite curves of 9, 5 and 5 nodes, the green ending below 1 | monotone Hermite | yes |
| `rgbcurve-independent` | independent | cubic spline, Catmull-Rom and monotone Hermite for red, green and blue | no |
| `rgbcurve-luminance` | linked, luminance | cubic spline | yes |
| `rgbcurve-none` | linked, none | Catmull-Rom | no |
| `rgbcurve-max` | linked, max | monotone Hermite | yes |
| `rgbcurve-average` | linked, average | cubic spline | no |
| `rgbcurve-sum` | linked, sum (a sum reaches the extrapolation) | Catmull-Rom | yes |
| `rgbcurve-norm` | linked, norm | monotone Hermite | no |
| `rgbcurve-power` | linked, basic power | cubic spline | yes |

Every interpolation meets both modes, every norm is covered, and compensation is on in half of them.

All nine run the operation where test 0060 does, at darktable's 42 on scene-referred values with no tone mapper, which is where Apertrust runs it by default.

`rgbcurve-instances` holds two instances of the module (decision 140): `rgbcurve-luminance`'s entry as `multi_priority` 0, then `rgbcurve`'s, test 0060's independent curves, as a second entry of `multi_priority` 1, with an `iop_order_list`, darktable's v3.0 order with `rgbcurve,1` after `rgbcurve,0`, so darktable runs them in that order. The harness reads each instance's active entry (`xmp::instance_params`) and plans them as the engine plans a tool's instances, numbered in that order (`ports::plan_instances`). Its gradients are the single cases'.

Curves' cases are the same sidecar with their own entries, written to Curves' setups:

| Case | Setup | Curves | Interpolation | Middle grey compensated |
| --- | --- | --- | --- | --- |
| `curves-luma` | linked, luminance: the Luma tab | (0, 0.04), (0.25, 0.2), (0.5, 0.55), (0.8, 0.85), (1, 0.96) | monotone Hermite | yes |
| `curves-rgb` | linked, none: the RGB tab | (0, 0.02), (0.18, 0.25), (0.6, 0.7), (1, 0.95) | Catmull-Rom | no |
| `curves-channels` | independent: Red, Green and Blue | red (0, 0), (0.3, 0.4), (1, 1); green (0, 0.03), (0.5, 0.45), (0.97, 1); blue (0, 0), (0.4, 0.3), (1, 0.9) | monotone Hermite, monotone Hermite, cubic spline | no |
| `curves-tabs` | the three, `multi_priority` 0, 1 and 2, in that order | as above | as above | as above |
| `curves-final-tones` | `curves-luma`'s, after AgX at darktable's defaults | (0, 0), (0.25, 0.2), (0.5, 0.55), (0.8, 0.85), (1, 1) | monotone Hermite | yes |

`curves-final-tones` keeps its ends at the corners: the input render holds AgX's black a hair below 0 (−9.7e-10) after output colour's conversion, where darktable's pipe has it a hair above. So a lifted black end lifts it in darktable and leaves it black here, a ΔE2000 of 2.33 on 1151 pixels with `curves-luma`'s ends. AgX's output stays below the last node, so its fourth gradient slot is a knot's y, not the end power.

### Tolerance

`Tolerance::DARKTABLE` (mean ΔE2000 ≤ 0.767, max ≤ 2.3) for every case.

### Invariants

- **On the GPU** (`crates/golden/tests/rgbcurve.rs`, run in CI):
  - the identity curve changes nothing in the norm modes, and only negative channels, to 0 as in darktable, in the channel modes, compensated or not, from black to 4;
  - each channel follows the CPU twin of the curve for each interpolation;
  - output stays finite for 0, ±1e6, 1e-30, negative and mixed input, for curves that lift black, overshoot or end at 0, in every mode.
- **On the CPU** (`setup.rs`, `lib.rs`, `apertrust-color` and its `curve.rs`):
  - every interpolation passes through its nodes; the Hermite form equals darktable's `spline_cubic_val`; the natural spline's ends; Catmull-Rom's tangents; monotone Hermite stays monotone over a step; darktable's refusals;
  - the identity is exact at its nodes; compensated nodes become linear (0.5 to 0.1842); the extrapolation of y = x² has power 2;
  - the uniform's layout; the schema's defaults are darktable's, and every parameter reaches the settings; nodes out of order are `NotPorted`.
- **In `ports/rgbcurve.rs`:**
  - test 0060's stored params read as darktable stores them;
  - every case has kernel inputs and four gradient slots inside its curves;
  - each Curves case is what Curves binds, its instances placed by `instance_of` and given back by `unbind` then `bind`.

## Changes after the reference release

`git log $DT_TAG..upstream/master` over the manifest's sources (`rgbcurve.c`, `curve_tools.c`, `rgb_norms.h`, `iop_profile.h`, `imageop_math.h`, `draw.h`, `rgbcurve.cl`) and the helpers the spec names (`colorspaces_inline_conversions.h`, `color_conversion.h`), upstream/master at 37d514c78c, 2026-10-14:

- **Bounds checks, no effect on valid params:** efd77b42de (after fdc1e0ed40 and its revert 3066f48caf) clamps a stored node count to 1 to 20 and refuses an unknown curve type in `interpolate_set` and `interpolate_val`. The reference release could read out of bounds there. Apertrust's schema already limits both.
- **No effect on linear Rec2020, Apertrust's working space:**
  - 4b0878d14a sends `dt_ioppr_uncompensate_middle_grey`'s result through the working profile's encoding (`dt_ioppr_encode_rgb`) where the reference release used the profile's curve only when non-linear. For a linear profile, whose transfer tables darktable marks as linear (`lut[0] = -1`), the encoding passes values through, and it is no HDR transfer.
  - Its `color_conversion.h` change and 6f95aa9f30's are OpenCL HDR transfer code, which the CPU path does not use.
  - a57cda46b0 only declares a new OpenCL image conversion in `iop_profile.h`.
  - 19558f22b6 and 17c17a0832 change JzAzBz in `colorspaces_inline_conversions.h`, which rgbcurve does not use.
  - `imageop_math.h` and `rgb_norms.h` have no changes.
- **No effect on output:** 257e632e67 (int to size_t in the pixel loop), and GUI work: 5524f19175, c033f0e8c5, 8a26f35f92, f8ca5e7679, 6e8673271a, 967628c03b, b8ff325ae0, 9f418626ed, cef1230a39, 36b71d89f9, c2dd84a409, 1cf3e707ec.

## Boundary behaviour

Power-law extrapolation is evaluated from the difference of the input and endpoint logarithms. The exponent is bounded to ±64 before exponentiation, with its coefficient bounded before multiplication. This keeps steep valid curves finite above white and uses the same guard in rendering and both derivative modes. Ordinary image-range comparisons remain against the reference release.
