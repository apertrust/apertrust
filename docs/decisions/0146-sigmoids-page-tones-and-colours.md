# 0146. Sigmoid's page: Tones and Colours

## Context

Sigmoid is Dynamic Range's second method ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)): darktable's sigmoid, its operation `sigmoid` ported ([ports/sigmoid.md](../ports/sigmoid.md)). darktable's page holds contrast, skew, color processing and preserve hue, then two collapsible sections, primaries and display luminance, fourteen values in all.

As darktable has it, the page reads differently from AgX's for the same things: skew, color processing, per channel and RGB ratio, attenuation, rotation, recover purity, target white and black. A switch of method would change the words under a person's hand for the same jobs. The wireframe's board for Sigmoid draws a page that uses AgX's words wherever the two mean the same. Taking it gives Sigmoid a page of Apertrust's own in the first pass, as AgX's ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md), [0131](0131-tones-a-tool-of-apertrusts-own.md)). Its processing, its parameters and every stored value stay darktable's, so darktable's edits render as they did.

## Decision

**Sigmoid's page has AgX's two tabs, Tones and Colours, with the board's rows.** Sigmoid is a darktable method with a page of Apertrust's own ([0131](0131-tones-a-tool-of-apertrusts-own.md)). Its operation `sigmoid`, its fourteen parameters, their ranges, soft ranges, digits, defaults and processing stay darktable's: no operation, golden case or stored value changes. Only the page is Apertrust's: names, tabs, groups, row order, what shows where and the tooltips.

**The tabs are AgX's,** Tones and Colours ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md)), so a switch of method reads the same: Tones holds the tonal job, as the Tone Equalizer's first tab does, and Colours the colour handling, in plain words where darktable says "primaries", as decision [0142](0142-dynamic-range-one-tool-with-a-method-row.md) names the tool for its job. The tab selected stays across a switch of method: Colours under AgX switches to Sigmoid's Colours.

**Tones,** top to bottom, under the Method row:

1. **The read-only strip,** the curve the operation renders, drawn from the tool's values over −8 to +8 EV around middle grey, in AgX's strip's box with its centre cross and no labels, the photo's light behind it, read-only.
2. **Contrast,** darktable's soft range 0.7 to 3, three decimals.
3. **Contrast balance,** −1 to +1.
4. **Output,** a collapsible group, closed at first: Output white, soft range 50 to 100 %, then Output black, soft range 0 to 1 %, four decimals.

**Colours,** top to bottom:

1. **Bright colours,** a choice: **Fade to white,** the default, or **Keep colour.** It comes first so that the tab never empties: the choice that hides the rows below sits above where they were.
2. **Keep hues,** shown with Fade to white only.
3. **Red fade, Red hue shift, Green fade, Green hue shift, Blue fade, Blue hue shift,** in no group, shown with Fade to white only, as on AgX's Colours.
4. **Restore,** shown with Fade to white only.
5. **Base primaries,** last, shown with Fade to white only.

**What shows when** is darktable's `gui_changed`: Keep hues, the per-colour rows, Restore and Base primaries act only on the per-channel curves, so they show only with Fade to white, their values kept while hidden; with Keep colour, Colours shows Bright colours alone.

**The tabs' tooltips** say what each holds, then darktable's word, naming the sections of darktable's page, which has no tabs.

**The per-colour tracks** are AgX's painted tracks. This departs from darktable's sigmoid, which paints each with one stop of its colour (`SETUP_COLOR_COMBO`). Each fade is a ramp of its colour's purity, from full to none as the fade grows. Each hue shift is a ramp of its colour's hue turned from −60° to +60°, as AgX's same sliders are (`Track::AgxPurity` with `attenuate`, `Track::AgxHue` without `reverse`). Sigmoid's fades and hue shifts move the primaries as AgX's do, through darktable's `dt_rotate_and_scale_primary` with the same inset and rotation. So the ramps run the way the values move the colour.

**The rows' tooltips** give the effect first, then darktable's word: "Moves the contrast towards the highlights (+) or the shadows (−); the other end gets softer (darktable: skew)". Every explanation is a tooltip.

**The names,** AgX's wherever the two mean the same:

| darktable | Apertrust |
| --- | --- |
| contrast | Contrast |
| skew | Contrast balance |
| color processing: per channel, RGB ratio | Bright colours: Fade to white, Keep colour |
| preserve hue | Keep hues |
| primaries (section) | Colours, its per-colour rows |
| red attenuation, red rotation (and green, blue) | Red fade, Red hue shift |
| recover purity | Restore |
| base primaries | Base primaries |
| display luminance (section) | Output |
| target white, target black | Output white, Output black |

**The ids** follow the labels under the method's prefix ([0136](0136-ids-follow-the-interfaces-english-words.md), [0142](0142-dynamic-range-one-tool-with-a-method-row.md)): `sigmoid_contrast`, `sigmoid_contrast_balance`, `sigmoid_bright_colours` with the options `fade_to_white` and `keep_colour`, `sigmoid_keep_hues`, `sigmoid_<colour>_fade` and `sigmoid_<colour>_hue_shift`, `sigmoid_restore`, `sigmoid_base_primaries` with darktable's options (`working_profile`, `rec2020`, `display_p3`, `adobe_rgb`, `srgb`), `sigmoid_output_white` and `sigmoid_output_black`; the tabs `sigmoid_tones` and `sigmoid_colours`; the group `sigmoid_output`. The operation and its parameters keep darktable's names.

**Each control is shown as darktable's slider shows its parameter,** through the method's mapping table ([0051](0051-importing-darktables-edits.md)): the fades and Restore as percentages of darktable's fractions, the hue shifts in degrees of its radians, the rest as darktable stores them.

**darktable's presets** are Sigmoid's in the presets pull-down: neutral grey, ACES 100-nit like, Reinhard and smooth, each setting every Sigmoid control and Method. Its scene-referred default is left out: the method's defaults already are it.

## Options considered

- **darktable's page and words as they are:** skew, color processing, attenuation and target white, beside AgX's Contrast, Keep hues, Red fade and Output white for the same things. A switch of method then changes the words for the same jobs.
- **One page, no tabs, with Per colour and Output closed groups:** fourteen values fit one page. But a switch of method would change the page's shape under a person's hand, and a tab chosen under AgX would have nowhere to land.
- **Tabs of Sigmoid's own, after darktable's sections:** a switch of method would change the tabs' names for the same jobs.
- **A Per colour group on Colours:** a group to open for the rows the tab is there for.
- **Bright colours after the rows it hides, or on Tones:** with Keep colour the tab would empty, or the choice would sit away from the rows it shows.
- **Output white and Output black as rows of their own, outside a closed group:** a look, not a fix; most photos keep 100 % and 0.0152 %.
- **Keep hues and the per-colour rows always shown:** they change nothing with Keep colour, as darktable's page says by hiding them.
- **A Fit to photo for Sigmoid:** darktable has none, since Contrast sets the range the curve takes; a fit of Apertrust's own would be a feature of its own.

## Consequences

- **The docs:** [tools/sigmoid.md](../tools/sigmoid.md) holds the page, its controls under the new names with darktable's word for each, its mapping and its invariants; [tools/README.md](../tools/README.md) names it in Dynamic Range's row; [ports/sigmoid.md](../ports/sigmoid.md) points to it. Decisions 131 and 142 point here.
- **The steps,** a commit per piece:
  1. This record and the docs.
  2. Built, all checked in `apertrust-tools`:

     - the method's controls and page
     - the mapping table against `sigmoid`'s parameters with their factors
     - its binding and its reverse, derived from the table
     - its tracks
     - its words in British English, American English, Ukrainian and Polish
     - darktable's four presets, held to darktable's parameters
  3. Built, with switching ([0142](0142-dynamic-range-one-tool-with-a-method-row.md), step 3):

     - the method joined into Dynamic Range's definition and its Method row as the `sigmoid` option
     - its page, shown while Method holds it
     - `sigmoid` planned while it is chosen and `agx` left out
     - the presets' files under Sigmoid's heading
     - the page's frame tests and the rendered invariants
  4. Built: the read-only strip, its curve `apertrust-color`'s `sigmoid_curve`, which the operation's setup uses, and the photo's light behind it, the operation's `sigmoid_input_histogram` readout, a pass of its own that changes no render.
  5. Built: the two tabs, Tones and Colours, with their tooltips, the per-colour rows on Colours in no group, and the tab selected kept across a switch of method.
- **Unchanged:** the `sigmoid` operation's rendering, its parameters and every golden case; the strip's readout is a pass of its own beside them.
- **Out of scope:** darktable's edits choosing the method, planned with their import ([roadmap](../roadmap.md) step 51.7) ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)); Auto adjust leaves Dynamic Range as it is while Sigmoid is the method, where a new photo starts, the Default tone mapper being Sigmoid by default ([0143](0143-auto-adjust-a-wand-per-tool-and-one-toolbar-button-for-all.md)).
