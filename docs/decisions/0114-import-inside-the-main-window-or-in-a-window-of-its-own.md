# 0114. Import inside the main window or in a window of its own

## Context

Import opens in a task window of the dialog host ([0086](0086-import-in-a-window-of-the-dialog-host.md), [0113](0113-task-windows-resizable-modal-windows-of-the-dialog-host.md)): a modal window the person resizes and moves, to another monitor too. That suits a large display or a second monitor. On a laptop, or on a tiling desktop (i3, sway, Hyprland), where a second window is tiled beside the first, people would rather Import filled the main window. Touch mode ([0094](0094-one-interface-standard-and-touch-modes.md)) has no room for a second window at all.

The question is which dialogs may open inside the main window, how the choice is made, and how Import is drawn there with the least new code beside its window, whose content, `task::Content`, already sends the session its commands through a sender of its own and takes in what the app hands it.

## Decision

**Import alone opens either in its window or inside the main window, chosen by a setting on Settings › Import.** Settings, the name dialogs (Save as Preset…, Create a Style…, Rename Style…), the alerts and the system's choosers keep the platform's form on the desktop. **In Touch mode every dialog opens inside the main window,** with no setting ([0094](0094-one-interface-standard-and-touch-modes.md)). Import inside the main window and its row on Settings › Import are built, and so is every dialog opening inside in Touch mode: Import, its row drawn disabled then, and Settings, About, the log window and the name dialogs, each a panel below the Toolbar. The system's alerts and choosers keep the host's form in Touch mode for now; the jobs window is a card under the jobs spinner there, modal to nothing ([0094](0094-one-interface-standard-and-touch-modes.md)).

### The setting

| | |
| --- | --- |
| Where | Settings › Import, group **Window**, row **Open Import**, a combo box |
| Choices | **In a separate window**, the default, and **Inside the main window** |
| Key | `import.window`, owner `app`, a choice of `separate` and `inside` (`ImportWindow`, in `apertrust-ui` beside the `Sheet`), `applies = "at-once"` |
| When it counts | As Import opens: Import and Settings are never open at once (Settings… rests under Import, Import… under Settings on Windows and Linux, and the Mac's modeless Settings closes as Import opens), so a change counts the next time Import opens |
| Tooltip | "In a separate window: Import opens in a window you can resize and move, to another monitor too. Inside the main window: Import fills the main window below the Toolbar, over the dimmed view. In Touch mode, Import always opens inside the main window." (`setting-import-window-help`) |
| In Touch mode | Drawn disabled, as a row whose `requires` is off is, its tooltip "Touch mode always opens Import inside the main window." |
| For one run | `--conf import.window=inside` |

### The choice in code

- **`task::Presentation`,** `Window` or `Inside`, chosen by one pure function, `task::presentation(chosen: ImportWindow, mode: Mode, start: bool) -> Presentation`: `Window` while the start window is shown (`start`) whatever the setting, the start window, 820 by 520, being smaller than Import's 960 by 560 and drawing no task; else `Inside` in Touch mode whatever the setting, else what the setting says.
- **`App::open_task(content, presentation, ctx)`** branches on it. `Window` is as built: a `TaskWindow` through `AppDialogs::open`. `Inside` puts a `task::Inside` in `Shell::inside`, Settings' modeless window on the Mac closed first, as `closes_first` closes it for a modal window. Both take the same content and the same sender, `Session::sender()`.
- **`task::Inside`** holds the content and its sender, with the settings as it opened and its `task::Place`, as a `TaskWindow` does. `Inside::show(ctx, below)` draws it and returns what it asked, as `task::Asked`s, and whether it closed; `Inside::hand(Handed)` hands it the library's events and the folder chosen; `Inside::close(ctx)` sends its `Content::closing()` through its sender and gives the focus back. What a `Shown` asks becomes `Asked`s through one function, `task::asked`, which `TaskWindow::show` calls too, so the two forms ask the same.
- **The app** hands the library's events (`Reaction::Import`) and the folder chooser's answer to `Shell::inside` where Import is open there, else to `Dialogs::hand`, and acts on each `Asked` with `Shell::task_asked`, as for the window.

### Inside the main window

- **Where:** drawn by the app in `App::ui` (`Shell::show_inside`) after the Tools panel, the Browser and the Viewer, before About and the popups, so it lies over the view and a list or menu of its own over it.
- **One area:** an `egui::Area` over the window below the Toolbar, `Order::Middle`, holding the scrim and the panel over it. Two areas of the same order would swap as one is pressed, a press on the scrim bringing it over the panel.
- **The scrim:** the `scrim` token over the whole area, as About's and the customise mode's scrim are, fading in over `motion.open_ms`, at once with reduced motion. The area takes every press and drop, so nothing under it does; a press on the scrim does nothing, so a stray click never drops Import's checks.
- **The panel:** over the scrim, on `panel`, with the popups' corner radius and shadow (`popup_radius`, the `elevation` shadow of `menu_shadow`; `Sheet::corner_radius` rounds the sheet's ground); in it the content's `show` over the whole panel, the design system's `Sheet` drawn as over the main window (`Sheet::in_window(false)`): the heading in the sheet bar, since there is no window title to hold it.
- **Its size:** the room below the Toolbar less a margin on each axis, the margin giving way first: margin = clamp((room − needed) / 2, 0, 24). Across, needed is the column at its kept width plus the grid's two cells at its Zoom, the Select buttons whole (440 + 520 = 960 points at first); down, the content's least height, Import's 560. The radius is never more than the margin, so the corners are square where it is 0. Where the room is smaller than the least, the panel takes the room, its grid and column scrolling and its bar and footer in view, as [0086](0086-import-in-a-window-of-the-dialog-host.md)'s narrow-window rules have it. One pure function, `task::inset(below, needed) -> egui::Rect`; the content says what it needs through `Content::needed(&Place) -> egui::Vec2`, its least by default.
- **It follows the main window** as it resizes, every frame. The person never resizes it; `import.window_size` keeps the window's size for when the window is chosen again, and `Asked::Sized` never comes from it. The column's width, `import.column_width`, is the same in both forms.

| Main window, Toolbar labels on (62 points) | Room below the Toolbar | Margin, across and down | The panel |
| --- | --- | --- | --- |
| 1440 × 900 | 1440 × 838 | 24, 24 | 1392 × 790 |
| 1280 × 720 | 1280 × 658 | 24, 24 | 1232 × 610 |
| 1024 × 640 | 1024 × 578 | 24, 9 | 976 × 560 |
| 960 × 600, the least (decision 39) | 960 × 538 | 0, 0 | 960 × 538, square corners, the grid and column scrolling |

### Modal through the shell's state

Its condition is `Shell::inside.is_some()`:

- **`Shell::state`** sets `dialog`, `modal` and `dialog_window`: the view's keys, the items that act on the main window or its photo and every action that opens a dialog rest, Settings…, Export… and Export Again among them; the photo's gestures rest.
- **The Toolbar at rest:** its actions drawn as without Import, never greyed, at rest under the pointer and taking no press; the jobs spinner, the save state, the menu button and the window's own controls act. The jobs spinner stays live, and View › Jobs (Ctrl+Shift+J) opens the jobs window beside it.
- **The window's input is not taken:** `raw_input_hook` and `under_modal` take the main window's input only under a modal dialog window of the host, and Import inside is drawn from that input.

### Closing, keys, focus and screen readers

- **It closes** on the footer's Close, Esc and Cmd+. (the content's frame's, the innermost thing first), Close Window (Cmd+W, Ctrl+W), and the main window's close button, AppKit's on the Mac and the Toolbar's drawn close on Windows and Linux, which closes it first (`close_inside_first`), but not the close Quit asks for. Quit closes it as Close does, then leaves as always. However it closes, `Inside::close` sends the content's `closing()` once, Import's `CancelListing`.
- **Tab and F6** stay inside, the sheet's own: Tab wraps in it and F6 moves between its three regions. The main window's F6 regions rest.
- **Focus:** as it opens, whatever had the focus behind lets go of it, and the sheet's own first focus follows; as it closes, the focus goes back to the control that opened it ([0041](0041-dialogs-as-native-modal-windows.md)).
- **What it asks:** the folder chooser rises from the main window, a sheet on it on the Mac (`AppDialogs::parent()` is none, no modal window being open); an alert rises from the main window too. A job it starts, `Asked::Started`, is noted as it is asked, in the frame that sends its command, so before any drain of events that could hold its `Added`.
- **Screen readers:** a modal dialog node, and a region in it, both named by its heading ("Import, EOS_DIGITAL"), in the main window's AccessKit tree, as the sheet draws them over the main window. What the scrim covers, the Tools panel, the Viewer and the Browser, is hidden from screen readers while it is open (`set_hidden` on their `Ui`s' nodes), the Toolbar staying. VoiceOver, Narrator and Orca are still to be checked on it by hand.
- **Its thumbnails** load into the main window's context, the one it is drawn in, and go as the content drops.

### Tests

- `task::presentation` table-driven over both choices, both modes and the start window; `task::inset` over the rooms above, Toolbar labels on and off, a kept column wider than 440, and a room smaller than the least.
- Import drawn both ways: in its window through `dialog_host::draw`, as built, and inside the main window in the app's harness: a snapshot of the ready state in the dark and light themes; each way of closing sending `CancelListing` once; Quit closing it and leaving; a press on the scrim reaching nothing; the Toolbar's actions taking no press and the jobs spinner acting; Tab staying inside; nothing reaching `FakeHost`; the library's events and the folder chosen reaching it; `Started` noted before its `Added`, with a session that records; the Mac's modeless Settings closed first.
- The row: Settings › Import with its Window group in the dark and light themes and the pseudo-locale; a change reaching `settings.toml` and the form of Import's next opening.
- By hand on the Mac, Windows, GNOME and KDE on Wayland, and X11: opening inside, the folder chooser and an alert over it, the screen readers.

## Options considered

- **Every dialog both ways under one setting,** Settings › General › Interface's Dialogs (Automatic, Separate windows, Inside the main window): the choice matters only for Import, a large task worked on a second monitor or filling a laptop or a tiling desktop; a small name dialog looks the same either way; inside the main window the Mac's modeless Settings would turn modal; people look for the setting where they meet Import; Automatic would do nothing until Touch mode exists; and every dialog would be laid out and tested in two rects, Settings below its 960 by 640 among them.
- **No setting in 0.1,** Import only in its window: on a laptop and on a tiling desktop, where the window is tiled beside the main window, people would have no way to keep Import where they work.
- **The setting in the Import window's ⋯ menu:** that ⋯ is the Import tool's, holding its own items; a choice of where Import opens is a preference, found with the rest on Settings › Import, darktable's import preferences' place, and chosen there it never has to move an open Import from one form to the other.
- **The Import window's own size rule inside, 85% of the main window:** wide dimmed margins on a laptop and a smaller grid for nothing.
- **Inside with no margin, filling the room below the Toolbar:** it reads as the main view replaced, which is why [0086](0086-import-in-a-window-of-the-dialog-host.md) left it.
- **The host's strip over the panel,** the heading and × in a 32-point row as a window's on Windows and Linux: 32 points taken from the grid, and a strip whose drag moves nothing.
- **A second host for any `Dialog`, drawing it inside the main window:** a host for every dialog's content where only Import's opens inside; `Shell::inside` holds a `task::Content` and nothing more.
- **A press on the scrim closing it,** as a touch layer often does: one stray tap loses a long choice of photos.

## Consequences

- `crates/app` gains `task::Presentation`, `task::presentation`, `task::Inside`, `task::inset`, `task::asked`, `Content::needed`, `Shell::inside` and `Shell::show_inside` with its state, the Toolbar at rest and `close_inside_first`, and `App::open_task` taking the presentation; `apertrust-ui` gains the `ImportWindow` choice type, `Sheet::corner_radius` and `grid_whole`.
- The settings schema gains `import.window`, on page `import`, group `window`, after the Cards group, with its words in British English, Ukrainian and Polish, American English spelling them the same.
- [0094](0094-one-interface-standard-and-touch-modes.md)'s Touch mode opens every dialog inside the main window, its third layout adaptation: built for Import, Settings, About, the log window and the name dialogs, and the jobs window a card modal to nothing; the system's alerts and choosers keep the host's form for now.
- [0086](0086-import-in-a-window-of-the-dialog-host.md), [0113](0113-task-windows-resizable-modal-windows-of-the-dialog-host.md) and [0041](0041-dialogs-as-native-modal-windows.md) name Import's second form. Whether Print takes the same choice is settled when Print is designed.
- `docs/gui.md` describes it ([Task windows](../gui.md#task-windows), [Modality](../gui.md#modality), [Sizes and small windows](../gui.md#sizes-and-small-windows), [Touch mode](../gui.md#touch-mode)); `docs/settings.md` holds the key; `docs/roadmap.md` holds the build: Import inside the main window, both forms tested, then the row on Settings › Import.
