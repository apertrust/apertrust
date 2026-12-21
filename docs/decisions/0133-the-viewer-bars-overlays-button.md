# 0133. The viewer bar's Overlays button

## Context

What is drawn over the photo without changing the edit has no one place. Guides is a Toolbar button with a list of its own beside it ([0092](0092-the-toolbar.md)). The clipping warnings, highlights, shadows and out of gamut, are a second Toolbar button with its own list, J and View › Clipping Warnings, and the Scopes section's corner toggles. Later overlays, the mask overlay and annotations among them, would each want a button of their own. The viewer bar's third photo button had no use before Phase 3's Before and after, which belongs with the Toolbar's actions. The viewer bar holds controls and no status ([0118](0118-notices-over-the-photo-states-where-they-live.md)), and the Toolbar is drawn from the workspace's list (92).

## Decision

**The viewer bar's third photo button is Overlays,** in the place Before and after held, after Show all selected photos and Proof margin, the Map toggle (later) immediately after it. Before and after moves to the Toolbar (planned). The rest is built.

**An overlay** is what is drawn over the photo to inform, never changing the edit and taking no press. Today these are Guides and the highlight, shadow and out of gamut clipping warnings, each with its own state as now (Guides for the run, the clipping warnings in settings' `[scopes]`). Later overlays join with their features (planned). A tool's controls on the photo are not overlays. The active picker's marks, an Adjust photo mode's marks and the guides it draws in its frame by its own setting (`AdjustDef::guides`, [0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)) stay its tool's.

**A split button:** a face and a chevron, the Toolbar's action list's pattern (92, An action's own list) on the viewer bar.

- **The face** shows or hides every overlay at once:
  - while any overlay shows, it hides every one and remembers which it hid;
  - while none shows, it brings back those remembered;
  - while none shows and none is remembered, it opens the list, as the chevron does, so a click never does nothing visible.
  - A click that hides always remembers exactly what it hid, replacing what was remembered; an overlay turned on or off by another door changes nothing remembered until the next hide. The remembered set lives for the app's run, one for the window, and is never saved: after a restart a click with none shown opens the list.
  - It looks on while any overlay shows: the viewer bar's toggle On, the filled icon in `accent_text` ([0081](0081-icon-only-buttons-draw-no-plates-on-is-the-filled-icon.md)).
  - Hiding every overlay is the face's alone: no registry action, no menu item and no key for now, so it is not placeable on the Toolbar. It reports `ViewerBarAction::Overlays`, and the app turns each overlay off or on through that overlay's own action.
- **The icon** is `overlays`, an Apertrust file derived from Lucide's `scan-eye`, an eye inside a viewfinder's four corner marks, naming its source as every icon does, with a filled form for On: the eye filled, its pupil cut out. The eye says shown or hidden, the corners over the photo. A plain eye would read as History's eye on a step, and stacked sheets as the planned layer menu beside it.
- **The chevron** opens the list, hung under the button: the Toolbar list's chevron, `cursor_chevron` wide, as high as the face; in Touch mode 44 points wide. A press opens it, a tap in Touch mode, and Space, Enter or ↓ on the focused chevron; on the Mac a Control-click on it is its own click.
- **The list** is a pull-down through the popup service. Its items show their keys as the zoom menu's entries do. Each item is an overlay with its parts or settings under it, indented one level (a menu item's indentation, as macOS's `NSMenuItem.indentationLevel`; no submenu for the overlay itself):
  1. **Guides** (`guides`, G), checked while on, first since it is used most. Under it, indented, are:
     - **Type: ‹the type in use›** ▸, darktable's ten types, the one in use checked (`guides-grid` to `guides-golden-mean`);
     - **Flip: ‹the flip in use›** ▸, None, Horizontally, Vertically and Both, the one in use checked (`guides-flip-none` to `guides-flip-both`), disabled for a type that takes no flip, as in View › Guides ▸.

     Choosing a type turns Guides on, as everywhere.
  2. A separator.
  3. **Clipping warnings** (`clipping`, J), checked while all three overlays are on, turning all three on or off as View › Clipping Warnings does. Under it, indented, are **Highlights**, **Shadows** and **Out of gamut**, each checked while its overlay is on and setting it alone (`clipping-highlights`, `clipping-shadows`, `clipping-gamut`).
  4. Later overlays, planned, join with their features in order of use: the mask overlay (layers), annotations, the Colour picker's stored samples ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)'s marks on the photo), maybe focus peaking.

  Every item runs the registry action View's item runs, or the Toolbar list's, so the list adds no action of its own. Guides' settings stand under it as its Toolbar list's choices, one level of submenu each. So turning an overlay on or off stays one click, its settings show their value without opening, and the list stays one block per overlay as later ones join.

**Two doors to one state.** Guides keeps its own Toolbar button and list, used often; the list's Guides is the same state. J and View › Clipping Warnings still turn the three clipping warnings on or off together, and the Scopes section's corner toggles highlights and shadows each alone, the same state as the list's items.

**Clipping warnings leaves the Toolbar's default list:** the default becomes `…, flexible-space, guides, space, copy-edit, …`. `clipping` stays one of the app's placeable actions, with its own list as now, so a person can put it back; a workspace's file that holds a list keeps it as it is. It stays reachable by the Overlays list, J and View › Clipping Warnings.

**Menus and keys:** nothing new. The list's items are View's own and the Toolbar list's; each clipping warning alone stays in no menu bar item, as now.

**Disabled** face and chevron together until a photo is live, as View › Clipping Warnings is, and in Map with the other photo toggles.

**Screen readers and focus.** Two stops of the viewer bar's F6 region, after Proof margin and before the Map toggle:
- a toggle button named Overlays, pressed while any overlay shows, its description saying a click hides them all or brings back those hidden;
- a button named Overlays options that opens a menu, expanded while its list is open.

A hide or a bring-back is announced politely, naming the overlays ("Guides and highlights hidden"). No right-click of its own, as the bar's other toggles.

**Touch mode:** the face 44 by 44 and the chevron 44 wide in the 48-point bar; a long press shows the face's tooltip, by the long press's third rule; the list's items are 44 high and slide-to-choose as every list.

**Narrowing:** like the bar's other toggles, it never folds; the picker's words give way first, as now.

## Options considered

- **Keep both overlays as Toolbar buttons and add each later overlay as another.** The Toolbar fills with view toggles that belong over the photo, and nothing shows or hides them all at once.
- **A face that toggles a fixed set,** all overlays on or all off. Turning on every overlay at once is rarely wanted; remembering what was hidden gives back what the person had.
- **A face that does nothing with none remembered,** or turns on a default set. A click with no visible result reads as broken; a default set guesses. Opening the list shows what there is to turn on.
- **Saving the remembered set.** It would bring back overlays after a restart that the saved states no longer show, and make two saved states for one thing.
- **Each overlay a submenu holding its toggle and settings.** Turning one on or off would take two steps.
- **Guides' types inline in the list.** Fourteen items for one overlay, and the list grows past reading as later overlays bring settings of their own.
- **A registry action, a menu item and a key for hiding every overlay.** Not needed yet: the face is one click on the bar over the photo; one can follow once there are more overlays.
- **Taking Guides off the Toolbar as well.** It is used often, and its list is one click away there.
- **Overlays on the Toolbar.** It acts on the photo below it; the viewer bar is where the photo's toggles are, and the Toolbar keeps its room for the edit's actions.

## Consequences

- **Decision 92:** `clipping` leaves both default lists; Before and After moves to the Toolbar (planned). The narrowing's measured widths change with the default list, measured again by the build.
- **Decision 118:** unchanged; Overlays is a control of the viewer bar's own.
- **`apertrust-ui`:** `ViewerBar` draws a split button in Before and after's place, its face's toggle and its chevron with a list. It reports the face's click and the list's choice as `ViewerBarAction`s, with the list's items indented one level under their overlay. The icon `overlays` and its filled form are added.
- **The app:**
  - the remembered set and one function deciding the face's click;
  - the list's entries as data beside `ACTION_LISTS` from the same registry actions;
  - the Type and Flip items' words naming the value in use;
  - `clipping` out of the default list and `data/workspaces/*.toml`;
  - the frame tests: a hide and its bring-back, the list on a click with none remembered, an overlay turned on elsewhere between, both stops' names and states.
- **Docs:** `docs/gui.md`'s viewer bar, Guides, the Toolbar's order and list, An action's own list, View and the actions table say what is decided.
