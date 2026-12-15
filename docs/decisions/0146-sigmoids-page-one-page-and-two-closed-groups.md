# 0146. Sigmoid's page: one page and two closed groups

## Context

Sigmoid is Tone mapping's second method ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)): darktable's sigmoid, its operation `sigmoid` ported ([ports/sigmoid.md](../ports/sigmoid.md)). darktable's page holds contrast, skew, color processing and preserve hue, then two collapsible sections, primaries and display luminance, fourteen values in all.

As darktable has it, the page reads differently from AgX's for the same things: skew, color processing, per channel and RGB ratio, attenuation, rotation, recover purity, target white and black. A switch of method would change the words under a person's hand for the same jobs. The wireframe's board for Sigmoid draws a page that uses AgX's words wherever the two mean the same. Taking it gives Sigmoid a page of Apertrust's own in the first pass, as AgX's ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md), [0131](0131-tones-a-tool-of-apertrusts-own.md)). Its processing, its parameters and every stored value stay darktable's, so darktable's edits render as they did.

## Decision

**Sigmoid's page is the board's: one page, no tabs, four rows and two closed groups.** Sigmoid is a darktable method with a page of Apertrust's own ([0131](0131-tones-a-tool-of-apertrusts-own.md)). Its operation `sigmoid`, its fourteen parameters, their ranges, soft ranges, digits, defaults and processing stay darktable's: no operation, golden case or stored value changes. Only the page is Apertrust's: names, groups, row order, what shows where and the tooltips.

**The page,** top to bottom, under the Method row:

1. **The read-only strip,** the curve the operation renders, drawn from the tool's values over −8 to +8 EV around middle grey, in AgX's strip's box with its centre cross and no labels, the photo's light behind it, read-only.
2. **Contrast,** darktable's soft range 0.7 to 3, three decimals.
3. **Contrast balance,** −1 to +1.
4. **Bright colours,** a choice: **Fade to white,** the default, or **Keep colour.**
5. **Keep hues,** shown with Fade to white only.
6. **Per colour,** a collapsible group, closed at first, shown with Fade to white only: Red fade, Red hue shift, Green fade, Green hue shift, Blue fade, Blue hue shift; Restore; Base primaries, last, as on AgX's Per colour.
7. **Output,** a collapsible group, closed at first: Output white, soft range 50 to 100 %, then Output black, soft range 0 to 1 %, four decimals.

**What shows when** is darktable's `gui_changed`: Keep hues and Per colour act only on the per-channel curves, so they show only with Fade to white, their values kept while hidden.

**The per-colour tracks** are AgX's painted tracks, a departure from darktable's sigmoid, which paints each with one stop of its colour (`SETUP_COLOR_COMBO`): each fade a ramp of its colour's purity, from full to none as the fade grows, and each hue shift a ramp of its colour's hue turned from −60° to +60°, as AgX's same sliders are (`Track::AgxPurity` with `attenuate`, `Track::AgxHue` without `reverse`). Sigmoid's fades and hue shifts move the primaries as AgX's do, through darktable's `dt_rotate_and_scale_primary` with the same inset and rotation, so the ramps run the way the values move the colour.

**Tooltips** give the effect first, then darktable's word: "Moves the contrast towards the highlights (+) or the shadows (−); the other end gets softer (darktable: skew)". Every explanation is a tooltip.

**The names,** AgX's wherever the two mean the same:

| darktable | Apertrust |
| --- | --- |
| contrast | Contrast |
| skew | Contrast balance |
| color processing: per channel, RGB ratio | Bright colours: Fade to white, Keep colour |
| preserve hue | Keep hues |
| primaries (section) | Per colour |
| red attenuation, red rotation (and green, blue) | Red fade, Red hue shift |
| recover purity | Restore |
| base primaries | Base primaries |
| display luminance (section) | Output |
| target white, target black | Output white, Output black |

**The ids** follow the labels under the method's prefix ([0136](0136-ids-follow-the-interfaces-english-words.md), [0142](0142-dynamic-range-one-tool-with-a-method-row.md)): `sigmoid_contrast`, `sigmoid_contrast_balance`, `sigmoid_bright_colours` with the options `fade_to_white` and `keep_colour`, `sigmoid_keep_hues`, `sigmoid_<colour>_fade` and `sigmoid_<colour>_hue_shift`, `sigmoid_restore`, `sigmoid_base_primaries` with darktable's options (`working_profile`, `rec2020`, `display_p3`, `adobe_rgb`, `srgb`), `sigmoid_output_white` and `sigmoid_output_black`; the groups `sigmoid_per_colour` and `sigmoid_output`. The operation and its parameters keep darktable's names.

**Each control is shown as darktable's slider shows its parameter,** through the method's mapping table ([0051](0051-importing-darktables-edits.md)): the fades and Restore as percentages of darktable's fractions, the hue shifts in degrees of its radians, the rest as darktable stores them.

**darktable's presets** are Sigmoid's in the presets pull-down: neutral grey, ACES 100-nit like, Reinhard and smooth, each setting every Sigmoid control and Method. Its scene-referred default is left out: the method's defaults already are it.

## Options considered

- **darktable's page and words as they are:** skew, color processing, attenuation and target white beside AgX's Contrast, Keep hues, Red fade and Output white for the same things, so a switch of method changes the words for the same jobs.
- **Tabs, as AgX's page has:** fourteen values fit one page; tabs would hide Output behind a second view for nothing.
- **Per colour open at first:** eight rows a person rarely needs before Contrast and Bright colours.
- **Output white and Output black as rows of their own, outside a closed group:** a look, not a fix; most photos keep 100 % and 0.0152 %.
- **Keep hues and Per colour always shown:** they change nothing with Keep colour, as darktable's page says by hiding them.
- **A Fit to photo for Sigmoid:** darktable has none, since Contrast sets the range the curve takes; a fit of Apertrust's own would be a feature of its own.

## Consequences

- **The docs:** [tools/sigmoid.md](../tools/sigmoid.md) holds the page, its controls under the new names with darktable's word for each, its mapping and its invariants; [tools/README.md](../tools/README.md) names it in Tone mapping's row; [ports/sigmoid.md](../ports/sigmoid.md) points to it. Decisions 131 and 142 point here.
- **The steps,** a commit per piece:
  1. This record and the docs.
  2. Built: the method's controls, page, mapping table against `sigmoid`'s parameters with their factors, its binding and its reverse derived from the table, its tracks, its words in British English, American English, Ukrainian and Polish, and darktable's four presets held to darktable's parameters, all checked in `apertrust-tools`.
  3. Built, with switching ([0142](0142-dynamic-range-one-tool-with-a-method-row.md), step 3): the method joined into Tone mapping's definition and its Method row as the `sigmoid` option, its page shown while Method holds it, `sigmoid` planned while it is chosen and `agx` left out, the presets' files under Sigmoid's heading, the page's frame tests and the rendered invariants.
  4. Built: the read-only strip, its curve `apertrust-color`'s `sigmoid_curve`, which the operation's setup uses, and the photo's light behind it, the operation's `sigmoid_input_histogram` readout, a pass of its own that changes no render.
- **Unchanged:** the `sigmoid` operation's rendering, its parameters and every golden case; the strip's readout is a pass of its own beside them.
- **Out of scope:** the Default tone mapper setting and darktable's edits choosing the method ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)); Auto adjust leaves Tone mapping as it is while Sigmoid is the method ([0143](0143-auto-adjust-a-wand-per-tool-and-one-toolbar-button-for-all.md)).
