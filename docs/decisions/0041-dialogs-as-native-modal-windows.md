# 0041. Dialogs as native modal windows

## Context

How are dialogs (Settings, Customise Workspace, prompts) and confirmations shown?

A dialog should behave as the platform's own: a window modal to the one it rises from, a sheet on the Mac, reachable by screen readers. egui's viewports in eframe 0.38 hand the app no window to make owned, transient or a sheet, and only the root window gets an AccessKit adapter.

## Decision

**Every dialog is a native window of its own, modal to the window it rises from, its content drawn by Apertrust's components. Every confirmation is the system's alert. About, and a future splash screen while the app loads, stay Apertrust's own, drawn over the window on the `scrim` token.**

**The dialog host** (`crates/app/src/dialog_host.rs`): the app hosts dialog windows beside eframe's. `Gated`, which holds the submit gate round every eframe callback ([0018](0018-one-submit-gate-for-the-engine-and-the-window.md)), creates each dialog's winit window when asked. Each window has:

- its own egui context (the app's fonts, theme, language and scale);
- egui-winit state and an AccessKit adapter, made before the window first shows;
- a surface and egui-wgpu painter on the engine's one device.

The window's events, AccessKit requests and repaints are routed to the host, never to eframe. Each dialog is one type implementing `Dialog` (its id, title, form, keys and content); its content is a function of `&mut Ui`, so a browser can draw it over the page and tests in a harness. One dialog at a time.

**Modality by platform:**

| Platform | Form |
| --- | --- |
| macOS | A sheet on the window, AppKit's own, centred with the window dimmed behind it, begun and ended from the run loop outside winit's handler (`begin_sheet`, `end_sheet` in `apertrust-display`) |
| Windows | An owned window, its owner disabled while it is open |
| X11 | The dialog window type; `WM_TRANSIENT_FOR` and `_NET_WM_STATE_MODAL` (planned) |
| Wayland | `xdg_toplevel.set_parent`; no xdg-dialog modal hint, whose attached presentation on Mutter keeps the dialog from moving independently |

Everywhere the app also takes the main window's input while a modal dialog is open. On Wayland every hosted window, modal or modeless, has a hairline border and a drop shadow around a transparent outer margin, rather than dimming the main window; X11 has none, since the margin can show black without a compositing manager; Windows' dialogs are undecorated with the system's undecorated shadow, their frame drawn by the host as Linux's ([0069](0069-dialogs-on-windows-and-linux-framed-by-the-host.md)); on macOS AppKit supplies the presentation.

**Customise Workspace is a modal window of its own on the Mac too,** with AppKit's title bar as Settings' has, rather than a sheet. It is a window to work in, larger than a prompt. The main window takes no input while it is open.

**Settings is the one modeless dialog,** a window of its own. On the Mac it has no Close button, Escape does nothing, Cmd+W (File › Close Window) closes it, and minimise and zoom are dimmed. It opens where it was last left, kept in settings and restored on its monitor, centred on the main window the first time. While it has the focus, the actions on the main window or its photo rest. The jobs window ([0057](0057-jobs-as-darktables-control-jobs.md)) is a second modeless window beside it.

**Keys and focus:** a dialog opens with the focus in it and gives it back to the control that opened it; Escape cancels (Cmd+. too on the Mac); Enter presses the default button unless the focused control takes Enter; Tab and F6 stay inside; while a modal dialog is open the view's keys and every action that opens a dialog rest. Quit, or closing the main window, closes the dialog as its Cancel first. A dialog's buttons sit at the row's end in the platform's order. A dialog opens centred on its parent, sized by its design and fixed at that size. Two kinds are exceptions:

- a window to work beside the photo resizes, with a least size its content fits, as the log window does (its size kept with its place);
- a task window resizes, sized from the main window, with its size kept and its place not ([0113](0113-task-windows-resizable-modal-windows-of-the-dialog-host.md)).

Each window takes its monitor's scale times the interface's.

**Alerts:** plain requests (`alert::Request`: a title, a message, buttons with their role, Default, Cancel or Destructive, and an optional suppression box), answered on a later frame. On the Mac it is an `NSAlert` as a sheet, with the destructive button marked and every key set (`begin_alert`). On Windows and Linux it is Apertrust's own drawn alert, `components::AlertBody`, in a modal window of the host, in the theme. Linux has no system alert for an app outside GTK and Qt. Windows' task dialog stays light in the dark themes, even with Windows itself in dark mode, where every other dialog of the app's there is its own and themed ([0069](0069-dialogs-on-windows-and-linux-framed-by-the-host.md)). The words are Fluent messages, never the system's OK and Cancel.

**Import and Print are task windows** ([0113](0113-task-windows-resizable-modal-windows-of-the-dialog-host.md)), Import's built, Print's planned. They are modal dialogs of the host that the person resizes. They:

- are, on the Mac, a window of its own as Settings' is, rather than a sheet;
- stay in front of the main window;
- are sized from the main window and kept at the size left;
- send the session commands and take in the library's events while open.

Each needs more room than a dialog for its thumbnails or its preview and is a place to work ([0037](0037-one-view-the-photos-tab.md), [0086](0086-import-in-a-window-of-the-dialog-host.md)). An alert a task asks rises from its window. **Import may open inside the main window instead,** over the dimmed view below the Toolbar, chosen on Settings › Import. Its alerts and folder chooser are then the main window's. **In Touch mode every dialog opens inside the main window** ([0114](0114-import-inside-the-main-window-or-in-a-window-of-its-own.md), [0094](0094-one-interface-standard-and-touch-modes.md); Import inside and its row built, Touch mode planned). **Export is not a dialog:** it is a tool of the Photos tab ([0090](0090-export-as-a-photos-tab-tool.md)), its alerts the main window's.

## Options considered

- egui's immediate or deferred viewports, finished in `apertrust-display`: no window handle to finish them by, and silent to screen readers.
- A patched eframe: a fork to carry.
- Dialogs written in each native toolkit: three interfaces, and none on Linux.
- Every dialog an egui modal over the window: not a system window.
- rfd's message dialogs, or zenity and kdialog on Linux: no destructive button or Escape on a translated Cancel, unparented, often missing.
- Windows' task dialog (`TaskDialogIndirect`, Common Controls 6 named in the app's manifest) for Windows' alerts: Windows' own, but light in the dark themes whatever Windows' mode, which no supported call changes, under dialogs that are the app's own and themed; dark only through undocumented uxtheme calls that leave its body white.
- A drawn alert on the Mac too: `NSAlert` as a sheet is the Mac's own, follows its appearance and slides from the window it rises from.

## Consequences

- `apertrust-display` holds the sheets, alerts and window flags each platform needs; the app's dialogs never touch them directly.
- The submit gate covers dialog surfaces, which are configured inside `Gated`'s held callbacks.
- Revisit once eframe gives every viewport an AccessKit adapter and the app its window: the content functions move unchanged.
