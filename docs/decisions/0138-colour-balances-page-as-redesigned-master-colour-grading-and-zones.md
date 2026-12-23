# 0138. Colour Balance's page as redesigned: Master, Colour grading and Tonal ranges

## Context

darktable's color balance rgb page has three tabs. Master holds a hue shift, vibrance and contrast. It then has three sections of four sliders each, global and per tonal range, for chroma, saturation and brilliance. 4 ways holds the four grading wheels as twelve sliders, in darktable's order: global offset, shadows lift, highlights gain, power. Masks holds the saturation formula, the luminance ranges with their graph and show-mask quads, and the thresholds. So the rows most edits need sit beside the per-range rows few edits touch. The wheels photographers expect are drawn as sliders. The labels name darktable's maths: fulcrums, brilliance, masks.

The tool is named Colour Balance ([0135](0135-colour-balance-and-filmic-named-without-rgb.md)), its tonal map is Zones and its labels speak photographers' words ([0134](0134-mask-names-only-a-layers-mask-a-tools-tonal-map-is-zones.md)), and its ids follow its labels ([0136](0136-ids-follow-the-interfaces-english-words.md)). The wireframe's board for Colour Balance draws the page those decisions lead to. Taking it gives Colour Balance a page of Apertrust's own in the first pass, as Exposure's and the Tone Equalizer's ([0088](0088-exposures-page-as-redesigned.md), [0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md), [0131](0131-tones-a-tool-of-apertrusts-own.md)), in place of darktable's ([0029](0029-a-tool-is-darktables-page.md)). Its processing, its parameters and every stored value stay darktable's, so imported darktable edits render as now and the migration's comparisons are untouched.

## Decision

**Colour Balance's page is the board's: two tabs, Master and Colour grading.** Under both sits an options group, Tonal ranges, in place of darktable's master, 4 ways and masks. Colour Balance is a darktable tool with a page of Apertrust's own in the first pass ([0131](0131-tones-a-tool-of-apertrusts-own.md)). Its operation `colorbalancergb` stays darktable's. So do its parameters (their ranges, defaults and bindings) and its processing. No operation, edit's values or golden case changes. Only the page is Apertrust's:

- names
- tabs
- groups
- row order
- what shows where
- tooltips
- the wheels
- the tonal ranges' graph
- Fit white point

**The mental model:** Master sets the photo's colour as a whole; Colour grading tints each tonal range; Tonal ranges decides which tones each range covers. Master is what most edits need, four sliders with the per-range rows and the rarer controls in closed groups. Colour grading is the colour wheels photographers expect, exact values on rows under them. Tonal ranges is set-up, not an edit ([0100](0100-groups-plain-and-collapsible-one-parent.md)): how the tool computes, the saturation formula, the ranges' fall-offs and centre, the white point and the contrast pivot, which the tool works without changing. Both other tabs act through it, Master's By tone rows and Colour grading's three tonal wheels, so it shows under both, as the Colour Equalizer's Options does, and changing the ranges needs no change of tab.

**Master,** top to bottom:

1. **Vibrance, Chroma, Saturation and Brightness:** darktable's global rows, "global" dropped from their labels.
2. **By tone,** a collapsible group, closed at first, showing its dot while a row in it is set. It holds three plain groups, Chroma, Saturation and Brightness, each with Shadows, Mid-tones and Highlights (darktable's linear chroma, perceptual saturation and perceptual brilliance grading sections).
3. **Hue shift and contrast,** a collapsible group, closed at first: Hue shift and Contrast.

**Colour grading,** shown as Wheels by default, Sliders the other view, chosen by the Show as switch ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)):

- **Four wheels, two by two:** Global, Shadows, Mid-tones and Highlights, in tone order (darktable's global offset, shadows lift, power and highlights gain).
- **On each wheel:** the point inside the hue ring sets hue and chroma. The arc at its left sets chroma alone, tinted with the wheel's hue and white at none. The arc at its right sets luminance, light at the top, 0 at its middle. Each arc has a radial tick at its value. The point is ⊙ at neutral and an open circle once moved.
- **Selection:** a click or a drag on a wheel selects it, its name underlined, and its Luminance, Hue (with its opposite-colour picker) and Chroma rows show under the wheels, under its name, following it as it moves. One wheel is selected at a time; the selection is view state, never a history step.
- **Show as Sliders:** the four as plain groups in tone order, each Luminance, Hue and Chroma. Both views edit the same values ([0031](0031-views-and-curves-of-the-same-stored-values.md)).
- **Tracks as darktable paints them,** in both views:
  - Luminance runs black to white.
  - Chroma runs white to its wheel's hue over its soft range, and the hue is held past it where a value widens the track. It follows that wheel's Hue, so Global's 0 % to 1 % shows its hue as the others do.
  - Hue shows the hue track.

**Tonal ranges,** an options group (`GroupKind::Options`) in the definition's `after`, last under both tabs, closed at first, with the cog. On its header, **Fit white point,** a wand: darktable's white fulcrum picker read over the whole photo, one history step, working with the group closed. Its rows, top to bottom:

1. **Saturation formula:** JzAzBz (2021) and UCS 22.
2. **The graph:** darktable's read-only graph of the three zones' weights over brightness, dark to light, with a grey ramp under it and the Mid-tones centre marked, drawn as the Tone Equalizer's zones strip is. Then Shadows fall-off, Mid-tones centre and Highlights fall-off, each with its eye, Show shadows, Show mid-tones and Show highlights.
3. **White and pivot,** a plain group: White point and Contrast pivot, each with its picker.

Fit white point writes White point alone, a row of the group, so a wand on the group's header fits the group's rows, as the Tone Equalizer's Fit zones does ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)).

**The Show as switch** sits at the tab strip's end on every tab, Sliders or Wheels. On Master, which has one view, it stays in place, disabled. The tool's ⋯ gains Show as Sliders, a checked item, the action `show_as_sliders`. Colour Balance is the switch's first tool that opens in its second view: `ProcessingDefinition::show_as` gains, for each tab it lists, the view the tab opens in, and the view preference ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)), a tool absent from it, opens in that view.

**The wheels** are one custom row, `Widget::ColourWheels`, naming the twelve controls: the identity view of [0031](0031-views-and-curves-of-the-same-stored-values.md), as the tone equalizer's graph is, which `ProcessingDefinition::check` allows as a second row of those controls. A drag of the point writes the wheel's Hue and Chroma, a drag of an arc its Chroma or its Luminance, each by `SetControl` and its release one `Step { source: You }`, so a drag is one history step. In the Wheels view the page shows the selected wheel's plain group alone under the wheels; the app keeps the selection.

**Fit white point is a one-shot pick,** by [0107](0107-packed-lines-one-line-row-with-end-items.md)'s rule 4: what darktable computes that a picker can do is a picker. It is a picker `fit_white_point`, declared one-shot (`Picker::once`). It writes White point with the White point picker's pick, darktable's `color_picker_apply` on the maximum's Y. Its end item, `End::Picker`, sends `PhotoModeCommand::Once` over the whole photo. It is never left on. It is the one end item of the Tonal ranges group's header, a wand (`ButtonIcon::Wand`) with Fit white point's words and tooltip, as a group's `Compute` is. `ProcessingDefinition::check` accepts an `End::Picker` on a collapsible or options group's header when its picker is one-shot. It refuses one that stays on, which needs an area and a mode a header has none of. A pick turns the tool on, as any pick does. Where it changes the edit, it is one completed change and one history step.

**The Show eyes** are three `View` end items ([0107](0107-packed-lines-one-line-row-with-end-items.md)), each on its row: the views `shadows`, `mid_tones` and `highlights` of the operation `colorbalancergb`, which lists them in `Manifest::views`. Each shows darktable's mask display of its range: the rendered photo over a checkerboard, by that range's weight, so the photo shows where the range acts and the checkerboard where it does not. As in darktable, the operations after it still render the display, the tone mapper and the output profile among them: the manifest declares these views not shown alone (`ViewDef::alone`), where the tone equalizer's zones pass through them. The checkerboard is fixed, from the theme, with no settings ([0107](0107-packed-lines-one-line-row-with-end-items.md)'s rule 10): two colour tokens and a size, darktable's white, 0.18 grey and 8 points, which the app sends with the view's command (`ViewRef::checkerboard`). Each is view state: never stored, no history step, one view across the edit, refused while the tool is off or hidden, as Show zones is.

**The tonal ranges' graph** is a read-only custom row that edits no control, `Widget::TonalRanges`. It draws darktable's three weights (`opacity_masks`) from the tool's values, pending ones included, so it follows a drag of the three rows. The weights' formula is computed on the CPU by `apertrust-color`, beside the kernel's own, so the graph draws what the kernel applies ([0065](0065-names-and-crates.md), [0125](0125-rotate-and-perspectives-geometry-on-the-cpu-in-apertrust-color.md)).

**Tooltips** give the effect, then darktable's word: Brightness's is "Brighter or darker, each colour keeping its saturation (darktable: global brilliance)". Every explanation is a tooltip; nothing sits inline.

**The names:**

| darktable | Apertrust |
| --- | --- |
| color balance rgb | Colour Balance ([0135](0135-colour-balance-and-filmic-named-without-rgb.md)) |
| master, 4 ways (tabs), masks (tab) | Master, Colour grading (tabs), Tonal ranges (options group) |
| global vibrance, global chroma, global saturation, global brilliance | Vibrance, Chroma, Saturation, Brightness |
| linear chroma grading, perceptual saturation grading, perceptual brilliance grading (sections) | By tone: Chroma, Saturation, Brightness |
| global offset, shadows lift, power, highlights gain | Global, Shadows, Mid-tones, Highlights |
| luminance ranges, threshold (sections) | Tonal ranges' graph and rows, White and pivot |
| mask middle-gray fulcrum | Mid-tones centre |
| white fulcrum, contrast gray fulcrum | White point, Contrast pivot |
| white fulcrum's picker, over the photo | Fit white point |
| the show-mask buttons | Show shadows, Show mid-tones, Show highlights |
| darktable UCS (2022) | UCS 22 |
| basic colorfulness: standard, natural skin, vibrant colors (presets) | Standard colour, Natural colour, Vibrant colour |

**The ids** follow the new labels ([0136](0136-ids-follow-the-interfaces-english-words.md)), renamed with the page:

- the tool `colorbalancergb` becomes `colour_balance`; the tabs `master` stays and `four_ways` becomes `colour_grading`, and the tab `masks` becomes the options group `tonal_ranges`;
- Master: `vibrance` stays; `chroma_global`, `saturation_global` and `brilliance_global` become `chroma`, `saturation` and `brightness`; `hue_angle` becomes `hue_shift`, and `contrast` stays;
- By tone: `chroma_*` and `saturation_*` keep their ids but for `midtones`, which becomes `mid_tones`; `brilliance_*` becomes `brightness_*`;
- the wheels: `global_y`, `global_h` and `global_c` become `global_luminance`, `global_hue` and `global_chroma`, and the same for `shadows`, `mid_tones` (from `midtones`) and `highlights`: full names, since Chroma repeats between the By tone rows and the wheels;
- Tonal ranges: `saturation_formula` stays, its option `ucs` becomes `ucs_22`; `shadows_weight` becomes `shadows_fall_off`, `mask_grey_fulcrum` `mid_tones_centre`, `highlights_weight` `highlights_fall_off`, `white_fulcrum` `white_point` and `grey_fulcrum` `contrast_pivot`;
- the groups `by_tone`, `hue_shift_and_contrast`, `tonal_ranges` and `white_and_pivot`; the plain groups inside them take their labels' words as `check` allows;
- the pickers take their controls' ids: `global_hue`, `shadows_hue`, `mid_tones_hue`, `highlights_hue`, `white_point` and `contrast_pivot`, and the one-shot `fit_white_point`;
- the views `shadows`, `mid_tones` and `highlights`.

The operation and its parameters keep darktable's names (`--param colorbalancergb.white_fulcrum`).

**The presets,** when the presets menu comes, are named Standard colour, Natural colour and Vibrant colour.

**Built:** steps 1 to 8. They cover:

- this record and the docs
- the page
- Fit white point
- the tracks
- the tonal ranges' graph
- the colour wheels, with the Show as switch on Colour grading, opening in Wheels
- the Show eyes
- Tonal ranges as an options group, with Fit white point on its header

The steps are one pull request each, each reviewed before the next and each leaving the tool usable:

1. This record and the docs.
2. The page. It has these parts:

   - the tabs
   - the rows moved, renamed, grouped and ordered as above, with the Colour grading tab as sliders
   - the ids renamed, the tool's title Colour Balance among them, and the source, tests and page renamed after it
   - the words in British English, American English, Ukrainian and Polish, with no "mask", "fulcrum" or "brilliance" in a label
   - the frame and definition tests, every control in one place
3. Fit white point: the one-shot picker and its button.
4. The tracks: Luminance and Chroma painted, Chroma following its wheel's Hue.
5. The tonal ranges' graph, `Widget::TonalRanges`, with the weights' formula in `apertrust-color`.
6. The colour wheels, `Widget::ColourWheels`, and the Show as switch on Colour grading, opening in Wheels.
7. The Show eyes: the three `View` end items and the operation's view of each range.
8. Tonal ranges an options group in `after`, Fit white point a wand on its header: a one-shot picker allowed on a group's header.

## Options considered

- **darktable's page as it is:** the rows most edits need among per-range rows few touch, the grading wheels drawn as twelve sliders, labels naming fulcrums, brilliance and masks.
- **Zones as a third tab:** the rows are set-up, which an options group says by its mark and its place last. A tab hides the ranges that By tone and the wheels act through, so changing them means changing tabs.
- **Fit white point at Master's top, on a line of its own:** it writes White point, a row of the Tonal ranges group. So the wand belongs on that group's header, where it also works with the group closed, as the Tone Equalizer's Fit zones does.
- **darktable's three tabs, renamed:** keeps 4 ways in darktable's order, power after highlights gain, and the per-range rows on Master open, a long first tab.
- **The wheels alone, no Sliders view:** exact values and keyboard steps need the rows; the switch already exists for the Tone Equalizer.
- **The selected wheel's rows under each wheel:** four sets of three rows under the wheels is the Sliders view again.
- **Fit white point as a `Compute`:** the operation would compute a maximum the White point picker already reads, and the tool restate its pick's arithmetic; [0107](0107-packed-lines-one-line-row-with-end-items.md)'s rule 4 makes what a picker can do a picker, as RGB levels' Auto.
- **The tonal ranges' graph from a readout of the operation:** the graph draws the controls' curves, not the photo, so it needs no GPU reading; computed from the values, it follows a drag at once.
- **Show eyes as darktable's checkerboard colour and size settings:** [0107](0107-packed-lines-one-line-row-with-end-items.md)'s rule 10 fixes it from the theme.
- **Chroma's ramp over the whole range, as darktable's:** Global's soft range is 0 % to 1 %, so its track shows only the first hundredth of the ramp, nearly white, and never the hue its Hue sets.
- **Explanations inline:** the panel is 320 points wide; tooltips hold them, as on Exposure's and the Tone Equalizer's pages.

## Consequences

- **The docs:** [tools/colour-balance.md](../tools/colour-balance.md) holds the page as redesigned, its controls under the new names and its steps; [tools/README.md](../tools/README.md) names it among the darktable tools with a page of their own; [gui.md](../gui.md) describes the Show as switch's opening view and the wheels; [roadmap.md](../roadmap.md) lists the steps; [ports/colorbalancergb.md](../ports/colorbalancergb.md) points to the page from its tool binding notes. Decisions 29, 31, 107, 131, 134, 135, 136 and 137 point here.
- **The code** follows in the steps above, the page from step 2 and Fit white point from step 3.
- **Unchanged:** the operation's processing, its parameters and every golden case; edits from darktable render as now. Step 7 added the operation's three views, which no render without a view runs. The tool's version stays 2: before the first release the ids are renamed with no migration ([0136](0136-ids-follow-the-interfaces-english-words.md)).
- **Out of scope:** the presets menu itself, the presets named when it comes; darktable's mask preview settings; Filmic, named when its tool is built ([0135](0135-colour-balance-and-filmic-named-without-rgb.md)).
