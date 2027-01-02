# 0124. Photo modes: pick, adjust and mask, one on at a time

## Context

darktable draws a module's controls on the photo, and changes what its pipe shows, while the module has focus: rotate and perspective shows the photo uncropped with its crop area and lines (`commit_params`, `ashift.c:5609-5618`; `gui_post_expose`; `gui_focus`), crop shows its frame, masks their shapes. Focus also turns a module's picker off as it moves to another module (`imageop.c:2393-2416`).

Apertrust has no focused tool ([0098](0098-actions-and-shortcuts-after-darktable.md), deviation 23): every action on the photo is a cursor of its own, a picker's or a mode's, its button on the tool's row a second door to it ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md), [0107](0107-packed-lines-one-line-row-with-end-items.md)). Pickers are built through the session, one on at a time ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)); Rotate and Perspective's Freehand rotation needs its tool's controls on the photo and the viewport uncropped; the structure cursors need the photo uncorrected; Crop needs its frame on the photo and the photo uncropped; the layers' masks come later ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)). What one mechanism gives each of them its turning on and off, its view, its gestures and its drawing, declared as data, so that no tool or layer needs code of its own in the app or the engine?

## Decision

**A photo mode is a way of working on the photo,** one of three kinds, declared as data by its owner. The session holds the one on, as view state that is never in the edit. One command family turns it on and off.

| Kind | What it does | Its owner declares it in | Examples |
| --- | --- | --- | --- |
| **Pick** | Measures the photo; a tool's pick writes its controls from the reading, the Colour picker shows it | `ProcessingDefinition::pickers` (built, [0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)) | Every picker, the Colour picker's own among them |
| **Adjust** | Puts its tool's controls on the photo, takes gestures that write them, and may change what the viewport shows; one that reads measures its tool's readout at its places, the pointer's and one fixed, and writes nothing from the reading alone ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)) | `ProcessingDefinition::adjust` | Freehand rotation (#524); Crop's frame (#816); Vertical, Horizontal and Rectangle (#526); the Tone Equalizer's Adjust on the photo, which reads (#1474) |
| **Mask** | Draws a layer's mask, each stroke or shape a part of it | The layers' mask shapes (planned, Phase 4) | Brush, Linear gradient, Radial gradient, AI object, Path |

The interface keeps "picker" for the Pick kind: the picker button, a picker cursor, the Colour picker. "Photo mode" is the general term in code and documents.

### The session

- **The command:** `Command::PhotoMode(PhotoModeCommand)`, and `PhotoModeRef` naming one:
  - `Tool { tool, mode }`, a picker or an Adjust photo mode the tool declares, by the tool's id and the mode's;
  - `ColourPicker`, the Colour picker's own picker;
  - `Mask { layer, shape }`, planned with layers.

  `On { mode, .. }` turns one on, the one on before it off, whatever their kinds. `Off` turns the one on off. The Pick kind's other commands, `Point`, `Area`, `Switch`, `Reset`, `Settings`, `Channel` and `Once`, are the pickers' as built ([pickers.md](../pickers.md#commands)). `On`'s `area`, `settings` and `channel` are the Pick kind's. An Adjust photo mode's `On` with any of them, or a `Once` naming one, is refused (`NotPick`). So are `Area` while any Adjust photo mode is on and `Point` while one that reads nothing is. One that reads takes `Point` as its fixed place, and `Pointer { at }` as the pointer's ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)). `Gesture { gesture, done }` carries the Adjust and Mask kinds' gestures. Built: the picker commands under these names, `On`, `Off` and `Gesture` for an Adjust photo mode, and `Pointer` and `Point` for one that reads. No tool has a command of its own for its view.
- **The fact:** `Event::PhotoMode { through, on: Option<PhotoModeOn> }`, `PhotoModeOn { mode, kind, marks }`, sent as a photo mode turns on or off and as its marks change. `Event::Picker` stays the Pick kind's readings. A client follows `PhotoMode` for what is on, the well among them ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)).
- **When it ends, by kind,** in the session: every kind with `Off` and another `On`. **Pick** also as another photo opens and as its tool changes by anything but its own picks, as built ([pickers.md](../pickers.md#turning-off)). **Adjust** with nothing else: it stays on across photos, zooms, tabs, its own tool's edits and with no photo open, as darktable gives focus back to its module on the next image (`darkroom.c:1384`). Its own tool turning off, a reset and Undo leave it on in the session; the app ends it on its own tool's reset (below). **Mask** (planned) also as another photo opens or its layer is removed, a layer being one photo's. None is saved: no photo mode at every start.
- **What the viewport shows** is declared, never coded per tool: an Adjust photo mode names its `operation` and, optionally, a `view`, a word that operation's manifest lists in `Manifest::photo_mode_views`. While it is on, the session gives the live frame's plans alone `ImageContext::photo_mode`, the operation and the view, never an export's, a thumbnail's, a still's or the golden harness's, and the operation decides what the view means. Freehand rotation is `{ id: "freehand_rotation", operation: "ashift", view: Some("uncropped") }`, and ashift's geometry takes its margins full under `uncropped`, so the Viewer shows the photo uncropped while an export crops ([0016](0016-geometry-for-operations-that-move-pixels.md)); built. Vertical, Horizontal and Rectangle are to declare `uncorrected`, which ashift is to read as its identity (#526); Crop's frame declares `uncropped` on crop, whose geometry is then none, so the live frame plans the photo whole; built. A change of the view re-plans the viewport where its operation is in the shown edit.
- **Gestures:** `Gesture { gesture: PhotoGesture, done }`, its points 0 to 1 across the photo as the viewport shows it with the photo mode on (uncropped while Freehand rotation is), at every zoom. The session maps them back through the geometries to the photo mode's operation, its output and its input, and calls the tool's pure `ProcessingTool::gesture`, which returns the controls to write. A drag's steps are one change, and its `done` completes it. It is one history step of source You, as a slider's drag is. It merges with the change before it by the same rule as any control's change, by the controls it writes ([0078](0078-undo-redo-and-the-edits-history.md)). `PhotoGesture` grows with its first user:
  - `Drag { from, to, secondary }` with Freehand rotation, and with Crop's frame the keys held at its press, `keys`, and a frame's grab zone, `border`;
  - `Scroll { at, steps, size }` with the Tone Equalizer, worked by the tool from the reading at its place. Each one is a completed change whose target is the photo mode, so a run of them merges into one step ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md));
  - `Stroke`, `Shape` and `Points` with masks.

  It is refused with no photo mode on that takes it, and, as a picker's commands are, before the photo is live, on a photo open for viewing only and while `Hide` hides a tool.
- **Drawing:** the tool's pure `ProcessingTool::marks` gives its controls on the photo as marks, lines and outlines in its operation's output. For a mode that reads, it also gives what it read at its places: a mark at the pointer and one at a fixed point with the tones it shows ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)). Each mark has a style from a closed list and whether a press on it grabs it. The session maps them forward through the geometries after it and sends them in the fact. The app draws every photo mode's marks with one overlay ([gui.md](../gui.md#on-photo-overlays)), the move pointer over a mark that grabs, and runs no tool code. A picker's area stays the app's to draw from its region, as built.
- **Access** ([0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)): `On`, `Off`, `Gesture` and the Pick kind's moves are `Access::Person`, whatever the kind, since the photo mode on is the person's view of the photo, shared with no agent; built for `On`, `Off` and `Gesture`. An agent's one photo-mode command is `Once`, refused as `PhotoModeInUse` while the person's photo mode is on, whatever its kind (planned); an agent straightens a photo by writing Rotation in a `Step`, as any control.

### The app

- **Two doors, one state, for every kind:**
  - a photo mode's button on its tool's row, `End::Picker` for a picker and `End::Mode` for an Adjust photo mode ([0107](0107-packed-lines-one-line-row-with-end-items.md));
  - its cursor in the well, `ToolCursor { cursor, mode }` naming either kind. It is in the Pick group for Pick and in Crop or Geometry for Adjust. An Adjust photo mode that reads the photo under the pointer is in Pick beside the pickers ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)).

  Each sends `On`, or `Off` pressed again. A photo mode's cursor is chosen exactly while the fact shows it on, and the button lit. A photo mode with no cursor, an advanced one, leaves the well on the cursor the person chose, or Select where that was the cursor of the photo mode just ended.
- **Esc ends the photo mode on** wherever the focus is. A field being typed in or an open list keeps the first Esc, and the well shows Select. During an Adjust photo mode's drag, Esc gives up the drag instead, and the mode stays on. **Another cursor chosen,** in the well or by a button, ends it. A held only pans, as the held action `pan`, and gives the photo back on release.
- **The client's own turn-offs, by kind:**
  - a Pick photo mode also ends as another tool's control changes or its own tool's section collapses, Apertrust's stand-in for darktable's focus ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md));
  - an Adjust one also ends as the app sends a write of another tool or of the whole edit, because the person has started on something else, as with darktable's module losing focus. A write of another tool is a control, several, a reset, a preset or its rocker, from the Tools panel, a key or a menu. A write of the whole edit is its reset, a style applied or cleared, or a copied edit applied.

  Its own tool's reset, its ↺, ends an Adjust one too: a reset starts the tool over, and leaves nothing of it to adjust. Its own tool's controls, a control's reset among them, the history's moves and its section collapsing leave it on.
- **A press on the photo** goes to the photo mode on: a picker's as built ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)); an Adjust or Mask photo mode's as the gestures its declaration takes, sent as `Gesture`. A secondary press is the photo mode's own while it takes one, the photo's menu not opening ([0091](0091-context-menus-places-and-tools-items-as-actions.md)).
- **An Adjust photo mode of a tool that is off** can be on. Its first gesture writes a control and turns the tool on ([0032](0032-tools-off-until-first-touched.md)). One that reads turns its tool on as it is turned on, as a picker's `On` does, on a live photo that takes a pick. So it is on with its tool off where it was turned on with no such photo, or the tool was turned off after ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)). Until then its marks are what the tool gives for its values while off:
  - Freehand rotation: none;
  - Crop's frame: its defaults', a DNG's default user crop or else the whole photo, or for a new crop the frame at the last aspect chosen. A drag outside it sends nothing, and a right-click resets it from anywhere.

### Freehand rotation

The first Adjust photo mode is Rotate and Perspective's, at the end of its Rotation row. Each gesture is one change. Its release is one history step of source You, merging with the change before it as any control's change does. The margins follow ([Rotate and Perspective](../tools/rotate-and-perspective.md#freehand-rotation)):

- **a drag inside the crop area moves it,** darktable's `crop_adjust`, in Original format alone, where darktable moves it (`ashift.c:4833`);
- **a drag elsewhere rotates the photo about its centre,** over the photo or the Viewer around it, a manual adjustment of Rotation, live; in Largest area and Off, where the crop area cannot move, a drag anywhere rotates;
- **a right-drag draws a line,** Control-drag on the Mac, a long press then a drag on touch, and on release sets Rotation so that the line is level or upright, darktable's right-drag (`_calculate_straightening`).

## Options considered

- **Two commands, `Command::Picker` and a `Command::OnPhoto { tool }`,** the app keeping them one on at a time. That gives two rules for one thing and two facts to follow, and every client, scripts and the MCP among them, would re-make the rule. The structure cursors' uncorrected view also needed more than a tool's name.
- **`Command::Picker` extended under its own names,** a mode a picker that measures nothing. It needs no rename, but `PickerRef::Tool { picker: "freehand_rotation" }`, `UnknownPicker` for a brush and a `Picker` fact that is on with nothing to read mislead every reader once Adjust and Mask are in.
- **A wrapper, `Command::PhotoMode` with `On` and `Off`, beside `Command::Picker` for the rest:** two doors in the protocol to turning a picker on.
- **One declaration list, `photo_modes`, each entry of a kind:** every built picker declaration rewritten for no change of behaviour. Each kind keeps its own list, with its own fields, read together through `ProcessingDefinition::photo_modes()`, the ids unique across them.
- **The operation told which tool's or which mode is on:** an operation would know its tools' mode ids. A view word its manifest lists keeps the operation's meaning its own, and Freehand rotation and Crop's frame share `uncropped`.
- **The app applying gestures,** calling the tool and sending `SetControl`: tool code in every client, and a script's drag not the app's. The session applies them, as it applies picks.
- **The app drawing with an input-to-frame map** carried by each frame while the chain after is affine: lens correction after ashift is not affine, and the app would run tool code. The session maps the marks exactly.
- **The picker's `Point` and `Area` folded into `Gesture`:** a picker's place is state the session keeps and measures, not a write onto values; the built picker API stays.
- **A toggle in the tool's header, a focused tool, or the controls drawn while the section is open:** a second state beside the cursor; a state nobody sees; several sections drawing over one another.
- **A mask view of [0107](0107-packed-lines-one-line-row-with-end-items.md) (rule 6) as a fourth kind:** a view takes no press on the photo, so it stays view state of its own, decided with its first tool.

## Consequences

- **Renamed, one mechanical commit before #523's engine work:**
  - `Command::Picker` to `Command::PhotoMode`;
  - `PickerCommand` to `PhotoModeCommand`;
  - `PickerRef` to `PhotoModeRef` with `Tool { tool, mode }`;
  - `On`'s and `Once`'s `picker` to `mode`;
  - `PickerReading::picker` to `mode`;
  - `UnknownPicker` to `UnknownPhotoMode`;
  - the app's `Change::Picker` to `Change::PhotoMode` and `ToolCursor::picker` to `mode`.

  `Event::Picker`, `PickerReading`, `NoPicker`, `OneKind`, `NotReady`, `PickKeys`, `End::Picker`, `End::Mode` and the engine's `picker` module keep their names, the Pick kind's or the button's.
- **Built with #523:**
  - `ProcessingDefinition::adjust` (`AdjustDef { id, operation, view }`) and `photo_modes()`, Freehand rotation's declaration, `Manifest::photo_mode_views` and `ImageContext::photo_mode`;
  - the session's one photo mode on across kinds in `session/photo_mode.rs`, `On` and `Off` for an Adjust photo mode kept across photos, `NotPick`, and the `PhotoMode` fact with no marks;
  - in the app, the well and the buttons following the `PhotoMode` fact for every kind, `CursorGroup::Geometry`, `End::Mode` and Freehand rotation's cursor sending `On` and `Off`, and Esc and another cursor ending any kind.
- **Built with #524:**
  - `Gesture` and `PhotoGesture::Drag`, `NoGesture`, `AdjustDef::gestures` and `secondary`, `ProcessingTool::gesture` and `marks`, the marks in the fact;
  - Freehand rotation's three gestures and its marks, in `apertrust-tools`;
  - in the app, a press on the photo or the Viewer around it sent as the gestures while an Adjust photo mode is on;
  - in the app, its right press opening no menu and a line under 25 points let go as a drag of no length;
  - in the app, the marks drawn with the on-photo overlay, the move pointer over one that grabs.
- **Built with #816,** Crop's frame:
  - the keys held at a drag's press (`Keys`);
  - the `Frame` mark style with its handles;
  - its grab zones in one place, `frame_grab`, which the app's pointer and the tool's drag read;
  - a mark's label, words in an outline's centre (`Mark::label`);
  - guides inside a frame (`AdjustDef::guides`);
  - Crop's photo mode: its `uncropped` view, its cursor on C and its button, its gestures, darktable's `mouse_moved` and right-click reset, its marks and its History summary (`ProcessingTool::summary`);
  - in the app, choosing it revealing Crop, Enter and a double-click inside the frame ending it, Esc giving an Adjust photo mode's drag up (`CancelGesture`), the frame's node and its arrows, and its live region.
- **Planned:** with #526 the structure cursors' `uncorrected` view and where their lines are kept; with layers the Mask kind.
- `docs/pickers.md`, `docs/cursors.md`, `docs/session-protocol.md`, `docs/events.md`, `docs/engine.md` (Geometry), `docs/plugins.md`, `docs/gui.md`, `docs/layers.md`, `docs/crates.md` and the tool's page describe it.
