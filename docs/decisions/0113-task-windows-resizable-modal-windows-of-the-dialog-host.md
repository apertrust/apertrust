# 0113. Task windows: resizable modal windows of the dialog host

## Context

Import ([0086](0086-import-in-a-window-of-the-dialog-host.md)) and, later, Print are places to work that need more room than a dialog: Import a grid of a card's thumbnails beside its tool, Print a page preview beside its settings. Each opens from the main window and is modal to it. The dialog host ([0041](0041-dialogs-as-native-modal-windows.md), [0069](0069-dialogs-on-windows-and-linux-framed-by-the-host.md)) already makes native modal windows on every platform, and one window the person resizes, the log window (`Dialog::resize`, `Dialog::sized`).

A dialog cannot do what a task does. A task can:

- send the session commands and match their events by number;
- take in the library's events while it is open;
- write settings as they change;
- start a job the app waits for at Quit;
- ask for the system's folder chooser from its own window;
- send something as it closes, however it closes.

A dialog is drawn in the host's callbacks, outside the app's frame, so it borrows nothing of the app's state. Settings is handed what it shows, its Storage view and Hardware acceleration group, and hands back `Output`s. The question is how a task gets those abilities with the least new surface, so that Import is the first and Print follows with no change to the host.

## Decision

**A task window is a dialog of the host, `task::TaskWindow`, holding one `task::Content`.** It is modal to the main window and resizable. It is sized from the main window and kept at the size the person leaves it. It sends the session commands through a sender of its own, takes in what the app hands it, and answers through `Output::Task`. Import is the first ([0086](0086-import-in-a-window-of-the-dialog-host.md)), built; Print takes it when Print is designed. Import may open inside the main window instead, the same `task::Content` drawn over the dimmed view below the Toolbar, chosen on Settings › Import, and does in Touch mode ([0114](0114-import-inside-the-main-window-or-in-a-window-of-its-own.md)).

### The window

| Platform | Form |
| --- | --- |
| macOS | A window of its own, as Settings' is: AppKit's title bar with its title and close button, minimise and zoom dimmed, resized from its edges, opening centred on the main window and moved freely, to another monitor too; a full-screen auxiliary window (`NSWindowCollectionBehaviorFullScreenAuxiliary`, `full_screen_auxiliary` in `apertrust-display`, set as it is made, before it shows), so it opens in the main window's Space in full screen; brought back in front of the main window by a press on it or its taking the focus (`Dialogs::raise`); the app keeping the main window's input |
| Windows | A window owned by the main window, the owner disabled while it is open, undecorated with the system's shadow and the host's strip ([0069](0069-dialogs-on-windows-and-linux-framed-by-the-host.md)), resized from the bands inside its edges |
| X11 | The dialog window type, the app keeping the main window's input, the host's strip, resized from the bands; `WM_TRANSIENT_FOR` and `_NET_WM_STATE_MODAL` as every modal dialog's, planned |
| Wayland | `xdg_toplevel.set_parent`, the app keeping the main window's input, the host's strip, border and shadow, resized from the bands; placed by the compositor |

- **Decision 41's modal window,** asked as `Form::Modal` on every platform, as Settings is on Windows and Linux; on the Mac it is a window of its own, as Settings' is there, but modal. Never modeless: a task acts for the main window, and nothing in the main window acts while it is open.
- **The main window under it** is as under any modal dialog ([0041](0041-dialogs-as-native-modal-windows.md)): its input taken (`raw_input_hook`, `under_modal`, by the app on the Mac and Linux; Windows' owner disabled), a press on it bringing the task window forward (`Dialogs::raise`), its close button resting on the Mac, `State::modal` resting the view's keys, the Toolbar's actions and every action that opens a dialog. It keeps drawing, the jobs spinner moving. View › Jobs stays, from the Mac's menu bar and from Ctrl+Shift+J pressed in the task window (`Output::Keys`), the jobs window opening beside it. Close Window closes the task window while it has the focus; Quit closes it as its Close does, then leaves as always, the quit alert asking where a job runs.
- **One dialog at a time:** a task window takes the host's one dialog slot. Settings' window on the Mac is modeless and takes the same slot. So where it is open as a modal dialog is asked, Settings closes first, every change kept as it was made, and the dialog opens. No modal dialog asked is dropped. Elsewhere Settings is modal, and Import… rests while it is open.
- **What rises from it:** an alert it asks, on its window as on any modal dialog's (`Dialogs::ask`), and the system's file and folder choosers it asks for, parented to the open modal window (`AppDialogs::parent`), else the main window.
- **Its title** is its window's frame's on every platform ([0041](0041-dialogs-as-native-modal-windows.md)): AppKit's title bar on the Mac, the host's strip on Windows and Linux, which draws `Dialog::title` each frame; the window's own title follows it as it changes (`Window::set_title`). Its content draws none.
- **Its content** is drawn over the window's whole content area, below the host's strip, on `panel` with no margin (`Look`), its frame its own.

### Its size

- **At first:**
  - The size is 85% of the main window's content area on each axis, at least 1024 by 720 points.
  - It is then held so the whole window, the host's strip on Windows and Linux included, fits 90% of its monitor's work area. This cap wins over the 1024 by 720.
  - It is never below the content's least, which wins over the cap where the work area is smaller still.
  - A main window of 1440 by 900 points opens Import's at 1224 by 765. Settings' is 900 wide.
  - A main window of 1200 by 700 points on a work area of 1280 by 720 opens Import's at 1024 by 648 less the host's strip, never 720 high. Here 85% of the window is less than the 1024 by 720. The cap is 1152 by 648.
- **Its least** is what the content declares (`Content::least`): Import's 500 by 560 points.
- **Kept:** the size the person leaves it at, in whole points without the host's frame, as `<task>.window_size` (owner `app`, two numbers, none until it has closed once): `import.window_size`, Print's its own. It opens at that size next, held as at first: the whole window within 90% of the work area, the content never below the least. darktable keeps its import dialog's size the same way (`ui_last/import_dialog_width` and `_height`, `dt_gui_dialog_restore_size`).
- **Its place is not kept:** it opens centred on the main window each time, Wayland's where the compositor puts it.
- **Its scale** is its monitor's times the interface's, as every dialog's.
- **The size at opening** is one pure function, `task::opening_size(main, work_area, kept, least, strip)`, the content's size it returns the host's strip short of the cap.

### The API

Each addition has a default, so every other dialog is unchanged.

| Where | What | For |
| --- | --- | --- |
| `apertrust_engine::session::Sender` | `Session::sender()`: a handle that can be cloned, `send(&self, Command) -> u64`, numbered on the session's one counter with `Session::send`, the number taken and the command queued under one lock, so the engine's order is the numbers' from any thread | A window drawn outside the app's frame sends commands and keeps their numbers, as a sheet's `send` does today |
| `Dialog::hand(&mut self, handed: dialog_host::Handed) -> bool` | Nothing, `false`, by default | What the app hands the dialog open or asked for, and whether it took it, so its window is drawn again: `Handed::Library(LibraryEvent)`, the library's events for its commands (`Reaction::Import` today); `Handed::Folder(PathBuf)`, the folder chooser's answer; Settings' `Handed::Storage` and `Handed::Hardware` |
| `Dialog::closing(&mut self)` | Nothing by default; the host calls it once as the window goes, however it goes: its Close, Esc, the strip's close, Close Window, Quit | A task sends what it must as it closes, Import's `CancelListing` |
| `Dialogs::hand(handed)` | Hands it to the dialog open, and to one asked for and not yet made, and asks the open one's window for a frame where it took it; nothing while none is open or asked | The app's side of `Dialog::hand` |
| `AppDialogs::parent()` | The open modal dialog's window, if one is open | The choosers' parent |
| `Output::Task(&'static str, task::Asked)` | The task's id and what it asked | Taken in `take_dialogs` |

**`task::Asked`**, what a task asks of the app:

| Variant | The app |
| --- | --- |
| `Settings(Vec<(&'static str, String)>)` | Writes each setting by its key in full, at once, with no history step |
| `Groups(Vec<(&'static str, bool)>)` | Keeps its tool's collapsible groups open or closed under the tool's id (`edit.groups`) |
| `Column(f32)` | Keeps its column's width (`import.column_width` for Import) |
| `Started(u64)` | Notes the job it started by its command's number (`jobs::Mirror::starting`), so the jobs window opens for it and Quit waits for it; taken before the frame's events are drained, so its `Added` is never read first |
| `ChooseFolder(Option<PathBuf>)` | Opens the system's folder chooser on the task's window, at that folder, and hands the answer back as `Handed::Folder` |
| `Sized(egui::Vec2)` | Keeps the size it was left at (`<task>.window_size`) |

**`task::Content`**, what a task is, the app's sheet content moved from `sheet.rs` to `task.rs`: `id`, `title(ctx)`, `least()`, `show(ui, place, given, send) -> Shown`, `receive(&LibraryEvent)`, `closing() -> Vec<Command>` and `folder_chosen(&Path)`. `Given` holds the settings as the window opened, which nothing changes while a modal window is up, and no mirror: `utility::Context::mirror` becomes an `Option`, none in a task window, since a task's tool reads nothing of the open photo. Its textures are loaded into its window's own context, as Import's thumbnails are, and go with it.

**`TaskWindow`** implements `Dialog` once for every task:

- `id` and `title`, the content's; `form`, `Form::Modal`; `look`, `panel` with no margin; `role`, a dialog;
- `keys`: Cmd+W (Ctrl+W) the host's; Esc and Cmd+. the content's frame's, the innermost first, then the window;
- `resize`: the content's least and the size at opening; `sized`, `Output::Task(id, Asked::Sized(size))`;
- `show`: the content over the whole of `ui`, `send` its sender's, its `Shown` turned into `Asks::close` and `Output::Task`s;
- `hand`: the content's `receive` or `folder_chosen`; `closing`: the content's `closing()` sent through its sender.

**The app** opens one with `App::open_task(content)`: a `TaskWindow` with `session.sender()`, the settings, the place (the column's kept width and the Tools panel's side) and the size at opening, through `AppDialogs::open`. It routes `Reaction::Import` to `Dialogs::hand` and takes `Output::Task` in `take_dialogs`.

**Tests:**

- `opening_size` table-driven over main windows, work areas, kept sizes, least sizes and the host's strip. Among them are a 1280 by 720 work area, where the cap wins over the 1024 by 720, and one smaller than the least, where the least wins.
- `TaskWindow` drawn through `dialog_host::draw` in a harness, with a sender that records.
- `closing` called once for each way a window goes, through the app's `FakeHost`.
- The hand checks of [0041](0041-dialogs-as-native-modal-windows.md):
  - on the Mac, the window in front of the main window, opening in its Space with the main window full screen, and on a second monitor;
  - on the Mac, a click on the main window bringing it forward, a drag of it smooth, and the folder chooser and an alert as sheets on it;
  - Windows' owned window;
  - GNOME and KDE on Wayland, and X11.

## Options considered

- **Commands queued as `Output`s,** sent by the app on its next frame: a task needs a command's number as it sends it, Import's listing being matched by its `ListSource`'s number. It would need a numbering of its own, settled a frame later.
- **The session shared with the host** (`Rc<Session>`): its drop, which stops and joins the engine thread, would wait for the last window to go.
- **The task's state kept in the app,** shared with the window through `Rc<RefCell<…>>` and drawn with the app's mirror: the window draws in the host's callbacks while the app may hold either, each borrow a check at run time.
- **One `Dialog` type per task** with its own `Output` variants and host methods, as Settings' Storage and Hardware: Print would repeat Import's plumbing.
- **AppKit's sheet on the Mac** (`Form::Sheet`), resizable, as Save as Preset… is: AppKit would keep the modality. But a sheet is held to its window, moves with it, never goes to another monitor, and hangs over the window's edges once larger than it. A task to work in is a window of its own, as Settings is.
- **The main window's child on the Mac** (`addChildWindow:ordered:`): AppKit would keep it in front of the main window and in its Space, but dragging a child window is slow and steppy on the Mac, AppKit moving it against its parent at each step.
- **A plain window on the Mac,** not full-screen auxiliary: with the main window full screen the task would open on another Space.
- **Modeless:** a task acts for the main window, whose photos and folder would change under it.
- **A share of the main window with no floor:** a small main window would give a task smaller than Settings.
- **A fixed size, as Settings':** too small for a card's grid on a large display, too large on a laptop.
- **A share of the screen:** larger than the window it acts for where the main window is small, on a large display.
- **Its place kept,** as darktable keeps its dialogs': a modal window belongs centred on the window it rises from.

## Consequences

- `apertrust-engine` gains `session::Sender` ([session-protocol.md](../session-protocol.md)).
- `apertrust-display` gains `full_screen_auxiliary`, the Mac's full-screen auxiliary window.
- `crates/app` gains `task.rs`: `Content`, `TaskWindow`, `Asked`, `Given`, `Place` and `opening_size`; `dialog_host` gains `Handed`, `Dialog::hand`, `Dialog::closing`, `Dialogs::hand`, `AppDialogs::parent` and `Output::Task`, and a modal dialog asked under the Mac's modeless Settings closes it first. Once Import has moved, the shell's sheet state goes: `Shell::sheet`, `open_sheet`, `show_sheet`, `close_sheet`, `close_sheet_first` and `sheet.rs`'s `Area`; Import's form inside the main window holds its content in `Shell::inside` instead ([0114](0114-import-inside-the-main-window-or-in-a-window-of-its-own.md)).
- The settings schema gains `import.window_size`; each later task gains its own.
- Print's page preview, an engine render, would be drawn in its window by a paint callback on the engine's one device, as the Viewer draws in the main window; that is settled when Print is designed.
- [0041](0041-dialogs-as-native-modal-windows.md) and [0037](0037-one-view-the-photos-tab.md) list Import and Print as task windows.
- `docs/gui.md` describes it ([Task windows](../gui.md#task-windows)); `docs/roadmap.md` holds the build order; the `desktop-architecture` and `ui-conventions` skills are to describe it.
