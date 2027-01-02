# Cursors

## In short

A cursor decides what a press on the photo does. One cursor is chosen at a time, in the well on the Toolbar. Select, the default, pans a zoomed photo by a drag and selects and moves marks on the photo. A picker cursor turns a tool's main picker on, the same picker as the tool's own button. Crop's frame and Freehand rotation, built, set the photo's geometry, and Orientation's four turns, built, turn the photo at each click. Later cursors draw its structure, paint a layer's mask, heal spots, mark the photo and copy one photo's edit onto others. The well gives one place to choose what a press does, whoever owns the cursor. [Decision 104](decisions/0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) records the design and the options considered. Pickers themselves are in [pickers.md](pickers.md), the Toolbar in [gui.md](gui.md#the-toolbar), layers and masks in [layers.md](layers.md).

### The rules a change keeps

- **One cursor is chosen at a time,** across every group, and it is never saved: Select at every start. Each group's active cursor, the one its face shows, is kept for the run ([A cursor](#a-cursor)).
- **A cursor is never the only way to a feature.** Its work is also reachable where the feature lives: a tool's picker button, the Layers section's mask and retouch buttons, Edit's Copy edit and Apply edit ([What it serves](#what-it-serves)).
- **The engine never hears of cursors.** A cursor turns a finished gesture into commands its owner already sends, and a picker cursor sends its picker's own `PhotoModeCommand::On` and `Off`.
- **A photo mode's cursor and its button are two doors to one state.** The cursor is chosen, and the button lit, exactly while `Event::PhotoMode` shows the photo mode on. One photo mode is on at a time ([Photo modes](#photo-modes)).
- **A picker cursor whose picker cannot turn on is never chosen.** Its face and list item are drawn disabled, with the reason in the tooltip. Another cursor that cannot act stays chosen and does nothing on a press.
- **A tool declares its cursors as data,** in `ToolDefinition::cursors`, and runs no code of its own for them. `ProcessingDefinition::check` refuses a wrong declaration ([The API](#the-api)).
- **A gesture is the chosen cursor's only where it declares it.** A click moves at most 6 points from the press, however long it is held. A picker cursor declares no gestures: its picker's kinds decide ([On the photo](#on-the-photo)).
- **A cursor's own right-click is the cursor's.** Crop's frame reset, Freehand rotation's line and a structure cursor's reset leave the photo's menu closed. Every other tool takes no right-click.
- **Esc chooses Select** where no focused widget keeps it. While a photo mode is on, Esc turns it off wherever the focus is. A held pans a zoomed photo under every cursor and is no cursor's key ([Keys](#keys)).
- **Every cursor is reachable without the pointer,** by its key, the well and its tool's own button. Changes of cursor and a picker's turning on and off are said politely to screen readers ([Keyboard and screen readers](#keyboard-and-screen-readers)).
- **The well never folds.** The actions fold before it, and the window's minimum width grows where the parts no longer fit ([The well](#the-well)).

### The parts and their names

| Name | What it is |
| --- | --- |
| The well | The Toolbar item `cursors`: one face and one chevron for each group ([The well](#the-well)) |
| Cursor | One way a press on the photo acts, declared as a `CursorDef` ([The API](#the-api)) |
| Group | A button of the well: Select, Pick, Colour picker, Crop, Geometry, Mask, Retouch, Annotate, Copy and apply ([The groups](#the-groups)) |
| Owner | What declares cursors: the app, a tool, the Colour picker, later layers, retouch and annotations ([What it serves](#what-it-serves)) |
| Photo mode | A way of working on the photo that a press goes to: Pick (a picker), Adjust (a tool's controls on the photo) or Mask ([Photo modes](#photo-modes)) |
| Gesture | A click, area, shape, stroke or set of points, in the photo's coordinates ([On the photo](#on-the-photo)) |
| Group settings | Toggles and choices a group's cursors share, in `settings.toml` under `[cursors.<group>]` ([Group settings](#group-settings)) |

The groups, in the well's order:

| Group | Cursors | State |
| --- | --- | --- |
| Select | Select | Built; marks to select come with stored samples (79.14) and masks |
| Pick | Each tool's main pickers: White Balance, Exposure, Exposure · Reference, Colour Calibration, Colour Balance's four hues, the Tone Equalizer's Adjust on the photo | Built; each other tool's with its pick in the app |
| Colour picker | Colour picker | Planned, with the Colour picker tool (79.16) |
| Crop | Crop | Built |
| Geometry | Freehand rotation, Straighten, Vertical, Horizontal, Rectangle | Freehand rotation built; Straighten, the automatic straightening, drawn disabled until it is built; the structure cursors planned |
| Mask, Retouch | Brush, gradients, AI object, Path; Heal, Clone | Planned, Phase 4 |
| Annotate | Pen, Arrow, Text | Planned, its own decision |
| Copy and apply | Copy and apply | Planned, Phase 3 |

### How a press becomes a command

1. A cursor is chosen by its face, its key, its group's list or, for a photo mode's cursor, its button.
2. For a photo mode's cursor, the app sends the photo mode's `On` (`App::follow_chosen_cursor`). The session holds the photo mode that is on, and the app shows the cursor chosen only when the `PhotoMode` fact says so.
3. A press on the photo goes to the chosen cursor's owner. A picker takes it as its kinds decide. An Adjust photo mode sends a `PhotoModeCommand::Gesture`, and its tool turns the gesture into control writes. An action cursor's click runs its tool's action. Select's drag pans.
4. A drag's steps are one change and its release one history step, as any control's change is.
5. The photo mode ends, and the well returns to Select or to the cursor the person chose, for the reasons listed under [A cursor](#a-cursor) and [Photo modes](#photo-modes).

### Where the code is

- **`apertrust-tools`:** `CursorDef`, `CursorGroup`, `CursorGroupDef`, `Gesture`, `Surface`, `ToolCursor` and their checks in `definition/cursor.rs` and its `tests.rs`; each tool's cursors in its own file; `Region::pressed` in `pick`; the Adjust photo modes' types in `photo_modes`.
- **`apertrust-engine`:** `PhotoModeCommand::Once` in the `picker` module and `session/pickers.rs`.
- **`apertrust-ui`:** the well in `components/cursor_well.rs`, its place on the Toolbar in `Toolbar::cursors`, the pointers in `pointer`, the overlay's badge and label in `overlay`.
- **The app (`crates/app`):** `cursors.rs`, with `CursorOwner`, the registry and the mode; `app/cursors.rs`; `photo_modes/` for Adjust photo modes; `pickers.rs`; `pointers.rs`; the cursor actions in `actions::registry::cursor_actions`.
- **`data/settings.schema.toml`:** the `[cursors.<group>]` settings.

No crate was added for cursors ([Where the code lives](#where-the-code-lives)).

### What is built and planned

- **Built:**
  - the one-shot pick and `Region::pressed`;
  - the declarations and their checks;
  - the well in the design system;
  - the app's Select and picker cursors with their keys and pointers;
  - the well showing the picker that is on, and the picker cursors as the second door to their pickers;
  - the label on a picker's area and the pointer's badge;
  - the Adjust photo modes Freehand rotation, Crop's frame and the Tone Equalizer's Adjust on the photo ([Status](#status));
  - Orientation's four turns as action cursors of Geometry.
- **Planned** ([The plan](#the-plan)):
  - the Colour picker's group (104.8);
  - the structure cursors, with Rotate and Perspective's 0.2 follow-up;
  - Copy and apply in Phase 3, and a key's tap and hold with decision 98's dispatcher;
  - the Mask and Retouch cursors with layers in Phase 4;
  - Annotate, later, with its own decision.
- **Open:** the scroll over the photo with a mask or retouch cursor, a mask cursor with no layer, Loupe's home, a structure cursor's reset without a right-click, what Select selects, and Retouch's photo modes ([Open questions](#open-questions)).

### Checking a change

- `cargo test -p apertrust-tools` holds the declarations' checks, each cursor's words and the built-in cursors.
- `cargo test -p apertrust-ui` holds the well's states, keys, AccessKit tree and snapshots, and the Toolbar's fold widths (`the_toolbar_folds_where_gui_md_says`).
- `cargo test -p apertrust cursor` runs the app's cursor tests through the benches. The panning, Freehand rotation and pointer tests are in `crates/app/src/tests/` ([Tests](#tests)).
- The tools' tests hold that every cursor has its words in en-GB, an icon `apertrust-ui` has and a key no other cursor has.

## Details

### Status

[Decision 104](decisions/0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) records the design, with the options considered.

**Built:**

- **104.1:** the one-shot pick, `PhotoModeCommand::Once`, and `Region::pressed` (79.17 of [pickers.md](pickers.md#a-one-shot-pick)).
- **104.2:** the declarations in `apertrust-tools` and their checks, with White Balance's and Exposure's picker cursors and their words ([The API](#the-api)). Colour Calibration's and Colour Balance's four hue pickers' cursors came with their picks (79.9, 79.10).
- **104.3:** the well in the design system, `CursorWell`, in the gallery ([The well](#the-well)).
- **104.4:** the app: Select and Pick with White Balance and Exposure, and Colour Calibration with 79.9, on the Toolbar's well, their keys and the pointers on the photo.
- **104.5:** the well showing the picker that is on, whichever door turned it on. Every turn-off chooses Select or the cursor the person chose, in the same frame. Esc works wherever the focus is, A is held over a picker, the crosshair shows, and on and off are said with the reason.
- **104.6:** the picker cursors as the second door to their tools' pickers, each sending its picker's `On` and `Off`, with Exposure's `reference` cursor.
- **104.7:** the label on a picker's area naming its tool, and the pointer's badge.
- **Orientation's turns** (decision 161): four action cursors in Geometry, each click on the photo running its action as its button does, the pointer its own icon ([The groups](#the-groups)).

**Planned** ([The plan](#the-plan)):

- the Colour picker's group with its section (104.8);
- Copy and apply in Phase 3;
- the Mask and Retouch cursors with layers in Phase 4;
- Annotate later with its own decision.

Select has no marks to select or move until stored samples (79.14) and masks. Its click does nothing on empty photo, and its drag pans a zoomed photo.

### What it serves

| Owner | Its cursors | What a gesture becomes |
| --- | --- | --- |
| The app | Select, Copy and apply | A mark selected or moved, or the view's pan; Copy edit and Apply edit on the photo clicked |
| A processing tool | A picker cursor for each of its main pickers, once its pick is built in the app, and none for its advanced ones, as it declares in `ToolDefinition::cursors`: White Balance's `spot`, Exposure's `exposure` and `reference`, Colour Calibration's `light`, Colour Balance's `global_hue`, `shadows_hue`, `highlights_hue` and `mid_tones_hue`, not its two fulcrums' | None of its own: choosing it sends its picker's `PhotoModeCommand::On`, and a press on the photo is that picker's ([pickers.md](pickers.md#on-the-photo)) |
| The Colour picker | Colour picker, a group of its own | None of its own: choosing it sends `PhotoModeCommand::On` for the Colour picker's own picker, `PhotoModeRef::ColourPicker`, and a press on the photo is that picker's |
| Layers and masks (decision 34) | Brush, Linear gradient, Radial gradient, AI object, Path | The chosen layer's mask parts, one step a stroke or shape |
| Retouch layers | Heal, Clone | Spots on a retouch layer |
| Annotations | Pen, Arrow, Text | A note on the photo, its own decision |
| A third-party plugin (later) | As a tool's | Its own commands, through the plugin API |

**Cursors are an additional speed-up, never the single way to a feature.** Every cursor's work is also reachable where the feature lives: a tool's picker button, the Layers section's mask and retouch buttons, Edit's Copy edit and Apply edit. The engine never hears of cursors: a cursor turns a finished gesture into commands its owner already sends, and a picker cursor sends its picker's own.

### A cursor

- **One chosen at a time,** across every group. It decides what a press does over the photo in the Viewer and, for a cursor that acts on photos, over the Browser's thumbnails; elsewhere the pointer works as ever.
- **It stays chosen** across photos, zooms, tabs and edits until another is chosen. It is chosen by its face, its key, its group's list or, for a photo mode's cursor, its button. A photo mode's cursor follows its photo mode instead: a picker's ends as another photo opens, and an Adjust photo mode's stays on ([Photo modes](#photo-modes)).
- **A picker cursor is chosen exactly while its picker is on,** one picker with two doors.
  - Choosing it, by its face, its list item or its key, sends the same `PhotoModeCommand::On` as pressing the tool's picker button. That applies at once from the area the picker holds: its last this session, kept across photos, or darktable's default.
  - The area with its handles appears, and the tool follows it live as it moves or is drawn anew. Pressing the button chooses the cursor too.
  - The picker turns off for any of darktable's reasons ([pickers.md](pickers.md#turning-off)):
    - another picker turned on;
    - a change to its tool other than its own picks, unless the picker is darktable's keep-active;
    - Undo, Redo or a move through history that changes its tool;
    - its tool turning off;
    - another tool's control changing;
    - its own tool's section collapsed in the Tools panel;
    - another photo or the photo closing;
    - the button or the face pressed again;
    - Esc;
    - Select or another cursor chosen, in the well or by an Adjust photo mode's button (Freehand rotation's, say).
  - Holding A only pans: the picker stays on and its cursor's face stays lit throughout.
  - When it turns off, the well shows, in the same frame, the cursor of the picker now on where another picker turned on and has one, else the cursor the person chose, else Select. The area, its label and the badge go.
  - Screen readers hear the reason where the person did not ask ([Keyboard and screen readers](#keyboard-and-screen-readers)).
- **No series with one cursor:** another photo ends the picker, as darktable's. Its area is kept. Move to the next photo with Space or →, from anywhere but the picker's focused area, whose keys move it. Then choose the same picker again, by its key (as White Balance's K) or its face in the well. It picks the same place on that photo, at once.
- **Choosing a picker cursor leaves the Tools panel as it is:** its tool's section is not scrolled to or opened. The label on the area and the pointer's badge say whose picker it is ([pickers.md](pickers.md#on-the-photo)).
- **Select at every start.** The chosen cursor is never saved; each group's active cursor, the one its face shows, is kept for the run, the group's first at start.
- **A picker cursor whose picker cannot turn on** is never chosen. The cases are the photo not yet live or open for viewing only, a tool hidden from the view (`Hide`, for H's planned peek) and Exposure's picker toward a reference with none set. Its face and its list item are drawn disabled, their tooltips saying why, as its picker button is.
- **Another cursor that cannot act** stays chosen. A press then does nothing of the cursor's, and a drag pans as Select's does. The pointer over the photo is its own with the cannot badge once that art exists, the not-allowed one until then (decision 130). The cursor's tooltip says why.

### The groups

In the well's order. Each group is one button of the well, even a group of one cursor.

| Group | Cursor | Its tooltip, after its name and key | Gestures | Where | When |
| --- | --- | --- | --- | --- | --- |
| Select | Select | "Click a mark to select it, drag to move it; drag elsewhere to pan a zoomed photo" | Click, drag | Viewer | Phase 2; marks to select come with stored samples (79.14) and masks |
| Pick | White Balance | "Click something that should be white or grey, or drag over an area of it." | Its picker's ([pickers.md](pickers.md#on-the-photo)) | Viewer | Phase 2 |
| Pick | Exposure | Its picker's own words, which follow Picker target ([Actions and words](#actions-and-words)) | Its picker's | Viewer | Phase 2 |
| Pick | Exposure · Reference | "Click an area to keep as the reference, or drag one" | Its picker's | Viewer | Phase 2 |
| Pick | Colour Calibration · Light from an area | "Click an area, or drag one" | Its picker's | Viewer | Phase 2, with its pick (79.9) |
| Pick | Colour Balance · Global hue, Shadows hue, Mid-tones hue and Highlights hue, an icon for each | "Click, or drag over an area, to set the tint from it." | Its picker's | Viewer | Phase 2, with its pick (79.10) |
| Pick | Each other tool's main pickers, AgX's and the rest | Its picker's own words | Its picker's | Viewer | With its tool's pick in the app |
| Pick | Tone Equalizer (its Adjust on the photo) | "Point at a tone to see it on the graph; scroll to raise or lower the tones under the pointer. Click to fix a tone, then ↑ ↓ raise or lower it. Esc ends it." | Its fixed place: a click a point, a drag nothing; the scroll | Viewer | Built (decision 139) |
| Colour picker | Colour picker | "Shows the colour of the point or area it holds; click for a point, drag for an area" | Its picker's | Viewer | With the Colour picker (79.16) |
| Crop | Crop | "Drag a corner or edge to resize; Shift resizes about the centre, keeping the proportions. Drag inside to move; Shift moves only vertically, Cmd only horizontally. Right-click resets the frame to the largest the aspect allows.", Ctrl in place of Cmd off the Mac | A drag: on a corner or an edge resizing the frame, inside it moving it; a right-click resetting it | Viewer | Built ([Photo modes](#photo-modes)) |
| Geometry | Freehand rotation | "Drag to turn the photo. Right-drag along a line that should be level or upright to set the angle. In Original format, dragging inside the crop area moves the crop." | A drag: inside the crop area in Original format moving it, elsewhere rotating; a right-drag a Shape, the line Rotation levels | Viewer | Built ([Photo modes](#photo-modes)) |
| Geometry | Straighten | "Straightens the photo automatically." | Nothing yet: it comes in a later version, so its cursor is drawn disabled | Viewer | Planned, after 0.1; drawn disabled |
| Geometry | Vertical | "Drag the ends of both lines onto edges that should be upright." | Its two lines' ends and middles dragged; Apply; a right-click resets its lines | Viewer | Rotate and Perspective's 0.2 follow-up |
| Geometry | Horizontal | "Drag the ends of both lines onto edges that should be level." | As Vertical's | Viewer | Rotate and Perspective's 0.2 follow-up |
| Geometry | Rectangle | "Drag each corner onto a corner of a rectangle in the photo, such as a facade's." | Its four corners and edges dragged; Apply; a right-click resets them | Viewer | Rotate and Perspective's 0.2 follow-up |
| Mask | Brush | "Paint the layer's mask; Alt subtracts" | Stroke | Viewer | Phase 4 |
| Mask | Linear gradient | "Drag from full strength to none" | Shape | Viewer | Phase 4 |
| Mask | Radial gradient | "Drag from the centre" | Shape | Viewer | Phase 4 |
| Mask | AI object | "Click an object to select it" | Click | Viewer | Phase 4 |
| Mask | Path | "Click to add points, drag for curves" | Points | Viewer | Phase 4 |
| Retouch | Heal | "Paint over a spot" | Stroke | Viewer | Phase 4 |
| Retouch | Clone | "Alt-click the source, then paint" | Stroke | Viewer | Phase 4 |
| Annotate | Pen, Arrow, Text | A note drawn, an arrow dragged, a note typed | Stroke, shape, click | Viewer | Later, its own decision |
| Copy and apply | Copy and apply | "Click a photo to apply the copied edit; Alt-click copies" | Click | Viewer and Browser | Phase 3, with Copy Parts |

- **The tooltips' words** say what a click and a drag do, by the picker's kinds ([decision 105](decisions/0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)). An area picker's say a click or a drag of an area; the Colour picker's say a click for a point and a drag for an area.
- **A group no owner fills is not drawn,** nor a cursor not yet built: Phase 2's well holds Select, Pick, Crop and Geometry, and Colour picker with its section (79.16).
- **Select:** a click on a mark selects it, and a drag that starts on one moves it. A click on empty photo does nothing. A drag that starts off a mark pans a zoomed photo, darktable's drag-to-pan, the built pan by a drag ([gui.md](gui.md#panning)). Until Select has marks, stored samples' (79.14) and later masks' shapes, every drag on a zoomed photo pans. A drag that misses a mark pans instead, which costs nothing: no edit and no history step.
  - A held pans under every cursor. The scroll and the trackpad's swipe pan, and Ctrl+scroll and the pinch zoom, with every cursor.
  - Its pointer shows what a press will do. It is the open hand over a photo that can move, the closed hand while dragging, the move pointer over a mark it can move, and the arrow at Fit, where there is nothing to move.
- **Colour picker** is the second door to the Colour picker's own picker (decision 79), apart from Pick, whose pickers change the edit.
  - It is chosen exactly while that picker is on, from its header button or the well. It ends for every picker's reasons ([A cursor](#a-cursor)), except that Restrict the scopes keeps it on when another tool's control changes.
  - It turns on as its Start as setting says ([Group settings](#group-settings)). Start as always decides the kind it turns on as, the `area` of its `On`. The picker takes that kind's last place this session, else darktable's default, as every `On` does ([pickers.md](pickers.md#commands)).
  - A click on the photo then picks a point for the live sample and a drag an area, with no switch on the photo (decision 105, planned). A stored sample is added by the Colour picker tool's Add sample, never by a press on the photo.
  - Choosing it neither opens nor shows the section, hidden by default.
- **Copy and apply** acts on the photo clicked, in the Viewer or on a thumbnail. Its first click with nothing copied, or an Alt-click, runs Copy edit on it. Every other click runs Apply edit, each one undo record as Apply edit is. While it is chosen a click on a thumbnail applies rather than opening the photo; Select gives the Browser its click back. The Toolbar keeps Copy edit and Apply edit.
- **Mask and Retouch** act on the chosen layer as the Layers section's buttons do (decision 34). A mask button in the Layers section and its cursor are one state, a Mask photo mode, `PhotoModeRef::Mask { layer, shape }`, through the same `On`, `Off` and `Gesture` as every photo mode (decision 124). Pressing the button turns it on and the well shows its cursor; choosing the cursor shows the button on. Whether Heal and Clone are Mask photo modes or a kind of their own is settled with retouch's port. Clone's source has a visible control too, as decision 94's rule 3 requires. That control is settled with retouch's port in Phase 4; Alt-click is its shortcut.

### Photo modes

Every way of working on the photo that a press goes to is a photo mode ([decision 124](decisions/0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)). There are three kinds:

- **Pick,** a picker ([pickers.md](pickers.md)).
- **Adjust,** a tool's controls on the photo, as Freehand rotation, which may change what the Viewer shows.
- **Mask,** a layer's mask drawn (Phase 4, [layers.md](layers.md)).

Each is declared as data by its owner, and the session holds the one on. Its cursor and its button are two doors to one state, whatever its kind. darktable's modes, a button that makes a press on the photo draw or drag something for its module, are Adjust photo modes.

- **Two doors, one state:** a photo mode's button on its tool's row, `End::Picker` for a picker and `End::Mode` for an Adjust photo mode ([gui.md](gui.md#line-rows-and-end-items)), and its cursor in the well each send `PhotoModeCommand::On`, and `Off` pressed again. The cursor is chosen, and the button lit, exactly while `Event::PhotoMode` shows the photo mode on, whichever door turned it on. Built for every kind, the app following the `PhotoMode` fact.
- **One on at a time, whatever the kind:** choosing a photo mode, by its face, its key or its button, ends the one on, in the session. A picker turning on ends an Adjust photo mode. The picker's cursor is then chosen; for an advanced picker, which has none, Select is chosen where the Adjust photo mode's cursor was chosen.
- **What ends one,** for every kind:
  - its button or its face pressed again;
  - Esc wherever the focus is ([Keys](#keys)), but for an Adjust photo mode's drag, which the first Esc gives up ([On the photo](#on-the-photo));
  - another cursor chosen, Select among them (A held only panning);
  - another photo mode turned on.
- **A picker** also ends for darktable's reasons ([A cursor](#a-cursor)): another photo, a change to its tool, another tool's control changing or its own section collapsed.
- **An Adjust photo mode** ends, besides the first list, as the app sends a write of another tool, as darktable's module losing focus: the person started on something else (`cursors::left_by`, in `App::send_edit`). Select is then chosen.
  - The writes:
    - a control's value, several, a reset, a preset or its rocker, from the Tools panel, a key or a menu, Orientation's buttons among them;
    - the whole edit, its reset, a style applied or cleared or a copied edit applied.
  - Its own tool's reset, its ↺, ends it too: a reset starts the tool over, and leaves nothing of it to adjust.
  - It stays on across photos, zooms and tabs, through its own tool's controls, a control's reset among them, Undo and Redo, and its section collapsing, as darktable gives focus back to its module on the next image.
  - It is never saved: Select at every start. Built, in the session and in the app.
- **What the Viewer shows** while an Adjust photo mode is on is declared with it, its `view`: Freehand rotation's `uncropped`, Rotate and Perspective's photo shown uncropped with its crop area while an export always crops; the structure cursors' `uncorrected` (#526); Crop's `uncropped`, the photo whole with the frame over it while an export crops.
- **Its controls on the photo** are its marks. The tool gives them as a pure function of its values, and the session sends them with the photo mode, mapped onto the photo as the Viewer shows it. The app draws them with the on-photo overlay ([gui.md](gui.md#on-photo-overlays)), the move pointer over a mark a press grabs. It sends each press as a `Gesture` the session applies through the tool. A drag's steps are one change and its release one history step, merging with the change before it as any control's change does.
- **The first Adjust photo mode is Freehand rotation,** at the end of Rotate and Perspective's rotation slider, a `Mode` end item, darktable's horizon quad. While it is on:
  - a drag inside the crop area moves it in Original format, darktable's `crop_adjust`;
  - a drag elsewhere, over the photo or the Viewer around it, rotates the photo about its centre, live; in Largest area and Off, where the crop area cannot move, a drag anywhere rotates it;
  - a right-drag (Control-drag on the Mac, a long press then a drag on touch) draws a line, and its release sets the rotation so that the line is level or upright, as darktable's right-drag on the photo does (`ashift.c:6064-6066`).
  - a level grid shows over the photo for as long as it is on, not only during a drag, declared by `AdjustDef::level_grid` (decision 182, [gui.md](gui.md#the-level-grid)); the Toolbar's Guides are not drawn while it does.

  A drag's steps are one change and its release one history step, merging with the change before it as any control's change does ([the tool's page](tools/rotate-and-perspective.md#freehand-rotation)). Screen readers find the crop area and the line by name, where each lies in percent of the photo. A polite live region says what a drag's release changed, "Rotation +3.40°". Built: turning it on and off from its button and its cursor, its uncropped view, its gestures and marks in the session, and in the app its drags and right press sent and its marks drawn.
- **Crop's frame** is the second Adjust photo mode, its cursor in the Crop group, that group's one face, on C, its button at the end of Crop's Aspect row. Choosing it, by either door, reveals Crop: its tab chosen and its section opened. Besides what ends every one, Enter with nothing focused but the photo or the frame, and a double-click inside the frame, end it.
  - Its frame is a `Frame` mark with its handles, its size and aspect in its centre and, where Crop's Show guides or the Toolbar's Guides are on, the guides inside it.
  - A drag on a corner or an edge resizes it, Shift scaling about the centre. A drag inside moves it, Shift and Cmd or Ctrl locking an axis. A right-click resets it, and the arrows move the focused frame ([the tool's page](tools/crop.md#on-the-photo)).
  - Esc during a drag gives the drag up, the frame back and the photo mode on, as for every Adjust photo mode; the next Esc ends it.
  - Built.
- **A Crop group** follows Pick and Colour picker in the well, with one cursor, Crop (C), the frame. Its list holds, after it, Crop's own items (decision 161, built): Landscape orientation and Portrait orientation, the frame's way up as it is checked with X on the one that is not, then a separator and the 23 aspects, the one in use checked and none for a typed ratio. It has no headings and no icons, so no icon column. The way up is disabled in Freehand, saying so, and every line while the photo takes no edits or Crop is hidden.
- **A Geometry group** follows it: Freehand rotation, built, the group's default face, then Straighten, the automatic straightening, a `ToolCursor` marked `unported` that the well draws disabled, its tooltip its words and "Coming in a later version", until it is built (its button at Rotation's end comes with it, #2131); then Orientation's four turns, built, Rotate 90° anticlockwise, Rotate 90° clockwise, Flip horizontally and Flip vertically, each with its button's icon (decision 161); and Rotate and Perspective's structure cursors, Vertical, Horizontal and Rectangle, in place of darktable's line and rectangle drawing (`ashift.c:6028-6044`), each a `Mode` on the tool's Structure line, with its 0.2 follow-up. Its list holds cursors alone. None of the last nine has a default key ([Keys](#keys)).
- **A turn's cursor** is an action cursor (`CursorDoes::Action`): it runs one of Orientation's actions and turns no photo mode on. Chosen, by its line, it is the group's face and stays chosen until another cursor is, Esc choosing Select. Over the photo the pointer is the turn's own icon, drawn as the whole pointer in the system pointer's colours with its hotspot at the icon's centre, since the click acts on the whole photo and not at a pixel; the overlay's badge shows the icon by the system's arrow where no art is drawn. Each click on the photo, a press that moves within 6 points, the pickers' click (decision 105), runs the action once as its button in the Tools panel does (`App::tool_action`), one history step, Crop's frame turning with it. A drag pans a zoomed photo and turns nothing, and so does a click that only closes a popup open over the window, Geometry's list or the photo's menu. A press held while the open photo changes is let go, so its release turns neither photo. Where the action cannot run, the photo taking no edits or Orientation hidden, its line and face are disabled with the reason, the pointer is the not-allowed one, and a click does nothing. Orientation's buttons in the Tools panel stay as they are.
- **A structure cursor** puts its own lines on the photo:
  - Vertical puts two upright lines at the thirds of the width;
  - Horizontal puts two level ones at the thirds of the height;
  - Rectangle puts four corners at the thirds, or where they were left on this photo.

  Their ends and middles are dragged into place. Its Apply, a plate between them, or Enter fits its own direction, one history step. The actions are darktable's fit variants:
  - `tool-rotate_and_perspective-apply`;
  - Ctrl: `tool-rotate_and_perspective-apply_rotation`;
  - Shift: `tool-rotate_and_perspective-apply_lensshift`;
  - Rectangle's Ctrl+Shift: `tool-rotate_and_perspective-apply_rotation_lensshift`.

  Each cursor's gestures and words are on [the tool's page](tools/rotate-and-perspective.md#on-the-photo).
- **An Adjust photo mode that reads** (decision 139, built), the Tone Equalizer's Adjust on the photo first. Its button is at the end of the line under the bands or the graph, after Zone and Change in the graph's view.
  - **While it is on,** the pointer over the photo reads the zone there onto the graph and the line, darktable's cursor drawn at the pointer in place of the system's.
  - **A scroll** raises or lowers the tones under the pointer, a run of scrolls one history step.
  - **A click** fixes that tone, as a point picker's click makes a point (decision 105). A drag fixes nothing, so the drag is left free. ↑ ↓ act on the fixed point while its mark has the focus, Shift coarse and the sliders' fine key fine.
  - **The session** keeps the fixed point in the original image's coordinates as a picker's point, and the pointer's place in the photo's, mapped back through the geometry each time it is measured. So an undo of a crop reads what is now under a pointer held still. It sends the readings with the photo mode. The fixed place is dropped as another photo opens, the mode staying on.
  - **Turning it on** turns its tool on where the tool is off, as a picker's `On` does, one step, on a live photo that takes a pick. Turned on with no photo, it leaves the tool off.
  - **While its tool is off,** turned off with the mode on, it reads nothing, Zone and Change a dash, and its first scroll turns the tool on, as darktable's does. The pointer over the bands' graph still reads the zone there onto Zone and Change, as it does with the mode off.
  - **Its cursor** sits in Pick, beside the pickers, since it reads the photo under the pointer, with no key. Every other Adjust photo mode's cursor is in Crop or Geometry.
  - **Built:**
    - its declaration, `adjust_on_the_photo`, and its cursor, the pipette with an up-down arrow, `pick-tone-equalizer`, as its button's;
    - the line with Zone and Change, as the session reports them with the photo mode, in the graph's view, and its button, in both;
    - the pointer sent once a frame and cleared on leaving, the clicks and the scroll, ↑ ↓ on the focused mark, the marks drawn with the system pointer hidden, and the Tone Equalizer's graph marking the zone (`photo_modes/reading.rs`).
- **Main photo modes and advanced ones,** as decision 104 rules for pickers: a tool's main ones have a cursor in the well. An advanced one has no face there and is reached from its button alone. The well meanwhile shows the cursor the person chose, or Select where the photo mode it ended had the cursor chosen.
- **An Adjust photo mode of a tool that is off** can be on; its first gesture writes a control and turns the tool on (decision 32). One that reads turns its tool on as it is turned on, on a live photo that takes a pick. So it is on with its tool off where it was turned on with no such photo or the tool was turned off after (above). Until then its marks are what the tool gives for its values while off:
  - Freehand rotation: none;
  - Crop's frame: its defaults', a DNG's default user crop or else the whole photo, with its size and ratio, for a crop turned off with its terms kept;
  - Crop's frame for a new crop, at −1:−1: the frame at the last aspect chosen (`crop::shown_marks`).

  A drag on the frame starts from it.
- **Rotate and Perspective's Auto** is a `Compute` on the same line, not a photo mode. It finds lines and fits its kind, with Ctrl and Shift variants. The tool has no Fit buttons, each structure cursor's Apply fitting its own direction (decision 107).

### The well

**Where:** one toolbar item, `cursors`, a part of the Toolbar's (decision 92). It sits between two flexible spaces after Redo, at the start of the middle group, the jobs spinner and the save state after it. The flexible spaces centre the group in the room between the actions at the start and Guides, Copy edit, Apply edit, Learn and Tools at the end, with the window's drag strip on both sides:

`import, export, cull, reset, undo, redo, flexible-space, cursors, jobs, assistant, save-state, flexible-space, guides, space, copy-edit, apply-edit, learn, tools-panel`

The well stands where the workspace's list places `cursors` (built), and is drawn nowhere where the list leaves it out. It is client area: a press on it never moves the window, and a double-click never maximises it (`HTCLIENT` on Windows).

**Measures:**

| Part | Measure |
| --- | --- |
| Track | `sunken`, 30 points high, `radius_large` (5), 2 points of padding above and below and 4 at each end (`spacing.xxs`, `spacing.xs`) |
| Between groups | `spacing.xxs`, 2 points, the track showing through |
| A face | 22 by 26 points, the 16-point icon (`sizes.icon_large`) at its end, next to its chevron |
| A chevron | 11 by 26 points, its 10-point chevron at its start, right against its face |
| A group of one with no settings | One face 24 points wide, its icon centred, no chevron |
| The well | Select and Pick, 67 points; 137 with Crop and Geometry, each a face with its list; 172 with the Colour picker as well; Phase 4's seven groups, Select, Pick, Colour picker, Crop, Geometry, Mask and Retouch, 242 |
| In Touch mode | The well 52 points high, each face and chevron 44 × 44, their icons centred, the lists' items 44 high (built, decision 94; [gui.md](gui.md#touch-modes-sizes)) |

**States** of a face and a chevron, with no plate in any state (decision 81):

| State | Dark | Light |
| --- | --- | --- |
| Track | `sunken` #232323 on the Toolbar's `surface` | `sunken` #FFFFFF |
| Rest | The outline icon in `text_secondary` #A0A0A0 | `text_secondary` |
| Under the pointer | The icon in `text_strong` #E6E6E6 | `text_strong` |
| Held down | The icon in `accent_text`, feedback only, as an icon button's | `accent_text` |
| Chosen | The face's icon in `accent_text` #E58A48, its stroke a quarter heavier than the outline (`icons::STROKE_HEAVY` against `STROKE`), and nothing else | `accent_text` #A15717 |
| Chosen, cannot act now: a cursor other than a picker's (a mask's with no layer, say) | The chosen look kept, its icon in `accent_text`, its tooltip saying why; over the photo its own pointer with the cannot badge once that art exists, the not-allowed one until then | As dark |
| The list open | The chevron in `text_strong` | `text_strong` |
| Disabled: not chosen and cannot act now (the photo not live, a picker that cannot turn on), or the whole well while no photo is shown, the chosen face dimming with it | `text_disabled`, the tooltip saying why, no focus | `text_disabled` |
| Focused after a key | As at rest, with the focus ring round the one target | As dark |
| High contrast | The track edged 1 point in `button_edge`, a face under the pointer outlined as an icon button's | |

- **The accent marks what a press on the photo acts with,** as amber marks what is chosen elsewhere (the tab underline, the active photo's outline). A toggle that is on is in the accent too, by its filled form (decision 81). Among them are a tool's picker button, its filled pipette, and the icon of its cursor in the accent where that has no filled form. The Toolbar's own toggles, Guides and Clipping warnings among them, stay `text_strong`; the chosen cursor shows by its heavier stroke instead.
- **The face shows its group's active cursor** and chooses it with one click. A click on the chosen face opens its amounts where it has some, turns its picker off for a picker cursor, as a second press on the picker button does, and otherwise does nothing.
- **Pick's face** shows the main picker that is on, whichever door turned it on, since each of a tool's main pickers has a cursor. An advanced picker has none, and leaves the well on the cursor the person chose, or on Select where an Adjust photo mode's cursor was chosen, since its turning on ended that photo mode ([The API](#the-api), [Photo modes](#photo-modes)).
- **The chevron opens the group's list,** a popup menu through the popup service, native on the Mac and drawn elsewhere (decision 40), hanging under it:
  1. the group's cursors in their order, each its icon, name and key, a check on the active one, so the list ties each icon the face shows to its name. Choosing one makes it the active one and chooses it at once; one not ready is drawn disabled with its reason, its icon dimmed with its words. The icon is 16 points (`sizes.icon_large`) before the name in the drawn list, and on the Mac the native item's image, a template image AppKit tints with the words (`popup::Item::icon`, [gui.md](gui.md#popups));
  2. the group's settings, in the order the group gives them: a toggle as an item with a check; a choice as its options, under a heading where it has one, the one in use marked, none where its value is typed elsewhere, each option with a key where it has one; an action as an item with its icon, name and key and no check, which reports itself and closes the list. A choice or an action can be disabled, drawn so with its reason as its tooltip, and then reports nothing. A separator stands only next to a choice or a toggle: between the cursors and one, and between one and the setting before or after it. Actions follow the cursors and one another with none; a choice's heading is optional.
- **A group of one with settings or actions,** Copy and apply, has the chevron for its list alone.
- **The well never folds.** The actions fold before it, so the built narrowing's steps start wider by the well and the 16 points before it. The window keeps 24 points of drag strip, counted on both sides of the middle group together, the well with the jobs spinner and the save state. Under decision 92's overflow it is a part, never folded; where the parts no longer fit, at a large interface size, the window's minimum width grows to them. The test that holds the Toolbar's fold widths (`the_toolbar_folds_where_gui_md_says`) gains the well, in every language.
- **Hidden** (decision 92's toolbar, built): every cursor with a key stays reachable by it, and every cursor's work by its tool's own button. So a cursor with no key, as Exposure's, waits for the well or a key the person gives it. Select is on Esc; a picker cursor's work is by its tool's picker button, a mask's by the Layers section's buttons, Copy and apply's by Copy edit and Apply edit.

**Amounts,** a cursor's continuous values (a brush's size, hardness and flow), are no list items, since a list holds choices. A click on the chosen face opens them as slider rows under it, drawn as tool rows on `raised` with `menu_radius`, `menu_edge` and `menu_shadow`, 240 points wide, values kept as app settings. A face whose cursor has amounts shows, while chosen, a 4-point triangle at its bottom end corner in `text_secondary`. It closes on Esc, a second click on the face or a press elsewhere. A press on the photo closes it and still acts, so a stroke is never lost to a click. `[` and `]` change the size without it, by darktable's step. The first cursor with amounts is Phase 4's Brush.

### Group settings

A group's list may also hold, after its cursors, options of a cursor of the group, which are edits and no settings (decision 161, [The API](#the-api)): Crop's way up and aspects, which choose Crop's cursor. A group's settings are toggles and choices its cursors share, shown under its cursors in its list. They are app settings in `settings.toml`, `[cursors.<group>]`, declared in the settings schema, never history and never sent with a command but where a setting changes what a command does. One group's settings are declared once, by the group's owner (`CursorGroupDef`).

| Group | Setting | Kind | Default | When |
| --- | --- | --- | --- | --- |
| Colour picker | Start as: Point, Area (`cursors.colour_picker.start`) | Choice | Point, as darktable's plain click on its button | With 79.16 |
| Copy and apply | A click applies: The whole edit, The parts chosen in Copy Parts… (`cursors.copy_apply.what`) | Choice | The whole edit | Phase 3 |

Pick has none: its picker's area is the live picker's, drawn while it is on. Each later group's settings are chosen with that group: Mask's and Retouch's with Phase 4, Annotate's with its decision. An earlier build's Show the last pick, `cursors.pick.show_last`, is an unknown key in a settings file, read as nothing and left as it is.

### Keys

| Cursor | Default | darktable |
| --- | --- | --- |
| Select | Esc, where nothing focused keeps it | Esc leaves a mode |
| White Balance | K | Free in darktable's defaults and in Apertrust's map |
| Exposure | None | E is darktable's Exposure slider |
| Exposure · Reference, Colour Calibration · Light from an area | None | darktable's pickers have none |
| Colour picker | Shift+K | darktable's color picker has no default key; Shift+K is free in darktable's defaults and in Apertrust's map, beside White Balance's K, where I is darktable's lighttable hold for the photos' information |
| Crop | C | C shows and focuses darktable's crop module |
| Freehand rotation, Straighten, Vertical, Horizontal, Rectangle | None; a person may assign one in Settings › Shortcuts | darktable's structure buttons have none |
| Rotate 90° anticlockwise, Rotate 90° clockwise, Flip horizontally, Flip vertically | None; a person may assign one in Settings › Shortcuts | darktable's rotate buttons take [ and ] (`flip.c:605-611`), its flips none |
| Mask and retouch cursors | Chosen with Phase 4, Brush among them | B is darktable's collapsing controls |
| Copy and apply | None; Copy edit and Apply edit keep Ctrl+Shift+C and Ctrl+Shift+V | |

- **A tap chooses a cursor and it stays;** pressed again, it stays chosen. A picker cursor's tap turns its picker on, and pressed again while it is on leaves it on.
- **A hold borrows it:** held past darktable's long-press time, it acts only while held, and the cursor chosen before returns on release. A picker cursor's key held turns its picker on while held, an area drawn meanwhile picking live. On release it turns off, unless it was on before the key went down, the pick kept.
- **Phase 2 has taps alone;** the tap and the hold on one key come with decision 98's dispatcher (step 5), the plain key then acting at release.
- **A, held, is no cursor's key:** a drag with it pans a zoomed photo under every cursor, over a picker or an Adjust photo mode on too, darktable's A held, force pan. It runs the held action `pan` (its words in `action-pan`), decision 98's hold kind, as H's `peek` does. It borrows no cursor and lights no face, a tap of it chooses nothing, and on release the picker or photo mode still on has the photo again.
- **Esc chooses Select** when no focused widget keeps it.
  - While a photo mode is on, a picker or an Adjust photo mode, Esc turns it off and chooses Select wherever the focus is. A field being typed in, an open list, Find Tool…'s open search or an Adjust photo mode's drag under way, which Esc gives up, keeps the first Esc.
  - Otherwise a value field or a list closes first, as gui.md's widget scope has it ([Who owns the keys](gui.md#who-owns-the-keys)).
  - egui takes the focus from a widget as Esc begins the frame. So the app notes who had the keys as the frame before ended: a focused control, a field, an open list or Find Tool…'s search. It leaves that Esc in the input for them (`State::escape_kept`): a typed value is put back, a list closes, the search closes. The next one, with nothing focused, chooses Select.
- **Space stays Next Photo,** and ← and → change the photo with any cursor chosen; H still peeks.
- **While a cursor is chosen** the keys held ride with its gesture: Alt subtracting with the Brush, setting Clone's source and copying with Copy and apply. A picker's commands carry them as `PickKeys` ([pickers.md](pickers.md#commands)). An Adjust photo mode's drag carries those held at its press as `photo_modes::Keys`, Shift and Cmd or Ctrl. The session reads every step with them whatever the keys do after, as darktable's crop keeps `shift_hold` and `ctrl_hold` from the press to the release (built).

### On the photo

**Gestures,** in the photo's coordinates, 0 to 1 across the photo as export renders it, at every zoom ([pickers.md](pickers.md#regions)):

| Gesture | Is |
| --- | --- |
| Click | A press and release that moves at most 6 points from where it went down, however long it is held: egui's `max_click_dist`, never its click time, shared with the pickers (decision 105; built for a picker's press, 105.1, and for the pan's drag egui's drag threshold, which counts the time too) |
| Area | A drag past those 6 points, from the press to the release, its end moved where needed to lie at least one frame pixel from the press on each axis, so a drag along one axis is an area too |
| Shape | A drag whose direction counts, from its start to its end: a gradient |
| Stroke | The pointer's path while pressed, with the pen's pressure where it gives one |
| Points | Clicks and drags that build one shape, a path, until it is closed |

- **A gesture is the chosen cursor's only where it declares it:** a drag with a cursor that takes clicks alone is a click where it began. A picker cursor declares none: its picker on takes every press, as its kinds decide ([below](#on-the-photo)).
- **While a gesture is drawn,** its owner draws it live with the on-photo overlay (gui.md, On-photo overlays): a gradient's lines, a stroke's path. Esc gives the gesture up, sending nothing. For an Adjust photo mode's drag, whose steps were sent, Esc sends `Command::CancelGesture`, which puts its tool back as the drag found it, the photo mode staying on (built).
  - Another cursor chosen while it is held, by its key, or A held taking the photo, gives a gesture up too, the release then sending nothing, the next press starting afresh.
  - For an Adjust photo mode's drag it ends the photo mode (`Off`), the drag's steps sent so far staying.
  - An Adjust photo mode's drag is the exception to A held: it completes where it was, its last position sent done as a release there would, where Esc gives it up.
  - In a zoomed view a drag past the view's edge scrolls it, as a picker's does.
- **Panning:** Select's drag off a mark moves a zoomed photo. With any cursor a plain scroll moves it and Shift+scroll sideways, the trackpad's two fingers both ways. A held drags it, over a picker or an Adjust photo mode on too, darktable's force-pan, the photo mode having the photo again on release. Alt with the arrows moves it. Ctrl+scroll, the pinch and the middle click zoom ([gui.md](gui.md#panning)). A scroll over the photo with a mask or retouch cursor pans too, provisionally ([Open questions](#open-questions)).
- **The scroll of an Adjust photo mode that takes it** (`AdjustDef::scroll`, decision 139): while one is on, the plain scroll and Shift+scroll over the photo are its own, Shift its coarse step. They no longer pan. They are sent as `PhotoGesture::Scroll` in notches. A wheel's line is one notch. A trackpad's points are gathered into notches by darktable's attenuation (`apertrust_ui::in_notches`), the remainder carried from one event to the next, the system's momentum after the fingers lift counting for nothing. Ctrl+scroll (Cmd+scroll on the Mac) and the pinch still zoom, A held and Alt with the arrows still pan, and over the Viewer around the photo the scroll pans as ever. The Tone Equalizer's Adjust on the photo is the first.
- **Touch and pen** (Touch mode, decision 94; built but for a stroke, with the cursors that draw one, and `Load`, with stored samples):
  - a tap is a click, a drag a drag or a stroke; two fingers pan and pinch with every cursor;
  - with Select a one-finger drag pans a zoomed photo, and a double-tap is the middle-click's zoom cycle at the tap: under 100% to 100%, from 100% to 200%, from 200% on to Fit ([gui.md](gui.md#zooming));
  - with any other cursor the taps are that cursor's;
  - a long press is the right-click. With a picker on, it does what the right-click does: `Load` on a compatible stored sample, else resetting the area, and on a point letting the press go there as a release does ([pickers.md](pickers.md#on-the-photo)).
- **Freehand rotation's right-drag** (decision 124): while Freehand rotation is on, a right press on the photo, Control-press on the Mac or a long press on touch, starts its line. A drag under 25 points changes nothing. The app sends its release as a drag of no length, and the photo's menu does not open. It is the cursor's own gesture, as a structure cursor's right-click is.
- **A structure cursor's right-click** (decision 107, planned with Rotate and Perspective's 0.2 follow-up): while Vertical, Horizontal or Rectangle is chosen, a right-click on the photo puts that cursor's lines back at their starting positions, removing nothing. A long press on touch does the same. The photo's menu does not open. It is the cursor's own gesture, an exception to decision 91's photo context menu and to the rule that a tool takes no right-click ([standards/tools.md](../standards/tools.md#right-click-and-menus)), as Crop's frame reset is its cursor's.
- **Crop's right-click** (decision 124): while Crop's frame is on, a right-click on the photo, inside the frame or outside it, resets the frame. The app sends it as a drag of no length, and the photo's menu does not open. During a drag it does nothing.

**The pointer** over the photo, a `Pointer` each, asked for by its meaning through `apertrust_ui::pointer`: the system's shape where it has one, Apertrust's art where none fits ([gui.md, Pointers](gui.md#pointers), decision 130). Built: each asked for through `apertrust_ui::pointer::request`, as its system shape but for these:
- the hands, Select's and A held's, which are Apertrust's art on Windows;
- a picker's own icon, the crosshair for a picker's area being drawn and Freehand rotation's line, and the Geometry cursors' own icons (Freehand rotation's and the four turns'), Apertrust's art, on the Mac through its own route;
- `Hidden`, the system's none, over a reading Adjust photo mode's cursor.

The rest of the art is planned.

| Cursor | Pointer |
| --- | --- |
| Select | `Hand { closed: false }` over a photo that can move, `Hand { closed: true }` while dragging, `Arrow` at Fit; Apertrust's hands on Windows, which has no open or closed hand, the system's elsewhere (built, 130.2); `Move` over a mark it can move (with stored samples, 79.14) |
| A held, under every cursor | The hands, as Select's |
| Freehand rotation | `Move` over a crop area that can move; `Precise { badge: None }` while a line is drawn, as darktable's; elsewhere over the photo, where a drag rotates, `Cursor(icon)`, its own icon, the overlay's badge its fallback; in Touch mode none |
| Adjust on the photo (decision 139) | `Hidden` over the photo (built): the system pointer hidden and darktable's exposure cursor drawn at the pointer by the overlay, a `Pointer` mark of style `Tone`; `Arrow` over the Viewer around the photo |
| Crop | darktable's: `Resize(..)` over a corner or an edge of the frame, `Move` inside it, `Arrow` outside, from `frame_grab` as its drag reads it |
| A picker cursor, its picker on | `Picker(icon)` over the photo, the cursor's icon or the pipette as the whole pointer, its hotspot just past the pipette's tip, for a click and a drag alike (130.3), the overlay's badge by the system's crosshair its fallback ([pickers.md](pickers.md#on-the-photo)); `Precise { badge: None }` while a new area is drawn, from the press past 6 points to the release; `Resize(..)` of the corner over a corner's handle and while it is dragged; built, on the Mac through its route; in Touch mode, with no pointer, the overlay's badge alone |
| A turn's cursor (decision 161) | `Cursor(icon)` over the photo, the turn's own icon as the whole pointer, hotspot at its centre, the overlay's badge its fallback; `NotAllowed` where the turn cannot run; in Touch mode the overlay's badge alone |
| Straighten | None yet: its cursor cannot be chosen until it is built, and its pointer then comes from its icon, `Cursor(icon)`, with nothing more to build |
| A cursor that cannot act | `NotAllowed`; once its art exists, its own pointer with the cannot badge, `Badged(cannot)` (Phase 3) |
| Copy and apply | `Badged(apply)`, `Badged(copy)` with Alt (Phase 3) |
| Brush, Heal, Clone | `Brush`, a small precise centre as a real pointer, with the overlay's two circles, its size and its hardness; Clone's source, with Alt, `Target` (Phase 4) |

**A press with a picker cursor** is its picker's, darktable's, as [pickers.md](pickers.md#on-the-photo)'s pointer table has it, whichever door turned the picker on.
- A click within 6 points and a drag past them; the picker's declared kinds decide what each makes. A picker that takes one kind never switches on the photo. One with both makes a point from a click and an area from a drag (decision 105). Built for a picker that takes one kind, its Ctrl-click, Cmd-click on the Mac, a click carrying the key (105.2). On one with both, Ctrl-click switches point and area until 105.5.
- Each applies live, one step on its release (decision 78).
- A right-click on a stored sample of a kind the picker takes, while samples are shown on the photo, loads that sample (planned, 79.14). Elsewhere it resets an area, the viewer bar naming it, Delete its key, and the photo's menu does not open.
- The picker's first reading, applied as it turns on, is a step of its own where it changes the edit, and one Undo takes it back, which turns the picker off. A picker that writes no control, as Exposure's `reference`, makes none.

### Keyboard and screen readers

- **F6** reaches the Toolbar, and Tab passes the actions to the well, one Tab stop landing on the chosen cursor's face, or the first face; ← and → move between the faces and chevrons; Space or Enter presses one; ↓ on a face, or Space or Enter on a chevron, opens the group's list, but Enter or ↓ on the chosen face with amounts opens its amounts, its list then on its chevron alone.
- **AccessKit:**
  - the well is a radio group named "Cursors";
  - each face is a radio button named by its active cursor with its key ("White Balance, K"), checked while its cursor is chosen, its tooltip its description;
  - each chevron is a button named by what its list holds ("Pick cursors", "Copy and apply settings", "Mask cursors and settings") that opens a menu and says whether it is open;
  - a disabled face has its reason as description.
  - in a group's list, a cursor is a menu item with a check, an action a menu item with its key, a choice's options radio menu items, and a disabled one says so, its reason as description.
- **A change of cursor** is said politely, its name alone ("White Balance"), by a key or from a list; a click on a face is its own announcement.
- **Every cursor is reachable without the pointer:** its key and the well by keyboard, and its work by its tool's own button. A picker cursor's key, or Space or Enter on its face or its list item, turns the picker on and moves the focus to its area on the photo. On the area, the arrows move it, Alt with the arrows resizes it, Delete resets it and Esc turns it off. Space switches nothing on a picker that takes one kind. On one with both it switches until decision 105's 105.5. While the area has the focus it keeps these keys from the app's actions, so Space and the arrows are Next Photo and Previous Photo only elsewhere ([pickers.md](pickers.md#on-the-photo)).
- **A picker turning on and off** is said politely: "White Balance on"; off, where the person did not ask, with the reason, "White Balance off: Temperature changed", "Exposure off: another photo"; another picker replacing it, both in one, "White Balance off: another picker turned on. Exposure on".

### The API

**In `apertrust-tools`** (built, 104.2), data only, no egui, so a tool declares its cursor beside its pickers:

```rust
/// One cursor of the well.
pub struct CursorDef {
    /// snake_case, unique among its owner's cursors: `spot`, `select`, `brush`.
    pub id: &'static str,
    pub group: CursorGroup,
    /// One of `apertrust-ui`'s icons by name, as a toolbar item names its icon.
    pub icon: &'static str,
    /// Its default key, the trigger as text in Qt's portable form ("K"), or none.
    pub key: Option<&'static str>,
    /// Its place in its group, 100 apart.
    pub order: u16,
    /// What it takes on the photo; none for a picker cursor, whose picker's kinds decide.
    pub gestures: &'static [Gesture],
    pub surfaces: &'static [Surface],
    /// Its amounts: setting rows of the settings schema, as a tool's `Row::Setting`.
    pub options: &'static [Row],
}

/// The groups, in the well's order.
pub enum CursorGroup { Select, Pick, ColourPicker, Crop, Geometry, Mask, Retouch, Annotate, CopyApply }  // ColourPicker planned, 104.8

/// A group's own settings, toggles and choices, declared once by its owner.
pub struct CursorGroupDef {
    pub group: CursorGroup,
    /// `Row::Setting`s naming settings of `[cursors.<group>]`.
    pub settings: &'static [Row],
}

pub enum Gesture { Click, Area, Shape, Stroke, Points }
pub enum Surface { Viewer, Browser }

/// A tool's cursor: a photo mode's, chosen exactly while it is on, or an action's.
pub struct ToolCursor {
    pub cursor: CursorDef,
    /// What it does: turns one of the tool's photo modes on, a picker or an Adjust photo mode
    /// (`CursorDoes::Mode`), or runs one of its actions at each click on the photo
    /// (`CursorDoes::Action`).
    pub does: CursorDoes,
    /// Whether what it names is not built yet: the tool then declares none, and the cursor,
    /// in Crop or Geometry, is drawn disabled, saying it comes later.
    pub unported: bool,
}

pub enum CursorDoes { Mode(&'static str), Action(&'static str) }

/// An Adjust photo mode, in `ProcessingDefinition::adjust` (decision 124).
pub struct AdjustDef {
    /// snake_case, unique among the tool's photo modes, its pickers' ids included.
    pub id: &'static str,
    /// The operation whose controls it puts on the photo, one the tool owns.
    pub operation: &'static str,
    /// What the viewport shows while it is on: a word its operation's manifest lists in
    /// `photo_mode_views`, or none.
    pub view: Option<&'static str>,
    /// The gestures a press makes while it is on: `Gesture::Area` or `Shape` for a drag.
    pub gestures: &'static [Gesture],
    /// The gestures a secondary press makes, which the photo's menu then leaves to it.
    pub secondary: &'static [Gesture],
    /// The tool's boolean setting, by its name, that puts the Toolbar's guides inside its
    /// `Frame` mark while it is on, or none.
    pub guides: Option<&'static str>,
    /// Whether the level grid shows over the photo while it is on (decision 182).
    pub level_grid: bool,
    /// A readout its operation's manifest lists as taking places (decision 139), measured
    /// at the mode's places, the pointer's and the point a click fixes; none for a mode
    /// that reads nothing.
    pub reads: Option<&'static str>,
    /// Whether the scroll over the photo, and ↑ ↓ on its fixed place, are its own
    /// (decision 139).
    pub scroll: bool,
}
```

- **`ProcessingDefinition::adjust: &'static [AdjustDef]`** (decision 124; built with #523) declares a tool's Adjust photo modes beside its pickers. `ProcessingDefinition::photo_modes()` gives both kinds, their ids unique across them.
  - Rotate and Perspective's is Freehand rotation, `{ id: "freehand_rotation", operation: "ashift", view: Some("uncropped"), level_grid: true }`.
  - An `End::Mode` names one of them. Its button sends its `On`, and `Off` pressed again, and is lit while it is on. One marked `unported` is drawn disabled, as the Structure line's are until #526.
  - **The tool's two pure functions for it,** built with #524:
    - `ProcessingTool::gesture(mode, gesture, stage, values, image)` gives the controls a gesture writes. Its points are given in the photo mode's operation's input and output (`photo_modes::OperationGesture`), whose sizes `stage` gives. It works from the values as the drag began, or while the tool is off from `ProcessingTool::off_values`, its defaults, Crop's with its aspect's terms.
    - `ProcessingTool::marks(mode, values, under_way, image)` gives its controls on the photo in that operation's output, `photo_modes::Mark`s. Each is a line or an outline with a style from a closed list (`Normal`, `Crop`, `Frame`), whether a press grabs it and its `label`, `photo_modes::MarkLabel`, words in an outline's centre, message ids with their numbers. `values` is none while the tool is off, and `under_way` is the drag held.
    - A `Frame`'s grab zones are `photo_modes::frame_grab`, darktable's `_gui_get_grab`, which the app's pointer and the tool's drag both read, a drag carrying the zone's 30 points as its `border`.
  - **`AdjustDef::gestures` and `AdjustDef::secondary`** are the `Gesture`s a press and a secondary press make, which `AdjustDef::takes` checks a `PhotoGesture` against.
  - **`AdjustDef::guides`** is the name of the tool's boolean setting that puts the Toolbar's guides inside its `Frame` mark rather than over the whole photo, shown there where it or the Toolbar's Guides are on (none for Freehand rotation).
  - **`AdjustDef::level_grid`** says whether the level grid shows over the photo for as long as the mode is on, Freehand rotation's alone (decision 182).
  - **`AdjustDef::draws_line`** says whether a press's drag draws a line, which a client lets go as a drag of no length under `photo_modes::LEAST_LINE`, 25 points.
  - Where a view's word is listed is held by the engine's tests, since `apertrust-tools` depends on no operation crate.

- **An Adjust photo mode that reads** (decision 139, built):
  - `AdjustDef::reads` names a readout of its operation's that takes places, `ReadoutDecl::places` above 0, which `check::accept` holds it to (`ToolError::ModeReadout`).
  - `AdjustDef::scroll` says it takes the scroll, which only a mode that reads may (`ScrollReads`).
  - Its `gestures` are `Click` alone, its fixed place, sent as `PhotoModeCommand::Point` as a point picker sends it, and the pointer over the photo as `Pointer`. It declares no `secondary` gesture, `ProcessingDefinition::check` refusing anything else (`ReadingGestures`).
  - `ProcessingTool::marks` gains the readings at its places, `PlaceRead`. It gives a `Pointer` mark drawn at the pointer, `Style::Tone`, and the fixed point's, `Pin`, each with its `tones`.
  - A scroll is `PhotoGesture::Scroll`, which the tool reads as `OperationGesture::Scroll`, the reading at its place with its notches and their size.
- **`ToolDefinition::cursors: &'static [ToolCursor]`,** in the parent every tool embeds, as `menus` and `toolbar` are (decisions 91 to 93). A tool's photo mode's cursor runs no code of the tool's own: its photo mode's kind and declaration decide what a press does. A `ToolCursor` may name an Adjust photo mode (decision 124), its cursor in the Crop or the Geometry group (decisions 107 and 161; [Photo modes](#photo-modes)): Crop's `crop` in Crop, on C, and Rotate and Perspective's `freehand_rotation` in Geometry, with no key and the icon `freehand-rotation`, then its `straighten`, marked `unported` (its photo mode is not built), with no key and the icon `straighten`; or, for one that reads, in the Pick group (decision 139): the Tone Equalizer's `adjust_on_the_photo`, with no key. A `CursorDoes::Action` cursor names one of the tool's actions, an `End::Action`'s id, its cursor in Crop or Geometry with no gestures (decision 161): Orientation's `rotate_90_anticlockwise`, `rotate_90_clockwise`, `flip_horizontally` and `flip_vertically` in Geometry, orders 400 to 700 after Straighten, with no key and their buttons' icons, worded `tool-orientation-cursor-<action>` by their actions' full names and `-how`.
- **`ToolDefinition::well: &'static [WellItem]`** (decision 161), beside `cursors`, `menus` and `toolbar`: a tool's items in a group's list, after the group's cursors, none by default. A `WellItem { group, order, entry }` names its group, Crop or Geometry, its place in the list (orders 100 apart by convention, as a context menu item's) and its entry: `WellEntry::Preset(id)`, one of the tool's preset rows (`ProcessingDefinition::preset_rows`, a `Row::Preset`), shown as its options, with no heading; or `WellEntry::Action(id)`, one of its actions with `Face::Either`, an `End::Action`'s id as a context menu item names one, which the app's registry runs as `tool-<tool>-<action>`, shown as a choice of its two states. Each is an option of a cursor of the group, not a command of its own: choosing it writes what the same control writes in the tool's panel, as one change and one history step, then chooses the tool's cursor in the item's group, as that cursor's face does (the cursor becomes the active one and, for a photo mode's cursor, its photo mode turns on, as the face, its key and its button do); the line already checked writes nothing and still chooses it. It ends a picker or photo mode another tool has on as the same control in the panel does, and is disabled with its reason where it cannot act, doing nothing at all then. Crop declares its flip (100) and its Aspect row (200) for the Crop group. The app draws every group's items from these declarations, none by tool name: a preset row as a choice of its options with no heading, checked as the tool's panel shows it, and an action with `Face::Either` as a choice of its two states, checked by `ProcessingTool::action_on`, each state worded `tool-<tool>-action-<action>-first-name` and `-second-name`, the key on the state not checked, and its reason where it cannot run `tool-<tool>-action-<action>-unavailable`. An item finds its cursor as the tool's first `ToolDefinition::cursors` entry whose group is the item's (`items::cursor_in`, owner the tool, id the cursor's), so Crop's items choose `crop` in Crop. A preset option runs `Change::ApplyPreset`, as the panel's row does, and an action `App::tool_action`, as its key does, then the cursor is chosen by `Shell::choose_cursor`, the face's own path (`FromToolbar::WellItem`, `App::well_item`); the option goes first, so the photo mode's `On` is the last command of the choice. The line already checked runs nothing and still chooses the cursor. An option that turns a picker on, one the photo lists or one the photo cannot have now is left to the panel, and an action with a menu has no line.
- **`ProcessingDefinition::check` refuses:**
  - a cursor naming a photo mode the tool does not declare, or an action it does not run;
  - a group other than Pick for a picker's or an Adjust photo mode's that reads, and other than Crop or Geometry for another Adjust photo mode's or an action's;
  - surfaces other than the Viewer alone;
  - two cursors for one photo mode or one action, two of one id or an id not snake_case;
  - gestures or options on a tool's cursor: its picker's kinds, its Adjust photo mode's declaration or the click that runs its action decide what a press does;
  - a well item naming a preset row or an action the tool does not have, an action with one face, the same entry twice, an item whose tool has no cursor in its group, or a group other than Crop or Geometry.

  Every picker a person can turn on can have its cursor, one that writes no control, a reference's, among them. A utility's `cursors` stay empty, `UtilityDefinition::check` refusing any: the Colour picker's cursor names no tool's picker, so its owner is the app's (below).
- **The first two:** White Balance's `spot`, its key K, and Exposure's `exposure`, with no key. Each has an icon of its own, not the plain pipette, so the Pick face, the pointer's badge and the picker's button in Tools, which shows its cursor's icon, show which picker is on:
  - White Balance's `pick-white-balance`, the pipette with a thermometer;
  - Exposure's `pick-exposure`, the pipette with a star of three lines.
- **Colour Calibration's `light`** came with its pick (79.9), with no key, as darktable's picker has none, and `pick-colour-calibration`, the pipette with two horizontal bars.
- **Exposure's `reference`** came with 104.6, with no key and `pick-exposure-reference`, the pipette with a triangle. It is drawn disabled with its reason where its picker cannot turn on, as the Reference row's button is: also while `--conf` gives the reference.
- **Colour Balance's four hue pickers'** cursors came with their pick (79.10): `global_hue`, `shadows_hue`, `mid_tones_hue` and `highlights_hue`, with no key, each named as its picker is on the photo ("Colour Balance · Global hue"), each with an icon of its own, the pipette with a disc whose fill says the tones: `pick-colour-balance-global`, a ring with a dot at its centre, `-shadows`, a filled disc, `-mid-tones`, a ring holding its left half filled, and `-highlights`, an empty ring. Its White point and Contrast pivot pickers, advanced ones in its Tonal ranges group, have none: while one is on the well keeps the cursor the person chose, or Select.
- **Each other tool's main pickers** get theirs as their pick is built in the app, its advanced ones none.

**In the app** (built, 104.4, the app's `cursors` module), what Phase 2's cursors need; the rest of the API comes with the cursors that need it:

```rust
/// What every owner of cursors but a tool implements.
pub trait CursorOwner {
    fn cursors(&self) -> &'static [CursorDef];
    fn groups(&self) -> &'static [CursorGroupDef] { &[] }
    /// Whether a press can act now, or why not, in the interface's words.
    fn ready(&self, cursor: &str, cx: &Context) -> Result<(), String>;
}
```

- **The owners:**
  - the app's own, `AppCursors` (Select; Copy and apply's with it in Phase 3);
  - every tool's through one built-in owner, whose `ready` says whether its picker can turn on, or its action run, and why not, and which sends its picker's `On` and `Off`;
  - the Colour picker utility's, `ColourPickerCursors` in the app's `colour_picker` module, its cursor and Start as, which sends `On` with `area` as Start as says and `Off` for `PhotoModeRef::ColourPicker` (planned, 104.8 with 79.16);
  - later, layers and masks with their group settings (Phase 4), retouch (Phase 4) and annotations.

  Select's drag, and A held's, is the built pan, which the Viewer keeps, and Select has no marks yet, so the app's own owner finishes no gesture of its own yet. A finished gesture (`CursorInput`), a gesture under way (`preview`) and one given up (`cancel`) join the trait with the first owner that draws one, Phase 4's Brush.
- **The registry,** `cursors::registry()`, made once as the app starts, holds every owner's cursors, ordered by group, then `order`. It refuses:
  - one owner's id twice (a tool's cursor known by its tool and its id, as its action is);
  - a key twice among cursors, two keys that are one press on any platform (`actions::conflict`, on the Mac, Windows and Linux alike) counting as one;
  - a group's settings declared twice.

  A group's settings join its list with the first group that has some, Copy and apply's.
- **The mode,** `cursors::Mode`, holds:
  - the chosen `Cursor { owner, id }`, one at a time, Select at every start;
  - each group's active cursor beside it, for the run;
  - whether A is held, the held `pan`, which takes a press over every cursor and photo mode.

  Choosing a photo mode's cursor asks for its photo mode (`Mode::asked_mode`), which the app sends as its button's `On` (`App::follow_chosen_cursor`), unless it is on already. The cursor is chosen when the mirror's `PhotoMode` fact shows its photo mode on, whatever its kind (`photo_modes::Mirror`, what the app asked shown until the fact answers it). It is Select when the fact shows it off, unless the person's own choice turned it off, which keeps that cursor (another picker's, Crop's). So the well and the photo mode never disagree. `Event::Picker` stays the pickers' readings. `cursors::Mode` is the cursor state, not a photo mode.
- **`CursorOwner::pointer`** (planned, Phase 3, with Copy and apply; decision 130): `fn pointer(&self, cursor: &str, surface: Surface, keys: Modifiers, cx: &Context) -> Pointer`. It is the pointer a cursor shows over the Viewer or the Browser, by default the arrow, or, where `ready` says it cannot act, its own pointer with the cannot badge once that art exists, else `NotAllowed`. The app's `cursors` module asks for it through `apertrust_ui::pointer::request` once a frame. Until then the cursors' pointers are asked for where their gestures are read.
- **The Viewer** reads a press as the chosen cursor's gestures allow (`Mode::press`):
  - a picker's while one is on, from either door, from `pickers.rs`;
  - an Adjust photo mode's as its declaration's gestures, sent as `PhotoModeCommand::Gesture`, and its marks drawn from the `PhotoMode` fact, with no code of its tool's (`photo_modes/adjust.rs`);
  - an action cursor's click, `Press::Action`, which runs its action through `App::tool_action` as its button does (`App::action_cursor_on_photo`, the click read by `cursors::on_photo` with the pickers' threshold, `pickers::dragging`, off the Viewer's own background response, so the photo's menu keeps its right-click), its drag the built pan;
  - Select's drag, and A held's, the built pan, Select's on a mark moving it once it has marks.

  The Browser takes cursors with Copy and apply.

### Actions and words

- **Each cursor is an action** generated as the app starts, as a tool's buttons are (decision 91), of decision 98's `hold` kind: `on` chooses it (its default effect, what its key, its face and its menu items run), `hold` borrows it while held, `off` chooses Select, `toggle` chooses it or, chosen already, Select. A photo mode's cursor's `on` sends its photo mode's `On`, its `off` sends `Off`.
  - A tool's: `tool-<tool>-cursor-<cursor>`, under its tool in the actions tree, `tool-white_balance-cursor-spot` on K.
  - The others': `cursor-<id>`, the app's under Photos, `cursor-select` on Esc, layers' and retouch's under `<blending>`. A held is no cursor's action but the held `pan`, as H's `peek` is ([Keys](#keys)).
- **The words,** in Fluent:
  - **A picker cursor's name** is its picker's label on the photo's area or point (`pickers::label`, `picker-area-label`): the tool's title, "White Balance", or where the tool has several pickers "Colour Balance · Global hue", the middle dot. One function (`cursors::tool_name`) serves the well's list, its tooltip and the announcements, so they always match, and it has no message of its own. The viewer bar words its own, `pickers::bar_words`: the picker's name, or what a pick will do where its words follow a setting, "Exposure · Make an area middle grey".
  - **A Pick cursor that is no picker's,** the Tone Equalizer's Adjust on the photo, is named by its tool's title, "Tone Equalizer". Its button on the tool's page keeps its own `tool-<tool>-cursor-<cursor>`, "Adjust on the photo".
  - **A cursor of any other group** is named by that message ("Freehand rotation").
  - **How to use any of them** is `tool-<tool>-cursor-<cursor>-how`, or, where its picker's words follow a setting (`Picker::words_by`), the picker's own. The others' are `cursor-<id>` and `cursor-<id>-how`.
  - **A group's name** is `cursor-group-<group>`, for its chevron.
  - The tooltip reads "Name · key — how", "Click again for amounts" added where a cursor has them.

### What a script sees

Nothing new: a cursor is interface state, and its gestures send the commands their owners send. A script turns a picker on with `On` and moves it with `Area`, as the app does from both doors, or picks once with `PhotoModeCommand::Once` ([session-protocol.md](session-protocol.md#commands)). It applies an edit with Apply edit's command and, with layers, adds a mask part with the layers' commands. An MCP tool does the same through the session protocol.

### Against darktable

| darktable at the reference release | Apertrust | Why |
| --- | --- | --- |
| No cursors: each module's picker button, the mask manager's and each module's drawn-mask buttons | A well of cursors on the Toolbar, beside the same buttons | One place to choose what a press does, for every owner, as commercial raw editors offer; the buttons kept as darktable's |
| A drag on the photo pans it unless a module takes it; A held forces the pan | The same: Select's drag pans unless it starts on a mark, and a picker or an Adjust photo mode on takes the drag; A held forces the pan under every cursor; scroll pans | darktable's gesture kept; the pointer shows whether a press moves a mark or the view |
| A picker turned on only by its button, live while on | Also by its cursor in the well, the same `On`, the cursor chosen exactly while the picker is on; the Tools panel left as it is | One place showing what a press on the photo does; the picker itself darktable's |
| A module with focus draws its controls on the photo and changes what its pipe shows, rotate and perspective's photo uncropped | An Adjust photo mode on does, by its cursor or its button, Freehand rotation the first, with no toggle of its own, its view declared with it (decision 124) | What a press does and what the photo shows are one choice, made in one place |
| Turning a picker on gives its module focus; the picker ends as the module loses it | No focused tool: from the well, the Tools panel left as it is; the picker ends when another tool's control changes, another cursor is chosen, an Adjust photo mode's among them, or its own section is collapsed | A cursor is a quick action; the area's label and the pointer's badge say whose picker it is |

### Where the code lives

| Part | Where |
| --- | --- |
| `CursorDef`, `CursorGroup`, `CursorGroupDef`, `Gesture`, `Surface`, `ToolCursor`, `ToolDefinition::cursors` and their checks | `apertrust-tools`' `definition`, a `cursor` module |
| White Balance's, Exposure's, Colour Calibration's and Colour Balance's cursors | `apertrust-tools`, each tool's file |
| `Region::pressed` | `apertrust-tools`' `pick` |
| `PhotoModeCommand::Once`, for scripts, the MCP and assistants | The engine's `picker` module and `session/pickers.rs` |
| The well, its faces, chevrons, lists and amounts | `apertrust-ui`'s components, in the gallery |
| The well's place on the Toolbar and the narrowing with it | `apertrust-ui`'s `Toolbar::cursors` |
| `CursorOwner`, the registry, the mode, the app's own cursors, the tools' owner and the well's words | The app's `cursors` module |
| A picker cursor's `On`, sent as its button's is | `App::follow_chosen_cursor`, through `Change::PhotoMode` |
| The gestures and the pointer over the photo | The pan's the Viewer's (`pan_photo`); a picker's, its crosshair and badge included, in `pickers.rs` |
| The overlay's badge, the fallback, and the area's label | `apertrust-ui`'s `overlay` (`Overlay::mark_label`, `icon` and `badge`), drawn by `pickers.rs` |
| Every pointer a cursor asks for, by its meaning, and the badge in the pointer | `apertrust_ui::pointer`, settled once a frame by the app's `pointers.rs` (decision 130; the hands' art on Windows and the pickers' and Geometry cursors' pointers built, the rest planned) |
| The cursor actions | The app's actions, generated as tools' actions are (`actions::registry::cursor_actions`) |
| `[cursors.<group>]` | `data/settings.schema.toml` |

No new crate.

### Tests

- **The tools** (built):
  - each refusal of the check, a picker cursor's gestures among them, and a cursor for a picker that writes no control taken (`definition/cursor/tests.rs`), and a utility's cursor refused (`utility/tests.rs`);
  - a cursor's words, its name and, unless its picker's words follow a setting, how (`messages/tests.rs`);
  - White Balance's, Exposure's two, Colour Calibration's and Colour Balance's four hue pickers' cursors, each naming its picker and with an icon of its own, every cursor's icon one `apertrust-ui` has and no key on two cursors (`tests/builtin.rs`);
  - every cursor's words in en-GB with the rest of a definition's.
- **`Region::pressed`** against darktable's new box restated (`darkroom.c:4064-4073`), clamped at each edge, and the app's press on the photo with a picker on making the same area.
- **The session:** `Once`'s tests, listed with it ([pickers.md](pickers.md#tests)); nothing in the app sends it.
- **The design system** (`crates/ui/tests`):
  - the well's states in each theme;
  - a face's click and a chevron's;
  - the list's items with their cursors' icons, checks and settings;
  - the keys inside the well;
  - the AccessKit tree;
  - snapshots of Phase 2's well and of every group, dark and light.
- **The app** (built):
  - the registry's groups and its refusals, the mode at start and each group's active cursor, a picker cursor chosen asking for its picker once and chosen only as it turns on (`cursors/tests.rs`);
  - Select's drag panning as the built drag does, A held panning under every cursor, over a picker on too, and a picker on taking the photo from every cursor otherwise (`Mode::press`, `tests/panning.rs`);
  - the reason a picker cursor cannot act (photo opening, tool hidden, no reference);
  - Select at start, and each cursor chosen from its face, its group's list and its key, K White Balance's;
  - Esc back to Select only where nothing focused keeps it, the well disabled with its reason and no key choosing without a photo;
  - a picker cursor's face, list item and key sending its picker's `On`, its key again leaving it on and its face again sending `Off`, nothing else sent; Exposure's Reference cursor turning its picker on as its button does; one that cannot act sending nothing; each face's tooltip, Exposure's following Picker target (`tests/cursor_well.rs`);
  - an old `cursors.pick.show_last` left in the settings file (`settings/tests.rs`).

  The Toolbar with the well: its presses reported, never moving the window, its fold widths in every language and 24 points of empty panel down to 500, both platforms, and snapshots in the dark and the light theme (`crates/ui/tests/shell.rs`). Select's drag on a mark moving it comes with the first marks it takes, stored samples (79.14).
- **With 104.5** (built):
  - the mode following the picker on, a picker turned on by its button choosing its cursor;
  - each turn-off returning the well to Select, or to the cursor the person chose, and a second press on the face ending it (`cursors/tests.rs`);
  - what turns a picker off and each turn-off said with its reason (`cursors/tests.rs`);
  - the well following the picker, its face pressed again, another cursor chosen ending it;
  - Esc turning a picker off from a slider but not from a typed field's first;
  - A held panning over a picker and giving it back, a face disabled with its reason never chosen by its key, and no section opened or scrolled to (`tests/cursor_well.rs`);
  - the crosshair, the diagonal resize pointer over a corner and A held taking the pointer (`pickers/tests.rs`);
  - a move through the history turning off the picker of the tool it changes (the session's `pickers.rs`).
- **With 104.7** (built): the badge and the area's label, as [pickers.md](pickers.md#tests) lists them.
- **A picker turned on from the well** is the one its button turns on, the same `On`. So the live picker's tests cover it from either door: a drag, a right-click's reset and Delete's (the app's `pickers/tests.rs`), and a drag's one step and its Undo (the session's `pickers.rs`).
- **With Freehand rotation** (built):
  - its button and its cursor each sending one `On`, and `Off` pressed again, lit and chosen exactly while the `PhotoMode` fact shows it on, a script's `On` included;
  - Esc ending it but for a typed field's first, another cursor or a picker ending it;
  - another tool's control, its section collapsing and another photo leaving it on, with snapshots of the well's Geometry group, dark and light (`tests/freehand_rotation.rs`);
  - its turning on and off said without a picker's reasons (`cursors/tests.rs`).
- **With Straighten** (drawn disabled until built): its cursor the Geometry list's second line, disabled with its reason, never ready, and choosing it, by its line or a key, writes nothing and turns no photo mode on (`tests/straighten.rs`, `cursors/tests.rs`).
- **With Orientation's turns** (built): the Geometry list's order, Freehand rotation, Straighten, then the four turns; each turn, with Crop off, on and a portrait crop, chosen from its line as the face sending nothing, each click on the photo sending what its panel button sends, a second click turning again; a press that moves past 6 points sending nothing, a secondary click, a press that began just outside the photo and a click with A held sending nothing, and a click that only closes Geometry's list or the photo's menu sending nothing; a press held through a switch to another photo sending nothing on its release; Esc choosing Select; the turn disabled with its reason on a photo open for viewing only and with Orientation hidden, a click then sending nothing; the pointer over the photo with the system's pointers alone (`tests/turn_cursors.rs`), and each of the six Geometry cursors' pointer in each state the photo can be in: its icon where it can act, the overlay's badge by the arrow with no art, `NotAllowed` where a turn cannot run, Freehand rotation's `Move` over a crop area and its crosshair during a right-drag, none in Touch mode for Freehand rotation, and none for Straighten (`tests/geometry_pointers.rs`); a turn's press read as `Press::Action`, A held panning over it (`cursors/tests.rs`); and the check's refusals of an action cursor and of a well item with no cursor of its tool in its group or with one face (`definition/cursor/tests.rs`).
- **With decision 105** (planned): the cursors' Click and Area split at 6 points by distance alone, as [pickers.md](pickers.md#tests) lists the pickers' gestures.
- **With decision 130** (the hands, the pickers' pointers and the Geometry cursors' built; the rest planned): each cursor's pointer as the table above has it. It runs through the app's real frame under a Windows, a Wayland and a Mac environment, whatever the host:
  - the hands an image on Windows and the system's elsewhere;
  - a picker's icon pointer and no overlay badge on Windows and Wayland, and on the Mac through its route;
  - for each of the nine picker cursors, over the photo (`tests/picker_pointers.rs`): its icon as the image with `Crosshair` as its shape, the crosshair alone while a new area is drawn, each corner's diagonal resize pointer over it and while it is dragged, the hands with A held, the overlay's badge where no art is drawn and in Touch mode;
  - with no art, the overlay's badge at the system pointer's size.

  Built, in `tests/pointers.rs` ([gui.md](gui.md#pointers-tests)). `CursorOwner::pointer`'s default and Copy and apply's come with it.

### The plan

Phase 2, one pull request each, each reviewed before the next that needs it:

| # | Delivers | Touches | Out of scope |
| --- | --- | --- | --- |
| 104.1 | Built: `PhotoModeCommand::Once` and `Region::pressed`, with their tests (79.17) | tools, engine | the app |
| 104.2 | Built: `CursorDef`, `CursorGroup`, `CursorGroupDef`, `Gesture`, `Surface`, `ToolCursor`, `ToolDefinition::cursors` and the check; White Balance's and Exposure's cursors and their words in every language; Colour Calibration's with its pick (79.9) | tools | the app |
| 104.3 | Built: the well in the design system, faces, chevrons, states, the list with its settings, keys and AccessKit, in the gallery with snapshots | ui | amounts, the app |
| 104.4 | Built: the app: the mode, the registry, `CursorOwner`, Select, the tools' owner; the pointers over the photo; the well on the Toolbar between two flexible spaces and the narrowing with it; the cursor actions with Esc and K, and the held `pan` on A | app, ui's Toolbar | the toolbar's list, holds on one key, Copy and apply |
| 104.5 | Built: the well shows the picker that is on: the mode follows the picker on, from the mirror's `PhotoMode` fact, a picker with a cursor turned on by its button choosing that cursor and its turning off choosing Select, or the cursor the person chose; Esc turning a picker off wherever the focus is; A held panning over a picker; the crosshair over the photo while one is on; on and off announced, with the reason; "Right-click resets the area." in the viewer bar's words | app, ui's messages | the cursors' own commands, the label, the badge |
| 104.6 | Built: the picker cursor as a door: its face, list item and key sending `On` and `Off`, never `Once`; a face disabled with its reason where its picker cannot turn on; Exposure's `reference` cursor and its icon; the check taking a cursor for a picker that writes no control, and a picker cursor declaring no gestures; no picker cursor gestures of its own on the photo, no last pick's mark and no Show the last pick in the settings schema | app, tools, ui's icons, settings schema | the engine, the label, the badge |
| 104.7 | Built: the label on the area, `picker-area-label`, with its placement and fallbacks, and the pointer's badge, `Overlay::icon`, in the design system with snapshots and in the app | ui, app | the badge in the pointer image (decision 130's 130.3) |
| 104.8 | The Colour picker's group, with the Colour picker tool (79.16): `CursorGroup::ColourPicker` after Pick, its cursor `cursor-colour` on Shift+K with its icon `pick-colour`, Start as in the settings schema, its owner in the app's `colour_picker` module, the well's measures and fold widths with it | tools, app, ui's icons, settings schema | the engine |

**Later, with their features:**

- each other tool's main pickers' cursors with its pick in the app (79.11 to 79.13);
- Phase 3: a key's tap and hold with decision 98's dispatcher, a picker cursor's key held turning its picker on while held, and Copy and apply with Copy Parts and the Browser's selection;
- the Colour readout with the Colour picker tool (79.16);
- the Geometry group's other cursors, the structure cursors with Rotate and Perspective's 0.2 follow-up (#526; decisions 107 and 124, [Photo modes](#photo-modes)) and Straighten's photo mode, the automatic straightening, whose cursor is drawn disabled until then; Freehand rotation's and Orientation's four turns' are built, Crop's in its group of its own;
- Phase 4: the Mask and Retouch groups with layers, their settings, amounts with `[` and `]`, their keys and the Layers section's buttons sharing their state;
- Annotate with its own decision.

Each cursor's pointer comes with it, on decision 130's API ([gui.md](gui.md#every-pointer)).

### Open questions

- **Scroll over the photo with a mask or retouch cursor:** it pans, as with every cursor but an Adjust photo mode's that takes the scroll (decision 139). Whether it changes the brush's size instead, as `[` and `]` do, is settled with masks in Phase 4. Meanwhile there are no such cursors.
- **A mask cursor with no layer to draw on:** whether a press makes a new layer or the cursor cannot act, saying so, is settled with layers. Meanwhile there is none.
- [x] **The Colour picker's cursor:** settled by decision 104, a group of its own after Pick, the second door to the Colour picker's own picker. A click picks a point for the live sample and a drag an area (decision 105), and stored samples are added by the Colour picker tool's Add sample ([The groups](#the-groups)).
- **Loupe's home** (decision 107): the structure cursors' loupe setting, Off, 1.5×, 2× or 4×, 2× by default, an app setting never in the edit. It is a row of Rotate and Perspective or a setting of the Geometry group ([Group settings](#group-settings)). It is settled with the 0.2 follow-up.
- **A structure cursor's reset without a right-click** (decision 94, rule 3): a key, as Delete resets a picker's area, a viewer bar item or a menu item; settled with the 0.2 follow-up's design.
- **What Select selects:** stored samples' marks (79.14) and a mask's shapes (Phase 4) are its first, settled with them; a picker's area is the picker's alone, gone once Select is chosen. Meanwhile Select's click does nothing on empty photo and its drag pans a zoomed photo.
- **Retouch's photo modes:** whether Heal and Clone are Mask photo modes drawing a retouch layer's spots or a kind of their own, and what a mask shape declares as its gestures and view. These are settled with layers and retouch's port in Phase 4 (decision 124). Meanwhile there are none.
