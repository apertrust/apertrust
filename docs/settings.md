# Settings and folders

## In short

Apertrust declares each setting once, in the schema file `data/settings.schema.toml`. The crate that owns a setting generates a typed static for it at build time. A store reads and writes the person's `settings.toml` in the user data folder, and `--conf` overrides a value for one run. The Settings dialog draws a row for every setting that names a page and a group. The same folder holds `state.toml` (the recents and what was open last), the workspaces, the presets and the styles. This document also covers the cache folder's place, and how an edit is kept safe from another user data folder or another build. [Decision 43](decisions/0043-settings-and-apertrusts-folders.md) records the design. What the desktop app keeps in its settings file and how it draws the Settings dialog are [gui.md](gui.md#settings-and-workspace)'s. The crates' state is in [crates.md](crates.md).

### The rules a change keeps

- **A setting is declared once,** in the schema, with its id, `owner`, `kind`, `default` and `applies`. Code reads the generated static, as `settings.get(&SCALE)`, never a string key ([The settings schema](#the-settings-schema)).
- **The schema holds no English.** Words are Fluent ids that follow from the setting's id, such as `setting-<id>-label`. A test holds every message of a setting on a page in en-GB, uk and pl.
- **A choice names its Rust type,** which implements `Choice`. A default no value has fails the build.
- **Each owner's crate generates its own settings.** The engine never opens a folder or reads a file of settings: the binaries read the store and hand it plain options.
- **A settings file never stops Apertrust.** A missing key is its default. A value that cannot be read gets its default with a warning, and a number out of range is read as the nearer end. Unknown keys stay. What was typed for the run (`--conf`, `--adapter`, `--backend`, a user data folder given explicitly) is never ignored: a bad one is an error. Two are read and warned of instead: a `--conf` number out of range, read as the nearer end, and a `--conf` accent that is no `#RRGGBB`, the theme's accent used.
- **The file is written by merging.** The store writes on a thread of its own a second after the last change and on exit, and merges only the ids changed. A damaged file is set aside as `.bak`. A newer version's file is never overwritten. While the file cannot be written (a newer version's, a read-only one, or a write that failed) the Settings dialog says so in one line at its top (see Why changes are not saved, below).
- **`--conf` is checked first and never written.** A flag of its own wins, then `--conf`, then the file, then the default. A set or a reset of an overridden setting is refused.
- **Adding a setting never changes the version.** Before the first release a rename or a move does not either: the file stays at version 1 and the key is renamed. `MIGRATIONS` is empty.
- **The CLI never writes settings.** It reads through `Store::read_only`. The golden harness reads none.
- **One whole folder holds a person's set-up.** The app creates the user data folder and probes that it can write there. The CLI only reads. A folder given explicitly that cannot be used stops the start and never falls back to the platform's ([User data folders](#user-data-folders)).
- **One app instance and one window per user data folder** ([decision 89](decisions/0089-one-instance-and-one-window-per-user-data-folder.md)). A start with flags for one run while the instance runs is refused.
- **Edits are beside the photos in every user data folder,** so `--user-data-dir` separates settings only. No build overwrites an edit a newer Apertrust wrote: it opens for viewing only. Versions rise for removals and changes, never for additions ([Edits in another user data folder](#edits-in-another-user-data-folder)).

### The owners of a setting

| Owner | Read by | Generated in |
| --- | --- | --- |
| `app` | The desktop app alone | The app's `build.rs` |
| `engine` | Every process that runs the engine: the app, the CLI and later the server | `apertrust-engine` |
| `export` | The Export tool's settings (decisions 56 and 90), kept by the app and read by the CLI's `export` | `apertrust-export` |
| `import` | Import's settings for the copy itself (decision 85), kept by the app and read by the CLI's `import` | `apertrust-library` |
| `tool:<id>` | A tool's setting (decision 29), kept by the client and sent with the commands that use it | `apertrust-tools` |

A setting's `applies` is `at-once`, `next-photo` or `after-restart`.

### How a setting reaches its row

1. The schema declares it. The generator, a library in `apertrust-base` behind a `codegen` feature, reads the schema, and the owner's `build.rs` writes typed statics into `OUT_DIR`. The statics together are the registry.
2. The binary chooses the user data folder with `Folders` and opens a `settings::Store` on the registry. The app's store holds its own settings with the engine's, the export's and the tools'.
3. `--conf` overrides are held over the file by `Overrides`.
4. Code reads a value with `get` and changes it with `set`. The store merges the change into the file.
5. The Settings dialog draws a row for each setting with a `page` and a `group`, by its kind or its `control`, in the schema's order.
6. The engine receives plain options, such as `GpuOptions` and the budget, from `Options::read`.

### Where the folders are

- **User data folder:** `--user-data-dir DIR` (with `--config-dir` and darktable's `--configdir` as aliases), then `APERTRUST_USER_DATA_DIR`, then the platform's: `~/Library/Application Support/Apertrust` on macOS, `%APPDATA%\Apertrust\config` on Windows, `$XDG_CONFIG_HOME/apertrust` (by default `~/.config/apertrust`) on Linux. On Android it is the app's files folder.
- **Cache folder:** `--cache-dir DIR` (or darktable's `--cachedir`), then `APERTRUST_CACHE_DIR`, then `<user data>/cache` where the user data folder was given by flag or variable, else the platform's cache folder. [cache.md](cache.md) holds the rest.
- **Apertrust Nightly** has folders of its own, for development builds.

### Its code

- `data/settings.schema.toml` is the schema.
- `apertrust-base` (`crates/base`) holds the generator, `Setting` and its kinds, the `Choice` trait, the store (`settings::Store`), `Overrides`, `Folders` behind a `folders` feature, and `MIGRATIONS` in `crates/base/src/settings/migrations.rs`.
- Each owner generates its registry in its own `build.rs`: the app, `apertrust-engine` (`apertrust_engine::settings`), `apertrust-tools`, `apertrust-library` and `apertrust-export`.
- The app's `state.toml` is `crates/app/src/recents.rs`. The Nightly rule is in `crates/base/src/build/version.rs`.

### Built and planned

- **Built:**
  - the schema and its generator, the store and `--conf`;
  - both folders and their flags, the cache's three settings and Apertrust Nightly's folders;
  - edits a newer Apertrust wrote opened for viewing only;
  - the Settings dialog's General, Import, Photos, Editing, Processing and Storage pages.
- **Planned:** whole numbers and folders in the schema, with the first setting that needs one. The record and colour kinds. The Shortcuts, Presets and AI pages. The Assistants page, with MCP. `library.keep_edits_here`, with the library's step 28. A copy `settings.toml.v<N>.bak` before the first write that migrates the file (decision 148).

### Checking a change

- `cargo build --workspace` runs the generators. A bad schema line fails the build and names the line.
- `cargo test -p apertrust-base` runs the generator's tests (`crates/base/src/settings/codegen/tests.rs`, among them `the_schema_is_read_and_its_ids_are_unique` and `a_default_out_of_its_range_is_refused`) and the store's (`crates/base/src/settings/store/tests.rs`, among them `every_kind_reads_and_writes_back_byte_for_byte` and `a_newer_version_is_read_but_never_overwritten`).
- `cargo test -p apertrust` includes `crates/app/src/tests/release_files.rs`, which reads each release's files in `crates/app/tests/fixtures/releases/` with this build. A change that renames or removes what `unreleased` holds regenerates its files in the same pull request.
- `-d settings` logs the user data folder and the cache folder with how each was chosen, and each value with where it came from.

## Details

### Status

- **Built:**
  - the schema with the boolean, number, choice, text, list and table kinds, a number's unit and factor, each setting's page and group, a row's `requires`, its `platforms` and its `control`, its generator and every owner's registry;
  - the store with the file's rules and the merge-write;
  - `--conf`;
  - the user data folder with its flags and variable;
  - the cache folder with its flag and variable, and the cache's three settings (decision 76);
  - development builds' own folders, Apertrust Nightly's;
  - edits a newer Apertrust wrote opened for viewing only;
  - the Settings dialog's pages of rows, and Storage's hand-built part.
  - The app opens the cache and its session keeps it within `cache.limit`, a change applying at once (decision 76).
- **Planned:** whole numbers and folders in the schema, each with the first setting that needs one; the Settings dialog's other hand-built pages, Shortcuts first.

### The settings schema

Every setting is declared once, in one schema file in TOML, `data/settings.schema.toml` (decision 45), as darktable declares its settings in `data/darktableconfig.xml.in`. Each table is one setting, for example:

```toml
# The interface's size, on top of the system's scale.
[scale]
owner = "app"
kind = "number"
min = 0.5
max = 3.0
step = 0.1
decimals = 2
default = 1.0
applies = "at-once"

[theme]
owner = "app"
kind = "choice"
type = "apertrust_ui::Builtin"
default = "dark"
applies = "at-once"
```

A setting holds:

- **its id,** the table's header: the dotted path of its key in `settings.toml`, its parts snake\_case (`scale`, `tools_panel.width`, `engine.memory_budget`, `tools.exposure.lightness`). It is stable within a file version. A key that moves is simply renamed before the first release, and from it needs a versioned migration ([below](#the-settings-schema), The migrations);
- **`owner`:**
  - `app`: read by the desktop app alone;
  - `engine`: read by every process that runs the engine, the app, the CLI and later the server;
  - `export`: the Export tool's settings (decisions 56 and 90), kept by the app and read by the CLI's `export`;
  - `import`: Import's settings for the copy itself (decision 85), each key with the slice that first uses it, kept by the app and read by the CLI's `import`.
    - Built with 20a1: the base folder (`import.base_folder`), the default folder (`import.default_folder`), the subfolder pattern (`import.subfolder`) and the job code, Import name in the sheet (`import.job_code`), which `ImportSettings` carries.
    - Planned: the file name pattern and Keep original file name and the date override (scripts' alone) with 20a2, Verify the copies with 20b, and the rest of what `PreviewImport` and `Import` carry.
    - The Import sheet's own settings are `app`'s, under `import.` too (decision 86):
      - its place and folder last used (`import.place` and `import.folder`, built with 20a1's Source);
      - the places Source lists besides the cards (`import.places`, the person's own, and `import.show_pictures`, `import.show_home` and `import.show_mounted`, which Places' − hides and ↺ shows again, built with 20a2);
      - the folder last imported into, the Folder and Subfolder menus' recents, column width (`import.column_width`, declared with the sheet frame), Keep open, Zoom;
      - its window's size (`import.window_size`, built, decision 113) and where it opens (`import.window`, built, its row Settings › Import's Open Import, decision 114);
      - and When a card is connected (`import.card_connected`, built with 20c), since the CLI watches no card;
  - `tool:<id>`: a tool's setting (decision 29), kept by the client and sent with the commands that use it;
- **`kind`** and its fields:
  - boolean;
  - number: `min`, `max`, `step`, `decimals` (how many it is kept with), `unit` and `factor`:
    - `unit` is the id of the words it is shown with (`unit-<unit>`, as `mib`).
    - `factor` is what it is multiplied by where it is shown, as darktable's slider factor (`scale`, kept as 1.1, shows as 110 %). The Settings dialog shows the fewest decimals that hold the kept step times the factor, so a value typed goes back to the one kept (none for 100 and two decimals, one for 4 and one).
    - A number on a page declares its `decimals`. Its `min`, `max`, `step`, `above` and default each lie on their step, 10^-decimals, or the generator refuses it. No two of its `min`, `max`, `above` and default that differ are one `f32`, the type the value is kept in (`step` is held to its grid alone).
    - The generator checks those declared values only, not every value on the grid between them. An `f32` holds about seven significant digits, so with more than that (eight decimals near 1) a typed value is kept only as near as the `f32` gets.
    - In place of `min`, a number may have `above`, what it must be more than, as a size's parts must be more than 0;
  - whole number, choice (`type`), text, folder;
  - list: `of`, its items' kind, and `length` when it is set;
  - table keyed by another registry's ids: `by` (`actions`, `sections`, `tools` or `groups`, and `tabs`, planned with the Tools panel's layout, decision 83) and `of`, its values' kind, as `[edit.groups]`'s `by = "tools"` and `of = { kind = "table", by = "groups", of = "boolean" }`. An item's or a value's kind is a kind's name or an inline table of `kind` and that kind's fields;
  - record, planned with floating panels (decision 83): a table of named fields, each of a kind, as a floating panel's `corner`, `x`, `y` and `width` under `tools_panel.floating`;
  - colour, planned (decision 107): a colour, drawn as a swatch that opens a colour chooser, for darktable's colour settings, as Colour Balance's two checkerboard colours; until it comes, the mask view draws a fixed checkerboard from the theme;
- **`default`:** a value, or `"computed"` for one computed in Rust at start (the language follows the system's). A setting with no value until its owner keeps one, as the window's position, has none and says **`optional = true`**, which makes its static's value an `Option`. Any other setting without a default is refused;
- **`page`**, one of the Settings dialog's nine, `general`, `import`, `library`, `editing`, `processing`, `storage`, `shortcuts`, `presets` or `ai` ([The Settings dialog](#the-settings-dialog)), and **`group`** on it, snake\_case, each with the other. A setting has neither for what the app keeps by itself (the window's placement, the sections open, the scopes' view, the Browser's layout, the page Settings last showed). It has neither too for a hidden setting a person changes only in `settings.toml`, as `help.url` (decision 97) and `samples.release`, the sample photos' release (decision 129). A page's groups and rows are in the schema's order;
- **`requires`,** on a setting with a page: the id of another boolean setting its row needs on, the row drawn disabled while that is off, as `cache.limit`'s while `cache.limited` is. The generator refuses one that names no other boolean setting, or one on no page, whose row is never drawn to turn on;
- **`applies`:** `at-once`, `next-photo` or `after-restart`;
- **`platforms`,** on a setting with a page, as an action's: a list of `windows`, `macos`, `linux` and `android`, each once, the platforms the dialog draws its row on, every one without it, as `engine.backend`'s `["windows"]`. Only the row is left out: the value is read, kept and taken by `--conf` on every platform alike, so a settings file carried between computers keeps it. The generator refuses any other list, and one on a setting with no page;
- **`control`,** on a setting with a page: the control the Settings dialog draws its row with where its kind has a choice of them ([gui.md](gui.md#the-settings-dialog)):
  - `segmented` for a choice of two to four short options, in place of a combo, as Slider marker and Menu button;
  - `number` for a number with both `min` and `max`, a box with − and + in place of a slider, as the cache's limit, whose range is too wide for a track;
  - `area` for a text of several lines;
  - `folder` for a text that names a folder;
  - `pattern` for a path pattern of darktable's variables, in the mono face with the variables offered after `$(` (`Text::variables`), as Settings › Import's Default folder and Subfolder, in place of a plain field of one line.

  Without it a choice is a combo, a number a slider where it has both ends and a box otherwise, a text one line, and a list of a choice always chips. The generator refuses a control the kind does not have, and one on a setting with no page (`Control`, `Setting::control`, `Declared::control`);
- **a `#` comment** above it: a developer's note, as darktable's longdescription, which its static's doc comment carries.

**Built so far:**

- the boolean, number, choice, text, list and table kinds;
- `default`, `optional`, `owner`, `applies`, `page`, `group` and `requires`;
- `platforms`, for the graphics card, the graphics API and the menu button;
- `control`, for Slider marker, Menu button and the cache's limit;
- a number's `above`, for the window's size and scale factor, and its `unit` and `factor`, for the interface's size and the memory budget;
- each owner's `ALL`, every setting it owns, the registry its store reads.

Whole numbers and folders come with the first setting that needs one.

**Words** stay in Fluent, by ids that follow from the id, as a tool's do: `setting-<id>-label`, `-full`, `-promise` and `-option-<option>`, the id's dots and underscores as hyphens, with `settings-page-<page>` and `settings-group-<group>`. A tool's setting keeps its tool's, `tool-<tool>-setting-<setting>-…` (decision 29). The schema holds no English.

**How it becomes code:**

- **A choice names its Rust type** instead of listing its options, so no type is declared twice. The options come from the type through `Choice`, a small trait in `apertrust-base`: each value's stable id and every value in the dialog's order, as associated constants. The generated code checks the default against them in a constant, so a default no value has fails the build. A computed default calls a function the owner's crate defines under the setting's name, so a missing one fails the build too.
- **Each owner's crate generates its own settings** in its `build.rs`: the app's for `owner = "app"`, the engine's for `engine`, `apertrust-export`'s for `export`, `apertrust-library`'s for `import` (decision 85), `apertrust-tools`'s for `tool:<id>`. They are typed statics written into `OUT_DIR`, not committed:
  - `settings.get(&SCALE)` and `settings.set(&SCALE, value)` are checked by the compiler;
  - the engine's generated code never sees the app's types;
  - each static carries its place in the file, so the dialog orders every owner's settings as the file does, and its doc comment names its line in the schema.
- **The generator** is a library in `apertrust-base`, behind a `codegen` feature that only build-dependencies turn on.
  - It embeds the schema, so a change to the file reruns every owner's build script.
  - It reads the schema with toml_edit, the parser under `toml`, which keeps the file's order, where each key is and the comment above each header; the settings file's own reading and writing, through `toml`, are untouched by it.
  - It refuses at build time, naming the line:
    - an unknown field, a field or value wrong for the kind;
    - an unknown owner, kind or `applies`;
    - a page the dialog does not have, a group without its page or a page without its group;
    - a duplicate id;
    - a default outside its range, and a missing default on a setting that is not `optional`.
  - What rustc refuses in the generated code, it leaves to rustc: a choice's default none of its type's ids, a type that is no `Choice`, two ids with one name in Rust.
- **The registry** is the statics generated from the schema, taken together: what code, the store, `--conf` and the dialog read, as the actions registry is.
- **Other readers:** docs, the web client, scripts and MCP read the schema file itself.
- **Tests:**
  - every id unique;
  - every default within its range;
  - every choice's type matching its default (the build's check);
  - every message of a setting on a page, or of a tool's setting, present in en-GB, uk and pl;
  - a version-1 `settings.toml` of every key read and written back byte for byte;
  - the mechanism, run on migrations of the test's own: an older file migrated before it is read, and one of a later version left as it is;
  - a file with no version read as version 1.

**Why a schema file rather than Rust declarations:**

- one file lists every setting of every owner, in the dialog's order, where Rust declarations would sit in three crates;
- a change to a setting is a change to data, reviewed as such;
- docs, scripts, the web client and MCP read it without compiling Rust.

The generated code is small, regenerated on every build and points back to the schema. It makes typed statics, not widgets, so the dialog is still drawn from data at run time.

**darktable's idea, adapted.** darktable declares its 565 settings in `data/darktableconfig.xml.in`, 146 of them on the preferences dialog's seven tabs; XSLT generates `conf_gen.h` (defaults, types, ranges) and `preferences_gen.h` (the dialog). `conf.c` clamps a value to its range as it reads it, and writes the whole of `darktablerc` on exit.

- **Kept:** one data file declaring type, default and range, its order the dialog's; code generated from it at build time; values sanitised as read; the dialog from the declarations, a preference off its default marked and reset; restart notices; `--conf KEY=VALUE` for one run, never stored; `--configdir`.
- **Left:**
  - the generated dialog, which GTK needs, since egui draws it from the statics at run time;
  - options listed in the file, since a choice names its type;
  - the whole-file write, which lets two darktables, or darktable and darktable-cli, overwrite each other's settings;
  - `darktablerc-common`;
  - darktable's workspaces, a library with its own `darktablerc-<label>` chosen at start, which a user data folder of its own covers.

**The file's rules.**

- A missing key is its default. A value that cannot be read gets its default with a warning, and stays in the file until the user changes that setting; a number out of range is read as the nearer end. Unknown keys stay.
- A damaged file is set aside as `.bak`, and a newer version's is never overwritten, nor a read-only one. The Settings dialog says so while a newer or a read-only file holds (see Why changes are not saved, below). Planned (decision 148): before the first write that migrates the file, a copy `settings.toml.v<N>.bak` beside it, N the version the copy holds, never overwritten.
- The file is written on a thread of its own a second after the last change and on exit, merging only the ids changed since the last write into the file as it is. On Android, which may end a process in the background with no exit, it is written too when winit reports `Suspended`, as the app leaves the screen (android-activity's `TerminateWindow`, as the activity stops; winit 0.30 drops `Pause`). The app waits until it is written, or tried, and the writer goes on (decision 122).
- **A group of settings** that mean something only together, as a reference's L and its photo (`Store::group`, declared by the one that writes them), is written whole. Once any of them has changed, every one goes to the writer, changed or not. So the merge takes the group from one running Apertrust and never leaves one's L beside another's photo. A group's members are plain values, never a table, and one `--conf` gives is left out.
- Adding a setting never changes the version. Before the first release neither does a key that changes meaning or moves: the file stays at version 1 and the key is renamed, an old key left in a file ignored and kept. From the first release such a key raises the version, migrated on the TOML table before it is read.

**Why changes are not saved.** `Store::unsaved` says why the store cannot save, or None:

- `Newer`: the file's version is above this build's, read and never written, whether it was so when the file was read or a newer Apertrust wrote it since.
- `Unwritable`: the file is read-only, could not be read or set aside, or a write failed, as on a full disk. A failed write is tried again with the next change and on exit, and the state ends with the first write that succeeds.

The writer's thread sets it and, where it changes, wakes the window (`Store::wake_with`, which the app gives egui's `request_repaint`), so the app reads it on that frame and hands the open Settings dialog the change. Settings shows one warning line under its toolbar, above the page, while it is set: "Changes won't be saved: settings.toml is from a newer Apertrust." for `Newer`, "Changes won't be saved: settings.toml can't be written." for `Unwritable`. A store that never writes by design, the CLI's or one with no folder, says none. The line appears as soon as a write fails, and goes as soon as one succeeds again, with no input needed. A damaged file set aside as `.bak`, `state.toml` and the workspace files reach only the log.

**The migrations,** `MIGRATIONS` in `crates/base/src/settings/migrations.rs`, each from one version to the next, run on the file's table before it is read and before each write merges into it, are the mechanism for after the first release. The list is empty: the file is version 1, and no key is migrated before the first release. A file that says a newer version is read for what this build knows and never overwritten.

**Engine settings** live under `[engine]`:

- `engine.adapter`: the adapter whose name is the text, ignoring case, else, for a name typed by hand, the first whose name holds it (`gpu::matching`); `cpu`, reserved, the chosen API's software adapter (WARP, lavapipe) whatever its name, so a driver or Mesa update never breaks the choice (decision 82). Empty, the default, takes wgpu's high-performance choice. `--adapter cpu` and `--conf engine.adapter=cpu` take the software adapter for one run, an error where the API has none. It applies after a restart, since the window's device is the engine's (decision 17). Its row, Graphics card, is drawn on the desktops alone (`platforms = ["windows", "macos", "linux"]`): Android has one graphics card (decision 122). An adapter the setting names that is not there is warned of and wgpu's choice taken, as decision 7 makes a software adapter a fallback and not an error. So a settings file moved to another machine, or a GPU removed, never stops Apertrust. The app's window takes the adapter through eframe's adapter selector, the engine's `gpu::choose_adapter`, in the order wgpu's `request_adapter` sorts adapters where the setting names none.
  - **Its row** is a list, though the schema keeps a text (decision 82; [gui.md](gui.md#the-settings-dialog)). It holds:
    - Automatic, alone, the In use line saying what it runs;
    - then each hardware adapter the chosen API finds, each name once;
    - then **CPU (no graphics card), slow**, stored as `cpu`.

    The list is made by a helper process, the app's own executable with `--list-adapters`, so a driver that crashes as it loads ends the helper and not the app. A card the chosen API lacks, or one no longer there, is said so on the row in the warning colour. An "In use" line under the group's rows names the adapter and API running now, with a warning where the software adapter runs.
  - **Restart now:** while a setting that applies after a restart has a value other than the one this run started with, the line "Your choice applies when Apertrust restarts" under In use has a Restart now button. It quits as Quit does and starts the app again with the same flags and what is open ([gui.md](gui.md#the-settings-dialog)).
  - **Set aside for a run:**
    - `--safe-mode` opens Automatic.
    - Else a start after one that did not finish, which left `starting.toml` in the user data folder unlocked (one another start holds locked is a start under way), opens:
      - Automatic;
      - or the CPU where Automatic was what failed and the API has one;
      - leaving out the API that did not start where Automatic loads another. On Windows that is Direct3D 12 for Vulkan and Vulkan for Direct3D 12. A start on the API left that does not finish either gives the CPU. On Direct3D 12 alone it is the CPU.
    - Either keeps both settings in the file and the rows as they are (`engine::settings::Options::instead`, logged under `-d settings` as from `--safe-mode` or "a start that did not finish").
    - The window's notice offers Keep Automatic (or Keep Automatic on the API left, or Keep CPU), which sets them to what runs, the API included, and Try again, which restarts with them. While `--conf` sets either, Keep changes nothing, and the notice stays, saying why.
- `engine.backend` (decision 82): the graphics API the engine's wgpu instance loads, and the app's window with it, built from the same `GpuOptions`: `auto`, the default, wgpu's primary backends (Direct3D 12 and Vulkan on Windows, Vulkan on Linux, Metal on macOS, never GL), or `dx12` or `vulkan` alone (`gpu::Backend`). It applies after a restart, and its row, Graphics API, is drawn on Windows alone (`platforms = ["windows"]`), the only platform with a choice. There is no `metal`: on macOS Automatic is Metal. wgpu's `WGPU_BACKEND`, where set, comes before it.
  - **A settings file never stops Apertrust over it.** A value is read on every platform. The file's is warned of under `-d gpu` and Automatic taken, as `settings::Options::read` reads it (`gpu::finds_adapter`), where:
    - this build lacks its API (Direct3D 12 off Windows, Vulkan on macOS);
    - or that API lists no adapter on this machine (Vulkan without a Vulkan driver, as in a virtual machine, over Remote Desktop or on an old GPU).

    This happens before the app's window or any engine device is made, so the window and the engine load the same backends.
  - **Typed for the run,** by `--backend` or `--conf`, it is kept. One this build lacks is an error as the engine starts (`gpu::check_backend`; the app checks it before its window opens). One that finds no adapter fails as the device opens ("no usable GPU adapter").
- `engine.memory_budget`: an override of the budget the engine measures from the GPU (decision 117), for a GPU whose measurement does not work. It runs from 256 to 65536 MiB in steps of 256, kept whole. It is given in `settings.toml` or with `--conf`, never in the Settings dialog, which has no row for it. Where neither gives it the engine measures the budget, and takes its default, 2048 MiB, only where nothing can be measured. It applies after a restart. The CLI hands it to `export` and `preview`. The app hands it to its session, which takes it as it starts (`Session::start`) and plans every photo within it; at the next photo once the session takes a command for it.
- `engine.lower_slow_drags` (decision 132): a boolean, on by default, applied at once, on Settings › Processing, its While dragging group, labelled Adaptive resolution while dragging. Off, no slider drag renders at a lower scale, every step at the fitted scale however slow its tool is; a change takes effect from the next drag. The session takes it as it starts (`ViewOptions`) and each change of it (`Command::LowerSlowDrags`); the CLI reads it from `settings.toml` and `--conf`, `preview --change` keeping every step at the fitted scale with it off.
- `engine.move_geometry_drags` (planned, [decision 181](decisions/0181-a-geometry-drag-moves-the-last-frame-in-the-viewer.md); the session's `ViewOptions` field and `Command::MoveGeometryDrags` built, the field off by default until the Viewer draws placements, the registry's entry and its row not yet): a boolean, on by default, applied at once, on Settings › Processing, its While dragging group, labelled Instant geometry preview while dragging. Off, a geometry drag's steps show only as their exact frames land, lowered as decision 132 says. The session takes it as it starts (`ViewOptions`) and each change of it (`Command::MoveGeometryDrags`); the CLI reads it from `settings.toml` and `--conf`.
- `engine.freeze_slow_drags` (decision 176): a boolean, on by default, with no row in the Settings dialog, given in `settings.toml` or with `--conf`. Off, no slow slider drag freezes a heavy operation's whole-image results, and decision 132's lower scale alone applies. It applies after a restart: the session takes it as it starts (`ViewOptions`), and the app sends no command for it. The CLI reads it from `settings.toml` and `--conf`, for `preview --change`.
- `engine.tone_mapper` (decisions 33 and 142): a choice, the method Dynamic Range starts on in a photo with no edit.
  - Its default is Sigmoid, as darktable's reference release ships its workflow preference at scene-referred (sigmoid). Its options are the methods ported in the Method row's order, Sigmoid then AgX (`apertrust_tools::processing::dynamic_range::Method`).
  - It is on Settings › Processing, its New edits group, labelled Default tone mapper, applied to the next photo with no edit.
  - A new photo's default steps record it, Dynamic Range's holding the method but for AgX, which an edit holding none is. So a later change of the setting never changes an edit made, and an edit already made keeps its method.
  - The session takes it as it starts (`ViewOptions`) and each change of it (`Command::ToneMapper`), and gives it again to a photo whose history is discarded.
  - The CLI reads it from `settings.toml` and `--conf` for `export` and `preview`, which render a photo with no edit on it, and `edit`, whose first change records it. The golden harness reads none, so its renders stay AgX's.

**The system's pointers,** `interface.system_pointers` (decision 130), the app's, a boolean, false by default, applied at once and hidden: on no page of Settings, for `--conf interface.system_pointers=true` and diagnosis, which `--safe-mode` sets for the run. True, or `--safe-mode`, makes every pointer the system's shape and leaves the picker's badge to the overlay (`PointerEnv::art` false, [gui.md](gui.md#pointers)); `--safe-mode` keeps the pointers the system's whatever it says.

**The display's profile,** `display.profile` (decision 26), the app's and hidden: on no page of Settings, changed only in `settings.toml` or for a run with `--conf display.profile=PATH`. `system`, the default, is the display's own profile, sRGB until a platform reads one; else the path of an ICC file. The app converts the photo and the interface to it on the way to the screen ([gui.md](gui.md#display-colour)), never the pipe, so an export is the same whatever it says. It applies at once: the transform is built on a thread of its own and swapped into each window before its next frame. A file that cannot be read as a profile is warned of, naming its whole path, and sRGB taken; `-d gpu` names the profile each window converts to, once for each change.

**The accent,** `accent`, the app's, optional, applied at once: an accent in place of the theme's own, an opaque sRGB colour kept as `#RRGGBB`, its digits upper case as the theme files write theirs and read in either case ([gui.md](gui.md#the-accents-family)).

- With none, the default, each theme shows its own accent and family. With one, every theme makes its family from it, so it carries across a change of theme.
- Its reset removes the key, each theme's own accent again. A `settings.toml` written before it reads with none.
- A text that is no `#RRGGBB`, one with an alpha among them, is warned of and the theme's accent used, never refused. In the file it stays until the accent is changed, as any value that cannot be read. From `--conf` the app still starts, since `accent` is a text, which `--conf` reads as typed ([Overrides](#the-settings-schema), below). `--conf accent=#RRGGBB` gives one for a run.
- Its row, Accent colour on Settings › General under Theme, shows the accent the family is made from, the one chosen or the theme's own, as a hex field and six swatches on one line ([gui.md](gui.md#the-settings-dialog), Swatches). After the field come:
  - Theme default, the theme's own accent, checked while none is chosen;
  - then blue, teal, green, purple and rose, each checked only while it is the accent chosen.
- A fixed swatch, or a hex typed that reads as a colour, sets it at once, upper case, the theme's own typed pinning it as an accent chosen. Theme default resets it. A hex that does not read as a colour changes nothing and is warned of beside the field.
- Its changed mark, "Reset to theme default", shows whenever an accent is chosen, though it is the theme's own. It resets it, as Theme default, a double-click on the label, Delete or the label's Reset do.

- **One path for the theme shown** (`palette.rs`, `Palette::theme`): the built-in theme as written, then the background behind the photo (`viewer.background`, chosen on its own), then the accent's family from `accent` (`Theme::with_accent`). Each of these makes it again from the theme as written, never from one already overridden:
  - the main window's first frame;
  - a change of theme or accent from Settings;
  - a background chosen;
  - Settings' own window as its Theme or Accent colour row changes.

  The jobs and log windows follow the main window's.

**Processing settings** live under `[processing]`: `processing.warp_interpolator` (decision 123), the interpolator every warp samples with, `bilinear`, `bicubic` (the default), `lanczos2` or `lanczos3`, applied at once, on Settings › Processing, its Warps group. The session puts it in every plan's image context, a change re-planning the viewport (`Command::WarpInterpolator`); the CLI reads it from `settings.toml` and `--conf`; the golden harness sets it per case and never reads `settings.toml`. A value that is none of the four is warned of and bicubic taken, as for any setting; `--conf` refuses one. A photo renders the same on every computer with the same setting, as darktable's does by its preference "pixel interpolator (warp)".

Where edits are kept is a folder's own setting, Keep Edits on This Computer, kept in its folder record in the user data folder, with `library.keep_edits_here` for every folder not yet edited (planned, decisions 47 and 101; [Edits in another user data folder](#edits-in-another-user-data-folder)).

**The Temperature Scale** is `edit.temperature_scale` (owner `app`, a choice of `apertrust_tools::TemperatureScale`: `two_part`, the default, `logarithmic` or `even`, applied at once, on no page of Settings): where a temperature sits along White Balance's and Colour Calibration's sliders, chosen in either tool's ⋯ › Temperature Scale ▸ and one for both. It moves the place of a value along the track only, never the values stored, so it is no part of an edit, a preset or the history ([tools/white-balance.md](tools/white-balance.md#design-choices)). Where `--conf` sets it, its items in both tools are disabled, saying so, as Guides' are.

**A tool's settings** live under `[tools.<module>]`, in the schema with `owner = "tool:<id>"` once what uses them is built, generated by `apertrust-tools`' `build.rs` into `apertrust_tools::settings::registry`. The tool's `Row::Setting` keeps its kind, darktable's range, options and default (decision 29), and finds its setting by its id, `tools.<module>.<setting>`. A test holds the two to agree. One with no setting yet is drawn disabled at its default, since nothing keeps its value. Built:

- Exposure's Picker target, Lightness and reference: `tools.exposure.picker_target`, `tools.exposure.lightness`, and `tools.exposure.reference_lightness` and `reference_photo`, optional, none until a reference is set and removed again as it is cleared (decision 88; an old `tools.exposure.area_mode` stays as an unknown key) ([pickers.md](pickers.md#a-tools-settings));
- Colour Calibration's Picker group, `tools.colour_calibration.*`: `picker_target`, `include_the_mixer`, the target's and the reference's settings (decision 27; [tools/colour-calibration.md](tools/colour-calibration.md#the-picker-group));
- Crop's Show guides, `tools.crop.show_guides`, and its last aspect, `tools.crop.aspect_first_term` and `aspect_second_term` ([tools/crop.md](tools/crop.md#the-last-aspect)):
  - they are whole numbers no row shows, darktable's `plugins/darkroom/crop/ratio_d` and `_n`;
  - they are written as an Aspect option or a typed ratio changes the aspect, by the terms' magnitudes;
  - their default is 1:0, the original image, by the tool's reset, where darktable's are 0:0, freehand;
  - where `--conf` sets them for the run, they are read into a crop at −1:−1.

The app's store reads them with its own; the CLI runs no picker and reads none. A utility keeps its own view the same way, under its id. The Metadata tool keeps:

- `metadata.shown` and `metadata.hidden`: the rows shown that its declaration hides and hidden that it shows, kept against the declaration so a row a later build adds shows as it declares;
- `metadata.open`: its groups open, `["basic", "exposure", "content"]` at first.

Each is a list of ids, owner `tool:metadata`, applying at once, on no page of Settings, never in an edit. Its presets hold them, a list written as its ids joined by spaces (decision 110; [gui.md](gui.md#the-metadata-tool)).

**`state.toml`**, beside `settings.toml`, holds the recents, Open Recent's list, and what was open last, which name photos' places and so stay out of settings (the app's `recents`, `crates/app/src/recents.rs`; the CLI reads and writes nothing of it):

```toml
version = 1

[last]
folder = "/Users/me/Pictures/Wedding/Day 1"
kind = "folder"
path = "/Users/me/Pictures/Wedding"
photo = "IMG_2041.ARW"

[[recent]]
kind = "folder"
opened = 1794308254
path = "/Users/me/Pictures/Wedding"

[browser]
grid = true
```

- **The list:** newest first by `opened`, in whole seconds since 1970, at most ten. An entry opened goes to the top, its `opened` one past the newest's where the clock was set back, so a full list never cuts it off. `kind` is `folder`; a Library, by its id, joins it in Phase 5 (decision 101).
- **Written** on a thread of the list's own, through the safe write, each time the list changes and on exit, and on Android when winit reports `Suspended`, as the app leaves the screen, the app waiting for the write. Each write reads the file again and merges into it each change made since the last write (an entry opened, removed, re-pointed, or the list cleared). So a change made meanwhile outside the app is kept. The file's other keys stay. One instance writes it, the folder's (decision 89). A write that fails keeps its changes for the next write, and the one on exit; a file that may not be written is such a failure, with a warning.
- **What cannot be read:** an entry of a kind this build lacks, or a malformed one, stays in the file, in its place, unshown; a malformed one of a kind it knows is warned of. A damaged file, not TOML or not UTF-8, is set aside as `state.toml.bak` with a warning that quotes nothing of it. At the start the list starts empty. A later write writes what the last write left, the list, the tabs, Grid and Welcome's record, with its change, and so does one that finds the file gone. One a newer version wrote is read as empty and never written (planned, decision 148: read for the keys this build knows).
- **What was open last,** `[last]`, is what the next start reopens while `library.reopen_last` is on (on by default; Settings › General's Start group; [gui.md](gui.md#the-start-window)):
  - `path`: a folder opened in folder mode, Collections' root, written as it opens;
  - `folder`: the folder of its tree active as the app ended, where it was another;
  - `photo`: the file name of the photo active then in that folder, never one whose open failed.

  `folder` and `photo` are added as the app ends while that root is still Collections', and kept as they were while a reopen is under way. A photo opened alone, by any route (decision 46), never touches it, so one photo is never reopened. File › Close of that root takes it out. Clear Menu leaves it. A write merges it as it does the list, the newest change winning, and one this build cannot read is read as none and left in the file until replaced.
- **Paths** are written as text, a path that is not valid Unicode with its invalid bytes replaced.
- **Missing entries:** whether each entry's path is there is asked as the main window shows, and again as it gains the focus and as Collections comes into sight. Each is asked on a thread of its own, never the interface's, so a slow share never holds a frame. A path still being asked is not asked again. One found missing is marked, and unmarked once a later check finds it back; one not yet answered is not, and an answer to a question asked before the entry was opened again is dropped. Remove from the List and Locate…'s re-pointing are the list's own (`Recents::remove`, `Recents::repoint`), and so is Clear Menu (`Recents::clear`).
- **The tab last shown in each workspace** (decision 96): `[tab]`, keyed by workspace id (`complete = "adjust"`).
  - Planned: the tab last shown in its second Tools panel, `[second_tab]`, by the same rules (decision 121).
  - They are set only when the user chooses a tab, so one this build lacks stays until then. They are merged per change as the list is. A value that is no text is read as none and left in the file until replaced.
  - `edit.tab`, its old settings key, stays in the schema as `library.recent_folders` does. It is read only where `state.toml` holds no tab for Complete, for its move there, the file's own value, never `--conf`'s. It is written at once only where the file still holds none for Complete as it is merged, and never written by the app.
- **Grid** (decision 37): `[browser]`'s `grid`, whether the Browser covered the Viewer. It is written each time Grid turns on or off and merged per change as the list is, and taken up as the app starts only where the Browser shows. A value that is no boolean is read as off and left in the file until replaced ([gui.md](gui.md#grid)).
- **The first start** (decision 155): `[welcome]`:
  - `step`, the Welcome assistant's page reached, written at each Next;
  - `done = true` once a folder or a photo is open, by its last page or any other way. An open that fails, the command line's too, writes nothing.
  - A folder with neither `settings.toml` nor `state.toml` shows the assistant. One whose record has a `step` and no `done` shows it again on that page. A folder with either file and no record gets `done = true`, so a person updating never sees it.
  - Help › Welcome… shows it again without touching the record: `done` stays and no `step` is written.
- **`library.recent_folders`,** the recent folders' old settings key, stays in the schema: read only where `state.toml` holds no list yet, for its move there, written at once, and never written by the app.
- **The old key stays in `settings.toml`** after the move, as an earlier build wrote it.

**Overrides.** `--conf KEY=VALUE` in the app and the CLI sets a value for one run, checked against the registry and never written; the dialog draws that row disabled.

- **Precedence:** a flag of its own (`--adapter`, `--backend`, `--max-binding`), then `--conf`, then the file, then the default, and for `engine.backend` wgpu's `WGPU_BACKEND` before them all. Each value is logged under `-d settings` with where it came from (`WGPU_BACKEND`, `--adapter`, `--backend`, `--conf`, file, default). An empty `--adapter` takes wgpu's choice over the file's.
- **An adapter typed for this run** that is not there, by `--adapter` or `--conf`, is an error: what was typed for this run is never ignored, as a user data folder given explicitly never falls back.
- **`--conf`'s form:** `KEY=VALUE` or `--conf=KEY=VALUE`, repeatable, the last for a key counting. In the app it sets its settings, the engine's, the export settings and the tools' settings (`tools.*`). In the CLI it sets the engine's and the export settings, global there.
- **Checked before the user data folder is looked for,** so a key no setting the program reads has, or a value its kind cannot read, stops the start, naming it, where darktable ignores either.
- **An empty value,** `KEY=`, is the empty text for a text setting (`engine.adapter=` takes wgpu's choice) and refused for any other kind, where darktable drops it.
- **Read by the setting's kind** with the file's rules:
  - a number out of range at the nearer end, with a warning;
  - a choice by its id;
  - a text and a choice as typed, `~` included;
  - anything else as TOML writes it, a list as `[1280, 800]`.
- **Held over the file** by `apertrust_base::settings::Overrides` and `Store::with_overrides`, skipped by the merge-write and reported by `Store::overridden`.
- **A set or a reset of an overridden setting is refused,** following darktable, whose `_conf_set_if_not_overridden` leaves the override's value for the run: the run keeps `--conf`'s value and the file keeps its own.
- Developer switches (`--max-binding`, `-d`) stay flags and are never settings. Environment variables only choose folders, besides the test ones and wgpu's own.

### Where it lives

**`apertrust-base`** (`crates/base`) holds the foundations below every crate: logging and the banner, the version, folders and settings, the safe write, jobs and darktable's variables. Nothing that decodes images, and nothing of colour, the GPU or the UI, goes into it, and it depends on no egui, no wgpu and no engine. For settings it holds:

- the schema's generator, which embeds the schema from the top-level `data/` (decision 45);
- the `Setting` type, its kinds and the `Choice` trait;
- the store, `settings::Store`: `get` and `set` typed by the statics, owned for text, lists and tables; the file's rules above; the merge-write on its thread, a table's entries merged one by one; the migrations, `MIGRATIONS`, none before the first release; `--conf`'s `Overrides`; and the `Storage` trait, `FileStorage` alone for now, which the web browser build swaps (decision 35). A set that leaves the value as it is changes nothing. A computed default is no value: it follows what it is computed from, so a set keeps what it is given, and `reset` follows it again. `Store::read_only` reads by the same rules and borrows its storage, so it cannot write, set a damaged file aside or remove what other writes left: the CLI's;
- `Folders`, behind a `folders` feature that only the binaries turn on: the user data folder and the cache folder, each with how it was chosen. The cache itself is in a `cache` feature (decision 76, below), which the engine turns on for `UnusedAfter` and `Limit`.

`apertrust-ui` turns on only base's settings part, for `Choice`, which its theme (`Builtin`), its language (`Locale`), the scopes' choices and the Browser's (`BrowserPosition`, `SortKey`, `ThumbnailSize`) implement.

**The log is base's `log` module,** behind a `log` feature (decision 44). The golden harness, which reads no settings, turns on the log alone. Decision 44's version is computed in each binary's own build, by base's build-time helper behind a `build` feature (`apertrust_base::build::version()` in the binary's `build.rs`, read by `apertrust_base::program!()`), never in base's, so that a commit rebuilds the binaries and no library.

**Why logging and settings share a crate:** every program sets both up as it starts; both read the command line (`-d`, `--user-data-dir`, `--conf`); and they share the `-d settings` domain and the build version.

**Why "base":** it names a layer, as Chromium's `//base` (logging, the command line, files, the version) does. Not "common", which invites a grab bag, as darktable's `src/common/` became; not "core", confusable with the engine.

**Why the generator is in a crate:**

- a build script cannot use its own package's code, so a generator that the build scripts of the app, the engine and `apertrust-tools` share is a crate of its own;
- its refusals need tests, which a build script cannot hold;
- `apertrust-ui` implements `Choice` for the theme and the language, so the trait sits in a crate below both the design system and the app.

**Few crates** (decision 65): new code goes into a module of an existing crate, base's behind a feature (`jobs`, `fs`) or the library's (`sidecar`, `listing`, `index`). A crate of its own needs a reason: `unsafe` FFI, a dependency direction that would otherwise break, or a decided boundary such as an operation's (decision 20). So the safe write is `apertrust_base::fs` and the sidecar's text layer `apertrust_library::sidecar`, and `apertrust-fs` is made only if bulk listing needs FFI that `rustix` and the `windows` crate do not cover safely.

**Crates that stay apart,** each for its reason: `apertrust-display` (FFI, allowed `unsafe`); `apertrust-raw` (the rawler dependency); `apertrust-color` (the kernels' Slang import path); `apertrust-plugin`, `apertrust-operations` and `apertrust-tools` (layer boundaries); `apertrust-ui` (egui).

**Each owner's crate generates its own settings:**

- the app's, in its `build.rs`;
- the engine's, in `apertrust-engine`'s, as `apertrust_engine::settings`, whose `Options::read` builds `GpuOptions` and the budget from a store;
- the tools', in `apertrust-tools`', as `apertrust_tools::settings::registry`, Exposure's first;
- Import's, in `apertrust-library`'s, the owner `import` (decision 85): `apertrust_library::import::settings::registry`.
  - It holds darktable's `session/base_directory_pattern`, `session/sub_directory_pattern` and `ui_last/import_jobcode` under their defaults, but Folder's is `$(FOLDER.OPEN)`, the folder open in the app, where darktable's is `$(PICTURES_FOLDER)/Darktable`.
  - `import.default_folder` is beside the base folder, its folder `Apertrust` where darktable's says `Darktable`, where darktable keeps one key for both, Folder wherever Folder reads the folder open and none is.
  - `ImportSettings::read` fills the plain data `PreviewImport` and `Import` carry from a store, which the CLI's `import` reads, its flags over them.
  - The app's store reads and writes them too, the Import tool writing Folder, Subfolder and Import name at once as they change (`settings::Import`);
- the export settings, the Export tool's, in `apertrust-export`'s, a third owner, `export` (decision 56): `apertrust_export::settings::registry`.
  - The app writes it, and keeps the tool's settings there as darktable keeps its conf.
  - The CLI's store reads it with the engine's, its `export` taking the format's options from it, as darktable-cli reads darktablerc.
  - One is Apertrust's own, with no darktable key: `export.metadata.notes` (boolean, off by default, applied at once). It says whether an exported file carries the photo's Notes, which are private (decision 110). It is the Notes row of Export's Metadata group, drawn disabled with the group. Nothing is written into exported files yet, so it changes nothing until metadata in exports is built.

**The engine never opens a folder or reads a file of settings.** The binaries read the store and hand it plain options.

- **The CLI** reads its user data folder's engine, export and import settings and never writes settings. It finds the folder with `Folders::find_to_read`, which creates and probes nothing, and its store is `Store::read_only`. A test runs it on files of every kind, damaged and newer included, and finds each byte for byte as it was, nothing set aside and no temporary file removed. Only the commands that run the engine (`gpu`, `preview`, `export`), `cache` and `import` open the store.
- **The app** opens one store on its registry and the engine's, the export's and the tools' settings (`tools.*`) together, so their keys share its file and are never unknown to it.
- **The golden harness** reads none, so no result depends on a person's folder. It turns on base's log alone, opens no store, and takes `GpuOptions::default()` and `pipeline::BUDGET`, which a test of the engine holds equal to these settings' defaults.
- **Remotely** (Phase 7), engine settings are the server's folder's, and a client's own settings are the client's.

### User data folders

**The term** is the **user data folder**, as Chromium, VS Code and Electron call the same idea. It holds the person's settings and personal resources, not only configuration, so "config folder" would not fit; darktable's configdir has that mismatch, since it holds `library.db` too. The name says what the folder holds; its place follows each platform's custom.

**How the folder is chosen,** in this order:

1. `--user-data-dir DIR` or `--user-data-dir=DIR`, with `--config-dir` and darktable's `--configdir` accepted as aliases, so darktable users' habit works; the last given counts;
2. then `APERTRUST_USER_DATA_DIR`, empty counting as unset, as XDG's variables do;
3. then the platform's folder: `~/Library/Application Support/Apertrust` on macOS, `%APPDATA%\Apertrust\config` on Windows, `$XDG_CONFIG_HOME/apertrust`, by default `~/.config/apertrust`, on Linux.

**On Android** the app's user data folder is its own files folder, `Context.getFilesDir()` (`/data/user/0/org.apertrust.Apertrust/files`), android-activity's internal data path, with no flag or variable. Nothing passes the app a command line there but development's `args` intent extra, which refuses the folder flags, and the app reads neither variable (`Folders::android`, decision 122). Backup and device transfer leave it on the tablet ([packaging.md](packaging.md#android-experimental)). The CLI run over `adb` keeps the order above.

- **Paths:** a relative path is taken from the current folder. A leading `~` in the flag's folder or the variable is the home folder, as darktable has it, `~` alone or `~/…` and never `~user`, since the shell leaves it after `=`.
- **The app** (`Folders::find`) creates a missing folder and probes that it can write there. A folder given explicitly that cannot be created or written stops the start with an error naming it, and never falls back to the platform's, which is what the person asked to keep away from. A flag without its folder stops the start too. The platform's folder, when it cannot be created, is warned of and used all the same.
- **The CLI** (`Folders::find_to_read`) only reads, so it creates and probes nothing, and a read-only folder serves it. A folder given explicitly that is missing or cannot be read stops it, naming it; a missing platform folder stays missing, its settings the defaults. It takes the flag through clap in both forms, before or after its command, with its aliases shown in `--help`, and prints a folder error once, its cause in its line.
- **`-d settings`** logs the folder and how it was chosen, then the cache folder and how it was chosen.

**One whole folder on Linux,** as darktable's `~/.config/darktable`, VS Code's and Chromium's are, rather than XDG's split by kind (settings in `$XDG_CONFIG_HOME`, the rest in `$XDG_DATA_HOME`, Open Recent and reports in `$XDG_STATE_HOME`). It is one place to find and back up, laid out as a chosen `--user-data-dir` is. Windows keeps its `config` subfolder.

**What it holds:** the person's settings and personal resources.

- `settings.toml` and `state.toml`, and while the app starts, `starting.toml`, the marker of a start under way, locked by it (decision 82);
- `instance.lock`, held by the app's instance on the folder for its whole run, holding nothing else (decision 89);
- `keywords.toml`, the keywords' properties and Recent, shared by every folder and Library (planned, decisions 73 and 101);
- `workspaces/<id>.toml`, one file per workspace: a person's own, and Complete's or Essentials' once changed, each with its own `version`, read as the app starts, a person's own then listed in View › Workspace (decision 96; [gui.md](gui.md#workspaces)); written whole through the safe write once a person changes it (step 4); holding its panels' positions too, `[layout]`;
- `themes/` (decision 36);
- planned, what clearing the cache must not lose (decisions 76 and 101): `folders/<id>.toml`, the folder records, each with `folders/<id>/pending/`, its changes waiting while its drive is away, and `folders/<id>/edits/`, its edits where they are kept on this computer; `libraries/<id>/`, each Library kept on this computer, its `library.toml`, `albums/` and `smart-albums/`, or, for a Library saved in a folder, its home folder's record and the last copy read; `last-written/`, the last copy of each sidecar this machine wrote, for silent winners; and `conflict-copies/`, conflict copies kept 30 days once compared (decision 52);
- `presets/<tool>/<Name>.appreset`, one file per preset of a tool, and `styles/<Name>.apstyle`, one file per style (decision 106; built for processing tools, Export and styles):
  - each is XMP holding the `.apxmp`'s tool entries, a utility's preset its settings as `setting:` values by their full keys, read with the settings' rules;
  - the app writes it whole through the safe write;
  - clients alone read it, `apertrust-cli export --preset NAME` among them, never the engine;
  - the built-in presets are embedded from `data/presets/`, never copied here;
- later scripts and similar personal resources, and `reports/` (crash reports and the log file). `reports/` is planned with the crash report, which replaces the home folder with `~` and photo and folder names with placeholders, keeping file extensions and camera models, while the local log file keeps full paths (decision 44).

No other platform folder is used, XDG's data and state folders among them, so one folder holds a person's whole set-up; the cache is apart, below.

**The photos do not live there, nor their sidecars, but for a folder that keeps its edits on this computer.** The user data folder holds what this computer knows of them:

- the folder records;
- the Libraries kept on this computer;
- lists of folders and their albums;
- `keywords.toml` (above, [library.md](library.md#a-library)).

A folder's own albums are in its `.apertrust/`, and each folder tree's index is in the cache folder (decision 55). Edits are beside the photos, or in a folder record's `edits/` for a folder whose edits are kept on this computer (decision 47).

**The cache folder** holds only what Apertrust can rebuild with nothing lost; its kinds, entries, limit and clearing are [cache.md](cache.md)'s (decision 76). What settings own of it:

- **Where:**
  - `--cache-dir DIR` or `=DIR`, with darktable's `--cachedir` accepted as its alias, the last given;
  - then `APERTRUST_CACHE_DIR`, empty counting as unset;
  - with a user data folder given by flag or variable, `<user data>/cache`;
  - otherwise the platform's cache folder, `~/Library/Caches/Apertrust`, `%LOCALAPPDATA%\Apertrust\cache`, `$XDG_CACHE_HOME/apertrust` (`~/.cache/apertrust`).

  Apertrust Nightly's is its own. It is chosen by `Folders` in the app and the CLI alike, with `~` and a relative folder taken as for the user data folder, and never created or probed there ([cache.md](cache.md#the-folder)).
- **Its settings,** owner `engine`, on Settings › Storage, group Cache, applied at once:
  - `cache.limited` (a boolean, on by default; off is Unlimited);
  - `cache.limit` (GB of 10⁹ bytes, 0.5 to 1,000 in steps of 0.5, default 4, drawn disabled while `cache.limited` is off by the schema's `requires` field);
  - `cache.unused_after` (a choice of `apertrust_base::cache::UnusedAfter`, `days_30`, `days_90`, `days_180`, `days_365` or `never`, `days_90` by default).

  The engine's `settings::cache_limit` turns the first two into the cache's `Limit` ([cache.md](cache.md#the-limit-and-unlimited)).

**One app instance and one window per user data folder** ([decision 89](decisions/0089-one-instance-and-one-window-per-user-data-folder.md)), the folder compared by its canonical path; [gui.md](gui.md#instances-and-windows) has the whole design.

- **The lock:** the instance holds `instance.lock` in the folder for its whole run (`File::try_lock`), released by the system when it ends, a crash included.
- **A second start on the folder,** on Windows and Linux, hands its paths, already absolute, and its activation token to the instance, and exits:
  - through a named pipe on Windows (`\\.\pipe\apertrust-<hash>`);
  - or an abstract Unix socket on Linux (`apertrust-<uid>-<hash>`, prefixed `snap.<SNAP_INSTANCE_NAME>.` inside a snap, decision 144);
  - each only the user's own, `<hash>` the first 16 hex digits of BLAKE3 over the folder's canonical path.

  The instance opens them as an open from outside, replacing its window's place. On macOS, where LaunchServices delivers opens to the running app, there is no channel, and a second start is refused on stderr with exit status 1.
- **A start with flags for one run** (`--safe-mode`, `--conf`, `-d`, a `--cache-dir` naming another folder) while the instance runs is refused, with a message on stderr and exit status 1. On Windows and Linux the instance's window is brought forward, with an alert saying so. What was typed for the run is never ignored, and a folder never has two writers.
- **The CLI** takes no lock and reads the settings as it does now.
- **Another folder is another instance,** side by side with the first, of the same application: one app id, icon and file associations. On Windows and Linux opens from outside start with no `--user-data-dir`, so they reach the instance on the folder such a start uses, `APERTRUST_USER_DATA_DIR`'s where the desktop session sets it, else the platform's. On macOS an instance on another folder takes the open-documents events LaunchServices delivers to it. Its window's title ends with the folder's name, "Apertrust — work".
- Settings still merge per key, `state.toml` per change, and a workspace's file, written whole (decision 96's step 4), by applying the moves to it as it is on disk. So a change made to a file by hand meanwhile is kept.
- Two instances on different folders, or the app and `apertrust-cli library`, share a folder of photos through its files, with no lock but its index's own ([cache.md](cache.md#two-processes-at-once)). Each:
  - writes whole files only when their bytes change;
  - reads a file again before writing it if it changed;
  - sees the other's changes as any outside change (decisions 52 and 54).

  Each keeps its own cache unless both are given the same cache folder.

**Development builds** are Apertrust Nightly, which installs and runs beside Apertrust ([packaging.md](packaging.md#apertrust-nightly)), as nightly channels of other apps do.

- **Which builds are Nightly:** the nightly packages are always Nightly; the nightly job says so explicitly (`tools/package.sh --nightly`, which builds with `APERTRUST_NIGHTLY=1`). Every other build, from source or `cargo run`, stays Apertrust while no release tag exists, and becomes Nightly once one does: a build not on a release tag, when the history has one (`X.Y.Z+N~gHASH` or `-dirty`, decision 44). The rule is one condition where the version is computed (`crates/base/src/build/version.rs`); a packager's `APERTRUST_VERSION` is a release.
- **Its folder:** the platform's folder is Apertrust Nightly's, `~/Library/Application Support/Apertrust Nightly` on macOS, `%APPDATA%\Apertrust Nightly\config` on Windows and `$XDG_CONFIG_HOME/apertrust-nightly` on Linux, for the app and the CLI alike (`Folders::find(given, dev)`). A folder given by flag or variable is used as given. Its platform's cache folder is its own too: `~/Library/Caches/Apertrust Nightly`, `%LOCALAPPDATA%\Apertrust Nightly\cache`, `$XDG_CACHE_HOME/apertrust-nightly`.
- **Its name:** the window's title, the banner (`Apertrust Nightly 0.1.0+12~gabc1234 [...]`, `Apertrust Nightly CLI ...`) and the app's id, `org.apertrust.Apertrust.Nightly`.
- It separates a development build's settings only: its edits are the person's sidecars beside the photos, and a development build that understands an edit can still change it (below).

### Edits in another user data folder

- **Edits are beside the photos in every user data folder** (decisions 47 and 48), so `--user-data-dir` separates settings only, and so does Apertrust Nightly; `--help` and the docs say so.
- **Keep Edits on This Computer is one user data folder's** (planned, decision 101; [library.md](library.md#nothing-written-beside-the-raws)): a folder with the setting has its edits in this user data folder's record of it. **A known limit,** said here and in the setting's help: another computer, or another user data folder on this one (Apertrust Nightly, a development build), sees none of those edits and would write sidecars beside the photos, a second truth. `--conf library.keep_edits_here=true` sets it for every folder not yet edited, for one run, as for a test install.
- **The risk that remains,** stated plainly: a development build reads and writes the person's sidecars. The rule below stops it overwriting an edit that holds what it cannot keep, but a development build that understands an edit can still change it. Once it writes what the installed Apertrust lacks, a control the installed one does not have, say, the installed one opens that photo for viewing only.

**No build overwrites an edit a newer Apertrust wrote,** in any folder ([engine.md](engine.md), Edits, What a save may drop). Newer is told by what the edit holds, never by comparing builds' versions, which development builds on different branches do not order. It is anything in the edit that this build would drop on saving:

- a newer file version or tool version;
- a tool this build neither knows nor has retired;
- at a tool's own version: a control it lacks, or a value it cannot read or keep (an option it lacks, an option or control not ported, a number out of range);
- an operation it lacks, a schema version above its own, or at its own schema a parameter it lacks;
- an entry repeated, or any element or attribute it does not write.

Then:

- the photo opens for viewing only, rendered from what this build reads, its controls disabled, saying which version wrote it;
- a file version it cannot read at all refuses to open, naming the version;
- what it knows an older build wrote is dropped with a warning, and the photo stays editable:
  - a tool Apertrust has retired, listed in `apertrust_tools::RETIRED`, empty today;
  - what an older tool or schema version held that this one lacks;
  - a parameter a tool now owns;
  - an optional operation's parameters;
  - version 0;
- every edit records the build that wrote it, decision 44's version rather than `Cargo.toml`'s.

**Versions rise for removals and changes, never for additions.** A tool's version, an operation's schema version and the file's version rise when what an older build wrote would read differently or not at all. Those are a control, option or parameter removed or renamed, a range narrowed, a default changed, a meaning or binding changed, or a layout an older build would misread.

- The migration keeps the look. While no released edit can hold the value, it may instead drop it with a warning, as Exposure's version 2 will drop the Contrast and Pivot it held at version 1.
- An addition whose default keeps old edits' look raises nothing: a build without it finds it in the edit and opens the photo for viewing only.
- A raise for every addition, as the only guard, would not do: two branches' versions of the same number differ, so one branch's addition would be lost in the other's.

**Held by tests:**

- a committed record of each tool's stored controls and of the operation parameters an edit can store (those no tool owns, of operations an unedited photo runs). It fails a removal or change until the version rises, an addition until the record is blessed, and a tool or operation recorded but neither built in nor retired;
- a committed version-1 sidecar that reads with no warning and writes back byte for byte (planned, once a tool is retired: one holding it reads with that tool's warning and writes back less its entries, decision 148);
- each release's files, `crates/app/tests/fixtures/releases/<version>/` (decision 148): `settings.toml`, `state.toml`, workspaces and the sidecar read with no warning, every tool id and workspace name in them is one this build knows, and a write keeps what each held, a key no build knows included.

### The Settings dialog

Drawn on nine pages, as darktable's preferences: a toolbar of tabs with each page's groups, each under its title, below it. The pages are General, Import, Photos, Editing, Processing, Storage, Shortcuts, Presets and AI. Photos is named so because "Library" names only a library you create (decision 37), its id `photos`. A `settings_window.page` of `library`, which earlier builds kept, is a value this build cannot read. So the dialog opens on General with a warning, and the value stays until a page is chosen. [gui.md](gui.md#the-settings-dialog) holds its form, its rows and its window. It is a native window of its own (decision 41), on the Mac a modeless one rather than a sheet.

- **Rows from the registry:** each setting the schema gives a `page` and a `group` is a row on that page, under its group's title, in the schema's order. It is drawn by its kind with the dialog's own controls, or the one its `control` names.
  - A row off its default has the changed mark after its label, ●, a button that resets it. It is reset too by a double-click on its label, Delete on it or its right-click menu's Reset.
  - A row `--conf` sets is drawn dimmed, saying why. "· after a restart" follows the label where the schema says so.
  - A change is kept as it is committed (a switch or a choice at once, a typed value as it is set). It takes effect as its `applies` says: at once, with the next photo, or after a restart, which the row says.
  - A setting changed outside the dialog while it is open shows in its row at once, and in what that row decides, as Open Import's disabled state. The Mac's modeless Settings beside the main window lets View › Touch Mode or View › Toolbar Labels change one. Only the rows that changed are taken, so a value being typed in another row stays.
- **A list of a choice** (`kind = "list"`, `of = { kind = "choice", type = "…" }`) is a row of its own kind: chips, a toggle chip per option of the type in the type's order.
  - The chips wrap in the control column, the row as tall as they are, with one mark and one Reset for the whole list.
  - A change sets the list to the options on, in the type's order.
  - It is generic, for any such list on a page with no `length`. The options' words are `setting-<id>-option-<option>`, as a choice's.
  - A list of a choice with a `length`, whose chips would have to keep that many on, is planned.
- **A row's help** is its words' `setting-<id>-help`, shown as its label's tooltip. Every row Settings shows has one in British English, which a test holds. It says what the setting does, for a photographer, in a sentence or two of about 20 words at most. It leaves out its label, default, range and restart note, which the dialog adds.
- **Interface,** General's first group:
  - the theme, then the accent (`accent`, [above](#the-settings-schema), The accent);
  - Accent colour on rockers (`accent_colour_on_rockers`, a boolean, off by default, applied at once): a processing tool's On rocker has its paddle in the accent, I on it in `text_on_accent`, in place of `text` ([gui.md](gui.md#a-tools-on-state));
  - the language (`locale`);
  - the interface's size (`scale`);
  - the slider's marker (`sliders.marker`, decision 75);
  - the menu button on Windows and Linux only (`toolbar.menu_button`, the app's icon, `icon`, by default, or ☰, `menu`; decision 39);
  - Use the system's title bar on Windows and Linux only (`window.system_title_bar`, a boolean, off by default, applied at once; decision 39), the system's decorations in place of the Toolbar as the title bar;
  - Toolbar labels (`toolbar.labels`, a boolean, on by default, applied at once; decision 92), one setting for the app, never a workspace's;
  - Interface (`interface.mode`, decision 94), Standard or Touch, a choice of `standard` and `touch` (`apertrust_ui::Mode`) applied at once, a segmented control after Interface size:
    - its default is computed, Standard on Windows, macOS and Linux and Touch on Android (`Mode::default_on`), never picked from the hardware (Automatic a later feature, [#1060](https://github.com/apertrust/apertrust/issues/1060));
    - View › Touch Mode switches it too ([gui.md](gui.md#touch-mode));
    - in Touch mode Toolbar labels and Show tab names count as on, whatever they hold, which they keep. Both rows are drawn disabled while the Interface row says Touch, their tooltips "Touch mode always shows the Toolbar's labels." and "Touch mode always shows the tabs' names." (`Mode::names_shown`). Toolbar Labels' menu items and the tab bar's Show tab names are disabled in Touch mode, saying the same.
  - Planned, `notices.stay` (decision 118), Messages stay: Standard, Longer or Until closed, a choice of `standard`, the default, `longer` and `until_closed`, applied at once, how long a result over the photo stays. Longer doubles its time and Until closed removes the timer, so a result stays until it is closed or a newer result pushes it out, the lane still holding two ([gui.md](gui.md#results)).
- **Start,** General's second group: `library.reopen_last` (a boolean, on by default), whether the start reopens what was open last, which `state.toml` keeps ([`state.toml`](#the-settings-schema)). It reopens a folder, never a photo opened alone (decision 46), the start window showing where nothing is reopened ([gui.md](gui.md#the-start-window)). It is read once as the app starts, so a change counts from the next start, and kept by the dialog alone, never by the app's own settings.
- **Updates,** General's third group: `updates.check` (a boolean, off by default, applied at once), whether the app looks up the latest version on its own, once at each start and then no more than once a day while it runs (decision 149). Welcome's Updates page writes it ([gui.md](gui.md#the-start-window)).
  - A snap has no row, nor the page, its store updating it (`package::offers_update_check`). `--conf` and the file still read it.
  - Check for Updates…, in Help or on macOS the app menu, checks whatever the setting says.
- **Confirmations,** General's fourth group: `export.ask_before_overwrite` and `history.ask_before_discard` (booleans, on by default, applied at once), whether Export's overwrite question and Discard History… ask first ([gui.md](gui.md#built-on-the-mac-windows-and-linux)); a yes with their alert's Don't ask again ticked turns each off.
- **Diagnostics,** General's fifth group:
  - `log.keep` (a boolean, off by default, applied at once): whether the app keeps this session's log in memory for its log window;
  - `log.domains` (a list of `apertrust_base::log::Domain`, the `-d` domains but `golden`, then `verbose`; all but `memory` and `verbose` by default, applied at once): what it keeps besides warnings and errors ([gui.md](gui.md#the-log-window)).

  The list is kept while the log is off, and used once it is on.
- **Hand-built pages** for what rows cannot hold: Shortcuts, darktable's shortcuts page (decision 98); Storage, the user data and cache folders, each with how it was chosen, read-only, since a folder is chosen before the app starts, and the cache's sizes, settings and Clear ([cache.md](cache.md#settings--storage)); Presets; AI's models. Where a folder's edits are kept is that folder's setting in Collections' ⋯, with `library.keep_edits_here` for folders not yet edited (decisions 47 and 101).
- **Assistants,** planned with MCP (Phase 6; decision 108; [session-protocol.md](session-protocol.md#agents)): a tenth page, after AI, owner `app`, applied at once:
  - Allow assistants to connect (`assistants.allow`, off by default), the app binding the assistants' channel only while it is on;
  - Merge an assistant's quick changes (`assistants.merge_quick_changes`, off by default), sent to the session ([history.md](history.md#merging-consecutive-changes));
  - and, hand-built, the clients remembered by their self-declared names, each for View or Edit the open photo, with Forget, kept as `assistants.remembered`, a table of a name to its level of access.
- **Shortcuts,** planned (decision 98; [gui.md](gui.md#settings--shortcuts)): darktable's page, built by hand, with its settings beside it, each owner `app`, applied at once: Load default shortcuts at startup (`shortcuts.load_defaults`, on; darktable's `accel/load_defaults`, which darktable keeps under miscellaneous), off leaving the keymap the stored shortcuts alone, as `[keys]` below says, and never rewriting the file as it turns on or off; Enable fallbacks (`shortcuts.fallbacks`, off; `accel/enable_fallbacks`), the page's check box; and, kept with no row, the notice's dismissal (`shortcuts.hide_notice`; `accel/hide_notice`) the step's precision (`shortcuts.slider_precision`, normal, fine or coarse; `accel/slider_precision`), which an action cycles; and the speed adjustments (`[shortcuts.speeds]`, an action's id to its speed, darktable's speed-only shortcuts), which visual mapping's wheel sets, kept apart from `[keys]` so that setting one never replaces an action's shortcuts. The instance preferences come with layers.
- **`[keys]`** keeps an action's shortcuts where they differ from the built-in defaults, its list replacing that action's defaults and an empty list disabling them, as built.
  - Planned (decision 98): it is always compared with the built-in defaults, whatever `shortcuts.load_defaults` says.
    - On, the keymap is the defaults with each entry's list in its action's place, an entry equal to the defaults meaning what none means.
    - Off, it is the entries alone, an action with none having no shortcut.
  - An entry equal to its action's defaults is left out when written, but one whose shortcuts carry `default = true`, darktable's `is_default`, is not. A shortcut a person assigns while loading is off that equals its default is written so, and is there after a restart.
  - A plain trigger is a string in Qt's portable form (`"Ctrl+Shift+Z"`). Planned (decision 98): anything more is an inline table of darktable's fields by darktable's words, `keys`, `press`, `button`, `click`, `move`, `direction`, `element`, `effect`, `speed`, `instance`, `device` and `default`. So the schema's `keys` takes list items of any TOML value, kept as written and parsed by the app.
  - A file written now reads unchanged, and no version changes ([gui.md](gui.md#reading-and-writing)):

  ```toml
  [keys]
  show-log = ["Ctrl+Shift+L"]
  undo = [{ keys = "Ctrl+Z", default = true }]   # assigned while loading defaults was off
  tool-exposure-control-exposure = [{ keys = "E", move = "scroll" }, { keys = "Shift+E", effect = "edit" }]
  tool-tone_equalizer = [{ keys = "T", press = "double", element = "show", effect = "on" }]
  fallbacks-value = [{ keys = "Ctrl", speed = 0.1 }, { keys = "Shift", speed = 10 }]   # in place of darktable's value fallbacks
  ```

- **A page that holds nothing yet** is listed dimmed and cannot be chosen. Built: General, Import, Photos, Editing, Processing and Storage, its folders and the cache's contents built by hand beside its rows from the schema ([cache.md](cache.md#settings--storage)); Shortcuts, Presets and AI are dimmed.
- **Import** (decision 85; [gui.md](gui.md#the-import-sheet)): darktable's import preferences, each a row from the schema.
  - Built, under **Folders**:
    - Default folder (`import.default_folder`, `$(FOLDER.PICTURES)/Apertrust`), darktable's "base directory naming pattern", its folder `Apertrust` where darktable's says `Darktable`. It is:
      - the default folder, first under the Folder ⌄'s New subfolders in;
      - what the Import tool's ↺ puts back;
      - Folder where Folder reads the folder open and none is;
      - the second tree the already-imported check walks, beside `import.base_folder`, this import's Folder (`$(FOLDER.OPEN)`), which the sheet alone changes.
    - Subfolder (`import.subfolder`, empty, straight into Folder, where darktable's is `$(YEAR)$(MONTH)$(DAY)_$(JOBCODE)`), darktable's "sub directory naming pattern", the Import tool's Subfolder, so a change in either is the other's.
    - Each is a text with `control = "pattern"`, applied at once, its help its tooltip, and the Import tool opens with it next. darktable keeps `session/base_directory_pattern`, one key for its preference and its dialog, and `session/sub_directory_pattern`.
  - Built, under **Cards**, with step 20c: When a card is connected (`import.card_connected`), a choice of:
    - `nothing`, Do nothing, the cards not watched;
    - `mark`, Mark Import, the default, the dot on Import… while a card with photos not imported is in;
    - `open`, Open Import, Import opening by itself with a card newly in chosen, one with photos not imported, where Import… can run and no dialog is up, the card only marked otherwise (`import::cards::CardConnected`).

    It is owner `app`, applied at once, a combo box, its help its tooltip, saying what each does. The CLI watches no card ([gui.md](gui.md#the-toolbar), A card coming in).
  - Built, under **Window**: Open Import, `import.window` (decision 114; [gui.md](gui.md#import-inside-the-main-window)), a choice of `separate`, In a separate window, the default, and `inside`, Inside the main window (`ImportWindow`), owner `app`, applied at once, a combo box, its help its tooltip. It counts as Import opens, since Import is never open while Settings is. It is drawn disabled while the Interface row says Touch, its tooltip "Touch mode always opens Import inside the main window.", Touch mode always opening Import there but from the start window, which opens it in its window. `--conf import.window=inside` sets it for a run.
  - Planned: with step 20a2, File name pattern (`import.file_name`, `$(YEAR)$(MONTH)$(DAY)_$(SEQUENCE).$(FILE.EXTENSION)`) and Keep original file name (`import.keep_original_name`, off), darktable's `session/filename_pattern` and `session/use_filename`, none drawn until then.
  - The sheet's other settings, darktable's `ui_last/import_*`, are drawn in the sheet alone, as darktable keeps them out of its preferences.
- **A row whose `requires` is off** is dimmed, as a row `--conf` sets is, its tooltip saying which switch it needs on: the Storage page's Cache limit while Limit the cache's size is off.
- What the app remembers on its own is never shown, and a tool's settings are drawn in its tool. What the app remembers is:
  - the window's placement, the sections open, the scopes' view, the tab shown, `state.toml`'s;
  - the current workspace, `workspace`;
  - Show Hidden Tools, `tools_panel.show_hidden`;
  - the workspaces themselves, each a file of its own in `<user data>/workspaces/` (decision 96; [gui.md](gui.md#workspaces));
  - the floating panels' places, `tools_panel.floating` (decision 83, planned; [gui.md](gui.md#what-the-file-looks-like));
  - the Browser's position, size, sort, thumbnails and whether they show their captions, `browser.labels`, the browser bar's Labels;
  - whether the Browser shows at all, `browser.shown` (on by default; the Toolbar's Browser, View › Panels › Browser and Ctrl+Shift+B, the `browser` action, change it, drawn disabled while `--conf` sets it; [gui.md](gui.md#hiding-it));
  - the Tools panel's side, `tools_panel.position` (`right`, the default, or `left`; [gui.md](gui.md#its-position));
  - whether the Tools panel shows, `tools_panel.shown` (on by default; the Toolbar's Tools and View › Panels › Tools, the `tools-panel` action, change it, and a reveal of a tool shows it, drawn disabled while `--conf` sets it; [gui.md](gui.md#hiding-the-tools-panel));
  - the second Tools panel's width, `tools_panel.second_width` (planned, decision 121; [gui.md](gui.md#the-second-tools-panel));
  - the page Settings last showed, `settings_window.page`;
  - how a click in the Styles tool applies a style, `styles.mode` (`append` or `replace`, chosen from its ⋯ › Mode; [gui.md](gui.md#the-styles-tool));
  - the log window's place, its size and the folder its Save to file… last wrote to, `log_window.*`.
- **The panels' positions** are each workspace's (decision 96; [gui.md](gui.md#workspaces)): its `[layout]` holds the Tools panel's side and the Browser's position. `tools_panel.position` and `browser.position` stay in the schema as each workspace's default where its file names no key of the same meaning. The window never writes them, a change writing the current workspace's file instead, and `--conf` still sets them for the run, over every workspace. The panels' sizes, `tools_panel.width`, `tools_panel.second_width`, `browser.columns` and `browser.rows`, stay app-wide.
- **Shape,** `browser.thumbnail_shape` (a segmented choice of Fit in square, `fit_in_square`, the default, and Fill square, `fill_square`, applied at once; [gui.md](gui.md#the-cell); decision 178), is the Photos page's row, first under Thumbnails; `--conf browser.thumbnail_shape=fill_square` sets it for a run.
- **Tools panel,** the Editing page's group:
  - Show tab names, `tools_panel.tab_names` (a boolean, on by default);
  - Mouse wheel scrolls the Tools panel, `tools_panel.wheel_scrolls_panel` (a boolean, on by default, applied at once; [gui.md](gui.md#the-scroll-wheel-over-a-row)), darktable's `darkroom/ui/sidebar_scroll_default`, off by default there. On, a plain scroll scrolls the panel and Ctrl+scroll, Option+scroll on the Mac, changes the slider or choice row under the pointer. Off, the wheel over a row changes it plain. `--conf tools_panel.wheel_scrolls_panel=false` turns it off for a run, its row then drawn disabled;
  - Open one processing tool at a time, `tools_panel.single_tool` (a boolean, off by default, applied at once; [gui.md](gui.md#one-tool-model)), darktable's `darkroom/ui/single_module`, on by default there. On, opening a processing tool's section closes the other processing tools' sections in the tab shown, utilities and other tabs left alone, and Shift-click on a header does the opposite either way;
  - Tools with two views open in, `tools_panel.two_views_open_in` (a segmented choice, `tools_default`, the default, `sliders` or `graphs`, applied at once; [gui.md](gui.md#show-as)): the view the Tone Equalizer, Colour Balance and the other tools with a graph or colour wheels over their sliders open in, each tool's own by default. Choosing sliders or graphs sets every tool, clearing the per-tool choices in `edit.show_as_sliders`.
- **Keep edits on this computer,** `library.keep_edits_here` (planned with the library's step 28, decision 101): a boolean, off by default, for every folder not yet edited. Its help says the known limit ([Edits in another user data folder](#edits-in-another-user-data-folder)). Its page and group are placed with the step.
- **Raw thumbnails from,** `library.raw_thumbnails_from`, darktable's `plugins/lighttable/thumbnail_raw_min_level` ("for unaltered images, use raw file instead of embedded JPEG from size") with its options and default, is the Photos page's second row, under Thumbnails.
  - Its help says what is built. Above the size, an unedited photo's thumbnail should come from a render of the raw, not the camera's JPEG. But no background renders are made yet, so a photo keeps the camera's JPEG until it has been opened, and then shows its own render at every size, whatever the setting says.
  - Owner `engine`, a choice of `apertrust_library::thumbnails::RawThumbnails`, kept by darktable's own strings (`always`, `small`, `VGA`, `720p`, `1080p`, `WQXGA`, `4K`, `5K`, `6K`, `8K`, `never`, `auto`), `never` by default, applied at once.
  - The app hands it to the session as it starts and as Settings changes it (`LibraryCommand::RawThumbnails`). What each option does is [library.md](library.md#thumbnails)'s.
- **Ratings and labels,** the Photos page's second group, after Thumbnails: a note of the person's own for each rating and colour label. So a scheme such as "3 stars: print candidates" or "purple: sent to the client" is written down where it is used. There are eleven rows, Reject, 1 star to 5 stars, then Red, Yellow, Green, Blue and Purple. Each is a text field. Its label is the rating's or the colour's words after its mark as the caption draws it (⊗, a star or the label's dot; `SettingRow::glyph`). "Add a note" shows in its field while empty (`setting-<id>-hint`). Its help names its rating or colour: "A note of your own for 3 stars, shown in tooltips and menus. It is never written to your photos."

  | Rows | Keys |
  | --- | --- |
  | Reject | `ratings.note.reject` |
  | 1 star to 5 stars | `ratings.note.stars_1` to `ratings.note.stars_5` |
  | Red to Purple | `labels.note.red`, `labels.note.yellow`, `labels.note.green`, `labels.note.blue`, `labels.note.purple` |

  - Each is a text, owner `app`, empty by default, applied at once. The stars' keys are `stars_1` to `stars_5`, since each part of a key starts with a letter. No length is enforced, the schema's texts having none.
  - **App-wide:** kept in `settings.toml`, never in a photo, its sidecar, a workspace or a Library, and never translated: the notes are the person's own words. `--conf ratings.note.stars_3=Print` sets one for a run, its row then disabled.
  - **Where they show:** after the rating's or the label's words wherever it is shown or set, "3 stars · Print candidates". That is:
    - the tooltips of the Browser's caption marks and of the caption under the photo;
    - the words of the rating and label actions in the menus (their ids unchanged);
    - the Metadata tool's Rating and Colour labels rows;
    - what screen readers hear ([gui.md](gui.md#the-caption-under-the-photo)).

    An empty note adds nothing.
  - **Later:** the Filters tool's rating and label rules show them too, with step 15b; a Library's own scheme may come with Libraries (Phase 5), if asked for.
- darktable's seven tabs hold lighttable and darkroom state that one view does not have, so they are not mirrored row for row: Apertrust mirrors darktable's modules, not its shell.
