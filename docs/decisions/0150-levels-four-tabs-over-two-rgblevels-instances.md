# 0150. Levels: four tabs over two rgb levels instances

## Context

darktable's rgb levels holds one setup per instance: a Mode choice, linked or independent channels, the R, G and B tabs shown only while independent, and Preserve colors while linked (`src/iop/rgblevels.c`). Each tab is a graph with three handles, black, grey and white, with three point pickers and auto levels under it. Stretching the photo's tones and correcting a cast together takes two instances, one linked and one independent, as a darktable user would stack them. Its operation, `rgblevels`, is ported ([ports/rgblevels.md](../ports/rgblevels.md)).

Curves already applies darktable's rgb curve setups at once, one tab each, over several instances of one operation ([0140](0140-one-tool-over-several-instances-of-one-operation.md)). The wireframe's board Simple tools · 10 · Levels draws rgb levels the same way.

The constraints: the processing is darktable's exactly, instance by instance ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)); a tool that is off changes nothing ([0032](0032-tools-off-until-first-touched.md)); each parameter has one owner ([0004](0004-tools-for-people-operations-for-algorithms.md)); users see one tool, never its instances ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)).

## Decision

**Levels is darktable's rgb levels with a page of Apertrust's own** ([0131](0131-tones-a-tool-of-apertrusts-own.md)'s first kind): four tabs, Luma, Red, Green and Blue, which all apply at once, over two instances of `rgblevels`. Its processing and stored values are darktable's, instance by instance; only the page is Apertrust's.

- **The name** is Levels, its id `levels` ([0135](0135-colour-balance-and-filmic-named-without-rgb.md), [0136](0136-ids-follow-the-interfaces-english-words.md)): "RGB" would name the channels, where Luma acts on luminance.
- **The tabs,** Luma first, each one of darktable's setups:

  | Tab | darktable | Instance |
  | --- | --- | --- |
  | Luma | linked channels; preserve colors: luminance, darktable's default | 0 |
  | Red, Green, Blue | independent channels: R, G, B | 1 |

  The instances run in that order at the operation's place, working 43 ([0022](0022-pipeline-order-and-the-default-pipeline.md)), or both at its second, working 46.3, where Works on chooses Final tones ([0151](0151-curves-and-levels-work-on-captured-light-or-final-tones.md)). Mode goes: the tabs replace it.
- **The controls** are each tab's black, grey and white, darktable's `levels[c][0..2]`, as darktable stores them, 0 to 1: `luma_black`, `luma_grey`, `luma_white`, and `red_`, `green_` and `blue_` the same. Each tab's three are its graph's handles, with no slider rows.
- **Preserve colours** is Luma's instance's `preserve_colors`, kept with no row ([0126](0126-controls-of-a-tool-alone-and-controls-with-no-row.md)), with all seven of darktable's options, none included, so a darktable linked instance of any norm will import into Luma and render as it did.
- **Which instances run:** each only while one of its values is off darktable's default: Luma's while one of its levels, black 0, grey 0.5 and white 1, is, or Preserve colours is off luminance; Red, Green and Blue's while one of their nine levels is. **No instance runs at the defaults, Luma's included**, where Curves runs its Luma instance while the tool is on ([0140](0140-one-tool-over-several-instances-of-one-operation.md)): a tool says so with `ProcessingTool::planned_while_on`, false for Levels alone, and `edit::instances` then plans nothing for its being on ([0032](0032-tools-off-until-first-touched.md)). So Levels on with every value at its default renders as no edit. It departs from darktable's module turned on at its defaults only in the pixels darktable's default levels change: a channel or norm at or below 0, or below 4/65536, which darktable's table rounds ([rgblevels](../ports/rgblevels.md#tool-binding-notes)).
- **A tab whose levels are off the defaults shows a dot** after its name (`ProcessingTool::tab_set`).
- **Grey stays between black and white,** as darktable's handles keep it (`_rgblevels_move_handle`). The tool's follow writes hold each level within 0 to 1 and grey at least 0.05 from black and from white, so black and white are at least 0.1 apart. A level written past its bound is held at it, and grey, which black or white pushes, moves with them. darktable's drag also keeps grey's place between black and white as either moves, from where the drag starts. The graph's drag does (`levels::moved`), and the follow writes stay as they are for the writes that have no drag. Values imported from darktable keep what darktable stored, its pickers' closer levels included.
- **Built:**
  - The graph: darktable's three handles on each tab, and its input histogram. The histogram is one reading at the tool's input. Each tab draws its channel, luminance on Luma, on the Scopes' scale and peak. It is counted where the operation would run while the tool runs no instance.
  - The Black, Grey and White pickers under it, point pickers ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)). Each reads the shown tab's channel, luminance on Luma, also where the tab plans no instance.
  - Fit to photo, Whole photo, darktable's auto, a one-shot picker. Fit to an area, its auto region, is an area picker ([0107](0107-packed-lines-one-line-row-with-end-items.md)).
- **darktable's edits** ([0051](0051-importing-darktables-edits.md), planned): an rgb levels instance imports into its tab by its setup, a linked one into Luma, an independent one into Red, Green and Blue; the first of each setup, a second waiting for layers. An instance at darktable's defaults imports as its tab at the defaults, not run.
- **Tested** against darktable's rgb levels set up the same way: test 0054's linked instance as Luma's, test 0055's independent one as Red, Green and Blue's, and both as two instances, `levels-tabs`.

## Options considered

- **darktable's page as it is,** Mode and the tabs while independent: one setup at a time, so a stretch and a cast correction together would need a second instance, which only layers give.
- **Luma's instance running while the tool is on, as Curves':** Levels turned on with every level untouched would blacken pixels whose norm is 0 or less and round the darkest. No handle would have moved and no dot would say so.
- **An RGB tab as Curves', linked with no norm:** the board has none. Linked with luminance is darktable's default and keeps colours. The Red, Green and Blue tabs at one set of levels do what linked with no norm does.
- **Slider rows for the levels:** darktable's rgb levels has none; its handles are the controls.
- **Grey's range following black and white** ([0030](0030-controls-as-darktables.md)): a range must hold the control's default in every state, and 0.5 lies outside it once black or white passes 0.5.
- **Grey stored as its place between black and white:** darktable's drag keeps it, but the control would no longer be darktable's parameter, and its round trip would not be exact.
- **Keeping the name RGB levels:** Luma acts on luminance, not the three channels, as Curves' Luma does.

## Consequences

- `apertrust-tools`: `processing/levels.rs` with its mapping table, `instance_of`, `follow` and `tab_set`, and `ProcessingTool::planned_while_on`; `apertrust-engine`'s `edit::instances` honouring it.
- `apertrust-golden`: the `levels-tabs` case, and rgb levels cases of several instances planned as the engine plans them; `rgblevels::values` in the operation's crate.
- [tools/levels.md](../tools/levels.md), [tools/README.md](../tools/README.md) and the `rgblevels` port spec describe it; [0135](0135-colour-balance-and-filmic-named-without-rgb.md) names it.
