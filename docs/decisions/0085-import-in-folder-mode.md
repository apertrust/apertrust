# 0085. Import in folder mode

## Context

Folder mode opens a folder as it is ([0046](0046-sidecars-are-the-truth-folder-mode-library-and-project.md)), but photos still have to get from a card or another folder onto the computer.

darktable does it with copy & import (`src/libs/import.c`, `src/common/import_session.c`, `_control_import_job_run` and `_control_import_image_copy` in `src/control/jobs/control_jobs.c`). It has:

- a dialog listing the source's files;
- naming rules with variables;
- a base folder and a subfolder pattern worked out for each photo;
- a job that copies;
- a database field that remembers what was imported.

Folder mode has no database and writes nothing but sidecars, so "already imported" needs another answer.

Import is the sheet of [0086](0086-import-in-a-window-of-the-dialog-host.md), in a window of the dialog host, and a `UserForeground` job ([0057](0057-jobs-as-darktables-control-jobs.md)).

The questions are:

- what the Import tool holds and how its destination is chosen;
- how photos already imported are told;
- what the copy guarantees;
- how it is built in slices.

## Decision

**Import… in folder mode is darktable's copy & import, row for row under Apertrust's words, on the Import sheet** ([0086](0086-import-in-a-window-of-the-dialog-host.md)): the source's photos in the Browser's grid, checked to import, beside one tool, **Import**. Planned: Phase 3's step 20, in five slices, 20a1 to 20d (below): the first, 20a1, the library's side, `apertrust-cli import` and a simple sheet together, after step 19's checked copy.

### The sheet

- **Opened by**, from 20a1: Ctrl+I (the `import` action), File › Import…, the Toolbar's Import…, Collections' Import… ([0090](0090-export-as-a-photos-tab-tool.md)) and a camera card's banner (below). From 20a2 it is also opened by the start window's Import…, after Open Folder…. It is enabled while no dialog or sheet is up.

  It works the same in one photo and in folder mode, and never acts on what is open. It opens the destination as After import says, by default as the first photo lands. That holds from 20a2. In 20a1 the destination opens when the copy ends, where at least one photo landed, whether the job finished, stopped or was cancelled. It does not open where nothing was copied.
- **On [0086](0086-import-in-a-window-of-the-dialog-host.md)'s frame:**
  - The sheet bar has the heading "Import · EOS_DIGITAL" and its counts ("412 photos, 198 imported before").
  - It has Select new, Select all and Select none, and Checked only.
  - It has Sort, by capture time ascending (darktable's) or file name, and Zoom. Those three come from 20a2 and are not drawn until then. Until then the grid is at Medium by capture time.
  - It has the hint "Hold W to look closer" (20b).
  - The footer's summary reads "209 of 412 photos · 6.2 GB of 412 GB free → ~/Pictures/Apertrust/20261115_Wedding, a new folder". What a tooltip says is never the only way to see it (decision 94's Touch mode). The summary shows the free space, the destination with the date it carries, and whether it is a new folder, several (", 2 new folders by the day taken") or an existing one (", already there: 86 photos"). Its tooltip gives the destination whole and the disk ("6.2 GB of 412 GB free on Macintosh HD").
  - The footer's second line is "Copies only; nothing on EOS_DIGITAL is changed.". In `warning` it is "380 of these were imported before; they will be copied again.". Otherwise it says why Import is disabled.
  - The footer has Keep open (20a2, not drawn until then), Close and **Import 209 photos**.
  - At the footer's start is Help, opening the Apertrust Guide's page `import` ([0097](0097-help-topics-and-the-apertrust-guide.md)).
- **At opening,** once the listing and the check end, the photos not imported before are checked. With Select only new photos off, all of them are checked. The first checked photo is the sheet's active photo, or with none checked, the first photo listed.

  Opened with a card as its source, the keyboard focus is in Import name, its text selected. The first thing typed names the import and Return then imports ([0086](0086-import-in-a-window-of-the-dialog-host.md)), unless Import name is disabled. Otherwise, a card or not, the focus is on the grid's active cell.
- **With Keep open on** (20a2):
  - the checks clear once the import starts;
  - each photo is marked imported as the job's `Imported` events name it;
  - from 20c the source is checked again when the job ends (below), the one job-end check;
  - from 20c, with the volumes as they come and go, the sheet lists the next card as one comes in.

  A photo of an import queued or running shows "Being imported" on its cell. Its check box is disabled and left out of Select new and Select all until its job ends. No gesture changes its check, a Shift range included, so a second press never copies it twice.
- **The larger look** (20b) is darktable's lighttable preview. While W is held, the active photo's embedded picture fills the grid's area, with its line "DSCF1037.RAF · 15 Nov 14:02 · checked". ← and → move to the next photo and Space checks it. Letting go shows the grid at the photo last shown. Return stays Import.

### The Import tool

The sheet's column holds one tool, **Import**, a utility whose place is the Import sheet ([0086](0086-import-in-a-window-of-the-dialog-host.md), [0093](0093-one-tool-model-processing-tools-and-utility-tools.md)): its header as every tool's, the title, ↺ (Default settings), the presets button and ⋯; its parts collapsible groups (`CollapsibleGroup`), in this order:

| Group | Rows, with darktable's defaults unless said | Slice |
| --- | --- | --- |
| **Source**, open | Places: cards and drives first (a card marked as one, with **Eject**; the drive the system starts from left out, its folders being Pictures and Home), Pictures, Home and the person's own places, with darktable's ＋, − and ↺; Folders, Collections' tree of the chosen place; Include subfolders (darktable's "recursive directory", off), on and disabled for a card, whose `DCIM` is always listed whole; Select only new photos (on) | 20a1: the cards and drives mounted as the sheet opens, Pictures, Home and Folders, a card's `DCIM` whole; 20a2: the person's own places, ＋, − and ↺, Include subfolders, Select only new photos; 20c: Eject |
| **Destination**, open | Import name; Folder; Subfolder (below) | 20a1: the rows, Folder at the folder open, Subfolder's fixed choices; 20a2: Folder's ⌄, its recent folders among them; 20c: the menus' other recents |
| **Naming**, open | Keep original file name (off); File name (`$(YEAR)$(MONTH)$(DAY)_$(SEQUENCE).$(FILE.EXTENSION)`), disabled while the original name is kept | 20a1: the original names only; 20a2: both rows |
| **Metadata**, closed | Initial rating (No rating by default), Ignore EXIF rating, Apply metadata, darktable's metadata fields each with "from XMP", Keywords | 20b |
| **Filters**, closed | Ignore non-raw files (off); Show already imported (on); Date taken later | 20b |
| **After import**, open | Open the destination (When the import starts, darktable's and the default; When it ends; No); Verify the copies (below) | 20a1: when the copy ends; 20a2: the three choices; 20b: Verify the copies |

- **A row of a later slice is drawn disabled,** with the tooltip "Comes in a later version", and is never hidden ([0086](0086-import-in-a-window-of-the-dialog-host.md)). In 20a1 these rows are disabled: Include subfolders, Select only new photos, Folder's ⌄, Keep original file name, on, File name, and Open the destination's When the import starts and No. Metadata and Filters are disabled until 20b.
- **No free text in the tool.** What a note would say is in its row's tooltip, which is also the row's accessible description: Import name's what it fills; Folder's the sample path, whether the photos go into a new folder or an existing one with its count, and that nothing there is replaced; Subfolder's which date it uses; File name's the sample name and how a taken name is continued; a disabled row's reason. The footer's summary shows the free space, the destination and whether its folder is new, so nothing is in a tooltip alone.
- **A problem is a warning button on its row,** the warning sign at the row's end. Its tooltip says what is wrong and its menu holds the fix. The problems are:
  - an unknown variable ("Did you mean $(MONTH)?", with **Use $(MONTH)**);
  - on Folder, with Choose a folder…: a folder that cannot be made or written, a destination that is the source, lies inside it, or is anywhere on a card the source is on, or too little space;
  - the dates mixed (below).

  A problem that stops the job is drawn in `error`, with its field's text in `error` and no outline round it. It disables Import, and its words are the primary button's reason.
- **A source already on this computer,** a folder on a fixed disk: Folders' tooltip says the photos are already here, and ⋯ holds **Open Folder Instead** (20a2), which opens that folder where it is and closes the sheet.
- **The booleans are toggles,** as every sheet's ([0086](0086-import-in-a-window-of-the-dialog-host.md)), where darktable's import dialog has check boxes.
- **Backup** (20d), a group after Destination: a second destination, the same subfolders and names under another folder, each copy made and checked as step 19's checked copy is ([0101](0101-folders-first-libraries-optional.md)). Until 20d, the Help topic `import` shows how to back up an import with Copy to… (step 19).
- **Adjustments,** a group after Phase 3: a style applied to each photo as it lands.

### Destination

| Row | What it is | Default | Setting |
| --- | --- | --- | --- |
| **Import name** | darktable's "import job", filling `$(IMPORT.NAME)`, Apertrust's name for darktable's job code: the value that changes on almost every import, first. Disabled when no active folder or file name pattern, its row enabled and not empty, uses `$(IMPORT.NAME)` (File name's not active while Keep original file name is on), its tooltip "No folder or file name uses the import name" | `no_name` | `import.job_code` |
| **Folder** | darktable's base folder: a path row, its label on a line above the field, with its ⌄ and the folder button | `$(FOLDER.OPEN)`, the folder open in the app | `import.base_folder` |
| **Subfolder** | darktable's subfolder pattern, worked out for each photo once its capture date is read, as darktable's is, so `$(EXIF.YEAR)` and its kin make one folder for each day taken; empty means straight into the folder. A path row, its label above the field, with its ⌄ | Empty, straight into Folder, where darktable's is `$(YEAR)$(MONTH)$(DAY)_$(JOBCODE)` | `import.subfolder` |

- **Folder is the folder open in the app by default,** `$(FOLDER.OPEN)`. It is a variable of Apertrust's own that darktable has not, and darktable's base folder is `$(PICTURES_FOLDER)/Darktable`. The variable is the folder the Browser shows as the sheet opens. The client sends it in `Places` beside the person's folders. So an import goes into the folder being worked on, or into Subfolder under it where Subfolder is not empty.

  Where Folder's pattern reads it and no folder is open (photos opened alone, nothing open, or the CLI, which has none), Folder is the default folder (`import.default_folder`) instead. That holds for the preview, the copy and the check's trees alike, chosen in one place. Export expands the variable too where the client sends it.
- **Subfolder is empty by default,** so an import goes straight into Folder, the folder being worked on. darktable's default makes a folder for each import, `$(YEAR)$(MONTH)$(DAY)_$(JOBCODE)` dated today. With Folder the folder open, the photos belong in it, not one level below. darktable's pattern is Subfolder's One for each import, one click away.
- **Folder's ⌄** (20a2) **sets Folder, and changes Subfolder only where an item says so:**
  - under **New subfolders in**, the default folder (`import.default_folder`, `$(FOLDER.PICTURES)/Apertrust`, Settings › Import's Default folder), then the recent base folders (20c); picking one while Subfolder is empty also puts back One for each import, so new subfolders are made;
  - under **Into an existing folder, no subfolder**: the folder open now, where one is, and the folder last imported into, then the recent folders, Open Recent's list, each with its place. Picking one also empties Subfolder, which its item's accessible name says;
  - no **Choose a folder…**: the row's folder button is the system's folder chooser.
- **Subfolder's ⌄** (20a1) **sets Subfolder alone,** each choice with its pattern: **One for each import** (`$(YEAR)$(MONTH)$(DAY)_$(IMPORT.NAME)`, darktable's default, dated today), **One for each day taken** (`$(EXIF.YEAR)$(EXIF.MONTH)$(EXIF.DAY)_$(IMPORT.NAME)`), **Named after the import** (`$(IMPORT.NAME)`), **None: straight into the folder** (the default), then the recent patterns (20c).
- **The dates mixed** (20a2, with File name): Subfolder may date its folders by the day taken while File name dates its names by today. While that is so, Subfolder carries a warning button with the tooltip "Folders are dated by the day taken, names by today". Its menu has one item, **Date the names by the day taken too**, which puts `$(EXIF.YEAR)`, `$(EXIF.MONTH)` and `$(EXIF.DAY)` in File name for today's.
- **No Override today's date row,** a departure from darktable's rows: One for each day taken dates the folders from the photos themselves, which is what a shoot imported days later needs, and a field cleared after every import is one more row for a rare case. `import.date_override` and the CLI's `--date` stay for scripts; the sheet never shows it or sends it.
- **The menus only set the rows,** so nothing in them is out of a script's reach: a script sees `import.job_code`, `import.base_folder`, `import.subfolder` and `import.date_override`, and the CLI's flags.
- **The destination stays as it was between imports,** as darktable's settings do, an existing folder chosen for one import included, which the UX pass's usability tests watch; the footer always names it. **Default settings** (↺) puts Folder back to its default, the folder open (`$(FOLDER.OPEN)`), and Subfolder to empty.
- **Two keys for the folder:** `import.base_folder` is this import's Folder, which the ⌄ and the folder button change; `import.default_folder` is the person's usual one, set in Settings › Import, so picking an existing folder for one import never loses it, and Folder where Folder needs the folder open and none is.
- **No folder is made until a photo is about to land in it.** It is made just before its first photo's temporary is written there. A folder the import made that is left empty, by a cancel or a failure, is removed, as darktable removes an empty film roll's folder. A folder that was there before is never removed.

### The grid

- **The Browser's grid,** as [0086](0086-import-in-a-window-of-the-dialog-host.md)'s, shows the camera's embedded picture. It is asked for only for the cells in sight. The command is `LibraryCommand::SourceThumbnails { listing, photos, size }`, with the `ListSource`'s number and the source's files by path. `Thumbnail` events in that number answer it, and it is read with no folder open. The pictures are cached by fingerprint, so the destination's grid shows them at once.
- **Day headings** (20a2), while sorted by capture time: "Saturday 15 November · 16 photos, 14 checked", each with a three-state check box for its photos.
- **A photo imported before** carries a mark at its picture's bottom right (Lucide's `circle-check`), and its tooltip names where its copy is. It is left unchecked, with its picture dimmed. Checking it copies it again, which the footer says, unless the same file is at its destination, in which case it is skipped (A name taken, below). A source with nothing new says "All 412 photos on EOS_DIGITAL are already imported."
- **What is not done yet is said.** Until 20b only raws are listed. From 20a2 the heading counts what is left out ("40 raws · 860 other files not imported in this version"). With no source, the empty state adds "A phone connected by cable doesn't show here yet: copy its photos to a folder first."

### Already imported: told by the destination alone

No record is kept and nothing is written on the source.

- **Where it looks:** Folder's whole tree, with its pattern expanded up to its first variable that is not a fixed folder's (`$(FOLDER.HOME)`, `$(FOLDER.PICTURES)`, the folder open and the like). By default that is the folder open and everything under it, or `~/Pictures/Apertrust` with none open. So a card put back on another day, whose photos would go into another dated subfolder, is still recognised.

  Whenever Folder's tree does not already hold the default folder's (`import.default_folder`), that tree is walked too. So a card imported before under `~/Pictures/Apertrust` is still known when this import goes into an album folder elsewhere, or into one folder of that tree.

  The source's own folders are left out of the walk, so a source inside a tree never matches itself.
- **Also the recents** (20c): the trees of Folder's ⌄'s recent base folders and of the recent folders imported into. Each is walked as the default folder's is, so a card imported before into an album folder or onto a share is still known. The bar's counts' tooltip names where the check looked ("Looked in ~/Pictures/Apertrust and 3 recent folders"), from `SourceChecked`'s folders.
- **Candidates first:** a candidate is a file in those trees with the size of the source photo's main file and its camera name. The main file is a raw, or from 20b a photo's only image file, a JPEG alone among them. The camera name is either the file's own name, or the camera name its `.apxmp` keeps in `xmpMM:PreservedFileName`. Every copy Import names otherwise than its source carries that name, one with `_01` added included. The trees are listed for names and sizes alone. A name is read from a sidecar only for a file whose size matches.
- **Then the fingerprint** ([0053](0053-finding-folders-and-photos.md)), the size and BLAKE3 over the first and last 64 KiB, read from both files, confirms each candidate; a source photo with no candidate is new without reading it. A card of 5,000 photos already imported reads about 640 MB from it, an estimate of 7 s on a UHS-I card; a new card reads nothing beyond its listing.
- **A match is a probable one:** two different photos of one name and size whose first and last 64 KiB agree would be taken for one. The mark only leaves the photo unchecked, shown, its copy named, so the person can check it; the copy never skips a photo on its fingerprint alone (below). A candidate whose fingerprint cannot be read without downloading it, a cloud file not on the disk ([0053](0053-finding-folders-and-photos.md)), leaves the photo marked as probably imported, unchecked and shown with the candidate's name, until that file is on the disk.
- **A photo of several files,** a raw and its JPEG from 20b, counts as imported once each of its files is there. One whose raw's copy is at this import's destination and whose JPEG is not counts as new for the JPEG alone, and its import copies the JPEG beside the raw's copy, under its name, never touching the raw. One whose raw is found only elsewhere in the trees counts as imported before; checking it copies the whole photo to this import's destination.
- **What it does not know:** a photo moved out of every tree the check walks, or imported under a folder outside them, counts as new. Another computer whose folders are the same share knows what this one imported.

### The copy

`LibraryCommand::Import { photos, settings }`, the photos checked, a job of kind `import` on darktable's `UserForeground` queue, cancellable, as `dt_control_import` ([0057](0057-jobs-as-darktables-control-jobs.md)).

- **One photo at a time, in the order of their paths,** as darktable's import job sorts them (`_sort_filename`), whatever the grid's sort. So `$(SEQUENCE)` numbers them in that order. They come from one source. A raw and a JPEG of one shot keep one name, as darktable's `dt_has_same_path_basename`.
- **Copy, never move, erase or overwrite,** step 19's checked copy ([0101](0101-folders-first-libraries-optional.md)). Each file is streamed into a hidden temporary in the destination folder. Then it is renamed into place by a rename that refuses to replace a file, so a copy is whole or absent. On a share with no such rename, a look just before a plain rename does the same job ([0101](0101-folders-first-libraries-optional.md)). The copy's modified time is set to the source's. Nothing is written on the source. A destination folder is made as its first photo lands, and one the import made and left empty is removed as the job ends.
- **Verify the copies** (20b, `import.verify`) is step 19's check. Each copy is read back past the system's cache and compared with its source's hash before its photo counts as landed. A copy that differs is removed, and that photo fails alone.

  It is on by default. The source is hashed as it is copied, and only the destination is read back. The read-back costs about 1.3 s a GB to a local SSD whatever the card. It is 2.5 to 5% of a card import's time from a USB 2 reader and 22 to 23% from one reading at 165 MB/s ([library.md](../library.md#why-verify-the-copies-is-on-by-default)). A bad copy found before the card is formatted is worth that cost, and the setting turns it off.
- **A photo lands as one.** Its sidecars and its JPEG go first. Its main file is renamed into place last: its raw where it has one, else its only image file (20b). So a photo counts as landed once its main file is there. A photo whose main file did not land has the files it copied removed, as its temporary is. A name counts as taken where any of a photo's files is there, so a sidecar a crash left is never overwritten. The destination check and Try again skip each file that landed.
- **A name taken:** a sequence continues after the last file there (File name's tooltip: "Continues after 20261115_0214, already there"). Under original names the copy gets `_01`, then `_02`.

  A photo is skipped when its file at the destination, under its name or one of its `_01` names there, is the same byte for byte. The comparison is of the whole file, as the copy reads the source. Its sidecars, and from 20b its JPEG, missing beside that copy are copied alone under the copy's name, never over a file there.

  A sidecar there that differs from the source's, a diverged edit, is never written over.
  - From 20a2, after step 12, the source's edit comes in beside the one there as two virtual copies, as [0052](0052-comparing-two-copies-of-a-sidecar.md) keeps a diverged edit.
  - Until then the photo is skipped and its sidecar not copied. Folder's tooltip counts such photos ("2 are already there with an edit of their own; their edits on EOS_DIGITAL stay there") and `Imported` names each.

  From 20b a JPEG there of the copy's name that differs from the source's is left as it is ("1 has a different JPEG there; it stays as it is"), and `Imported` names it too.

  Any other checked photo is copied, one imported before included. The footer's count of photos copied again leaves out those that will be skipped.
- **Carried with each photo,** renamed with it: its `.apxmp` and `.apdata`, and darktable's `IMG.ARW.xmp` as it is ([0051](0051-importing-darktables-edits.md)). The source's sidecar is never written; the copy's names its new photo.
- **A copy named otherwise than its source,** by a pattern or with `_01` added, keeps its camera name in `xmpMM:PreservedFileName` in its `.apxmp`, as darktable writes it. That is what "already imported" finds it by. It means one sidecar for each such photo. Otherwise Import writes no sidecar unless Metadata sets something: a rating, labels, keywords and fields as values beside the edit, never steps ([0110](0110-the-metadata-tool-groups-after-exif-and-iptc-metadata-as-values-beside-the-edit.md)). The initial rating is none by default, where darktable's is 1 star.
- **Failures,** as [0056](0056-export-as-an-engine-job.md)'s for export: a photo's own failure is that photo's and the import goes on; the source or the destination failing (the card removed, the disk full, a share dropped) stops it. The copies made stay. Try again (`RetryJob`) copies what is left. Cancel leaves the copies made and no temporary.
- **Problems are shown before Import** as warning buttons on their rows. Each one that stops the job disables Import with its reason. The problems are an unknown variable, a folder that cannot be made or written, a destination that is the source, lies inside it, or is anywhere on a card the source is on, and not enough space. The CLI refuses a date darktable cannot read in `--date` or `import.date_override` the same way.
- **The destination opens** when the copy ends in 20a1, where at least one photo landed, whether the job finished, stopped or was cancelled. It does not open where nothing was copied. From 20a2 it opens as After import says, by default as the first photo lands.

  It opens as a way in and a recent, the folder Collections opens, with no photo opened. The photo being edited has its edit saved, as every change is, and closes.

  Where the patterns make several subfolders, their deepest common folder is the one opened. The first subfolder is chosen in Collections' tree as a click chooses it. The others list as they are chosen, each listing its own photos as any folder does.

  From 20a2, after step 10, the session adds each photo copied into the folder the Browser shows to its index. So the Browser fills as they land and never reads the folder again.
- **At the end, a notice** (20a2, step 12): "Imported 214 photos into 20261115_Wedding", with **Back to 2026-10 Lisbon** where the import replaced what was open, which opens it again with its active photo. There is no Undo; copies are removed with Delete (step 19).
- **Whether the card can be formatted** (20c): the job checks the source again as it ends. The photos it copied count as imported without a second read. The job's row and the notice say **"Nothing new is left on EOS_DIGITAL"**, or "3 photos on EOS_DIGITAL were not copied", with **Eject EOS_DIGITAL** beside it.

  A photo counts as not copied, and is named, if any of its files or its edit stayed on the card. That covers a JPEG or a diverged sidecar left by a clash (A name taken, above) and a file that failed. So "Nothing new is left" is said only when every file of every photo on the card has its copy.

### A card coming in

A card is a mounted volume with a `DCIM` folder at its top.

- **While one with photos not imported is in,** the Toolbar's Import… and Collections' ([0090](0090-export-as-a-photos-tab-tool.md)) gain a dot, each with the tooltip "EOS_DIGITAL: 214 new photos". Import opens with the card chosen. **When a card is connected** (`import.card_connected`: Do nothing, Mark Import, the default, or Open Import) lets Import open by itself.

  The volumes mounted and their free space come from `apertrust-library` through `sysinfo`'s disk part. They reach clients from the session (What a script sees, below), so the CLI has the free space too.

  A card coming in or going is noticed by reading the volumes every 3 seconds while a client watches (`WatchCards`, `StopWatchingCards`). `CardIn` answers with its new photos, and `CardOut` answers a card going. The system's own notifications of volumes coming and going, in `apertrust-display`'s platform code, may replace the reading later, as Eject stays there (20c).

  Counting a card's new photos is a `SystemBackground` job, never in the jobs window.
- **Eject** (20c), an action, never a setting: **Eject EOS_DIGITAL** at the job's end, beside what is left on the card (above), and on the card's row in Source's Places, the system's eject through `apertrust-display`'s platform code, disabled while a job reads the card. An automatic eject setting may come later.
- **A card opened with Open Folder…,** or any folder inside one, opens view-only. This is a fix ahead of Import, on its own. No rating, label, edit or sidecar is written on it, so a card browsed as a folder is never written to, not only in Import. A banner says "EOS_DIGITAL is a camera card: shown for viewing only. To work on these photos, import them." Its **Import…** opens the sheet with the card chosen.
  Export refuses a destination inside a camera card's `DCIM`, at any depth, with no confirmation to override it, and a reason that names the card and says to choose a folder outside `DCIM` or off the card: "FOLDER is in the DCIM folder of the camera card EOS_DIGITAL: choose a folder outside DCIM, or off the card". The rest of the card, its top and any other folder, is the person's to write in, with no warning. The destination is judged at the nearest folder of its path that exists, since the folder an export makes has no disk of its own yet, and by the first part of its path below the card's mount point, `DCIM` whichever way its case is spelled, as FAT does not tell them apart. The path is judged where it leads, a part at a time as the system follows it: a symbolic link is followed, and every folder the export would make on its way is judged as well as the last, since making one writes in its parent, so `DCIM/new/../../out` is refused where the system makes `DCIM/new` first. The mount point is resolved the same way to compare with them. For a pattern with variables, such as the default `$(FILE.FOLDER)/apertrust_exported/$(FILE.NAME)`, each photo is judged by its own folder and the others go on; for a fixed folder in `DCIM`, the whole job is refused before any photo. The Export tool's preflight tells it before the job runs.

### What a script sees

- **The settings** are `import.*`, in two groups:
  - The job's own settings have owner `import`. They are generated by `apertrust-library`, kept by the app and read by the CLI. They are `base_folder`, `default_folder`, `subfolder`, `file_name`, `keep_original_name`, `job_code` for Import name, `date_override`, the rating and metadata, the source's options and After import's.
  - The sheet's own settings have owner `app`. They are the places, the folder, the folder last imported into, from 20c the menus' recents, and [0086](0086-import-in-a-window-of-the-dialog-host.md)'s column width, Keep open and Zoom.

  Settings › Import shows darktable's preference rows. Default folder (`import.default_folder`) and Subfolder are built. File name pattern and Keep original file name come with 20a2. When a card is connected comes with 20c. The schema gains each key with the slice that first uses it.
- **The commands** (decision [0054](0054-four-layers-for-the-librarys-code.md)'s layer 4), each event carrying its command's number in `open` but `Volumes`:
  - `ListSource { source, include_subfolders, base_folder, default_folder, places }` is a cancellable `UserBackground` job of kind `import-source` with no progress, shown in the sheet alone.
    - It lists a card's `DCIM` whole where `source` is a card, its root or any folder inside it. Otherwise it lists the folder alone.
    - `include_subfolders` is off until 20a2. The field is there so the command keeps its shape.
    - `base_folder` and `default_folder` are the patterns as the settings hold them (`import.base_folder`, `import.default_folder`).
    - `places` is the client's `Places`: the home, Pictures and desktop folders, the user name and the folder open in the app. The client sends it since the engine reads no platform folder ([0043](0043-settings-and-apertrusts-folders.md)).

    It is answered by these events, in order:
    - `SourceListed` chunks of at most 256 files. Each file carries its path relative to the folder listed, which the chunk names, its size, its modified time and whether it is on the disk. The last chunk says `done` and counts the other files left out by kind, non-raws and sidecars.
    - `SourceTaken`, once: a capture time for each file with the camera's make and model.
    - `SourceChecked`, against the trees above.
    - `SourceFailed`, in their place, on failure.

    It is cancelled by the next `ListSource`, or by `CancelListing { listing }`, with its number, as the sheet closes.
  - `SourceChecked` gives each photo's state in the listing's order: new, imported before with where its copy is, or probably imported with its candidate. It comes in chunks of at most 256. Each chunk says how many are checked of how many, so the bar can say "Checking against ~/Pictures/Apertrust… 2,400 of 5,000". The last chunk says `done`.
  - `CheckSource { listing, base_folder, default_folder, places }` checks the listing again as Folder changes and, from 20c, when an import into the trees ends. It cancels the check still running, which sends nothing more.
  - Each check is numbered within its listing, the listing's own first. Its `SourceChecked` names that number and the folders it walked. The sheet keeps only the latest check's.
  - `SourceThumbnails { listing, photos, size }`, The grid's, above.
  - `SourceSubfolders { folder }` gives a place's subfolders for the Folders tree. It is a cancellable `UserBackground` job, as `Subfolders` is. It is served whatever folder is open, or none, since `Subfolders` refuses a folder outside the open folder's tree. `SubfoldersOf` answers it in its own command's number, and `CancelListing` drops it.
  - `ListVolumes` is a `UserBackground` job with no progress as the sheet opens. `Volumes` answers it with each card and drive mounted. Each entry has its name as the system's file manager shows it, its mount point, whether it is a card, whether it is removable, and its free space. `Volumes` answers no command and carries no number. A card's coming and going is told by `CardIn` and `CardOut` instead (above).
  - `PreviewImport { photos, settings }` is a `UserForeground` job with no progress, as Export's preview is. `ImportPreview` answers it. The rows' tooltips and warning buttons show what it holds:
    - the sample paths and folders;
    - whether each folder is new or there already, and its count;
    - the dates each pattern uses;
    - the clashes;
    - the photos imported before among those checked;
    - the size and the free space;
    - the problems with their fixes.
  - `Import`, with `Imported` chunks naming each source and its copy.
  - The sheet keeps the latest `ListSource`'s and `PreviewImport`'s numbers. It marks photos imported only from the `Imported` of an `Import` it sent from the listing it shows. So another import's events change nothing, a card of the same name included. The folder's filter on the latest `Open` does not apply to them.
- **What the copy gives Import** is a set of small additions to the checked copy's `copy` module. They are built with the copy job, and Move to… and Copy to… keep the same names. The additions are:
  - the destination's main file name, with the companions following it;
  - the copy's `.apxmp` written with `xmpMM:PreservedFileName`;
  - a whole-file comparison with a file already at the destination;
  - the folders it made reported back.
- **darktable's variables live in `apertrust-base`,** as its module `variables` with `Places` beside it: the one crate both `apertrust-library`, which expands Folder's pattern for the check and the copy, and `apertrust-export` may depend on. The module uses only `apertrust-base`'s own `wire::Id`, serde and thiserror, so the move adds nothing to either crate's tree; `apertrust-export` re-exports both under their old paths.
- **The CLI** has its flags named after the tool's rows. With 20a1 the command is `apertrust-cli import SOURCE [--folder DIR] [--subfolder PATTERN] [--name NAME] [--dry-run]`. It imports only new photos, under their camera names, and `--dry-run` prints the preview. With 20a2 it takes several sources (`SOURCE...`), `--file-name PATTERN | --original-names`, `--date D` and `--all`, which imports the photos imported before too. `--folder` sets `import.base_folder`, and `--name` sets `import.job_code`.

### The slices

| Slice | Delivers | Needs |
| --- | --- | --- |
| **20a1**, the first | The library's side: `ListSource` (a card's `DCIM` whole, or a folder; raws only), the destination check over Folder's and the default folder's trees, by size and camera name then the fingerprint, nothing written on the card, the source's thumbnails, the volumes mounted with their free space, a place's subfolders, `PreviewImport`, and the copy job on step 19's checked copy, whole or not at all, never overwriting, in path order, the sidecars and darktable's `.xmp` carried, cancellable, with its failures and Try again; `apertrust-cli import SOURCE [--folder DIR] [--subfolder PATTERN] [--name NAME] [--dry-run]`; the sheet frame ([0086](0086-import-in-a-window-of-the-dialog-host.md)); the Import sheet, opened by Ctrl+I, File › Import…, the Toolbar's Import…, Collections' Import… and the card banner's Import…, its grid of embedded thumbnails with check boxes, the already-imported mark, the new photos checked, Select new, all and none; the Import tool with Source (the volumes mounted as the sheet opens, and a folder from Pictures, Home or Folders' tree), Destination (Import name, Folder at the folder open, Subfolder's fixed choices), Naming (the original names) and After import (the destination opened), the tooltips and the warning buttons for the sample path and the problems, the later rows drawn disabled; Return in Import name pressing Import; the footer's Help drawn disabled, and Checked only, Sort, Zoom and Keep open not drawn; the job, "Importing 120 of 214 photos" with Cancel, the destination opened as it ends where at least one photo landed, and the photo being edited closing with its edit saved | Step 19's checked copy; the setting rows ([0086](0086-import-in-a-window-of-the-dialog-host.md)); the card opened view-only, ahead of Import |
| **20a2** | The destination filled as photos land, After import's three choices, When the import starts the default (after step 10); the notice with Back to …, and a diverged sidecar's edit kept as a second virtual copy (after step 12; until then such a photo is skipped and named); day headings, Checked only, Sort and Zoom; Keep open; Places' own places with ＋, − and ↺; Include subfolders; Select only new photos; Folder's ⌄ with the default folder and Into an existing folder, the folder open, the one last imported into and the recent folders; Keep original file name and File name, with the dates-mixed fix; ⋯'s Open Folder Instead; the start window's Import…; the counts of files not imported; Settings › Import's four rows; the CLI's other flags | Steps 10 and 12 for live filling, the notice and the two copies; the rest nothing more |
| **20b** | Metadata; Filters; a raw and its JPEG as one cell, a JPEG left behind imported beside its raw; non-raws listed and copied, of the formats the app opens by then ([0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)); the larger look while W is held; Verify the copies, on by default | Steps 14, 15 and 17; step 19's spike |
| **20c** | The Import tool's presets, the three built in; Folder's recent base folders and Subfolder's recents; the check widened to the recents' trees, the counts' tooltip saying where it looked; the card's dot and its setting; the source checked again at the job's end, "Nothing new is left on EOS_DIGITAL", with Eject at the end and on the card's row | The presets API every tool shares |
| **20d**, in Phase 3 | Backup: a second destination, the same subfolders and names under another folder, each copy checked | Step 19's checked copy |
| After Phase 3 | Adjustments with styles; Filters' Date taken | none |
| Later | Cameras and phones through libgphoto2, once its exception to [0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md) is decided; an automatic eject setting, beside the action | none |
| Never | Erasing a card, moving the photos, overwriting a file | Principle 3 |

### Presets

The Import tool's presets (20c), from its header's presets button as every tool's, hold every setting of the tool and never the source or the checks; kept as `.appreset` files in `presets/import/` ([0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)). Two built in, **Original names** (Keep original file name on) and **By capture date** (Subfolder's One for each day taken and the file name `$(EXIF.YEAR)$(EXIF.MONTH)$(EXIF.DAY)_$(SEQUENCE).$(FILE.EXTENSION)`), the rest of each at darktable's defaults; then the person's own. darktable ships none. The default settings, which ↺ gives, are darktable's own patterns but for Subfolder, empty, whose One for each import gives darktable's in one click, so no preset repeats them.

### Deliberate differences from darktable

Apertrust differs from darktable in these ways:

- It is a tool beside a grid, not a list in a dialog.
- Folder is the folder open in the app by default, through a variable of Apertrust's own, `$(FOLDER.OPEN)`. darktable's base folder is `$(PICTURES_FOLDER)/Darktable`.
- Subfolder is empty by default, straight into Folder. darktable's makes a dated folder for each import.
- Thumbnails are always shown, for the cells in sight.
- "Already imported" is told by the destination, not by a database field. It is also looked for under the default folder. It has its own key beside this import's Folder, where darktable's preference and dialog share one.
- There is no first-time alert about the base folder, since the footer always names the destination.
- It has the checks, not a selection.
- A card's `DCIM` is listed whole.
- A taken original name gets `_01`, and an identical photo is skipped. darktable switches to the pattern.
- The sidecars and darktable's `.xmp` are carried.
- Problems are shown before Import, as warning buttons with their fixes.
- The sample path, new or existing folders and the dates used are in the rows' tooltips.
- Folder and Subfolder have menus of choices.
- There is no Override today's date row.
- It never overwrites.
- Open the destination is a choice, and Back to … comes after it.
- A card opened elsewhere is view-only.
- There is no initial rating.
- Three presets are built in, where darktable ships none.
- The copies are verified, and there are a backup copy and Eject at the job's end. darktable has none of these.
- Return in Import name imports.

## Options considered

- **A card noticed from the system's notifications first** (DiskArbitration, `WM_DEVICECHANGE`, udisks). It needs platform code on each of three systems before the mark can show. Reading the volumes every 3 seconds costs about 11 ms a read on the M4, under 0.5 % of a core, and needs none.
- **A record on each computer** of what was imported, in the user data folder: a second truth beside the files, unknown to another computer and lost with the user data folder, while the destination says what is really there. The recents' trees (20c) cover the folders imported into elsewhere.
- **An "Also look in" list** in Settings › Import, for an archive the photos were moved to: one more setting to keep, for a move the recents mostly cover.
- **A hidden file written on the card:** writes on the person's card (principle 3), and cameras may object to it.
- **darktable's database field,** the file name and time: folder mode has no database ([0046](0046-sidecars-are-the-truth-folder-mode-library-and-project.md)).
- **Import into a library or a project's capture folder:** no file is a library, so Import… copies into a folder in every case, and a Library adds a folder as it is ([0101](0101-folders-first-libraries-optional.md)).
- **Only the path the pattern would give:** a card put back on another day goes to another dated subfolder and looks new.
- **Only Folder's tree:** a card imported before under the default folder looks new when this import goes into an album folder elsewhere.
- **Fingerprinting every raw in the trees:** 128 KiB of every photo read on every import; the size and name narrow it first.
- **Whole files compared for the mark:** a 30 MB read of each candidate on both sides on every opening; the mark leaves the photo shown and checkable, and the copy compares whole files where it would skip.
- **Skipping a whole photo once its raw is there:** a JPEG left on the card by a raw-only import would never come.
- **The grid's sort or capture order for the copy:** two orders for one card's sequence numbers, where darktable's import job sorts by path.
- **One Folder field for the whole destination, with recents.** It departs from darktable's two settings, its preference rows, the keys and the CLI's flags. At the column's 296 to 440 points the long pattern hides the part that varies. The tree for already imported and a backup's root would come from a pattern's fixed part. Two rows let the person who imports into an album change Folder alone and the traveller change Subfolder alone.
- **A New or Existing segment over the rows:** a mode of its own, a third setting over darktable's two, where Folder's ⌄ sets the same rows and empties Subfolder for an existing folder.
- **Override today's date as a row,** last and disabled while nothing uses today's date: one more row, cleared after each import, for a case One for each day taken covers. **In ⋯:** a setting that changes the names, out of sight.
- **Notes under the rows,** with the sample path, the date used, new or existing and the space. They are free text that moves the rows below it as it changes, and it wraps at the column's width in Ukrainian and Polish. Tooltips, the footer and warning buttons say the same.
- **darktable's base folder, as `$(FOLDER.PICTURES)/Apertrust`, for Folder's default:** every import lands in one place away from the folder being worked on, to be moved there after; the default folder keeps that place for photos opened alone and the CLI.
- **The folder open as a choice of Folder's ⌄ alone,** the default folder staying the default: a click on nearly every import, where the folder being worked on is where most imports go.
- **darktable's `$(YEAR)$(MONTH)$(DAY)_$(JOBCODE)` for Subfolder's default:** each import in a folder of its own, one level below the folder open, where the folder being worked on is where the photos belong; Subfolder's ⌄ gives it in one click as One for each import.
- **One for each day taken by default:** a wedding past midnight split in two, and each day in a folder of its own below the folder open; the ⌄ gives it in one click.
- **The destination reset at each opening:** darktable keeps it, and the footer names it on every import.
- **The folders made as the import starts:** an empty dated folder left by a cancel or a failure.
- **"Job code" or "Shoot name" as the label:** the first says nothing about what to type, the second fits a shoot but not every import; Import name is darktable's "import job" in Apertrust's words.
- **Original names and a capture-date subfolder by default:** a departure from darktable that the presets give in one click.
- **darktable's 1 star:** a sidecar beside every photo copied, and imported photos unlike opened ones.
- **Nothing when a card comes in,** or Import opening by itself by default: the first is easily missed, the second interrupts an edit.
- **A card opened with Open Folder… as any folder:** a rating or an edit written on the card, so the footer's "nothing on EOS_DIGITAL is changed" would hold only inside Import.
- **The sources in a column of their own,** as darktable's places and folders pane: three regions and a narrower grid.
- **darktable's folder clicked** for a card: a click into `100CANON` on every import.
- **darktable's switch to the pattern** for a taken original name, and copying an identical photo again: a surprise, and a duplicate.
- **darktable's `.xmp` left behind,** as its copy & import does: its ratings, labels and keywords lost to the copy.
- **Always opening the destination at the start,** as darktable: no way to import while working on another folder.
- **Non-raws from the first slice:** they need step 17's raw and JPEG groups first.
- **The whole sheet as the first slice,** after steps 10, 12 and 19: Import arrives late for live filling, the notice and the menus, none of which an import needs to work; the first slice opens the destination when the copy ends.
- **The library and the CLI before any sheet:** a photographer still has no way in from the app.
- **Verify the copies after Phase 3,** or off by default: the card is formatted on trust, where step 19 already builds the read-back.
- **On only where the read-back adds at most 10%:** the same machine lands on both sides of it, its reader deciding, so no measure gives one default.
- **Backup after Phase 3:** a travelling photographer keeps one copy until home; a second destination on step 19's copy is small.
- **The volumes from `apertrust-display`'s platform code:** `unsafe` code on three systems for what `sysinfo`'s disk part gives in Rust, and the CLI without the free space.
- **darktable's variables left in `apertrust-export`:** the library would depend on the export's writers to expand Folder's pattern.
- **Eject only as a setting,** Eject the card after each import. A card ejected by itself surprises someone about to import from it again. An action at the job's end is seen and predictable, and a setting may still come beside it.
- **The system's eject alone.** The end of the job is where the card's state is told.

## Consequences

- `apertrust-library` gains the import:
  - the source's listing;
  - the destination check;
  - the source's thumbnails;
  - the volumes and their free space through `sysinfo`'s disk part (MIT; the library itself keeps no `unsafe`);
  - a place's subfolders;
  - the preview and the copy, through `apertrust_base::fs`.

  `ops` gains the commands and events above, served by the session as jobs.
- `apertrust-base` gains darktable's variables and `Places`, from `apertrust-export`, which re-exports them; its variables gain `$(FOLDER.OPEN)`, and `Places` the folder open, which the app fills for Import and Export and the CLI leaves empty.
- The fingerprint is also computed for the destination check's candidates ([0053](0053-finding-folders-and-photos.md)); the jobs gain the kinds `import-source` and `import` ([0057](0057-jobs-as-darktables-control-jobs.md)).
- The settings schema gains the owner `import` with 20a1 and each `import.*` key with the slice that uses it, `import.default_folder` with 20a1 and `import.verify` with 20b, and Settings' Import page its rows with 20a2; `data/presets/import/` its two built-in files with 20c, Default settings coming from the tool's definition ([0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)).
- The app gains the Import sheet on [0086](0086-import-in-a-window-of-the-dialog-host.md)'s frame and the Import tool's declaration; the view-only rule for a card comes first, on its own; `apertrust-display` Eject (20c), and the volumes' notifications where they replace the 3-second reading.
- `apertrust-cli` gains `import` with 20a1, its other flags with 20a2.
- [library.md](../library.md#import-in-folder-mode) describes the library's side, [gui.md](../gui.md#the-import-sheet) the sheet, [settings.md](../settings.md) the settings and [roadmap.md](../roadmap.md#the-librarys-steps) the slices; the Help topic `import` says how to back up with Copy to… until 20d; the wireframe's Import sheet board draws it.
