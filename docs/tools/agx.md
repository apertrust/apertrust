# AgX

## In short

### What the tool is

AgX is the AgX method of Dynamic Range, the tool `dynamic_range` (version 1), its method `agx` on the tool's Method row, after Sigmoid (decision 142; [README.md](README.md#tone-mappers)). The person uses it to fit the scene's light into what a screen or a print can show, with natural highlights and colours. It is darktable's AgX in the first pass (decision 2), with a page of Apertrust's own (decisions 131 and 141): two tabs, Tones and Colours, in photographers' words. Sigmoid has the same two tabs ([sigmoid.md](sigmoid.md)), so a switch of method reads the same, and the tab selected stays across it.

- **The operation** is `agx` ([../ports/agx.md](../ports/agx.md)). The tool owns all 35 of its parameters, each with its control. Its defaults are the operation's, darktable's scene-referred defaults, so an untouched tool sets nothing.
- **An edit holding no method is AgX's.** A new photo starts on the Default tone mapper's method (`engine.tone_mapper`), Sigmoid unless set, so AgX is a switch of method away.
- **Where it is shown:** the Complete workspace's Adjust tab, after Exposure and before the Tone Equalizer (decision 38). It works on the background only until layers come (decision 33).
- **Auto adjust** is Fit to photo's picker read once over its default area, from the wand in the header and the Toolbar's Auto adjust (decision 143; [Auto adjust](#auto-adjust)). It is ready only while AgX is the method.

### The page and its controls

Every control id is the English label in snake_case under the prefix `agx_` (decisions 136 and 142). The operation's parameters keep darktable's names. The main controls are below. [Controls](#controls) has all of them, with their steps and when each shows.

| Tab, group | Control id | Label | Range | Default | Parameter owned |
| --- | --- | --- | --- | --- | --- |
| Tones | `agx_fit_to_photo` | Fit to photo, a line with its picker | none | none | writes White point and Black point |
| Tones | `agx_contrast` | Contrast | 0.1 to 10 | 3 | `curve_contrast_around_pivot` |
| Tones | `agx_white_point` | White point, with its picker | 0.1 to 20 EV | 6.5 EV | `range_white_relative_ev` |
| Tones | `agx_black_point` | Black point, with its picker | −20 to −0.1 EV | −10 EV | `range_black_relative_ev` |
| Tones | `agx_highlight_roll_off` | Highlight roll-off | 0 to 10 | 3.3 | `curve_shoulder_power` |
| Tones | `agx_shadow_roll_off` | Shadow roll-off | 0 to 10 | 1.5 | `curve_toe_power` |
| Tones, Look | `agx_keep_hues` | Keep hues | 0 % to 100 % | 60 % | `look_original_hue_mix_ratio` |
| Tones, Curve | `agx_subject_exposure` | Subject exposure, with its picker | Black point to White point | 0 EV | `curve_pivot_x` |
| Tones, Curve | `agx_subject_brightness` | Subject brightness, with its picker | 0 % to 100 % | 18 % | `curve_pivot_y_linear_output` |
| Tones, Curve | `agx_fit_margin` | Fit margin | −50 % to +200 % | +10 % | none: the pickers' and Match Exposure's margin |
| Colours | `agx_colour_style` | Colour style: Blender-like, Smooth, Unmodified; Custom | a list | Blender-like | none: it writes the primaries' controls |
| Colours | `agx_colour_adjustments` | Colour adjustments, drawn inverted | a toggle | On | `disable_primaries_adjustments` |
| Colours, Before the curve | `agx_red_fade`, `agx_red_hue_shift` (green and blue alike) | Red fade, Red hue shift | 0 % to 99 %, ±30.0° | 29.46 % and +2.0° for red | `red_inset`, `red_rotation` (green and blue alike) |
| Colours | `agx_base_primaries` | Base primaries | a list of six | Rec2020 | `base_primaries` |

- **Tones** starts with the read-only strip of the curve over the photo's light, then Fit to photo, Contrast, White point, Black point and the two roll-offs, with darktable's warnings at their ends. Look and Curve are closed groups. Look holds Gain, Shadow lift, Brightness, Saturation and Keep hues. Curve holds the subject, the two starts, Output white and black, Keep S-shape, Curve gamma and Fit margin. The per-colour sliders' tracks are painted as darktable paints them.
- **Colours** opens on Colour style, then Colour adjustments. While it is on, Before the curve holds the per-colour fades and hue shifts, and After the curve holds Reverse all, Copy from before, Restore all, Hue back all and the per-colour restores and hue backs. Base primaries is last.
- **Match Exposure** is in the tool's ⋯, darktable's read exposure, not on the page.
- **Presets:** darktable's six, under AgX in the header's presets pull-down, with Method at AgX.
- **The main controls** (decision 152) are the Method row, Fit to photo and Contrast. More (8) holds the rest of Tones and the Colours tab ([Main controls](#main-controls)).

### Rules a change keeps

- **An untouched tool sets nothing.** With every control at its default, `bind` returns nothing, and instances, cache keys and frames are as with no edit (row A0 of the [invariants](#invariants)).
- **Off is a no-op** (decision 115). The tool is on by default, so it has the off rows: off, off and on again and reset when off are exact, and darktable's match off is held to the whole pipeline's bound ([Off](#off-decision-115)).
- **One owner per parameter.** The tool owns all 35 `agx` parameters (decisions 4, 28 and 29). `apertrust-cli --param` refuses them, and an edit that holds one loses it with a warning when read.
- **The values are darktable's.** Each golden case's values bind to darktable's parameters bit for bit, but three that sit one f32 step off, and each slider has darktable's range, step and digits (row A4, and `its_sliders_are_darktable_s`).
- **Subject exposure is stored in EV.** Its binding writes `curve_pivot_x` from it and the range, so moving the range keeps the subject's exposure. Its slider follows the input range (decision 30; rows A5 and A7).
- **Fit margin binds nothing.** Only the pickers and Match Exposure read it, and moving it writes nothing into the range (rule 13, decision 30; row A8).
- **Curve gamma is never written** by a pick, by Match Exposure or by Keep S-shape (decision 63).
- **Colour style writes the primaries alone.** Each option writes 17 controls and never the curve, the look, Saturation or Keep hues.
- **The strip draws the operation's curve.** It uses `apertrust-color`'s `agx_curve`, the one the operation renders, and stores and sends nothing.
- **Export profile as a base is refused** as not ported (decision 26; row A6).
- **Background only** until layers come (row A3, decision 33).

### Built and planned

- **Built:** the tool and its Method row; the page's tabs, rows, groups, names and words; Colour style; the read-only strip with the photo's light behind it; the painted tracks; the five pickers; Match Exposure and Copy from before; the curve's warnings; auto adjust; darktable's six presets; and the invariant rows A0 to A13.
- **Planned:**
  - darktable's edits choosing the method, with their import (decision 142; [roadmap](../roadmap.md) step 51.7);
  - the base primaries' Export profile, which the operation refuses until it reads the output profile;
  - the Photo menu's Auto Adjust ▸;
  - bindings that round a value as darktable's slider does, before the end of Phase 3;
  - Colour style's options as dropdown items of the row's action (decision 98);
  - the corpus run `off_on_the_corpus`, waiting for the corpus helper;
  - the hand check against darktable 5.6.2, left to the maintainer.

### Where the code and tests are

- `crates/tools/src/processing/dynamic_range.rs`: the definition, with `dynamic_range/colour_style.rs` for Colour style and `dynamic_range/tests.rs` for the slider and picker tests.
- `crates/tools/tests/dynamic_range.rs`: the invariant rows A0 to A9 and A13, and the off rows.
- `crates/engine/src/session/tests/auto_adjust.rs`: rows A11 and A12.
- `crates/engine/src/pipeline/readouts/tests/input_histogram.rs`: row A10, the strip's histogram.
- `crates/app/src/tests/agx_page.rs` and `crates/app/src/tool_panel/`: the frame tests of the page.
- `crates/ui/src/components/agx_curve.rs`: the design system's `AgxCurve`, the strip.
- `crates/tools/src/painted.rs`: `agx_stops`, the painted tracks.
- The operation: `crates/op/agx`, specified in [../ports/agx.md](../ports/agx.md), and `apertrust-color`'s `agx_curve` (`crates/color/src/agx_curve.rs`).

### Checking a change

- `cargo test -p apertrust-tools --test dynamic_range` runs the invariant rows, and `cargo test -p apertrust-tools dynamic_range` the tests in the tool's source. The synthetic and CPU rows run on any adapter, software ones included.
- `cargo run --release -p apertrust-golden -- run agx` checks the operation against darktable-cli. The golden cases are `agx`, `agx-default`, `agx-highlights`, `agx-edges` and `agx-auto-gamma`.
- `cargo run --release -p apertrust-golden -- pipeline --off dynamic_range` checks the tool turned off against darktable-cli with `agx` disabled, on the Canon EOS 90D raw.

## Details

### Status

The AgX method of Dynamic Range, the tool `dynamic_range`, version 1. Its method `agx` is on the tool's Method row, after Sigmoid, the simpler. It is the method of an edit holding none: a new photo starts on the Default tone mapper's, Sigmoid unless set (decision 142; [README.md](README.md#tone-mappers)). Built: the tool `dynamic_range`, its Method row above the tabs, and the ids below under the prefix `agx_`. It works on the background only until layers come. With them a layer may choose it as its own method, replacing the background's within the layer's mask (decision 33). Its auto adjust is Fit to photo's picker read once over its default area ([Auto adjust](#auto-adjust)).

Dynamic Range's header tooltip says what it is for (`tool-dynamic_range-description`, [gui.md](../gui.md#the-headers-tooltip)): "Fits the scene’s wide range of light into what a screen or print can show, so highlights roll off smoothly and colours look natural. Two methods: Sigmoid, the simpler, and AgX, inspired by Blender’s." Find Tool… finds it by its title and by AgX, sigmoid, filmic, tone mapping, tone mapper, view transform, display transform, profile, look, film and highlight recovery. AgX's segment of the Method row says what AgX is for (decision 142).

It is darktable's AgX in the first pass (decision 2). It is a method of Dynamic Range in the Complete workspace's Adjust tab, a darktable tool with a page of Apertrust's own (decisions 131 and 141). The page has two tabs, Tones and Colours, in photographers' words ([The page](#the-page)). Its processing and stored values are darktable's.

It drives one operation, `agx` ([../ports/agx.md](../ports/agx.md)), which every photo runs, and owns all 35 of its parameters, each with its control. Its defaults are the operation's, darktable's scene-referred defaults ([README.md](README.md), rule 4), so an untouched tool sets nothing.

**Status:** built as Dynamic Range's method, in `crates/tools/src/processing/dynamic_range.rs`, with the Method row (decision 142). Its page of Apertrust's own is built (decision 141), in its five steps: the page's tabs, rows, groups, names and words, Colour style, the read-only strip and the painted tracks ([Steps](#steps)). The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Adjust, after Exposure and before the Tone Equalizer, in [README.md](README.md)'s order (decision 38).

- **As built** ([In the panel](#in-the-panel)) it has the page below:
  - the Tones and Colours tabs;
  - the closed groups Look and Curve on Tones, and the plain groups Before the curve and After the curve on Colours;
  - each row shown where darktable's `gui_changed` shows it (decision 29);
  - the ids the English labels' (decision 136), [Controls](#controls) giving each beside the parameter it stores.
- Colour style, a preset row on Colours, and the read-only strip over Tones are built ([Colour style](#colour-style), [The strip](#the-strip)). So are the per-colour painted tracks ([The page](#the-page)).
- Its rows are tests in `crates/tools/tests/dynamic_range.rs` and the tool's source, and the panel's in `crates/app/src/tool_panel/`: its page in `processing/tests.rs`, its pickers in `picker_rows/tests.rs` and its actions in `line_rows/tests.rs`, and the Method row's place over the tabs in `crates/app/src/tests/agx_page.rs`; [Results](#results) gives what they measured.
- A choice marked proposed is open; the [design choices](#design-choices) are settled.
- Sigmoid is Dynamic Range's other method, built (decision 146; [sigmoid.md](sigmoid.md)); Filmic joins with its port. The Default tone mapper setting, the method a new edit starts on, is built, Sigmoid by default. So a new photo starts on Sigmoid, and AgX is a switch of method away. darktable's edits choosing the method are planned with their import (decision 142; [roadmap](../roadmap.md) step 51.7).
- Measures and test images are in [README.md](README.md).

### The page

AgX's page is the wireframe's board for AgX, two tabs, Tones and Colours, making it a darktable tool with a page of Apertrust's own in the first pass (decisions 2, 29, 131 and 134; decision 141). Its operation, its parameters, their ranges, defaults and bindings are as [Controls](#controls) has them, so no render or golden case changes and edits from darktable render as they did. Only the page is Apertrust's: names, tabs, groups, row order, what shows where, tooltips, Colour style, the read-only strip and the painted tracks. Where this page and the board differ, the board wins. Built, steps 2 to 5: the tabs, rows, groups, names and words, Colour style, the strip and the tracks.

**The page follows how often each job comes:**

| The photo | What a person reaches for |
| --- | --- |
| Most photos | Nothing: AgX's defaults stand |
| Highlights look grey, or the photo looks flat | Fit to photo, then White point and Contrast |
| Clipping or blocked shadows | White point or Black point, then the roll-offs |
| Too much or too little colour | Saturation, in Look |
| Bright colours turning odd | Keep hues, in Look, then Colour style |

The first three jobs are on Tones' first view, with no group to open; Saturation and Keep hues sit in Look, beside the rest of the grade after the curve, and Colours opens on Colour style and the per-colour rows, drawn with no group to open. Sigmoid's page has the same two tabs (decision 146), so a switch of method reads the same, and the tab selected stays across it. Each tab's tooltip says what it holds, in plain words.

**Tones,** top to bottom:

1. **The read-only strip** (`Widget::AgxCurve`): darktable's show curve. It shows the curve over the input range from Black point to White point, the subject and where the straight part ends at each side. It is drawn from the tool's curve, `apertrust-color`'s `agx_curve`, the one the operation renders. Behind it is the photo's light as the curve reads it, the operation's `input_histogram` readout ([The strip](#the-strip), [Gaps](#gaps), 1).
2. **Fit to photo,** a line row, its label then the `agx_fit_to_photo` area picker at its end: darktable's auto tune levels, setting White point and Black point, one history step ([The pickers](#the-pickers)).
3. **Contrast,** the slider reached for most, first among the sliders, right under the one-click Fit to photo.
4. **White point** and **Black point,** each with its picker.
5. **Highlight roll-off, Shadow roll-off,** with darktable's warnings at their ends ([The curve's warnings](#the-curves-warnings)).
6. **Look,** a collapsible group, closed at first: **Gain, Shadow lift, Brightness, Saturation, Keep hues,** a grade after the curve. The first three's tooltips say Exposure is the first place to brighten.
7. **Curve,** a collapsible group, closed at first, most-used first:
   1. Subject exposure and Subject brightness, each with its picker;
   2. Highlights start, Shadows start;
   3. Output white, Output black;
   4. Keep S-shape, then Curve gamma while Keep S-shape is off;
   5. Fit margin, last.

**Colours,** top to bottom:

1. **Colour style,** a preset row (`Row::Preset`, `agx_colour_style`) over darktable's Reset primaries menu: Blender-like, Smooth and Unmodified. Each option writes the primaries of its name and nothing of the curve, the look, Saturation or Keep hues, and so turns Colour adjustments on, as darktable's Reset primaries items do ([Colour style](#colour-style)). It shows Custom once a value it wrote moves.
2. **Colour adjustments,** a toggle drawn inverted: darktable's disable adjustments, on by default, its stored value darktable's. The rows below it but Base primaries show while it is on, as darktable shows them.
3. **Before the curve,** a plain group: Red fade, Red hue shift, Green fade, Green hue shift, Blue fade, Blue hue shift.
4. **After the curve,** a plain group: Reverse all with Copy from before at its end; then, while Reverse all is off, Restore all, Hue back all, and Red restore, Red hue back, Green restore, Green hue back, Blue restore, Blue hue back.
5. **Base primaries,** last.

**The per-colour tracks** are painted as darktable paints them (`_paint_slider_gradient`, `agx.c` at the reference release), unfilled, by hue at full value: red at 0°, green at 120°, blue at 240° ([Gaps](#gaps), 5). Each is one of two tracks of the definition:

- `Track::AgxPurity { primary, attenuate }` for a fade (attenuating) and a restore;
- `Track::AgxHue { primary, reverse }` for a hue shift and a hue back (reversed).

Both are painted by `apertrust_tools::painted::agx_stops` at darktable's 20 stops, each stop's colour `dt_HSV_2_RGB`'s of the ramp's HSV, shown as it is. They are fixed: painted once, as darktable does, they follow no control. darktable gives these sliders no soft range, so each stop sits at its place. Where a slider has one, the stops are rescaled from the soft range onto the hard one as `_paint_slider_gradient` does, and the ramp in view is whole. Restore all and Hue back all have plain tracks, as darktable's.

| Rows | Track |
| --- | --- |
| Fade | The colour to white |
| Restore | White to the colour |
| Hue shift | The colour turned −60° to +60°, at 70 % saturation |
| Hue back | The same, reversed |

**The tool's ⋯** gains Match Exposure, darktable's read exposure, the action `agx_match_exposure` ([The actions](#the-actions)). It leaves Fit to photo's line.

**Words,** British English the source, American English, Ukrainian and Polish (`tool-dynamic_range-…` in the four `tools.ftl`). A tab's tooltip, and a row's, gives the effect in a photographer's words, close to darktable's meaning and never naming darktable (decision 172), as "How far above the subject the curve stays straight before bending into the highlights. May clip highlights." Gain's, Shadow lift's and Brightness's say Exposure is the first place to brighten. Exposure's Black level correction tooltip names Black point (`docs/tools/exposure.md`). Every explanation is a tooltip; only the roll-offs' warnings sit inline.

**The names,** darktable's word beside each:

| darktable | Apertrust |
| --- | --- |
| settings, primaries (tabs) | Tones, Colours |
| auto tune levels | Fit to photo |
| read exposure | Match Exposure, in ⋯ |
| white relative exposure, black relative exposure | White point, Black point |
| contrast | Contrast |
| shoulder power, toe power | Highlight roll-off, Shadow roll-off |
| slope, lift, brightness (look) | Gain, Shadow lift, Brightness, in Look |
| saturation, preserve hue | Saturation, Keep hues, in Look |
| pivot relative exposure, pivot target output | Subject exposure, Subject brightness |
| shoulder start, toe start | Highlights start, Shadows start |
| target white, target black | Output white, Output black |
| keep the pivot on the diagonal | Keep S-shape |
| curve y gamma | Curve gamma |
| dynamic range scaling | Fit margin |
| the primaries presets, Reset primaries | Colour style |
| disable adjustments | Colour adjustments, drawn inverted |
| before tone mapping, after tone mapping | Before the curve, After the curve |
| red attenuation, red rotation | Red fade, Red hue shift (green and blue alike) |
| red purity boost, red reverse rotation | Red restore, Red hue back (green and blue alike) |
| master purity boost, master rotation reversal | Restore all, Hue back all |
| reverse all, set from above | Reverse all, Copy from before |
| base primaries | Base primaries |

#### Steps

One pull request each, a commit per piece, each reviewed before the next:

1. **Built:** decision 141 and this page.
2. **Built:** the page: the two tabs, the rows moved, renamed, grouped and ordered as above; Colour adjustments drawn inverted; Match Exposure in ⋯; the ids renamed (decision 136); the words in the four languages; the frame and definition tests.
3. **Built:** Colour style: the preset row over darktable's Reset primaries menu, with Custom, and its tests against darktable's values.
4. **Built:** the read-only strip (Gaps, 1), drawn from the tool's curve: `Widget::AgxCurve`, `ProcessingTool::curve_strip`, the design system's `AgxCurve`, its words in the four languages and its tests.
5. **Built:** the painted tracks (Gaps, 5): `Track::AgxPurity` and `Track::AgxHue`, painted by `apertrust_tools::painted::agx_stops` beside Primaries' and Colour Balance's, and their tests against darktable's formulas.
6. **Built:** the photo's light behind the strip: the operation's `input_histogram` readout (decision 19), declared by the tool and drawn behind the curve, and its tests.
7. **Built:** Contrast under Fit to photo, Saturation and Keep hues in Look, the per-colour rows on Colours with no group to open, the tabs shared with Sigmoid and their tooltips.

### Controls

Each control is one `agx` parameter, shown as darktable's slider shows it:

- a percentage is the parameter times 100;
- a hue shift is in degrees, the parameter times 180/π, as darktable's `RAD_2_DEG` factor in f32;
- Subject exposure is in EV against the range ([below](#subject-exposure)).

The binding divides back.

Each control has its tab, group, label and id (decisions 136, 141 and 142), darktable's label beside it. The id is the English label's in snake_case under the method's prefix, `agx_`; the operation's parameters and `--param agx.PARAM` keep darktable's names.

**Tones:**

| Group | Control (id) | darktable's label | Parameter | Shown as | Range | Step | Decimals | Default | Shows |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | The read-only strip (`Widget::AgxCurve`), no control | Show curve's graph | None (it reads the curve's controls, stores nothing) | | | | | | Always, first on Tones ([below](#the-strip)) |
| | Fit to photo (`agx_fit_to_photo`), a line: its label and its picker | Auto tune levels | None (the `agx_fit_to_photo` picker) | | | | | | Always ([below](#the-pickers)) |
| | Contrast (`agx_contrast`) | Contrast | `curve_contrast_around_pivot` | × 1 | 0.1 to 10 | 0.05 | 2 | 3 | Always |
| | White point (`agx_white_point`) | White relative exposure | `range_white_relative_ev` | EV | 0.1 to 20 EV | 0.1 EV | 2 | 6.5 EV | Always, with its picker |
| | Black point (`agx_black_point`) | Black relative exposure | `range_black_relative_ev` | EV | −20 to −0.1 EV | 0.1 EV | 2 | −10 EV | Always, with its picker |
| | Highlight roll-off (`agx_highlight_roll_off`) | Shoulder power | `curve_shoulder_power` | × 1 | 0 to 10 | 0.05 | 2 | 3.3 | Always, with its warning |
| | Shadow roll-off (`agx_shadow_roll_off`) | Toe power | `curve_toe_power` | × 1 | 0 to 10 | 0.05 | 2 | 1.5 | Always, with its warning |
| *Look* (`agx_look`), collapsible | Gain (`agx_gain`) | Slope | `look_slope` | × 1 | 0 to 10 | 0.01 | 2 | 1 | Always |
| | Shadow lift (`agx_shadow_lift`) | Lift | `look_lift` | × 1 | −1 to 1 | 0.005 | 2 | 0 | Always |
| | Brightness (`agx_brightness`) | Brightness | `look_brightness` | × 1 | 0 to 100 | 0.01 | 2 | 1 | Always |
| | Saturation (`agx_saturation`) | Saturation | `look_saturation` | %, × 100 | 0 % to 1000 % | 1 % | 2 | 100 % | Always |
| | Keep hues (`agx_keep_hues`) | Preserve hue | `look_original_hue_mix_ratio` | %, × 100 | 0 % to 100 % | 1 % | 2 | 60 % | Always |
| *Curve* (`agx_curve`), collapsible | Subject exposure (`agx_subject_exposure`) | Pivot relative exposure | `curve_pivot_x` | EV, against the range | Black point to White point, −10 to +6.5 EV at the defaults, −20 to +20 EV the widest | darktable's for the range's width, 0.1 EV at the defaults | 2 | 0 EV | Always, with its picker |
| | Subject brightness (`agx_subject_brightness`) | Pivot target output | `curve_pivot_y_linear_output` | %, × 100 | 0 % to 100 % | 1 % | 2 | 18 % | Always, with its picker |
| | Highlights start (`agx_highlights_start`) | Shoulder start | `curve_linear_ratio_above_pivot` | %, × 100 | 0 % to 100 % | 1 % | 2 | 0 % | Always |
| | Shadows start (`agx_shadows_start`) | Toe start | `curve_linear_ratio_below_pivot` | %, × 100 | 0 % to 100 % | 1 % | 2 | 0 % | Always |
| | Output white (`agx_output_white`) | Target white | `curve_target_display_white_ratio` | %, × 100 | 20 % to 100 % | 0.5 % | 2 | 100 % | Always |
| | Output black (`agx_output_black`) | Target black | `curve_target_display_black_ratio` | %, × 100 | 0 % to 15 % | 0.01 % | 2 | 0 % | Always |
| | Keep S-shape (`agx_keep_s_shape`) | Keep the pivot on the diagonal | `auto_gamma` | a toggle | | | | Off | Always |
| | Curve gamma (`agx_curve_gamma`) | Curve y gamma | `curve_gamma` | × 1 | 0.01 to 100 | 0.05 | 2 | 2.2 | While Keep S-shape is off |
| | Fit margin (`agx_fit_margin`) | Dynamic Range scaling | `dynamic_range_scaling`, no parameter | %, × 100 | −50 % to +200 % | 0.5 % | 2 | +10 % | Always: the pickers' and Match Exposure's margin, binding nothing ([below](#fit-margin)) |

**Colours:**

| Group | Control (id) | darktable's label | Parameter | Shown as | Range | Step | Decimals | Default | Shows |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | Colour style (`agx_colour_style`), a preset row | Reset primaries | None (it writes the primaries' controls) | a list: Blender-like, Smooth, Unmodified; Custom | | | | None (stores nothing; shows Blender-like at the defaults) | Always ([below](#colour-style)) |
| | Colour adjustments (`agx_colour_adjustments`) | Disable adjustments, inverted | `disable_primaries_adjustments`, stored as darktable's | a toggle, drawn on while the parameter is off | | | | On | Always |
| *Before the curve* (`agx_before_curve`), plain | Red, Green and Blue fade (`agx_red_fade`, `agx_green_fade`, `agx_blue_fade`) | Red, green and blue attenuation | `red_inset`, `green_inset`, `blue_inset` | %, × 100, unfilled | 0 % to 99 % | 1 % | 2 | 29.46 %, 25.86 %, 14.64 % | While Colour adjustments is on |
| | Red, Green and Blue hue shift (`agx_red_hue_shift`, …) | Red, green and blue rotation | `red_rotation`, `green_rotation`, `blue_rotation` | °, × 180/π, unfilled | ±30.0° | 0.1° | 1 | +2.0°, −1.2°, −3.6° | The same |
| *After the curve* (`agx_after_curve`), plain | Reverse all (`agx_reverse_all`) | Reverse all | `completely_reverse_primaries` | a toggle | | | | Off | While Colour adjustments is on |
| | Copy from before (`agx_copy_from_before`), an action at Reverse all's end | Set from above | None | | | | | | The same; unavailable while Reverse all is on |
| | Restore all (`agx_restore_all`) | Master purity boost | `master_outset_ratio` | %, × 100 | 0 % to 200 % | 1 % | 2 | 100 % | While Colour adjustments is on and Reverse all is off |
| | Hue back all (`agx_hue_back_all`) | Master rotation reversal | `master_unrotation_ratio` | %, × 100 | 0 % to 200 % | 1 % | 2 | 0 % | The same |
| | Red, Green and Blue restore (`agx_red_restore`, …) | Red, green and blue purity boost | `red_outset`, `green_outset`, `blue_outset` | %, × 100, unfilled | 0 % to 99 % | 1 % | 2 | 29.08 %, 26.32 %, 4.58 % | The same |
| | Red, Green and Blue hue back (`agx_red_hue_back`, …) | Red, green and blue reverse rotation | `red_unrotation`, `green_unrotation`, `blue_unrotation` | °, × 180/π, unfilled | ±30.0° | 0.1° | 1 | The hue shifts' | The same |
| After the plain groups | Base primaries (`agx_base_primaries`) | Base primaries | `base_primaries` | a list: Export profile, Working profile, Rec2020, Display P3, Adobe RGB (compatible), sRGB | | | | Rec2020 | Always; every option but Export profile ported |

Each colour's fade and its hue shift alternate, red, green then blue, as darktable's page has them. So do the restores and the hue backs. darktable draws those twelve sliders without their fill bar (`dt_bauhaus_slider_set_feedback(…, 0)`), and so do these rows.

#### Subject exposure

darktable's pivot slider shows `curve_pivot_x`, the pivot's place in the range from 0 to 1, as an exposure. Its factor is the range's width and its offset its black, so it reads from Black point to White point, 0 EV at the default range. When the range moves, darktable's `_update_pivot_x` rewrites `curve_pivot_x` so the pivot keeps its exposure, inside the new range.

The tool stores Subject exposure in EV, as the slider shows it. Its binding writes `curve_pivot_x` from it and the range whenever any of the three is off its default: `(clamp(subject, black, white) − black) / (white − black)`, in f32 as darktable computes both. So moving the range keeps the subject's exposure ([A5](#invariants)).

Its slider is darktable's for the range (`ProcessingTool::range`, decision 30):

- It holds Black point to White point, and its track the same.
- It steps by darktable's step for the range's width (`slider_step`): 0.1 EV at the default 16.5 EV, 0.5 EV over the widest 40, 0.01 below 3.16.
- The definition's range, −20 to +20 EV, is the widest any range gives; its track and step are those at the defaults.

A subject that a move of the range leaves outside is clamped to the range's nearer end and stored, kept, in the same change, as darktable's `_update_pivot_x` stores it. So raising Black point past the subject and lowering it again leaves the subject where the clamp put it, as in darktable. A subject outside the range is refused ([A7](#invariants)). The binding still keeps it inside the range, for any value an edit holds.

#### Fit margin

darktable's dynamic range scaling, the safety margin of its pickers and read exposure, which scale the range they compute by it. It is a control, as darktable shows it, over its whole range, −50 % to +200 %, stored in the edit as darktable stores it ([A8](#invariants)).

- **No render reads it,** so the operation has no parameter for it ([../ports/agx.md](../ports/agx.md), Parameters) and the binding sets none: moving it changes no parameter, no cache key and no frame.
- **The pickers and Match Exposure read it** from the tool's values: each exposure the `agx_white_point`, `agx_black_point` and `agx_fit_to_photo` pickers or Match Exposure write is scaled by 1 + its value; the subject's pickers don't scale ([below](#the-pickers), [The actions](#the-actions)).
- **Moving it writes nothing into the range.** darktable's `gui_changed` rescales black and white relative exposure by `(1 + new) / (1 + previous)` as it moves. That is a write from one quantity into another that depends on the value it had, which rule 13 and decision 30 leave out ([Deliberate differences](#deliberate-differences)).

#### The pickers

darktable's five, each an area picker, denoised, reading the operation's input, working RGB, linear Rec2020 (`DT_COLOR_PICKER_AREA | DT_COLOR_PICKER_DENOISE`), and `DynamicRange::pick` writing what darktable's `color_picker_apply` writes (`agx.c:2657-2690`), each pick one step. `s` is Fit margin over 100 and ε darktable's `_epsilon`, 10⁻⁶.

| Picker | Where | Writes |
| --- | --- | --- |
| `agx_white_point` | The quad on White point, "Picks the white point." | `log2(max(ε, m) / 0.18) · (1 + s)` of `m` the area's largest maximum of red, green and blue, held to 0.1 to 20 EV (`_apply_auto_white_exposure`) |
| `agx_black_point` | The quad on Black point, "Picks the black point." | The same of the area's smallest minimum, held to −20 to −0.1 EV (`_apply_auto_black_exposure`) |
| `agx_fit_to_photo` | Fit to photo, a labelled line with its picker at the end, a line row of pickers (`Row::Line`) | Both (`_apply_auto_tune_exposure`) |
| `agx_subject_exposure` | The quad on Subject exposure | The subject at `log2(max(ε, Y) / 0.18)` of the mean's luminance through the working profile, held within Black point and White point (`_apply_auto_pivot_x`) |
| `agx_subject_brightness` | The quad on Subject brightness | The subject as `agx_subject_exposure` sets it, and Subject brightness the curve made from the values before the pick, with the old subject, gives at the new subject's place, raised to the curve's gamma, so the curve's linear output there, before the look, stays what it was; with Keep S-shape on the gamma moves with the subject, so a look off its defaults moves the area (`_apply_auto_pivot_xy`) |

- **After `agx_white_point`, `agx_black_point` or `agx_fit_to_photo`** the subject keeps its exposure, held within the new range, as `_update_pivot_x` keeps it. The tool stores Subject exposure in EV, so the pick writes it only where the range's move clamps it.
- **The curve** for Subject brightness is `apertrust-color`'s `agx_curve`, the one the operation renders. It is made from the tool's values as the binding maps them: the subject's place in the range, the percentages over 100, the gamma computed where Keep S-shape is on. The power is the curve's gamma too: Curve gamma, or, while Keep S-shape is on, the gamma the curve computes. darktable's `gui_changed` keeps that gamma in `p->curve_gamma` (`agx.c:1798-1804`); this tool, never writing Curve gamma, takes it from the curve.
- **Curve gamma is never written** by a pick, where darktable's writes the gamma it computes while keep the pivot on the diagonal is on (`:2677-2685`; [Deliberate differences](#deliberate-differences); decision 63).
- **Each value is held** to its control's range by the session, and one that is not finite is left out. darktable's own bounds above already keep the exposures inside.

#### Auto adjust

Built (decision 143). Dynamic Range's auto adjust is `AutoAdjust::Pick` of its `agx_fit_to_photo` picker, Fit to photo. The picker is read once over its default area, darktable's 2 % to 98 % of the photo on each axis, never shown on the photo. So it writes exactly what that picker turned on there writes:

- White point and Black point, each scaled by Fit margin and held to darktable's bounds;
- the subject, only where the new range clamps it ([The pickers](#the-pickers)).

It sets the ends of the tone curve after Exposure has set the middle and White Balance or Colour Calibration the light, as one change of source Auto. It excludes no tool's auto adjust.

- **From** the wand in the header, left of ↺, and the Toolbar's Auto adjust ([gui.md](../gui.md#auto-adjust)), with no default key: `tool-dynamic_range-auto_adjust`, its tooltip "Fit the White point and Black point to the photo"; the Photo menu's Auto Adjust ▸ is planned.
- **In the Toolbar's list** it is checked by default and last, the pipeline running it after Exposure and the light: a run of Exposure and Dynamic Range is one change, Dynamic Range reading the photo with Exposure's write applied.
- **Not ready** while the method is not AgX (`ProcessingTool::auto_adjust_ready`, `tool-dynamic_range-auto_adjust-method`, "Only AgX can fit itself to the photo"): the wand is drawn disabled with that reason and the Toolbar's run skips the tool. The reason shows while Sigmoid is the method; Sigmoid's and Filmic's own fits come with those methods, each in its own issue.
- **Out of scope:** Match Exposure, which stays in ⋯, and every other control.

#### The actions

darktable's two buttons, each an `Action` end item that writes controls, one change and one history step, and is never stored (decision 107). Built, with Match Exposure and Copy from before renamed and Match Exposure moved to ⋯ (decision 141). darktable's Reset primaries menu is Colour style's options ([Colour style](#colour-style)):

- **Match Exposure** (`agx_match_exposure`), darktable's read exposure, an item of the tool's ⋯ (`ToolDefinition::menus`). Its action is declared with `Face::Hidden` at the end of Fit to photo's line, so it has no button but keeps its reads and its availability: `_adjust_relative_exposure_from_exposure_params` (`agx.c:1042-1052`). It reads Exposure's published `effective_exposure` `e` and nothing else of the edit. `e` is the exposure shown less what the operation takes off it, or in Automatic mode the exposure automatic mode computed, 0 until it has one, as darktable 5.8.0 publishes it. With Exposure off it reads 0, as darktable does where no exposure is on. With `s` Fit margin, it sets:
  - Black point `(−8 + 0.5 e) · (1 + s)`, held to −20 to −0.1 EV, in f32;
  - White point `(4 + 0.8 e) · (1 + s)`, held to 0.1 to 20 EV, in f64, as darktable's `0.8` is a double.

  The subject keeps its exposure, clamped into the new range, as a pick keeps it. Curve gamma is never written (decision 63). With Exposure off, or not built, it reads 0.
- **Copy from before** (`agx_copy_from_before`), darktable's set from above, a text button at the end of Reverse all's row (`agx.c:2339-2356`): `_set_post_curve_primaries_from_pre_callback` (`:2123-2140`), Restore all and Hue back all to 100 %, each restore its fade and each hue back its hue shift, as shown, each its parameter's copy to the bit. Unavailable while Reverse all is on or Colour adjustments is off, darktable's `post_curve_primaries_available` (`:1744-1746`): drawn disabled at once as Reverse all turns on, and its registry action rests.

#### Colour style

A preset row (`Row::Preset`, `agx_colour_style`; `crates/tools/src/processing/dynamic_range/colour_style.rs`), first on Colours, before Colour adjustments, in place of darktable's Reset primaries menu. Choosing an option is one `ApplyPreset`, one change and one history step. It writes the values below in the controls' units. Each binds to darktable's parameter to the bit where a value of its control reaches it, else one f32 step from it, A4's bound.

| Option (id) | darktable's Reset primaries item | Written |
| --- | --- | --- |
| Blender-like (`blender_like`) | blender-like, `_set_blenderlike_primaries` (`agx.c:317`) | the tool's defaults: base primaries Rec. 2020, the fades and hue shifts of Blender's AgX, Restore all 100 %, Hue back all 0 %, the restores and hue backs |
| Smooth (`smooth`) | smooth, `_set_smooth_primaries` (`agx.c:371`) | Sigmoid's smooth primaries over the working profile, Restore all 0 %, Hue back all 100 % |
| Unmodified (`unmodified`) | unmodified, `_set_unmodified_primaries` (`agx.c:347`) | Rec. 2020's primaries with every fade, hue shift, restore and hue back at 0, Restore all and Hue back all 100 % |

Each option writes the 17 controls its darktable function sets, and no other: the base primaries, each colour's fade, hue shift, restore and hue back, Restore all, Hue back all, Colour adjustments on and Reverse all off. **It never writes Saturation, Keep hues, the range or a control of the curve or the look**, as darktable's menu leaves its curve and look alone, so choosing an option over an edit moves nothing on Tones. The scene-referred default's primaries are Blender-like's, so Default and Blender-like are one option, and the row reads Blender-like at the defaults.

darktable's presets (`init_presets`, `agx.c:2562`: blender-like base and punchy, sigmoid-like default and smooth, smooth, unmodified base primaries and the scene-referred default) are whole parameter sets. They also write the curve and the look, as a preset does. So they are built in the presets pull-down, not in this row, all but the scene-referred default ([What is not ported](#what-is-not-ported), Presets).

The row shows the option whose every written value the tool holds, as the provided `ProcessingTool::matching` compares them, exactly, and Custom once any of them moves, a per-colour slider alike: the photo is then no longer that style. A value it does not write moving, Contrast or Saturation, leaves it. Its options are no actions of the tool's: they are the row's list, and the actions decision 98 generates for a row, planned, give them their keys as dropdown items of the row's action.

#### The strip

The read-only strip at the top of Tones (`Widget::AgxCurve`) is a `Row::Custom` naming no control, so it stores nothing and sends nothing. It is darktable's show curve (`_agx_draw_curve`, `agx.c`) in a box 130 high for every 296 wide, as the design draws it. It is drawn from the tool's values, with the photo's light behind the curve ([Design choices](#design-choices)). The app asks the tool for what it draws, `ProcessingTool::curve_strip`, from the values shown, a change pending included. So it redraws as any control it depends on moves. It samples the curve at darktable's 201 points. The design system's `AgxCurve` (`components/agx_curve.rs`) draws it.

| What | As darktable draws it |
| --- | --- |
| The curve | `Curve::eval` of `apertrust-color`'s `agx_curve`, the one the operation renders, from the input at Black point (left) to White point (right), its output display-encoded from the foot to the top |
| The subject | A dot at the pivot, the curve's `pivot_x` and `pivot_y` |
| Where the straight part ends | A dot at each of the toe's and the shoulder's transitions, Shadows start and Highlights start; they lie on the subject while both are at 0 % |
| A side that has lost its S shape | Drawn over in the warning colour, from the foot to the toe's end or from the shoulder's start to the top, as darktable overdraws it, the warning sign's own condition ([The curve's warnings](#the-curves-warnings)) |
| The grid | A centre cross, the Curves graph's grid lines |
| The photo's light | Not darktable's: a histogram of what the curve reads, behind the curve, filled in the graphs' histogram colour as the Tone Equalizer's graph fills its own, the tallest bin at 0.96 of the strip's height; none until the engine has measured it ([below](#the-photos-light)) |

darktable's guides are left out: its diagonal, its dashed line at each whole EV and at each of its linear outputs, and their labels, the EVs under the graph and the outputs in per cent at its left. The range's ends read on White point's and Black point's rows. Its dots are in the text's colour, not the accent's, so that none reads as the warning's. It takes no click, drag or focus; its row has a tooltip naming what it shows, and to screen readers its name (`agx-curve-tip` and `agx-curve-name` in the four `ui.ftl`).

#### The photo's light

Behind the curve the strip draws what the curve reads of the photo: the operation's `input_histogram` readout (decision 19; [engine.md](../engine.md#readouts)), which the tool declares (`ProcessingDefinition::readouts`) and the app asks for while Tones shows and the section is open, as the Tone Equalizer's zones histogram is asked for.

- **What it counts:** each channel of each pixel of the operation's input in the rendering space, the inset and rotated primaries the curve maps each channel in.
  - Each is log-encoded as the curve reads it, `(log2(v / 0.18) − Black point) / (White point − Black point)`, held to 0 to 1.
  - That is the strip's own axis, so each bin lies under the curve it meets.
  - The curve maps the three channels each on its own, so each counts once, three a pixel. A pixel's luminance or its largest channel would show a measure the curve never reads.
- **Its bins:** 256 over the range, from 0 at Black point to 1 at White point, the first and the last holding what lies beyond, the shadows and highlights the range clips.
- **When it is counted:** in the viewport, after the operation, when its key moves: the range, the base primaries and the primaries before the curve, or anything upstream. The look, the curve's shape and the primaries after the curve leave it, so a drag of Contrast redraws the curve over the same histogram.
- **With no reading,** as until the engine has measured the photo or while the tool is off, the strip draws the curve alone.

#### The curve's warnings

Shadow roll-off and Highlight roll-off show darktable's warning sign before their values while the curve has lost its S shape and the fallback takes over. The condition is darktable's `need_convex_toe` and `need_concave_shoulder` (`agx.c:903`, `:948`, `:1727-1735`), read from the curve the operation renders (`Curve::new`, its segments' `fallback`). The tooltip, and what screen readers hear first, is darktable's quad tooltip (`:1856-1880`): why, and what to change, under the page's names. The sign's place is kept while it is hidden, so the value never moves. darktable's preference to hide them is not offered (decision 107).

#### What is not ported

- **The base primaries' Export profile** is listed, drawn disabled and refused, as the operation returns `NotPorted` for it until AgX reads the image context's output profile (decision 26).

The promises, the tooltips, give the effect in a photographer's words: "How far above mid-grey the white point is, in EV: lighter than this is clipped to white.", "How the highlights ease into white. Higher values keep their contrast for longer, at the cost of a more sudden drop near white.", and the like. Where a short label is ambiguous, its full name says which group it is in. A script sends `SetControl { tool: "dynamic_range", control: "agx_subject_exposure", value: 1.0, done: true }`: the subject at +1 EV over mid-grey.

The Ukrainian and Polish words are the page's own, drafts awaiting native review like every locale's.

**Operation parameters in an edit.** The tool owns every `agx` parameter, so `apertrust-cli --param` refuses them. An edit that holds one as an operation parameter loses it with a warning when read ("the tool dynamic_range owns it now; left out") and stays editable.

**Presets:** darktable's, by its names: unmodified base primaries, blender-like base and punchy, sigmoid-like default and smooth, smooth. The scene-referred default is the tool's defaults. Colour style writes the primaries of three of them, as Reset primaries does ([Colour style](#colour-style)). The six presets themselves are whole parameter sets that write the curve and the look too. They are built in first in the header's presets, grouped by their names in the pull-down, with Method at AgX (decision 106; `docs/ports/agx.md`, Presets). Their names:

- AgX | Unmodified base primaries
- AgX | Blender-like | Base
- AgX | Blender-like | Punchy
- AgX | Sigmoid-like | Default
- AgX | Sigmoid-like | Smooth
- AgX | Smooth

#### Sliders against darktable

Audited against darktable's `src/iop/agx.c`, its params and `gui_init`, and against its panel as darktable draws it ([README.md](README.md), Sliders against darktable). The top of darktable's Settings tab reads:

- white relative exposure 6.50 EV;
- black −10.00 EV;
- dynamic range scaling +10.00 %;
- pivot relative exposure +0.00 EV;
- pivot target output 18.00 %;
- contrast 3.00;
- shoulder power 3.30;
- toe power 1.50.

 The rows are darktable's sliders under the page's labels, darktable's in brackets.

`its_sliders_are_darktable_s`, in `crates/tools/src/processing/dynamic_range/tests.rs`, holds the definition to this table at the defaults, and `the_pivot_s_slider_is_darktable_s_at_every_input_range` Subject exposure's to darktable's at four other input ranges, from −20 to +20 EV down to −1 to +2 EV.

| Slider | darktable: range, soft range | Shown as | Digits | darktable's step, the control's | Differs |
| --- | --- | --- | --- | --- | --- |
| White point (white relative exposure) | 0.1 to 20; 1 to 10 | EV, × 1 | 2, from params | 0.1 EV | No |
| Black point (black relative exposure) | −20 to −0.1; −20 to −1 | EV, × 1 | 2, from params | 0.1 EV | No |
| Fit margin (dynamic range scaling) | −0.5 to 2; soft maximum 0.5 | %, × 100 | 2, `gui_init` | 0.5 % | No |
| Subject exposure (pivot relative exposure) | 0 to 1; none, shown from black to white | EV, × the range's width, + its black | 2, `gui_init` | darktable's for the width: 0.1 EV at the default 16.5 EV, 0.5 over 40, 0.05 over 5, 0.01 over 3, 0.1 over 12 | No: the range, track and step follow the input range through `ProcessingTool::range` (decision 30) |
| Subject brightness (pivot target output) | 0 to 1; none | %, × 100 | 2, `gui_init` | 1 % | No |
| Contrast | 0.1 to 10; 0.1 to 5 | × 1 | 2, from params | 0.05 | No |
| Highlight roll-off, Shadow roll-off (shoulder power, toe power) | 0 to 10; 1 to 5 | × 1 | 2, from params | 0.05 | No |
| Highlights start, Shadows start (shoulder start, toe start) | 0 to 1; none | %, × 100 | 2, `gui_init` | 1 % | No |
| Output white (target white) | 0.2 to 1; 0.5 to 1 | %, × 100 | 2, `gui_init` | 0.5 % | No |
| Output black (target black) | 0 to 0.15; 0 to 0.025 | %, × 100 | 2, `gui_init` | 0.01 % | No |
| Curve gamma (curve y gamma) | 0.01 to 100; 1 to 5 | × 1 | 2, from params | 0.05 | No |
| Gain (slope) | 0 to 10; 0 to 2 | × 1 | 2, from params | 0.01 | No |
| Shadow lift (lift) | −1 to 1; −0.5 to 0.5 | × 1 | 2, `gui_init` | 0.005 | No |
| Brightness | 0 to 100; 0 to 2 | × 1 | 2, from params | 0.01 | No |
| Saturation | 0 to 10; 0 to 2 | %, × 100 | 2, `gui_init` | 1 % | No |
| Keep hues (preserve hue) | 0 to 1; none | %, × 100 | 2, `gui_init` | 1 % | No |
| Fades, restores (attenuations, purity boosts) | 0 to 0.99; none | %, × 100 | 2, `gui_init` | 1 % | No |
| Hue shifts, hue backs (rotations, reverse rotations) | ±0.5236; none | °, × `RAD_2_DEG` | 1, `gui_init` | 0.1° | No |
| Restore all, Hue back all (master purity boost, master rotation reversal) | 0 to 2; none | %, × 100 | 2, `gui_init` | 1 % | No |

### Main controls

Dynamic Range's main controls (decision 152; [README](README.md#the-rules), rule 16): the Method row, always one, and, for AgX, Fit to photo with its picker and Contrast. With Main controls first on, AgX's Tones shows those alone and its tab bar goes, Colours hidden: More (8) holds the curve's strip, White point, Black point, Highlight roll-off, Shadow roll-off, Look, Curve and the Colours tab. Colour adjustments turned off shows on Colours, a mode off its default (rule 7), More then (9).

### Invariants

The rows every first-pass table has (decision 22; [README.md](README.md), Rows every table has), but the first step, since every photo runs AgX. Then rows for:

- Subject exposure's coordinates, the one control whose binding computes its parameter;
- what is not ported;
- Subject exposure's range following the input range (decision 30);
- Fit margin, which binds nothing;
- the pickers;
- the strip's histogram.

The page of step 2 changes no row's measure: the rows name the controls by the page's labels.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| A0 | None: every control at its default, written or kept there | | `bind`; the plan's instances and cache keys; the frame | `bind` returns nothing; instances, keys and frames as with no edit | Exact | The small raw through the export and the viewport; the ramp and the sweep; every corpus raw |
| A1 | Each moved, then reset | White point 8 EV; Subject exposure +1 EV; Contrast 2 with Shadow roll-off 2.5; Saturation 140 % with Shadow lift 0.05; Base primaries sRGB; Colour adjustments off; Black point −8 EV with Keep S-shape, Red hue shift 10°, Reverse all and Hue back all 50 %; each reset by `ResetControl` and by `ResetTool` | The frame | Each move changes the frame; each reset renders as no edit | Exact | The sweep through the export; the small raw through the viewport; the 90D through the viewport and the export |
| A2 | Order | White point and Subject exposure; Gain and Black point; Base primaries and Green fade, each set first | The frame | The same, whichever was set first | Exact | The sweep; the 90D through the viewport and the export |
| A3 | On a layer | | The definition | Background only until layers come: the background's tone mapper's parameters are global; with layers a layer's own tone mapper replaces it within the layer's mask, never stacked (decision 33) | Exact | CPU |
| A4 | The darktable match | Every control set to darktable's value for each golden case, as darktable's slider shows it, unrounded | The parameters bound; the kernel's uniforms from `prepare`; the frame of the sweep through `agx` | darktable's parameters bit for bit, but those the binding's `value / factor` reaches from no f32 value of their control, one f32 step off, each reached by darktable's slider, which rounds to its digits; the kernel's uniforms the golden harness's (`golden::ports::kernel_inputs`) bit for bit where every parameter is; the frame the frame of darktable's parameters set directly | Exact, or one f32 step for an unreachable parameter, its uniforms within 1e-6 relative and its frame within a ΔE2000 max of 0.001 | `agx` (test 0175), `agx-default` (0174, params version 4), `agx-highlights` (0186) and `agx-edges`; the sweep |
| A5 | Subject exposure in EV | Subject exposure, Black point and White point at (0, −10, 8), (1, −6, 6.5), (−2, −12, 3) and (5, −10, 4) EV, each set as the session sets it, the last subject clamped to White point as it moves | `curve_pivot_x`; the frame | `(clamp(subject, black, white) − black) / (white − black)`, darktable's `_update_pivot_x`: the frame the frame of that parameter set directly | Exact | The ramp |
| A6 | What is not ported | Base primaries Export profile | The edit | Refused as not ported, the edit as it was | Exact | CPU |
| A7 | Subject exposure's range follows the input range (decision 30) | Subject exposure at −5 EV, then Black point to −4 EV; Subject exposure to −5 EV; Black point back to −10 EV | The edit; `curve_pivot_x` | Black point's move stores the subject at −4 EV, kept, in the same change, binding `curve_pivot_x` 0; −5 EV refused as outside −4 to +6.5 EV; Black point's return leaves the subject at −4 EV, as darktable's `_update_pivot_x` leaves it | Exact | CPU |
| A8 | Fit margin | 20 %, then reset | The parameters bound; the plan's cache keys; the frame; the edit and its XMP | No parameter set, the keys and the frame as with no edit, Black point, White point and Subject exposure unwritten; the edit holds 20 % and reads it back from its XMP; the reset leaves no edit | Exact | The ramp |
| A9 | The pickers | White point over the ramp's brightest EV; Black point over its darkest; Subject brightness over a flat grey, the ramp's mid-grey and its 2⁻⁴ | The image entering AgX, read as the picker's area; the stored values; the frame | White point `log2(max / 0.18) · 1.1` of the area's largest channel, Black point the same of its smallest, at the default Fit margin of +10 %; the grey's output in the frame where it was before the pick | 1e-4 EV and 1e-4 output, proposed | The ramp |
| A10 | The strip's histogram | Greys at a table of bins' centres, black, a negative grey and greys a stop past Black point and White point; at the defaults, Black point −6 EV with White point 4 EV, and Base primaries sRGB; then Gain, Saturation, Contrast and Highlight roll-off moved, and White point | The `input_histogram` readout's counts and its key | Each grey's three channels in the bin of `(log2(v / 0.18) − Black point) / (White point − Black point)`, the rest in the end bins, three counts a pixel; the key left by the look and the curve's shape, moved by White point | Exact | Synthetic greys, 150 × 97, on every adapter |
| A11 | Auto adjust (decision 143) | Run from the defaults and the picker turned on at its default area, at Fit margin 10 % and 40 %; a pick of the whole photo | White point and Black point, and the subject, written | The values the `agx_fit_to_photo` picker writes at its default area, each margin its own, not the whole photo's nor the defaults | Exact | The synthetic raw, through the session |
| A12 | A Toolbar run with Exposure (decision 143) | Dynamic Range and Exposure named in that order, run together; each run one after the other; Dynamic Range alone; one Undo | The values written; the steps and their batch | One step of each tool of source Auto in one batch, Dynamic Range's values those of its run after Exposure's, not of its run alone; one Undo takes back both | Exact | The synthetic raw, through the session |
| A13 | Auto adjust's declaration and readiness (decision 143) | The defaults, Fit margin and White point moved, and another method's value | `auto_adjust`, `auto_adjust_excludes`, `auto_adjust_ready`, `picker_ready` | The `agx_fit_to_photo` picker, no exclusion; ready for AgX; not ready for another method, with `tool-dynamic_range-auto_adjust-method` | Exact | CPU |

A4 is how the tool matches darktable. An untouched tool binds nothing, so the operation runs its defaults, darktable's scene-referred ones, which the operation's tests hold to test 0186's stored parameters field for field. A tool set to a golden case's values renders those parameters, which `apertrust-golden run` checks against darktable-cli's render.

A control stores the value its slider shows (README, Sliders against darktable), and the binding gives the parameter back as `value / factor`, in f32. For a few parameters that division steps over darktable's f32: no f32 percentage gives 0.6613 over 100, only 0.66129994 or 0.66130006.

darktable reaches them because its slider rounds a value set through it, dragged or typed, to its digits. `_slider_set_normalized` (`src/bauhaus/bauhaus.c`) stores `roundf(base · x) / base`, `base` 10^digits × its factor, then places it in the slider's range and reads it back, so 66.13 % is stored as 0.6613. A4 restates that path and holds it to the three values, so the one-step gap is the binding's, not darktable's arithmetic. Planned before the end of Phase 3, for every tool: each binding rounds a value as darktable's slider does, `roundf(base · x) / base`, so stored parameters are darktable's bit for bit, and the rows, A4's among them, are updated.

Colour style:

- each option against darktable's C values, every one of the 17 values written to one f32 step, the largest difference one step and most to the bit (`each_option_writes_darktable_s_values_to_one_f32_step`);
- no control outside the primaries written, Saturation, Keep hues and the curve and look of Tones unmoved over an edit (`no_option_writes_a_control_outside_the_primaries`);
- Blender-like the tool's defaults (`blender_like_is_the_tool_s_defaults`);
- the row showing each option right after it is written, Custom once any value moves and unchanged when one it does not write does (`the_row_shows_the_option_written_and_custom_once_a_value_moves`);
- the three distinct (`the_three_options_write_different_values`);
- the strip unchanged by any option (`the_strip_draws_the_curve_the_operation_renders`).

The strip:

- The curve it draws against the operation's `Curve::eval` at 201 inputs, and its marks and range, at the defaults (`the_strip_draws_the_curve_the_operation_renders`, within 1e-6). The same holds with each Colour style option laid over them, which writes no control the curve reads.
- It follows Contrast and the range and no control it does not depend on (`the_strip_follows_the_curve_s_controls_and_no_others`).
- Its histogram:
  - greys of known exposures each in the bin of the curve input they encode to, at the defaults, a narrower range and sRGB's base primaries;
  - black, a negative grey and greys a stop past each end in the end bins, the counts three a pixel, on the GPU (`input_histogram_counts_each_grey_in_its_bin`);
  - its key moved by the range and left by the look and the curve's shape (`input_histogram_s_key_moves_with_the_range_alone`, and the uniforms' `the_input_histogram_s_uniforms_move_only_with_what_it_reads`);
  - its decode on the strip's axis (`the_strip_s_histogram_is_agx_s_readout_on_the_strip_s_axis`);
  - through the session, with the tool untouched, the frame's pixels (`dynamic_range_s_histogram_counts_the_frame_with_the_tool_untouched`).

#### Off (decision 115)

A tool on by default, so its table has the off rows ([README.md](README.md#rows-every-table-has)), tests of `crates/tools/tests/on_by_default` called from its test file, and the golden harness's whole-pipeline case.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| Off | The tool turned off | At its defaults; holding every value it can move | The plan's instances and cache keys; the frame | As the default pipeline without its operations | Exact | The small raw through the export and the viewport; every corpus raw (instances and keys) |
| Off and on again | The tool turned off, then on | Holding every value it can move | Frame | As before it was turned off | Exact | The small raw through the export and the viewport |
| Reset when off | The tool's reset while it is off | Holding values | Frame | As no edit but its method, the tool on | Exact | The small raw through the export and the viewport |
| darktable's match off | The tool turned off | At its defaults | Frame, ΔE2000 against darktable-cli with `agx` disabled in its history | The whole pipeline's bound (decision 62) | Mean ≤ 0.01; ≤ 0.01% over 2.3 | Canon EOS 90D (`apertrust-golden pipeline --off dynamic_range`) |

Results: Off, Off and on again and Reset when off hold exactly on the small raw through the export and the viewport (`off_renders_as_the_default_pipeline_without_its_operations`). Their corpus run, `off_on_the_corpus`, waits for the corpus helper to skip the samples rawler cannot decode. darktable's match off holds: mean 0.001, max 0.91, 0% over 2.3. Turning the tool off moves Apertrust's own render by mean 3.23, 64% over 2.3 ([testing.md](../testing.md#tools-on-by-default-turned-off)).

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/dynamic_range.rs`, the tool's source and the panel's test. The synthetic and CPU rows run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS`, `#[ignore]`d.

| Row | Result |
| --- | --- |
| A0 | Holds, exactly. `bind` sets nothing with every control written at its default, or kept there. Frames byte-identical to no edit on the small raw through the export and the viewport and on the ramp and the sweep. On all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| A1 | Holds, exactly, for all seven moves on the sweep and the small raw, and on the 90D through the viewport and the export |
| A2 | Holds, exactly, for the three pairs on the sweep and on the 90D through the viewport and the export |
| A3 | Holds: the definition works on the background only |
| A4 | Holds: `agx-default`, `agx-highlights` and `agx-edges` darktable's to the bit; `agx` 27 of 35 parameters to the bit and three one f32 step off, ΔE2000 max 1.4e-4 on the sweep (below) |
| A5 | Holds, exactly, at all four settings, the last subject clamped to White point and stored there |
| A6 | Holds, exactly: refused as not ported, the edit unchanged |
| A7 | Holds, exactly |
| A8 | Holds, exactly |
| A9 | Holds: White point 8.6276 EV within 2.1e-7 EV of `log2(max / 0.18) · 1.1` and Black point −8.8774 EV within 2.7e-7, from the image entering AgX; Subject brightness's grey within 1.4e-5 of its output before the pick, at both greys |
| A10 | Holds, exactly, in `crates/engine/src/pipeline/readouts/tests/input_histogram.rs`: each grey's three channels in its bin and the rest in the end bins, three counts a pixel, at the defaults, at Black point −6 EV with White point 4 EV and with Base primaries sRGB (`input_histogram_counts_each_grey_in_its_bin`); the key the defaults' with Gain and Saturation moved, and with Contrast and Highlight roll-off, and another with White point moved (`input_histogram_s_key_moves_with_the_range_alone`) |
| A11 | Holds, exactly: the auto adjust writes the values the `agx_fit_to_photo` picker at its default area writes, at Fit margin 10 % (White point 3.8107 EV) and 40 % (4.8500 EV), each margin its own, the whole photo's 3.8183 and 4.8596 EV other; Black point is held at its bound, −0.1 EV, on the synthetic raw, at both margins |
| A12 | Holds, exactly: one step of each of Exposure and Dynamic Range of source Auto in one batch, one Undo taking back both; Dynamic Range's White point 0.9456 EV and Black point −1.7383 EV after Exposure's write, as two runs one after the other give, where its run alone gives 3.8107 EV and −0.1 EV |
| A13 | Holds, exactly: the declaration is Fit to photo's picker with no exclusion; ready for AgX at the defaults and with Fit margin and White point moved; not ready, with `tool-dynamic_range-auto_adjust-method`, for the value another method would hold |
| By hand | To be filled by the maintainer: darktable 5.6.2's GUI on the 7R V and the X-T5, each of the five pickers on the same areas in both, the values each writes recorded here beside Apertrust's |

The hand check, to fill the last row:

1. Open the 7R V and the X-T5 in darktable 5.6.2 and in Apertrust, AgX at its defaults in both.
2. Pick the same areas with each picker, from the defaults each time:
   - a bright one for White point (darktable's white relative exposure);
   - a dark one for Black point;
   - one area for Fit to photo (auto tune levels);
   - a mid-tone for Subject exposure and Subject brightness (pivot relative exposure and pivot target output).
3. Note White point, Black point, Subject exposure and Subject brightness, as each writes them.

darktable's denoised area, the photo's size and the area's exact place differ. So values agree to a few hundredths of an EV, not to the bit.

The pickers' unit tests in `crates/tools/src/processing/dynamic_range/tests.rs` restate darktable's arithmetic in f64: Black point and White point within 1.4e-6 EV of the bound of 1e-5 at Fit margin −50 %, 0, +10 % and +200 %; Subject exposure within 7.7e-8 EV and Subject brightness within 4.9e-8 in its parameter, with Keep S-shape off and on, of the bound of 1e-5, Curve gamma never written.

A4 in detail:

- **`agx-default` and `agx-highlights`:** every parameter at its default, nothing bound. Every parameter, the kernel's uniforms and the sweep's frame are darktable's to the bit.
- **`agx-edges`:** 10 of 35 parameters off their defaults, every one darktable's to the bit, the uniforms and the frame too.
- **`agx`:** 30 of 35 off their defaults, 27 to the bit. Three are one f32 step off: Red fade 66.13 % binds 0.66129994 for darktable's 0.6613, Red restore 33.08 % 0.33079997 for 0.3308, and Blue hue back −4.40° −0.07679447 for −0.076794475. For each, the binding's `value / factor` reaches it from no f32 within 64 steps of the value shown, which brackets it, while darktable's slider path, rounding to its digits, reaches it from the value shown. The kernel's uniforms are at most 5.3e-7 from the case's, relative. On the sweep, against darktable's parameters set directly, ΔE2000 mean 5.0e-6, max 1.4e-4.
- **`apertrust-golden run`** on the five cases: ΔE2000 mean 0.0000 and max 0.0003 on `agx`, `agx-default`, `agx-highlights` and `agx-auto-gamma`, 0.0005 on `agx-edges`. Median passes of 3.5 to 4.2 ms at 10 MP and 7.1 to 7.9 ms at 20 MP over four runs, the operation's own.

The sliders: none differs from darktable's, Subject exposure's at the defaults and at four other input ranges ([Sliders against darktable](#sliders-against-darktable)).

### In the panel

As built, the page of [The page](#the-page):

- **The Method row** is the tool's first row, under the header and above the Tones and Colours strip on either tab. It is a segmented choice of two segments, Sigmoid then AgX, AgX chosen by default. A press on the chosen one sends nothing (`the_tones_tab_shows_the_method_row_first`, `the_method_row_is_above_the_tabs_sigmoid_then_agx_the_default`). Colour style writes the primaries alone, never the method.
- **The strip** is Tones' first row and Colours has none (`tones_first_row_is_the_strip_and_colours_has_none`, `the_strip_is_on_tones_and_follows_the_curve_s_controls` through the app's frame, which redraws it as the session reports Contrast moved). It is photographed in each theme (`agx-curve-dark`, `-light`, and in the gallery), with the photo's light behind it (`agx-curve-histogram-dark`, `-light`), and on Tones (`agx-tones-line-dark`, `-light`). Its readout is asked for while Tones shows (`dynamic_range_s_readout_is_asked_for_while_its_strip_shows`), and its reading is drawn behind the curve once it comes (`agx_s_strip_draws_the_photo_s_light_behind_its_curve`).
- **Two tabs,** Tones and Colours (`agx_draws_tones_and_colours_its_actions_disabled`, `agx_has_two_tabs_and_its_groups_closed_at_first`). On Tones:
  - Fit to photo's line with its picker, the rows in the page's order, Contrast next, and, in that Tab order, no button after the picker (`tab_meets_fit_to_photo_s_picker_then_contrast`);
  - the roll-offs with their warnings (`shadow_roll_off_s_warning_follows_a_pending_change`, `agx-tones-line-dark`, `-light`);
  - then Look, with Saturation and Keep hues last, and Curve, closed at first, Curve gamma hidden while Keep S-shape is on.

   Each tab's tooltip says what it holds, in plain words (`tool-dynamic_range-tab-agx_tones-promise`, `-agx_colours-promise`).
- **Fit margin** is live, at +10.00 % by default.
- **The wand** is in the header, left of ↺, its tooltip what it sets, and disabled with its reason for a method other than AgX. A click sends `Command::AutoAdjust` with Dynamic Range alone (`dynamic_range_s_wand_sets_the_ends_and_is_disabled_for_a_method_other_than_agx`, through the app's frame). The Toolbar's list holds it checked and last (`the_toolbar_s_list_checks_one_of_white_balance_and_colour_calibration`).
- **The pickers:** a quad on White point, Black point, Subject exposure and Subject brightness, and Fit to photo's button, each named "…: pick from the photo". Its tooltip says what it sets from the area you pick. A press sends `On` with the keys held (`agx_draws_its_five_pickers_and_a_press_sends_on_with_the_keys`). Tones is photographed with Fit to photo's picker on (`agx-tones-pickers-dark`, `-light`).
- **On Colours:**
  - Colour style first, a list of the three options with Custom, choosing one sending one `ApplyPreset` (`colour_style_lists_the_three_options_and_choosing_one_sends_it`, and through the frame `colour_style_sends_one_change_and_shows_the_option_the_values_hold`, where Contrast or Keep hues moving leaves the option shown);
  - then, with no group to open, Colour adjustments, drawn on while darktable's disable adjustments is off, its press storing the other value (`agx_draws_tones_and_colours_its_actions_disabled`, `colour_adjustments_is_drawn_on_where_darktable_s_disable_adjustments_is_off`);
  - while it is on, Before the curve's six sliders, After the curve with Reverse all and Copy from before after its switch, and while Reverse all is off the eight sliders after it;
  - Base primaries last, Export profile drawn disabled (`agx-colours-dark`, `-light`, `agx-colours-style-dark`, Colour style's list open).

  The per-colour sliders' tracks are painted, each fade, restore, hue shift and hue back as darktable paints it. Each stop's colour and place are held against darktable's formulas for every colour and direction (`the_per_colour_tracks_are_darktable_s_stops_for_each_primary_and_direction`, `the_tracks_ends_are_the_colour_white_and_the_hues_either_side`, the rescale `an_agx_track_is_rescaled_from_the_soft_range_onto_the_hard_one`, through the app `agx_paints_its_per_colour_tracks_whole_over_the_span_in_view`). The same snapshots show them.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then Match Exposure (`match_exposure_is_in_the_options_and_not_on_the_page`).

### Gaps

What darktable's page has or does that the panel does not yet:

1. **The curve's graph,** built: darktable draws the tone mapping curve, read-only, with its pivot, toe and shoulder, in its show curve section. The page has no Show curve group, and the read-only strip at the top of Tones draws it, from the tool's values, with the photo's light behind it ([The strip](#the-strip)). Left out: darktable's linear-output labels.
2. **Fit margin's write into the range.** Moving darktable's dynamic range scaling rescales black and white relative exposure by `(1 + new) / (1 + previous)`, keeping the pivot's exposure. That is a write between two quantities that depends on the value it replaces, so the order controls were set in would matter, which rule 13 and decision 30 leave out. Here it is the pickers' and Match Exposure's margin only, darktable's computation of the range. It writes nothing into the range when it moves, so the order controls were set in never matters (principle 5). This is a deliberate difference ([below](#deliberate-differences)).
3. **Keep S-shape's write.** While it is on, darktable's `gui_changed` and `color_picker_apply` write curve y gamma, hidden, to the gamma it computes, so turning it off leaves that gamma. Here Curve gamma keeps the value it had, after a move and after a pick: a deliberate difference ([below](#deliberate-differences)).
4. **The actions,** built: Match Exposure in ⋯ and Copy from before at Reverse all's end ([The actions](#the-actions)); darktable's Reset primaries menu is Colour style.
5. **The per-colour painted tracks,** built: darktable's gradients of each colour's purity and hue, `Track::AgxPurity` and `Track::AgxHue`, painted as Primaries' (`docs/tools/primaries.md`) and Colour Balance's (`docs/tools/colour-balance.md`) tracks are.
6. **The curve's warnings,** built: a `Warning` end item on the two roll-offs, with no preference to hide them ([The curve's warnings](#the-curves-warnings)).
7. **darktable's presets,** built: whole parameter sets, the curve and look among them, in the header's presets, Method at AgX; once one is applied, Colour style shows the option of its primaries ([What is not ported](#what-is-not-ported), Presets; `docs/ports/agx.md`, Presets).
8. **A slider's own reset.** darktable's attenuation, rotation, purity boost and reverse rotation sliders reset to 0 on a double-click, and its two master sliders to 100 %, while its tool reset gives the scene-referred defaults. A control has one default here, the operation's (rule 4), which both a double-click and the tool's reset give.

darktable's optional curve tab and its preference to show Look always open are preferences off by default (rule 12): the curve's rows stay on Tones and Look is a collapsible group.

### Deliberate differences

- **A slider's own reset** ([Gaps](#gaps), 8): the tool's default, where darktable's per-colour sliders reset to 0 and its masters to 100 %.
- **Curve gamma under Keep S-shape** ([Gaps](#gaps), 3): it keeps the value it had, after a move and after a pick. darktable's `gui_changed` and `color_picker_apply` write it with the gamma they compute from the pivot and the range. That is a write between controls of different quantities, which rule 13 refuses since they must commute (decision 63).
- **Fit margin writes nothing into the range** ([Gaps](#gaps), 2): it is the pickers' and Match Exposure's margin only, where darktable's dynamic range scaling rescales black and white relative exposure as it moves.
- **The curve's warnings always shown** ([The curve's warnings](#the-curves-warnings); decision 107): no preference hides them, where darktable's `plugins/darkroom/agx/enable_curve_warnings` can. Their tooltips keep darktable's words, except for two things:
  - its last line, which sends people to show curve's graph, a group this page does not have, the strip over Tones showing the curve already ([Gaps](#gaps), 1);
  - the toe's cause, black relative exposure where darktable's says white.
- **Reset primaries is Colour style** (decisions 98 and 141): darktable's menu of three primaries is one row's three options, each writing the primaries alone, as darktable's does. darktable's presets of the same names, which write the curve and look too, are the presets menu's. The options are reachable as dropdown items of the row's action (decision 98, planned).
- **The strip draws the photo's light** (decision 141; [The photo's light](#the-photos-light)): darktable's show curve draws the curve alone; the strip draws behind it a histogram of what the curve reads, as darktable's tone equalizer draws its mask's behind its graph, and leaves out darktable's linear-output labels.
- **Match Exposure in ⋯** (decision 141): darktable's read exposure is a camera button on auto tune levels' line; here an item of ⋯ with no button.

### Design choices

- **Control ids:** the page's labels in snake_case under the method's prefix, `agx_` (decisions 136, 141 and 142), [Controls](#controls) giving each. `--param agx.PARAM` and the operation keep darktable's parameter names, `curve_pivot_x` for Subject exposure among them.
- **Colour adjustments:** the control `agx_colour_adjustments` stores darktable's `disable_primaries_adjustments` as it is, and its toggle (`Row::InvertedToggle`) is drawn on while that is off, so the edit and darktable's history agree and the row says what it does.
- **Subject exposure's range:** darktable's, the input range, its track the same and its step darktable's for the width, through `ProcessingTool::range`. A subject a range's move leaves outside is clamped and stored (decision 30).
- **Fit margin:** a control binding no parameter, which only the pickers and Match Exposure read. darktable stores it in the edit, so it is no setting, and the operation has no parameter for it. darktable's write into the range is refused by rule 13 ([Gaps](#gaps), 2).
- **The pickers:** darktable's five, each writing what its `color_picker_apply` writes; Subject exposure stored in EV, so a pick of the range writes it only where the new range clamps it; Subject brightness from `apertrust-color`'s curve, the operation's own, so a grey picked keeps its brightness in the frame with the look at its defaults ([A9](#invariants)).
- **Fit to photo:** one line row (`Row::Line`), its label, then the `agx_fit_to_photo` picker. Match Exposure's action, reading `Published { tool: "exposure", id: "effective_exposure" }`, sits at its end with `Face::Hidden`, no button, run from the tool's ⋯ (`ToolDefinition::menus`).
- **The actions:** `Action` end items where darktable's lines have them, Match Exposure hidden (`Face::Hidden`), and Copy from before a text button at the end of Reverse all's toggle row. Each runs `DynamicRange::action` on the values shown; Copy from before's availability is `DynamicRange::available`.
- **The warnings:** `End::Warning` at the two roll-offs' ends, `agx_highlight_roll_off` and `agx_shadow_roll_off`, `DynamicRange::warning` the curve's own `fallback`, so the sign shows exactly when the operation renders the fallback.
- **The strip:** the top of Tones, a custom row of no control. It shows the curve the operation renders and darktable's marks on it, from the tool's values, and behind it the operation's `input_histogram` readout (decision 19), as the Tone Equalizer's zones histogram is its operation's. Its widget is `Widget::AgxCurve`, what it draws `ProcessingTool::curve_strip`, so the curve is `apertrust-color`'s, never restated; the histogram counts the curve's own input on the strip's own axis ([The photo's light](#the-photos-light)).
- **A4's bound:** bit for bit wherever the binding's `value / factor` reaches darktable's parameter from some value of the control. One f32 step for the three it reaches from none, each proved so and each reached by darktable's slider path, with the frame they render measured. Bindings that round as darktable's slider does are planned before the end of Phase 3 ([Invariants](#invariants)).
- **Rows:** A0 to A13. No first step, since every photo runs AgX. The other rows:
  - one for Subject exposure's coordinates;
  - one for what is not ported;
  - one for its range following the input range;
  - one for Fit margin;
  - one for the pickers;
  - one for the strip's histogram;
  - three for the auto adjust (the picker's values, a run with Exposure, its declaration).
- **In `TOOLS`:** after Raw Black/White Point, Highlight Reconstruction and Demosaic, and before Output Colour Profile. The Complete workspace's Adjust tab lists it after Exposure (decision 38, `TAB_TOOLS`).

### Open questions

None open: the tool's name is Dynamic Range, AgX its method (decision 142).
