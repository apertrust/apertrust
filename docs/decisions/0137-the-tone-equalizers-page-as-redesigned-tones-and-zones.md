# 0137. The tone equalizer's page as redesigned: the bands and Zones

## Context

darktable's tone equalizer page has three tabs. Simple holds the nine bands as sliders. Advanced holds the same bands as a graph, then Curve smoothing and the two mask compensations with their wands. Masking holds the filter, the estimator and the mask's settings, and a Display exposure mask toggle sits under every tab. So the bands are split across two tabs by how they are drawn, the compensations sit apart from the settings of the map they compensate, and every label past the bands names darktable's maths: EIGF, the guided filter, a luminance estimator, filter diffusion.

The tool's own tonal map is named Zones and its page speaks photographers' words ([0134](0134-mask-names-only-a-layers-mask-a-tools-tonal-map-is-zones.md)), and its ids follow its labels ([0136](0136-ids-follow-the-interfaces-english-words.md)). The wireframe's board for the Tone Equalizer draws the page those decisions lead to. Taking it gives the tone equalizer a page of Apertrust's own in the first pass, as Exposure's ([0088](0088-exposures-page-as-redesigned.md), [0131](0131-tones-a-tool-of-apertrusts-own.md)), in place of darktable's ([0029](0029-a-tool-is-darktables-page.md)). Its processing, its parameters and every stored value stay darktable's, so imported darktable edits render as now and the migration's comparisons are untouched.

## Decision

**The tone equalizer's page is the board's: one page with no tabs.** It holds the bands and then Zones, an options group ([0100](0100-groups-plain-and-collapsible-one-parent.md)), in place of darktable's Simple, Advanced and Masking. The tone equalizer is a darktable tool with a page of Apertrust's own in the first pass ([0131](0131-tones-a-tool-of-apertrusts-own.md)). Its operation `toneequal` stays darktable's. So do its parameters (their ranges, defaults and bindings) and its processing. No operation, edit's values or golden case changes. Only the page is Apertrust's:

- names
- tabs
- row order
- what shows where
- tooltips
- the zones' histogram strip

**The mental model:** the bands move the tones; Zones decides which band each part of the photo answers to. The bands are what a person edits. Zones is an occasional set-up, best done before the bands move, and the tool works without it. It is how the tool computes, not what it does to the photo, so it is an options group, last, closed at first.

**The bands,** top to bottom:

- **The nine bands,** −8 EV to +0 EV, with nothing above them. A band's tooltip says what it does: "Brightens or darkens the dark highlights, about 3 stops under white".
- **Two views of the bands,** sliders or the graph with the zones' histogram and its warnings ([0031](0031-views-and-curves-of-the-same-stored-values.md)), chosen by the Show as switch (below). Sliders by default, as darktable opens on Simple.
- **The line of Adjust on the photo** ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)), under the bands or the graph: the photo mode's button in both views and, in the graph's alone, Zone and Change before it, since they report what the graph marks.
- **Curve smoothing,** under the bands in both views.

**Zones,** the options group `zones`, with **Fit zones** and **Show zones** on its header, its `ends` ([0100](0100-groups-plain-and-collapsible-one-parent.md), [0107](0107-packed-lines-one-line-row-with-end-items.md)): Fit zones a wand, Show zones an eye, both working with the group closed; Zone shift and Zone spread each carry a wand of their own, below. Its rows, top to bottom:

1. **The zones' histogram,** a read-only strip over the nine bands, −8 to 0 EV: the bands' graph's histogram drawn alone, with no curve or nodes, the same readout and the same warning signs. It shows while the bands are sliders only, since the graph draws the same histogram behind the bands.
2. **Zone shift** (`exposure_boost`) and **Zone spread** (`contrast_boost`), right under the strip, so a fit can be watched as it moves, each with its own wand.
3. **Preserve details** (`details`): Off, Half, Full, then Half, guided and Full, guided, darktable's no, averaged EIGF, EIGF, averaged guided filter and guided filter. The two guided ones are not ported: drawn disabled and refused, as now.
4. **Smoothing size** (`blending`), **Follow edges** (`feathering`), **Brightness from** (`method`, its options keeping their names, each explained in its tooltip), **Smoothing passes** (`iterations`) and **Zone steps** (`quantization`).

**Rows follow darktable's `show_guiding_controls`:** Off hides Zone spread, Smoothing size, Follow edges, Smoothing passes and Zone steps; Half and Half, guided hide Zone spread; Full and Full, guided show every row. So the Simple tone curve and Contrast tone curve presets, which set Off, leave a short Zones group, as darktable's do.

**Fit zones** is darktable's two wands, auto-adjust the average exposure and auto-adjust the contrast, as one change and one history step: Zone shift first, then Zone spread from the shifted zones. Where Zone spread is hidden (Off and Half), it sets Zone shift alone, since darktable's contrast wand can be pressed only where its row shows. It is a `Compute` end item, a wand, on the group's header ([0107](0107-packed-lines-one-line-row-with-end-items.md)), worked out from the zones' histogram.

**Fit zone shift and Fit zone spread** are darktable's two wands, each on its own slider: `Compute` end items on Zone shift's row and Zone spread's. Auto-adjust the average exposure writes Zone shift alone. Auto-adjust the contrast writes Zone spread alone. Each works from the zones as they are now, and each is one history step. Zone spread's wand goes with its row, so it shows only where Preserve details is a Full option. They sit beside Fit zones, not in its place.

**Show zones** is a `View` end item ([0107](0107-packed-lines-one-line-row-with-end-items.md)) on the group's header, an eye: it shows the zones on the photo in place of the render, darktable's display exposure mask. It is view state: never stored, no history step, one view across the edit. It needs the tool on, as Fit zones does, where darktable's toggle turns the module on. Built.

**The zones' histogram** is the operation's `mask_histogram` readout ([0019](0019-scopes-and-readouts-counted-on-the-gpu.md)): 256 bins over −8 to 0 EV and the 5th and 95th percentiles. The bands' graph and the Zones strip draw the same reading, which the app asks for while the section is open, since Fit zones computes from it with the group closed and the sliders' wands with it open.

**The warning,** where the zones' 5th percentile lies below −7.9 EV or their 95th above −0.1 EV, shows on the graph and on the strip with darktable's sign. Its tooltip says which end and names the fix: "The photo's shadows go past the −8 EV band; Fit zones, in Zones, fits the zones to the bands", and the same for the highlights past the +0 EV band.

**Tooltips** give the effect in a photographer's words, as "Slides the zones up (+) or down (−) the bands, so the bands reach the tones you want to change". Only the warning sits inline; every other explanation is a tooltip.

**Show as.** A tool whose tab draws the same stored values two ways, as rows of sliders or as a view of its own, declares it; it never draws the switch. The tone equalizer is its first user, then the colour equalizer and colour balance.

- **One component,** at the right end of the tab strip's row: two small icon buttons, Sliders and the second view, which the tool names (Graph for the tone equalizer). The strip's line stops before it. A tool with one untitled tab draws no tabs, and its strip's row holds the switch alone: the general rule, the tone equalizer's page its first case. The header stays unchanged.
- **The definition** says which tab has two views and which it opens in. The sliders view is the controls' rows, the second view one custom row naming the same controls, and `ProcessingDefinition::check` proves each control shown in each view. Rows of one view only, as the graph's Zone and Change, are a `Row::WhenView` of that view, which the check allows on a tab that offers Show as alone.
- **On every tab.** On a tab with one view, as Colour Balance's Master, it stays in place, disabled. It still shows the other tab's view, and its tooltip is "This tab has one view", so the strip does not jump when the tab changes. On the tone equalizer's one tab it is never disabled.
- **In the tool's ⋯** as a checked item, Show as Sliders, the action `tool-<tool>-show_as_sliders` ([0098](0098-actions-and-shortcuts-after-darktable.md)).
- **A view preference,** kept per tool in the settings ([0043](0043-settings-and-apertrusts-folders.md)), never in the edit: no history step, and presets and Copy and Paste Settings ignore it. One default for every tool sits in Settings › Editing's Tools panel group, Tools with two views open in, Tool's default, Sliders or Graphs (`tools_panel.two_views_open_in`): Tool's default leaves each tool in the view its definition names, and choosing Sliders or Graphs sets every tool, clearing the per-tool choices, so the switch on a tool then changes that tool alone.
- **Screen readers** hear a radio group named Show as, with Sliders and Graph, and disabled with its reason on a one-view tab.

**Scrolling on the photo** raises or lowers the tone under the pointer in both views. This is darktable's on-photo editing with the module focused, and the pointer reads out its zone. It is an Adjust photo mode of the tool's ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)), Adjust on the photo. That mode reads the zones at the pointer and at a point a click fixes ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)).

**The ids** follow the new labels ([0136](0136-ids-follow-the-interfaces-english-words.md)), renamed with the page:

- the tool `toneequal` becomes `tone_equalizer`; the tabs `simple`, `advanced` and `masking` go, the Zones group being `zones`;
- the bands `noise` to `speculars` become `ev_minus_8` to `ev_0`;
- `smoothing` becomes `curve_smoothing`, `exposure_boost` `zone_shift`, `contrast_boost` `zone_spread`, `blending` `smoothing_size`, `feathering` `follow_edges`, `iterations` `smoothing_passes` and `quantization` `zone_steps`;
- `method` becomes `brightness_from`, its option `hsv_value` `hsv_value_rgb_max`, the others as they are;
- `details` becomes `preserve_details`, its options `none`, `averaged_eigf`, `eigf`, `averaged_guided_filter` and `guided_filter` `off`, `half`, `full`, `half_guided` and `full_guided`;
- Fit zones is the action `fit_zones`, the sliders' wands the actions `fit_zone_shift` and `fit_zone_spread`, and Show zones the view `zones`, named by what it shows.

The operation and its parameters keep darktable's names (`--param toneequal.exposure_boost`).

**The names:**

| darktable | Apertrust |
| --- | --- |
| simple, advanced (tabs) | the page, no tab |
| masking (tab) | Zones, a group |
| display exposure mask | Show zones |
| the mask exposure and contrast wands | Fit zones, both as one change; Fit zone shift and Fit zone spread, one on each slider |
| mask exposure compensation | Zone shift |
| mask contrast compensation | Zone spread |
| preserve details: no, averaged EIGF, EIGF, averaged guided filter, guided filter | Off, Half, Full, Half, guided, Full, guided |
| smoothing diameter | Smoothing size |
| edges refinement/feathering | Follow edges |
| luminance estimator | Brightness from |
| filter diffusion | Smoothing passes |
| mask quantization | Zone steps |

**The presets** are named by their result: Compress shadows and highlights, in soft, medium and strong (darktable's EIGF ones), Fill light (relight: fill-in), Simple tone curve and Contrast tone curve, in soft, medium and strong. Planned: the two "mask blending" presets, with names without "mask"; the three guided filter ones wait for that filter.

**Built:** steps 1 to 5. The steps, one pull request each, each reviewed before the next:

1. This record and the docs.
2. Built: the page. It has these parts:

   - the bands and the Zones group
   - the rows moved, renamed, ordered and shown as above
   - the ids renamed
   - the words in British English, American English, Ukrainian and Polish
   - the band graph's warnings without "mask"
   - the Show as switch, with the page its first user

   The switch may come first as a pull request of its own.
3. Built: the zones' histogram: the `mask_histogram` readout, drawn on the bands' graph and the Zones strip with the warnings.
4. Built: Fit zones, Fit zone shift and Fit zone spread, the `Compute` end items over that readout, and the warnings' tooltip naming Fit zones.
5. Built: Show zones, the `View` end item and the Viewer's view of the zones.
6. Built: Adjust on the photo: the pointer's zone, scrolling on the photo, a fixed point and ↑ ↓ ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)).

## Options considered

- **darktable's page as it is:** the bands split over two tabs by how they are drawn, the compensations apart from the map they compensate, and labels naming filters and estimators a photographer does not know.
- **Three tabs kept, renamed:** Simple and Advanced differ only in the view of the bands, which a switch says without a tab; Curve smoothing alone would hold Advanced apart.
- **Two tabs, Tones and Zones:** Zones is an occasional set-up. It changes how the tool computes, not what it does to the photo, which is an options group's place ([0100](0100-groups-plain-and-collapsible-one-parent.md)). A tab for it hides the histogram and its warnings from the bands, and leaves the Show as switch disabled there.
- **A lone tab "Tones"** for the switch's strip: a tab that switches to nothing and repeats the tool's name. The switch only in ⋯ hides the graph; a title row over the bands cannot carry buttons as a group's header does.
- **The compensations on Tones,** where darktable puts them: they move the zones, not the tones, and belong beside the strip that shows them moving.
- **Two buttons in place of Fit zones,** darktable's two wands: the spread depends on the shift, and a person wants both in one step. The slider wands sit beside Fit zones, not in its place.
- **The histogram on the bands only:** fitting the zones then means opening the group and looking away from it to see the result.
- **Show zones as a row on the page,** as darktable's toggle. The zones are set up in Zones, and a toggle on the page is one more row above the bands. On Zones' header it works with the group closed.
- **The view choice per tab or in the edit:** a view stores nothing, and a choice per tab makes the same bands open differently on two tabs.
- **Explanations inline:** the panel is 320 points wide; tooltips hold them, as on Exposure's page.

## Consequences

- **The docs:** [tools/tone-equalizer.md](../tools/tone-equalizer.md) holds the page as redesigned, its controls under the new names and its steps; [tools/README.md](../tools/README.md) names it among the darktable tools with a page of their own and in its table; [gui.md](../gui.md) describes the Show as switch and the Tone Equalizer's end items; [roadmap.md](../roadmap.md) lists the steps; [ports/toneequal.md](../ports/toneequal.md) points to the page from its tool binding notes. Decisions 29, 31, 107, 131 and 134 point here.
- **The code** follows in the steps above; until step 2 the page is darktable's, as built.
- **Unchanged:** the operation, its parameters and every golden case; edits from darktable render as now. The tool's version stays 2: before the first release the ids are renamed with no migration ([0136](0136-ids-follow-the-interfaces-english-words.md)).
- **Out of scope:** porting the guided filters, the presets menu itself, the switch on the colour equalizer, and colour balance's page and renames, decided in [0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md).
