# 0039. One Toolbar, native menus on the Mac, one menu button elsewhere

## Context

Two questions follow:

- Where do the window's title bar and the app's menus live on each platform?
- Who owns a shortcut that a native menu also shows?

The photo should get as much height as possible. The Mac's users expect its native menu bar. Windows and Linux have no menu bar a frameless window can keep. On Wayland a compositor draws no shadow round a window that decorates itself. winit 0.30, eframe's, sets the window geometry to the whole surface, with no way to change it and no tiled state reported.

## Decision

**The Toolbar runs along the main window's top edge on every platform; it is the window's title bar.** `Toolbar` stays platform-free. It is told its leading inset and whether to draw caption buttons. It reports drags and double-clicks on its empty areas, and right-clicks anywhere on it. A right-click opens the toolbar menu on every platform, but on the menu button it opens the window's menu. The Toolbar is one a person customises, its items a list kept for each workspace ([0092](0092-the-toolbar.md)).

- **macOS:** a full-size content view with a transparent title bar and a hidden title. The traffic lights stay AppKit's buttons, placed in the Toolbar by `apertrust-display` after every layout AppKit makes, which reports the room they take; the Toolbar's first item after them is Browser, which hides and shows the Browser ([0037](0037-one-view-the-photos-tab.md)). A double-click follows the system's setting; the title stays set for Mission Control, the Window menu and VoiceOver.
- **Windows:** decorations off, so Win+arrows, Alt+Space and Alt+F4 stay the system's; minimise, maximise and close drawn by the app at the bar's end, each an AccessKit button. A drag on empty areas starts the system's move with Aero Snap, a double-click maximises, and bands inside the edges resize. The system menu is on Alt+Space and a right-click on the menu button. A right-click elsewhere on the bar opens the toolbar menu ([0092](0092-the-toolbar.md)). Native hit testing from `apertrust-display` (`WM_NCHITTEST`) brings back Windows 11's snap layouts flyout.
- **Linux, X11 and Wayland:**
  - decorations off, caption buttons at the end;
  - the move and resize handed to the window manager or compositor, with 6-point bands inside the edges resizing;
  - a double-click maximises;
  - the compositor's window menu is on its own key (Alt+Space on GNOME) and a right-click on the menu button, and there is none on X11;
  - a right-click elsewhere on the bar opens the toolbar menu ([0092](0092-the-toolbar.md)).
- **The main window's shadow on Wayland,** while the app draws the frame (Use the system's title bar off): `apertrust-display` draws the hosted dialogs' shadow ([0041](0041-dialogs-as-native-modal-windows.md)). It has a 12-point margin, offset (0, 2), blur 12, spread 1 and `scrim` at 60%. It is drawn in four subsurfaces of the main window's `wl_surface`, placed below it and outside it, as winit's own Adwaita frame and libdecor draw theirs.
  - **Outside the window geometry,** which winit already sets to that surface while its frame is hidden, so the geometry never changes: maximise, tiling, snapping and placement go by the visible window, and the resize bands stay inside its edge.
  - **No input:** each strip has an empty input region, so a press on the shadow goes to what is below.
  - **None while maximised or in full screen;** none on X11, where the margin could show black without a compositing manager; none with Use the system's title bar on, where sctk-adwaita draws its own, or the desktop its frame.
  - **The hairline,** the theme's `border` at its hairline width, is drawn by egui inside the window's edge, as a dialog's card's is, and shows only with the shadow.
  - **While tiled it stays on:** winit 0.30 reports no tiled state, so a half-tiled window's shadow falls over its neighbour. COSMIC reports a floating window as tiled where it draws a shadow of its own, and so shows two (winit#4847). Both are cosmetic, with no effect on input. The shadow goes off while tiled once a winit release eframe uses reports the tiled state (winit#4838 on master, or the tiled half of #4824); no patched winit meanwhile.
- **Use the system's title bar,** a setting on Windows and Linux, off by default, turns decorations back on.
- **The minimum window size** is 960 by 600 pixels, wider where what the Toolbar never folds needs more ([0092](0092-the-toolbar.md)); the shell gives way below 960 points. Planned: 500 by 600 once the shell gives way, so Windows 11's half and third snap zones take the window.

**One menu model,** `MENUS`, a static tree in the app naming action ids, tied to the actions registry by tests ([0036](0036-the-design-system.md)). Each item's words, key, enabled state and check mark come from the registry, the keymap and the frame's state. Its menus, in order: the app menu (the Mac's), File, Edit, Photo, Select (the selection's items, darktable's select tool), Layer (from Phase 4), View, Window (the Mac's) and Help, the same on every platform but for the Mac's own.

- **On the Mac** muda builds the native menu bar in place of winit's default, with AppKit's own items (Services, Hide, Minimise, Zoom, the window list, Help's search) and every other item a registry action; AppKit's own full-screen item is kept out. Only what changed is sent each frame; a choice comes back through a channel and runs through `Shell::run`. The app menu is titled Apertrust by an Info.plist embedded in the binary.
- **On Windows and Linux** one menu button sits at the Toolbar's very start, never folded: a button named Menu that opens `MENUS` as one drawn pull-down of submenus through the popup service ([0040](0040-popup-menus-native-on-the-mac-drawn-elsewhere.md)). It is drawn as the app's icon, the macOS icon's rounded square in one colour with the Slider A cut out of it, then a caret, 20 points in a 30-point-high button; or as ☰. The setting Menu button (`toolbar.menu_button`, Settings › General › Interface, Windows and Linux only, applied at once) chooses: Apertrust icon, the default, or Menu icon. Either way its name, its popup, its tooltip, "Menu (F10)", and its keys are the same. F10 opens it; on Windows, Alt pressed and released alone too. A top-level menu's access key, the `&` in its message, opens it at that menu with Alt (Alt+F, Alt+E). It is the Toolbar's first control, and F6 lands on it. It is fixed there, no item of the workspace's Toolbar list, so nothing moves or hides it ([0092](0092-the-toolbar.md)).
- **About** is a menu item on every platform, in the app menu on the Mac and in Help on Windows and Linux; the Toolbar has no mark of its own that opens it.

**The registry owns every key.** The native menu shows the registry's keys as key equivalents and runs its actions. While a widget has the focus, the menus hold none of the keys it keeps, except Undo, Redo, Cut, Copy, Paste and Select All, which act on a focused text field. Without a focused text field, Undo and Redo act on the photo and Cut, Copy and Paste are disabled. Rebinding updates the menu. The platforms' menu keys, and on Windows and Linux Alt with a letter, are refused for actions. Hold actions are never menu items.

## Options considered

- The system's frame above the Toolbar: a second bar's height taken from the photo.
- Client-side decorations only where the compositor draws none: KDE and X11 would show a second title bar.
- muda's Win32 menu bar: it lives in the non-client area the integrated frame removes.
- egui menus on the Mac, or the Mac's menus written by hand in FFI.
- Menu titles in a row of the Toolbar on Windows and Linux, or a row of their own: room taken from the photo and from the bar's actions.
- ☰ with the app's mark beside it as a button of its own that opened About. It put two items at the bar's start. The mark did only what Help › About already does, and on the Mac what the app menu's About does.
- ☰ at the bar's end, far from the actions it lists.
- Menus that own their keys: two meanings for one key.
- For the shadow on Wayland, a transparent margin inside the main surface, with `apertrust-display` setting the window geometry to the content over winit's, through smithay-client-toolkit's view of winit's toplevel. Its costs:
  - winit takes every size the compositor asks for as the surface's, so each configure would leave the window 24 points smaller than asked, a resize jumping as it starts and a restore shrinking it;
  - the main surface transparent, blended whole by the compositor at every frame, with the Viewer's alpha a new way for the photo to differ;
  - every point of the layout inset by the margin;
  - smithay-client-toolkit a direct dependency pinned to winit's exact version.
- winit exposing the geometry or content margins (winit#4824's `set_content_margin`): in no release, and 0.30's branch, eframe's, has had none since 0.30.13; the subsurfaces need none of it.
- A patched winit through `[patch.crates-io]`, carrying the tiled state or the margins: a git dependency `deny.toml`'s `unknown-git` refuses, off crates.io, and a fork to rebase on every update; the release is waited for, as rawler's fixes are ([0023](0023-rawler-its-camera-data-fixed-upstream.md)).
- KDE's shadow protocol, `org_kde_kwin_shadow`, KWin drawing a shadow from the client's buffers: KDE alone.
- No shadow on Wayland with the app's frame: the window flat beside every other app on GNOME, its edge lost over a window of the same colour.

## Consequences

- `apertrust-display` holds the Mac's traffic-light placement, the full-screen item's removal and Windows' hit testing; muda is a macOS-only dependency.
- Every menu item is a registry action, so the menu button, the Mac's bar and the shortcuts cannot disagree.
- `apertrust-ui` draws the menu button in either style (`Toolbar::menu_button_style`, `MenuButtonStyle`), the app's icon from its own SVG, `app-icon.svg`, tinted like the other icons; the app passes the setting each frame.
- The shadow on Wayland in `apertrust-display` (`shadow.rs`):
  - a guest connection on winit's display, as `activate_with_token`'s, binding `wl_compositor`, `wl_subcompositor` and `wl_shm`;
  - the four strips in sync mode, drawn on the CPU into shared memory as sctk-adwaita's are, decoration and not image processing, so decision 7's rule does not reach them;
  - redrawn only when the size, scale or look changes, moved in the same commit as the content of a new size, hidden by a null buffer, and let go of as the loop ends;
  - the app asks for it each frame (`App::follow_shadow`), passing the dialogs' look (`dialog_host::card_shadow`), so the two come from one source;
  - rustix's memfd makes the buffers, a direct dependency of `apertrust-display` on Linux ([dependencies.md](../dependencies.md#the-main-windows-shadow-on-wayland-rustix));
  - tests in `tests/window_frame.rs` of the strips' rectangles at each scale, all outside the content, of the shadow's profile, of the strips drawn only as what they show changes and hidden with no shadow, and of the app's predicate;
  - GNOME and KDE on Wayland by hand, not yet done.
- Planned: the shadow off while tiled, once winit reports it.
- Windows' Alt pressed and released alone is read in the app from the modifier changes egui-winit reports, with no Win32 call: winit hands Alt's release to Windows only for a native menu, which the window has not.
- Planned: Linux's button layout from the settings portal; X11's window menu. Built: the window's minimum width raised to what the Toolbar never folds ([0092](0092-the-toolbar.md)); Windows' native hit testing, a subclass of the window's procedure answering `WM_NCHITTEST` from the map the app publishes each frame.
