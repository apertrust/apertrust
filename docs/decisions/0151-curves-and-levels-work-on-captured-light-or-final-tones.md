# 0151. Curves and Levels work on captured light or final tones

## Context

Curves ([0140](0140-one-tool-over-several-instances-of-one-operation.md)) and Levels ([0150](0150-levels-four-tabs-over-two-rgblevels-instances.md)) run darktable's rgb curve and rgb levels at darktable's place, working 42 and 43, before the tone mapper ([0022](0022-pipeline-order-and-the-default-pipeline.md)). A curve or levels on the light the camera captured is not the same edit as one on the tones the screen shows, and darktable is of two minds about which these two modules are for:

- **Their descriptions** call their input display-referred: rgb curve "linear, RGB, display-referred" in and out, rgb levels "linear, RGB, display-referred" in and "non-linear, RGB, display-referred" out (`src/iop/rgbcurve.c`, `src/iop/rgblevels.c`, `description()`, at the reference release).
- **darktable's manual** calls them "inherently incompatible with a scene-referred workflow, because their graphical interface implicitly suggests RGB values that are bounded within the 0-100% range" (`special-topics/color-pipeline.md`).
- **darktable's legacy order** placed them after the tone mappers, rgb levels at 50.2 and rgb curve at 50.5. Its v3.0 and v5.0 orders place them before sigmoid, AgX and filmic rgb, at 42 and 43, as "really versatile … in scene-referred and display-referred workflow" (`src/common/iop_order.c`).

Their maths is the same in either place: a per-channel table on linear working RGB, unbounded above by its exponential fit past the last node. So where they run is the photographer's choice, as darktable's per-edit order (`iop_order_list`) already allows, without letting tools be reordered in general, which the principles exclude ([0001](0001-what-apertrust-is-the-principles.md), [0022](0022-pipeline-order-and-the-default-pipeline.md)).

## Decision

**Curves and Levels each get a Works on choice: Captured light, the default, or Final tones.** Built, for 0.1.

- **Captured light:** before Dynamic Range, at darktable's place in its v5.0 order, working 42 for `rgbcurve` and 43 for `rgblevels`. An edit renders exactly as before this decision.
- **Final tones:** right after Dynamic Range, where darktable's legacy order put them after the tone mappers. The graph's 0 to 1 then means the tones the screen shows, and the histogram resembles Scopes'.

**The control.** A drop-down, first in the tool's Options group ([0100](0100-groups-plain-and-collapsible-one-parent.md)); Levels gains an Options group to hold it.

| | Label | Id | Tooltip |
| --- | --- | --- | --- |
| The row | Works on | `works_on` | What the tool works on: the light the camera captured, before Dynamic Range, or the final tones you see, after it. |
| First option, the default | Captured light | `captured_light` | Before Dynamic Range, on the light as captured; highlights above the graph's top continue the curve. |
| Second option | Final tones | `final_tones` | After Dynamic Range, on the tones the screen shows; the histogram then resembles Scopes'. |

- **Ids** follow the labels ([0136](0136-ids-follow-the-interfaces-english-words.md)): `--set curves.works_on=final_tones`. Its messages in British and American English, Ukrainian and Polish.
- **The header's tooltip follows it** ([gui.md](../gui.md#the-headers-tooltip)): its Works on row says The light as captured for Captured light and The finished picture for Final tones, in place of the row darktable's input and output would give. So one tool never gives two answers to what it works on. darktable's Input, Process and Output lines stay as darktable writes them. The header tooltip planned by [0180](0180-the-header-tooltip-at-a-glance.md) takes its tag from the same choice.
- **A control of the tool alone** ([0126](0126-controls-of-a-tool-alone-and-controls-with-no-row.md)), stored in the edit with the tool's values, with no darktable parameter behind it; a change is one history step ([0078](0078-undo-redo-and-the-edits-history.md)).

**In the engine:**

- **Each operation has a second slot**, its place after the tone mappers, declared in its manifest beside its first: `rgbcurve` at working 46.2 and `rgblevels` at working 46.3, after filmic rgb (46.0), the last of Dynamic Range's methods, and before what darktable lists after it (lut3d, whose number falls between 46.3 and 47.0 if it is ported). The two keep their v5.0 order in both places, rgb curve before rgb levels, so moving both tools moves them together without swapping them.
- **Both slots keep [0022](0022-pipeline-order-and-the-default-pipeline.md)'s rules:** no two operations share a number, the numbers rise with the stages, and `crates/operations/order.md` lists both, held by `crates/operations/tests/order.rs`.
- **The plan** places each of a tool's instances at the slot its Works on chooses; all of a tool's instances move together, in their fixed order ([0140](0140-one-tool-over-several-instances-of-one-operation.md)). A change of Works on rebuilds the plan; the cache keys follow from the chain, so what runs before both places stays cached.
- **With Dynamic Range off,** Final tones runs at the same slot. Between the two places run only `tones` (44.5, [0131](0131-tones-a-tool-of-apertrusts-own.md)) and the other of Curves and Levels while it stays at its own first slot. So moving either alone also moves it past the other.
- **Wherever the tool runs,** the histogram reads at the tool's input and each picker at its tab's instance's input, as at the first slot ([0019](0019-scopes-and-readouts-counted-on-the-gpu.md), [0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md), [0140](0140-one-tool-over-several-instances-of-one-operation.md)).
- **A tool that is off** is a no-op in either place ([0032](0032-tools-off-until-first-touched.md)). Choosing a place, as any control's change does, turns a switched tool on ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)); a place switched while the tool stays off, by a paste or a preset's values, changes nothing.

**Tests:**

- Golden cases `curves-final-tones` and `levels-final-tones`, rendered by darktable with an `iop_order_list` placing rgb curve or rgb levels after AgX; the existing cases unchanged.
- Invariants: Captured light renders exactly as before; off is a no-op in either place; a place switched while the tool stays off changes nothing.

**darktable's edits** (with their import, [0051](0051-importing-darktables-edits.md), planned): the module's place in the edit's `iop_order_list` sets Works on, Final tones where it runs after the tone mapper, Captured light otherwise.

**Layers:** where a layer's Curves and Levels run is settled with layers ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)).

## Options considered

- **darktable's v5.0 place only:** what a curve's graph means stays tied to light above display white, and the edit darktable's legacy order and its manual describe, a curve on the final tones, has no place.
- **After the tone mapper only:** every edit with Curves or Levels would render unlike darktable's in its current order, which the first pass mirrors ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)).
- **Free reordering, as darktable's own order editing allows:** excluded by the principles; a choice of two named places gives the one reorder these tools need.
- **Two tools each, one at each place:** two tools of one darktable module, against one tool per module in the first pass ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)).
- **darktable's legacy place exactly,** after colisa, tone curve and levels (50.2 and 50.5). Those operations are left out, so it is the same place as right after Dynamic Range today, and a later port of any of them would move it.
- **rgb levels before rgb curve at the second place,** as the legacy order lists them: switching both tools would swap them, so the second place keeps the v5.0 order.

## Consequences

- `apertrust-plugin`: the manifest's second slot; `apertrust-operations`: `rgbcurve`'s and `rgblevels`' second slots in `order.md` and the order test.
- `apertrust-tools`: Curves' and Levels' `works_on`, in each tool's Options group, the binding telling the plan each instance's slot, and the tooltip's Works on row from the choice.
- `apertrust-engine`: `edit::instances` placing instances at the chosen slot; the histogram and the pickers read where the instances run.
- `apertrust-golden`: darktable's `iop_order_list` written into the case's history for the two cases.
- It changes [0022](0022-pipeline-order-and-the-default-pipeline.md) for these two operations and [0140](0140-one-tool-over-several-instances-of-one-operation.md)'s place of a tool's instances.
- Everything after the tone mapper is tied to one display range ([layers.md](../layers.md#scene-and-display-domains)), so a Final tones edit is one to revisit when the same edit renders for SDR and HDR.
- Docs: [engine.md](../engine.md#order), [gui.md](../gui.md#the-headers-tooltip), [tools/README.md](../tools/README.md), [tools/curves.md](../tools/curves.md), the `rgbcurve` and `rgblevels` port specs, [layers.md](../layers.md#scene-and-display-domains) and the roadmap.
