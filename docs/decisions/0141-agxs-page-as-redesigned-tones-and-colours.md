# 0141. AgX's page as redesigned: Tones and Colours

## Context

darktable's AgX page has two tabs. Settings holds the input exposure range with auto tune levels and read exposure on one line, the basic curve parameters, then three collapsible sections, show curve, advanced curve parameters and look. Primaries holds the base primaries, disable adjustments, reset primaries' menu and seventeen sliders of primaries geometry before and after the curve.

The page has six faults for a photographer:

- White and black relative exposure, what auto tune levels sets and what people nudge most, sit under a label beside a safety margin few touch.
- There are four ways to brighten, three of them in AgX: Exposure, pivot target output, and the look's brightness and slope.
- Saturation and preserve hue sit on Settings, away from the primaries they work with.
- Read exposure sits on auto tune levels' line and looks like a second way to fit, where it serves a rare case: an edit whose Exposure changed after the range was set.
- The primaries tab is seventeen rows of geometry with no simple first choice.
- The labels are darktable's maths words: relative exposure, pivot, toe, shoulder, attenuation, purity boost, rotation.

The wireframe's board for AgX draws a page that answers them. Taking it gives AgX a page of Apertrust's own in the first pass, as Exposure's, the Tone equalizer's and Colour balance's ([0088](0088-exposures-page-as-redesigned.md), [0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md), [0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md), [0131](0131-tones-a-tool-of-apertrusts-own.md)), in place of darktable's ([0029](0029-a-tool-is-darktables-page.md)). Its processing, its parameters and every stored value stay darktable's, so imported darktable edits render as now and the migration's comparisons are untouched.

## Decision

**AgX's page is the board's: two tabs, Tones and Colours, in place of darktable's settings and primaries.** AgX is a darktable tool with a page of Apertrust's own in the first pass ([0131](0131-tones-a-tool-of-apertrusts-own.md)). Its operation `agx`, its 35 parameters, their ranges, defaults and bindings, and its processing stay darktable's: no operation, edit's values or golden case changes. Only the page is Apertrust's: names, tabs, groups, row order, what shows where, tooltips, Colour style, the read-only strip and the painted tracks.

**The page follows how often each job comes:**

| The photo | What a person reaches for |
| --- | --- |
| Most photos | Nothing: AgX's defaults stand |
| Highlights look grey, or the photo looks flat | Fit to photo, then White point and Contrast |
| Clipping or blocked shadows | White point or Black point, then the roll-offs |
| Too much or too little colour | Saturation, in Look |
| Bright colours turning odd | Keep hues, in Look, then Colour style |

Fit to photo, Contrast, the points and the roll-offs are on Tones' first view, with no group to open, and Colour style is first on Colours. Saturation and Keep hues sit in Look with darktable's look section, of which they are part. Each tab has its everyday rows open; Tones has two closed groups named for what they hold.

**The two tabs are Dynamic range's for every method:** Sigmoid's page has the same two ([0146](0146-sigmoids-page-tones-and-colours.md)), so a switch of method reads the same and keeps the tab selected. Tones holds the tonal job, as the Tone equalizer's bands do; Colours the colour handling, in plain words where darktable says "primaries", as decision [0142](0142-dynamic-range-one-tool-with-a-method-row.md) names the tool for its job. Each tab's tooltip says what it holds, then darktable's word: settings for Tones, primaries for Colours.

**Tones,** top to bottom:

1. **The read-only strip:** darktable's show curve as a strip over the tab ([Gaps](../tools/agx.md#gaps), 1). It draws, from the tool's values, the curve as the operation renders it from Black point to White point, the subject, and where the straight part ends at each side. Behind the curve it draws the photo's light as the curve reads it: each channel in the rendering space on the strip's axis, the operation's `input_histogram` readout ([0019](0019-scopes-and-readouts-counted-on-the-gpu.md)).
2. **Fit to photo,** a line row, its label then the `fit_to_photo` area picker at its end: darktable's auto tune levels, one history step.
3. **Contrast,** the slider reached for most, first among the sliders, right under the one-click Fit to photo.
4. **White point** and **Black point,** each with its picker.
5. **Highlight roll-off, Shadow roll-off,** with darktable's warnings at their ends.
6. **Look,** a collapsible group, closed at first: **Gain, Shadow lift, Brightness,** a grade after the curve, then **Saturation** and **Keep hues,** darktable's look section whole. The grade's tooltips say Exposure is the first place to brighten.
7. **Curve,** a collapsible group, closed at first, most-used first:
   1. Subject exposure and Subject brightness, each with its picker;
   2. Highlights start, Shadows start;
   3. Output white, Output black;
   4. Keep S-shape, Curve gamma, Curve gamma shown while Keep S-shape is off, as darktable shows it;
   5. Fit margin, last.

**Colours,** top to bottom:

1. **Colour style,** a preset row (`Row::Preset`) over darktable's Reset primaries menu. Its options are Blender-like, Smooth and Unmodified, darktable's three items. Each writes the primaries of its name, the base primaries and every fade, hue shift, restore and hue back with the two masters. So it turns Colour adjustments on and Reverse all off, as darktable's `_set_*_primaries` do, and writes nothing else. It never writes Saturation, Keep hues or a control of Tones, as darktable's menu leaves its curve and look alone. The scene-referred default's primaries are Blender-like's, so the row reads Blender-like at the defaults. It shows the option whose every written value the tool holds, and Custom once any of them moves. darktable's presets are whole parameter sets that write the curve and look too. They belong to the presets menu ([tools/agx.md](../tools/agx.md#gaps), 7).
2. **Colour adjustments,** a toggle, darktable's disable adjustments drawn inverted: on by default, its stored value darktable's. The rows below it but Base primaries show while it is on, as darktable shows them.
3. **Before the curve,** a plain group: each colour's fade and hue shift, red, green, then blue.
4. **After the curve,** a plain group: Reverse all with Copy from before at its end, then, while Reverse all is off, Restore all, Hue back all, then each colour's restore and hue back. Copy from before is unavailable while Reverse all is on, as darktable's set from above is.
5. **Base primaries,** last.

**The per-colour tracks are painted as darktable paints them** (`_paint_slider_gradient`, `agx.c` at the reference release), unfilled, by hue at full value: red at 0°, green at 120°, blue at 240°.

| Row | Track |
| --- | --- |
| Fade | The colour to white |
| Restore | White to the colour |
| Hue shift | The colour turned −60° to +60°, at 70 % saturation |
| Hue back | The same, reversed |

**The tool's ⋯** gains **Match Exposure,** darktable's read exposure, the action `match_exposure`, reading Exposure's published `effective_exposure` as now ([0107](0107-packed-lines-one-line-row-with-end-items.md)). It leaves Fit to photo's line.

**Tooltips** give the effect first, then darktable's word: "Where the curve starts to bend into the highlights (darktable: shoulder start)". Every explanation is a tooltip; only the roll-offs' warnings sit inline.

**The names:**

| darktable | Apertrust |
| --- | --- |
| settings, primaries (tabs) | Tones, Colours |
| auto tune levels | Fit to photo |
| read exposure | Match Exposure, in ⋯ |
| white relative exposure, black relative exposure | White point, Black point |
| contrast | Contrast |
| shoulder power, toe power | Highlight roll-off, Shadow roll-off |
| slope, lift, brightness (look) | Gain, Shadow lift, Brightness, in Look |
| pivot relative exposure, pivot target output | Subject exposure, Subject brightness |
| shoulder start, toe start | Highlights start, Shadows start |
| target white, target black | Output white, Output black |
| keep the pivot on the diagonal | Keep S-shape |
| curve y gamma | Curve gamma |
| dynamic range scaling | Fit margin |
| saturation, preserve hue | Saturation, Keep hues, in Look |
| Reset primaries | Colour style |
| disable adjustments | Colour adjustments, inverted: on by default, its stored value darktable's |
| before tone mapping, after tone mapping | Before the curve, After the curve |
| red attenuation, red rotation | Red fade, Red hue shift (green and blue alike) |
| red purity boost, red reverse rotation | Red restore, Red hue back (green and blue alike) |
| master purity boost, master rotation reversal | Restore all, Hue back all |
| reverse all, set from above | Reverse all, Copy from before |
| base primaries | Base primaries |

**The ids** follow the new labels ([0136](0136-ids-follow-the-interfaces-english-words.md)), renamed with the page:

- the page is the AgX method's of Dynamic range, `dynamic_range` ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)), and every id below takes the method's prefix there, `white_point` as `agx_white_point`, the options of a choice or preset row excepted;
- the tabs `settings` and `primaries` become `tones` and `colours`;
- Tones, where `curve_gamma` keeps its id:
  - `range_white_relative_ev` and `range_black_relative_ev` become `white_point` and `black_point`
  - `curve_contrast_around_pivot` becomes `contrast`
  - `curve_shoulder_power` and `curve_toe_power` become `highlight_roll_off` and `shadow_roll_off`
  - `look_slope`, `look_lift`, `look_brightness`, `look_saturation` and `look_original_hue_mix_ratio` become `gain`, `shadow_lift`, `brightness`, `saturation` and `keep_hues`
  - `curve_pivot_x` becomes `subject_exposure`
  - `curve_pivot_y_linear_output` becomes `subject_brightness`
  - `curve_linear_ratio_above_pivot` and `curve_linear_ratio_below_pivot` become `highlights_start` and `shadows_start`
  - `curve_target_display_white_ratio` and `curve_target_display_black_ratio` become `output_white` and `output_black`
  - `auto_gamma` becomes `keep_s_shape`
  - `dynamic_range_scaling` becomes `fit_margin`;
- Colours: `disable_primaries_adjustments` becomes `colour_adjustments`, the id naming what the row shows while the stored value is the inverse; each colour's `<colour>_inset`, `_rotation`, `_outset` and `_unrotation` become `<colour>_fade`, `_hue_shift`, `_restore` and `_hue_back`; `master_outset_ratio` and `master_unrotation_ratio` `restore_all` and `hue_back_all`; `completely_reverse_primaries` `reverse_all`; `base_primaries` and its options keep theirs;
- the groups `look`, `curve`, `before_curve` and `after_curve`, in place of `input_exposure_range`, `basic_curve_parameters`, `show_curve`, `advanced_curve_parameters`, `before_tone_mapping` and `after_tone_mapping`;
- the preset row `colour_style`, its options `blender_like`, `smooth` and `unmodified`, in place of Reset primaries' menu `reset_primaries` and its three actions;
- the pickers take their controls' ids, `white_point`, `black_point`, `subject_exposure` and `subject_brightness`, and Fit to photo's is `fit_to_photo`, its line's label too; the warnings take their rows', `highlight_roll_off` and `shadow_roll_off`;
- the actions `match_exposure` and `copy_from_before`, from `read_exposure` and `set_from_above`.

The operation and its parameters keep darktable's names, `curve_pivot_x` for Subject exposure among them.

**The page is the AgX method's of Dynamic range,** the one tool over every tone mapper, under its Method row, as the board titles it ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)).

## Options considered

- **Colour style writing darktable's whole presets, the curve and look with the primaries:** choosing a colour style on Colours moved Contrast and the roll-offs on Tones, which darktable's Reset primaries never does. A style also put a hand-set tone back to the defaults. A whole preset belongs to the presets menu, where it replaces the tool's values as any preset does.
- **A second row, Tone style, on Tones for the curve's half of the presets:** it adds a row and four languages' words to put in the tool what the presets menu will give whole.
- **darktable's page as it is:** the range a person nudges most under a label beside a margin, four ways to brighten, colour controls split over both tabs, and labels naming toes, shoulders, pivots and purity.
- **darktable's two tabs, renamed:** keeps Saturation and Preserve hue on the curve's tab, and seventeen rows of primaries with no first choice.
- **Read exposure kept on Fit to photo's line:** it reads as a second way to fit; ⋯ keeps it one click away for the rare edit that needs it.
- **Look on Tones' first view:** a third and fourth way to brighten beside Exposure and Contrast; closed, its tooltips send a person to Exposure first.
- **A Per colour group on Colours, closed at first:** a group to open for the rows the tab is there for; Colour style first gives the simple choice above them.
- **Saturation and Keep hues on Colours:** it splits darktable's look section between two tabs, and leaves Colours' first rows to two sliders before the style that names a choice.
- **Contrast after Black point:** the slider reached for most below two that Fit to photo already set.
- **Tabs of Sigmoid's own:** a switch of method would change the tabs' names and lose the tab selected.
- **Colour adjustments under darktable's word, "Disable adjustments":** a toggle that is on to turn something off; drawn inverted, the stored value stays darktable's.
- **The strip from the tool's values alone:** it shows the curve but not what the curve acts on, so White point and Black point would be set with no sight of the photo's light against them.
- **A histogram of the pixels' luminance or largest channel behind the strip:** the curve maps each channel of the rendering space on its own, so either would show a measure the curve never reads.
- **Explanations inline:** the panel is 320 points wide; tooltips hold them, as on Exposure's, the Tone equalizer's and Colour balance's pages.

## Consequences

- **The docs:** [tools/agx.md](../tools/agx.md) holds the page as redesigned, its controls under the new names with darktable's word for each, and its steps; [tools/README.md](../tools/README.md) names it among the darktable tools with a page of their own; [gui.md](../gui.md) names its rows in its examples and its read-only strip among the painted widgets; [roadmap.md](../roadmap.md) lists the steps; [ports/agx.md](../ports/agx.md) points to the page. Decisions 29, 131, 134 and 136 point here.
- **Built:** steps 1 to 7. The steps, one pull request each, a commit per piece, each reviewed before the next:
  1. This record and the docs.
  2. The page: the two tabs, the rows moved, renamed, grouped and ordered as above; Colour adjustments drawn inverted; Match Exposure in ⋯; the ids renamed; the words in British English, American English, Ukrainian and Polish, Exposure's Black level correction tooltip naming Black point among them; the frame and definition tests.
  3. Colour style: the preset row over darktable's Reset primaries menu, with Custom, and its tests against darktable's values.
  4. The read-only strip, drawn from the tool's curve (`apertrust-color`'s `agx_curve`, the one the operation renders), through a custom widget of its own, `Widget::AgxCurve`, and `ProcessingTool::curve_strip`.
  5. The painted tracks, darktable's own for AgX, `Track::AgxPurity` and `Track::AgxHue`, painted in `apertrust_tools::painted` beside Primaries' and Colour balance's.
  6. The photo's light behind the strip: `agx`'s `input_histogram` readout, an entry point of its kernel the engine dispatches in the viewport alone ([0019](0019-scopes-and-readouts-counted-on-the-gpu.md)), declared by the tool and drawn by `AgxCurve` behind the curve.
  7. The tabs shared with Sigmoid ([0146](0146-sigmoids-page-tones-and-colours.md)): Contrast first among Tones' sliders. Saturation and Keep hues in Look. The per-colour rows on Colours after Colour style, in the plain groups Before the curve and After the curve, with no closed Per colour group. The tabs' tooltips with darktable's words. The tab selected kept across a switch of method.
- **Unchanged:** the operation's rendering, its parameters and every golden case; edits from darktable render as now. The tool's version stays 1: before the first release the ids are renamed with no migration ([0136](0136-ids-follow-the-interfaces-english-words.md)).
- **Out of scope:** dragging the strip's white and black marks to set White point and Black point, which is a widget of its own after this. Also out of scope: the other tone mappers' methods ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)); darktable's presets menu for the whole tool ([Gaps](../tools/agx.md#gaps), 7). The curve at a high Curve gamma and the input derivatives are issues of their own.
