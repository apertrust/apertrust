# 0107. Packed lines: one line row with end items

## Context

darktable packs several widgets on one line in many of the first-pass modules ([0029](0029-a-tool-is-darktables-page.md)). At the reference release ([0003](0003-the-reference-is-darktables-latest-stable-release.md)) there are 30 such box lines, 38 quads (a button at the end of a slider or a combobox, `src/bauhaus/bauhaus.c:1111-1121`), and the utilities' lines. Fourteen modules have none.

What sits at a line's end is one of seven things:

- a colour picker;
- a pure action on the tool's own values;
- an action that reads another tool;
- a computation the engine makes from the photo;
- a mode on the photo;
- a view of a mask;
- a read-only warning.

Ctrl and Shift pick variants of some actions. Availability and mutual exclusion are the only rules the lines carry.

A definition has five shapes for these today: `Row::Pickers`, `Row::Buttons`, `Row::Action`, a slider's `Quad` (`Picker` or `Line`) and custom widgets. They split darktable's lines where they meet. AgX's Auto tune levels and its Read exposure camera button share one line in darktable (`src/iop/agx.c:2068-2084`) but are two rows here. Its Set from above shares Reverse all's line (`agx.c:2339-2356`) but is a row of its own. Showmask views, computing quads and warnings have no shape at all. `Row::Action` draws a button that never runs, and an action sees only its own tool's values, which AgX's Read exposure cannot work with.

## Decision

**One line row replaces `Row::Pickers`, `Row::Buttons` and `Row::Action`, and an `end` list of a closed set of end items replaces the slider's quad.** The line row is `Row::Line { start, readout, end }`. Slider, Choice, Toggle and Setting rows carry an `end` list too, and so does a preset row (built, Crop's frame's way up at its Aspect row's end). Built so far:

- The first two steps of the order below: the line row and `end` in place of the three rows and the quad, then AgX's buttons.
  - AgX's buttons cover lines of any shape, a toggle's end items, end items' availability, menus, published facts and warnings.
- The third step: `Row::Fields` for a utility's settings, with Export's pixels line moved to it.
- `Compute` and `View`, with the tone equalizer's Fit zones and Show zones.
- `Picker::once`, with Colour Balance's Fit white point.

The rest is planned. [gui.md](../gui.md#line-rows-and-end-items) holds the details.

1. **The line row.** `Row::Line { start, readout, end }`:
   - `start` is nothing, a label (a plain group's words, as `Row::Pickers`' label is), or a control (its label being darktable's reset label, double-clicked to reset it, as `Row::Buttons`' is).
   - `readouts` are texts and a swatch the tool computes, in the label's place, each at a fixed place, as Colour Calibration's CCT is (`ReadoutDef`). A readout may also show a photo mode's reading, such as the Tone Equalizer's Zone and Change, sent with the photo mode (`ReadoutDef::mode`; [0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)).
   - `end` is the row's end items.

   A slider's `Quad` becomes its `end`: one item, since darktable's quad is one. A choice, a toggle or a setting may take a few. The end items are drawn where a slider's quad goes, before its value, and after a choice's option or a toggle's switch, at the row's end. Take a line with no start and no readout whose first item is a text `Action` or `Compute`, or the text button of a one-shot `Picker`. It draws that first item at the start, where `Row::Action`'s button is today, and the rest at the line's end.

   This lands first, in a change of its own with no change of behaviour, before any new kind of end item: every page reads as it does now.
2. **End items, a closed list** (`End`):

   | Item | What it does | darktable's |
   | --- | --- | --- |
   | `Picker(id)` | Turns a picker of `ProcessingDefinition::pickers` on and off ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)), as `Quad::Picker` and `Row::Pickers`' buttons do. A picker declared one-shot (`Picker::once`) is never left on: a press sends `PhotoModeCommand::Once` over the whole photo (79.17), as Levels' Fit to photo. A one-shot picker's face is an icon or a text, as an `Action`'s | 17 quads; the pickers on AgX's, Colour Calibration's and Levels' lines; Curves' Point and Area, on the line under its curve; Levels' Fit to photo; Colour Balance's Fit white point, its white fulcrum's picker over the whole photo ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)) |
   | `Action` | A pure action, `ProcessingTool::action` on the values shown and the photo, one change. Its face is an icon or a text, or one small button for one action between two states, drawn with the icon of the state the values are in (`ProcessingTool::action_on`), a press running it whatever the state, as Crop's frame's way up (`Face::Either`, built). It may open a menu of several actions in place of running one, as AgX's Reset primaries does (`agx.c:2280-2288`, `:2100-2121`) | Orientation's four buttons, AgX's three, crop's aspect flip, lens correction's scale to 1 |
   | `Compute` | A result the tool's operation computes from the photo, which the tool's `apply` writes as one change (rule 4); at a line's end, or as a wand at a collapsible or options group's header, fitting the group's options (below) | The tone equalizer's wands, as one Fit zones ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)), demosaic's capture sharpen radius, Rotate and Perspective's Auto, which finds lines and fits its kind, the colour checker's validate and recompute |
   | `Mode` | Chooses a cursor of the tool's ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)), its button a second door to it (rule 7) | Rotate and Perspective's Freehand rotation, Straighten, Vertical, Horizontal and Rectangle |
   | `View` | Shows on the photo, in place of the render, what a control acts on, which is view state (rule 6), at a line's or a slider's end, or a group's header; named "Show" and what it shows, Show zones, Show clipping ([0134](0134-mask-names-only-a-layers-mask-a-tools-tonal-map-is-zones.md)) | 13 showmask quads, Colour Balance's three as Show shadows, Show mid-tones and Show highlights ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)); Filmic RGB's and the tone equalizer's mask toggles |
   | `Warning` | A read-only sign shown while the tool's check reports it (rule 9) | AgX's toe and shoulder power quads (`agx.c:1727-1735`) |

   **A group's header** carries end items too ([0100](0100-groups-plain-and-collapsible-one-parent.md)): `Group::ends`, of `Compute`, `View` and a one-shot `Picker` alone, on a collapsible or options group. A compute there is one of the tool's computes (`ProcessingDefinition::computes` collects a group's as well as a line's).
   - Its action is `tool-<tool>-<id>`, and its face is the wand (`ButtonIcon::Wand`).
   - It is worked out by `ProcessingTool::apply` and sent as `Command::Compute`, writing only controls of rows inside its group.
   - It is drawn and enabled as a line's compute is, disabled while the tool cannot read the photo. A one-shot picker there, Colour Balance's Fit white point ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)), is drawn with the same wand face and its picker's own words and tooltip. It sends `PhotoModeCommand::Once` over the whole photo, as a line's does. A picker that stays on is refused, because a header has no area or mode for it. A tool's Auto adjust does not run a wand.

   **Availability** follows the tool's `available` rule, extended to end items. It is pure, on the values shown and the photo, reported by the session with the tool's state, and followed at once by the app's pending display, as a control's is. An item that cannot act is drawn disabled. AgX's Set from above is insensitive while Reverse all is on (`agx.c:1744-1746`). A picker's availability stays `ProcessingTool::picker_ready`.
3. **Published facts between tools.** An action may declare that it reads a named fact another tool publishes. The publishing tool computes the fact with its own pure function of its values and the photo, and declares it in its definition. The action receives that value alone, never the whole edit's values. A tool that is off publishes nothing, as its values change no other tool's result (decision 32), so the action is given no fact from it and reads one left out as darktable reads an exposure that is not on, Match Exposure's as 0. Wherever the action runs, in the app or for a script, the fact comes from the same edit, through the same function.

   The first is Exposure's `effective_exposure`. In manual mode it is the exposure, less the camera's bias where Undo exposure compensation is on, plus the held-back exposure where Undo highlight protection is on. In Automatic mode it is the exposure automatic mode computed, 0 until the session reports one, as darktable 5.8.0 publishes it (commit fbb22cc0c8, ahead of the reference release). That is darktable 5.8.0's `dt_dev_exposure_get_effective_exposure` (`src/develop/develop.c:3843-3878`), through Exposure's proxy (`src/iop/exposure.c:843-863`). A tool's `publish` is given, beside its values, the computed values the session reports with them (decision 87), which the app keeps with the tool's state. AgX's Read exposure sets the range from it (`agx.c:1042-1052`).

   The type is `Published`, kept apart from the header tooltip's `about::Line` and the events' facts ([0059](0059-one-event-system.md)).
4. **`Compute` is shaped like a pick.**
   - The session asks the tool's operation for a named result on the current render, as `Operation::computed` gives a computed value ([0087](0087-the-raws-histogram-counted-once-for-an-operation-that-reads-it.md)).
   - The tool's pure `apply` turns the result and the tool's values into the controls it writes, one change and one history step, as a pick's reading is applied.
   - What darktable computes that a picker can do is a picker. Levels' Fit to photo is a one-shot pick over the whole photo, its button a `Picker` end item of a picker declared one-shot, sending `PhotoModeCommand::Once` (79.17), and its Fit to an area, darktable's auto region, an area picker (`rgblevels.c:1081-1097`).
   - What needs no pixels is an action. Lens correction's autoscale is a pure action given the lens data and the photo's size (`lens.cc:4211-4219`).
   - Each compute comes with its tool's port.
5. **Modifier variants are actions of their own.** Each variant has its own id, as `tool-rotate_and_perspective-apply_rotation` beside `tool-rotate_and_perspective-apply`, the Apply of Rotate and Perspective's structure cursors, darktable's fit variants.
   - A click on the button runs its plain action. Ctrl (Cmd on the Mac) or Shift runs the variant, as darktable's modifiers do (`ashift.c:5334-5341`, `:5482-5492`). The button's tooltip lists the keys.
   - Every variant is reachable without a modifier: on touch, where Touch mode's design puts them, still to draw ([0094](0094-one-interface-standard-and-touch-modes.md)), by shortcuts, by scripts and through the MCP. Each is listed among [0098](0098-actions-and-shortcuts-after-darktable.md)'s actions, as History's Compress and Truncate already are, separately.
   - A gesture's keys on the photo stay the gesture's, as Colour Balance's hue pickers read Ctrl through `PickKeys`, picking the colour itself in place of its opposite ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)).
6. **One view across the edit.** A `View` is view state, as `Hide` is ([0078](0078-undo-redo-and-the-edits-history.md)): never stored, no history step, never exported.
   - Turning one on turns any other off.
   - It turns off when pressed again, when another view turns on, on Esc, when the photo changes, and when its tool is reset or turned off.
   - While it is on, a label on the photo names it, as a picker's area names its tool.
   - While it is on, the scopes and the Colour picker stay on the edit, as darktable's histogram does, its preview pipe never showing the mask. The session renders the edit without the view beside the view's frame, only while they read a frame, and they read that ([0019](0019-scopes-and-readouts-counted-on-the-gpu.md)).
     - The clipping overlays mark nothing on the view's frame, and their toggles are kept.
     - A tool's own picker measures and applies nothing.
     - Built.
   - Turning it on sends a session command of its own beside `Hide`, never on the edit, and the session reports which view is on.
   - So darktable's rule that Colour Balance RGB's mask is refused while the blend mask shows (`colorbalancergb.c:1421-1425`) is the one-view rule.
   - Built with the first tool that has a view, the tone equalizer's Show zones ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)): `End::View` names the view and the operation that shows it, which lists it in `Manifest::views`; `Command::ShowView` turns it on or off, `ToolState::view` reports it, and the live frame's plans carry it as `ImageContext::view`, the planner leaving out the operations after its own but those that move pixels, as darktable's passthrough does. It is refused while its tool is off or hidden, and Esc, Select's key, turns it off. Colour Balance's Show eyes followed ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)), on its sliders' ends, their operation's views declared not shown alone (`ViewDef::alone`), so the rest of the pipe renders them, as darktable's does, with the theme's checkerboard sent in `ViewRef::checkerboard`.
7. **Every mode on the photo is a photo mode of the Adjust kind, with a cursor** ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md), [0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).
   - Its `Mode` button and its cursor are two doors to it, as a picker's button and its picker cursor are: pressing either turns it on, and while it is on the cursor is chosen and the button lit. The session holds one photo mode on at a time, a picker or an Adjust one, so modes are exclusive with no declaration of their own.
   - `Quad::Line` becomes a `Mode` at the end of Rotate and Perspective's rotation slider, choosing a Freehand rotation cursor.
   - A Crop cursor group of one, Crop (C, with crop's port), its frame, and a Geometry cursor group come with those ports ([0161](0161-a-cursor-groups-list-holds-its-tools-own-choices-and-actions.md)); Geometry holds, in this order, Freehand rotation, Straighten, the automatic straightening, drawn disabled until it is built, and Rotate and Perspective's structure cursors, Vertical, Horizontal and Rectangle (its 0.2 follow-up), each the second door of a `Mode` on the tool's Structure line. None of the last five has a default key. A structure cursor puts its own lines on the photo: two for a direction, or four corners for Rectangle, dragged into place. Its Apply (a plate between them) or Enter fits its own direction as one change, `tool-rotate_and_perspective-apply` with its variants (rule 5). So Rotate and Perspective has no Fit buttons: its one `Compute` is Auto, which finds lines and fits its kind.
   - **A structure cursor's right-click is its own,** an exception to [0091](0091-context-menus-places-and-tools-items-as-actions.md)'s photo context menu. While one is chosen, a right-click on the photo, or a long press on touch, puts that cursor's lines back at their starting positions and removes nothing. The photo's menu does not open. Crop's frame reset is its cursor's (built) and a picker's area reset is its picker's ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)). Its route without a right-click ([0094](0094-one-interface-standard-and-touch-modes.md), rule 3) is settled with the 0.2 follow-up's design.
   - A tool's main modes are in the well. Its advanced ones are reached from their button alone, as [0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) rules for pickers.
   - An Adjust photo mode on puts its tool's controls on the photo, and the viewport shows what its declaration's view asks, as darktable's does while the module has focus, Rotate and Perspective's photo uncropped [0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md). There is no toggle of its own.
   - While Freehand rotation is on:
     - a drag inside the crop area moves it in Original format;
     - a drag elsewhere rotates the photo;
     - a right-drag draws a line that Rotation levels, its right press being the photo mode's own, as a structure cursor's right-click is.
8. **Two layouts besides the line:**
   - **`Row::Fields`** puts two or three compact controls, numbers or choices, on one line, sharing its width. Each field may have a separator before it (`×`, `@`) and a unit after it. The line has no label of its own, or its words at its start where its declaration labels it (`Fields::labelled`). Crop's Size is an example: it follows Aspect ratio with nothing above it to name it, and its fields are then as wide as the widest needs and at the row's end. Each control keeps its own accessible name, tooltip and actions. Below the width they need, the fields fold into ordinary labelled rows, one each, the line's own words not drawn.
     - Lens correction's focal length, aperture and distance use it (`lens.cc:4906-4932`). Each takes a typed value and offers darktable's values for the lens found, as darktable's editable comboboxes do (the tool's page).
     - Export's pixels line moves to it, `[w] × [h] px`, its fields the width and height settings. The centimetre and inch lines, `[w] × [h] cm @ [dpi] dpi`, show lengths worked out from the stored pixels and the resolution, which a field naming one setting cannot show, so they and the scale stay `Widget::ExportSize`. The pixels line's fields fit at their least width across the Tools panel's 240 to 600 points, so it stays one line with no label there, as [0090](0090-export-as-a-photos-tab-tool.md) has it. A utility's fields name its settings by their keys, as its setting rows do ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)).
   - **A tab strip may end with end items,** pickers or actions, after the last tab, as darktable's rgb curve puts its pickers at the end of its channel tabs (`rgbcurve.c:1485-1560`). Curves, its page Apertrust's own, puts its Point and Area on a line under its curve instead ([0135](0135-colour-balance-and-filmic-named-without-rgb.md), [tools/curves.md](../tools/curves.md)).
9. **`Warning`** sits in the quad's place, before a slider's value.
   - It shows only while the tool's pure check, on its values and the photo, reports it, in the `warning` colour. Its message is its tooltip and its description to screen readers.
   - Its place stays reserved while it is hidden, so the value never moves. It has no press action.
   - AgX's toe and shoulder power warnings are the first: the curve has lost its S shape and the fallback curve takes over (`agx.c:1727-1735`, tooltips `:1856-1880`).
   - darktable's preference to hide them (`plugins/darkroom/agx/enable_curve_warnings`, on by default) is not offered.
10. **No colour settings now.** Colour Balance's Show eyes draw a fixed checkerboard from the theme in place of darktable's two checkerboard colour settings (`colorbalancergb.c:2034-2049`). A colour kind of setting, a swatch opening a colour chooser, is planned for these and later needs.
11. **Not covered by a kind:** the colour checker's chart frame on the photo, which darktable draws while its section is open (`channelmixerrgb.c:2897`). It is decided with that port.

**The order of the work:**

1. `Row::Line` and `end` replace `Row::Pickers`, `Row::Buttons`, `Row::Action` and `Quad`, with no change of behaviour.
2. AgX's buttons:
   - a press runs `ProcessingTool::action`;
   - end items with their availability;
   - Copy from before (darktable's set from above) at the end of Reverse all's row, darktable's reset primaries menu now Colour style's preset row (decision 141);
   - Match Exposure (darktable's read exposure) through Exposure's published `effective_exposure`, an item of the tool's ⋯ with no button (decision 141);
   - the roll-offs' warnings (darktable's toe and shoulder);
   - Fit to photo (darktable's auto tune levels) on a line with its picker.
3. `Row::Fields`, with Export's pixels line moved to it.
4. The rest with each tool's port: `Compute`, `Mode` and the Geometry group, `View`, the tab strip's end items and the colour kind of setting.

## Options considered

- **Keep the three rows and add new kinds beside them:** every rule written for several rows that do the same thing, and AgX's line still split in two.
- **A free-form box of any widgets:** darktable's `dt_gui_hbox` as data. Nothing to check, every layout a new case for the renderer, and the accessibility and action rules left to each tool.
- **The whole edit's values given to an action:** makes every action depend on every tool, which neither a test nor layers could hold apart. One named fact keeps the dependency declared and the action pure.
- **One action with a modifier mask, as `pick` takes `PickKeys`:** a variant then has no id, so no shortcut, script, MCP tool or touch route reaches it.
- **Views per tool, exclusive only within one:** two tools' masks could show at once over one photo, and darktable's blend-mask refusal would need a rule of its own.
- **Modes as a state of their own, outside cursors:** a second "what a press does", beside the well, that could disagree with it.
- **darktable's Fit row for Rotate and Perspective,** its buttons fitting whatever lines are drawn: a fit away from the lines it fits, and a second way to choose a direction beside the cursor already chosen. Each structure cursor's Apply fits its own.
- **The photo's menu on a structure cursor's right-click,** with a Reset Lines item: two steps for darktable's one, while the cursor is plain to see, as for a picker's area ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)).
- **Lens correction's three fields stacked:** it departs from darktable's page with no gain, and Export's pixels line would stay a custom widget.
- **Warnings in a channel under the header,** as a pick's warning lines: the warning then sits away from the slider it is about, and a line of text in the panel, which only important warnings get.
- **A colour setting now:** a new setting kind and a colour chooser for two settings that a fixed checkerboard serves.

## Consequences

- **`apertrust-tools`:**
  - `Row::Line`, `LineStart` and `End` replace `Row::Pickers`, `Row::Buttons`, `Row::Action`, `Quad` and `Button`; Slider, Choice, Toggle and Setting gain `end`.
  - The checks carry over: each picker in one place, a label never beside a readout, a line's label id unique among the tool's groups, `tabs` refused as an action id.
  - `Row::Fields`, its `Field`s and `Separator`: a utility's number settings, and in a processing tool its own number controls (`FieldOf::Control`, built for Lens Correction's focal length, aperture and distance, each with a list of values for its lens) and values it works out (`FieldOf::Worked`, `ProcessingTool::worked` and `field`, built for Crop's Size); a utility's setting in a processing tool is refused (`DefinitionError::Fields`).
  - Later, in order: end items' availability; `Published` with `ProcessingDefinition::publishes`, `ProcessingTool::publish` and an action's `reads`; `ProcessingTool::warning`; `Compute` with `ProcessingTool::apply`; `View`; Adjust photo modes in `ProcessingDefinition::adjust`, their cursors in `ToolDefinition::cursors` and `CursorGroup::Geometry` ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)); a tab strip's end items; `Picker::once`, built with Colour Balance's Fit white point ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)), and Levels' Fit to photo with Levels' graph.
- **The engine:** the published facts given to an action; the compute command and the view command with its fact, each with its first tool, both built.
- **`apertrust-ui`:** a line row drawing a start and end items; the warning sign in a slider's quad place; the fields row and its folding; buttons at a tab strip's end.
- **The app:** one drawing path for end items; the generated actions and their kinds (decisions [0091](0091-context-menus-places-and-tools-items-as-actions.md) and [0098](0098-actions-and-shortcuts-after-darktable.md)) read from end items, each variant an action of its own.
- **AgX's page** ([tools/agx.md](../tools/agx.md)) gets its line back and its three actions and two warnings.
- **Departures from darktable** ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)):
  - one view across the edit, where darktable keeps one per module;
  - variants as actions of their own, as well as by their modifier;
  - no preference hiding AgX's warnings;
  - a fixed checkerboard for the mask view.

  Each tool's page lists those that touch it.
- **The documents:** [gui.md](../gui.md#line-rows-and-end-items) holds the rows and items, [tools/README.md](../tools/README.md) rule 10 the rule, [pickers.md](../pickers.md) a picker's place, [cursors.md](../cursors.md#photo-modes) the Adjust photo modes' cursors and the Geometry group, [settings.md](../settings.md) the colour kind planned, and [roadmap.md](../roadmap.md#line-rows-and-end-items) the steps.
