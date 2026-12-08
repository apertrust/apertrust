# 0126. Controls of a tool alone, and controls with no row

## Context

A tool's controls are what an edit stores, and its binding turns them into operation parameters ([0028](0028-tools-bound-to-operations.md)); `ProcessingDefinition::check` refuses a control shown in no row, but for one a view covers or a placed preset row writes, as White balance's `preset` ([0027](0027-both-of-darktables-white-balances.md)).

darktable's rotate and perspective keeps in its params values the render never reads: the automatic crop's mode, the lines drawn on the photo (`last_drawn_lines`, `last_drawn_lines_count`) and the quad (`last_quad_lines`). It also stores the crop's four margins, which the render reads but no widget shows: `gui_changed` writes them through the crop fit on every change, a failed fit setting the crop mode off, and the crop drag moves them ([docs/ports/ashift.md](../ports/ashift.md#the-automatic-crop)). How does a tool hold such values?

## Decision

**A control may belong to its tool alone; a control the tool's follow writes may have no row; and a follow write may rewrite the control it follows where the definition declares it: to a choice's fallback, or to any value.**

- **A control of the tool alone** is stored in the edit with the tool's values, through the same commands, history and sidecar as every control, and binds no operation parameter: the binding reads it, or nothing does, and the operation's schema leaves it out. Rotate and perspective's are Automatic cropping (`cropmode`), which has its row and decides the follow writes, and the structure cursors' lines and quad, kept in the original image's coordinates for the 0.2 follow-up's cursors, which write them (planned).
- **`ProcessingDefinition::followed`** lists only what the rules below need, each a `Followed { control, rewrite }`, `rewrite` a `Rewrite`: `Never`, `Fallback(option)` or `Any`; a tool whose follow writes go to controls with rows, as Colour calibration's and White balance's, lists nothing and is unchanged, but for a rewrite it declares, as Crop's margins. `check::sweep` holds every entry with no row to `follow`: some value of its sweep must make `follow` write it. A write of the followed control itself, while `follow` follows that control, is held to its `rewrite`; no sweep need produce it, since an ordinary sweep never fails the fit, so the tool's failing settings test it (J7).
- **A control with no row** is accepted by `check` where it is listed in `followed`. Rotate and perspective's margins, `cl`, `cr`, `ct` and `cb`, are the first, written only by the follow writes and the crop drag, a `SetControl` of their own; a script may set them, and the next change of a control refits them, as darktable's does.
- **A fallback** is the one option a follow write may set a listed choice to even while following that choice itself, which `check::sweep` and `Edit::follow` otherwise refuse as a rewrite of the control the change wrote. It is darktable's failed automatic crop: `do_crop` sets the crop mode off with full margins (`ashift.c:2796-2805`), so Rotate and perspective lists `cropmode` with the fallback `off`. Choosing Largest area or Original format where the fit fails gives one change, its step showing Automatic cropping Off, the margins full and the notice "Automatic cropping failed.", as darktable's combobox does. A fit failing after another control's change writes `off` as an ordinary follow write.
- **Any rewrite** (`Rewrite::Any`) lets a follow write set the control it follows to any value its control takes, after a change of that control alone (`SetControl`, `ResetControl`). It is darktable's crop: `gui_changed` applies the aspect from the edge a margin moved, then `_update_sliders_and_limit` writes every margin back, the one moved too, so a margin the aspect cannot keep, as Left set to 5 % on a 6000 × 4000 photo at Square, goes back near 16.7 % and the frame stays 4000 × 4000. Crop lists its four margins so. After `SetControls` the change's own values stand, as before: the tool worked them out together, as Crop's flip and Size do.
- **No other rewrite of the followed control is allowed:** a control not listed, or listed `Never`, is refused, `EditError::FollowFailed`.
- **How `check` accepts the lines,** written by cursors rather than `follow`, is settled with the 0.2 follow-up's cursors, as is how they are stored (the port spec's open question 2).
- **A parameter fixed with no control** stays as it is ([0004](0004-tools-for-people-operations-for-algorithms.md)): `orthocorr` at 100, refused by `--param` and `Command::Set`, as every parameter of an operation an unedited photo does not run is (`EditError::Optional`), before its owner is asked.

## Options considered

- **The margins as operation parameters no tool owns, set by `Command::Set`:** the tool's follow writes could not write them, and `Set` is only for parameters of an operation an unedited photo runs ([0028](0028-tools-bound-to-operations.md)).
- **A hidden row for each margin:** a row nobody sees, which every client and screen reader would have to skip.
- **The engine computing the margins at render time from the crop mode:** the edit would not hold what the export crops, the crop drag would have nowhere to write, and darktable's history, which stores them, could not be imported as it is.
- **The crop mode and the lines dropped from the edit:** a reopened photo would forget its crop mode, and the cursors' lines could not be put back where they were left.
- **`check` running `follow` to find what it writes:** a definition's check would depend on a sweep of values; a declaration is read at a glance and checked both ways.
- **Every control a tool's `follow` writes listed:** every built tool with follow writes would change for no rule that needs it.
- **The crop mode left on after a failed fit, the margins full:** a deliberate difference from darktable for a small, declared exception; the panel would then show a mode that crops nothing.
- **Any rewrite of the followed control allowed for every tool:** a follow write could then undo the change it follows, and the sweep would lose its check; declared per control, only where darktable writes the control back, the check holds for the rest.
- **Crop's margins written apart, in a second change after the first:** two history steps for one slider move, and a frame shown off its aspect between them.
- **The moved margin kept, the frame off its aspect:** the Aspect row would show an aspect the frame does not have, where darktable's frame keeps it.

## Consequences

- `apertrust-tools`: `ProcessingDefinition::followed` and `Followed`, their use in `check` and `check::sweep`; Rotate and perspective's controls as [its page](../tools/rotate-and-perspective.md#controls) lists them, `followed` holding its four margins and `cropmode` with the fallback `off`; Crop's `followed` holding its four margins with `Rewrite::Any`.
- The engine: `Edit::follow` accepts a listed control's fallback written while following that control, and any value of one listed `Any` after a change of it alone, and nothing else of the kind.
- [tools/README.md](../tools/README.md) rule 13 states the rule; `docs/engine.md` (Follow writes) describes the check and the fallback.
