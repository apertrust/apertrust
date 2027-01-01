# Exposure

## In short

### What the tool is

Exposure is the tool `exposure`, version 3 (decisions 88 and 143). It brightens or darkens the photo as if it had been exposed differently in the camera, and keeps the colours. Its header's tooltip says so (`tool-exposure-description`, [gui.md](../gui.md#the-headers-tooltip)).

- **The operation** is `exposure`, which an unedited photo runs. Exposure owns every parameter of it: darktable's `mode`, `black`, `exposure`, `deflicker_percentile`, `deflicker_target_level`, `compensate_exposure_bias` and `compensate_hilite_pres` (decisions 28 and 32). The port is [../ports/exposure.md](../ports/exposure.md).
- **It is darktable's exposure module** in the first pass (decision 2). It has every control of darktable's `gui_init`, on one untitled tab, with a page of Apertrust's own (decisions 29 and 88). The page is the wireframe's board, which wins where the two differ.
- **Contrast, Pivot and a mid-tones lift** are not Exposure's. They are colour balance rgb's `contrast`, `grey_fulcrum` and `midtones_y`, owned by the Colour Balance tool ([colour-balance.md](colour-balance.md)).
- **Where it is shown:** the Adjust tab of the Complete workspace, after Colour Calibration and before the tone mapper (decision 38). It works on layers.
- **Auto adjust** is the picker read once over its default area, from the wand in the header and the Toolbar's Auto adjust (decision 143; [Auto adjust](#auto-adjust)). **Automatic mode** is darktable's deflicker, the exposure worked out from each photo's raw histogram ([Automatic mode](#automatic-mode)).

### Its controls

Every control id is the English label in snake_case (decision 136). The full table, with what each keeps and how it binds, is [Controls](#controls).

| Control id | Label, and when it shows | Range or choices | Default | Operation parameter |
| --- | --- | --- | --- | --- |
| `mode` | Mode, always | `manual`, `automatic` | Manual | `exposure.mode` |
| `undo_exposure_compensation` | Undo exposure compensation, in manual mode, hidden on a photo with no camera bias | on or off | The photo's: on for a raw | `exposure.compensate_exposure_bias` |
| `undo_highlight_protection` | Undo highlight protection, in manual mode, hidden where the camera held nothing back | on or off | On | `exposure.compensate_hilite_pres` |
| `exposure` | Exposure, in manual mode, with its picker | −18 to +18 EV, step 0.05, track −3 to +4 EV | The photo's: +0.7 EV on a colour raw, 0 otherwise, plus a DNG's baseline exposure on a raw | `exposure.exposure` |
| `meter_at` | Meter at, in automatic mode (darktable's Percentile) | 0 to 100 %, step 1 | 50 % | `exposure.deflicker_percentile` |
| `place_at` | Place at, in automatic mode (darktable's Target level) | −18 to +18 EV, step 0.1 | −4 EV | `exposure.deflicker_target_level` |
| `black_level_correction` | Black level correction, always | −1 to +1, step 0.001, track −0.1 to +0.1 | 0, the photo's black | `exposure.black`, as an offset over the photo's own black |

- **Not in an edit,** kept in settings with the owner `tool:exposure`: `tools.exposure.picker_target` (`middle_grey`, `lightness`, `reference`), `tools.exposure.lightness` (0 to 100 %, default 50 %), and the reference's `tools.exposure.reference_lightness` and `tools.exposure.reference_photo`. They are the closed Picker group's rows ([The page as redesigned](#the-page-as-redesigned)).
- **Computed, not stored:** Exposure applied, the exposure automatic mode computed, shown in automatic mode.
- **From scripts:** `SetControl { tool: "exposure", control: "exposure", value: 1.0, done: true }`, or `apertrust-cli edit --set exposure.exposure=1.7`. `--param exposure.exposure` is refused, since the tool owns it.
- **The main controls** (decision 152) are Exposure with its picker; More holds the rest ([Main controls](#main-controls)).

### Rules a change keeps

- **Off is a no-op.** The tool is on by default, so it has the off rows (decision 115) ([Off (decision 115)](#off-decision-115)).
  - Off, off and on again and reset when off are exact.
  - darktable's match off is held to the whole pipeline's bound.
  - With every control at its default, `bind` returns nothing and instances, cache keys and frames are as with no edit (E0).
- **One owner.** Exposure owns every `exposure` parameter, and Colour Balance owns Contrast, Pivot and the mid-tones lift (decisions 28 and 32).
- **Exposure is darktable's slider as it is,** its default the photo's, so a value means darktable's and a move scales every pixel by one factor, keeping contrast and colour (E4, E8; decision 30). A pasted Exposure means the same on every photo (E6).
- **Black level correction is an offset** over the photo's own black. A black that reaches the white the photo renders goes 0.01 below it, darktable's margin, so the kernel never divides by zero (decision 30).
- **Hidden rows keep their values.** Undo exposure compensation is hidden on a photo with no bias and Undo highlight protection where the camera held nothing back, as darktable hides them (decision 88). Undo exposure compensation keeps its value and its binding while hidden (E31).
- **Automatic mode needs a raw's histogram.** On an image that is not a raw the photo lists Manual alone, Automatic is drawn disabled, and an edit holding Automatic renders as manual mode (E36). The histogram is counted once per photo, only while automatic mode is on (E37).
- **Automatic mode replaces** Exposure and both compensations; Black level correction still applies (E35).
- **The picker writes Exposure alone,** and Black level correction where the pick moves it. Like darktable's, it leaves the black aside, so an area lands on its target only where the black the operation holds is 0 (E50). Auto adjust writes exactly what the picker at its default area writes (E55).
- **The picker follows darktable 5.8.0's checks:** it keeps the black below the white the operation renders, the camera's compensation applied, and declines an area or a target whose Y is at most 1e-5, writing nothing and saying why ([The picker](#the-picker)).
- **What Exposure publishes** for AgX's Match Exposure: manual mode's exposure with its compensations, or in Automatic mode the one it computed, 0 until it has one. With Exposure off it publishes nothing, as no tool that is off does, and Match Exposure reads 0, as darktable does with no exposure on. It differs from what the photo renders with after a histogram count that failed: it is 0, while the photo renders with manual mode's exposure ([port spec](../ports/exposure.md#deliberate-differences)).
- **No explanatory text in the panel.** Explanations are tooltips, results are one-line readouts, and only the pick warnings show inline.
- **Widening a range raises no tool version** (decision 43). The ranges are darktable's, and `its_sliders_are_darktable_s` holds the sliders to them.
- **A tolerance marked proposed is open** (decision 30).

### Built and planned

- **Built:**
  - Every control of darktable's page, on the page as redesigned: the camera's rows, Mode as a Manual | Automatic switch, Picker target with Middle grey, Lightness and Reference, the pick's warnings ([Phases](#phases)).
  - Automatic mode with its Exposure applied readout (decision 87), the picker, and auto adjust (decision 143).
  - Rows E0, E3, E4, E6 to E9, E14, E30 to E37, E50 to E56 but E51 ([Invariants](#invariants), [Results](#results)).
  - The golden case `exposure`, and the whole-pipeline off case.
- **Planned:**
  - The Photo menu's Auto Adjust ▸.
  - The corpus run of the off rows, `off_on_the_corpus`, waits for the corpus helper to skip the samples rawler cannot decode.
  - lavapipe and WARP runs of E30 wait for CI.
  - Layers, with E60 (Phase 4).

### Where the code and tests are

- `crates/tools/src/processing/exposure.rs`: the tool, with `crates/tools/src/processing/exposure/tests.rs` beside it, such as `its_sliders_are_darktable_s`.
- `crates/tools/tests/exposure.rs`: the rows, one test each, such as `e4_exposure_scales_every_pixel_alike`, and the off test `off_renders_as_the_default_pipeline_without_its_operations`. `crates/tools/tests/on_by_default` holds the shared off tests.
- `crates/engine/src/session/tests/auto_adjust.rs`: E55, `e55_exposure_s_auto_adjust_writes_what_its_picker_at_its_default_area_writes`.
- `crates/op/exposure`: the operation. `crates/golden/src/cases.rs`: the golden case `exposure`.

### Checking a change

- `cargo test -p apertrust-tools --test exposure` runs the rows, and `cargo test -p apertrust-tools exposure` the tests in the tool's source. The synthetic rows run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d ([Results](#results)).
- `cargo test -p apertrust-engine auto_adjust` runs E55.
- `cargo run --release -p apertrust-golden -- run exposure` checks the operation against darktable. `cargo run --release -p apertrust-golden -- pipeline --off exposure` checks the tool turned off.
- **Where a row fails,** its proposed bound stays in an ignored test while it is open, and CI checks the parts that hold.

## Details

### Status

Tool `exposure`, version 3. It works on layers. Automatic mode is its one automatic mode, and auto adjust is its picker read once over its default area (decisions 88 and 143; [Auto adjust](#auto-adjust)). It drives one operation, `exposure`, which an unedited photo runs, and owns every parameter of it.

Its header's tooltip says what it does (`tool-exposure-description`, [gui.md](../gui.md#the-headers-tooltip)): "Brightens or darkens the photo, as if exposed differently in the camera." It adds when to reach for it (`tool-exposure-when`): "Usually the first tool to reach for."

It is darktable's exposure module in the first pass (decision 2: rewrite first, improve later). Every control `gui_init` shows is on one untitled tab. Its page is the board's in place of darktable's (decisions 29 and 88), top to bottom:

- Mode.
- In manual mode, Undo exposure compensation and Undo highlight protection, then Exposure with its picker.
- In automatic mode, Percentile and Target level with darktable's computed EC readout.
- Black level correction.
- In manual mode, the closed Picker group, with Picker target and, under it while chosen, Lightness.

The controls are in [Controls](#controls) and [README.md](README.md). Every control is ported.

Exposure is darktable's slider, `exposure.exposure` itself. Its default is the photo's: +0.7 EV on a colour raw, 0 otherwise (decision 30). On a raw it adds the DNG's baseline exposure, the brightening a DNG records for its raw data, as darktable 5.8.0 does ahead of the reference release: +0.9 EV on a Pixel 4a's DNG, so it opens at +1.6 EV ([port spec](../ports/exposure.md#a-dngs-baseline-exposure-_check_baseline_exposure)). Black level correction is darktable's offset over the photo's black (decision 22). Colour Balance rgb's `contrast` and `grey_fulcrum` (Contrast and Pivot) and its Power luminance `midtones_Y` (a mid-tones lift) belong to the Colour Balance tool ([colour-balance.md](colour-balance.md); decision 2), whose table holds their rows.

**Edits version 1 saved.** Version 1's Exposure solved for exact stops through the photo's black, so its value means another exposure on every photo. Version 2's migration leaves it out with a warning, its mark with it, and Exposure renders at the photo's default. No release wrote such an edit. Black level correction and Undo exposure compensation keep their values. Contrast and Pivot, which an older version 1 had, are left out with a warning each, and the photo stays editable.

**Edits version 2 saved.** Undo highlight protection was not ported before version 3 and took only off. So an edit of version 2 or 1 reads it off, as it rendered. Version 3's default is on, as darktable's ([port spec](../ports/exposure.md)). An edit with no Exposure entry has nothing to migrate and takes the new default, on, as an unedited photo does.

**Status:** built, in `crates/tools/src/processing/exposure.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Adjust, after Colour Calibration and before the tone mapper (decision 38).

- Rows E0, E3, E4, E6 to E9, E14, E30 to E37, E50 to E54 but E51, and E56 are tests in `crates/tools/tests/exposure.rs`, with the migration's. E55 is the session's, in `crates/engine/src/session/tests/auto_adjust.rs`. [Results](#results) gives what they measured.
- Automatic mode is built, darktable's deflicker: the raw's histogram is counted on the GPU once per photo while it is on, and the exposure it computes is shown as a computed value ([Automatic mode](#automatic-mode); [port spec](../ports/exposure.md#automatic-mode-deflicker); decision 87).
- Its picker is built ([The picker](#the-picker); [pickers.md](../pickers.md), decision 79). Its quad is on Exposure, its pick goes toward Picker target's lightness, and Picker target and Lightness are kept in settings.
- Its auto adjust is built ([Auto adjust](#auto-adjust); decision 143): the picker read once over its default area, from the wand in its header and the Toolbar's Auto adjust.
- A tolerance or a choice marked "proposed" is open. The [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).
- Its page as redesigned is built (decision 88): [The page as redesigned](#the-page-as-redesigned), in six steps, the last its check against the board. The sections below describe the page as built.

### The page as redesigned

Exposure's page is the wireframe's board for the Exposure tool, making Exposure a darktable tool with a page of Apertrust's own in the first pass (decisions 2, 29 and 131; decision 88). Its controls, their ids, ranges, defaults and bindings, its operation and its processing stay as [Controls](#controls) has them, so no edit, render, tool version or golden case changes. Where this page and the board differ, the board wins.

**Manual mode,** top to bottom, the camera's two rows first as darktable's stack has them:

1. **Mode**, a segmented switch, Manual | Automatic, in place of darktable's list (`ChoiceStyle::Segmented`). On an image that is not a raw the photo lists Manual alone (`ProcessingTool::options`). Automatic is drawn disabled, its tooltip "Automatic needs a raw photo's histogram", and Manual stays selectable. An edit pasted there holding Automatic shows it chosen and disabled until Manual is chosen, and renders as manual mode meanwhile. An edit holding Manual shows the chosen option as anywhere, and only Automatic is disabled, nothing else being there to choose (decision 30). Built: the one segmented choice listed per photo, its unlisted option's reason `tool-exposure-control-mode-option-automatic-unavailable` (`messages::option_unavailable`).
2. **Undo exposure compensation**, its label with the camera's bias, "−⅔ EV" (`ProcessingTool::label_value`, `ValueFormat::Thirds`); hidden on a photo with no bias (`ProcessingTool::visible`), where darktable shows it with "+0.0 EV". darktable's name for it is Compensate camera exposure. Built.
3. **Undo highlight protection**, its label with the exposure it gives back, "+1.0 EV" (`ValueFormat::Decimals(1)`); hidden where the camera held nothing back, as darktable hides it. darktable's name for it is Highlight preservation mode. Built.
4. **Exposure**, its picker on its quad. The picker's tooltip and its hint in the viewer bar say what a pick will do, by Picker target (`Picker::words_by`). The tooltips read "Make an area middle grey" and "Set the exposure so an area reaches a lightness of L 92 %", and the viewer bar reads "Exposure · Make an area middle grey" or "Make an area L 92 %". Built.
5. **The warning lines** (`Row::PickWarnings`), only after a pick that reads clipped pixels, falls short of its target or is declined, one line each, both where the first two hold, the clipped one first, a declined pick's alone. Built: the warnings as the design system's `WarningRow`, nothing shown before a pick, nor after one that went well, both kept until Exposure's picker picks again, a Reference pick leaving them.
6. **Black level correction**, a plain slider with darktable's four decimals. Its tooltip built.
7. **The Picker group**, last on the manual page, after Black level correction, a collapsible group closed at first, in place of Area exposure mapping. **Target**, its first row, a choice setting (`picker_target`, "Picker target" in its full name): **Middle grey**, the default; **Lightness**, its slider under it (`Row::WhenSetting`); **Reference**, the reference row under it (`Row::Reference`). Each option has a tooltip (`Choice::option_tips`), and the closed row's tooltip is the chosen option's. The closed group shows a dot while Target is not Middle grey (`ProcessingTool::group_active`), its tooltip naming what a pick makes of the area, "Picker: 1 set · Set the exposure so an area reaches a lightness of L 92 %". Automatic mode shows no group. Built.

**Automatic mode:** Mode, then Percentile as **Meter at**, Target level as **Place at**, the computed exposure (decision 87's `Row::Computed`) as **Exposure applied**, then Black level correction. Meter at shows its value as a slider's does, darktable's two decimals, "50.00%", and its tooltip names the median. Built.

**The two pickers.**

- **`exposure`** always sets the exposure, toward the target's L: 50 for Middle grey, the Lightness setting, or the reference's. The arithmetic and the black's margin are [The picker](#the-picker)'s correction, unchanged (E50). Like darktable's, it leaves the black aside, so the area lands on its target only while the black the operation holds is 0. A colour raw's own black, −2⁻¹² with Black level correction at 0, or any correction set, moves it off by what the black moves it (an area of 0.05 toward 0.184 with a black of 0.01 lands 0.27 EV short).
  Its warnings are independent (`PickWarnings`):
  - `clipped` where any channel's maximum over the area reaches 0.99 × that channel's maximum at the input (`Reading::input_maximum`).
  - `short` where Exposure is held at ±18 EV and the area falls short of its target by more than 0.05 L. It carries the end, the L reached, the target and whether the pick moved the black (`Short::black`).
  - `declined` where the pick writes nothing, the area's Y or the target's at most 1e-5 (`Declined::DarkArea`, `Declined::BlackTarget`), alone.
  - The L reached is the area's L at the exposure written, held to ±18 EV as the session holds it. It comes from the operation's arithmetic, `(in − b) / (w − b)` on the area's grey, the black it holds included, held to 0 to 100.

  Built.
- **`reference`**, on the Reference row: an area of the exposure operation's input, writing no control (`writes: &[]`). It measures the area by measure mode's arithmetic and hands its L back as `reference_lightness` (`Shown::settings`); the app keeps it with the open photo's path as `reference_photo`. Built, E54.
- **The reference** is kept until it is set again, across photos, folders and restarts, and cleared from the row's ⋯. With Reference chosen and none set, Exposure's picker is disabled (`ProcessingTool::picker_ready`) and the session refuses its `On` (`NotReady`). Clearing the reference while that picker is on, or choosing Reference with none set, sends the settings as `Settings`. The session finds the picker no longer ready, applies nothing and turns it off, and its button is drawn disabled with the tooltip saying why. Built, E53.
- **No measure mode or area mode:** Exposure's picker always sets the exposure; measuring is the reference picker's.

**Settings,** none in an edit, each `owner = "tool:exposure"`: `tools.exposure.picker_target` (`PickerTarget`: `middle_grey`, the default, `lightness`, `reference`); `tools.exposure.lightness`, as it is; `tools.exposure.reference_lightness` (0 to 100 %, one decimal, optional) and `tools.exposure.reference_photo` (text, optional), set and cleared together, the photo's path never sent to the session. `tools.exposure.area_mode` goes; an old key in a settings file stays an unknown key.

**No explanatory text in the panel:** explanations are tooltips, results one-line readouts, and only the pick's warnings show inline, after a pick that needs them.

**Words,** British English the source, American English, Ukrainian and Polish in the same change:

| Where | Words |
| --- | --- |
| Exposure's picker, tooltip and viewer bar hint | Middle grey: "Make an area middle grey". Lightness: tooltip "Set the exposure so an area reaches a lightness of L 92 %", viewer bar hint "Make an area L 92 %". Reference: "Match an area to IMG_2041 (L 62 %)", or "this photo" for the open one. Each is the button's accessible name too. Reference with none set: disabled, "Set a reference first, with the picker on the Reference row" |
| The reference row's picker | Tooltip "Measure an area's lightness and keep it as the reference other photos are matched to"; viewer bar hint "Drag over the area to keep as the reference" |
| The wand, its auto adjust | Tooltip "Set the exposure from the photo" (`tool-exposure-auto_adjust`). In automatic mode: disabled, "Automatic mode already sets the exposure" (`tool-exposure-auto_adjust-automatic`). Toward Reference with none set: disabled, the picker's "Set a reference first, with the picker on the Reference row" |
| Picker target's options, tooltips | Middle grey: "The picked area becomes a normal mid-tone (L 50 %)". Lightness: "The picked area becomes the brightness you set". Reference: "The picked area is matched to the brightness of an area measured on another photo, to even out a series" |
| Lightness | 0 to 100 %, darktable's ramp of greys as its track; tooltip "How bright the picked area ends up, from 0 % (black) to 100 % (white); 50 % is middle grey (CIE L*)" |
| The reference row | Its patch, "L 62 % · IMG_2041", or "· this photo", the whole value in `text_secondary`; the photo gone: the whole value `text_disabled`; none set: "none"; measuring: "measuring…", both in `text_secondary`; ⋯: Clear Reference, Set Reference from an Area |
| Warnings, inline, one line each, in the warning colour, both where both hold, in this order | "The area has clipped pixels", tooltip "Its lightness reads low: pick an area with no clipped highlights"; "Exposure at +18 EV: the area is L 12 %, not 50 %", its tooltip what limited the pick ("Exposure reached its end of +18 EV"), adding "Black level was moved to keep black below white" only where the pick moved the black. Alone, for a pick declined: "The area is too dark: Exposure is unchanged", tooltip "Pick an area that is not black"; "The target is black: Exposure is unchanged", tooltip "Choose a target lighter than L 0 %" |
| Undo exposure compensation | The label with the camera's bias, "−⅔ EV", after it in `text_secondary` |
| Undo highlight protection | The label with the exposure it gives back, "+1.0 EV" |
| Black level correction | Tooltip "Recovers clipped near-black colours when lowered slightly. Do not use it to deepen blacks: use Black point in Dynamic Range with AgX." |
| Mode's Automatic, disabled | Tooltip "Automatic needs a raw photo's histogram" |
| Automatic | Meter at = Percentile, Place at = Target level, their tooltips saying what each measures or sets; Exposure applied = the computed exposure |

**Keyboard and screen readers:** each picker is a toggle button named by its action; Esc ends a pick; Picker target is a choice row, a combo box; a pick is a polite live region saying its warnings, then the control it changed; a hidden row is absent from the tree.

**Steps,** one pull request each, each reviewed before the next, each leaving the tool usable:

1. **Built:** the camera's rows: `ProcessingTool::visible` and `label_value`, `ControlState::visible` and `label_value`, `ToggleRow::value`, the renderer and the messages.
2. **Built:** automatic mode's page: Mode segmented, listing Manual alone on an image that is not a raw, Automatic drawn disabled with its reason (a `Segmented` option disabled); Meter at, Place at and Exposure applied; Black level correction's tooltip; Exposure gone from decision 28's Auto list.
3. **Built:** Picker target with Middle grey and Lightness: `PickerTarget`, `tools.exposure.picker_target`, `Row::WhenSetting`, a tooltip per option in `Choice`, `Picker::words_by`; Area exposure mapping, area mode and measure mode removed; the pick by target; E52. Reference listed but disabled until step 4.
4. **Built:** the reference: Reference choosable in Picker target, the `reference` picker, `Row::Reference` and `ReferenceRow`, its two settings, and `picker_ready` in the tools, the session and the app. The picker turns off when it stops being ready. The check that its photo is still there is built, and so is ⋯; E53 and E54.
5. **Built:** the warnings: `Shown::warnings`, `Reading::input_maximum`, `Row::PickWarnings`, the warning row (`WarningRow`) and the live region.
6. **Built:** checked against the board in every variant, dark and light, and the snapshots reviewed; the camera's rows put first, as darktable's stack has them.

**Rows it adds,** tolerances proposed, built: E52, E53 and E54 in [Invariants](#invariants); E51 went with Auto. E0, E3 and E14 stay as they are, proving the render unchanged.

### Controls

In the first pass Exposure has every control of darktable's page, on one untitled tab with no toggle (decision 29), in the board's order (decision 88). The Row column gives each control's label and when it shows: Exposure, Undo exposure compensation and Undo highlight protection in manual mode and Percentile, Target level and the computed EC readout in automatic mode, as darktable shows them (`Row::When`).

| Control | Row | Kind and range | Default | Changes | Keeps | Binding |
| --- | --- | --- | --- | --- | --- | --- |
| `mode` | Mode, always, a Manual \| Automatic switch (decision 88) | Choice: manual; automatic, darktable's deflicker | Manual | How the exposure is set: by hand, or from each photo's raw histogram | Black level correction, in both | `exposure.mode` = the option, set only where set. An image that is not a raw lists manual alone (`ProcessingTool::options`), as darktable makes the list insensitive on any but a raw of one 16-bit channel, the only raws the engine develops; there an edit holding automatic renders as manual mode, as darktable's `commit_params` leaves it, and can be set back to manual |
| `undo_exposure_compensation` | Undo exposure compensation, in manual mode | Toggle | The photo's: on for a raw | Whether the camera's exposure compensation is undone | Everything, on a photo with no bias | `exposure.compensate_exposure_bias` = the value, set only when it differs from the photo's |
| `undo_highlight_protection` | Undo highlight protection, in manual mode; hidden on a photo whose camera held no exposure back, as darktable hides it, and labelled with what it gives back (decision 88) | Toggle | On, as darktable's first instance | Whether the exposure the camera held back in a highlight-preserving mode is given back: Canon's Auto Lighting Optimizer and Highlight Tone Priority, Fujifilm's DR200 and DR400, Nikon's HLG or else Active D-Lighting, Olympus's gradation, as darktable estimates it from the maker notes, Canon's and Nikon's as darktable 5.8.0 does, ahead of the reference release ([port spec](../ports/exposure.md#the-held-back-exposure-_check_highlight_preservation)) | Everything, on a photo with none held back | `exposure.compensate_hilite_pres` = the value, set only where set; the operation adds the held-back exposure, within −1 to +4 EV, after taking off the camera's bias, as darktable's `commit_params` does |
| `exposure` | Exposure, in manual mode, with darktable's picker on its quad (E50) | Number, −18 to +18 EV, darktable's range, step 0.05, its track over darktable's soft range, −3 to +4 EV (decision 30) | The photo's: +0.7 EV on a colour raw, 0 on a monochrome raw or an image that is not a raw, as darktable's `reload_defaults` sets it; on a raw, plus a DNG's BaselineExposure and BaselineExposureOffset, clamped to ±10 EV, as darktable 5.8.0's adds them | The brightness of every pixel | Contrast and colour: the ratio between any two pixels or channels | `exposure.exposure` = the value, darktable's slider's; the operation subtracts the camera's bias while Undo exposure compensation is on, as darktable's `commit_params` does |
| `meter_at` | Meter at, darktable's Percentile, in automatic mode | Number, 0 to 100 %, step 1 | 50 %, the median | Where automatic mode meters the raw's histogram: the raw value that share of the declared image's photosites reaches | Contrast and colour | `exposure.deflicker_percentile` = the value, set only where set |
| `place_at` | Place at, darktable's Target level, in automatic mode | Number, −18 to +18 EV, step 0.1 | −4 EV | Where automatic mode puts the metered value, in EV below the white point | Contrast and colour | `exposure.deflicker_target_level` = the value, set only where set; the operation applies `target − ev`, ev the metered value's `log2(max(v − b, 1)) − log2(w − b)` on rawprepare's black b and white w, in place of Exposure and both compensations |
| `black_level_correction` | Black level correction, always | Number, −1 to +1, darktable's range, step 0.001, its track over darktable's soft range, −0.1 to +0.1 (decision 30) | 0: the photo's black | Where black sits, as darktable's black level correction | The white point | `exposure.black` = the photo's default (−2⁻¹² for a colour raw) plus the value, within darktable's ±1. In manual mode the tool puts a black that reaches the white the photo renders, w = 2^−(e − β), 0.01 below it, darktable's margin, so the kernel never divides by zero (decision 30). In automatic mode the tool binds it within ±1 alone, and the operation's `prepare` puts a black that reaches the white the photo renders, 2^−e at the computed exposure or at manual mode's without a histogram, 0.01 below it, the tool's own rule (decision 87) |

**Target**, the first row of the Picker group, last on the manual page, in place of darktable's Area exposure mapping section (decision 88), is a setting for its picker, which no edit stores ([README.md](README.md), rule 12). It is kept in settings as `tools.exposure.picker_target` (`Row::Setting`, `PickerTarget`). The options are Middle grey, L 50 %, darktable's default target, the default; Lightness; and Reference. Each option's tooltip says what a pick makes of the area:

- Middle grey: "The picked area becomes a normal mid-tone (L 50 %)".
- Lightness: "The picked area becomes the brightness you set".
- Reference: "The picked area is matched to the brightness of an area measured on another photo, to even out a series".

- **Lightness** shows under it only while Lightness is chosen (`Row::WhenSetting`). It is darktable's target lightness, `tools.exposure.lightness`, 0 to 100 %, 50 % by default, one decimal. Its track is darktable's ramp of the greys of each lightness (`Track::Lightness`, `_paint_hue`, `exposure.c:1123-1151`), and its tooltip is "How bright the picked area ends up, from 0 % (black) to 100 % (white); 50 % is middle grey (CIE L*)".
- **The reference row** shows under it only while Reference is chosen (`Row::Reference`, the design system's `ReferenceRow`). It holds:
  - Its label "Reference".
  - The reference's patch, its L and the name of the photo it was measured on, "L 62 % · IMG_2041", or "· this photo" on the photo it was measured on. The name is dimmed, with its tooltip saying so, once the file is gone.
  - "none" with none set, and "measuring…" while its picker is on.
  - Its picker, "Measure an area's lightness and keep it as the reference other photos are matched to", whose hint in the viewer bar is "Drag over the area to keep as the reference".
  - ⋯ with Clear Reference, which removes both settings, and Set Reference from an Area, its picker's press.

  Whether the photo is still there is asked off the interface's thread as each photo opens and as a reference is set (`pickers::ReferencePhotos`).
- **Exposure's picker toward Reference** says "Match an area to IMG_2041 (L 62 %)". Where the reference was measured on the open photo it says "Match an area to this photo (L 62 %)". With no photo known, as one `--conf` gives, it says "Match an area to L 62 %", and the row then shows the L alone. With none set it is drawn disabled, "Set a reference first, with the picker on the Reference row".
- **Area mode, measure mode and the patches** went with Area exposure mapping: Exposure's picker always sets the exposure, and the reference picker measures. A pick's warnings go where darktable's `gui_update` zeroes what a pick showed (`exposure.c:707-710`): undo, redo, a move through history, the edit's reset or Exposure's, another photo.
- **Settings stay usable** with no photo and while one opens, as the app's own are.

**Exposure applied**, under Place at in automatic mode, is darktable's computed EC, its readout of the exposure automatic mode applies, `%.2f EV` (`exposure.c:1236-1245`). It is a computed value (`Row::Computed`), drawn as the design system's readout row (`ReadoutRow`), with its label "Exposure applied" at the start and the value at the end, "+0.51 EV". Its tooltip is "The exposure automatic mode computed for this photo from its histogram" (decision 88).

The session reports it with the values, from the exposure operation's `computed` on the edit as it renders (`ToolState::computed`). So it shows as soon as the photo is live and its histogram counted, where darktable's stays blank until its preview pipe has run. Where automatic mode has no histogram, on an image that is not a raw or after a count that failed, it is blank, and the photo renders as manual mode.

**What is not ported.** Nothing: Mode, Percentile and Target level are ported with automatic mode, and every value of their ranges is taken (E32).

**Owners.** Exposure owns every `exposure` parameter, darktable's `mode`, `black`, `exposure`, `deflicker_percentile`, `deflicker_target_level`, `compensate_exposure_bias` and `compensate_hilite_pres`. Contrast, Pivot and a mid-tones lift are the Colour Balance tool's `contrast`, `grey_fulcrum` and `midtones_y`, darktable's parameters, and Colour Balance owns every `colorbalancergb` parameter (decisions 28 and 32).

The control `exposure` is the operation parameter of the same name, which the tool owns. So `apertrust-cli edit --set exposure.exposure=1.7` sets +1.7 EV, 1 EV over a colour raw's default, while `--param exposure.exposure` is refused. A script sends `SetControl { tool: "exposure", control: "exposure", value: 1.0, done: true }`, which is the same command a drag ends with.

#### Sliders against darktable

Audited against darktable's `src/iop/exposure.c`, its params and `gui_init` ([README.md](README.md), Sliders against darktable). darktable's columns are its own, in the units its slider shows. No slider here has a factor or an offset (Percentile's "%" format gives none, its range being above ±10). `its_sliders_are_darktable_s`, in `crates/tools/src/processing/exposure/tests.rs`, holds the definition to this table and finds no difference (decision 30).

| Slider | darktable: range, soft range | Digits | darktable's step | Apertrust: range, track | Decimals, step | Differs |
| --- | --- | --- | --- | --- | --- | --- |
| Exposure (`exposure`) | −18 to +18 EV; −3 to +4 EV | 3 | 0.05 EV | −18 to +18 EV; −3 to +4 EV | 3; 0.05 EV | No. The value shown is darktable's, +0.700 EV on a colour raw as first shown, plus a DNG's baseline exposure. A value typed or scripted beyond the soft range widens the track, as darktable's does |
| Percentile (`meter_at`) | 0 to 100 %; none | 2 | 1 % | 0 to 100 %; the range | 2; 1 % | No |
| Target level (`place_at`) | −18 to +18 EV; none | 2 | 0.1 EV | −18 to +18 EV; the range | 2; 0.1 EV | No |
| Black level correction (`black_level_correction`) | −1 to +1, the black itself; −0.1 to +0.1 | 4 | 0.001 | −1 to +1, an offset over the photo's own black (decision 22); −0.1 to +0.1 | 4; 0.001 | No. darktable's slider shows the black, −0.0002 on a colour raw, ours the offset over it, 0 there. The black is held within darktable's ±1, so on a colour raw the control's bottom 2⁻¹² changes nothing, and one that reaches the white the photo renders goes 0.01 below it (decision 30) |
| Lightness (`lightness`), the setting under Picker target, darktable's Area exposure mapping's | 0 to 100 %; none | 1 | 1 % | 0 to 100 %; the range | 1; 1 | No |

Exposure steps by darktable's 0.05 EV, Shift 0.5 EV and Alt 0.005 EV, darktable's coarse and fine steps, growing as a widened track's span does, as darktable's zoom step makes it. A drag and a typed value round to the three decimals shown, as darktable's do. Exposure's range and Black level correction's are darktable's (decision 30); widening a range raises no tool version (decision 43).

#### Tooltips

These are the tooltips (`tool-exposure-control-<control>-promise`), each turned into the rows named. Each says what the control does to the photo, in a photographer's words, close to darktable's meaning and never naming darktable (decision 172); Mode, which has none in darktable, has words of the same kind.

| Control | Tooltip | Rows |
| --- | --- | --- |
| Exposure | Brightens (+) or darkens (−) the whole photo, as if exposed differently in the camera, keeping colours and contrast. Raise it when the photo looks dark. | E4, E6 to E9 |
| Black level correction | Recovers clipped near-black colours when lowered slightly. Do not use it to deepen blacks: use Black point in Dynamic Range with AgX. | E30 |
| Undo exposure compensation | Cancels the exposure compensation set on the camera, returning the photo to the exposure the camera metered. Useful if you exposed to the right on purpose. | E31 |
| Undo highlight protection | Gives back the exposure the camera held back in HDR, highlight preservation, dynamic range or HLG tone modes. Keep Dynamic Range on to avoid blown-out highlights. | E33 |
| Mode | Manual sets the exposure by hand. Automatic sets it from each photo's raw histogram, to even out the exposure of a series. Its Automatic, disabled on an image that is not a raw: "Automatic needs a raw photo's histogram" | E32, E36 |
| Meter at | Where in the raw histogram to measure: 50 % is the median, lower values meter the darker tones, higher values the brighter ones. | E32, E34 to E37 |
| Place at | How bright the measured tone ends up, in EV below white: −4 EV puts it four stops under clipping. | E32, E34 to E37 |
| Exposure applied | The exposure automatic mode computed for this photo from its histogram | E32, E34 to E37 |

#### Transfer functions

- **Exposure** has none: `exposure.exposure` is the control's value, darktable's slider's. The operation scales `(in − b)` by `1 / (2^−(e − β) − b)`, with e the value, b the black and β what it takes off (`taken_off`). β is made of two parts:
  - The camera's bias while Undo exposure compensation is on, `clamp(bias, −5, +5)` as darktable's `_get_exposure_bias` trusts it.
  - Less the held-back exposure while Undo highlight protection is on, `clamp(h, −1, +4)` where it is above 0, as `_get_highlight_bias` trusts it.

  The image context carries both unclamped, and `apertrust-tools` cannot call the exposure crate. So `camera_bias` and `highlight_bias` repeat the bounds, and tests hold them to the operation's.

  So a move of v EV from the photo's default scales every pixel by (w₀ − b) / (w − b), with w₀ and w the whites the default and the value render. That is 2^v where b is 0, and slightly less over a colour raw's black of −2⁻¹² (+3.991 EV for +4 EV with no bias), as in darktable. A negative Black level caps the factor at 1 / −b, as darktable's black does. The default is `default_exposure`, darktable's `reload_defaults` restated, which a test holds to the operation's own.
- **`black_level(v)`** (`BlackLevel`): b₀ + v, held within darktable's ±1, with derivative 1 inside. A black at or above the white the photo renders, w = 2^−(e − β) (`rendered_white`), is put at w − 0.01, as darktable's `gui_changed` puts it, with derivative 0. The reference release compares with the white of its slider's exposure. This compares with the white the kernel divides by, the camera's bias included, as darktable 5.8.0 does and the picker does. On a colour raw the control's bottom 2⁻¹² holds the black at −1.
  - At the photo's default exposure the white is 0.62 with no bias, 0.39 at −0.67 EV of bias and 0.019 at −5 EV.
  - The photo's own black, 0 or below, never reaches a white, so the black is bound only while Black level is set.
  - The margin has a cost. The kernel computes 2^−e − b, and there the GPU's `exp2` error is amplified up to about 100×, estimated at 2e-4 relative at worst. E30 measures it.

### Main controls

Exposure with its picker (decision 152; [README](README.md#the-rules), rule 16); the pick's warnings show whenever it gives them. In Manual, More (3 to 5, by the photo) holds Mode, Black level correction and Picker, and Undo exposure compensation and Undo highlight protection where the photo shows them; one it hides is not counted. In Automatic, Mode, off its default, shows (rule 7) with Exposure applied, and More (3) holds Meter at, Place at and Black level correction.

### Invariants

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| E0 | None: every control at its default | | `bind`; the plan's instances and cache keys; the frame | `bind` returns nothing; instances, keys and frames as with no edit | Exact | Every image |
| E3 | Each control, moved and reset | Exposure +1, Black level correction +0.01, Undo exposure compensation off, Undo highlight protection off, and the four together; then each reset by double-click, Delete and the header's reset | `bind`; frame | As E0 | Exact | Ramp and a synthetic raw, each holding 0.5 EV back; 90D |
| E4 | Exposure | The photo's default −4, −1, −0.01, +0.01, +1 and +4 EV; −18 and +18, the range's ends | Tool output: each pixel's RGB over E0's | One factor for every pixel and channel, so contrast and colour are kept | Spread ≤ 1e-5 relative, on values over 1e-6 (proposed) | Ramp, sweep; 90D, Z 6, X-T5 |
| E6 | Exposure, across a series | The photo's default +1 EV on photos with biases 0 and −0.67 EV | E4's factor at the scene, in EV | The same on both, so a pasted Exposure means the same on every photo | 0.01 EV (proposed) | Ramp in both contexts; 90D and Z 6 |
| E7 | Exposure | −18, the default ±4 and +18 EV | Frame, on the extended ramp | Finite; a brighter grey never renders darker | Exact order, no NaN or infinity | Extended ramp; 90D |
| E8 | Exposure | E4's values | Tool output: E4's factor | darktable's, (w₀ − b₀) / (w − b₀), at biases 0, −0.67 and −5 EV | 1e-5 relative (proposed) | Ramp with biases 0, −0.67 and −5 EV; 90D, Z 6, X-T5 |
| E9 | Exposure and Black level correction | The golden `exposure` case's values, as darktable's sliders show them | The bound parameters; the kernel's inputs | darktable's parameters, and the inputs the golden harness checks against darktable's render | Exact, bit for bit | None: an image that is not a raw, and a colour raw with its bias not compensated |
| E14 | Exposure with another control | Exposure +1, then Black level correction or Undo exposure compensation; and the other way round | Frame | The same whichever was set first | Exact | Ramp; 90D |
| E30 | Black level correction | −1, −0.1, −0.01, +0.01, +0.1, +1: the range's ends and the track's | Tool output, on the ramp | The level set as black renders 0; the grey Exposure renders at 1.0 stays at 1.0; greys between stretch linearly. Where a value puts black at or above the white the photo renders, black goes 0.01 below it (decision 30): at +1 on photos with a bias up to +0.7 EV, at +0.1 on photos with a bias below −2.6 EV; at −1 on a colour raw it stops at −1, darktable's lowest. The margin amplifies the GPU's `exp2` error, which this row measures there | 1e-5 relative (proposed) | Ramp; 90D |
| E31 | Undo exposure compensation | Off, on a raw with bias −0.67 EV; off, on a raw with none | Tool output: E4's factor | Darkens by the bias, 0.67 EV; with no bias, changes nothing | 0.02 EV (proposed); exact | Ramp in both contexts; 90D, Z 6 |
| E32 | Mode, Percentile and Target level, over their ranges | Percentile 0 and 100; Target level −18 and +18; Mode automatic; each beside Exposure +1, as a command and pasted into a saved edit | The edit | Each taken, Exposure +1 kept, with no warning | Exact | None: the edit |
| E34 | Automatic mode across a series | Automatic at 50 % and −4 EV, Black level correction putting the black at 0, on one scene's raw exposed 2 EV under to 1 EV over | The exposure it computes; tool output | Exposures exactly the brackets apart; one image for the series | 1e-6 EV; 1e-3 relative spread (proposed) | A synthetic raw at 2⁻², 2⁻¹, 1 and 2 times, none clipping |
| E35 | Automatic mode | Percentiles 10, 50 and 90 and target levels −4 and −2 EV | Tool output | The frame manual mode renders at the exposure it computes, with both compensations off, as darktable replaces them | Exact | The synthetic raw holding 0.5 EV back with a bias of −0.67 EV, through the export and the viewport |
| E36 | Automatic mode on an image that is not a raw | Automatic at 90 % and −2 EV, beside Exposure +1 | Frame | Manual mode's, as darktable's `commit_params` leaves it; there the edit can be set back to manual and refuses automatic, which the image does not list (decision 88) | Exact | Ramp with no camera |
| E37 | The raw's histogram | Exposure +1 in manual mode; then automatic, then its settings moved | Whether the histogram is counted | None in manual mode; counted once in automatic mode, over the declared image, and kept | Exact | The synthetic raw |
| E33 | Undo highlight protection | Off, on raws whose camera held 0.5 EV and 2 EV back; off, on a raw that held none back | Tool output: E4's factor | Darkens by what was held back; with none held back, changes nothing | 0.02 EV (proposed); exact | Ramp with a bias of −0.67 EV, holding 0.5, 2 and 0 EV back |
| E50 | The picker | A pick on a flat patch, correction, at target lightnesses 30, 50 and 75 % | Exposure's output: the patch's luminance, Y through the input profile the pick reads it through | Becomes the target lightness's grey, 18.4 % at darktable's default 50 %; only Exposure changes | 0.01 EV (proposed) | Five flat patches, four greys from 0.05 to 1 and one of colour, on colour raws with biases 0 and −0.67 EV |
| E52 | Picker target (decision 88) | A pick toward Middle grey and toward Lightness at 50 %, on the same area, Lightness holding 0, 50 or 92 % for Middle grey | The values written | The same | Exact | E50's patches, on colour raws with biases 0 and −0.67 EV |
| E53 | The reference (decision 88) | A reference set on one photo, then a pick toward it on another, Black level correction at 0 on both | Exposure's output: the area's L | The reference's L. The pick leaves Black level correction aside, as darktable's does, so with one set the area lands off by what the black moves it (0.27 EV short for an area of 0.05 toward 0.184 with a black of 0.01), that case is not this row's | 0.01 EV (proposed) | E50's patches on photos with biases 0 and −0.67 EV |
| E54 | The reference picker (decision 88) | A pick of the reference | The edit and its history | Unchanged, no step | Exact | E50's patches, and the session's picker tests |
| E55 | Auto adjust (decision 143) | Run toward Middle grey, Lightness at 70 % and Reference at L 62 %; then, for Middle grey, the picker's default area measured by the reference picker | The Exposure written; the default area's L, by measure mode's arithmetic; the history | The Exposure the `exposure` picker turned on at its default area (`PhotoModeCommand::On`) writes with the same settings, and not the one a pick of the whole photo writes, each target its own; the default area at L 50; one step of Exposure, of source Auto | Exact; 0.01 EV, E50's; exact | The session's synthetic raw (`crates/engine/src/session/tests/auto_adjust.rs`) |
| E56 | Auto adjust's readiness (decision 143) | Manual and automatic mode, toward Middle grey, Lightness, a reference set and none | Whether it can run (`auto_adjust_ready`, and its picker's `picker_ready`) | Ready in manual mode with a target; not in automatic mode, its reason `tool-exposure-auto_adjust-automatic`; not toward Reference with none set, as its picker is not | Exact | None: the values and settings |
| E60 | Each control on a layer, Phase 4 | E4's and E30's values on a full-mask layer at 100 % | Scene, inside the mask | Changes the image as the same values do on the background | As the row it repeats | Ramp |

E52 came with step 3, E53 and E54 with step 4 ([The page as redesigned](#the-page-as-redesigned)), E55 and E56 with auto adjust ([Auto adjust](#auto-adjust)).

#### Off (decision 115)

A tool on by default, so its table has the off rows ([README.md](README.md#rows-every-table-has)), tests of `crates/tools/tests/on_by_default` called from its test file, and the golden harness's whole-pipeline case.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| Off | The tool turned off | At its defaults; holding every value it can move | The plan's instances and cache keys; the frame | As the default pipeline without its operations | Exact | The small raw through the export and the viewport; every corpus raw (instances and keys) |
| Off and on again | The tool turned off, then on | Holding every value it can move | Frame | As before it was turned off | Exact | The small raw through the export and the viewport |
| Reset when off | The tool's reset while it is off | Holding values | Frame | As no edit, the tool on | Exact | The small raw through the export and the viewport |
| darktable's match off | The tool turned off | At its defaults | Frame, ΔE2000 against darktable-cli with `exposure` disabled in its history | The whole pipeline's bound (decision 62) | Mean ≤ 0.01; ≤ 0.01% over 2.3 | Canon EOS 90D (`apertrust-golden pipeline --off exposure`) |

Results:

- Off, Off and on again and Reset when off hold exactly on the small raw through the export and the viewport (`off_renders_as_the_default_pipeline_without_its_operations`).
- Their corpus run, `off_on_the_corpus`, waits for the corpus helper to skip the samples rawler cannot decode.
- darktable's match off holds: mean 0.001, max 0.78, 0% over 2.3.
- Turning the tool off moves Apertrust's own render by mean 21.9, 99.95% over 2.3 ([testing.md](../testing.md#tools-on-by-default-turned-off)).

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/exposure.rs`; the synthetic rows run on CI's software GPUs too. The corpus rows run with `APERTRUST_RAW_CORPUS`, the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d. Where a row fails, its proposed bound stays in an ignored test, open, and CI checks the parts of it that hold; the bound itself is unchanged.

**Where the rows read.** E4, E8, E30 and E31 measure Exposure's own output, the image leaving the exposure operation (the tool output, `docs/tools/README.md`). These rows are about Exposure's maths, darktable's exact multiply. Colour Calibration, darktable's default, runs between exposure and AgX on every colour raw (decision 27) and does not keep them at the scene. It does three things, none of which scales with the image:

- It raises values below 2⁻¹⁶.
- It clips negative RGB to 0.
- It compresses colours beyond the gamut.

At the scene, with the synthetic images balanced as below:

- E4 holds on the ramp (a spread of 2.6e-6) and fails on the sweep (1.1e2, its colours beyond the gamut) and on the 90D, the Z 6 and the X-T5, where colour calibration does not scale with the image.
- E30 fails: relative errors up to 1.0, where Black level puts a grey below black and colour calibration clips it to 0, and 3.9e-4 between.
- E31 holds, a spread of 2.3e-6.

At Exposure's output all three hold, as below.

A synthetic image is already white balanced, so the tests' colour calibration adapts it from the pipeline's own illuminant, D50, not the camera's (README, Test images). The camera's would balance it twice, turning the ramp's greys magenta and, at the frame, failing E7 at −4 EV, green clipping to 0 in the shadows.

| Row | Result |
| --- | --- |
| E0 | Holds, exactly. `bind` sets nothing with every control written at its default, or kept there, Mode, Undo highlight protection, Percentile and Target level included. Frames byte-identical to no edit on the ramp and the sweep at biases 0 and −0.67 EV, and on a small synthetic Bayer raw through the export and the viewport pipes, each on one pipeline that colour balance rgb joins and leaves on the way. On all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| E3 | Holds, exactly. Exposure +1, Black level +0.01, Undo exposure compensation off, Undo highlight protection off and the four together, each reset control by control (`ResetControl`) and by the tool's reset (`ResetTool`), on one pipeline that colour balance rgb joins and leaves between the moves, on the ramp and the synthetic raw's viewport, each holding 0.5 EV back; on the 90D, which holds 0.5 EV back, through the viewport and the export. |
| E4 | Holds, at Exposure's output: spreads of at most 2.0e-7 on the ramp and 2.3e-7 on the sweep, the range's ends included; at most 2.4e-7 on the 90D, the Z 6 and the X-T5, with colour calibration on every colour raw |
| E6 | Holds: the default +1 EV gives factors 3.4e-4 EV apart at biases 0 and −0.67 EV, darktable's black weighing the two photos' whites differently |
| E7 | Holds at −18, the default ±4 and +18 EV: every frame finite, no grey darker than a darker one |
| E8 | Holds: within 9.5e-8, 1.2e-7 and 2.4e-7 relative of darktable's factor at biases 0, −0.67 and −5 EV on the ramp; within 3.3e-7 on the 90D, the Z 6 and the X-T5 at every value, −18 and +18 EV included |
| E9 | Holds, exactly: the case's +1 EV and black 0 bind darktable's parameters and the kernel's inputs bit for bit, on an image that is not a raw and on a colour raw |
| E14 | Holds, exactly: one pipeline sets the first control and then both, another the second and then both, for Exposure with Black level and with Undo exposure compensation, on the ramp and the 90D (viewport and export) |
| E30 | Holds, at Exposure's output: within 5.1e-7 relative at −1, −0.1, −0.01, +0.01, +0.1 and +1, at biases 0, −0.67 and −5 EV, the black held at −1 included; where the black goes 0.01 below the white, 1.3e-7, 1.3e-7 and 4.1e-7 at biases 0, −0.67 and −5 EV. lavapipe and WARP wait for CI |
| E31 | Holds, at Exposure's output: off darkens by 0.6697 EV on a −0.67 EV raw, one factor for every pixel within a spread of 1.8e-7; with no bias, exactly nothing changes |
| E32 | Holds, exactly: each command taken and each pasted value kept, with no warning |
| E34 | Holds: the computed exposures +0.9214, −0.0786, −1.0786 and −2.0786 EV, the brackets apart within one f32 step; at Exposure's output the series within spreads of 1.6e-4, 5.3e-5 and 2.6e-5 relative of the scene at 1, at 2 EV under, 1 under and 1 over, demosaic not scale-invariant to the last bit, median factors 1 within 1e-7 |
| E35 | Holds, exactly, at all six settings, in the export and the viewport |
| E36 | Holds, exactly |
| E37 | Holds: nothing counted in manual mode; 84 × 62 photosites counted once automatic is set, the same counts kept as its settings move |
| E33 | Holds, at Exposure's output: off darkens by 0.4996 EV where 0.5 EV was held back and by 1.9973 EV where 2 EV was, one factor for every pixel within a spread of 1.9e-7; with none held back, exactly nothing changes |
| E50 | Holds, at Exposure's output: each pick writes Exposure alone, and every patch lands within 0.0066 EV of its target, at biases 0 and −0.67 EV and targets 30, 50 and 75 %; the furthest is the darkest, 0.05, which the photo's own black of −2⁻¹², left aside by darktable's rule, moves most |
| E52 | Holds, exactly: Middle grey writes what Lightness at 50 % writes on every patch at both biases, whatever Lightness holds |
| E53 | Holds, at Exposure's output: every patch measured on one photo lands within 0.0065 EV of the reference's L on the other, from a bias of 0 to −0.67 EV and back; the furthest is the darkest, as in E50 |
| E54 | Holds, exactly: the reference picker writes nothing on every patch at both biases, handing its L back alone; in the session it makes no history step |
| E55 | Holds, exactly: auto adjust writes the Exposure the picker turned on at its default area writes toward each of the three targets, each different, and a pick of the whole photo writes another; toward Middle grey the default area measures L 50.0, 0 EV off, one step of Exposure of source Auto |
| E56 | Holds, exactly |

### In the panel

- **Undo exposure compensation is hidden** on a photo that records no bias (`ProcessingTool::visible`, decision 88), where darktable shows it with "+0.0 EV"; it keeps its value and its binding (E31). Its label carries the camera's bias in thirds, as the camera writes it, "Undo exposure compensation −⅔ EV" (`ProcessingTool::label_value`, `ValueFormat::Thirds`), where darktable writes `%+.1f`, "compensate camera exposure (−0.7 EV)". `ProcessingTool::available` still says it can change nothing there, for any client that draws hidden rows.
- **Mode** is a Manual | Automatic switch (`Segmented`, decision 88). On an image that is not a raw, where darktable makes its list insensitive (every raw the engine develops is one of 16 bits in one channel, darktable's test), the photo lists manual alone. Automatic is drawn disabled, its tooltip "Automatic needs a raw photo's histogram". So the switch holding Manual shows Manual as chosen, not dimmed, with only Automatic disabled. An edit pasted there holding Automatic shows it chosen and disabled, Manual live. The switch has no kept marker or reset yet, as no `Segmented` has (docs/gui.md).
- **Undo highlight protection is hidden** on a photo whose camera held no exposure back, as darktable hides it (`ProcessingTool::visible`, decision 88), on as darktable's default is. Its label carries the exposure it gives back, signed with one decimal, "Undo highlight protection +1.0 EV" (`ValueFormat::Decimals(1)`), where darktable writes `%.1f` unsigned.
- **Automatic mode** shows Meter at, Place at and Exposure applied, darktable's Percentile, Target level and computed EC readout, in place of Exposure, its picker and the Picker group, Undo exposure compensation and Undo highlight protection, as darktable's stack does; Black level correction stays. The two pickers, Exposure's and the Reference row's, are not offered there (`ProcessingTool::available`): one on is turned off as Mode becomes Automatic, `On` is refused, and the Toolbar's cursors for them are drawn disabled.
- **Target**, in the Picker group, is a list, a combo box to screen readers, each option's tooltip its own, and Lightness under it while chosen; the picker's tooltip and the viewer bar's words follow it.
- **While closed** the section shows only its title and buttons, no summary of the controls set (docs/gui.md).
- **Tracks:** Exposure's spans darktable's soft range, −3 to +4 EV, and a value typed or scripted beyond it, anywhere in the range's ±18 EV, widens it, as darktable's does, until the row is reset; Black level correction's spans darktable's soft range, −0.1 to +0.1, and widens the same way ([Sliders against darktable](#sliders-against-darktable)).
- **Keyboard:** every row but Mode is a `SliderRow`, a toggle or a list (Picker target), so:
  - Arrows step, Shift steps ten and Ctrl a tenth (Option on the Mac).
  - Home and End go to the track's ends, Delete resets, and Enter edits the value.
  - The toggle, a switch row, has Space but no marker or reset yet.
  - Mode's switch takes Tab to each segment that can be chosen and Space or Enter to choose it.
  - The histogram drag (right of the middle for Exposure, left for Black level correction), with the scopes, sends the same `SetControl` commands.

### Automatic mode

darktable's deflicker ([port spec](../ports/exposure.md#automatic-mode-deflicker)): the exposure that puts the Percentile of the raw's histogram at the Target level below the white point, worked out from each photo. So an edit pasted onto a series of frames brings them to one level, a time-lapse's or a bracketed series'.

- **The histogram** is every photosite of the declared image, whatever its colour, its 16-bit value as decoded, before rawprepare. The engine counts it on the GPU once per photo, only while automatic mode is on (decision 87), so manual mode costs nothing (E37). darktable meters rawspeed's crop. It differs on most raws by a few photosites at the edges, moving the exposure by at most 0.012 EV on the corpus ([port spec](../ports/exposure.md#deliberate-differences)).
- **The exposure** is `target − ev`, ev the metered value in EV below rawprepare's white point: Raw Black/White Point's levels move it, as they move darktable's. It replaces Exposure and both compensations. Black level correction still applies (E35). The operation puts it 0.01 below the white the computed exposure renders where it reaches it. The tool binds it in automatic mode within darktable's ±1 alone, since its own bound knows only Exposure's white.
- **On an image that is not a raw** there is no histogram, and automatic mode renders as manual mode (E36).
- **The computed EC readout** shows the exposure applied, reported with the values, before the frame that applies it.

### The picker

darktable's picker on Exposure (`exposure.c:1211-1218`), an area picker of the exposure operation's input, on Exposure's quad. Its tooltip says what a pick makes of the area, by Picker target (above). A pick is `Exposure::pick`, darktable's `color_picker_apply` and `_auto_set_exposure` (`:866-973`). The session applies it as one change ([pickers.md](../pickers.md#what-a-pick-writes)):

1. The area's mean RGB, through the pipe's input profile to XYZ D50, darktable's `matrix_in`. That is the profile Input Colour Profile holds, which colorin reports and the session hands the pick in its reading (`Reading::input_profile`, decision 26): the camera's matrix by default on a colour raw and linear Rec2020 otherwise. With none, nothing is picked: in a pipe without colorin, as darktable returns with no input profile, or on a colour raw with no matrix, which colorin does not render. Then to Lab, its a and b set to 0, and back: the grey of its lightness.
2. **The target:** Picker target's lightness, L 50 for Middle grey, darktable's default, the Lightness setting for Lightness, or the reference's L for Reference (decision 88); toward Reference with none set the picker is not ready, and nothing is written.
3. **Correction,** darktable's: the target's grey, Y of L; the exposure `−log2(Y / Y_target)`, the white floored at 1e-20 as darktable's `white2exposure` floors it. To that it adds the camera's bias where Undo exposure compensation is on, and takes off the held-back exposure where Undo highlight protection is. The operation takes the bias off and gives the held-back exposure back, so the area renders at the target where the black the operation holds is 0. Any other black, the photo's own or Black level correction's, shifts it, since darktable's correction leaves the black out too. Where it equals Exposure's value nothing is written. Where the black the operation holds is at or above the new white, Black level correction is written so the black sits 0.01 below it, darktable's `_exposure_set_white`. That white is `Y / Y_target`, the one the operation renders at 1.0 with the camera's compensation applied, `2^−(e − β)`, as the binding's, darktable 5.8.0's comparison (commit 9195d35176); the reference release compares with `2^−e`, its slider's. Middle grey picks exactly what Lightness at 50 % picks (E52).

- **Declined,** as darktable 5.8.0 declines it (commit 362a3b8288): where the area's Y or the target's is at most 1e-5, a black area or a target of L 0 %, no exposure maps one to the other, so nothing is written. The pick's warning says which, "The area is too dark: Exposure is unchanged" or "The target is black: Exposure is unchanged" (`PickWarnings::declined`); darktable says nothing.
- **Bounds:** darktable bounds neither value; the session holds them to their ranges, Exposure's ±18 EV.
- **Undo highlight protection** takes its held-back exposure off what the pick writes where it is on: darktable's `_auto_set_exposure` adds it to the exposure it inverts (`:957-959`).
- **A change of Picker target or Lightness** applies the latest reading again toward the new target, as darktable's settings callback does (`:1170-1175`).
- **From the well** (decision 104; built, 104.6): the Exposure cursor, with no default key, its icon `pick-exposure` (the pipette with a star of three lines), turns the `exposure` picker on as its quad does, the same `PhotoModeCommand::On`. The pick applies at once from the area the picker holds, toward Picker target. Then it follows the area live, its warnings following, and the cursor stays chosen while the picker is on ([cursors.md](../cursors.md#a-cursor), [pickers.md](../pickers.md#on-the-photo)). Its face is disabled while the picker is not ready, toward Reference with none set.
  The `reference` picker has a cursor of its own, Exposure · Reference, with no default key, its icon `pick-exposure-reference` (the pipette with a triangle). It turns the picker on as the Reference row's button does, and its face is disabled while `--conf` gives the reference, as the row's button is.
- **Auto adjust** reads this picker once over its default area ([Auto adjust](#auto-adjust)).
- **darktable's measure mode is gone** (decision 88): the reference row's picker, `reference`, measures an area instead, by measure mode's arithmetic. It takes the L the area renders at at the current exposure, held to 0 to 100, and hands it back as `reference_lightness`, written nowhere in the edit.

### Auto adjust

Built (decision 143). Exposure's auto adjust is `AutoAdjust::Pick` of its `exposure` picker: the picker read once over its default area, darktable's 2 % to 98 % of the photo on each axis, never shown on the photo. Its pick is written toward Picker target, Middle grey by default, or Lightness or Reference as the person has chosen. It writes exactly what the picker turned on at its default area writes ([The picker](#the-picker)): the wand and the picker are two doors to one measure. It overwrites Exposure, and Black level correction where the pick moves it, as the picker does.

- **From** the wand in the header, left of ↺, and the Toolbar's Auto adjust ([gui.md](../gui.md#auto-adjust)), with no default key: `tool-exposure-auto_adjust`, its tooltip "Set the exposure from the photo"; the Photo menu's Auto Adjust ▸ is planned.
- **In Automatic mode** the wand is disabled, its tooltip "Automatic mode already sets the exposure" (`ProcessingTool::auto_adjust_ready`, `tool-exposure-auto_adjust-automatic`), never switching the mode, and the Toolbar's run skips Exposure.
- **Toward Reference with no reference set** it is disabled, as the picker is (`picker_ready`).
- **A shortcut, not a second mode:** what the picker already does in Manual mode, in one click, one change of source Auto that one Undo reverts.

### Design choices

- **Exposure's meaning:** darktable's slider, `exposure.exposure` as it is, its default the photo's, so the value shown is darktable's and a move renders as darktable's does (decision 30).
- **Black level's meaning:** an offset over the photo's own black, darktable's black level correction, held within darktable's ±1. A black that reaches the white the photo renders goes 0.01 below it, darktable's margin, so the kernel never divides by zero. A negative one limits how far Exposure brightens, as darktable's black does, so the same Black level means different things on different photos.
- **Undo exposure compensation's default:** the exposure operation's, on for any raw and off for an image that is not one, so its untouched value never changes the render. It is hidden on a photo that records no bias (decision 88).
- **Decimals shown:** darktable's (`dt_bauhaus_slider_set_digits`), Exposure 3 and Black level correction 4. So Ctrl's tenth of a step, 0.005 EV and 0.0001, darktable's finest, is sent as shown. A value is rounded to them before it is sent, so a step finer than the row shows sends nothing a reader cannot see.
- **The picker:** declared in the definition, `exposure`, an area picker writing Exposure and Black level and reading Picker target and Lightness. Its words follow Picker target (`words_by`). It is named by its slider's quad (`End::Picker(id)`, its end item), as darktable's page has it and Colour Balance's pickers are ([The picker](#the-picker)).
- **Control ids:** the labels' English words in snake_case (decision 136), bound to the operation's parameters, darktable's names: `mode`, `undo_exposure_compensation` (`compensate_exposure_bias`), `undo_highlight_protection` (`compensate_hilite_pres`), `exposure`, `meter_at` (`deflicker_percentile`), `place_at` (`deflicker_target_level`) and `black_level_correction` (`black`, which the control offsets).
- **Automatic mode's parameters:** in the operation's schema since version 2, so its tool's version 3 holds them with no migration: their defaults do not change.
- **Undo highlight protection's default:** on, as darktable turns it on for a module's first instance and the operation's default is (decision 21). So a Canon raw with its Auto Lighting Optimizer on renders 0.5 EV brighter than before, as darktable renders it. The whole-pipeline comparison still writes darktable's compensation off and the exposure Apertrust applies (decision 62).
- **Mode's sensitivity:** disabled on an image that is not a raw, as darktable's `gui_update` makes it, where darktable also resets the mode to manual in the history; Apertrust leaves the edit as it is, rendering it as manual mode, since an edit pasted onto a series must keep its rule for the raws in it.
- **Picker target in place of the area exposure mapping** (decision 88): one choice that says what a pick will do, in place of darktable's area mode. Picker target and Lightness are kept in settings, not in the edit; an old `area_mode` key in a settings file stays as an unknown key.
- **The computed EC readout:** a computed value's row, the value the session reports from the operation's own computation. It is signed and has its unit as a slider's value does, as the wireframe shows it. darktable's `%.2f EV` has no plus sign.
- **Edits version 1 saved:** their Exposure, in exact stops, is left out with a warning; no release wrote one (decision 48).

### Phases

- **Built (Phase 2, step 6 of `docs/gui.md`, and the first pass, decision 2):** darktable's page, with rows E0, E3, E4, E6 to E9, E14 and E30 to E32: Mode, Undo exposure compensation, Undo highlight protection, Exposure, Percentile, Target level and Black level correction, with no Advanced controls (decision 29).
- **Built (version 3):** automatic mode, darktable's deflicker, with E32 and E34 to E37 and its computed EC readout (decision 87); the tool's version unchanged, its defaults being too.
- **Built (version 3):** Undo highlight protection ported, with E33: the held-back exposure read from the maker notes as darktable reads it, given back by default ([port spec](../ports/exposure.md)).
- **Built:** darktable 5.8.0's Canon Highlight Tone Priority, 1 EV more on top of the Auto Lighting Optimizer's, and Nikon's Active D-Lighting read under any colour space but HLG, ahead of the reference release. A Nikon Z 9 with Active D-Lighting normal opens 0.33 EV brighter than darktable 5.6.2 renders it, as darktable 5.8.0 does.
- **Built (Phase 2, decision 79's 79.7):** the picker, with E50 ([The picker](#the-picker)): its pick and its settings kept in settings.
- **Built (Phase 2, decision 88, step 1):** the camera's rows, hidden where the photo gives them nothing to do and labelled with its value.
- **Built (Phase 2, decision 88, step 2):** automatic mode's page: Mode a Manual | Automatic switch, Automatic disabled with its reason on an image that is not a raw; Meter at, Place at and Exposure applied; Black level correction's tooltip; Auto dropped.
- **Built (Phase 2, decision 88, step 3):** Picker target with Middle grey and Lightness in place of Area exposure mapping, the picker's words by its target, area mode and measure mode gone, with E52.
- **Built (Phase 2, decision 88, step 4):** the reference: its row, its picker, its two settings, Exposure's picker waiting for one, with E53 and E54.
- **Built (Phase 2, decision 88, step 5):** the two warnings, `Reading::input_maximum` filled by the session, and the live region saying the warnings' words.
- **Built (Phase 2, decision 88, step 6):** the page checked against the board, its differences fixed, and the camera's rows first, as darktable's stack has them.
- **Built:** darktable 5.8.0's picker checks, the black against the white the operation renders and a near-black area or target declined with its warning, and the exposure Automatic mode computed published for Match Exposure, ahead of the reference release ([The picker](#the-picker); [port spec](../ports/exposure.md)).
- **Built (Phase 2, decision 143, step 3):** auto adjust, the picker read once over its default area from the wand, disabled in Automatic mode and toward Reference with none set, with E55 and E56 ([Auto adjust](#auto-adjust)).
- **Phase 4:** layers, with E60.
