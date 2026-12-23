# 0094. One interface, Standard and Touch modes

## Context

Apertrust's interface is drawn for a pointer and a keyboard: rows 26 points high, sliders dragged by their track, styles previewed on hover, context menus on a right-click, tooltips on hover. Tablets need the same editor under a finger. The question has four parts:
- whether touch gets an interface of its own or a mode of the one interface;
- what the setting is called and what it defaults to;
- what replaces each of the desktop's pointer-only parts under a finger;
- what interface code must do now, while only the pointer's mode is built, so that touch can be added later without rewriting panels.

What constrains it:

- One egui interface serves the desktop and the browser ([0035](0035-egui-for-the-desktop-and-the-browser.md)); a second interface is more than a small project can keep in step.
- Every command is a registry action, and a component reads its sizes from the theme's tokens ([0036](0036-the-design-system.md)).
- Context menus open only in named places, each item a registry action ([0091](0091-context-menus-places-and-tools-items-as-actions.md)).
- A picker's right-click resets its area, and a press held still resets nothing ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)).
- Every client reaches the engine through the session protocol ([0058](0058-a-native-engine-every-client-through-the-session-protocol.md)).

## Decision

**One interface with two modes, Standard and Touch.** The tabs, the tools and their sections, the rows, the actions registry, the selection model and the session's commands are the same in both, so a script sees nothing of the mode. Touch mode changes sizes, spacing and gestures. It makes three named layout adaptations that present the same parts:
- the Tools panel as a bottom sheet in portrait;
- Select mode with its batch bar;
- every dialog inside the main window ([0114](0114-import-inside-the-main-window-or-in-a-window-of-its-own.md)).

The dividing line is the input model, not the platform. Touch mode is the tablet's interface. A phone's layout is a later, separate design. Standard is built, and so are the setting and View › Touch Mode below. The rest of Touch mode is planned. Its design is on the wireframe's Tablet page, its board "Touch mode · the desktop's parts, and what replaces each" among them.

### The setting

- **Settings › General › Interface:** Interface, a choice of Standard and Touch (`interface.mode`: `standard`, `touch`, applied at once).
- **View › Touch Mode,** checked while on, is the quick switch (`touch-mode`). It sets the setting to Touch, or to Standard when Touch is on.
- **The defaults:** Standard on Windows, macOS and Linux; Touch on Android. The mode follows the setting alone, never the hardware.

### Touch mode's sizes

Touch's own token values, in points (a dp on Android), built for the window's frame and the Tools panel:

| Part | Size |
| --- | --- |
| Every target | At least 44 |
| The Toolbar | 64 high, its items 56 |
| The cursors' well | 52 high, each face 44 × 44 |
| The viewer bar and the browser bar | 48 high, their buttons 44 |
| The caption's controls | 44 × 44 |
| The Tools panel | 360 wide by default, 360 to 600 |
| The Tools panel's tab bar | 56 high, with the tabs' names |
| A section's header | 48 high, its rocker's slot 44 × 48 ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)) |
| A slider row | 64 high |
| A one-line row | 48 high |
| A switch | 40 × 24 |
| A menu's or a list's item | 44 high |

- **At 360 points** the Tools panel keeps every caption control at 44 beside the Browser's column.
- **Android's Font size** scales the design system's type tokens alone, as Android means it. Each text token is taken as a size in sp and converted to points through Android's own `TypedValue.applyDimension(COMPLEX_UNIT_SP, size, displayMetrics)`. So it follows Android's curve. From Android 14 (API level 34), font scaling is non-linear, with large text growing less than small. Before that it is the linear `Configuration.fontScale`. A plain multiplier would grow large text more than Android intends, most at 200%. Layout sizes stay in dp, rows and controls growing with their text. The layouts are tested at Android's largest step, 200%. Android's Display size is followed already: winit reads the density as the scale, a point a dp ([0122](0122-apertrust-on-android.md)).

### Touch mode's gestures

As the wireframe's Tablet page draws them, planned where not marked built:

- **A slider** (built) moves by a sideways drag anywhere on its row, from where it is, never jumping to the finger; a tap changes nothing, and a vertical move scrolls the panel.
- **The slider popup,** darktable's fine control ([0042](0042-numbers-shown-typed-and-stored.md)), opens on a long press on a slider, at touch size. It stays open after the finger lifts. Its first line is the row's tooltip, and it has a keypad of its own, with one-step − and + keys and Set. A tap outside it, or Back, puts the value back.
- **A list's options** preview as a finger slides across them and are chosen as it lifts, in place of the preview on hover. Built: the line under the finger highlighted as the pointer highlights it, a lift choosing it, and a lift outside the list choosing nothing; the style previewed comes with the styles' hover preview, planned.
- **A picker:** a tap picks a point or the click's area, a drag an area, a corner's drag resizes it ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md), built as far as it is); two fingers zoom and pan with every cursor (built; [0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)).
- **A long press is the secondary press** (built but for the slider popup), one ordered rule wherever it lands:
  1. the place's context menu, where it has one ([0091](0091-context-menus-places-and-tools-items-as-actions.md));
  2. otherwise the control's own secondary gesture, as a right-click's: a slider's popup, a picker button's start as an area;
  3. otherwise the control's tooltip.
- **A long press on the photo with a picker on** (built but for stored samples) is the picker's, as the right-click is. It loads a compatible stored sample under it, else resets the area ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)). On a point, it lets the press go there as a release does. The photo's menu does not open.
- **A double-tap on the photo** (built), with the Select cursor, is the middle-click's zoom cycle: under 100% to 100%, from 100% to 200%, from 200% on to Fit, at the tap. With any other cursor the taps are that cursor's.
- **A swipe on the photo at Fit** (built) does nothing; it never moves to another photo.

### Tooltips in Touch mode

No hover reaches them, so:

- **Names are always shown** (built): the Toolbar's labels and the Tools panel's tab names are on in Touch mode, whatever Toolbar Labels and Show tab names say.
- **A tap on a disabled control** (built) shows its tooltip, its reason first; the tap does nothing else.
- **A long press** (built) shows a tooltip where nothing comes before it in the rule above.
- **A tip appears above the finger** (built) and stays until the next touch; below it where the window's top leaves no room.

### Touch mode's layout

Planned, but where marked built:

- **In portrait** the Tools panel becomes a bottom sheet (built).
- **Select mode** (built): a Select toggle on the browser bar, so in every tab the Browser shows. While it is on, a tap or a slide selects photos. A batch bar holds what acts on them, the actions a thumbnail's menu offers for several photos, and Done.
- **Every dialog opens inside the main window,** over the dimmed view below the Toolbar, with no setting: Import as it opens there on the desktop when Settings › Import's Open Import says Inside the main window, that row drawn disabled in Touch mode ([0114](0114-import-inside-the-main-window-or-in-a-window-of-its-own.md)); Settings, About, the log window and the name dialogs the same way, each a panel as Import's is. What the system's alerts and choosers become is designed with the mobile phase.
- **The jobs window** is a card under the Toolbar's jobs spinner, modal to nothing: the photo and the tools stay in use while it is open.
- **The Toolbar's default list** is one, shared by both modes. Its Tools, last in it, hides the Tools panel in landscape; in portrait, where the panel is the bottom sheet, it and View › Panels › Tools are drawn disabled, saying why.

### In both modes

- **A picker's Done button,** after its words on the viewer bar, is the visible Esc: it turns the picker off as Esc does (planned, [pickers.md](../pickers.md#on-the-photo)).
- **A picker's words** follow the mode: Touch mode's say tap, long-press and Done where Standard's say click, right-click and Esc, "Tap for a small area, or drag one. Drag a corner to resize. Long-press resets the area. Done ends." for an area picker ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md) has every kind's; built).

### Rules for interface code, from now on

Standard is built now and Touch later, so these keep Touch an add-on rather than a rewrite. They hold for every component and panel:

1. **No hard-coded sizes in components.** Every height, width and gap comes from a theme token (`sizes.row`, `sizes.field`, `sizes.control` and the rest), so Touch mode is a second set of token values.
2. **Nothing reachable only by hover.** A tooltip may explain; it is never the only way to do or find something.
3. **No action only on a right-click, a double-click or a modifier key.** Each also has a visible control or a menu item. This extends [0091](0091-context-menus-places-and-tools-items-as-actions.md)'s rule for context menus to every gesture.
4. **Sliders and pickers only through their design-system components,** `SliderRow`, `PickerButton` and the like, never drawn by hand for one tool, so their touch behaviour is one change in one place.

## Options considered

- **A separate touch app,** designed for touch rather than adapted from the desktop layout. It would mean two designs of every tab and tool to keep in step, which a small project cannot afford. A tablet user would also learn a second interface.
- **Mouse and Touch as the names:** macOS is used with trackpads, which are no mouse.
- **Desktop and Tablet as the names:** they name a device, while the mode follows the input; a touch-screen laptop or a tablet with a keyboard and trackpad would be misnamed.
- **Pointer and Touch as the names:** accurate, but "Pointer" is jargon to most photographers; Standard says it is the usual one.
- **Automatic, the mode picked from the hardware,** at the start or as a trackpad or mouse connects: later, a feature of its own ([#1060](https://github.com/apertrust/apertrust/issues/1060)). A touch screen with no pointer is hard to tell reliably, on Windows and Linux above all, and a switch mid-session moves the whole interface.
- **A help mode for tooltips:** a modal state, rarely found.
- **Labels under every icon:** no room in a tool's header.
- **A delay before menus,** so a shorter press shows a tooltip: it slows every menu.
- **A picker's Done in Touch mode only:** a mouse user may not know Esc either, and one control in both modes keeps one interface.
- **No Done, the well's Select face ending the picker:** it ends it, but says nothing of ending it where the picker's words are.
- **A long press with a picker on ignored,** as the built gesture has it: the area's reset would have no touch gesture, Delete being a key a tablet may lack.
- **Select mode in the Photos tab only:** the Browser shows in every tab, and the selection matters there too.
- **A double-tap on the photo doing nothing,** as a double-click does on the desktop: the middle-click's zoom cycle would have no touch gesture.
- **The jobs window as a panel inside the window,** as Settings: it would cover the photo for jobs that run in the background.
- **The Tools panel 380 points wide:** 360 already keeps every caption control at 44 beside the Browser's column.
- **A default Toolbar list of Touch mode's own,** kept per mode beside Standard's: two lists to keep in step, where one list serves both modes, its Tools disabled in portrait.
- **Android's Font size folded into Interface Size's default,** the whole interface growing: that is what Android's Display size does, and Font size means text.

## Consequences

- **Decision 35:** touch is a mode of the one egui interface, not a separate app; a phone's layout remains a later design.
- **Decision 1:** the mobile phase builds Touch mode for tablets and designs the phone's layout.
- **Decision 36:** the design system's sizes and spacing gain a second set of values for Touch mode, the sizes above (planned), and its record lists the four rules above. The type tokens follow Android's Font size there.
- **Decision 91:** a long press opens the same context menus in Touch mode, as the first step of its ordered rule, and its rule that every item is reachable elsewhere extends to double-clicks and modifier keys.
- **Decision 105:** in Touch mode a long press on the photo with a picker on resets its area, the right-click's role; with a mouse or a trackpad a press held still still resets nothing.
- **Decision 104:** a double-tap with Select is the zoom cycle, and a one-finger drag with Select pans a zoomed photo; with a picker cursor the taps are the picker's.
- **Decision 115:** the rocker's slot is 44 × 48 in Touch mode.
- **Decision 114:** in Touch mode every dialog opens inside the main window, `task::presentation` giving Import's `Inside` whatever `import.window` says; Settings, About, the log window and the name dialogs are drawn there as panels, as Import's is.
- **Decision 122:** Android's Font size is read through JNI in `apertrust-display`'s Android module with Touch mode, step 5.
- **Where the engine runs** on a tablet: on the tablet's own GPU, in the app on Android ([0122](0122-apertrust-on-android.md), planned), its session in-process as on the desktop.
- **Code from now on:** reviews check the four rules; a component with a literal size, an action reached only by hover, right-click, double-click or a modifier, or a slider or picker drawn by hand is sent back. Where existing code breaks one, it is fixed as that code is next changed.
- **Built:**
  - `interface.mode` in the settings schema, `touch-mode` in the registry and View, the mode the components ask (`apertrust_ui::Mode`), and Import opening inside the main window in Touch mode, Open Import drawn disabled.
  - Touch's sizes for the window's frame, the Toolbar, the cursors' well, the viewer bar and the browser bar, the caption's controls and the menus' lines.
  - Touch's sizes for the Tools panel: its width, its tab bar, its headers, rows and switches and its targets. They are one file of token values over every theme (`data/themes/touch.toml`, `Theme::in_mode`).
  - Every target in the Tools panel is no smaller than the `target` token, 44. A slider's kept marker is drawn 16 points wide in a 44-point target, and its marker on the track is 18 points high in each shape's proportions.
  - A slider is moved by a finger's sideways drag anywhere on its row. A tap changes nothing and a vertical move scrolls.
  - A list's line under a finger, a choice's or a menu's, is highlighted as the pointer highlights it and chosen as the finger lifts. Nothing is chosen if the finger lifts outside the list.
  - The names are always shown. Toolbar labels and Show tab names are drawn disabled in Touch mode, keeping their values.
  - Settings, About, the log window and the name dialogs are inside the main window in Touch mode, each a panel below the Toolbar.
  - Settings in Touch's sizes: its rows 52 high with 44-point controls in a 400-point column, its switch the Tools panel's, and every part a finger presses a 44-point target. Its toolbar's tabs and Find a setting are 44 high at least and its group titles 48. The buttons and fields of About, the log window and the name dialogs are 44 high.
  - Select mode, with its toggle at the browser bar's start, in Sort's place, and its batch bar along the Viewer's bottom. The bar holds two buttons in Touch mode, Select and ⋯ in Zoom's place, which holds Sort and Zoom's menus as Sort By ▸ and Thumbnail Size ▸ and the bar's options, so one column or row of Small thumbnails fits beside them.
  - A long press as the secondary press by the ordered rule (`apertrust_ui::touch`):
    - the photo's, a thumbnail's, the Browser's and the Toolbar's menus open on it, and a picker button starts as an area;
    - otherwise it shows the control's tooltip;
    - every tooltip is given through `apertrust_ui::Tip`, so no hover shows one in Touch mode;
    - a tap on a disabled control shows its reason, the tip held above the finger until the next touch.
  - On the photo:
    - a long press with a picker on resets the area and opens no menu;
    - a double-tap with Select is the middle-click's zoom cycle at the tap;
    - a swipe at Fit does nothing;
    - two fingers zoom and pan with every cursor.
  - A picker's words in Touch mode.
  - The jobs window is a card hung under the jobs spinner in Touch mode, modal to nothing, the spinner opening and closing it.
  - In portrait, the Tools panel is a bottom sheet under the photo and the Browser, with the Browser along the bottom over it. Its grab handle (`SheetHandle`) rests it collapsed to its tab bar, at half the window or at full height under the Toolbar. It is moved by a drag on the handle or the tab bar and by ↑ and ↓ on the focused handle.
- **Planned:** the other gestures, the touch slider popup and the long press that opens it, with the popup itself, and a list's value previewed under the finger, with the styles' hover preview. All of these are in the mobile phase ([#859](https://github.com/apertrust/apertrust/issues/859)). A picker's Done, in both modes, is a pull request of its own that needs nothing of Touch mode.
- **docs:** [gui.md](../gui.md#touch-mode) describes Touch mode and the rules; [pickers.md](../pickers.md#on-the-photo) the picker's Done and its long press; [cursors.md](../cursors.md#on-the-photo) the double-tap; [session-protocol.md](../session-protocol.md#web-tablets-and-remote-access) and [roadmap.md](../roadmap.md#mobile-after-phase-3) no longer plan a separate touch app.
