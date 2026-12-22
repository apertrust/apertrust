# Colour Balance

## In short

Colour Balance is the tool `colour_balance` (decisions 135 and 136), version 2. It is darktable's color balance rgb in the first pass (decision 2), a darktable tool with a page of Apertrust's own (decisions 131 and 138). The person uses it to grade colour: to shift the colour of the shadows, mid-tones and highlights separately, each picked out by its zone, and to give a photo its colour mood. The tool works on layers, has no Auto and is switched (decision 32). Its processing and stored values are darktable's; only the page is Apertrust's.

### What the tool does

- **Master** sets the photo's colour as a whole: Vibrance, Chroma, Saturation and Brightness, then By tone (a closed group of Chroma, Saturation and Brightness, each for Shadows, Mid-tones and Highlights), then Hue shift and contrast (a closed group).
- **Colour grading** tints each tonal range. It opens in its colour wheels: Global, Shadows, Mid-tones and Highlights, each with Luminance, Hue and Chroma. Its four plain groups of sliders are the other view, chosen by the Show as switch. Both views edit the same values ([The wheels](#the-wheels)).
- **Tonal ranges,** an options group, closed at first and last under both tabs, decides which tones each range covers. It holds the Saturation formula, the tonal ranges' graph, Shadows fall-off, Mid-tones centre, Highlights fall-off, White point and Contrast pivot. Each of the three fall-off and centre rows has a Show eye, and the group's header carries Fit white point, a wand ([The page](#the-page)).
- **Where it is:** the Complete workspace's Adjust tab, after Curves (decision 38).
- **Presets,** built in (decision 106): Standard colour, Natural colour, Vibrant colour and Legacy colour, darktable's four basic colourfulness presets, each setting every control.

The tool drives one operation, `colorbalancergb` ([../ports/colorbalancergb.md](../ports/colorbalancergb.md)), and owns every one of its parameters; none is fixed. An unedited photo does not run it. It is planned while the tool is on, as in darktable, where color balance rgb is off until the person turns it on.

### Its controls

Each control is one `colorbalancergb` parameter, shown as darktable's slider shows it: a percentage is the parameter times 100, degrees and EV are the parameter as it is, and every slider shows two decimals. The ids are the label in snake_case (decision 136). The main controls are in the table; the full list, with every range, soft range, step and track, is [Controls](#controls).

| Tab, group | Control id | Range | Default | Parameter owned |
| --- | --- | --- | --- | --- |
| Master | `vibrance` | −100 % to 100 % | 0 | `vibrance` |
| Master | `chroma` | −100 % to 100 % | 0 | `chroma_global` |
| Master | `saturation` | −100 % to 100 % | 0 | `saturation_global` |
| Master | `brightness` | −100 % to 100 % | 0 | `brilliance_global` |
| Master, By tone | `chroma_shadows`, `saturation_mid_tones`, `brightness_highlights` and the other six | −100 % to 100 % | 0 | `chroma_shadows`, `saturation_midtones`, `brilliance_highlights` and the other six |
| Master, Hue shift and contrast | `hue_shift` | −180° to 180° | 0 | `hue_angle` |
| Master, Hue shift and contrast | `contrast` | −100 % to 100 % | 0 | `contrast` |
| Colour grading | `global_luminance`, `global_hue`, `global_chroma`, and the same for `shadows_`, `mid_tones_` and `highlights_` | luminance −100 % to 100 %; hue 0° to 360°; chroma 0 % to 100 % | 0 | `global_Y`, `global_H`, `global_C`, and `shadows_`, `midtones_`, `highlights_` likewise |
| Tonal ranges | `saturation_formula` | `jzazbz`, `ucs_22` | `ucs_22` | `saturation_formula` |
| Tonal ranges | `shadows_fall_off`, `highlights_fall_off` | 0 % to 300 % | 100 % | `shadows_weight`, `highlights_weight` |
| Tonal ranges | `mid_tones_centre` | 0 % to 100 % | 18.45 % | `mask_grey_fulcrum` |
| Tonal ranges, White and pivot | `white_point` | −16 to 16 EV | 0 EV | `white_fulcrum` |
| Tonal ranges, White and pivot | `contrast_pivot` | 0 % to 100 % | 18.45 % | `grey_fulcrum` |

- **Pickers:** darktable's six, on the four hue rows (`global_hue`, `shadows_hue`, `mid_tones_hue`, `highlights_hue`) and the two fulcrums (`white_point`, `contrast_pivot`) ([The pickers](#the-pickers)). A seventh, `fit_white_point`, is a one-shot picker on the Tonal ranges header that writes White point ([Fit white point](#fit-white-point)).
- **Views:** Show shadows, Show mid-tones and Show highlights, the eyes on the three fall-off and centre rows, are the views `shadows`, `mid_tones` and `highlights` of `colorbalancergb`. They show darktable's mask display of a range over a checkerboard ([The Show eyes](#the-show-eyes)).
- **Main controls** (decision 152): on Master, Vibrance and Saturation; on Colour grading, the colour wheels with each wheel's Luminance, Hue and Chroma, in both views. More holds the rest ([Main controls](#main-controls)).
- **Contrast and its pivot** are this tool's, not Exposure's: `contrast` is darktable's percentage and `grey_fulcrum` stands at 18.45 % (decision 22). Brightness is darktable's brilliance (decisions 134 and 138); a mid-tones lift is Mid-tones luminance, `midtones_Y`.
- **A script** sends `SetControl { tool: "colour_balance", control: "contrast", value: 20, done: true }`, and `apertrust-cli edit --set colour_balance.contrast=20` does the same.

### Rules a change keeps

- **Off is a no-op.** The tool is off on a new photo, as darktable's color balance rgb is, and renders nothing. Any write of a control turns it on, whatever the value. `Enable` turns it off, keeping its values; its reset turns it off and clears them; resetting one control leaves it on. Rows B0 and B2 of the [invariants](#invariants) hold this.
- **On at its defaults,** the operation runs at its own defaults, darktable's new instance. The binding sets nothing for a control at its default, so the two grey fulcrums land within one f32 step of darktable's default (row B6).
- **The values are darktable's.** The binding divides a percentage by 100 in f32, within one f32 step of the decimal shown. Each slider's range is darktable's hard range, its track spans darktable's soft range, and its step is darktable's. Row B4 holds the tool's values to darktable's parameters, and `its_sliders_are_darktable_s` holds the sliders.
- **One owner per parameter** (decisions 4, 28 and 29). No parameter has a second control, and Exposure's Contrast is left out of an edit with a warning when read.
- **Both Colour grading views edit the same values** (decision 31). A wheel drag, and a Fit white point press that changes the edit, are one history step.
- **The graph draws what the kernel applies.** The tonal ranges' weights are `apertrust_color::colour_balance::Zones`, and the operation's setup hands the kernel the same numbers, so the two cannot drift.
- **The Show eyes are views, not edits:** never stored, no history step, refused while the tool is off or hidden ([The Show eyes](#the-show-eyes)).
- **Labels** use no "mask", "fulcrum" or "brilliance". A tooltip gives the effect first and darktable's word after it ([Words](#words)).
- **A picker's hue** is stored by darktable from −150° to 390°; the session wraps it onto 0° to 360°. A pick turns the tool on ([The pickers](#the-pickers)).
- **Version 2** plans the operation while the tool is on. A version 1 edit migrates on where a value was off its defaults, and drops its values otherwise, since they rendered nothing (row B7).

### Built and planned

- **Built:** the page in eight steps ([Steps](#steps)): the tabs and groups, Fit white point, the painted tracks, the tonal ranges' graph, the colour wheels with the Show as switch, the Show eyes, and Tonal ranges as an options group. Also built: the six pickers, the four presets and rows B0 to B4 and B6 to B9.
- **Planned:**
  - A colour kind of setting for darktable's mask preview settings, left off the page now (decisions 107 and 138).
  - Row B5, each control on a layer (Phase 4).
  - The hand check on the reference release's GUI at the same areas, to be filled by the maintainer.
  - Row B8's tolerance is marked proposed ([Invariants](#invariants), [Gaps](#gaps)).

### Where the code and tests are

- `crates/tools/src/processing/colour_balance.rs`: the definition, binding and mapping table; its tests are in `crates/tools/src/processing/colour_balance/tests.rs`.
- `crates/tools/tests/colour_balance.rs`: the invariant rows, for example `b0_off_renders_as_no_edit` and `b4_the_golden_cases_values_bind_to_darktable_s_parameters`.
- The operation: `crates/op/colorbalancergb`, specified in [../ports/colorbalancergb.md](../ports/colorbalancergb.md). The shared weights are in `crates/color/src/colour_balance.rs` (`Zones`).
- The widgets: `crates/ui/src/components/colour_wheels.rs` and `tonal_ranges.rs` (`Widget::ColourWheels`, `Widget::TonalRanges`); the app's tests of the wheels are `crates/app/src/tool_panel/colour_wheels/tests.rs`.
- The app draws the page from the definition ([gui.md](../gui.md)). Measures and test images are in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test colour_balance` runs the rows. The synthetic rows and B4 run on CI's software GPUs. The corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d.
- `cargo test -p apertrust-tools colour_balance` runs the unit tests beside the definition, among them `its_sliders_are_darktable_s`.
- `cargo run --release -p apertrust-golden -- run colorbalancergb` checks the operation against darktable-cli; the other case is `colorbalancergb-ucs`. `crates/golden/tests/colorbalancergb.rs` holds row B9's views.
- [Results](#results) gives what each row measured.

## Details

### Status

Tool `colour_balance` (decisions 135 and 136), version 2, its title Colour Balance, without darktable's RGB. It works on layers, has no Auto and is switched (decision 32).

Its header's tooltip says what it is for (`tool-colour_balance-description`, [gui.md](../gui.md#the-headers-tooltip)): "Colour grading: shifts the colour of the shadows, mid-tones and highlights separately, each picked out by its zone. Reach for it to give a photo its colour mood."

It is darktable's color balance rgb in the first pass (decision 2). It is a darktable tool with a page of Apertrust's own (decisions 131 and 138): two tabs, Master and Colour grading, and under both an options group, Tonal ranges, in photographers' words ([The page](#the-page)). Its processing and stored values are darktable's.

- Colour grading opens in its colour wheels, and its four plain groups of sliders are the other view.
- Tonal ranges is closed at first. It carries Fit white point on its header. It opens with the saturation formula and darktable's graph of the three zones, its three rows each with a Show eye ([The Show eyes](#the-show-eyes)).

It drives one operation, `colorbalancergb` ([../ports/colorbalancergb.md](../ports/colorbalancergb.md)). An unedited photo does not run it: it is planned while the tool is on, as in darktable, where color balance rgb is off until the user turns it on (decision 32). The tool owns every one of the operation's parameters; none is fixed.

**Status:** built, in `crates/tools/src/processing/colour_balance.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Adjust, after Curves and before Colour Equalizer, in [README.md](README.md)'s order (decision 38).

- Its rows are tests in `crates/tools/tests/colour_balance.rs`; [Results](#results) gives what they measured.
- Its six pickers, on the four hues and the two fulcrums, are darktable's `color_picker_apply` ([The pickers](#the-pickers); decision 79's 79.10), and Fit white point is the white fulcrum's, declared one-shot ([Fit white point](#fit-white-point)).
- Contrast and its pivot are this tool's, not Exposure's (decision 2): darktable's parameters, `contrast` as darktable's percentage and `grey_fulcrum` at its 18.45 % (decision 22), Contrast pivot on the page. A mid-tones lift is this tool's Mid-tones luminance, `midtones_Y`; darktable's brilliance is Brightness here (decisions 134 and 138).
- The first step is row B1, measured and reported without a bound (decision 22).
- Its page (decision 138): [The page](#the-page), built in eight steps, all built ([Steps](#steps)).
- A choice marked proposed is open; the [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

**Switched** (decision 32; [README.md](README.md), rule 4). Colour Balance is off on a new photo, as darktable's color balance rgb is, and renders nothing. Any write of a control turns it on, whatever the value. The tool takes the values it kept, and darktable's defaults for the others it holds none for. It stays on until `Enable` turns it off, keeping its values, or its reset turns it off and clears them. Resetting one control leaves it on. Its defaults are darktable's, the operation's own, so its controls and binding are as they were: on at its defaults, the operation runs at its own defaults, darktable's new instance.

- **Version 2.** Version 1 planned the operation while a control was off its default. A version 1 edit migrates on where a value was off its defaults, its values as they were; its values are otherwise dropped, since they rendered nothing (row B7).

### The page

Colour Balance's page is the wireframe's board for Colour Balance: two tabs, Master and Colour grading, and under both an options group, Tonal ranges. That makes it a darktable tool with a page of Apertrust's own in the first pass (decisions 2, 29, 131 and 134; decision 138). Its operation, its parameters, their ranges, defaults and bindings stay as [Controls](#controls) has them, so no render or golden case changes and edits from darktable render as they do. Only the page is Apertrust's: names, tabs, groups, row order, what shows where, tooltips, the wheels, the tonal ranges' graph and Fit white point. Where this page and the board differ, the board wins.

**Master sets the photo's colour as a whole; Colour grading tints each tonal range; Tonal ranges decides which tones each range covers.** Master is what most edits need. Colour grading is the colour wheels photographers expect, with exact values on rows under them. Tonal ranges is set-up, not an edit (decision 100): how the tool computes, the saturation formula, the ranges' fall-offs and centre, the white point and the contrast pivot, an occasional set-up, and the tool works at its defaults. Both other tabs act through it, Master's By tone rows and Colour grading's Shadows, Mid-tones and Highlights, so it shows under both, last, and changing the ranges needs no change of tab.

**Master,** top to bottom:

1. **Vibrance, Chroma, Saturation and Brightness,** darktable's global rows, "global" dropped from their labels.
2. **By tone,** a collapsible group, closed at first, its dot showing while a row in it is set: three plain groups, **Chroma**, **Saturation** and **Brightness**, each with Shadows, Mid-tones and Highlights.
3. **Hue shift and contrast,** a collapsible group, closed at first: **Hue shift** and **Contrast**.

**Colour grading,** Wheels by default, Sliders the other view:

- **Wheels:** four wheels, two by two, **Global**, **Shadows**, **Mid-tones** and **Highlights**, in tone order; under them the selected wheel's name, underlined on the wheel, and its **Luminance**, **Hue** (with its picker) and **Chroma** rows ([The wheels](#the-wheels)).
- **Sliders:** the four as plain groups in tone order, each Luminance, Hue and Chroma.
- **Both views** edit the same values (decision 31), and both paint the tracks as darktable does: Luminance black to white, Chroma from white, no chroma, to its wheel's hue, following that wheel's Hue, and Hue darktable's hue track, unfilled, the hues as the wheels' ring places them. Luminance's ramp lies over the control's whole range, as darktable's stops do, so a track over a soft range shows its part of it; Chroma's runs from white to its hue over its soft range, the hue held past it where a value widens the track, so Global's 0 % to 1 % shows its hue as the other chromas do ([In the panel](#in-the-panel)).

**Tonal ranges,** an options group (`GroupKind::Options`, decision 100) in the definition's `after`, last under both tabs, with the mark before its title, closed at first. On its header, **Fit white point,** a wand: darktable's white fulcrum picker read over the whole photo, one history step, working with the group closed ([Fit white point](#fit-white-point)). Its rows, top to bottom:

1. **Saturation formula:** JzAzBz (2021) and UCS 22.
2. **The graph** of the three zones' weights ([The tonal ranges' graph](#the-tonal-ranges-graph)), then **Shadows fall-off**, **Mid-tones centre** and **Highlights fall-off**, each with its eye at its end, **Show shadows**, **Show mid-tones** and **Show highlights** ([The Show eyes](#the-show-eyes)).
3. **White and pivot,** a plain group: **White point** and **Contrast pivot**, each with its picker.

Fit white point writes White point alone, a row of the group, so a wand on the group's header fits the group's rows, as the Tone Equalizer's Fit zones does.

**The Show as switch** sits at the tab strip's end on every tab, Sliders or Wheels (`docs/gui.md`, Show as). On Master, which has one view, it stays in place, disabled, its tooltip "This tab has one view". The tool's ⋯ holds Show as Sliders, a checked item while Colour grading shows its sliders, the action `show_as_sliders` (`tool-colour_balance-show_as_sliders`). Colour grading opens in Wheels: `ProcessingDefinition::show_as` names, for each tab it lists, the view the tab opens in, and the view preference opens a tool it holds nothing for in that view.

#### The wheels

`Widget::ColourWheels`, one custom row naming the twelve wheel controls, the identity view of decision 31, as the tone equalizer's graph is.

- **The point** inside the hue ring sets hue and chroma: its angle the Hue, its distance from the centre the Chroma. It is ⊙ at neutral, an open circle once moved; a small dot in `text_secondary` always marks the wheel's centre, so the starting point shows whatever the point holds.
- **The arc at the wheel's left** sets Chroma alone, tinted with the wheel's hue and white at none; **the arc at its right** sets Luminance, light at the top, 0 at its middle while the span is the soft range. Each arc has a radial tick at its value.
- **A drag** of the point sends `SetControl` on the wheel's Hue and Chroma, a drag of an arc on its Chroma or its Luminance; the release ends the gesture, one `Step { source: You }`, so a drag is one history step, as the band graph's is.
- **A double-click** on a wheel resets its Luminance, Hue and Chroma, three `ResetControl`s in one `Step { source: You }`, one history step, as a double-click resets a slider.
- **Selection:** a click or a drag on a wheel selects it, and the page shows that wheel's plain group alone under the wheels, its name underlined on the wheel. One wheel is selected at a time; the selection is the app's view state, never a history step.
- **The hue pickers** stay on the Hue rows, in both views, each with its picker cursor ([The pickers](#the-pickers)).

The board's sizes are in a frame 296 by 264 that the row's width scales:

- each wheel's hue ring is 38 from its centre, a smooth gradient as thick as a slider's track (4 points, scaled);
- the point reaches 30 at the Chroma track's end;
- the arcs are at 47, Chroma's from 235° at none to 125° at its most, Luminance's from −55° to 55°;
- the hues are turned 15° counter-clockwise from the right.

Shadows is selected at first.

#### Fit white point

darktable's white fulcrum picker read over the whole photo, as a one-shot pick (decision 107's rule 4, decision 138). It is a picker `fit_white_point`, declared one-shot (`Picker::once`), writing White point with the White point picker's pick, `log2` of the maximum's Y in EV. Its end item, `End::Picker`, is the one on the Tonal ranges group's header. It is drawn with the wand face (`ButtonIcon::Wand`) and Fit white point's words and tooltip. A press sends `PhotoModeCommand::Once` over the whole photo ([pickers.md](../pickers.md#a-one-shot-pick)), so the picker is never left on and the White point picker's own area is untouched. It turns the tool on, as any pick does, and is one completed change and one history step where it changes the edit.

#### The tonal ranges' graph

`Widget::TonalRanges`, a read-only custom row that edits no control: darktable's graph of the three zones' weights (`dt_iop_tonecurve_draw` in `colorbalancergb.c`), over brightness, dark to light, with darktable's grey ramp under it, and the Mid-tones centre marked. It is drawn as the Tone Equalizer's zones strip is (`Widget::ZonesHistogram`), its curves from the tool's values, pending ones included, so it follows a drag of Shadows fall-off, Mid-tones centre or Highlights fall-off. The weights are darktable's `opacity_masks`, computed on the CPU by `apertrust-color` beside the kernel's own, so the graph draws what the kernel applies.

- **Its row** names the three controls it reads, Shadows fall-off, Mid-tones centre and Highlights fall-off, each with a slider of its own; `ProcessingDefinition::check` holds it to three percentages of the tool's and counts it as no row of theirs.
- **The weights** are `apertrust_color::colour_balance::Zones`: darktable's `commit_params` slopes, `2 + 2 ×` each fall-off, the mid-tones' width from them and the mask grey fulcrum at darktable's power of 0.41, which puts 18.45 % halfway across. The operation's setup hands the kernel the same numbers, so the two cannot drift. The app samples each weight at darktable's 512 points (`LUT_ELEM`) over the brightness, 0 to 1.
- **Drawn** at the Zones strip's height, on its `sunken` ground, the curves `curve_line` wide:
  - the shadows' curve in `text_disabled`, the mid-tones' in `text_secondary` and the highlights' in `text`, as darktable dims its graph colour to a half and three quarters for the first two;
  - the Mid-tones centre a hairline in `text_secondary` where the three meet, each at 0.5;
  - under the graph, `spacing.xs` below it, the grey ramp `spacing.m` high, black to white, colours that are data.
- **Left out of darktable's:** its opacity legend, a checkered column at the start fading from clear at the top to opaque at the foot. darktable marks no centre; the page does (decision 138).
- **Screen readers** hear it as a label, "Colour Balance, graph of the tonal ranges" (`tonal-ranges-name`); its three rows carry the values.

#### The Show eyes

Show shadows, Show mid-tones and Show highlights, `View` end items with the eye icon (decision 107), the views `shadows`, `mid_tones` and `highlights` of `colorbalancergb`, listed in its `Manifest::views`. Each shows darktable's mask display of its range (`colorbalancergb.c:908-935`): the rendered photo over a checkerboard by that range's weight, the photo where the range acts and the checkerboard where it does not, opaque. As in darktable, the operations after `colorbalancergb` still render it, the tone mapper and the output profile among them: its views are not shown alone (`ViewDef::alone` false), where Show zones' grey passes through them.

The checkerboard is fixed, from the theme, with none of darktable's mask preview settings (decision 107, rule 10). It uses the tokens `checkerboard_light` and `checkerboard_dark`, darktable's white and 0.18 grey (#FFFFFF and #767676 in sRGB) in every built-in theme, and `overlay.checkerboard`, 8 points a square, darktable's size. The app sends them with `Command::ShowView` (`ViewRef::checkerboard`), the size in the screen's pixels as darktable's `DT_PIXEL_APPLY_DPI` makes it, at least 2; the setup makes the colours linear and takes them as the working space's RGB, as darktable takes its own. The first square, at the photo's top-left, is the dark one; the squares are placed in the whole image at the pipe's scale, so a tile shows its part of them, where darktable places them in the region it processes.

A label at the photo's top-left corner names the view, as Show zones' does. Each is view state: never stored, no history step, one view across the edit (`docs/session-protocol.md`, Views). It is drawn disabled, and the session refuses it, while the tool is off or hidden. It turns off when pressed again, when another view turns on, on Esc, as another photo opens, and as the tool is turned off, reset or hidden.

#### Words

British English the source, American English, Ukrainian and Polish (`tool-colour_balance-…` in the four `tools.ftl`), with no "mask", "fulcrum" or "brilliance" in a label. A tooltip gives the effect, then darktable's word:

| Control | Tooltip |
| --- | --- |
| Brightness | "Brighter or darker, each colour keeping its saturation (darktable: global brilliance)" |
| Vibrance, Chroma, Saturation | Their effect, then darktable's: global vibrance, global chroma, global saturation |
| A By tone row | Its effect on its range, then darktable's: shadows, mid-tones or highlights of linear chroma grading, perceptual saturation grading or perceptual brilliance grading |
| Hue shift, Contrast | Their effect, then darktable's: hue shift, contrast |
| A wheel's Luminance, Hue and Chroma | Their effect on the wheel's range, then darktable's: global offset, shadows lift, power or highlights gain, luminance, hue or chroma |
| Saturation formula and its options | Their effect, then darktable's: saturation formula, JzAzBz (2021), darktable UCS (2022) |
| Shadows fall-off, Mid-tones centre, Highlights fall-off | Their effect on the zones, then darktable's: shadows fall-off, mask middle-gray fulcrum, highlights fall-off |
| White point, Contrast pivot | Their effect, then darktable's: white fulcrum, contrast gray fulcrum |
| Fit white point | What it sets, White point, from the photo's brightest area |
| Show shadows, Show mid-tones, Show highlights | What each shows on the photo |

The header's tooltip says each tonal range is picked out by its zone, with no "mask".

**Presets,** built in, first in the header's presets: Standard colour, Natural colour, Vibrant colour and Legacy colour, darktable's basic colorfulness standard, natural skin, vibrant colors and legacy.

#### Steps

One pull request each, each reviewed before the next, each leaving the tool usable:

1. **Built:** decision 138 and this page.
2. **Built:** the page:
   - the tabs, the rows moved, renamed, grouped and ordered as above, the Colour grading tab as sliders;
   - the ids renamed ([Controls](#controls)), the tool's title Colour Balance (decision 135) among them, the source, its tests and this page renamed after it in a move commit of their own;
   - the words in the four languages;
   - the frame and definition tests, every control in one place.
3. **Built:** Fit white point: the one-shot picker, `Picker::once`, and its button.
4. **Built:** the tracks: Luminance and Chroma painted, Chroma following its wheel's Hue, `Track::Chroma`.
5. **Built:** the tonal ranges' graph: `Widget::TonalRanges` and the weights' formula in `apertrust-color` (`colour_balance::Zones`), which the operation's setup shares.
6. **Built:** the colour wheels: `Widget::ColourWheels`, and the Show as switch on Colour grading, `show_as`'s opening view with it, Colour grading opening in Wheels.
7. **Built:** the Show eyes: the three `View` end items, drawn as the three sliders' quads, and the operation's view of each range ([The Show eyes](#the-show-eyes)).
8. **Built:** Tonal ranges as an options group in `after`, with Fit white point, a one-shot picker on a group's header (`ProcessingDefinition::check` accepts a one-shot `End::Picker` there), a wand on it.

### Controls

Each control is one `colorbalancergb` parameter, shown as darktable's slider shows it.

- **A percentage** is the parameter times 100, as darktable's sliders show their factors. The binding divides it by 100 in f32, within one f32 step of the decimal it shows: 18.45 % is 0.18450001 where darktable's default is 0.1845. The binding never writes that default, since a control at its default sets nothing.
- **Degrees and EV** are the parameter as it is.
- **Every slider** shows two decimals, as darktable's do. Its range is darktable's hard range, what a value may hold; its track spans darktable's soft range; its step is darktable's, what `dt_bauhaus_slider_get_step` gives over the soft range ([Sliders against darktable](#sliders-against-darktable)).

Each control has its page's tab, group, label and id (decisions 136 and 138), the id the label in snake_case; darktable's label and parameter are given for comparison. The rows are in the page's order. Tonal ranges, under both tabs, stands in the Tab column.

| Tab | Group | Control (id) | darktable's label and tab | Parameter | Range | Soft range: the track's span | Step | Default | Track |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Master | none | Vibrance (`vibrance`) | Global vibrance, master | `vibrance` | −100 % to 100 % | ±50 % | 0.5 % | 0 | plain |
| Master | none | Chroma (`chroma`) | Global chroma, master | `chroma_global` | −100 % to 100 % | ±50 % | 0.5 % | 0 | plain |
| Master | none | Saturation (`saturation`) | Global saturation, master | `saturation_global` | −100 % to 100 % | the range | 1 % | 0 | plain |
| Master | none | Brightness (`brightness`) | Global brilliance, master | `brilliance_global` | −100 % to 100 % | the range | 1 % | 0 | plain |
| Master | By tone › Chroma | Shadows, Mid-tones, Highlights (`chroma_shadows`, `chroma_mid_tones`, `chroma_highlights`) | the same, linear chroma grading, master | `chroma_shadows`, `chroma_midtones`, `chroma_highlights` | −100 % to 100 % | the range | 1 % | 0 | plain |
| Master | By tone › Saturation | Shadows, Mid-tones, Highlights (`saturation_shadows`, `saturation_mid_tones`, `saturation_highlights`) | the same, perceptual saturation grading, master | `saturation_shadows`, `saturation_midtones`, `saturation_highlights` | −100 % to 100 % | the range | 1 % | 0 | plain |
| Master | By tone › Brightness | Shadows, Mid-tones, Highlights (`brightness_shadows`, `brightness_mid_tones`, `brightness_highlights`) | the same, perceptual brilliance grading, master | `brilliance_shadows`, `brilliance_midtones`, `brilliance_highlights` | −100 % to 100 % | the range | 1 % | 0 | plain |
| Master | Hue shift and contrast | Hue shift (`hue_shift`) | Hue shift, master | `hue_angle` | −180° to 180° | the range | 1° | 0 | plain |
| Master | Hue shift and contrast | Contrast (`contrast`) | Contrast, master | `contrast` | −100 % to 100 % | ±50 % | 0.5 % | 0 | plain |
| Colour grading | Global | Luminance, Hue, Chroma (`global_luminance`, `global_hue`, `global_chroma`) | the same, global offset, 4 ways | `global_Y`, `global_H`, `global_C` | −100 % to 100 %; 0° to 360°; 0 % to 100 % | ±5 %; the range; 0 % to 1 % | 0.05 %; 1°; 0.01 % | 0 | luminance, black to white; hue, darktable's hues, unfilled (`Track::YrgHue`); chroma, white to the wheel's hue, following its Hue (`Track::Chroma`) |
| Colour grading | Shadows | Luminance, Hue, Chroma (`shadows_luminance`, `shadows_hue`, `shadows_chroma`) | the same, shadows lift, 4 ways | `shadows_Y`, `shadows_H`, `shadows_C` | as Global's | the range; the range; 0 % to 50 % | 1 %; 1°; 0.5 % | 0 | as Global's |
| Colour grading | Mid-tones | Luminance, Hue, Chroma (`mid_tones_luminance`, `mid_tones_hue`, `mid_tones_chroma`) | the same, power, 4 ways | `midtones_Y`, `midtones_H`, `midtones_C` | as Global's | ±25 %; the range; 0 % to 10 % | 0.1 %; 1°; 0.1 % | 0 | as Global's |
| Colour grading | Highlights | Luminance, Hue, Chroma (`highlights_luminance`, `highlights_hue`, `highlights_chroma`) | the same, highlights gain, 4 ways | `highlights_Y`, `highlights_H`, `highlights_C` | as Global's | ±50 %; the range; 0 % to 20 % | 0.5 %; 1°; 0.1 % | 0 | as Global's |
| Tonal ranges | none | Saturation formula (`saturation_formula`) | Saturation formula, masks | `saturation_formula` | JzAzBz (2021), UCS 22 (`jzazbz`, `ucs_22`; darktable's darktable UCS (2022)), in darktable's order, both ported | none | none | UCS 22 (decision 22) | a dropdown |
| Tonal ranges | none | Shadows fall-off (`shadows_fall_off`) | Shadows fall-off, luminance ranges, masks | `shadows_weight` | 0 % to 300 % | the range | 1 % | 100 % | plain |
| Tonal ranges | none | Mid-tones centre (`mid_tones_centre`) | Mask middle-grey fulcrum, luminance ranges, masks | `mask_grey_fulcrum` | 0 % to 100 % | the range | 1 % | 18.45 % | plain |
| Tonal ranges | none | Highlights fall-off (`highlights_fall_off`) | Highlights fall-off, luminance ranges, masks | `highlights_weight` | 0 % to 300 % | the range | 1 % | 100 % | plain |
| Tonal ranges | White and pivot | White point (`white_point`) | White fulcrum, threshold, masks | `white_fulcrum` | −16 to 16 EV | ±2 EV | 0.01 EV | 0 EV | plain |
| Tonal ranges | White and pivot | Contrast pivot (`contrast_pivot`) | Contrast grey fulcrum, threshold, masks | `grey_fulcrum` | 0 % to 100 % | 10 % to 50 % | 0.5 % | 18.45 % | plain |
| Tonal ranges | header | Fit white point (`fit_white_point`), a one-shot picker's end item | the white fulcrum's picker, over the whole photo | none: it writes White point | none | none | none | none | none |
| Tonal ranges | none | Show shadows, Show mid-tones, Show highlights (the views `shadows`, `mid_tones`, `highlights`), `View` end items | the show-mask quads on the three rows | none: views, which no edit stores (rule 10) | toggle | none | none | Off | none |

The groups are plain groups (decision 100), except these:

- By tone and Hue shift and contrast are collapsible, closed at first, By tone with a dot while a row in it is set.
- Tonal ranges is an options group, closed at first.

darktable has no collapsible section in this module. A full name, what screen readers say, adds the group to a short label that repeats ("Shadows chroma", "Global hue"), as darktable's shortcuts do. By tone's rows say their range last ("Chroma in shadows"), so no two rows of the tool share a name.

The promises, the tooltips, give the effect first and darktable's word after it ([Words](#words)); the per-range chroma, saturation and brightness tooltips, which darktable words alike, name their range.

`contrast` is Yrg luminance's power around `grey_fulcrum`, `1 + contrast`, at constant Yrg chromaticity; `grey_fulcrum` 18.45 % keeps RGB grey 0.1744 fixed, and RGB 0.18 is 19.04 % (`docs/ports/colorbalancergb.md`, Tool binding notes). A script sends `SetControl { tool: "colour_balance", control: "contrast", value: 20, done: true }`, and `apertrust-cli edit --set colour_balance.contrast=20` does the same; as `colour_balance.contrast`.

**Presets:** darktable's four basic colourfulness presets, built in (decision 106), named as [Words](#words) has them: Standard colour, Natural colour and Vibrant colour, darktable UCS, and Legacy colour, JzAzBz, each setting every control (`docs/ports/colorbalancergb.md`, Presets).

#### The pickers

darktable's six, each `dt_color_picker_new(self, DT_COLOR_PICKER_AREA, …)` on its slider (`colorbalancergb.c:1886`, `:1907`, `:1928`, `:1949`, `:2019`, `:2024`), its quad drawn at the slider's end: an area of `colorbalancergb`'s input, working RGB, with no denoise. Each reads the area's mean and each channel's maximum in Ych, darktable's `pipe_RGB_to_Ych` (`:1261-1275`): through the working profile to XYZ D50, CAT16 to D65, then LMS 2006, Yrg and Ych (`apertrust-color`'s `xyz_to_ych`). Its pick is `color_picker_apply` (`:1278-1338`), in the controls' units:

| Picker | On | Writes |
| --- | --- | --- |
| `global_hue`, `shadows_hue`, `mid_tones_hue`, `highlights_hue` | The Global, Shadows, Mid-tones and Highlights hue | The wheel's hue, the area's opposite, `atan2` of the mean's Ych in degrees plus darktable's 30° shift plus 180°, or with Ctrl (Cmd on the Mac) held its own, without the 180°; and its chroma, the mean's c times its Y, as a percentage |
| `white_point` | White point | `log2` of the maximum's Y, in EV |
| `contrast_pivot` | Contrast pivot | The mean's Y, as a percentage |

The pickers take their controls' ids (decision 138): `global_hue`, `shadows_hue`, `mid_tones_hue`, `highlights_hue`, `white_point` and `contrast_pivot`, their cursors named as the pickers are on the photo ("Colour Balance · Global hue"). A seventh, `fit_white_point`, is declared one-shot, and its pick is `white_point`'s ([Fit white point](#fit-white-point)).

- **darktable stores the hue from −150° to 390°.** The session wraps it onto 0° to 360°, the same angle ([pickers.md](../pickers.md#against-darktable)). darktable bounds nothing else. The session holds each value to its control's range, and leaves out one that is not finite, as `log2` of a black maximum.
- **A pick turns the tool on,** as any write of a control does, and is one step of source Auto where it writes, none where it writes nothing, as White point's on a black area; `On` turning the tool on is a step of its own before the pick's, and a one-shot pick's turning on and its writes are one step, the turning on alone where the pick writes nothing ([pickers.md](../pickers.md#a-one-shot-pick)).
- **Its tooltips** are darktable's, worded as the app's: the hue quads' two lines, "pick opposite color from image" and "ctrl+click to pick selected color" (`:1875`), as "Picks the colour opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.", and the fulcrums' darktable's default for a picker, "pick color from image", as "Pick colour from the photo". Each picker takes an area alone, so its tooltip has no line on choosing one, as darktable's area-only quads have none. On the photo, a Ctrl-click (Cmd-click) is a click carrying Ctrl, so it picks the area's own colour there too, and never switches the picker to a point (decision 105).
- **From the well** (decision 104; [cursors.md](../cursors.md)): the four hue pickers are its main ones. Each has a picker cursor in Pick, `tool-colour_balance-cursor-<picker>` with no key, named as its picker is on the photo ("Colour Balance · Global hue"), in tone order (global, shadows, mid-tones, highlights). Each has an icon of its own, `pick-colour-balance-global`, `-shadows`, `-mid-tones` and `-highlights`, the pipette with a disc whose fill says the tones (a ring with a dot, a filled disc, a ring holding its left half filled, an empty ring). Choosing one turns its picker on, as the other picker cursors do. White point's and Contrast pivot's, advanced ones in Tonal ranges, have none, and neither has Fit white point's: while one is on, the well keeps the cursor the person chose, or Select.
- **Nothing more:** darktable's `gui_changed` after a pick repaints the chroma tracks alone, so nothing more is written.

#### Sliders against darktable

Audited against darktable's `src/iop/colorbalancergb.c`, its params and `gui_init` ([README.md](README.md), Sliders against darktable). darktable's side is in its parameters' units:

- The first column is darktable's labels. A percentage is shown by the "%" format, whose factor of 100 takes two of the four digits `gui_init` sets, so it shows two.
- A hue, the hue shift and White fulcrum show their parameter as it is, with the two digits `dt_bauhaus_slider_from_params` gives.

Apertrust's side is the Controls table above, in the units shown. `its_sliders_are_darktable_s`, in `crates/tools/src/processing/colour_balance/tests.rs`, holds the definition to this table.

| Sliders | darktable: range, soft range | Shown as | Digits | darktable's step, the control's | Differs |
| --- | --- | --- | --- | --- | --- |
| Hue shift | −180 to 180; none | ° | 2 | 1° | No |
| Global vibrance, Contrast, Global chroma | −1 to 1; ±0.5 | % | 2 | 0.5 % | No |
| Shadows, Mid-tones and Highlights chroma; the saturation and brilliance sliders | −1 to 1; none | % | 2 | 1 % | No |
| Global offset luminance, hue, chroma | −1 to 1, 0 to 360, 0 to 1; ±0.05, none, 0 to 0.01 | %, °, % | 2 | 0.05 %, 1°, 0.01 % | No |
| Shadows lift luminance, hue, chroma | −1 to 1, 0 to 360, 0 to 1; ±1, none, 0 to 0.5 | %, °, % | 2 | 1 %, 1°, 0.5 % | No |
| Highlights gain luminance, hue, chroma | −1 to 1, 0 to 360, 0 to 1; ±0.5, none, 0 to 0.2 | %, °, % | 2 | 0.5 %, 1°, 0.1 % | No |
| Power luminance, hue, chroma | −1 to 1, 0 to 360, 0 to 1; ±0.25, none, 0 to 0.1 | %, °, % | 2 | 0.1 %, 1°, 0.1 % | No |
| Shadows and Highlights fall-off | 0 to 3; none | % | 2 | 1 % | No |
| Mask middle-grey fulcrum | 0 to 1; none | % | 2 | 1 % | No |
| White fulcrum | −16 to 16; ±2 | EV | 2 | 0.01 EV | No |
| Contrast grey fulcrum | 0 to 1; 0.1 to 0.5 | % | 2 | 0.5 % | No |

The tracks span the soft ranges, so Global offset chroma's drag runs over 1 %, Contrast's over ±50 % and Shadows lift chroma's over 50 %, as darktable's do. A value typed or scripted beyond widens the track to show it, until the row is reset.

### Main controls

On Master, Vibrance and Saturation; on Colour grading, the colour wheels with each wheel's Luminance, Hue and Chroma, in both views (decision 152; [README](README.md#the-rules), rule 16). More (5) holds Chroma, Brightness, By tone, Hue shift and contrast, and Tonal ranges.

### Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has). No control's unit is Apertrust's: the percentages are darktable's own display of its factors, and B4 holds the tool's values to darktable's parameters.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| B0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame, on one pipeline that `colorbalancergb` joins and leaves on the way | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| B1 | The first step | The tool on at darktable's defaults, the operation's: a control written at its default | Frame, ΔE2000 against no edit: all of it, inside the gamut and within 80 % of its saturation | darktable's behaviour: the operation's gamut mapping, its Yrg chroma clip and its clips of negative channels act at any setting, as darktable's do | Measured and reported, without a bound (decision 22) | Ramp, sweep; the chart; every corpus raw |
| B2 | Each control, moved and reset | Contrast 0 %, a write at its default; contrast +20 %; Brightness −20 %; Global hue 120° with chroma 5 %; the formula JzAzBz; Vibrance, Shadows luminance, Contrast pivot, White point and the formula together; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the frame | Each move changes the frame; reset control by control, the tool stays on and renders as B1's; the tool's reset turns it off and renders as no edit, `colorbalancergb` leaving the plan | Exact | Ramp; the small raw through the viewport; 90D through the viewport and the export |
| B3 | Two controls, in either order | Contrast +20 % and Saturation −30 %; JzAzBz and Brightness +10 % | Frame | The same whichever was set first | Exact | Sweep; 90D through the viewport and the export |
| B4 | Every control, the darktable match | The values of darktable's tests 0083 (params version 4, JzAzBz) and 0093-colorbalancergb-ucs (version 5, darktable UCS), the golden cases `colorbalancergb` and `colorbalancergb-ucs` | The parameters the tool binds, and the kernel's inputs through the operation's `prepare` | darktable's parameters, and so the inputs the golden harness checks against darktable's render | One f32 step on a parameter; two f32 steps, 2.4e-7 relative, on a uniform word; the gamut table exact | The two cases' parameters, on the CPU |
| B5 | Each control on a layer, Phase 4 | B2's moves on a full-mask layer at 100 % | Frame, inside the mask | As the same values on the background | As B2 | Ramp |
| B6 | On at darktable's defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind the operation's own exactly, its two grey fulcrums within one f32 step, as a percentage divided by 100 lands (`check::ONE_STEP_FROM_DEFAULT`); on at its defaults `colorbalancergb` is planned with no parameter set, darktable's new instance; off, it is not planned | Exact | The CPU, a colour raw's context and an image that is not a raw |
| B7 | Version 1's edits | Version 1 entries read from `.apxmp`: Contrast +20 %; Vibrance +30 % and Contrast pivot 30 % with Contrast 0 %; the formula JzAzBz; and Contrast 0 % alone, and nothing | The tool's state; the parameters bound | Those with a value off its default read on and bind what version 1 bound; the others read off, their values dropped, `colorbalancergb` not planned | Exact | The CPU |
| B8 | The pickers | Global hue's picker with Ctrl and without it, and Contrast pivot's, each on a flat patch of colour at the operation's input, applied to the edit as the session applies a pick | The values read back from the edit, which the pick turns on | Global hue the patch's own hue in darktable's Ych with Ctrl, that hue + 180° without it, each wrapped onto 0° to 360°; Contrast pivot the patch's luminance | 1e-4° in hue, 1e-5 relative in the fulcrum, against darktable's arithmetic restated in f64 (proposed) | Red, blue, a skin tone and a cyan, whose own and opposite hues reach below 0° and past 360° in darktable's; the CPU |
| B9 | The Show eyes | Each of the three views on, over darktable's checkerboard and another of two colours and 3 pixels, the whole image and a tile from (5, 3), with both formulas and Shadows fall-off and Mid-tones centre moved; another operation's view, and none | The kernel's output; its uniform | darktable's mask display (`colorbalancergb.c:908-935`) restated: the output without a view times the range's weight plus the checkerboard's square times the rest, alpha 1, the squares placed in the whole image; another operation's view leaves the uniform as with none | 1e-4 a channel | A row of colours from 0.001 to 3.5, 12 × 5 pixels; the GPU |

B4 is how the tool matches darktable. The golden cases check the operation against darktable-cli at the cases' settings, means of 0.0057 and 0.0018 ΔE2000 (`docs/ports/colorbalancergb.md`). B4 holds the tool's controls, set to those settings, to bind exactly those parameters.

Its first step, B1, is the operation's own behaviour at its defaults, which the port matched to darktable's at those defaults within a mean ΔE2000 of 0.0016, max 0.0106, a local check (`docs/ports/colorbalancergb.md`, Per pixel).

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/colour_balance.rs`. The synthetic rows and B4 run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d.

| Row | Result |
| --- | --- |
| B0 | Holds, exactly. Frames byte-identical to no edit, the tool off and untouched or with every control kept, or turned off holding values, on the ramp and the sweep, and on the small raw through the export and the viewport, each on one pipeline that `colorbalancergb` joins and leaves on the way. On all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| B1 | darktable's behaviour: neutral and moderately saturated colours stay, colours near the gamut's edge move; corpus means of 0.0000 to 0.0274 ΔE2000 (below) |
| B2 | Holds, exactly, on the ramp and on the small raw through the viewport, and on the 90D through the viewport and the export: every move changes the frame, a write at the default among them; reset control by control, the tool renders as on at darktable's defaults; the tool's reset renders as no edit |
| B3 | Holds, exactly, on the sweep and on the 90D through the viewport and the export |
| B4 | Holds. Test 0083's kernel inputs are the golden case's byte for byte; test 0093's are within 7.5e-8 relative, one f32 step from a percentage's division, its gamut table exact |
| B6 | Holds |
| B7 | Holds, exactly |
| B8 | Holds: Global hue within 4.0e-5° of darktable's, wrapped, and Contrast pivot within 6.4e-8 relative; the blue's own −94.8° held as 265.2°, the cyan's opposite 373.7° as 13.7° |
| B9 | Holds, within 1e-4 a channel, every case (`crates/golden/tests/colorbalancergb.rs`); the session shows each view and refuses it while the tool is off (`session/tests/tool_view.rs`) |
| By hand | To be filled by the maintainer: the reference release's GUI on the 7R V and the X-T5 at the same areas, each picker's written values, against Apertrust's |

The pickers were checked against darktable's arithmetic restated in f64, on readings made for the test (`crates/tools/src/processing/colour_balance/tests.rs`):

- each hue picker's hue within 4.0e-5° and its chroma within 8.6e-7 relative, on red, green, blue, a skin tone and a cyan, with Ctrl and without;
- White point within 3.5e-7 relative;
- Contrast pivot within 4.6e-8.
 The gap is f32 against f64, the same arithmetic: Yrg's r and g lose their f32 rounding as the white is taken off them, which the hue's angle feels most on colours of little chroma. A neutral area picks a chroma within 1e-5 % of 0.

B1 in detail, with darktable UCS, the default. Colour Calibration runs on every colour raw (decision 27) from darktable master's own defaults, As shot at From White Balance, and compresses the gamut before `colorbalancergb` does.

- **The ramp's greys and the sweep's colours within 80 % of the gamut's saturation:** 0.000.
- **Inside the gamut:** a mean of 0.0606, 2.18 % over 1.0, max 3.92, on pure hues.
- **The whole sweep,** colours with a negative channel included: a mean of 0.148, 5.86 % over 1.0, max 3.97. The synthetic images have no camera, so no As shot to snap.
- **The chart:** a mean of 0.0051, 0.013 % over 1.0, max 2.40.
- **The 31 corpus raws:** means of 0.0000 to 0.0274, at most 0.41 % of pixels over 1.0. The Nikon D5100's mean 0.027 and 0.41 % over 1.0, the Sony ILCE-1's 0.0068 and 0.23 %. Single pixels over 3.0 on the Panasonic DC-S5M2 at 96 MP (3.33) and 24 MP (3.24), the Phase One IQ3 100MP (3.18) and the Nikon Z 9 (3.11).

So darktable UCS leaves neutral and moderately saturated colours where they were and moves colours near the gamut's edge, as darktable's first step does.

**With JzAzBz,** darktable's other formula, measured without colour calibration before it (Exposure's row E1):

- The ramp's greys a mean of 0.0013, max 0.014.
- The sweep within 80 % of the gamut a mean of 0.0012, max 0.015, none over 1.0, the largest on near-neutral colours (saturations 0.05 to 0.2), so from the operation's own f32 round trip rather than its gamut mapping. Inside the gamut a mean of 0.016, 0.34 % over 1.0, max 4.1, on pure hues. The whole sweep a mean of 0.23, 5.4 % over 1.0, max 24.
- The chart: a mean of 0.011, 0.17 % over 1.0, max 4.7.
- The 31 corpus raws: means of 0.0014 to 0.027, at most 0.27 % over 1.0. The Nikon D5100's mean is 0.027. Single pixels are over 3.0 on the Phase One IQ3 100MP (17.0), the Canon EOS R5 (10.8) and the Panasonic DC-S5M2 at 96 MP (7.0) and 24 MP (3.9). The Canon EOS 5D Mark III's DNG (4.0) and the Sony ILCE-1 (3.5) also have single pixels over 3.0.

### In the panel

As built ([The page](#the-page)'s step 6).

- **Tabs:** Master and Colour grading, the first shown at first; the tab shown is the app's for the run. Tonal ranges shows under both, last.
- **Groups:** By tone and Hue shift and contrast are collapsible, closed at first, By tone with a dot while a row in it is set; Colour grading's four groups, Global, Shadows, Mid-tones and Highlights, the Wheels view showing the selected wheel's alone, and Tonal ranges' White and pivot, are plain groups, open; Tonal ranges is an options group, closed at first.
- **Hues** are drawn on darktable's hue track (`Track::YrgHue`) and unfilled, as darktable draws them, each with its picker's quad. So are White point and Contrast pivot ([The pickers](#the-pickers)). A hue's quad is the pipette with a disc whose fill says the tones, its cursor's icon. White point's and Contrast pivot's is the pipette, filled while its picker is on.
- **The hue track** is `paint_hue_sliders` (`colorbalancergb.c:1392-1408`):
  - 20 stops evenly over 0° to 360°, each the hue the slider shows there, Filmlight Yrg's turned 30°, at a chroma of 0.2, held where a channel would go negative, on sRGB as Chroma's are;
  - so a hue sits where the wheels' ring puts it, blue the short stretch it is on the ring, not a sixth of the track as an evenly spaced sRGB hue track would give it;
  - the four rows paint the same, as decision 157 has every hue control painted on its tool's darktable hue scale.
- **A wheel's Luminance and Chroma** are painted as darktable paints them (`colorbalancergb.c:1363-1389` and `:2070-2079`), Each ramp has darktable's 20 stops, blended between them as darktable's are. Luminance's runs over the control's whole range and is drawn over its soft range. Chroma's runs over its soft range, its hue held past it where the track widens:
  - Luminance's greys, black at −100 % and white at 100 %, so Global's ±5 % shows middle greys;
  - Chroma uses `paint_chroma_slider`'s colours on sRGB, always, where darktable uses the display profile and falls back to sRGB. The design system's colours are authored in sRGB and converted to the display with the rest of the panel;
  - Chroma runs from white at the soft range's start to the wheel's hue at its end. Its chroma is held where a channel would go negative, so Global's 0 % to 1 % reaches its hue as the other chromas' 0 % to 100 % do, where darktable's, over the whole range, leave it nearly white.
- **Chroma follows its Hue's value shown,** a change pending included, so a drag of the Hue recolours it at once. The colours are drawn opaque, as the design system's other tracks, where darktable draws them at 40 % over its slider's background. Master's rows, By tone's among them, are plain, as darktable's are.
- **Colour grading** opens in Wheels, the view the app keeps for the tool once the person chooses (`edit.show_as_sliders`).
- **The wheels** are drawn from the values shown, a change pending included:
  - each Chroma and Luminance is placed over the span its slider row shows. The soft range is widened just enough to show a value past it, and kept so until the control is reset. The wheel keeps this in the one memory its slider row shares (`control_span_id`), so a reset of either takes both back to the soft range;
  - the point reaches the ring at the end of Chroma's track, and the arcs are painted as those tracks.
- **The ring** shows each hue at Chroma's most, as its track ends, at the angle the Hue row's degrees give it. It is the same Yrg hue as the Hue row's colour there, only stronger: the row's chroma is at most 0.2, where a ring at it would show red as a pink.
- **Pointer and keys:** a press on a wheel selects it and moves nothing. A drag moves the point or an arc by the pointer's travel from where it was pressed, an arc following the pointer's height. A double-click resets the wheel's three values. A wheel is a radio button for screen readers and the keys, Space or Enter selecting it; the rows under the wheels take the keys for its values.
- **The tonal ranges' graph** follows Tonal ranges' formula, read-only, its curves following the three rows' values shown, a drag's included ([The tonal ranges' graph](#the-tonal-ranges-graph)).
- **Fit white point** is a wand on Tonal ranges' header, never lit, enabled with the group closed: a press reads the whole photo once and sets White point, one history step where it changes the edit ([Fit white point](#fit-white-point)).
- **The Show eyes** end Shadows fall-off, Mid-tones centre and Highlights fall-off. Each is drawn as its slider's quad, as darktable's show-mask quads are: the eye, lit while its view is on, disabled while the tool is off or hidden ([The Show eyes](#the-show-eyes)).
- **Saturation formula** is a dropdown with both of darktable's options, both ported.
- **Keyboard:** every row but the formula is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac. A step is never less than 0.01, the last decimal shown, as darktable's `min_visible`, so Ctrl's tenth moves Global chroma, whose step is 0.01 %. The step grows as a widened track's span does, as darktable's zoom step makes it. The value is rounded to the two decimals shown before it is sent.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items.

### Gaps

What darktable's page has that the panel does not draw yet. A row the definition cannot hold is left out of it until it can:

1. **Mask preview settings,** darktable's last section label with its two checkerboard colours and size: darktable's settings, left off the page (decision 138). The Show eyes draw a fixed checkerboard from the theme, and a colour kind of setting is planned for later (decision 107).
2. **Tooltips with no message:** darktable's tabs' ("global grading", "selective color grading", "isolate luminances"), and a tool tooltip mentioning the first step's shift, which [README.md](README.md) asks for: a definition implies no message for either, so this document says it (B1).

darktable changes no row's range by mode in this module, so the renderer's missing per-mode ranges (`docs/gui.md`, What the renderer still lacks) do not touch it.

### Design choices

- **Control ids:** the page's labels in snake_case (decisions 136 and 138), [Controls](#controls) giving each. `--param colorbalancergb.PARAM` keeps darktable's parameter names, which the tool's mapping table names in its parameter column.
- **Ranges:** darktable's hard ranges, in the unit shown, so every value darktable's sliders take when typed, and every preset, fits.
- **Percentages:** stored as shown, the binding dividing by 100 in f32.
- **Steps:** darktable's, from its soft ranges.
- **Row ids:** B, for colour Balance, leaving C for Colour Calibration.
- **The files' names:** by the tool's English name, as the `tool-bindings` skill has it for every tool: the source and tests `colour_balance.rs`, snake_case, this page kebab-case, apart from the operation's `colorbalancergb`; `colour_balance.rs`, `colour-balance.md` (decision 135).
- **Show as:** the Colour grading tab lists itself in `ProcessingDefinition::show_as`, opening in Wheels, and holds both views' rows, the page drawing one by the view the app keeps (decision 138; `docs/gui.md`, Show as); Master has one view.
- **Exposure's Contrast in an edit:** left out with a warning when read. Exposure stays version 1, and nothing migrates to this tool, since no released edit holds it.
