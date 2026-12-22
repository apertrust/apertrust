# 0104. Cursors: one chosen at a time, in a well on the Toolbar

## Context

A press on the photo can mean many things:

- pan a zoomed photo;
- pick a neutral area for White Balance;
- set Exposure from an area;
- paint a mask;
- heal a spot;
- mark the photo with a note;
- apply one photo's edit to another.

darktable at the reference release has no shared way to choose between them. Its pickers are turned on from each module's picker button. Its masks are drawn from the mask manager and each module's drawn-mask buttons. A drag pans unless a module takes it. A quick pick could also be an item in the photo's right-click menu, "Set White Balance from Here". That needs a pick at one point as one completed change, an open question of [0091](0091-context-menus-places-and-tools-items-as-actions.md).

The question is how a person chooses what a press on the photo does. It covers pickers now, and masks, retouch, annotations and copying edits later. It needs one API every owner uses, without changing darktable's own picker button and without the engine learning anything new. For pickers it is also how a cursor relates to the tool's own picker. darktable's picker is live while it is on and ends on many triggers. A cursor that picked on its own terms would give one tool's picking two models, two looks and two lifetimes. It is product scope darktable does not cover ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)). It sits on the Toolbar ([0092](0092-the-toolbar.md)), with keys after darktable ([0098](0098-actions-and-shortcuts-after-darktable.md)) and the picker commands of [0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md).

## Decision

**One cursor is chosen at a time; it decides what a press on the photo does.** Select and the later groups' cursors stay chosen until another is chosen. **A picker cursor is a second door to its tool's picker,** darktable's as [0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md) has it: choosing it sends the same `PhotoModeCommand::On` as pressing the tool's picker button, and it is chosen exactly while that picker is on. The cursors sit in one sunken well on the Toolbar, one button per group. Cursors are an additional speed-up, never the single way to a feature: tools keep their own buttons. The design in full, with its measures, words, keys, API and plan, is [cursors.md](../cursors.md). Built in Phase 2:

- the one-shot pick (104.1);
- the tools' declarations with White Balance's and Exposure's picker cursors (104.2);
- Colour Calibration's and Colour Balance's four with their picks (79.9 and 79.10);
- the well in the design system (104.3);
- the app's Select and Pick on the Toolbar (104.4);
- the well showing the picker that is on (104.5);
- the picker cursors as doors to `On`, Exposure's reference picker's among them (104.6);
- the label on the area with the pointer's badge (104.7).

The rest comes with its feature.

### The groups

In the well's order, each a group of its own even with one cursor:

| Group | Cursors | A press | When |
| --- | --- | --- | --- |
| Select | Select, the default at every start and Esc's target | A click selects a mark on the photo, a click on empty photo doing nothing; a drag that starts on a mark moves it, one that starts off a mark pans a zoomed photo, darktable's drag-to-pan, so until Select has marks every drag on a zoomed photo pans; on a touch screen a one-finger drag pans | Phase 2; marks to select come with stored samples and masks |
| Pick | White Balance, Exposure, Colour Calibration (built with its pick, 79.9), Colour Balance's four hue pickers (built with its pick, 79.10); each other tool's main pickers as its pick is built in the app, its advanced pickers none | Choosing one turns its tool's picker on, which applies at once from the area the picker holds; a click or drag is then that picker's, live, as darktable's | Phase 2 |
| Colour picker | Colour picker | Choosing it turns the Colour picker's own picker on, as a point or an area as its Start as says, at that kind's place the picker holds; a click or drag is then that picker's, live, moving the live sample, which writes nothing | Phase 2, with the Colour picker (79.16) |
| Crop | Crop | Choosing it turns Crop's frame on, the photo mode `crop`; its list holds Crop's own choices and actions ([0161](0161-a-cursor-groups-list-holds-its-tools-own-choices-and-actions.md)) | Phase 2, with Crop's port |
| Geometry | Freehand rotation, Straighten, Orientation's four turns, then the structure cursors Vertical, Horizontal and Rectangle | Choosing one turns its Adjust photo mode on ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md), [0107](0107-packed-lines-one-line-row-with-end-items.md)); a turn's cursor turns the photo once at each click on it ([0161](0161-a-cursor-groups-list-holds-its-tools-own-choices-and-actions.md)) | Freehand rotation and the four turns built, Straighten, the automatic straightening, drawn disabled until built, the structure cursors planned |
| Mask | Brush, Linear gradient, Radial gradient, AI object, Path | The chosen layer's mask, one step a stroke or shape ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)) | Phase 4 |
| Retouch | Heal, Clone | Spots on a retouch layer | Phase 4 |
| Annotate | Pen, Arrow, Text | A note on the photo | Later, its own decision |
| Copy and apply | Copy and apply | A click on a photo, in the Viewer or on a thumbnail, applies the copied edit; Alt-click copies | Phase 3, with Copy Parts |

- **Scroll and the trackpad pan** a zoomed photo with every cursor. The exception is over the photo while an Adjust photo mode that takes the scroll is on, the Tone Equalizer's Adjust on the photo first. Its plain and Shift scroll are its own, and Ctrl+scroll still zooms ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)). A drag with A held pans under every cursor, over a picker or an Adjust photo mode on too. This is darktable's force-pan. A held is the held action `pan`, with no cursor, borrowing none and lighting no face. On release the picker or photo mode still on has the photo again. A picker or an Adjust photo mode on takes a drag, unless A is held. Scroll with a mask or retouch cursor is provisional until masks are built.
- **What a cursor does is in its tooltip,** "White Balance · K — click a neutral area, or drag one". The viewer bar carries no help line of the cursors' own, only a picker's words while it is on (decision 79). The pointer takes the cursor's shape over the photo. Select's is the open hand over a photo that can move, the closed hand while dragging, the move pointer over a mark it can move and the arrow at Fit ([0130](0130-pointers-the-systems-shapes-first-apertrusts-art-where-none-fits.md)).
- **A picker cursor whose picker cannot turn on** is never chosen. Its face and list item are disabled with the reason, as its picker button is. Such a picker is one of these: the photo not live or open for viewing only; a tool hidden from the view by `Hide`, for H's planned peek; Exposure's picker toward a reference with none set. **Another cursor that cannot act** stays chosen, its accent kept. A press does nothing. The pointer over the photo is its own with the cannot badge once that art exists, and the not-allowed one until then (decision 130). The tooltip says why. With no photo shown the whole well is disabled, the chosen face dimming with it, as any disabled control.

### The well

- **One toolbar item, `cursors`,** a part of the Toolbar's ([0092](0092-the-toolbar.md)), between two flexible spaces after Redo, first of the middle group with the jobs spinner and the save state: `… undo, redo, flexible-space, cursors, jobs, assistant, save-state, flexible-space, guides, space, copy-edit, apply-edit`. It never folds; the actions fold before it. Where a workspace's list leaves `cursors` out, the well is not drawn, and every cursor with a key keeps it.
- **A `sunken` track** 30 points high, `radius_large`, 2 by 4 points of padding, its buttons `spacing.s` apart; client area, so a double-click on it never maximises the window.
- **One button per group, two targets, no plates** at rest, under the pointer or chosen ([0081](0081-icon-only-buttons-draw-no-plates-on-is-the-filled-icon.md)). The face, 22 by 26 points with its 16-point icon at its end, chooses the group's active cursor. The chevron, 11 by 26 right against it, opens the group's list. A group of one with no settings, Select, is one face 24 points wide with no chevron.
- **The chosen cursor's icon is in `accent_text`,** its stroke a quarter heavier than the outline (`STROKE_HEAVY`). A cursor other than a picker's keeps that look while it cannot act now, its reason as tooltip, but dims with the whole well while no photo is shown. Under the pointer an icon lifts to `text_strong`. A cursor not chosen that cannot act now is drawn disabled, `text_disabled`. The focus ring is on one target. A tool's picker button shows its cursor's icon, the plain pipette where its picker has no cursor of its own. On, it is in the accent too, by the filled pipette where it has one, else that icon in `accent_text`, as any toggle that is on ([0081](0081-icon-only-buttons-draw-no-plates-on-is-the-filled-icon.md)).
- **The list** (the popup service, [0040](0040-popup-menus-native-on-the-mac-drawn-elsewhere.md)) holds the group's cursors with their keys, a check on the active one. Choosing one makes it active and chosen. Under a line come the group's own settings, the toggles and choices its cursors share. They are app settings in `settings.toml`'s `[cursors.<group>]`, never history. Pick has none. A tool's own choices and actions may follow the cursors too, which write the edit as its panel's controls do ([0161](0161-a-cursor-groups-list-holds-its-tools-own-choices-and-actions.md)). Each later group's settings are chosen with that group: Copy and apply's in Phase 3, Mask's and Retouch's with Phase 4, Annotate's with its decision.
- **Amounts** (a brush's size, hardness, flow) are no list items: a second click on the chosen face opens them as slider rows, a 4-point triangle marking a face whose cursor has them; `[` and `]` change the size.

### Keys

| Cursor | Default |
| --- | --- |
| Select | Esc, where nothing focused keeps it |
| White Balance | K |
| Exposure | None |
| Colour picker | Shift+K |
| Mask and retouch cursors | Chosen with Phase 4 |

- **A cursor's key, tapped, chooses it and it stays.** A picker cursor's key turns its picker on, and it stays on until the picker turns off. Held, a cursor's key borrows the cursor until released, the one before returning. A picker cursor's key turns its picker on while held and off on release. But it leaves on a picker already on before, the pick it made kept. Held while its picker is already on, it changes nothing and leaves the picker on at release (Phase 3, with decision 98's dispatcher; Phase 2 has taps). Space stays Next Photo.
- **A, held, is no cursor's key:** it runs the held action `pan`, decision 98's hold kind, as H's `peek` is, darktable's force-pan; it borrows no cursor and lights no face.
- **Esc chooses Select,** where no focused widget keeps it. While a photo mode is on, a picker or an Adjust photo mode such as Freehand rotation ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)), Esc turns it off and chooses Select wherever the focus is. Only a field being typed in (Find Tool…'s search among them) or an open list keeps the first Esc. During an Adjust photo mode's drag, Esc gives up the drag instead.
- **Each cursor is an action** of the `hold` kind ([0098](0098-actions-and-shortcuts-after-darktable.md)): `on` chooses it, a picker cursor's sending its picker's `On`; `hold` borrows it; `off` chooses Select, a picker cursor's sending `Off`; `toggle` chooses it or, chosen, Select. A tool's is `tool-<tool>-cursor-<cursor>`, the others' `cursor-<id>`.

### One picker, two doors

- **A tool's picker button is darktable's, unchanged:** on, the first reading applied at once from the area the picker holds, live readings as the area moves, off. Its cursor in the well is the second door to the same picker. Its face, its list item and its key send the same `On`. A click or a drag on the photo is then the live picker's, as darktable's ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)), by the gesture rules of [0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md) (planned).
- **One state, shown together:** the picker cursor is chosen exactly while its picker is on, whichever door turned it on, the button on too. The picker turns off for any of darktable's reasons:
  - another picker turned on;
  - a change to its tool other than its own picks, unless the picker is darktable's keep-active;
  - Undo, Redo or a move through history that changes its tool;
  - its tool turning off;
  - another tool's control changing;
  - its own tool's section collapsed in the Tools panel;
  - another photo or the photo closing;
  - the button or the face pressed again;
  - Esc;
  - Select or another cursor chosen, in the well or by an Adjust photo mode's button ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).

  Holding A only pans: the picker stays on and its cursor's face stays lit throughout. When the picker turns off, three things happen in the same frame:
  - The well shows the cursor of the picker now on where another picker turned on and has one, else the cursor the person chose, else Select.
  - The area goes.
  - Screen readers hear it politely, with the reason where the person did not ask ("Exposure off: another photo").
- **A tool's main pickers each have a cursor** in Pick once its tool's pick is built in the app, so the well shows the picker that is on. **Its advanced pickers have none,** and the well does not follow them. While one is on, the well keeps the cursor the person chose, or Select, and no generic Pick face stands in. Where an Adjust photo mode's cursor was chosen, the well chooses Select, since one photo mode is on at a time, a picker or an Adjust one ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)). Colour Balance's White point and Contrast pivot pickers, in its Tonal ranges group, are the first advanced ones. Its four hue pickers are main. The tool declares which pickers get a cursor, in `ToolDefinition::cursors`. **One tool's cursors may share an icon,** each named for its picker. The area's label and the cursor's name say which picker it is. Colour Balance's four hue pickers have one icon each: the pipette with a disc whose fill says the tones.
- **Choosing a picker cursor neither scrolls nor opens the Tools panel:** a cursor is a quick action. The picker's area carries a small label naming its tool. Where the tool has several pickers a person can turn on, the label names the picker too ("Exposure · Reference"). A name that repeats the tool's is said once ("Exposure"). Over the photo the pointer is the precise pointer with the cursor's icon as its badge (planned, [0130](0130-pointers-the-systems-shapes-first-apertrusts-art-where-none-fits.md)). The overlay draws the badge only where no pointer image can be made, and everywhere until then. Apertrust has no focused tool, so darktable's rule that a picker ends as its module loses focus becomes this. The picker turns off when another tool's control changes, or when its own tool's section is collapsed in the Tools panel, whichever door turned it on. It also turns off as another cursor is chosen, an Adjust photo mode's among them ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).
- **A right-click on the photo while a picker is on is the picker's.** On a stored sample of a kind the picker takes, while samples are shown on the photo, it loads that sample (planned, 79.14). Elsewhere, with an area, it resets the area, as darktable's does, the viewer bar naming it and Delete its key. The photo's menu ([0091](0091-context-menus-places-and-tools-items-as-actions.md)) does not open then.
- **No series across photos:** another photo ends the picker, as darktable's does. Its area is kept. So the next photo (Space or →, from anywhere but the picker's focused area, whose keys move it), then the cursor's key, picks the same place on it at once.
- **The Colour picker's own picker has a group of its own,** after Pick, which keeps the tools' pickers, those that change the edit: one cursor, Colour picker (`cursor-colour`, on Shift+K, its icon `pick-colour`). It is the second door to the picker the Colour picker's header button turns on, with the same model and lifetime, chosen exactly while that picker is on. Its group setting is Start as, Point or Area (`cursors.colour_picker.start`), Point by default as darktable's plain click on its button. Start as always decides the kind it turns on as, the `area` of its `On`. The picker takes that kind's last place this session, else darktable's default, as every `On` does. On the photo a click then picks a point and a drag an area, with no switch ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md), planned). Its Restrict the scopes keeps it on when another tool's control changes; collapsing its own section turns it off, as for every picker. Screen readers hear its face as a radio button, "Colour picker, Shift+K", checked while the picker is on, and "Colour picker on" and "Colour picker off" with the reason, as for every picker. Planned with the Colour picker tool (79.16).
- **`PhotoModeCommand::Once` stays** for scripts, the MCP and assistants; the app's cursors no longer send it (104.6).
- **The Layers section's mask and retouch buttons stay** (Phase 4) and share one state with the cursors: pressing a mask button chooses its cursor, which the well shows, and choosing the cursor shows the button on.
- **No "Set … from Here" items** in the photo's menu: a picker cursor's key turns the picker on at the area it holds, and a click or a drag there picks.

### The API

Cursors are the app's. The engine, the session protocol, the CLI and MCP never hear of them: a cursor turns a finished gesture into commands its owner already has.

- **In `apertrust-tools`, data only:**
  - `CursorDef { id, group, icon, key, order, gestures, surfaces, options }`.
  - `CursorGroup` (Select, Pick, ColourPicker, Crop, Geometry, Mask, Retouch, Annotate, CopyApply, in the well's order; ColourPicker planned).
  - `CursorGroupDef { group, settings }`, `Gesture` and `Surface`.
  - `ToolDefinition::cursors: &'static [ToolCursor]`, with `ToolCursor { cursor, does, unported }`, `does` a `CursorDoes::Mode` or `CursorDoes::Action`. A tool's picker cursor names one of its main pickers. An Adjust photo mode's cursor names one of its Adjust photo modes in Crop or Geometry ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)), or in Pick for one that reads ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)). An action cursor names one of its tool's actions, in Crop or Geometry, each click on the photo running it once as its button does, Orientation's four turns ([0161](0161-a-cursor-groups-list-holds-its-tools-own-choices-and-actions.md)).
  - An icon of its tool's own, which that tool's cursors may share, so the Pick face and the pointer's badge show whose picker is on (`pick-white-balance`, `pick-exposure`, `pick-colour-balance-global`). It is in Pick alone.

  All of it is data, as `menus` and `toolbar` are ([0091](0091-context-menus-places-and-tools-items-as-actions.md), [0092](0092-the-toolbar.md), [0093](0093-one-tool-model-processing-tools-and-utility-tools.md)). A picker cursor declares no gestures of its own: its picker's kinds decide what a press does.
- **In the app:**
  - `CursorInput` (a click, an area, a shape, a stroke, points, a photo, in the photo's coordinates with the keys held).
  - One trait, `CursorOwner`, for every owner but a tool (the app's Select and Copy and apply; layers and masks; retouch; annotations). It holds its cursors and group settings, whether a press can act now and why not, a gesture's live preview, and its finished commands.
  - One built-in owner for every tool's cursor.
  - The Colour picker utility's cursor and its Start as, through a `CursorOwner` of the app's Colour picker (planned, 79.16). A `ToolCursor` names a tool's picker, and a utility declares no cursors in its `UtilityDefinition`.
  - The mode, `Cursor { owner, id }`, Select at every start, never saved.
- **A picker cursor sends its picker's `On` and `Off`** ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)), with the tool's picker settings and the channel it shows. The mode reads whether it is chosen from the mirror's `PhotoMode` fact, for every kind ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)), so the two can never disagree. The presses on the photo are the picker's own commands, one step a drag, as decision 79 makes them.

## Options considered

- **"Set … from Here" items in the photo's right-click menu,** a one-shot pick at the point clicked. It has no way to pick by a drag. The pick is hidden behind a right-click no touch or keyboard user makes first. A series takes two clicks a pick. And it gives nothing for masks, retouch or copying edits.
- **Each feature its own mode in its own place** (pickers in their tools, masks in the Layers section, annotations in a bar of their own). That gives several modes that can clash over one press, no shared keys, and each new feature inventing how its mode is chosen and shown.
- **Every cursor its own segment in the well,** none behind a list. The well would reach about 356 points with Phase 4's cursors and fold, some cursors moving into a menu at the end. So a cursor's place would change with the window's width.
- **The well on the viewer bar:** the viewer bar will carry darktable's view toggles beside Apertrust's own, the layer menu, the values and the zoom, and would overflow at ordinary widths.
- **A help line on the viewer bar** saying what the chosen cursor does: text on screen all the time for what a tooltip says once.
- **A plate behind the chosen cursor:** a filled shape among the Toolbar's plate-free icons; the accent marks what a press on the photo acts with, as amber marks what is chosen elsewhere.
- **Cursors replacing the picker button,** a press on it choosing its cursor: one concept, but darktable's live picker, which the migration mirrors, would go.
- **A picker cursor picking once on its own,** each click or drag one `PhotoModeCommand::Once`, chosen until another cursor is and across photos, beside the tool's live picker. That gives one tool's picking two lifetimes, two looks and two Undo rules, the well's accent showing one while the photo obeyed the other.
- **Both lifetimes kept,** with one indicator and one exit: the clash gone, but still two models to learn for one tool.
- **A sticky one-shot cursor that the picker button chooses:** one model, but a departure from darktable's live picker, whose readings follow the area as it moves.
- **The picker button alone, the picker cursors removed:** darktable's model, with no place on the Toolbar showing what a press on the photo does.
- **A picker kept on across photos:** a reading applied to every photo browsed, a silent edit.
- **The Pick face lit with a plain pipette** for a picker with no cursor: a face the well cannot choose; an advanced picker leaves the well as it was instead.
- **A cursor for every picker,** the advanced ones too: Colour Balance alone would add six to Pick, two of them for the white point and contrast pivot in its Tonal ranges group set rarely, and AgX more; Pick's list would outgrow its use as a quick action. A tool's main pickers have cursors, its advanced ones their buttons alone.
- **An icon of its own for every cursor, as a rule:** a tool's cursors may share one icon, each named for its picker, with the area's label naming the picker. A tool gives its pickers icons of their own only where they are told apart at 16 points, as Colour Balance's four hue pickers are by their discs.
- **Opening and scrolling to the tool's section when its cursor is chosen,** as darktable focuses the module: the Tools panel moving for a quick action; the area's label and the pointer's badge say whose picker it is.
- **The photo's menu on a right-click while picking,** with a Reset Picker Area item: darktable's reset gone from the photo, while the mode is plain to see.
- **The badge drawn by the overlay beside the system crosshair:** it trails the pointer, is sized in the interface's points, and the system crosshair covers the sampled pixel on some themes; kept as the fallback ([0130](0130-pointers-the-systems-shapes-first-apertrusts-art-where-none-fits.md)).
- **The Colour picker's cursor in Pick,** beside the tools' pickers: its picker writes nothing and reads the frame as shown, a different job from the tools'. Pick's face would switch between the two kinds. A group of its own keeps them apart for one face's width more.
- **I for the Colour picker's cursor,** the eyedropper's key in many editors: darktable holds I in the lighttable to show the photos' information; Shift+K is free in darktable's defaults and in Apertrust's map, and sits beside White Balance's K.
- **A cursor ending after one use,** as a menu item's pick does: Copy and apply's series and a mask's strokes would need it chosen again each time.
- **Select panning from every drag, over a mark too:** a drag over a mark would move the view where it should move the mark; Select moves a mark from a drag that starts on it and pans from any other.
- **A Pan cursor beside Select that always pans, over marks too:** its one job beyond Select's is panning over a mark, rare since Select's marks are small stored samples and masks are edited in the Mask photo mode; A held, the scroll and two fingers already pan over one; a face costs width in the well and a concept to learn.
- **Select doing nothing on a drag off a mark:** a dead gesture for the most frequent one on a zoomed photo, worst with one finger on a touch screen. A miss that pans instead of moving a mark costs nothing, no edit and no history step, and the pointer shows which a press will do.
- **A hint in the viewer bar pointing at a Pan cursor:** it teaches a workaround for a gesture that should just work.
- **Space for the held pan:** Space is Next Photo; A is darktable's own key to force panning.
- **Cursors known to the engine:** a mode in the session for what is the interface's; every client already sends the commands a cursor sends.

## Consequences

- **[0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md):** a picker cursor sends `On` and `Off`, no new command. `PhotoModeCommand::Once` and `Region::pressed` (built, 79.17) stay for scripts, the MCP and assistants. Its interface gains the well as a second door, the label on the area, the pointer's badge, Esc wherever the focus is, A held over a picker and the announced turn-offs. Its focus rule becomes another tool's control changing or its own tool's section collapsed, with no focused tool, and another cursor chosen, an Adjust photo mode's among them ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).
- **[0091](0091-context-menus-places-and-tools-items-as-actions.md):** its open question on an item that picks at the pointer is settled: no such item. While a picker is on, a right-click on the photo is the picker's.
- **[0092](0092-the-toolbar.md):** the part `cursors`, one, the whole well, in the default list between two flexible spaces, never folded; a hidden well leaves every cursor with a key reachable by it, and every cursor's work by its tool's own button.
- **[0098](0098-actions-and-shortcuts-after-darktable.md):** the cursor actions' family and kind, a picker cursor's `on` and `off` its picker's `On` and `Off`, the default keys Esc, K and Shift+K, and the held action `pan` on A, no cursor's.
- **[0034](0034-layers-masked-tool-instances-in-a-fixed-order.md):** a mask's parts drawn from the Layers section's buttons or the Mask cursors, one state.
- **[0081](0081-icon-only-buttons-draw-no-plates-on-is-the-filled-icon.md):** a chosen cursor is shown by its icon in `accent_text`, not its filled form. The picker button shows its cursor's icon. When on, it shows the filled pipette in `accent_text` where it has one, else that icon in `accent_text`, as any toggle that is on.
- **The built pan by a drag** is darktable's drag-to-pan: Select's drag pans a zoomed photo, except for one that starts on a mark once Select has marks. A picker or an Adjust photo mode on takes the drag, unless A is held, which pans under every cursor. The scroll and the trackpad's swipe pan, and Ctrl+scroll and the pinch zoom, with every cursor.
- **The code:**
  - `apertrust-tools` gains the declarations and their checks, White Balance's and Exposure's cursors first.
  - `apertrust-ui` gains the well, in the gallery, and the overlay's badge, `Overlay::icon`, with the label's placement.
  - The app gains the mode, the owners, the pointer shapes, the actions and keys and the well on the Toolbar.
  - The built 104.4 picks once with `Once` and keeps Show the last pick (`cursors.pick.show_last`). Steps 104.5 to 104.7 rework it:
    - 104.5: the well following the mirror's `PhotoMode` fact (decision 124), Esc, A held and the crosshair over a picker, and the announcements.
    - 104.6: the cursors sending `On` and `Off`. Their faces are disabled with the reason where the picker cannot turn on. Exposure's `reference` picker is given its cursor, and the check no longer refuses a cursor for a picker that writes no control. The picker cursor's gestures, the last pick's mark and its setting are gone, an old `show_last` key left as an unknown key.
    - 104.7: the label and the badge.
  - 104.8, with 79.16: the Colour picker's group, `CursorGroup::ColourPicker`, its cursor, icon, key and Start as, with the Colour picker tool.
  - The engine is unchanged. No new crate.
- **[0130](0130-pointers-the-systems-shapes-first-apertrusts-art-where-none-fits.md):** every pointer a cursor shows goes through `apertrust_ui::pointer::request`, by its meaning, the app's `pointers` module setting it once a frame; a picker cursor's is the precise pointer with its badge, the overlay's badge the fallback; `CursorOwner::pointer` lets an owner choose its cursor's pointer, with Copy and apply (Phase 3), a cursor that cannot act showing its own pointer with the cannot badge once its art exists, else the not-allowed pointer.
- **The docs:** [cursors.md](../cursors.md) holds the design and its open questions; pickers.md, gui.md, session-protocol.md, history.md, layers.md, crates.md and the roadmap follow it.
