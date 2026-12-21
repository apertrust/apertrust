# 0033. One tone mapper per edit

## Context

darktable offers several tone mappers (AgX, sigmoid, filmic rgb), each a module, and lets an edit stack them. A tone mapper compresses the scene's range for display; run twice on the same pixel, it compresses twice. How does an edit choose its tone mapper, and how do layers and other tools meet it?

## Decision

**The tone mappers are one tool, Dynamic range, each a method of it** ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)): Sigmoid and AgX now, Filmic and Spektrafilm as they are ported, chosen on its Method row. It sits in the Adjust tab, after Exposure ([0038](0038-the-side-panels-tabs-by-editing-stage.md)).

**The background has one tone mapper, chosen per edit:**

- **A setting, Default tone mapper, chooses the method a new edit starts on** (`engine.tone_mapper`, Sigmoid by default, built, [0142](0142-dynamic-range-one-tool-with-a-method-row.md)): a new photo's default steps record it, so the setting never changes an edit made.
- **Each edit holds its method, Dynamic range's `method`, and keeps it;** an edit that holds none is AgX's. At most one tone mapper operation is planned for the background, the chosen method's, its parameters global: the edit's, while the tool is on. On a raw it is on from its default step. On an image that is not a raw it is off until its tool is touched, then planned, as darktable applies its tone mapper's scene-referred default to raws alone ([0032](0032-tools-off-until-first-touched.md); planned, [0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)).
- **Switching an edit's method is one change of the Method row,** one undo step, each method keeping its own values (built with Sigmoid); the setting never changes the method of edits already made.

**A layer may choose its own tone mapper,** planned with layers ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)): any method. It replaces the background's within the layer's mask, never stacked on it, so a pixel is tone-mapped once. Such layers take darktable's masked tone-mapper instances on import ([0051](0051-importing-darktables-edits.md)).

**Every other tool a layer can use acts at its darktable place** ([0022](0022-pipeline-order-and-the-default-pipeline.md)). Those before the tone mapper shape the light it compresses, so a slider means the same on a layer as on the background. The display-referred effects of darktable's (grain, vignetting and the others after it) follow it.

## Options considered

- Each tone mapper a tool of its own, as in darktable: four titles for one job and a rule across four tools ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)).
- One fixed AgX with sigmoid-like looks: not darktable's modules, and an edit made with sigmoid or filmic would not carry over.
- A tone mapper's parameters fitted from other tools' controls: a reducing control that is not darktable's.
- The setting changing the tone mapper of edits already made: an edit would change its look.
- Writing the method into every edit even at AgX: an edit holding none is already AgX's.
- A layer's tone mapper stacked on the background's: a pixel tone-mapped twice.
- Tone mappers on the background only: darktable's masked tone-mapper instances would not import.

## Consequences

- Sigmoid's and filmic rgb's operations are ported; they join Dynamic range as methods with their pages.
- The rule's form in the edit is Dynamic range's `method`, a control of the tool alone ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)).
