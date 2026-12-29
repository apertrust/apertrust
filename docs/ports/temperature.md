# Port spec: white balance (temperature)

## Source

darktable's master at commit 19b8bd7bcd (`5.7.0+2603~g19b8bd7bcd`), ahead of 5.8.0's tag (decisions 3 and 27); at 5.8.0's tag the spec is checked against the release with the port-module skill's steps for an upstream change. The reference is darktable's CPU path.

- `src/iop/temperature.c`: `legacy_params()`, `reload_defaults()` (with `_find_coeffs` and `_calculate_bogus_daylight_wb`), `_own_coeffs()`, `_params_mode()`, `_wb_from_params()`, `commit_params()`, `_update_preset()`, `gui_update()` and `process()`.
- `src/common/colorspaces.c`: `dt_colorspaces_conversion_matrices_rgb`.
- OpenCL: `data/kernels/basic.cl` (`whitebalance_1f`, `whitebalance_1f_xtrans`).

## Status

Ported. The kernel is `slang/temperature.slang` in `crates/op/temperature`, with its operation and setup in `src/lib.rs`.

- **Ported:** mosaics with red, green and blue filters, Bayer and X-Trans.
- **Not ported:** four-colour sensors and monochrome raws, which return `NotPorted`.
- **Against darktable:** with the same parameters, rawprepare then temperature match darktable's master and the reference release within 9.5e-7 (Results). darktable's default coefficients equal Apertrust's.
- **GPUs:** checked on one, the Apple M4.
- **From master** (decision 27; `docs/tools/white-balance.md`, The move). The changes are:
  - version 5 with `late_correction`;
  - "as shot to reference" gone, and its migration from version 4;
  - As shot and Camera reference applying the photo's own coefficients (`_own_coeffs`, `_params_mode`);
  - what it applied carried in the image context as `pipe->wb` (`_wb_from_params`).

  `raw-run --reference master` renders with darktable's nightly build of that commit, and `--reference next` with 5.8.0's package (decision 166); every other check, the exit test included, stays on the reference release, which gets As shot with the late correction as "as shot to reference".
- **Off** (decision 115): a plain skip, coefficients 1 and no late correction, as master's disabled module is (Setup).

## Purpose

The second operation of the raw stage. It multiplies each photosite by its filter colour's coefficient, so a neutral surface reads the same in red, green and blue before demosaic and highlight reconstruction, which both work better on balanced data. By default the coefficients are the camera's as-shot white balance, normalised so green is 1.

In the first pass it is darktable's white balance module's, White balance (`docs/tools/white-balance.md`, decision 27). Colour calibration after demosaic adapts the light, as in darktable's scene-referred workflow. A White balance drag runs the raw stage and demosaic again (decision 12).

## Pipeline

- **darktable position:** after rawprepare and invert (order 3.0), before highlight reconstruction and demosaic.
- **Domain:** scene-referred, raw.
- **Input and output:** the prepared mosaic, `f32`, black at 0 and white at 1, in and out (`Format::Mosaic`), with its position on the sensor (decision 21).
- **Assumes earlier modules:** rawprepare.
- **Layer support:** background only, as for the whole raw stage.

## Parameters

darktable params version 5, 24 bytes: `red`, `green`, `blue`, `various` (f32), `preset` (int), `late_correction` (gboolean).

| Name | darktable field | Type | Range | Default | Owner | Meaning |
| --- | --- | --- | --- | --- | --- | --- |
| Red, green, blue | `red`, `green`, `blue` | f32 | 0 to 1,000,000 (`apertrust_color::white_balance::COEFFICIENT_MAX`); darktable's `$MIN` and `$MAX`, 0 to 8, are its sliders' | the as-shot coefficients over green's | White balance (Raw multipliers; temperature and tint a view of them) | The multiplier of each filter colour's photosites |
| Fourth colour | `various` | f32 | 0 to 1,000,000, as the others | the fourth as-shot coefficient, or 1 | White balance (Emerald, not ported) | The fourth colour of a four-colour sensor; unused on red, green and blue ones |
| Preset | `preset` | choice: `as_shot`, `spot`, `user`, `d65`, `unknown` (darktable's -1), and `camera` (decision 27), darktable's values 5 on, a camera preset's position in its list | | `as_shot` | White balance (Light; the tool stores which camera preset by name and writes `camera` for any) | The mode: As shot (`as_shot`) and Camera reference (`d65`) apply the photo's own coefficients, whatever is stored (`_own_coeffs`); the others the stored ones. `unknown`, stored coefficients with no mode, takes As shot or Camera reference where they equal the photo's within 1e-5 each (`_params_mode`, `dt_dev_equal_chroma`); `camera` applies the stored ones |
| Late correction | `late_correction` | bool | | on for a colour raw with a colour matrix, else off | White balance, its toggle Prepare for Colour calibration in Raw multipliers | darktable's "prepare data for color calibration": colorin completes the correction towards the camera's D65 reference, D65 over the applied coefficients; never in Camera reference |

Without a camera, the defaults are darktable's for an image that is not a raw: every coefficient 1, `as_shot`, no late correction.

## Parameter versions

| Version | Change | Migration |
| --- | --- | --- |
| 2 | `temp_out` and three coefficients | Version 3 with `various` NaN |
| 3 | Four coefficients | Version 4 with `various` NaN, the stored one dropped, and `preset` unknown (-1) |
| 4 | Adds `preset` | Version 5: "as shot to reference" (4) becomes `as_shot` with `late_correction` on; every other preset keeps its value with it off, the camera's presets after it (5 on) one lower |
| 5 | Adds `late_correction`; "as shot to reference" gone | |

Apertrust's schema is version 2 and holds version 5's fields; `from_version_4` restates darktable's migration on its values, which reading darktable's blobs uses. The tool's schema has no migration: an edit's entry under the tool id `temperature` is not read as White balance.

The operation's decoder of darktable's parameters (`src/darktable.rs`, decision 51) reads versions 2 to 4, the reference release's, through this chain, and master's version 5, and refuses version 1, which darktable does not read. Versions 2 and 3 have no mode, so they decode to `unknown` without the late correction. darktable makes their fourth coefficient NaN, even version 3's stored one. The decoder makes it 1, which is unused on the sensors ported and no value of the schema. A version 5 mode that is no mode darktable stores, 4 (the header with the camera's name) or below -1, decodes to `user`. darktable applies the stored coefficients as it does user modified's (`_own_coeffs`), and labels it user modified, unless a 4's coefficients match one of the camera's presets. The golden harness reads the From White balance cases' temperature through it (`crates/golden/src/ports/channelmixerrgb.rs`). Golden sidecars carry versions 3 to 5, most of them darktable's integration tests' version 3. White balance owns every `temperature` parameter, so `--param` and `Command::Set` refuse them and a sidecar's are dropped; an edit's are White balance's values.

## Defaults (`reload_defaults`)

In the scene-referred workflow, for a raw with colour filters:

1. **`_find_coeffs`**, the first of these that applies:
   - the as-shot multipliers, when the first three are normal numbers above zero;
   - daylight's from the camera's colour matrix (`_calculate_bogus_daylight_wb`): one over each row sum of `XYZ_to_CAM · sRGB_to_XYZ`, darktable's sRGB matrix. For a DNG, `XYZ_to_CAM` is the embedded matrix darktable derives from the file's calibration tags (`docs/ports/colorin.md`);
   - the camera's first entry in darktable's white balance presets (`data/wb_presets.json`), whatever its name and tuning, its first three channels, the fourth green's (the image context's `white_balance_presets`, decision 27);
   - 2, 1, 1.5.
2. **Divided by green's.**
3. **The mode and the late correction:** darktable's is As shot, the late correction on when the camera has a valid colour matrix and off when it has none (the second branch, `_find_coeffs`' coefficients with no matrix). Apertrust's too, since color calibration runs by default (decision 27).

darktable's other use of its presets in `reload_defaults`, a camera's Daylight preset as camera reference without a matrix, compares the reader's lowercased names with "Daylight" and "DirectSunlight" and never matches. So camera reference is 1, 1, 1 there in darktable and in Apertrust.

As shot applies the as-shot coefficients here, and with the late correction colorin multiplies by the D65 coefficients over them later. So the image reaches color calibration at the camera's D65 reference, with as-shot balance for demosaic and highlight reconstruction.

The D65 coefficients are the daylight multipliers of step 1, so a DNG's CameraCalibration and AnalogBalance, and the adaptation of a matrix calibrated away from D65, move them. In the corpus, the 5D Mark III's and the Pixel 4a's move by their CameraCalibration, the Q2's by the adaptation of its D50 matrix.

A true monochrome raw keeps every coefficient at 1, and temperature stays off.

## Setup on the CPU (`commit_params`)

The mode picks the coefficients (`_params_mode`, `_own_coeffs`): As shot's and Camera reference's the photo's own, darktable's `chr->as_shot` and `D65coeffs` (the defaults' and `d65` below), the others' the stored ones. `prepare` turns them and the camera's colour pattern into a coefficient per position of the pattern, at most 36 for X-Trans's 6×6, so the kernel needs no colour logic, and adds the mosaic's top-left photosite on the sensor.

What it applied reaches the operations after it as darktable's master carries it, `pipe->wb` (`_wb_from_params`, decision 27): `Temperature::applied_white_balance` gives:
- the coefficients it applies;
- the camera's D65 ones (`d65`: daylight's from the matrix on a colour raw with one, else 1);
- Camera reference;
- the late correction and whether it ran.

The planner asks for these before any `prepare` and hands them to every operation in the image context's `applied_white_balance`. The late correction is `late_correction`'s, never in Camera reference or on a raw without colour filters, where nothing is applied. colorin and highlight reconstruction complete it from there, D65 over the applied coefficients, only where it ran. The buffer's own bookkeeping, darktable's `dsc`, stays in the output's image description: `prepare` writes the coefficients into its `white_balance` and scales its `maximum` by them.

**With White balance off** (decision 115), `temperature` is left out of the plan, as darktable's pipe skips a module off. darktable's master still runs `commit_params` for the disabled piece, whose `_wb_from_params` then applies nothing: coefficients 1 and no late correction. So with nothing in the image context from `temperature`, colorin and highlight reconstruction complete no late correction either. The reference release's disabled module still handed colorin the late correction for "as shot to reference" (`src/iop/temperature.c:707-725` there); the exit test's `--off white_balance` case writes White balance off to it as `temperature` on at coefficients 1, user modified (decision 62).

## Per pixel (`process`)

`out = in · coeffs[FC(row, col, filters)]`, with darktable's `filters` (or its X-Trans table) shifted by rawprepare's crop, so the colour is the one on the sensor.

Apertrust's kernel looks up the coefficient of the photosite's position on the sensor: the mosaic's corner (decision 21), plus the pass's origin and the pixel.

## Neighbourhood and scale

- **Neighbourhood radius:** none; per photosite.
- **Scale dependence:** none; the raw stage runs at full resolution (decision 12).
- **Row strips** (decision 14): where the mosaic is larger than the GPU binds at once, the kernel runs in bands of rows, each binding the band's rows of its input and output. It takes its first row from the pass header's origin and indexes the whole mosaic less the header's `input_base` and `output_base`.
- **Region-of-interest changes:** none.

## Precision and special values

- One multiplication in `f32`, as darktable's.
- The range check keeps coefficients finite. Defaults are clamped into the range so a strange camera cannot stop planning.

## CPU and OpenCL differences in darktable

None in the result: `whitebalance_1f` and `whitebalance_1f_xtrans` multiply by `coeffs[FC(...)]` as the CPU code does.

## Deliberate differences

- **The fourth coefficient** defaults to 1 when the camera records three, and when the defaults come from a preset entry. darktable keeps whatever the decoder reports. From a preset entry it keeps 0 in the defaults and 1 over green in the as-shot coefficients, which is unused on red, green and blue sensors.
- **Light's Auto runs Apertrust's estimator,** planned with the page over darktable 5.8. It finds the light along the daylight locus under which the most of the photo comes out grey (decision 156), and writes the same coefficients as White balance's auto adjust. darktable's Auto is its "from image area" over the default box, grey-world, which greys out a photo one colour dominates.
- **A coefficient is bounded at 1,000,000** (`apertrust_color::white_balance::COEFFICIENT_MAX`), where darktable's parameters take any float. Its `$MAX` of 8 is the sliders' range, and `_temp_tint_callback` stores past it what temperature and tint give, which grows without bound where a channel's response nears 0. Over a grid of the two ranges on rawler's 717 colour matrices, 65 of the 31.6 million points whose coefficients are all finite and not negative pass a million. A negative coefficient, which darktable stores and renders too, is refused.
- **The as-shot coefficients are held to the sliders' 0 to 8** (`apertrust_color::as_shot_coefficients`, `white_balance::COEFFICIENT_SLIDER`), where darktable keeps `chr->as_shot` unclamped: As shot's defaults stay where the sliders reach.
- **Four-colour and monochrome sensors are not ported.**
- **darktable's NaN fourth coefficient,** which its migration from versions 2 and 3 writes, decodes as 1 (Parameter versions): no value of the schema is NaN, and the fourth colour is unused on the sensors ported.
- **The late correction as Light writes it:** darktable's `_update_preset` turns it on only coming from Camera reference to As shot or a camera preset, and only while color calibration adapts (`dt_dev_cat_is_active`). Otherwise it keeps it. It has a checkbox, White balance's Prepare for Colour calibration. As shot and User modified write it on wherever the camera has a colour matrix, as the defaults hold it, color calibration adapting by default (decision 27). A camera preset keeps the stored value, coming from Camera reference too, where `_update_preset` sets it to `dt_dev_cat_is_active` (`temperature.c:1274-1277` at the commit decision 27 names).

## Tool binding notes

White balance, darktable's white balance module, owns every parameter (decision 27; `docs/tools/white-balance.md`, `docs/tools/README.md`). It is built (`crates/tools/src/processing/white_balance.rs`).

- **Light's options** write the four coefficients and `preset` together, as darktable's `_preset_tune_callback` does. Two options differ:
  - Pick an area… turns the picker on and writes nothing;
  - From Colour calibration names the handed-over state and writes nothing.

  A pick writes red, green, blue and `preset`, keeping the fourth, as darktable's `color_picker_apply` does.
- **Moving a coefficient, temperature or tint** writes `preset` user modified, keeping the late correction, as darktable's `gui_changed` and `_update_preset` do; **setting `preset`** to as shot or camera reference writes the coefficients Light's option writes, as its `_preset_tune_callback` does, as shot with the late correction too (Deliberate differences). As shot and Camera reference apply the photo's own coefficients whatever is stored, so the stored ones only show what they are.
- **The label** is the mode, as master's `gui_update` names it: As shot or Camera reference by `preset` alone, whatever the coefficients; User modified otherwise, From image area while its picker holds it.
- **`late_correction`** is owned, its control Prepare for Colour calibration.
- **Temperature and tint** are darktable's model of the coefficients through the camera's matrix, a view of them.
- **`various`** is a control not ported, in no row. Light's options, but for Pick an area…, write it with the other three coefficients, as darktable's `_temp_params_from_array` does: the fourth as-shot coefficient or 1, this operation's default.

- **The camera's presets** (decision 27; `docs/tools/white-balance.md`, The camera's presets) are in Light's list, with no Finetune, from darktable's `wb_presets.json`, which `apertrust-raw` reads into the image context and this operation's `defaults` read for `_find_coeffs`' fallback. The tool stores a camera preset by darktable's name where darktable stores its position in the list, and binds `preset` as `camera`, which applies the stored coefficients, the late correction as stored.

The picker (from image area) is White balance's, designed in [pickers.md](../pickers.md) (decision 79): the means of the mosaic's CFA colours over the area, at temperature's input.

The readout `chroma_grid` (decision 156) is Apertrust's own and has no darktable counterpart. It counts the mosaic's cells at temperature's input, before its coefficients, by ln(G/R) and ln(G/B) into 128 × 128 bins, for White balance's and Colour calibration's auto adjust. It has a CPU reference in this crate (`src/chroma_grid.rs`, `chroma_grid::reference`). It has no derivative entry point, as the raw stage has none ([decision 156](../decisions/0156-auto-adjusts-light-grey-pixels-along-the-daylight-locus.md#the-readout-chroma_grid-on-temperatures-input)). Its uniforms are its own, bound at 3 apart from `main`'s, which stay as they were, and hold the pattern's colours and none of the coefficients, so White balance's values leave its key. The cells are aligned to the pattern on the sensor, an X-Trans cell a third of the 6 × 6 pattern each way; a three-colour image is read as RGBA, each pixel a cell, since no linear DNG renders yet. Planned: its hosting while White balance is off, and row windows for a mosaic larger than one binding (decision 14), which gets no readout until then.

## Actions

darktable's actions for the module (decision 98), with their Apertrust ids. Built: the tool's own actions, its cursors and `tool-<tool>-enable`; the control, row, group, tab, picker, view and setting actions, and the tool node's elements, come with decision 98's generated actions (planned):

| darktable | Its default | Apertrust |
| --- | --- | --- |
| `settings`: `as shot`, `user modified`, `camera reference`, toggles, and the `settings` dropdown | none | the options of the Light preset row, `tool-white_balance-preset_row-light_presets`: As shot, Custom, Calibration reference and the camera's presets |
| `settings`: `from image area`, an area picker | none | `tool-white_balance-picker-spot`, and its cursor `tool-white_balance-cursor-spot`, on K, Apertrust's own default |
| `finetune`, a slider | none | not ported: Light's list holds the camera's presets with no Finetune (`docs/tools/white-balance.md`) |
| `temperature`, `tint`, sliders | none | `tool-white_balance-control-temperature`, `-tint` |
| `red`, `green`, `blue`, `various`, the coefficients' sliders | none | `tool-white_balance-control-red`, `-green`, `-blue`; `various` (Emerald) is not ported |
| `prepare data for color calibration`, a toggle | none | `tool-white_balance-control-prepare_for_colour_calibration` |

The module's own `show`, `reset` and `presets` elements are the node `tool-white_balance`'s, and `enable` is `tool-white_balance-enable` (decision 98); `focus` is not ported.

## Gradients

None: the raw stage exports no derivatives (decision 21).

## Test plan

- **`apertrust-golden raw-run`:** the raw stage and colorin on the GPU with their defaults, against darktable's render with the same parameters, Apertrust's mode and late correction included. `--white-balance` sets the state on both sides: `defaults`, As shot with the late correction (decision 27); `as-shot`, without it, so colorin applies none; `camera-reference`, on master and 5.8.0 alone, since the reference release applies the stored coefficients in Camera reference where they apply the camera's D65 ones, so the harness refuses it there; `user`, the as-shot coefficients times 1.1, 1 and 0.9, user modified, with it. The reference release takes As shot with the late correction as "as shot to reference", a camera preset one position higher, and has no `user` with it. `--reference master` renders with master's darktable-cli and `--reference next` with 5.8.0's (decision 166), version 5 written as it is, highlight reconstruction off on both sides, its other changes since the reference release not ported.
- **`apertrust-golden raw-defaults`:** darktable's own coefficients, from a render in the display-referred workflow with temperature removed from the history and Apertrust's rawprepare parameters written in, as each colour's slope against rawprepare's output computed from the raw.
- **Engine test** (`crates/engine/tests/pipeline.rs`): rawprepare then temperature on a sensor cropped at odd coordinates, where red and blue would swap if the colours came from the crop.
- **Unit tests:**
  - the defaults (as shot, daylight from the matrix, last resort, not a raw);
  - the coefficient per position;
  - the migration of every version 4 preset;
  - the camera's presets one lower;
  - the mode and coefficients applied for each preset and for `unknown` within and past 1e-5;
  - what is not ported.
- **`chroma_grid`** (`src/chroma_grid/tests.rs`, `crates/engine/src/pipeline/readouts/tests/chroma_grid.rs`):
  - the cells, aligned and every k-th, on Bayer, X-Trans and three colours;
  - each exclusion, clipped, near black and off the grid, on its own;
  - the weights;
  - the decode;
  - on every adapter, the GPU's counts against the CPU reference on synthetic Bayer and X-Trans mosaics in a viewport pipeline and a three-colour image, every count equal, the cells kept 1e-5 from a bin's edge;
  - its key left by White balance's values;
  - no readout over one binding;
  - on three corpus raws as rawprepare gives them, the 5D Mark IV, the X-T5 and the Q2 (ignored, the corpus under `APERTRUST_RAW_CORPUS`), every count is equal. The exceptions are the counts a cell within 1e-5 of a bin's edge moves, within its bin's neighbours.

## Results

Apple M4, darktable's five test raws and the 40 raw.pixls.us samples.

- **`raw-run`:** rawprepare then temperature with their defaults match darktable within 9.5e-7 on 30 of the 33 mosaics both decoders read, Bayer and X-Trans. The three that differ, by up to 3.0e-3, are Sony's lossy ARWs, whose decoders seed their dither differently (decision 23).
- **`raw-defaults`:** darktable's default coefficients equal Apertrust's on all 33, within the 4 decimals compared (rawler's and rawspeed's as-shot multipliers agree).
- **`raw-run`, the whole raw stage and colorin, on the reference release:** 27 of the 29 corpus mosaics darktable-cli 5.6.2 loads pass, as before version 5. This holds at the defaults, As shot with the late correction written as "as shot to reference", and at As shot without it. The two lossy ARWs fail for their decoders. Of darktable's test raws the X-T4 and X-T3 pass; the 40D's mean of 4.0e-5 is its camera matrix (`docs/ports/colorin.md`) and the RX100 III's ARW is lossy.
- **`raw-run --reference master`**, darktable's master at 19b8bd7bcd, version 5 written as it is, highlight reconstruction off on both sides: 28 of the 30 corpus mosaics its darktable-cli loads pass in each of four states. The states are:
  - the defaults (As shot with the late correction);
  - As shot without it;
  - Camera reference;
  - user coefficients (as shot times 1.1, 1, 0.9) with it.

  The worst mean of a pass is the Pixel 4a's, 7.0e-7 to 8.6e-7. The two failures are the lossy ARWs again; master's darktable-cli also loads the X-E4's lossy RAF, which passes. The test raws as on the reference release.
- **Test 0174's migration on master:** darktable's master renders the sidecar as it is, version 4 at "as shot to reference". The render is byte for byte the same as with that entry at version 5, As shot with the late correction. Without the late correction it renders differently; `from_version_4` gives the same.
- **The exit test** (`pipeline`, on the reference release): 27 of 29 pass, as before.
- **`chroma_grid`'s cost** at 61 MP, a 9504 × 6336 Bayer mosaic, 603,000 cells at k = 5. The time is its entry point's GPU time by timestamps, the median of 50 after 10 to warm up, measured twice (`cargo test --release -p apertrust-engine chroma_grid_s_cost -- --ignored --nocapture`):
  - 0.49 ms in each of four runs (least 0.48), within the 1 ms bound, on a mosaic whose cells spread over the grid;
  - 1.40 and 1.62 ms (least 1.32) where every cell falls in one bin, the atomics on it contending, within that case's 2 ms bound.
- **`chroma_grid` on corpus raws,** as rawprepare gives them (`cargo test --release -p apertrust-engine chroma_grid_counts_as_its_reference_on_corpus_raws -- --ignored --nocapture`), on the M4:
  - the 5D Mark IV: 446,826 cells counted, 871 near an edge, every count equal;
  - the X-T5: 474,684 cells, 826 near an edge, 6 bins moved by 22 in all;
  - the Q2: 466,276 cells, 1,095 near an edge, 6 bins moved by 42.

  Every move is within a bin of a cell near an edge.

## Open questions

None.
