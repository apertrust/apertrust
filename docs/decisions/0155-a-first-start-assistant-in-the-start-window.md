# 0155. A first-start assistant in the start window

## Context

On a first start the start window shows Recents, empty, which means nothing to someone who has never opened anything. Every choice that shapes the app waits in Settings, where a newcomer does not look. These are its language, how much of each tool shows, its look, and where imported photos go. Someone new also has no photos at hand to try it on.

What constrains it:

- **The app never opens with nothing loaded** ([gui.md](../gui.md#the-start-window)): whatever the first start shows has to end with something open.
- **Nothing is fetched on its own** ([0129](0129-downloads-pinned-files-through-one-downloader-on-rustls-with-ring.md)): the sample photos come only from a person's click.
- **Every choice is a setting** that Settings shows and changes later; the assistant keeps none of its own.
- **A person updating** already chose; asking again would be noise.
- **One window per user data folder** ([0089](0089-one-instance-and-one-window-per-user-data-folder.md)): no second window for it; Wayland cannot hide one and show another.

## Decision

**The first start shows a short assistant, Welcome, inside the start window, in place of the ways in and Recents, and it ends with photos open.** Its design is the [UI wireframe](https://claude.ai/artifact/V4r2xReSqn344AQstUgeiK)'s Welcome board. Built:

- the pages Language, Editing, Look, Import, Updates and Your photos
- the steps and the foot with their keys and screen-reader roles
- each choice written as it is made
- the `[welcome]` record with when it shows
- Your photos in full: Download and Open without its question, the failure line with Try Again and the no-graphics-card line
- Help › Welcome…
- the layout that fills the window in Touch mode, which is Android's

The folder opens when the download ends, not as the photos arrive: the zip is unpacked beside the folder and renamed into place (0129), so the folder does not exist before. Planned: opening it as the photos arrive, which needs the download to unpack in place.

**The window** is the start window as built, 820 × 520:

- The first column keeps the logo, the version and the tagline. The steps take the place of New Library… and Open Folder…, as rows at its foot: a dot for the step shown, a tick for each step done.
- The pages take the place of Recents: each a title, one line of introduction, and its choices as rows like Recents' rows, the chosen one on `accent`.
- The foot: Skip at the start, then Back and Next, the accent button, where Open is.

**The pages,** each writing the setting it names as a choice is made:

| Step | Title | Choices | Setting |
| --- | --- | --- | --- |
| Language | Welcome | The system's language first and chosen, then every language by its own name, in a list that scrolls; typing finds a name | `locale` |
| Editing | How do you edit now? | darktable: Every control, Complete · Another raw editor: Main controls first, Essentials · New to raw editing: Main controls first, with Learn, Essentials | `workspace` |
| Look | Theme | Dark, Grey, Light, High contrast; Interface size Smaller, Normal, Larger (90, 100, 125 %) | `theme`, `scale` |
| Import | Import | Folder, a field with Choose…; Subfolder: None, By day, By year and day, By year and month, By year and import name | `import.default_folder`, `import.subfolder` |
| Updates | Updates | Check for updates · Don't check | `updates.check` |
| Photos | Your photos | Sample photos: Download and Open · A folder of my own: Choose Folder… | none |

- **Editing** sets the workspace alone, Essentials showing main controls first ([0152](0152-main-controls-first.md)). Nothing is chosen until a row is; Next with none keeps Complete. Where `--conf` sets the workspace for the run, its rows are disabled, their tip saying "Set by --conf for this run", as View › Workspace's items are.
- **Look and Language:** the window takes the theme, the size and the language as each is chosen.
- **Import's subfolders:** None is empty; By day `$(YEAR)-$(MONTH)-$(DAY)`; By year and day `$(YEAR)/$(YEAR)-$(MONTH)-$(DAY)`; By year and month `$(YEAR)/$(YEAR)-$(MONTH)`; By year and import name `$(YEAR)/$(IMPORT.NAME)`. Settings › Import keeps the full patterns.
- **Updates** has neither choice chosen until a row is, as Editing has. It is left out for a snap or a store install, which have no check ([0149](0149-the-app-checks-for-and-installs-its-own-updates-signed.md)); the steps then number one fewer. Skip leaves the check off.
- **Your photos:** Download and Open runs Get Sample Photos…'s download as a job with its progress, without its question. The click is the person's, on a row that says what it fetches. It shows no size, which only the release's lookup knows. It then opens the folder in the main window, at once where it is there already, else when the download ends. Choose Folder… shows the system's folder picker; cancelling it comes back to the page. Where the engine opened a software renderer, one line above the foot: "Editing will be slow: no graphics card was found." Where the download fails, one line under Sample photos, "Couldn't download the sample photos. Check the internet connection.": the page stays, Download and Open becomes Try Again, and A folder of my own still works; the line takes the place of the alert Get Sample Photos… shows. A file that cannot be written has its own line, "Couldn’t save the sample photos. Check the free space on this computer."

**Behaviour:**

- Each choice is written as it is made; Back keeps it.
- Skip jumps to Your photos, the pages between keeping their defaults: something must be opened. The last page has no Skip, but Close where it is shown again.
- Closing the window quits the app, or hides it on the Mac, as the start window's close does.
- Keys: Tab and the arrows; Enter for Next; Escape for Skip; Alt+← for Back. Screen readers hear a dialog named Welcome to Apertrust, the steps as a list marking the one shown, and each page's choices as a list box.
- **Help › Welcome…** shows it again, with the current settings chosen, on its first page. They are the language, the editor the workspace stands for (Complete darktable, Essentials Another raw editor, a person's own none), the theme and size, and the import folder and subfolder. It is an action, `welcome`, with no default key, next to Apertrust Guide. The assistant lives in the start window. So where something is open, it closes what is open as File › Close does, its edit saved, and shows the start window with the assistant. The item rests only under a modal dialog. The start window has no menu on Windows and Linux, so the item is reached there from the main window, where a photo or folder is open; on the Mac the menu bar reaches it everywhere. The record is not touched: `done` stays, no `step` is kept, and the assistant ends as anything opens, on Close at its last page (Escape too) in Skip's place, or as the start window's close ends it, the start window showing its recents again.
- **On Android and in Touch mode** ([0094](0094-one-interface-standard-and-touch-modes.md); Android is in Touch mode by default, and the layout follows the mode alone) it fills the window:
  - The first column goes.
  - The logo and the steps become a header under the strip. The steps are dots, the one shown in `accent`, a quiet dot for each done and a ring for each to come.
  - The pages take the rest, their rows and buttons at touch size and a page taller than its room scrolling.
  - The foot is as it is, across the window.

  On Your photos both rows are disabled until All files access is allowed, with one line saying why and Allow Access to All Files…, the start window's own request ([0122](0122-apertrust-on-android.md)), which the page makes in place of the first column; Choose Folder… uses the system's folder picker.

**When it shows,** kept in `state.toml` beside the recents, as `[welcome]`:

- `step = "<page>"`, written at each Next; `done = true`, once something is open, a folder listed or a photo, by the last page or any other way (the command line, Finder, a drop, Open Folder…). An open that fails leaves the record as it was, so the assistant shows once nothing is open.
- It shows where the user data folder is new (neither `settings.toml` nor `state.toml`), and again on its page where the record has a `step` and no `done`.
- Never for a person updating: a folder with `settings.toml` or `state.toml` and no record gets `done = true`. Never when the command line or Finder opens a photo or folder: the start window waits for the open. Never in the CLI, which reads no `state.toml`. Apertrust Nightly's own folder shows it once there too.

**Not asked:** the graphics card and its API, the mouse wheel over sliders, the tone mapper, Reopen what was open last, the accent. Each has its default and its row in Settings.

## Options considered

- **A window of its own before the main window:** Wayland cannot hide a window and show another in its place, and the start window already has the file pickers, drops, the menus and screen readers.
- **Settings opened on the first start:** every row at once, with no order and no end; nothing would open photos.
- **No assistant, defaults only:** an empty Recents and no photos to try, and Main controls first never found by those it is for.
- **Asking for more** (the graphics card, the tone mapper, the mouse wheel): each has a sound default, and every page more is a page a newcomer must read before seeing a photo.

## Consequences

- `crates/app/src/welcome.rs` draws the pages in the start window; the record is read and written with the recents (`recents.rs`). The frame tests' bench starts with `done`.
- The sample photos' download gains a start with no question, from the assistant's click (built); Help gains Welcome… (built).
- `docs/gui.md`'s start window and `docs/settings.md`'s `state.toml` describe it as it is built.
