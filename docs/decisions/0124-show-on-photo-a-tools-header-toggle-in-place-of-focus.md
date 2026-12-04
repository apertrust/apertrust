# 0124. Show on photo: a tool's header toggle in place of focus

## Context

darktable draws a module's controls on the photo, and changes what its pipe shows, while the module has focus: rotate and perspective shows the photo uncropped with its crop area and lines (`commit_params`, `ashift.c:5609-5618`; `gui_post_expose`; `gui_focus`), crop shows its frame, masks their shapes. Focus also turns a module's picker off as it moves to another module (`imageop.c:2393-2416`).

Apertrust has no focused tool ([0098](0098-actions-and-shortcuts-after-darktable.md), deviation 23): every action on the photo is a cursor of its own ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md), [0107](0107-packed-lines-one-line-row-with-end-items.md)). So what decides that a tool's controls are drawn on the photo, and that the viewport shows what darktable shows while the module is focused?

## Decision

**A tool with controls on the photo has a Show on photo toggle in its header,** in place of darktable's focus (built but for the frame's map and the picker rule; rotate and perspective's sub-issue 14, #523).

- **Declared:** `ToolDefinition::on_photo: bool`, false by default; Rotate and perspective the first, Crop and the masks as they come. The app draws the toggle from the definition, as every header part is drawn ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)); its place, look and key are the interface design's (sub-issue 2, #511, on the wireframe). Pickers keep their own button.
- **One tool's on at a time:** turning one on turns any other's off, its controls leaving the photo and its view with them.
- **View state:** per tool, the app's for the run, off at every start, kept across photos and tabs; never in the edit, the history or `settings.toml`.
- **An action:** `tool-<tool>-show-on-photo`, a toggle in the registry generated for each tool that declares it ([0098](0098-actions-and-shortcuts-after-darktable.md)), and "Show on Photo" checked in the tool's ⋯.
- **The session:** `Command::OnPhoto { tool: Option<ToolId> }`, the one tool shown or none, which the app sends as it changes and the session keeps across photos, as it keeps the scopes asked for. The session sets it as `ImageContext::on_photo`, the shown tool's operations, in the viewport's plans alone, never in an export, a thumbnail, a still or the golden harness; a change re-plans the viewport where one of those operations is in the photo's edit. Rotate and perspective's setup and geometry take the margins as full while it names the operation, so the Viewer shows the photo uncropped and an export always crops ([0016](0016-geometry-for-operations-that-move-pixels.md)).
- **The frame's map** (planned): each frame carries the input-to-frame map of the tool shown while the chain after it is affine ([0016](0016-geometry-for-operations-that-move-pixels.md), Points).
- **Pickers** (planned): a picker also turns off when another tool's Show on photo turns on, beside another tool's control changing and its own tool's section collapsing, in place of darktable's "when another module takes focus", darktable's other turn-offs kept ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)).
- **Cursors:** a Geometry cursor decides what a press on the photo does; Show on photo decides whether the tool's controls are drawn. Whether choosing a Geometry cursor turns its tool's Show on photo on, and whether turning it off chooses Select, is open ([cursors.md](../cursors.md#open-questions)).

## Options considered

- **A focused tool, as darktable's:** the last tool touched would change what the photo shows and which picker stays on, a state nobody sees, which every client would have to mirror; decision 98 leaves it out.
- **The controls on the photo while the tool's section is open:** several sections open at once would draw over one another, and opening a section to read a value would uncrop the photo.
- **The controls on the photo while one of the tool's cursors is chosen:** the crop area and the uncropped view would vanish on Esc or on choosing Pan, and Rotate and perspective's sliders, which need the uncropped view to judge, have no cursor.
- **Several tools' on at once:** two tools' marks and views would compete over one photo, and the uncropped views of two geometries would need a rule of their own.

## Consequences

- `apertrust-tools`: `ToolDefinition::on_photo` and its check; `apertrust-plugin`: `ImageContext::on_photo`; the engine: `Command::OnPhoto` and the viewport's plans; the app: the header's toggle, its state, its action and ⋯ item, and the picker rule (#523).
- `docs/gui.md` (the header), `docs/session-protocol.md`, `docs/engine.md` (Geometry), `docs/pickers.md` and `docs/cursors.md` describe it as it is built.
