# Roadmap

## In short

The roadmap is the one place for the plan: the phases with their exit criteria and gates, what is built and what remains, and [the library's steps](#the-librarys-steps). It lists what Apertrust is building, in the order it is building it, from the first commit on. It is written for anyone following the project: photographers curious about it, people who might contribute, and darktable's developers, whose colour science Apertrust starts from.

What Apertrust is, and what it will not do, is in [principles.md](principles.md). Every decision behind the plan is in [decisions/](decisions/README.md), and how the parts fit is in [architecture.md](architecture.md).

### Where the project stands

- **Phase 0's gate has passed.**
- **Phase 1's exit test,** `apertrust-golden pipeline`, renders 27 of the 29 test raws as darktable does. Two wait for a fix in the raw decoder, Sony's two lossy ARWs, which need rawler's dither-seed fix.
- **Phase 2 is well under way.** The desktop app opens and edits one photo with the tools [migrated so far](#the-migrated-tools), and opens a folder.
- **The migration from darktable** is planned to be complete at the end of Phase 3.

### How to read the lists

- `[x]` is built and on the main branch today. `[ ]` is planned, or in progress where it says so.
- The work runs in phases. Each phase ends with a test it has to pass, its gate, before the next one counts as started. Work from the next phase sometimes starts early, and is checked where it has landed.
- Dates are not promises. Apertrust is a part-time project, and the effort estimates assume about ten hours a week.

### The phases

The plan is thin vertical slices, each ending in something usable and testable, with early go/no-go gates so the project can stop cheaply if the core bet fails ([The plan at a glance](#the-plan-at-a-glance)).

| Phase | Goal | Exit criterion | State |
| --- | --- | --- | --- |
| [0. Foundations and spikes](#phase-0-foundations-and-spikes) | Prove the core bet cheaply | Three ported kernels within ΔE tolerance; viewport latency acceptable; the Slang decision made | Done |
| [1. Engine and CLI](#phase-1-engine-and-command-line) | Render a raw correctly with no UI | Every raw.pixls.us sample both decoders read as a colour mosaic, 29 of the 40, renders within a mean ΔE2000 of 0.01 of darktable's 16-bit render, at most 0.01% of pixels over 2.3 (decisions 23 and 62) | 27 of 29 pass |
| [2. GUI minimum](#phase-2-the-desktop-app-one-photo-end-to-end) | Edit one photo end to end with the first pass's tools | Open, edit, save a sidecar, reopen with the same look; every first-pass tool at its defaults leaves the render byte for byte as it was | Under way |
| [3. Core editing complete](#phase-3-core-editing-complete) | Usable for daily editing, and the editor sets the sliders | About 15 scene-referred operations work on real photos; the matching test reproduces the reference on real photo pairs within its threshold; the migration complete (decision 2) | Started early in places |
| [UX pass, after 3](#the-ux-pass) | Controls people find and predict | The usability tests meet the principles' first targets | Planned |
| [Mobile, after 3](#mobile-after-phase-3) | Edit on phones and tablets | Set when the phase is planned | Planned |
| [4. Layers and masks](#phase-4-layers-and-masks) | Local editing | Sky and subject edits work as designed, range masks evaluated on the background included | Planned |
| [5. Libraries and the index across folders](#phase-5-libraries-and-the-index-across-folders) | Manage hundreds of thousands of photos across folders, drives and computers | A query under 50 ms and an open under 1 s at 100,000 photos; the index rebuilt from the files alone; a Library of 500,000 photos over five folders searched | Planned |
| [6. Agents and AI](#phase-6-agents-and-ai) | The signature features | An agent can edit a photo; "match this look" produces editable settings | Planned |
| [7. Remote, HDR, packaging](#phase-7-remote-hdr-and-packaging) | Reach and polish | Editing from a browser on the home server; installers for all three platforms | Planned |

The full exit criteria, with the rough effort of each phase, are in [The plan at a glance](#the-plan-at-a-glance). A version usable for daily editing, at the end of Phase 3, is roughly 6 to 9 months away at this pace, and the full plan is 18 months or more. The UX pass and the mobile phase have names rather than numbers, so the phases after them keep theirs. Both come after Phase 3, the UX pass first, before layers.

### The migration

A major part of Apertrust is built on darktable's trusted colour science, in two stages ([The migration, then Apertrust's own way](#the-migration-then-apertrusts-own-way)):

- **The migration, Phases 0 to 3.** darktable's processing and editing modules are rewritten for the GPU, one module at a time. The golden-image tests compare every migrated step with darktable's own render, and a step counts as migrated only when it matches. Nothing of darktable is loaded or linked.
- **Apertrust's own way, after the migration.** Apertrust evolves on its own, and its own renders become its baselines. Edits made with the migrated tools keep rendering exactly as before.

### The gates

Each gate is a question the project answers before going on ([Go/no-go gates](#gono-go-gates)):

1. **After Phase 0:** do AI-assisted ports match darktable's quality, and does the viewport feel fast? **Passed.**
2. **After Phase 2:** does a photo edited with the first pass's tools render as darktable renders it, as fast as the viewport spike promised?
3. **After Phase 3:** is Apertrust replacing darktable or a commercial editor in daily use, and does the editor set the sliders, the matching test passing on real photo pairs (decision 11)?
4. **After the UX pass:** does editing feel better than darktable on real photos? The usability tests measure the principles' first targets. The targets are that 4 of 5 get an edit they are happy with within 15 minutes, and 4 of 5 predict what a slider will do before moving it.

### Keeping the roadmap current

- **When an item lands,** its `[ ]` becomes `[x]`, in the same change, and the state of its phase follows.
- **When the plan changes,** the roadmap changes with it: a new or changed decision updates the roadmap in the same pull request (the `decision-log` skill).
- **Keep the page true,** as the documents rule asks: it states what is decided and built now, with no dates of decisions and no who decided ([standards/writing.md](../standards/writing.md)).

### Where things are

- The plan's phases are in [The plan at a glance](#the-plan-at-a-glance) and in each phase's section, with its checklist.
- The library's steps, 1 to 33, are in [The library's steps](#the-librarys-steps).
- The darktable modules and their state are in [The migrated tools](#the-migrated-tools).
- What is not planned is in [Not planned](#not-planned), from [principles.md](principles.md).

## Details

### Status

What Apertrust is building, in the order it is building it, from the first commit on. It is written for anyone following the project: photographers curious about it, people who might contribute, and darktable's developers, whose colour science Apertrust starts from.

**How to read it.**

- `[x]` is built and on the main branch today. `[ ]` is planned, or in progress where it says so.
- The work runs in phases. Each phase ends with a test it has to pass, its gate, before the next one counts as started. Work from the next phase sometimes starts early, and is checked where it has landed.
- Dates are not promises. Apertrust is a part-time project; the effort estimates [below](#the-plan-at-a-glance) assume about ten hours a week.
- This page is the one place for the plan: the phases with their exit criteria and gates, what is built and what remains, and [the library's steps](#the-librarys-steps). What Apertrust is, and what it will not do, is in [principles.md](principles.md); every decision behind the plan is in [decisions/](decisions/README.md), and how the parts fit is [architecture.md](architecture.md).

```mermaid
flowchart LR
    p0["Phase 0<br/>foundations"] --> p1["Phase 1<br/>engine and CLI"] --> p2["Phase 2<br/>desktop app"] --> p3["Phase 3<br/>core editing,<br/>migration complete"]
    p3 --> ux["UX pass"] --> p4["Phase 4<br/>layers and masks"] --> p5["Phase 5<br/>libraries and the index<br/>across folders"] --> p6["Phase 6<br/>agents and AI"] --> p7["Phase 7<br/>remote, HDR,<br/>packaging"]
    p3 --> mobile["Mobile"]
```

**Where things stand.** Phase 0's gate has passed. Phase 1's engine renders 27 of its 29 test raws as darktable does; two wait for a fix in the raw decoder. The desktop app's Phase 2 is well under way: it opens and edits one photo with the tools [migrated so far](#the-migrated-tools), and opens a folder. The migration from darktable is planned to be complete at the end of Phase 3.

### The plan at a glance

Thin vertical slices, each ending in something usable and testable, with early go/no-go gates so the project can stop cheaply if the core bet fails. Effort assumes part-time work, about 10 hours a week.

| Phase | Goal | Exit criteria | Rough effort | State |
| --- | --- | --- | --- | --- |
| 0. Foundations and spikes | Prove the core bet cheaply | Three ported kernels within ΔE tolerance; viewport latency acceptable; the Slang decision made | 3–5 weeks | Done |
| 1. Engine and CLI | Render a raw correctly with no UI | Every raw.pixls.us sample both decoders read as a colour mosaic, 29 of the 40, renders as `apertrust-cli --conf engine.tone_mapper=agx export` does before rounding to 8 bits within a mean ΔE2000 of 0.01 of darktable's 16-bit render, at most 0.01% of pixels over 2.3, with Apertrust's crop and levels on both sides (decisions 23 and 62) | 5–7 weeks | 27 of 29 pass |
| 2. GUI minimum | Edit one photo end to end with the first pass's tools | Open, edit, save a sidecar, reopen with the same look; every first-pass tool at its defaults leaves the render byte for byte as it was | 5–7 weeks | Under way |
| 3. Core editing complete | Usable for daily editing, and the editor sets the sliders | About 15 scene-referred operations work on real photos (rawprepare, white balance, highlight reconstruction, demosaic, input colour, exposure, color calibration, sigmoid or AgX, color balance rgb, tone equalizer, denoise, lens correction, crop, output colour); the matching test reproduces the reference on real photo pairs within its threshold; the migration complete, every first-pass tool in the app and passing its golden comparisons, Apertrust's own renders the baselines from then on (decision 2) | 7–10 weeks, plus the matching slice | Started early in places |
| UX pass, after 3 | Controls people find and predict | The usability tests meet the principles' first targets | Not estimated yet | Planned |
| Mobile, after 3 | Edit on phones and tablets | Set when the phase is planned | Not estimated yet | Planned |
| 4. Layers and masks | Local editing | Sky and subject edits work as designed, range masks evaluated on the background included | 5–7 weeks | Planned |
| 5. Libraries and the index across folders | Manage hundreds of thousands of photos across folders, drives and computers | A query under 50 ms and an open under 1 s at 100,000 photos (spike L2's targets); the index rebuilt from the files alone; a folder copied to another computer and system opening with its edits and albums; a Library of 500,000 photos over five folders searched; a folder kept offline browsed after the cache has passed its limit, with no row lost; with step 27b, unless it moves to Later, a Library saved in a folder opened on a second computer with its albums, and changed on both, every change kept | 5–7 weeks | Planned |
| 6. Agents and AI | The signature features | An agent can edit a photo; "match this look" produces editable settings | Ongoing | Planned |
| 7. Remote, HDR, packaging | Reach and polish | Editing from a browser on the home server; installers for all three platforms | Ongoing | Planned |

A version usable for daily editing, at the end of Phase 3, is roughly 6 to 9 months away at this pace; the full plan is 18 months or more. The UX pass and the mobile phase have names rather than numbers, so the phases after them keep theirs. Both come after Phase 3, the UX pass first, before layers.

#### Go/no-go gates

1. **After Phase 0, about a month in:** do AI-assisted ports match darktable's quality, and does the viewport feel fast? If not, stop; the month still yields tools and knowledge useful for darktable. **Passed.**
2. **After Phase 2:** does a photo edited with the first pass's tools render as darktable renders it, as fast as the viewport spike promised? The UX bet is the UX pass's gate, and the matching test Phase 3's.
3. **After Phase 3:** is Apertrust replacing darktable or a commercial editor in daily use? If not for its author, not for anyone. And does the editor set the sliders, the matching test passing on real photo pairs (decision 11)?
4. **After the UX pass:** does editing feel better than darktable on real photos? Usability tests with photographers new to Apertrust, from darktable and from commercial raw editors, measure the principles' first targets. The targets are that 4 of 5 get an edit they are happy with within 15 minutes, and 4 of 5 predict what a slider will do before moving it. The tests confirm or revise the targets ([principles.md](principles.md), How we will know it works).

#### Practices throughout

- Product choices follow [principles.md](principles.md) (decision 1).
- The same porting workflow for every darktable port (decision 2): spec from darktable's source, Slang kernel, golden tests, provenance in the manifest.
- Project conventions written down for agents: widgets only emit commands; fp32 kernels; no reliance on NaN checks; one owning tool per parameter; a tool that is off, or untouched, a no-op, with its test; invariant tests for every tool.
- [decisions/](decisions/README.md) as the decision log: every architectural choice is recorded there, one file each.
- Regular testing on the homelab GPUs (NVIDIA, AMD, Apple at minimum) with self-hosted runners, not only on software rendering.
- Image-quality results published where photographers can see them (decision 1; [testing.md](testing.md)).

### The migration, then Apertrust's own way

A major part of Apertrust is built on darktable's trusted colour science. The plan has two stages.

1. **The migration, Phases 0 to 3.** darktable's processing and editing modules are rewritten for the GPU, one module at a time, each with its controls under darktable's labels. The golden-image tests compare every migrated step with darktable's own render, and a step counts as migrated only when it matches. Nothing of darktable is loaded or linked: the code is Apertrust's, written from darktable's source. The migration is complete when the first pass's tools, [listed below](#the-migrated-tools), are all in the app and pass their comparisons, at the end of Phase 3.
2. **Apertrust's own way, after the migration.** Once the whole project is migrated, Apertrust evolves on its own: usability work on the interface, layers, editing towards a goal. Its own renders become its baselines from then, and edits made with the migrated tools keep rendering exactly as before.

### Phase 0: foundations and spikes

Goal: prove the core bet cheaply, before building on it. Gate: do migrated kernels match darktable, and does the viewport feel fast? **Passed.**

- [x] A Rust workspace with continuous integration on macOS (Metal), Windows (Direct3D 12) and Linux (Vulkan), the GPU tests running on software GPUs where there is no hardware one.
- [x] The golden-image harness, the migration's check: each migrated step compared with darktable-cli's render by ΔE2000, with a tolerance per case.
- [x] Raw decoding with rawler, a decoder written in Rust, pinned by a corpus of 40 raw.pixls.us samples.
- [x] The kernel spike: kernels written in Slang and compiled to WGSL, with automatic derivatives, as fast as hand-written WGSL.
- [x] The viewport spike: a 60 MP raw with a live exposure slider, in correct colour on macOS and on Linux under Wayland.
- [x] Phase 0's golden cases passing on an Apple M4, an NVIDIA RTX 5060 and an AMD Radeon 780M.

### Phase 1: engine and command line

Goal: render a raw correctly, with no interface. Migration: the eight steps every photo needs. Exit criterion: every raw.pixls.us sample both decoders read as a colour mosaic, 29 of the 40, renders within a mean ΔE2000 of 0.01 of darktable's 16-bit render, with at most 0.01% of pixels over 2.3.

- [x] The pipeline: every intermediate image kept on the GPU, planned once per change, cached so that a change reruns only what follows it (the pipeline core: planning, GPU-resident buffers, caching, tiling, row strips for small bindings).
- [x] The operation interface, and one crate per operation (decision 20).
- [x] The eight processing steps every photo needs, one pass each (decision 22). They are raw black and white points, white balance, highlight reconstruction, demosaic (RCD for Bayer, Markesteijn for X-Trans), exposure, input colour profile, AgX tone mapping and output colour profile.
- [x] A fast viewport pipe: an exposure change costs about 5.5 ms of GPU time on an M4, whatever the photo's size.
- [x] Tiled exports for images too large for GPU memory, equal to an untiled export bit for bit.
- [x] Software GPUs (lavapipe on Linux, WARP on Windows) run the same kernels, with large images split into strips and tiles to fit their limits.
- [x] Edits saved in a readable `.apxmp` file beside the raw; the original is never touched.
- [x] `apertrust-cli`: `info`, `edit`, `export` and `preview`.
- [x] The whole-pipeline exit test: 27 of the 29 samples match darktable at a mean ΔE2000 of about 0.001.
- [ ] The last two samples, Sony's lossy ARWs, waiting for rawler's dither-seed fix.
- [x] Timings on WARP.
- [ ] Timings on lavapipe, waiting for the timing workflow's next run.

### Phase 2: the desktop app, one photo end to end

Goal: open, edit, save and reopen a photo with the first pass's tools. Migration: a tool in the app for every step already migrated, and the tools most edits use. Exit criterion: a photo reopens with the same look, and every first-pass tool at its defaults leaves the render exactly as it was. Gate: a photo edited with these tools renders as darktable renders it, as fast as the viewport spike promised.

#### The window and the shell

- [x] A design system, translation and the egui shell, in [gui.md](gui.md)'s build order (decision 36). The design system: dark (the default), grey, light and high-contrast themes checked for contrast, with a neutral surround for the photo; IBM Plex Sans; icons.
- [x] Translation: British English, Ukrainian and Polish from the start (the translations are drafts awaiting native review), and American English as an overlay of British English's spelling.
- [x] Screen readers: every control reports its name, role and value through AccessKit.
- [x] The shell: the Toolbar, the Tools panel with its tabs, the viewer bar, the photo with its shooting data under it, and the Browser.
- [x] The Mac's window: the traffic lights in the Toolbar, and the native menu bar.
- [x] Linux's window (X11 and Wayland): its own title bar, caption buttons and one menu button.
- [x] Windows' window: its own title bar, caption buttons and one menu button.
- [x] Use the system's title bar on Windows and Linux, a setting off by default, for tiling window managers and desktops whose own frame a person prefers (decision 39).
- [x] The menu button drawn as the app's icon, or ☰ as the Menu button setting chooses, and no separate mark: About in the app menu on the Mac and in Help elsewhere (decision 39).
- [x] Windows' Alt pressed and released alone, and native hit testing.
- [x] The main window's shadow on Wayland with the app's own frame, the dialogs', drawn in subsurfaces outside the window and taking no input, none maximised or in full screen (decision 39; [gui.md](gui.md#the-main-windows-shadow-on-wayland)).
- [ ] The main window's shadow off while tiled on Wayland, once a winit release eframe uses reports the tiled state (decision 39).
- [x] Actions with a default keyboard map, shown in tooltips and menus; keys can be overridden in the settings file.
- [x] Settings kept in a file, with `--user-data-dir` and darktable's `--conf` for one run; a Settings window for the theme and language.
- [ ] The Settings window's other pages, Shortcuts first, with decision 98's steps below.
- [x] Hardware acceleration in Settings › Processing (decision 82):
  - the Graphics API row and `--backend`;
  - the graphics card as a list with CPU (no graphics card);
  - the "In use" line and its warning;
  - Restart now;
  - a way back from a start that did not finish, and `--safe-mode`.
- [x] A log window, Help › Show Log: this session's log kept in memory while Settings' Diagnostics says so, filtered, copied or saved as the terminal writes it ([gui.md](gui.md#the-log-window)).
- [x] The photo's background: six neutral greys from black to white, chosen from the surround's right-click menu or the View menu, the theme's own the default, those for judging colour within ISO 12646.
- [x] An accent of one's own ([#1109](https://github.com/apertrust/apertrust/issues/1109); [gui.md](gui.md#the-accents-family)):
  - each theme's accent family made from one accent by its rules;
  - the setting `accent` kept as `#RRGGBB` and carried across themes;
  - Settings › General's Accent colour row under Theme, one line of a hex field, Theme default and five swatches, its reset the theme's own;
  - a full colour picker waits for decision 107's colour kind of setting.
- [ ] Help (decision 97; [gui.md](gui.md#help-and-the-apertrust-guide)):
  - Built (#1190): topics, the Guide's page paths, a tool's from its kind and id, and `apertrust --list-help-topics`. All of these go through one `Topic` and `Intent::Help`:
    - Help last in every Tools panel tool's ⋯, the browser bar's options, the Tools panel's ⋮ and the toolbar menu;
    - Apertrust Guide in the Help menu;
    - the Import sheet's footer button;
    - Settings' Help button (in its footer, and on the Mac at its page's bottom start);
    - the `help` action on a Tools panel tool's header and on the Viewer.
  - Left: the `help` action on the Browser, and the Guide's CI, checking its pages against the topics `--list-help-topics` prints, in the Guide's repository, which is built and published at `guide.apertrust.org` by version.
- [x] Help › Get Sample Photos… (decision 129, [#1210](https://github.com/apertrust/apertrust/issues/1210); [library.md](library.md#the-sample-photos)):
  - the one downloader of pinned files in `apertrust-base`, on ureq and rustls with ring (built);
  - the library's `samples`, which looks up the build's release of the sample photos, or `samples.release`'s, by its `SHA256SUMS` and a `HEAD` on its zip, downloads it and unpacks it into the Pictures folder (built);
  - the item, which asks first, runs it as a job and opens the folder in folder mode.
- [x] Context menus' first slice (decision 91; [gui.md](gui.md#context-menus)): the API by which tools add items as data, each a registry action placed by section and order, a tool's own actions generated into the registry as `tool-<tool>-<action>` (#210); History's Reset in the photo's and a thumbnail's right-click menus (#223), a thumbnail's opening its photo first, keeping a selection that holds it; Orientation ▸ in the photo's, its four buttons as a submenu; and a History step's menu, Go to Step, Show Tool, Compress up to Here and Truncate after Here, the last two on Compress and Truncate at a step (#219).
- [x] A tool's ⋯ with the app's items (decision 91; [gui.md](gui.md#context-menus)): Reset first, enabled and run as the header's ↺, then Copy Settings and Paste Settings on a processing tool, drawn disabled until built; the tool's own items between them and the layout's (#217).
- [x] The Browser's own menu on its empty area (decision 91; #218): Select All, Select None, then the browser bar's options, read from the list the browser bar builds its own from; opened by a right-click there, or by Shift+F10 and the Menu key on the browser bar's Sort or Zoom.
- [x] File › Open… for one or more raws, opened alone together, the first active (decision 46); a folder or raws dropped onto the window; View › Collections (L) revealing Collections, as any tool is revealed (decisions 37 and 73).
- [x] Dialogs as native windows on the Mac, and its system alerts.
- [x] Wayland modal dialogs and drawn alerts on Linux; X11's native hints come later.
- [x] Native dialogs and alerts on Windows: their frame, the owner disabled while one is open, and the alerts drawn by the host as on Linux (decision 41).
- [x] An edit written by a newer Apertrust opens for viewing only and is never overwritten.

**The single-instance hand-off** (decision 89; [gui.md](gui.md#instances-and-windows)), one step, one pull request:

- [x] One instance and one window per user data folder, held by `instance.lock`:
  - on Windows a named pipe and on Linux an abstract socket, each only the user's own;
  - a second start or Open With handing its paths, already absolute, and its activation token to the running app and exiting;
  - on macOS, where LaunchServices delivers opens to the running app, a second start from a terminal refused;
  - on Windows, Open With takes one file. Several files come through Send To, one start with every file, or through Open where Apertrust is the type's default, one start per file. Each start hands off, and those starts are joined into one open while each comes within 500 ms of the one before. The hand-offs arriving while the instance starts are joined with its own;
  - the switch test:
    - 15 raws, the most Explorer offers Open for with `Document`, Apertrust the type's default, opened on Windows 11 (#346), the app closed and running;
    - the largest gap between the hand-offs' arrivals recorded;
    - `DelegateExecute` replacing the join before the first release if it passes 250 ms;
    - Send To, one start, no stand-in for it;
  - a start with flags for one run refused;
  - another user data folder's name in its window's title;
  - an open from outside replaces the window's place, as now.
  - Built, but for the switch test's measurement, which waits for Windows.

**One tool model** (decision 93; [gui.md](gui.md#one-tool-model)): every tool a processing tool or a utility, sharing one declaration and one header, in six steps, each reviewed before the next, 93.2 and 93.3 one pull request, 93.4 and 93.5 another:

- [x] 93.1. The renames and the parent, mechanical, with no behaviour change: `Definition` to `ProcessingDefinition`, `Utility` to `UtilityDefinition`, the trait `Tool` to `ProcessingTool`, `Definition::presets` to `preset_rows`, and the fields every tool shares into `ToolDefinition`; the docs' names with them.
- [x] 93.2. `UtilityTool` in the app, with one `Context`, History, Scopes and Collections implementing it, Collections joining `UTILITIES`.
- [x] 93.3. One header and ⋯ for every tool in `TOOLS` and `UTILITIES`, from `&ToolDefinition`, History's ⋯ items declared with it, Truncate History an item of its own; Export's with 93.5.
- [x] 93.4. The utilities on the page model, their widgets as custom rows and `UtilityDefinition::check` refusing a row that edits: Scopes first, then History, then Collections.
- [x] 93.5. Export on the tool model: Export implements `UtilityTool` and joins `UTILITIES`, drawn with the shared header, its ↺ its own and its presets button, which opens Export's presets (decision 106), its page custom rows drawing what it drew, so nothing a person sees changes.
- [x] 93.6. Export's page as setting rows naming the `export.*` keys by full key, before Import's sheet shares those rows ([Export](#export)):
  - the page model grows setting rows naming a key in full with their words declared;
  - a utility's settings kept in the store and never sent through `PhotoModeCommand::Settings`;
  - options disabled at run time, a No and Yes style, tooltips and notes the utility supplies, and settings counted in a group;
  - Export's header drawn through the shell's head with its `photo` set.

**The window's parts named by their role** (decision 95): the top, side, central and grid panels become the Toolbar, Tools (the Tools panel), the Viewer and the Browser. The central and grid bars become the viewer bar and the browser bar, and Browse Collections. It is recorded, then one pull request:

- [x] The rename, in one pull request of commits by layer, with no change of behaviour or look beyond the words:
  - the code's identifiers;
  - the words and their Fluent ids in British and American English, Ukrainian and Polish, View › Browse becoming View › Collections (L);
  - the settings keys, action ids and Browse's id, renamed with no migration, `settings.toml` staying at version 1;
  - the themes' two sizes, the theme loader still reading their old names;
  - then the docs, the decision records that name the parts among them, gui.md, library.md, settings.md, crates.md and the tool docs with their anchors.
- [ ] The UI wireframe's boards, and the agent kit's `ui-conventions` and `desktop-architecture` skills, with the new names: planned, once the rename lands.

**Workspaces** (decision 96; [gui.md](gui.md#workspaces)): a workspace its tabs, each tab's tools, the tools it hides and its toolbar, in a file of its own; a tool in no tab hidden, still reachable; Find Tool…. Seven steps, each one pull request usable on its own, reviewed before the next:

- [x] 1. The workspace model: `workspaces/<id>.toml` (tabs with id, title and icon; pinned and order per tab; hidden; seen; version), Complete built in, its file `data/workspaces/complete.toml`, a person's own workspaces defined by writing a file; `settings.toml`'s `workspace`; the tab last shown in `state.toml`.
- [x] 2. Switching: View › Workspace, and Essentials built in, `data/workspaces/essentials.toml`: Complete's tabs but Raw, with some of its tools, and Tones, which Complete hides, in the one order both workspaces share; every other tool hidden. No darktable workspace is built in (decision 38).
- [x] 3. Hidden tools: a tool in no tab, the Hidden tab with Show Hidden Tools, Show Hidden Tools in the Tools panel's ⋮ so every hidden tool can be reached, the dot on ⋮ while a hidden tool changes the photo; View › Collections and History's Shift-click revealing a hidden tool in the Hidden tab.
- [x] 4. ⋯'s layout items:
  - Pin Tool or Unpin Tool, Move Tool to Tab ▸ and Remove Tool, and for a hidden tool Show Tool in Tab ▸ alone, so a hidden tool comes back before dragging exists;
  - Alt+↑ and Alt+↓ on a focused header and the `section-*` actions, with ⋯ the routes a person has today;
  - screen readers' custom actions (decision 83's), Move Tool Up and Move Tool Down among them, in the AccessKit tree, reaching screen readers once AccessKit's platform adapters pass custom actions on;
  - each move written to the workspace's file whole, once the layout has stood still for a second, at once on a switch and on exit.
- [x] Move Tool Up and Move Tool Down in a tool's ⋯, after Pin Tool or Unpin Tool:
  - one place in its list, the pinned or the scrolling one, as Alt+↑ and Alt+↓;
  - disabled at the list's ends with a tip saying why, none for a hidden tool;
  - the single-pointer alternative to the drag that WCAG 2.2's 2.5.7 asks for.
- [ ] 5. The tab bar's menu, on a right-click and in ⋮ beside step 3's Show Hidden Tools: Find Tool…, Show Hidden Tools, Workspace ▸ (ending in Restore Defaults, deleting a built-in workspace's file), Reset Tab, Processing Order. Find Tool… and Workspace ▸ in ⋮ are built ahead of it.
- [x] Add Tool ▸, the tab bar's menu's first item, alone in it so far:
  - on a right-click on a tab's icon, the bar's empty end or the Tools panel's empty space under a tab's last tool, Shift+F10 on a tab, and in ⋮;
  - the tools not in the tab under the tab holding them, then the hidden ones, each moved or shown there by its `section-move-to-tab-<n>`.
- [x] 6. Search: Find Tool… (Ctrl+Shift+F), the field in the tabs' place, the tabs disabled, the list empty until typing, hidden tools found too, Esc back to the tab.
- [ ] 7. Dragging a header, as decision 83 designs it: reorder, pin by a drop in the pinned area, move to another tab through its icon; the closed hand while one is carried (decision 130).
- [x] Each workspace's panel positions ([#425](https://github.com/apertrust/apertrust/issues/425); [gui.md](gui.md#workspaces)):
  - the Tools panel's side and the Browser's position in the workspace's `[layout]`, a key left out taking the app-wide setting, the sizes staying app-wide;
  - switching places the panels, a change writes the current workspace's file;
  - the Customise Workspace window's two rows, written at Done;
  - Restore Defaults bringing a built-in's positions back.

**Main controls first,** for 0.1 (decision 152; [gui.md](gui.md#main-controls-first)): each processing tool's main controls declared once, the same in every workspace; a workspace with Main controls first on, Essentials, showing only those, the rest behind More (n) at the tool's foot; Complete showing every control. Three steps after the record, each one pull request:

- [x] 152.1. Each tool's main controls: `ToolDefinition::main_controls`, `check`'s refusals, the helper saying which rows show and what More (n) counts, and each tool's list on its page.
- [x] 152.2. A workspace's switch: `main_controls_first` in its file, Essentials on and Complete off, fixed; its toggle row in Customise Workspace; New Workspace… off, Duplicate Workspace…, Export and Import keeping it.
- [x] 152.3. More and Less in the Tools panel: the line with its count and "· N changed", ⋯ › Show All Controls, the open state per tool, app-wide, hidden tabs, the Tone Equalizer's warning pointing to More › Zones. Find Tool… matches tools alone, and no reveal names a hidden row yet, so none opens More until one does.

**Actions and shortcuts after darktable** (decision 98; [gui.md](gui.md#actions-after-darktable)): darktable's action and shortcut framework ported whole, by stable ids, `[keys]` keeping the differences. Phase 2's four steps, each one pull request usable on its own; steps 5 to 9 are [Phase 3's](#shortcuts):

- [ ] 1. The model:
  - the shortcut with darktable's trigger, element, effect, speed, instance and device;
  - the kinds with darktable's elements and effects;
  - the owned registry shown as a tree;
  - `[keys]`' inline form, always compared with the built-in defaults, `default = true` keeping a shortcut assigned while defaults are not loaded, and a person's key winning over a clashing default.
- [ ] 2. The tools' actions:
  - every tool's node, tabs, controls (one action per control, acting on the row the current mode shows), preset rows, toggles, buttons, pickers and setting rows generated from its definition;
  - a processing tool's effects sent as the session's commands and a utility's setting rows set through the app's settings store (decision 93);
  - `tool-<tool>-enable` for each processing tool that is not always on, built as its toggle alone (decision 115).
- [ ] 3. Settings › Shortcuts, darktable's page: the actions tree, the grouped shortcuts list, both searches, recording a key with its modifiers, editing element, effect, speed and instance, the clash questions, Restore… and Load default shortcuts at startup; Help › Keyboard Shortcuts.
- [ ] 4. Every shortcut in a control's tooltip, and darktable's toasts as echoes over the photo and to screen readers, decision 118's step 118.3.

**Notices and states** (decision 118; [gui.md](gui.md#notices-and-states)): events over the photo, states drawn where they live, problems kept until closed or resolved; one `Notice` through one queue and one renderer, no message history. Five steps, each one pull request usable on its own:

- [ ] 118.1. The queue, the renderer and the bottom lane:
  - `Notice`, `Post`, `Notices`, `NoticeLanes`, `Intent::Notice` and `Reaction::Notice`;
  - today's notices in the photo's middle, the shell's status, the batch's notice and Not saved's message moved into it as results and problems, nothing left in the photo's middle;
  - a result's time counted only while seen;
  - ✕, Esc and a live node per lane.
- [ ] 118.2. Notices faded while a slider or the photo is dragged or before and after are compared, a problem a small warning mark meanwhile; Messages stay in Settings › General (`notices.stay`).
- [ ] 118.3. Echoes in the top lane, shown only while the changed control is out of sight, with decision 98's step 4.
- [ ] 118.4. States: Rendering… from the viewer bar to the caption; the zoom value's warning, "⚠ 100%", with decision 116.
- [ ] 118.5. `Event::Notice` from the library and the engine, with `severity` and `key`, with the library's step 12.

#### Editing

- [x] The viewport in sRGB, the Mac's window tagged sRGB for ColorSync.
- [x] Display colour (decision 26): the photo and the interface converted to the display's profile on the way to the screen, at egui's output and in the viewport's shader, from `display.profile`.
- [ ] Display colour from the system: each platform's monitor profile, a window moving to another screen, and no second conversion where the system converts (decision 26). Wayland, X11 and Windows built; X11 to be checked in an Xorg session, Windows with two monitors.
- [ ] A zoom never refused (decision 116): where the detail cannot render, the fitted frame enlarged to the zoom, or the last frame where that fails too, the zoom value marked ⚠ with the reason, `SessionError::Zoom` gone.
  - Then each known cause fixed in its own issue: #832 and #833 fixed, #771 and #840 left.
- [x] The tool layer with bindings (`apertrust-tools`, decision 28) and `.apxmp` version 1.
- [x] A tool panel drawn from each tool's definition (decisions 29 and 42): darktable's page, its tabs and collapsible groups, sliders that show values as darktable writes them, choices that list only what the photo allows.
- [x] Edits save themselves after each change.
- [x] The migrated tools listed [below](#the-migrated-tools), each darktable's module with its parameters as controls (decision 2, [tools/README.md](tools/README.md)): White Balance and Colour Calibration with its Adaptation and Mixer tabs (decision 27); the Tone Equalizer, its mask keyed apart from its band curve, with two rounds of export tiles (decision 15); Colour Balance, run only while used (decision 32).
- [x] The Complete workspace's tabs by editing stage (decision 38; [gui.md](gui.md#the-tabs-by-editing-stage)): Photos, Adjust, Detail, Geometry, Effects, Raw and History, opening on Adjust.
  - [x] Each tab's list in editing order, Raw's in processing order, now `data/workspaces/complete.toml` (decision 96), and `panel-tab-7`; Scopes pinned over the five editing tabs.
  - [x] The tab ids `adjust`, `detail`, `geometry`, `effects` and `raw`, darktable's old ids read as unknown in the Complete workspace, and the labels in British and American English, Ukrainian and Polish.
  - [x] Five tab icons, one colour in Lucide's style, drawn on the wireframe first.
  - [x] The test that held each tab's list to `OPERATIONS` reversed replaced by one holding the Complete workspace's lists to decision 38's, each tool in exactly one tab.
- [ ] Phase 2's tools are darktable's. They are raw black/white point, white balance, highlight reconstruction, demosaic, denoise (profiled), rotate and perspective, orientation, input colour profile, exposure, tone equalizer, colour calibration, Primaries, colour equalizer, colour balance RGB, AgX and output colour profile. Of these, left:
  - [x] Input Colour Profile as a tool.
  - [x] Colour Equalizer as a tool; its pickers' quads and mask displays to come.
  - [x] Rotate and Perspective, ported.
  - [ ] Denoise (profiled), ported, with darktable's noise profiles.
- [x] Exposure's page as redesigned, a darktable tool with a page of Apertrust's own in the first pass (decision 131), its edits and renders unchanged (decision 88; [tools/exposure.md](tools/exposure.md#the-page-as-redesigned)), one pull request each:
  - [x] 1. The camera's rows: hidden where the photo gives them nothing to do, their labels with the camera's value.
  - [x] 2. Automatic mode's page: Manual | Automatic, Automatic disabled on an image that is not a raw; Meter at, Place at and Exposure applied; Auto dropped from Exposure.
  - [x] 3. Picker target, Middle grey or Lightness, in place of Area exposure mapping; measure mode gone.
  - [x] 4. The reference: Picker target's Reference, kept across photos, with its own picker.
  - [x] 5. The two warnings.
  - [x] 6. Checked against the wireframe's board in every variant.
- [x] The Tone Equalizer's page as redesigned, the bands and the Zones group, a darktable tool with a page of Apertrust's own (decision 131), its processing and stored values darktable's (decision 137; [tools/tone-equalizer.md](tools/tone-equalizer.md#the-page)), one pull request each:
  - [x] 1. The decision and the docs.
  - [x] 2. The page: the bands and the Zones group, the rows moved, renamed and shown as darktable shows them, the ids renamed (decision 136), the words in the four languages; the Show as switch, the page its first user.
  - [x] 3. The zones' histogram, the `mask_histogram` readout (decision 19), on the bands' graph and the Zones strip with the warnings.
  - [x] 4. Fit zones, the `Compute` end item over that readout, and the warnings' tooltip naming it.
  - [x] 5. Show zones, the `View` end item and the Viewer's view of the zones.
  - [x] 6. Adjust on the photo: the pointer's zone, a scroll raising or lowering the tones under it, a fixed tone and ↑ ↓, an Adjust photo mode that reads (decisions 124 and 139).
- [x] Colour Balance's page as redesigned, Master, Colour grading and the Tonal ranges group, a darktable tool with a page of Apertrust's own (decision 131), its processing and stored values darktable's (decision 138; [tools/colour-balance.md](tools/colour-balance.md#the-page)), one pull request each:
  - [x] 1. The decision and the docs.
  - [x] 2. The page: the tabs, the rows moved, renamed, grouped and ordered, Colour grading as sliders, the ids renamed (decision 136), the tool named Colour Balance (decision 135), the words in the four languages.
  - [x] 3. Fit white point, a one-shot pick of the white point's picker over the whole photo.
  - [x] 4. The tracks: Luminance and Chroma painted, Chroma following its wheel's Hue.
  - [x] 5. The tonal ranges' graph.
  - [x] 6. The colour wheels, and the Show as switch on Colour grading, opening in Wheels.
  - [x] 7. The Show eyes: Show shadows, Show mid-tones and Show highlights, `View` end items.
  - [x] 8. Tonal ranges an options group under both tabs, Fit white point a wand on its header, a one-shot picker allowed on a group's header.
- [x] AgX's page as redesigned, Tones and Colours, a darktable tool with a page of Apertrust's own (decision 131), its processing and stored values darktable's, now the AgX method's page of Dynamic Range (decisions 141 and 142; [tools/agx.md](tools/agx.md#the-page)), one pull request each:
  - [x] 1. The decision and the docs.
  - [x] 2. The page: the two tabs, the rows moved, renamed, grouped and ordered, Colour adjustments drawn inverted, Match Exposure in ⋯, the ids renamed (decision 136), the words in the four languages.
  - [x] 3. Colour style: a preset row over darktable's Reset primaries menu, with Custom, tested against darktable's values.
  - [x] 4. The read-only strip: the curve as the operation renders it from Black point to White point, the subject and where the straight part ends, from the tool's values.
  - [x] 5. The per-colour tracks painted as darktable paints them.
  - [x] 6. The photo's light behind the strip: `agx`'s `input_histogram` readout (decision 19), each channel as the curve reads it.
- [ ] Dynamic Range: one tool with a Method row, the tone mappers its methods, AgX the first (decision 142; [tools/README.md](tools/README.md#tone-mappers)), one pull request each:
  - [x] 1. The decision and the docs.
  - [x] 2. The tool: `dynamic_range` in place of `agx`:
    - its Method row a segmented choice of one segment, AgX;
    - `method` a control of the tool alone binding no parameter;
    - AgX's ids under the prefix `agx_`, the words in the four languages, the workspaces' lists and the tests.
  - [x] 3. With Sigmoid, the second method: its segment first, Sigmoid then AgX, the simplest first; switching, one history step, each method keeping its values, the methods not chosen left out of the plan; presets under method headings.
  - [x] 4. The Default tone mapper setting in Settings › Processing › New edits, the method a new edit starts on and records; darktable's tone mapper on as the method is the import's, step 51.7.
  - [x] 5. The name Dynamic Range, `dynamic_range`, before the first release: its ids, words and Find Tool…'s aliases.
- [ ] White Balance and Colour Calibration made easy, over darktable 5.8 (decision 27; [tools/white-balance.md](tools/white-balance.md#the-page-over-darktable-58)): White Balance is where you set the light, and Colour Calibration follows it, unless you choose a light there yourself. One pull request each, the move in two, White Balance's processing then Colour Calibration's ([Build](tools/white-balance.md#build)); the move ported from darktable's master at a commit 5.8.0 holds and checked against 5.8.0, the rest of the project and the exit test staying on the reference release:
  - [x] 1. The decision, and the page on the reference release: Tint shown as −100·ln(tint), + magenta, a lossless view; Temperature's track painted blue to amber and Tint's green to magenta; Temperature's and Tint's tooltips ending with the photo's As shot value.
  - [x] 2. The camera's presets in Settings' list, under the camera's model, with no Finetune: each writing its untuned coefficients and its id, a finetuned darktable preset reading as Custom. Checked against darktable's panel by hand (W14) still to do.
  - [ ] 3. The move of both tools' processing from darktable's master at 19b8bd7bcd (decisions 3 and 27), its golden cases rendered by darktable's official 5.8.0 package (decision 166):
    - the applied white balance in the image context, read by colorin and highlight reconstruction;
    - `temperature` version 5 with `late_correction`, "as shot to reference" gone;
    - White Balance off a plain skip;
    - `channelmixerrgb` version 4 defaulting to "from the white balance module", with Temperature in 1-mired steps;
  - all built (tasks 9 to 14) and checked against 5.8.0. The paste rule comes with copy and paste.
  - [ ] 4. The page at the move:
    - Light with its list (built) and Auto, no button bar;
    - the Raw multipliers group with Prepare for Colour Calibration (built);
    - the handed-over state in both tools (built);
    - Colour Calibration's two tabs, Adaptation and Mixer (built);
    - the Adaptation tab's order with "Following White Balance" and Adaptation shown disabled;
    - the Picker group (Neutral, Colour or Reference; built) in place of Area colour mapping;
    - the two warnings with Fix and Show Tool (built);
    - White Balance without a colour matrix and on a monochrome raw (built).
- [ ] Auto adjust: a wand per tool and one Toolbar button for all (decision 143; [gui.md](gui.md#auto-adjust)), one pull request each, each reviewed before the next:
  - [x] 1. The decision and the docs.
  - [x] 2. The shared API: `ProcessingDefinition::auto_adjust` in place of `auto`, `ProcessingTool::auto_adjust_ready`, `Command::AutoAdjust` and the header's wand.
  - [x] 3. Exposure's auto adjust: its picker read once over its default area toward Picker target, disabled in Automatic mode and toward Reference with none set.
  - [x] 4. The Toolbar's Auto adjust after Redo in the Complete and Essentials workspaces, its chevron's list, and `auto_adjust.skipped`.
  - [x] 5. White Balance's and Colour Calibration's auto adjust, the two exclusive in the Toolbar's list, White Balance's handing the light back first in the handed-over state.
  - [x] 6. Dynamic Range's auto adjust: AgX's Fit to photo picker read once over its default area, writing White point and Black point scaled by Fit margin, not ready for a method other than AgX.
- [x] Auto adjust's light: grey pixels along the daylight locus (decision 156; [tools/white-balance.md](tools/white-balance.md#auto-adjust)), White Balance's and Colour Calibration's auto adjust one compute over one estimator of Apertrust's own in place of the picks over the default area. One pull request each, each reviewed before the next, the tools' steps merged once the measurement meets its bar:
  - [x] 1. The decision and the docs.
  - [x] 2. The estimator: `temperature`'s readout `chroma_grid` with its CPU reference, `ReadoutValue::Grid`, `apertrust_color::light_estimate`, and their tests.
  - [x] 3. White Balance's auto adjust from it, `light_from_photo`: `apply` with the image context, `auto_adjust_ready` with the readings, a compute's place and hand-back, W17 and W18, its reason in the languages. The readout hosted with White Balance off stays planned: the run turns the tool on before it reads.
  - [x] 4. Colour Calibration's auto adjust from it: the readout of `temperature` declared, one count handed to both tools' readouts, its light through `_check_if_close_to_daylight`, C9 and C10, its reasons in the four languages. The readout hosted with White Balance off stays planned: until then a run with White Balance off writes nothing.
  - [x] 5. The measurement on Cube++: as-shot, grey-world and the estimator's angular errors in both tool pages, the starting values tuned: the estimator meets the bar once its least share is lowered to 0.05 %.
- [x] Switched tools (decision 32):
  - tools darktable leaves off on a new photo start off, turn on with darktable's defaults when a control changes, and turn off again on reset;
  - the Tone Equalizer, Colour Balance, Primaries, Haze Removal, Vignetting, Soften and Grain, each version 2 with its migration.
- [x] A tool's on state at its header's start (decision 115; [gui.md](gui.md#a-tools-on-state)), one pull request each, each reviewed before the next:
  - [x] 1. The engine: a switched tool off with its values kept in the edit and the sidecar (`apertrust:enabled="false"`), `Command::Enable`, `ToolState::switched` and `edited`, the step and its merge.
  - [x] 2. The `Rocker` component and the section header's slot in place of the chevron, in `apertrust-ui`, with its snapshots.
  - [x] 5. The three kinds, before the rest of 3: `ProcessingDefinition::always_on` on Raw Black/White Point, Demosaic, Input and Output Colour Profile; White Balance, Highlight Reconstruction, Orientation, Exposure, Colour Calibration and AgX turned off and on, off skipping their operations, their reset turning them on; `NotSwitched` renamed `AlwaysOn`, `ToolState::always_on` in place of `switched`; the six whole-pipeline cases (`apertrust-golden pipeline --off TOOL`).
  - [x] 3. The app: processing tools' rockers, fixed only for always-on tools, utilities' icons (`UtilityDefinition::icon`), `tool-<tool>-enable` for every tool not always on, the History tab's rocker and the screen readers' words.
  - [x] 4. `apertrust-cli edit --enable` and `--disable`.
- [ ] Undo, redo and the History tab, with the history saved in the sidecar as its log of steps (decisions 47 and 78; [history.md](history.md), [the library's step 9](#the-librarys-steps)).
- [ ] Tools, not modules (decision 4):
  - [x] 4.1 A tool's settings named settings in the code.
  - [x] 4.2 The docs say tool, the tools' pages in `docs/tools/`.
  - [x] 4.3 `apertrust-tools` in `crates/tools`, with its public names and the CLI's help.
  - [x] 4.4 The code's own names, tests and comments.
  - [x] 4.5 The Fluent ids `tool-…`, in `tools.ftl`.
  - [x] 4.6 The words people see and hear, in every language.
  - [x] 4.7 The sidecar's `apertrust:tool` and `apertrust:toolVersion`.
  - [x] 4.8 The agent kit's skills, agents and commands.
- [ ] Per-pixel steps fused into fewer GPU passes, once a spike measures how.
- [ ] A fine-control popup for sliders, as darktable's (decision 42).
- [x] The slider's marker as a setting, Triangle, Circle or Square, Square by default, kept whole at the track's ends (decision 75).

#### Smooth dragging

The window's frame time stays under about 20 ms while a slow render runs, a slider's knob following the pointer. The aim is 60 Hz once the gate shrinks with wgpu 31 (decision 112; [engine.md](engine.md#the-live-frame-in-bounded-submissions)). The bar for a drag's step is 16.7 ms to the frame on the M4 and a discrete GPU, and 33 ms on an integrated GPU such as the Radeon 780M. The 16.7 ms bar there waits for fusion ([engine.md](engine.md#fusion)), after 0.1 (decision 132). Each step one pull request, reviewed before the next:

- [x] 1. The measurement first:
  - under `-d perf`, the window's frame interval, CPU time and the rest of the frame once a second, the engine's wait for the submit gate and each render's submissions;
  - with Mesa's overlay (`acquire_timing`) on Linux and the Metal HUD on macOS, showing the cause during a Colour Equalizer drag on the Radeon 780M. With it, a hand check on the 780M: whether the whole desktop stutters during a long render.
- [ ] 2. The live frame at Fit in bounded submissions:
  - chunks of about 12 ms of GPU time by the passes' last measured times;
  - a pass with no time taken to cost what its size says, a rebuilt pipeline's times taken from the pipelines before it;
  - a pass longer than the bound a chunk of its own;
  - at most two in flight;
  - the copy and the timestamps in the last chunk;
  - the frame bit-identical, a stale render finished.
  - Done: the window's frame time under about 20 ms during a render of 100 ms or more, on the 780M, the M4 and the RTX 5060.
- [x] 3. The zoomed view in bounded submissions:
  - a change's detail chunks first and the fitted frame's in a frame of their own, or the fitted passes' chunks first where the two join, one frame;
  - a round's tiles in chunks too, and an export's renders, a chunk a step in its job (#833).
- [x] 4. Row strips for passes longer than the bound, at 100% and on 61 MP photos.
  - Built: the raw stage's passes, which take row strips, and demosaic's and the downscale's, which take bands, their rows from the header. Each is cut into as few as keep each within the bound, byte for byte the whole pass.
  - Measured on the M4 with a drag of highlight reconstruction's clipping threshold on a 61 MP raw, at Fit and at 100%:
    - the longest submission 13.4 to 14.2 ms at the median of a run's steps, against 25 to 28 ms before;
    - a step's GPU time lower and its time to the frame unchanged.
  - On the Radeon 780M (RADV, Mesa 26.2.4) the longest is 11.8 ms against 25.2 ms before, a step's times unchanged.
  - On the RTX 5060 (NVIDIA 595.112.07) no pass is longer than the bound, so a step cuts none, its longest 11.8 to 11.9 ms either way.
- [ ] 5. The submit gate after wgpu 31, as soon as it and an egui-wgpu on it are released, whichever step the others have reached:
  - a stress test of resizes during renders on the M4, Linux and Windows;
  - then the gate shrunk or gone and chunks of about 4 ms.
- [x] 6. A lower scale while a slow slider drag lasts at Fit (B, decision 132), in three pull requests, all built:
  - first the step's cost from the passes' last times and the scale it gives, in the pipeline alone;
  - then the session: a drag past 16.7 ms a step is rendered at 1/√2 to 1/4 of the fitted scale. The scale is chosen once and held for the gesture, sharp on release, the scopes following the lowered frame and a tool's picker measuring nothing in it.
  - then a trial of the lower scale, frozen or not: dropped one level sharper where its first steady step is not a quarter faster, the verdict kept for the tool's next drags.
  - Measured on the M4, the Colour Equalizer's drag at 2400×1600, at the median to the frame:
    - under `preview --change` (`colorequal.sat_red`), 121 to 188 ms a step before and 22 to 31 ms after, at 1/4, its release 137 to 153 ms;
    - through the session (`colorequal.white_level`), 33 to 39 ms a step, its release 161 to 173 ms.
  - Adaptive resolution while dragging in Settings › Processing (`engine.lower_slow_drags`) turns it off.
  - On the Radeon 780M, at 1/4:
    - 22 to 25 ms a step under `preview --change` and 34 to 35 ms through the session, from 120 to 147 and 125 to 129 ms;
    - the session's lowered step still over the 16.7 ms budget on the GPU, 19 to 20 ms.
  - In the app under `-d perf`:
    - 20 to 21 photo frames a second on the Radeon 780M, 60 to 68 ms input to frame at the median;
    - 27 to 30 on the RTX 5060, 36 ms;
    - each value waiting for the step before it.
  - The bar's remaining gap is #1868.
- [ ] 7. A slow drag freezes a heavy operation's whole-image results (C, decision 176, #2399): after the drag's first frozen step, a drag of a tool before it skips the passes the operation marks frozen, the release exact, in pull requests each reviewed before the next:
  - the operation interface and the planner, `Pass::frozen_in_drag`, `ImageContext::drag_freeze` and the frozen key, built;
  - the executor's frozen step, built;
  - the colour equalizer's frozen layout, built;
  - the session's choice with decision 132's scale, built, with the frozen frame's ΔE2000 against the release's. It freezes only where that keeps the drag sharper than lowering alone. On the Radeon 780M a 61 MP raw's Exposure drag at 2400×1600 freezes and is lowered to 1/2, where alone it lowers to 1/(2√2), and `mire1.cr2` at 1424×1899 freezes at the fitted scale, 19.4 ms a step, a mean ΔE2000 of 0.0009; the RTX 5060 takes both within the budget exact, and the M4 is to be measured again;
  - then each other heavy operation where freezing pays.
- [x] 8. A slow drag's frames blended in the Viewer (decision 177, #2400): each step's frame and the settled one drawn under the step's frame before them, where there is one, which fades out over the time between them, at most 100 ms, in the window alone; a cut for anything else and with reduced motion.
- [ ] Geometry drags at Fit and zoomed:
  - the fitted scale held within 0.8 to 1.1 through the drag, sharp on release, and the first region of the fitted and the detail pipelines padded, so most steps keep it (decision 16, #1135);
  - built, and measured on the Radeon 780M, lavapipe and the M4;
  - on the M4 a held step meets the 16.7 ms frame at Fit, 8.4 to 12.5 ms at the median, but for the cropped drag's last step, rebuilt, 16.9 ms. Zoomed it took 28 to 31 ms, both pipelines rendering in each step;
  - zoomed, a held step now renders the detail first, the fitted frame after it (decision 99, #1850):
    - 26.0 to 26.6 ms to the detail's frame on the Radeon 780M, from 37.1 to 39.3;
    - 7.8 to 8.5 ms on the RTX 5060, from 9.9 to 11.4;
    - 20.5 to 23.0 ms on the M4, from 30.8 to 35.7;
  - held, the detail now renders the visible rectangle without the margin, the release growing it back: 20.0 to 20.8 ms on the 780M, 6.3 to 6.8 ms on the 5060 and 14.8 to 16.1 ms on the M4, which meets the 16.7 ms frame at the median.
- [ ] Later: 120 Hz, with chunks of about 2 ms.

#### Pickers

darktable's colour pickers and its Colour picker, one API (decision 79; [pickers.md](pickers.md#the-plan)), one pull request each, each reviewed before the next that needs it:

- [x] 79.1 The reduction kernel on the frame and the Colour picker's picker through the session, regions mapped through the geometry.
- [x] 79.2 Tool pickers in `apertrust-tools`: `Picker`, a slider's picker and a line of pickers (`End::Picker(id)` since 107.1), `ProcessingTool::pick` and its checks.
- [x] 79.3 Tool pickers in the engine: the reduction at an operation's input and output, the mosaic and denoise, sample-only renders, a pick applied as one change, the moved area's budgets measured.
- [x] 79.4 The design system's on-photo overlay primitives, one language for every mark on the photo, before any mark is drawn.
- [x] 79.5 The picker button and the picker's marks in the design system.
- [x] 79.6 The app: quads and picker rows, the marks over the photo, the viewer bar's words, the pointer, the keys and focus, the live region.
- [x] 79.7 Exposure's picker: its pick and its settings in settings.
- [x] 79.8 White Balance's picker:
  - Light's ◎ and Pick an area… turn it on;
  - its pick makes the area neutral where every mean is above darktable's 0.001 floor and every coefficient inside 0 to 8;
  - once history is read again it reads what the coefficients match, user modified for most picks.
- [x] 79.9 Colour Calibration's picker: the readout row with the CCT and the light's colour, its Picker group live and kept in settings, its closed group's dot, its pick toward the group's target and a reference picker that measures.
- [x] 79.10 Colour Balance's six pickers: the four hues', the area's opposite colour or with Ctrl its own, with its chroma, and the white and contrast grey fulcrums'.
- [x] 79.11 AgX's five pickers: White point and Black point, Fit to photo setting both, Subject exposure and Subject brightness, with Fit margin live as the margin of White point's, Black point's and Fit to photo's.
- [x] 79.12 Curves' Point and Area:
  - each reads the tab shown at its `rgbcurve` instance in its tone;
  - it selects the curve point at the picked tone or adds one there;
  - it marks its reading on the curve, with the Input and Output readout under it.
- [ ] 79.14 Stored samples through the session.
- [ ] 79.15 The scopes restricted to the Colour picker's selection.
- [ ] 79.16 The Colour picker, hidden by default, its place to be decided:
  - the live sample, numbered stored samples, statistics and colour modes, samples on the photo;
  - with it 105.5, a click for a point and a drag for an area, and the live sample's Point or Area choice.
- [x] 79.17 The one-shot pick: `PhotoModeCommand::Once`, a tool's picker on for one reading of a point or an area, applied as one step where it changes the edit and off again, for scripts, the MCP and assistants (decision 104's 104.1).

The gestures on the photo (decision 105; [pickers.md](pickers.md#the-plan)), a commit each:

- [x] 105.1 A press a click while within 6 points, by distance alone, for every picker; a still press on a touch screen never resetting the area.
- [x] 105.2 A picker that takes one kind keeps it on the photo: no Ctrl-click or Space switch, the viewer bar's words without it.
- [x] 105.3 The session refuses a switch, a point or an area of a kind the picker does not take.
- [x] 105.4 A click's area at a fixed size on screen, its size at Fit, at every zoom.
- [ ] 105.5 A picker with both kinds: a click for a point, a drag for an area, no switch, with the Colour picker (79.16).
- [ ] A picker's Done after its words on the viewer bar, the visible Esc, in both modes (decision 94).

#### Cursors

One cursor chosen at a time decides what a press on the photo does (decision 104; [cursors.md](cursors.md#the-plan)), one pull request each:

- [x] 104.1 The one-shot pick, 79.17 above.
- [x] 104.2 The declarations in `apertrust-tools`: `CursorDef`, the groups, `ToolDefinition::cursors` and its checks; White Balance's and Exposure's picker cursors and their words; Colour Calibration's and Colour Balance's four hue pickers' with their picks, a tool's advanced pickers having none.
- [x] 104.3 The well in the design system: one button per group, its face and its chevron's list of cursors and settings, its states, keys and screen readers, in the gallery.
- [x] 104.4 The app: Select, the default, and Pick on the Toolbar between two empty strips, the pointers on the photo, Esc, the held pan on A and K.
- [x] 104.5 The well shows the picker that is on, whichever door turned it on, and Select, or the cursor the person chose, once it turns off, each turn-off announced with its reason; Esc ends a picker wherever the focus is, but a field being typed in or an open list keeps the first Esc; A held pans over a picker; the crosshair over the photo; "Right-click resets the area." in the viewer bar.
- [x] 104.6 The picker cursor as a second door to its tool's picker: choosing it sends `On`, never `Once`; disabled with the reason where the picker cannot turn on; Exposure's reference picker gets its cursor; no picker cursor gestures of its own, no last pick's mark and no Show the last pick.
- [x] 104.7 The label on the picker's area naming its tool, and the pointer's badge, drawn by the overlay, its fallback once 130.3 puts it in the pointer.
- [ ] 104.8 The Colour picker's own group in the well, after Pick, with the Colour picker tool (79.16): its cursor on Shift+K, the second door to its picker, and Start as, Point or Area.

#### Pointers

Every pointer asked for by its meaning, the system's shape first and Apertrust's art where none fits (decision 130; [gui.md](gui.md#pointers)), one pull request each, each reviewed before the next that needs it:

- [x] 130.1 The system pointer read in `apertrust-display`: its size, its arrow's colours and Windows' shadow on each platform, kept up to date at start, on focus and on a change of scale ([#558](https://github.com/apertrust/apertrust/issues/558)).
- [x] 130.2 The pointer API, `apertrust_ui::pointer`, every call site moved to it, clippy refusing egui's cursor methods elsewhere, `interface.system_pointers` and About's version line the arrow, then the panning hands on Windows, the first art ([#557](https://github.com/apertrust/apertrust/issues/557)).
- [x] 130.3 The pickers' pointers, each picker's own icon with its hotspot past the pipette's tip, the open-centred crosshair for an area drawn and the corners' diagonal resize pointers, on Windows and Linux, the overlay's badge the fallback sized from the system pointer.
  - then the Mac's sharp route, an `NSCursor` of `apertrust-display`'s own, unless a 240 fps video sees AppKit's resets ([#560](https://github.com/apertrust/apertrust/issues/560)).
- [ ] 130.4 A scale for custom pointers proposed upstream to egui and winit.

#### Line rows and end items

darktable's packed lines as one line row, and the buttons at a row's end as a closed list of end items (decision 107; [gui.md](gui.md#line-rows-and-end-items)), one pull request each, each reviewed before the next:

- [x] 107.1 `Row::Line` and `end` replace `Row::Pickers`, `Row::Buttons`, `Row::Action` and the slider's quad, with no change of behaviour: every page as it is.
- [x] 107.2 AgX's buttons: a press runs the tool's action; end items with their availability; Copy from before at Reverse all's end (Reset primaries' menu became Colour style, decision 141), unavailable while it is on; Match Exposure, in the tool's ⋯, through Exposure's published effective exposure; the roll-offs' warnings.
- [x] 107.3 `Row::Fields`, two or three compact controls on one line, folding into labelled rows when narrow, with Export's pixels line moved to it; the centimetre and inch lines and the scale stay `Widget::ExportSize`.
- [ ] 107.4 The rest with each tool's port:
  - computes (the tone equalizer's wands, built as Fit zones; demosaic's capture sharpen radius, Rotate and Perspective's Auto);
  - Adjust photo modes (decision 124) and the Geometry group with Freehand rotation, Straighten and the structure cursors;
  - views (the `View` end item built with the tone equalizer's Show zones);
  - a tab strip's end items;
  - the colour kind of setting.

#### The protocol, ready for agents

The foundation of Phase 6's MCP, laid now so every command added from here on is ready for it (decision 108; [session-protocol.md](session-protocol.md#agents)), one pull request each:

- [x] 108.1 The session protocol's types serializable: every command and event to JSON and back unchanged in a test, built through exhaustive matches so a new variant must join it, `Frame`'s GPU buffer the known exception.
- [x] 108.2 `Command::access()`: each command's access for agents, through an exhaustive match, so each new command states where it belongs.
  - The classes are View, Edit the open photo, Photos, Export or Organise.
  - `Access::Person` is for the commands never granted to an agent: the one view, the live picker and the history's moves.
- [x] `apertrust-mcp --headless`, for 0.1 ([#1800](https://github.com/apertrust/apertrust/issues/1800); [crates.md](crates.md#apertrust-mcp)):
  - an MCP server over stdio with a session of its own, holding the folder's lock, at `--access view` or `edit`;
  - six MCP tools: `list_tools`, `open_photo`, `get_state`, `render`, `edit` as one Assistant step with its note and `seen`, and `undo` of its own newest step;
  - rate-limited;
  - in every desktop package.

#### Scopes

- [x] Histogram, waveform, RGB parade and vectorscope, counted on the GPU after each frame, with clipping totals (decision 19).
- [x] Clipping overlays on the photo: the overlays, the Scopes' toggles, Clipping warnings (J) and its Toolbar button, whose list sets each overlay alone.
- [x] An Out of gamut clipping overlay beside highlights and shadows: the colours the output profile cannot hold, in `clip_gamut`, set alone by `clipping-gamut`; Clipping warnings turns all three on or off.
- [x] The viewer bar's Overlays in Before and after's place (decision 133; [gui.md](gui.md#overlays)): its face hiding every overlay and bringing back those it hid, its list Guides with its type and flip, then Clipping warnings with Highlights and Shadows; Clipping warnings out of the Toolbar's default list, still placeable.

#### Folder mode

Folders first, before any library: a folder of raws opens as it is, with nothing to import. These are the library's steps 1 to 9d, [listed below](#the-librarys-steps) (decisions 37, 46 and 50).

- [x] Listing a folder's raws and their edits, cancellable, also from the command line (`apertrust-cli library scan`).
- [x] Safe writes: an edit is replaced whole or not at all, never left half written.
- [x] A reader and writer for XMP, keeping everything other tools wrote, checked against ExifTool and exiv2.
- [x] Open a folder in the app: Folders in the first tab, and the folder's photos in the Browser.
- [x] The Photos tab and its Collections in folder mode:
  - its top line listing the recents, ＋ and ⋯;
  - Folders, the tree of the folder opened, its root fixed and a click choosing the active folder, each subfolder's own listed as it opens (decisions 37 and 73).
- [x] Thumbnails from the camera's embedded pictures in the Browser.
- [x] The browser bar's Sort and Zoom, the Browser resized from its edge in whole rows or columns, and its position at the bottom, left or right.
- [x] The Browser hidden and shown again from the Toolbar's Browser, View › Panels › Browser and Ctrl+Shift+B, the photo taking its room, kept for the next start (decision 37).
- [x] Grid, the Browser covering the Viewer from the Toolbar's Grid, View › Grid and Shift+G, the photo not rendered meanwhile, kept for the next start ([#1331](https://github.com/apertrust/apertrust/issues/1331); [gui.md](gui.md#grid)); the Browser's edge dragged across the Viewer turns it on and back turns it off ([#1334](https://github.com/apertrust/apertrust/issues/1334)).
- [x] The Tools panel hidden and shown again from the Toolbar's Tools and View › Panels › Tools, the photo taking its room, an action that reveals a tool showing it first, kept for the next start ([#1304](https://github.com/apertrust/apertrust/issues/1304); [gui.md](gui.md#hiding-the-tools-panel)).
- [x] The thumbnail alone at its square's bottom centre, or filling it with Shape at Fill square, its rings round the picture and its marks on its corner.
  - under it a caption of the file name, with the reject, rating and colour labels' line drawn once the ratings come;
  - and Show Labels, in the browser bar's options menu and the View menu, which shows or hides the captions.
- [x] The thumbnail cache, kept within a size limit, its size seen and cleared in Settings › Storage and from the command line (decision 76, [cache.md](cache.md)), and the live photo's own rendered thumbnails.
- [ ] Rendered thumbnails for other photos, including refreshing their stale pictures.
- [x] A photo that opens in stages (decision 77, [engine.md](engine.md#opening-a-photo)):
  - at once the best picture in hand, unmarked;
  - within milliseconds its values from the sidecar, read-only, before the raw is decoded on a job worker;
  - then the live frame in one swap, with editing and the scopes. A newer open cancels an older one, one decode at a time, and kernels are kept across photos. Built on the camera's embedded picture, the rendered thumbnail read first once the thumbnail cache has them (step 6). Before the ways in (step 9b).
- [ ] Faster listing on network drives.
- [x] The edit file's next version: the photo's identity, and clocks for editing on several computers.
- [ ] Several photos shown at once, the active one live and the rest still images, once spike W1 has measured it (decision 37).
- [x] One photo from a terminal, writing nothing but its edit and never in the recents, with Collections' Open This Folder; a folder from a terminal in folder mode (decision 46).
- [x] Open With and a double-click from the system, on macOS through its open-documents event and on Windows and Linux through the registrations, which pass the files alone (decision 46).
- [x] Every photo opened, by any route, opening alone (decision 46):
  - Open With, a double-click on a raw or its edit, File › Open…, raws dropped and `apertrust FILE`, never in the recents and with no folder tree, Open This Folder the one way to its folder;
  - several opened together held together, from any folders, Windows' among them (step 9d). There Open With takes one file. Several come through Send To, one start with every file, or through Open where Apertrust is the type's default, one start per file. Each hands off to the instance above, which joins the starts.
- [x] The start window: what was open last reopened at the start, File › Close, and the recent folders with the ways to open one, Libraries joining it in Phase 5 (step 24; [gui.md](gui.md#the-start-window)).
- [x] A camera card opened as a folder view-only, nothing written on it, ahead of Import: its photos open for viewing only, the card named (#674, decision 85; [gui.md](gui.md#a-card-opened-as-a-folder)).

#### The jobs window and the job API

Each job reports everything its row in the jobs window shows, in its own events, and the app's mirror folds them with no code for any kind of job (decision 72; [events.md](events.md#a-jobs-events), [gui.md](gui.md#the-jobs-window)). Six steps, each a pull request reviewed before the next. They start once pull requests 5 (the CI fixes) and 7 (CI in three layers) have merged.

- [x] **1. Base's job events and the throttle** (`crates/base/src/jobs/`): `JobEvent`'s new fields and events, `Progress`, `Destination`, `Failure` and `Offer`, the `Job` builder and `Context`'s setters, the throttle over progress, title, detail and destination, the end's time. The engine's and the app's callers change only as far as they compile, reporting what they do now. Tested by base's tests: the throttle's table for each value, `Ended` with what the body set, a panic as `panicked`.
- [x] **2. The export reports itself** (`crates/engine/src/export_job.rs`): its total, destination and queued detail as it is added; the photo under way and the photos done; its first file; its outcome, first failure and `Retry` offer at its end. `Event::Export` unchanged. Tested by the export job's tests: `an_export_s_events_come_in_order` with every new event, a failure's cause, item and file, no `Retry` after a cancel.
- [x] **3. The session and the protocol carry them** (`crates/engine/src/session.rs`): `Event::Job` with the new events, their facts by job (`Title`, `Detail`, `Destination`), `-d event`'s kinds. Tested by the session's tests: every event's kind, a job's events in order, the observer's map of the jobs shown.
- [x] **4. The app's mirror as a fold** (`crates/app/src/jobs.rs`, `Job` in `crates/ui/src/components/jobs.rs`): each event sets its part of a row; `Mirror::sent`, the export rows and `ExportDetails` go; the window drawn as now from the new rows. Tested by the app's jobs tests as event sequences in and rows out, an export and a folder's reading through the same code, and the gallery's snapshots unchanged.
- [x] **5. The window's new look** (`crates/ui/src/components/jobs.rs`, the app's `jobs::Window`):
  - stacked rows with:
    - the kind's icon, the 8-point accent bar, the ✕ that cancels, the indeterminate bar;
    - Dismiss on a failed row, Clear Finished in the footer;
    - five rows before the list scrolls;
    - the spinner only while a job runs and the warning sign after a failure;
  - the window closing itself about 2 seconds after the jobs it opened for end well, unless one failed or was cancelled or it was touched. Tested by `tests/jobs.rs` and the gallery's snapshots, reviewed as golden images, its names, values and Tab order for screen readers, and a hand check on the Mac.
- [x] **6. Try again through the job's offer** (`session.rs`, `export_job.rs`, `crates/app/src/jobs.rs`): the export hands the session its retry, `Command::RetryJob` runs it and `NotRetryable` refuses it, its `Added` naming `retries`; the app sends `RetryJob` and the new row takes the old one's place. Tested by a session test, an export with a photo that fails tried again, exporting that photo alone, refused a second time, and the app's test from Try again to the new row.

#### Installable builds

- [x] Packages built by one tool, cargo-packager, from one config (decision 68; [packaging.md](packaging.md)):
  - the packages:
    - an app bundle and a disk image for each architecture on macOS, Apple silicon and Intel;
    - an NSIS installer and a portable zip on Windows;
    - an AppImage, a `.deb`, an `.rpm` (cargo-generate-rpm's) and a tarball on Linux, built on Ubuntu 22.04's glibc;
    - each with the CLI and the licences, and the raw file types on every platform;
  - built and checked on the Mac;
  - the Linux packages built in an Ubuntu 22.04 container and installed in containers of Ubuntu, Debian, Fedora and openSUSE;
  - signed ad hoc, not notarised.
- [ ] Nightly builds, Apertrust Nightly, which installs beside Apertrust, each package on its own platform (`nightly-builds.yml`; [packaging.md](packaging.md#nightly-builds)): written, done once a run on main has built and published every package, verifying Windows' and Linux's.
- [ ] A release workflow for version tags, building every package on its own platform (`release.yml`; [packaging.md](packaging.md)): written, done once a run on a tag has drafted a release.
- [ ] A Snap on Linux beside Flatpak (decision 144; [packaging.md](packaging.md)): `apertrust`, whose grade `devel` build is Apertrust Nightly's, strict on `core24`, built by `tools/package.sh --snap` from the tarball.
  - [x] The name `apertrust` registered in the Snap Store.
  - [ ] Nightlies released to `edge` from the nightly builds with a store token limited to it (`nightly-builds.yml`): written, done once a run on main has uploaded a snap.
  - [ ] Releases to `stable` from CI with a store token of their own, and the store listing at the first release.

### Phase 3: core editing complete

Goal: usable for daily editing, and the editor sets the sliders for a goal. Migration: the first pass's remaining tools, completing it. Exit criteria:

- about 15 tools work on real photos:
  - raw black and white points, white balance, highlight reconstruction, demosaic, input colour profile, exposure, colour calibration, sigmoid or AgX as the tone mapper, colour balance RGB, the tone equalizer, denoise, lens correction, crop and output colour profile;
- a command-line test matches a reference photo on real photo pairs;
- the migration is complete.

Gate: is Apertrust replacing another editor in its author's daily use?

#### Matching a reference photo

- [ ] A command-line test that matches a reference photo by fitting ordinary, editable settings through the kernels' derivatives, the phase's first engine work, with the input derivatives and the backward pipe it needs (decisions 1 and 11; [ai.md](ai.md#the-differentiable-pipeline)). Every differentiable kernel already exports its derivatives.

#### The rest of the migration

- [x] Haze Removal, Primaries and Soften (built ahead of this phase).
- [ ] Local contrast and Bloom (their processing is ported).
- [ ] Levels, over two `rgblevels` instances (decision 150), and Curves, over up to three `rgbcurve` instances (decisions 135 and 140), their processing ported, with their pickers (79.12 and 79.13); Curves built, its pickers, readout and histograms built; Levels' tabs, levels, mapping table, graph, histogram, pickers and Fit to photo built, `rgblevels`' decoder of darktable's values planned.
  - [x] For 0.1 (#1754):
    - Works on in Curves and Levels, Captured light, the default, at darktable's place, or Final tones, right after Dynamic Range, `rgbcurve` and `rgblevels` at second slots, working 46.2 and 46.3, with the golden cases `curves-final-tones` and `levels-final-tones` (decision 151);
    - both built.
- [ ] Sigmoid and Filmic as Dynamic Range's methods, one per edit (their processing is ported; decisions 33 and 142):
  - [x] Sigmoid's page of Apertrust's own (decision 146; [tools/sigmoid.md](tools/sigmoid.md)): its controls, AgX's two tabs, Tones and Colours, Output closed, its mapping table, binding and `unbind`, its tracks, its words in the four languages, and darktable's four presets held to darktable's parameters.
  - [x] Switching (decision 142, step 3), Sigmoid joining Dynamic Range: its Method segment, its page shown while chosen, `sigmoid` planned and `agx` left out, its presets' files under its heading, its frame tests and its rendered rows.
  - [x] Sigmoid's read-only strip: its curve shared with the operation's setup in `apertrust-color`, over the photo's light, the operation's `sigmoid_input_histogram` readout.
  - [ ] Filmic.
- [ ] Lens correction (from the corrections the raw carries, then Lensfun's), chromatic aberrations and crop. Lens correction is ported from darktable 5.8.0, ahead of the rest (decision 166; [ports/lens.md](ports/lens.md#slices), [ports/lens-lensfun.md](ports/lens-lensfun.md#slices)).
  - [x] For 0.1 (#2207): the corrections Fujifilm, Sony, DNG, Olympus and Panasonic raws carry, as darktable reads them, and the manual vignette, with the tool's embedded method, Only manual vignette and the Manual vignette correction group ([tools/lens-correction.md](tools/lens-correction.md#built-and-planned)).
  - [x] For 0.1: the Lensfun method, with its database shipped beside the program, the tool's rows for the camera and the lens, and its warning lines ([tools/lens-correction.md](tools/lens-correction.md#built-and-planned)).
  - [ ] For 0.2: the rest of the embedded method.
- [ ] The move of every port to darktable 5.8.0 as the reference release (decisions 3 and 166): the golden references rendered again, each ported module's upstream diff followed (the shared warp interpolator's `floorf` and its −1 bound already followed, with Rotate and perspective's cases on 5.8.0), White Balance's and Colour Calibration's cases from the bridge to the release, the OpcodeList3 GainMap for demosaic and rawprepare, and Lens correction's separate darktable-cli removed.
- [ ] Highlight Reconstruction off by default on a raw with no clipped photosite, darktable 5.8's switch-off as the photo's default with no history step, after 0.1; the move to 5.8 does not wait for it, since the pixels are the same (decision 174; [engine.md](engine.md#clipped-photosites)). One pull request each: the engine's count, `ImageContext::clipped` and the Raw facts cache kind; `ProcessingTool::off_by_default` through the tool layer, the sidecar and `ToolState`; Highlight Reconstruction's answer, its rows and its tooltip.
- [ ] Diffuse or sharpen, and sharpen.
- [ ] Presets and styles, as `.appreset` and `.apstyle` files (decision 106):
  - [ ] phase 1, for 0.1 (#363):
    - [x] the files read and written, `apertrust_library::presets`, and `Folders::presets` and `styles`;
    - [x] tool presets in every processing tool's header: choose, save and update, the header's ↺ resetting and renaming and deleting left to Settings › Presets (planned) ([gui.md](gui.md#a-tools-presets));
    - [x] Export's presets, For sharing and Full size JPEG built in, and `apertrust-cli export --preset NAME` ([gui.md](gui.md#its-header-and-presets));
    - [x] creating a style, from History's ⋯ and Edit › Save Edit as Style… ([gui.md](gui.md#creating-a-style));
    - [x] the Styles tool applying one to the active photo, with the styles applied to it kept in its history and Clear ([gui.md](gui.md#the-styles-tool));
    - [x] the built-in styles, eight of darktable's presets, read-only, in the Styles tool's Built-in Styles after Custom Styles, with Copy to Custom Styles… (#625);
    - [x] styles on every selected photo, as one batch with one Undo, the photos not open changed with no decode or GPU (#373, decision 109; [history.md](history.md#a-batch-on-several-photos));
  - [ ] phase 2 (#364): the styles' hover preview; darktable's built-in presets for each ported tool (built for every tool ported but the Tone Equalizer's mask blending and guided filter ones; Orientation's left out); Copy or Apply Parts…; a tool's Copy Settings and Paste Settings; Favourites, editing and duplicating a style; a preset's and a style's actions, with their ids; styles on export and import; `.appreset` and `.apstyle` files opened from outside; importing darktable's `.dtstyle` and `.dtpreset`; presets applied automatically; `--preset` and `--style` for processing tools on the CLI.
- [x] Copy Edit and Apply Edit, on the active photo and on every selected photo as one batch with one Undo (#372, decisions 106 and 109; [gui.md](gui.md#selection-and-the-active-photo)).
- [ ] Before and after, on the Toolbar (decision 133), and warnings.
- [ ] Colour Calibration's colour checker, darktable's, with its chart data and fit.
- [ ] Show on the photo what a control acts on:
  - one way for every tool with a show button, named "Show" and what it shows (Show zones, Show clipping; decision 134), never saved in the edit. The one way is built: `Command::ShowView` and the `View` end item, with the Tone Equalizer's Show zones;
  - the other tools' with them.
- [ ] "Mask" only for a layer's mask in every tool's words: the Tone Equalizer's Zones (decision 134); Colour Balance's page has it (decision 138).
- [x] Every tool's, control's and option's id the interface's English words in snake_case, so the ids are settled before they become permanent (decision 136).
- [ ] Every tool's values stored as darktable's sliders round them, so the processing gets darktable's parameters bit for bit.
- [ ] Software GPUs: large images' scratch bound in windows (decision 15), lifting the size limits of Local contrast, Bloom, Soften, Colour Equalizer, Filmic and Haze Removal.

#### Importing darktable's edits

darktable's edits imported one edit at a time, as much of each as Apertrust can take (decision 51): each module an edit has on is imported into its tool or left out with its reason, and the rest imports. So the share of each edit that imports grows with each port. Each step is one pull request, in this order.

- [x] 51.1 The decoders' interface, with Exposure's decoder:
  - `Operation::darktable_params` in `apertrust-plugin`, with `DarktableParams` and `DarktableParamsError` in its `darktable` module;
  - `apertrust-op-exposure`'s `src/darktable.rs`, reading every version 5.6.2 can store through darktable's `legacy_params` chain into `ParamValues`;
  - the golden harness's `ports/exposure.rs` reading its cases through that decoder.

  Tested by a fixture of each version, holding the values darktable 5.6.2 migrates it to, and by every golden case's sidecar decoding to the parameters the case renders today.
- [ ] 51.2 The other operations' decoders, one pull request per operation or a few small ones, with the same tests:
  - the raw stage first: `temperature` at 5.6.2's versions and master's 5, and `channelmixerrgb` at 5.6.2's and master's 4, its colourfulness of versions 1 and 2 refused as `NotPorted` (decision 27), both built;
  - `rgbcurve` at its one version, 1, built;
  - then every other ported operation.

  Each `ports/*.rs` of the golden harness then reads its case through its operation's decoder.
- [ ] 51.3 The mapping table and the pattern tool, Grain (the table's types, `ProcessingTool::unbind`, `ProcessingTool::instance_of` and `check::round_trip` built, with Curves' table; Grain's planned), whose binding is a table alone, its decoder landing first among 51.2's: `Mapping`, `Map` (`Same`, `View`, `Choice`), `mapping::bind`, `mapping::unbind` and `Unbound` in `apertrust-tools`' `mapping` module, with `ProcessingDefinition::mapping`. Grain's `bind` and its provided `ProcessingTool::unbind` are both derived from its table. Tested by `check::round_trip`, darktable's values to Apertrust's and back, `bind(unbind(p)) == p`, over each row's range and choices and every decoded fixture; and by Grain's invariants, unchanged.
- [ ] 51.4 Every other tool's table, a few tools a pull request, each `bind` derived from its table but for its hand-written parts (follow writes, values from the photo, a parameter relative to `base`), with each tool's `check::round_trip`. Tested by an ignored test in `apertrust-golden` over every golden sidecar's parameters.
- [ ] 51.5 `docs/tools/darktable-mapping.md`, the import's contract, generated from every tool's table in place of probing its binding (the probing generator and the file built), the test still failing when the file is stale.
- [ ] 51.6 Reading darktable's history: `apertrust_library::darktable::history`, giving a `DarktableHistory` of its entries up to `history_end`. Each entry is a `DarktableEntry` with `operation`, `version`, `params`, `enabled`, `multi_priority`, `multi_name` and `blend` (`Blend`, from `blendop_params`' `mask_mode`), and the history has its `order` (`ModuleOrder`, from `iop_order_version` and `iop_order_list`). `DarktableHistory::end_state` keeps the last entry of each instance. Tested by fixtures: an end before the last entry, a module off, two instances, a mask, a custom order, compressed and plain parameters. An ignored test reads every `.xmp` of darktable's integration tests.
- [ ] 51.7 The gate:
  - `apertrust_engine::darktable_edit::read`, pure, giving an `ImportedEdit`: each tool, on or off, with its controls from its `unbind`;
  - every `LeftOut { operation, reason }`, the reasons `NoTool` (`NotYet`, or `Never` with the tool darktable names instead), `Instance`, `Blend`, `Version`, `NotPorted`, `ToneMapper` and `Unreadable`;
  - and the modules `reordered`;
  - with the table of modules Apertrust never ports. A left-out module's tool set as a history without it would;
  - tested by a table of edits, one per reason, each importing the rest of its edit, and several whole:
    - a module off;
    - a module missing;
    - a module off with no tool;
    - an older order that keeps the modules in use in Apertrust's order;
  - the first unblended instance and the first tone mapper kept, the fewest modules named as reordered;
  - and over darktable's integration tests, reporting how many import whole, how many in part, and why.
- [ ] 51.8 The session's command: `Command::ImportDarktableEdit` in `session/darktable_edit.rs`, `StepSource::Darktable`, and `Photo::darktable_edit` reporting the result as the photo opens: none, `Imported`, `Offered` or `Unreadable`.
  - A photo with a darktable history and no `.apxmp` imports it by itself as it opens, one batch after the default steps, noted "Imported from darktable". Its note carries what was left out or reordered, and Undo takes it back whole.
  - Tested in the session's tests:
    - imported whole and in part as the photo opens;
    - undone;
    - the left-out list kept in the log across a reopen;
    - offered and not imported with an `.apxmp` or while open for viewing only;
    - an unreadable history importing nothing;
    - the ratings and labels copied in as before.
- [ ] 51.9 `apertrust-cli darktable import FILE... [--check]`: writes each photo's `.apxmp` with the imported batch, skipping one that has an `.apxmp`, and lists for each photo the tools imported and every left-out or reordered module with its reason; `--check` writes nothing and lists the same. Tested by the CLI's tests on fixtures, `history` then listing the batch.
- [ ] 51.10 The app:
  - the Viewer's line as a photo opens with something left out, closable, with Details listing each module and its reason, and the standing note on the import's line in the History tab, its tooltip the same list;
  - the wording and the look from the wireframe. Tested through the app's real frame (decision 120).
- [ ] 51.11 The comparison: `apertrust-golden darktable-edits [TEST...]`. Every darktable integration-test edit that imports whole, nothing left out or reordered, is rendered by darktable-cli at the reference release from its own `.xmp`, and by Apertrust from the imported `.apxmp`, within the whole-pipeline tolerance (decision 62). An edit imported in part is not rendered: it is counted, with its reasons. `--corpus` applies each edit imported whole to each of the corpus's 29 raws. Each run reports how many edits import whole, how many in part, and every left-out module's reason.

Later, not one of these steps: the Browser's mark on a photo whose import left something out (decision 51; [gui.md](gui.md#the-photos-tabs-marks)).

#### Tones

For 0.1: Tones, a tool over an operation of Apertrust's own, Highlights, Shadows, Whites and Blacks, off on a new photo (decision 131; [tools/tones.md](tools/tones.md)). One pull request each, each reviewed before the next:

- [x] 131.1 The tuning spike, before any of the build:
  - on about eight reference raws (backlit, a portrait, snow, night, foliage, a sunset, high-key, flat overcast), against the maintainer's reference edits of them, it sets:
    - the guide's grid size;
    - the ramps' shapes, positions and widths within decision 131's bound;
    - the anchors' percentiles;
  - it times the guide on the Apple M4, the Radeon 780M and lavapipe, and the per-pixel pass at the viewport's size. Done, its results in [tools/tones.md](tools/tones.md#version-1s-response), Shadows' range of ±3 EV and its reach past the median kept;
  - the Radeon 780M's and lavapipe's timings are still to measure.
- [x] 131.2 The tone equalizer's EIGF filter moved to `apertrust-color`, a move commit of its own, its golden cases unchanged.
- [x] 131.3 The operation `tones` in `crates/op/tones`: its manifest at working space 44.5 and its row in `crates/operations/order.md`; the grid, EIGF, statistic and main passes; its Rust CPU reference and its GPU tests against it; `tones_backward`, `tones_forward_diff` and the gradient check.
- [x] 131.4 The Tones tool: its definition, binding and page, switched, with its words in British English, American English, Ukrainian and Polish.
- [x] 131.5 Its invariants table, rows L0 to L11, as tests, L5's response from version 1's constants, its values in the test, with the step chart, the edge and the textured patches. Done, every row holding at its proposed tolerance but L11's share of pixels over 2.3, held at 0.1 % over its proposed 0.01 %, to review ([tools/tones.md](tools/tones.md#results)); the tolerances are to settle.
- [x] 131.6 Its place in the workspaces' data files: Essentials' Adjust after Dynamic Range, in the one order both share, Complete hiding it.

Once 0.1 ships, its response is version 1's, pinned; a later retune is a new tool version, and an edit made with version 1 keeps version 1's maths.

Its auto adjust, all four sliders from the photo's range (decision 147; [tools/tones.md](tools/tones.md#auto-adjust)). One pull request each, each reviewed before the next:

- [ ] 147.1 The decision and the docs.
- [ ] 147.2 The tuning spike: on the eight reference raws of 131.1, against the same reference edits, on the operation's CPU reference, it sets:
  - the statistics `apply` reads from the guide's histogram;
  - each slider's function of them and the targets;
  - with each slider's mean error against the edits.
- [ ] 147.3 The readout `guide_histogram` in the operation `tones`: its guide's cells counted by log₂ Y in bins of 1/32 EV, read back by the session as the Tone Equalizer's `mask_histogram` is.
- [x] 147.4 The shared API: `AutoAdjust::Compute` and the session's run of it in `Command::AutoAdjust`, a tool off turned on and measured with the earlier writes, with a test tool's compute.
- [ ] 147.5 Tones' auto adjust: its compute `fit_to_photo`, `Tones::apply` from 147.2's results, the wand's words in the four languages, its place in the Toolbar's list, and L12 and L13.

#### Export

- [x] On the command line: JPEG and PNG with darktable's sRGB profile, at darktable's sizes and resampling, file names from darktable's variables, several files at once.
- [x] Exports run as background jobs beside live editing, with a jobs window for progress and cancel.
- [x] The Export tool's first section, last in the Photos tab, in place of the dialog, on the Mac, Windows and Linux: File on disk, JPEG and PNG, darktable's four size modes, high-quality resampling, ↺ for Default settings, and Export… and Ctrl+E revealing it (decisions 56 and 90; [gui.md](gui.md#as-built)). The overwrite question is asked on the Mac, Windows and Linux. Export Again is built, on Ctrl+Shift+E.
- [ ] The setting rows Import's sheet and the Export tool share (decisions 86 and 90). The warning button, Import's path row, the text field row and a problem drawn in its field's text are built:
  - a slider with no kept marker;
  - the path row label-less for Export;
  - note rows;
  - the field row's number form;
  - size rows;
  - an indented toggle.
- [ ] The rest of the Export tool, a utility last in the Photos tab (decision 90; [gui.md](gui.md#the-export-tool)), its page declared as setting rows in decision 93's step 93.6 ([The window and the shell](#the-window-and-the-shell)):
  - [ ] a spike measuring every export row at the Tools panel's 320 points in British English, Ukrainian, Polish and the pseudo-locale;
  - [x] the groups and the end:
    - Storage options and Format options, always open, and Global options, collapsible and open at first;
    - the path on one line;
    - ↺, the presets button and ⋯;
    - the Summary group (Preset, File name, Size, Profile, Format, Destination), the warnings, Export N photos in each of its states and a failed export's line;
    - names never guessed as exact;
  - [x] its page as setting rows naming the `export.*` keys, bound to `apertrust-export`'s settings, its snapshots unchanged (decision 93's step 93.6);
  - [x] the path's folder button, darktable's "select directory": the system's folder chooser, opening where the path is, the folder chosen put before the path's file part;
  - [x] its presets, For sharing and Full size JPEG built in, then the person's own, in the pull-down every tool's presets share, processing and utility alike, all `.appreset` files (decision 106);
  - [x] the keys: Export Again on Ctrl+Shift+E, Ctrl+Return, Esc, the focus on the button after the reveal, and the wheel on the focused row;
  - [x] the preview's answer shown only for its latest request;
  - [ ] the preview sent only while the tool is in view, with `focus` once it covers the whole selection;
  - [x] Select › Previous Selection on Ctrl+Shift+D;
  - [x] Collections' Import…, opening the Import sheet, with Import's 20a1 (the library's step 20).
- [x] The Import sheet's frame (decision 86; [gui.md](gui.md#sheets)), built with Import's first slice (the library's step 20a1):
  - the sheet bar;
  - the Browser's grid with check boxes as its choosing;
  - a column on the Tools panel's side holding the Import tool, each tool kept to its place;
  - the footer with Help, Close and the primary button with their access keys;
  - its keys and its modality;
  - the Toolbar's actions at rest under it;
  - Day headings, Checked only, Sort, Zoom and Keep open come with 20a2, not drawn until then.
- [ ] Import in a task window of the dialog host (decisions 86 and 113; [gui.md](gui.md#task-windows)), modal and resizable, on the Mac a window of its own as Settings' is, kept in front of the main window, a window framed by the host elsewhere, one pull request each:
  - [x] the engine's `Session::sender()`, a second handle numbering with `Session::send`;
  - [x] the host's hooks for a task: `Dialog::hand`, `Dialog::closing`, `Dialogs::hand`, `Output::Task`, the choosers parented to the open modal window (`AppDialogs::parent`), and a modal dialog asked under the Mac's modeless Settings closing it first;
  - [x] the `Sheet` frame drawn for a window: its heading left to the window's title, no dialog node of its own, no focus taken from behind it;
  - [x] Import moved into its window:
    - `task::Content`, `task::TaskWindow`, `App::open_task`, the size at opening;
    - the library's events handed to it, `Started` taken before the frame's events;
    - the window's title following the heading;
    - the Mac's window full-screen auxiliary, opening in the main window's full-screen Space (`full_screen_auxiliary` in `apertrust-display`);
    - Close Window closing it while it has the focus, and the shell's sheet state removed;
    - its hand checks still to make:
      - on the Mac (the main window full screen and on a second monitor, a click on it, the folder chooser and an alert as sheets on the Import window);
      - Windows, GNOME and KDE on Wayland, and X11;
  - [x] its size kept, `import.window_size`.
- [x] Import inside the main window or in a window of its own, for 0.1 (#802; decision 114; [gui.md](gui.md#import-inside-the-main-window)), after Import's window, one pull request each:
  - [x] Import drawn inside the main window, chosen by `import.window`:
    - `task::presentation`, `task::Inside`, `task::inset` with its margin of 24 points giving way first;
    - `App::open_task` taking the form, the shell's state with the Toolbar at rest and the jobs live;
    - its closing, the library's events, the folder chooser and its job's start;
    - both forms tested, with snapshots inside the main window;
    - its hand checks still to make on the Mac, Windows and Linux, screen readers among them;
  - [x] Open Import on Settings › Import, group Window, after Cards, in each language.
- [x] Alerts on Windows, for Overwrite and the quit question, drawn by the host as Linux's are (decision 41).
- [ ] Several presets in one go, Multi-preset export ([gui.md](gui.md#the-export-tool), step 17).
- [ ] Metadata in exported files, and styles applied on export.

#### Images other than raws

JPEG, TIFF, PNG and the other images of decision 111's tiers, opened and edited as darktable does, GraphicsMagick's long tail left out: raws stay the primary target. One slice per tier, each a decoder or a few, after the first, which builds what they all reuse.

- [ ] **1. JPEG,** for 0.2:
  - the image's kind and colour description in the image context;
  - its samples uploaded and unpacked on the GPU;
  - darktable's v5.0 JPEG order;
  - colorin's input profile from the file, sRGB, Adobe RGB and the embedded ICC profile through moxcms, matrix-shaper and LUT-based;
  - darktable's defaults for a non-raw and each tool's page there, White Balance and Highlight Reconstruction by RGB passes;
  - JPEGs in folders, one photo, the Browser and `library scan`, a JPEG beside a raw of its base name left out until step 17, with their thumbnails, sidecars, EXIF and XMP;
  - the app's open routes and file types;
  - golden checks of the decode, colorin's profiles and the whole pipeline against darktable-cli, on JPEGs exported from the raw corpus and libjpeg-turbo's test images.
- [ ] **2. TIFF and PNG,** for 0.3 or later: their decoders, TIFF's ICC tag and PNG's cICP, the 16-bit and float images darktable marks HDR.
- [ ] **3. WebP, JPEG XL and AVIF,** for 0.3 or later, AVIF through rav1d.
- [ ] **4. OpenEXR, Radiance HDR and PFM,** for 0.3 or later: linear floats, OpenEXR's and Radiance HDR's own matrices as colorin's embedded matrix, PFM, which carries none, linear Rec709.
- [ ] **5. JPEG 2000, binary PNM, QOI, GIF and BMP,** for 0.3 or later.
- [ ] **6. HEIF and HEIC,** for 0.3 or later: first a spike comparing the pure-Rust `heic` crate with libheif on a corpus of phones' photos, which chooses the decoder among decision 111's four options, then the decoder.

#### Culling, metadata and several computers, in folder mode

The library's steps 10 to 20, 15b, 19b, 19c and 19d, [listed below](#the-librarys-steps) (decisions 46, 47, 52, 53 and 101), and metadata through the XMP layer (decision 50).

- [x] Ratings, a reject and colour labels, set from the caption under the photo and its keys and written to the `.apxmp`, so photos can be culled in folder mode before the Library ([gui.md](gui.md#the-caption-under-the-photo)).
- [x] A note of the person's own for each rating and colour label, in Settings › Photos, shown after it in tooltips, menus and to screen readers, never written to a photo ([settings.md](settings.md#the-settings-dialog)).
- [ ] A camera card opened as a folder: its banner, with its Import… (decision 85; [gui.md](gui.md#a-card-opened-as-a-folder)).
- [ ] Keywords, in the Keywords tool; darktable's ratings, labels, keywords and metadata fields read from its XMP files.
- [ ] The Metadata tool (decision 110; [gui.md](gui.md#the-metadata-tool)), darktable's image information and metadata editor in one, in eleven groups after EXIF and IPTC Core, one slice at a time:
  - [x] 1:
    - read-only for one photo, the active one:
      - Basic but the copy's name, Camera, Exposure, Lens and GPS from the session's `Photo` and `apertrust-raw`'s EXIF;
      - the IPTC groups closed and disabled;
      - ＋'s Rows Shown, Ctrl+C, Copy Information and Copy Coordinates;
      - the presets, Essentials, Everything and IPTC for agencies, with ↺ for the default view;
    - needing none of the library's steps;
  - [ ] 2: several photos, read-only: Different, ranges and totals from the session's summary (`Summarise`, `Summary`), the facts read when a summary first needs them and kept by the session (built), and Maker notes for the makers rawler reads;
  - [ ] 3: storage and editing for one photo, with steps 14 and 15: the fields, darktable's fields and the copy's name, failed writes and view-only photos (built: `SetMetadata`, `RenameCopy`, `Metadata`, Undo, the field rows), and the camera's own text in an empty field;
  - [x] 4: editing several photos: typing over Different, the ⌄ list, Clear on N Photos, Clear Metadata Fields…, the view-only warning, batches and jobs;
  - [ ] 5: Export's Notes, left out unless its Metadata group includes them, and the copy's name as `$(VERSION.NAME)`.
- [ ] Filters over the open folder, by rating, label, date, camera, keywords and the rest (decision 73).
- [ ] Culling in the Photo layout with the Browser and the caption's ratings, or in Grid, with no Grid layout; the selected photos side by side, up to 11 and a 12th cell for the rest (decision 37).
- [ ] Rating, Apply edit and Export on every selected photo, with one undo.
- [ ] The Photos workspace for culling (decisions 37 and 96; [gui.md](gui.md#workspaces)).
- [ ] A visual editor for workspaces (decision 96):
  - adding, naming and removing tabs, hiding and showing tools, a new workspace, copied, renamed and deleted in the window's ⋯.
  - Built: the Customise Workspace window, from Workspace ▸'s last item, with:
    - tabs added, named and ordered;
    - tools added, removed, pinned, ordered and shown;
    - a tab's icon chosen;
    - a workspace of one's own made, copied, renamed and deleted, and a workspace imported and exported;
  - to build: a tab's removal.
- [ ] Floating panels inside the window, belonging to no tab, docked by a drop into any tab or back where they left by × or Dock.
  - the ⋯ menu's Float, Dock and Position, Dock All Floating Panels, and their keys and screen readers' actions (decisions 83 and 96; [gui.md](gui.md#moving-pinning-and-floating-sections)).
- [ ] A second Tools panel (decision 121, [#985](https://github.com/apertrust/apertrust/issues/985); [gui.md](gui.md#the-second-tools-panel)): optional, on the side opposite the Tools panel, holding some of the workspace's tabs; Second Tools Panel in View › Panels and the tab bar's menu, the first time with the Photos and History tabs; Move to Other Panel in a tab's menu, its last tab moved back closing it; kept per workspace, Complete and Essentials off; merged in a window too narrow for both and in Touch mode. In steps, each one pull request: the workspace model, the panel drawn with its toggle, Move to Other Panel, the narrow fold. Dragging a tab between the panels later.
- [x] Each workspace's own toolbar (decision 92; [gui.md](gui.md#customising-the-toolbar)):
  - the Toolbar drawn from each workspace's list of items, kept in the workspace's file (decision 96), with:
    - spaces;
    - the menu button fixed at its start on Windows and Linux, no item of the list;
    - the guards for the save state and the jobs, an assistant's with the assistant (Phase 6);
    - actions folding into » as it narrows, and Toolbar Labels;
  - the toolbar menu on a right-click anywhere on it but the caption buttons and the menu button. Their right-click, where the Toolbar is the title bar on Windows and Linux, opens the system's window menu where the platform has one, as its own key does;
  - tools' items from `ToolDefinition::toolbar` (decision 93). The cursors' well a part of the list, `cursors`, between two flexible spaces (decision 104).
- [x] The window's minimum width raised to what the Toolbar never folds (decision 92, #492).
- [x] An action's own list on the Toolbar, Guides' (decision 92, #576; [gui.md](gui.md#an-actions-own-list)): Copy edit and Apply edit right of the cursors' well; darktable's guide types and flip, drawn as darktable draws them, in View › Guides ▸; Guides on the Toolbar, off the viewer bar; its list of types and Flip ▸ behind a chevron, a submenu in ».
- [x] On Linux, the window widened to that minimum after a restore from maximised and at a start at a large interface size (#544).
- [ ] Copy and apply, a cursor of its own on the photo and the Browser's thumbnails, with Copy Parts, its badged pointers, apply, copy and cannot, and `CursorOwner::pointer` (decision 130).
  - and a cursor's key held to borrow it until released, with the dispatcher (decision 104; [cursors.md](cursors.md#keys)).
- [ ] Changes made outside Apertrust noticed; nothing overwritten without reading it first.
- [ ] Virtual copies.
- [ ] Two computers editing the same photo: both versions kept, never one lost.
- [ ] Snapshots, and photo groups (raw and JPEG together).
- [ ] Move to… and Copy to… between any two folders, a checked copy across volumes, verified before the original is removed; rename and delete, with their edits.
- [ ] Include subfolders: a folder's photos with its subfolders', remembered per folder, search and filters following what the Browser shows.
- [ ] A folder's own albums and smart albums, kept in a hidden `.apertrust/` at its top and travelling with it; Save as Smart Album.
- [ ] Import by copy, as darktable's copy and import:
  - a sheet of the card's photos beside the Import tool, those already imported told by the destination;
  - the copies verified, a backup copy, and Eject at the job's end beside what is left on the card, "Nothing new is left" or the photos not copied (decision 85; [gui.md](gui.md#the-import-sheet)).

#### Shortcuts

Decision 98's steps 5 to 9 ([gui.md](gui.md#shortcuts-the-build-in-steps)), after Phase 2's four:

- [ ] 5. The dispatcher:
  - keys at press or at release, double, triple and long presses, clicks and the six moves, the wheel and drags, with a key held;
  - a move or a click with no key held left to the widget under the pointer;
  - a key with a longer shortcut acting at release, and a move or click cancelling its plain action;
  - recording them on the Shortcuts page.
- [ ] 6. Fallbacks, off by default, a person's own added, changed and deleted on the Shortcuts page's fallbacks branch.
  - They are recorded with no key, modifiers alone with or without a click or a move, as darktable records them.
  - Recording goes through step 5's, the one place a keyless trigger is recorded.
  - speed adjustments and slider precision.
- [ ] 7. Visual mapping: Help › Map Shortcuts, a button on the Shortcuts page, and a Toolbar item outside the default list.
- [ ] 8. The files: Export… and Import… by device, Import extras from darktable's sample shortcuts, and a darktable user's `shortcutsrc` imported for the tools ported, the rest listed.
- [ ] 9. darktable's defaults:
  - the default keyboard map audited against darktable's 247 default registrations, each difference moved to darktable's key or listed as a deviation;
  - the tools' default keys as each lands, rotation's Ctrl+R, Ctrl+[ and Ctrl+] on Windows and Linux, where Alt with a letter is the menus', and darktable's Option+R, Option+[ and Option+] on the Mac;
  - the accels window, Help › Shortcuts Overview, with no default key, H staying the peek.

#### The migration complete

- [ ] Every darktable module of the first pass in the app, as its operation and its tool, and matching darktable's render in its golden comparisons; a tool over an operation of Apertrust's own counts neither way (decision 131). From here on, Apertrust's own renders are its baselines.

### The UX pass

Goal: controls people find and predict, the first step on Apertrust's own way: usability work on the interface. It comes right after Phase 3, before layers. Gate: in usability tests, 4 of 5 photographers new to Apertrust get an edit they are happy with within 15 minutes, and 4 of 5 predict what a slider will do before moving it.

- [ ] Usability tests with photographers coming from darktable and from commercial raw editors.
- [ ] Fixes to the interface from what the tests find (decision 1). From then on Apertrust evolves on its own (decision 2).
- [ ] A click on an area picker moving its area, keeping its size, tried against a new area round the click ([pickers.md](pickers.md#open-questions)).
- [x] The Toolbar's customise mode, within the Toolbar (decision 92; [gui.md](gui.md#the-customise-mode)):
  - the rest of the window dimmed, plates, spacing tiles, faces and a wiggle once;
  - Done at its end, a drag along it, Alt+← and Alt+→;
  - the customise menu with Add ▸, one line that scrolls with fold marks, a draft Done writes once;
  - the toolbar menu at rest loses Hide and Reset Toolbar, and Customise Toolbar… is enabled.
- [ ] Import's later parts (decision 85): Adjustments with styles, and Filters' Date taken.
- [ ] Whether an existing folder chosen as Import's destination, which stays for the next import as darktable's does, surprises anyone (decision 85).

### Mobile, after Phase 3

- [ ] Touch mode for tablets ([#859](https://github.com/apertrust/apertrust/issues/859)):
  - the one interface (decisions 94, 114 and 122; [gui.md](gui.md#touch-mode)), with:
    - Touch's sizes, spacing, gestures and tooltips, a long press the secondary press, the slider popup with its keypad;
    - Select mode from the browser bar;
    - every dialog inside the main window and the jobs window a card;
    - Settings › General's Interface (Standard, Touch) and View › Touch Mode;
    - Touch the default on Android, Android's Font size scaling the text.
  - Its steps are set when the phase is planned.
  - Built: Settings › General's Interface and View › Touch Mode, Touch the default on Android, and Import opening inside the main window in Touch mode ([#1063](https://github.com/apertrust/apertrust/issues/1063));
  - the window frame's sizes in Touch mode and the Toolbar's labels and the tabs' names always shown ([#1064](https://github.com/apertrust/apertrust/issues/1064));
  - the Tools panel's sizes in Touch mode ([#1065](https://github.com/apertrust/apertrust/issues/1065));
  - a slider moved by a finger's sideways drag and its kept marker a 44-point target ([#1097](https://github.com/apertrust/apertrust/issues/1097), in part);
  - Settings, About, the log window and the name dialogs inside the main window in Touch mode ([#1100](https://github.com/apertrust/apertrust/issues/1100));
  - Select mode and its batch bar ([#1102](https://github.com/apertrust/apertrust/issues/1102)), rating and labelling from it with no photo open ([#1118](https://github.com/apertrust/apertrust/issues/1118));
  - a long press the secondary press, opening menus and holding tooltips ([#1098](https://github.com/apertrust/apertrust/issues/1098));
  - a list's line under a finger highlighted as it slides and chosen as it lifts ([#1103](https://github.com/apertrust/apertrust/issues/1103));
  - a slider's marker larger ([#1130](https://github.com/apertrust/apertrust/issues/1130));
  - the jobs window a card under the jobs spinner in Touch mode ([#1101](https://github.com/apertrust/apertrust/issues/1101));
  - the photo zoomed by a double-tap and panned by two fingers, and a picker's area reset by a long press, with its words for a finger ([#1099](https://github.com/apertrust/apertrust/issues/1099));
  - the Tools panel as a bottom sheet in portrait ([#1104](https://github.com/apertrust/apertrust/issues/1104));
  - Settings' sizes in Touch mode, and its dialogs' buttons and fields targets ([#1131](https://github.com/apertrust/apertrust/issues/1131));
  - the heights that hold text growing with Android's Font size ([#1069](https://github.com/apertrust/apertrust/issues/1069)).
- [ ] Apertrust on Android tablets, experimental (decision 122; [gui.md](gui.md#on-android), [packaging.md](packaging.md#the-android-package)):
  - the app on arm64 at API level 30 with Vulkan 1.1, the engine on the tablet's own GPU, in six steps, each a pull request. Steps 1 and 2 start as soon as the app's reorganisation by concept (decision 119) lands, ahead of this phase, and steps 3 to 6 in it. Step 1: the app starting on a tablet over GameActivity, a raw opened by path (L);
  - its folders, settings, cache and `ANDROID_ID` as the machine id (M);
  - All files access, the system's folder and file pickers mapped to paths, and the volumes Android reports as Import's sources (M);
  - the lifecycle, the surface made again with the engine kept, and memory freed as the app leaves the screen (M);
  - Touch mode, above (L);
  - APKs signed with the maintainer's key on GitHub's releases and the nightly pre-release, Apertrust Nightly's among them, and opening a photo from another app (M).
  - Phones, and devices with under 8 GB of memory, are refused at start until a phone's layout is designed.
  - Built:
    - step 1, the app starting on a tablet;
    - step 2, its folders and machine id;
    - step 3, All files access, the system's pickers and Import's volumes, untested on a card or a USB drive;
    - step 4, the lifecycle: the surface made again with the engine kept, a gesture under way ended and saved as the app leaves the screen, and the session's new `FreeMemory` sent then and on a low-memory warning;
    - of step 6:
      - the release APK and Apertrust Nightly's, signed with keys given from outside the repository, their `versionCode` the count of commits, their library checked for 16 KB pages and the licences in their assets ([#996](https://github.com/apertrust/apertrust/issues/996));
      - opening a raw from another app, a URI that maps to a path on the tablet's storage opening as a drop, any other refused;
  - Whether Android becomes supported is decided once these steps and decision 15's windows (Phase 3) are built;
  - Google Play once the app is in use.
- [ ] A phone's layout, a separate design over the same session protocol (decisions 1 and 94; [session-protocol.md](session-protocol.md#web-tablets-and-remote-access)).

### Phase 4: layers and masks

Goal: local editing.

- [ ] Spikes first: the layer graph (15 layers, 100 brush strokes and 5 AI parts at 60 MP), masks on the GPU, shapes through the geometry, AI parts through ONNX Runtime (decision 34).
- [ ] Layers as masked instances of tools (decision 34, [layers.md](layers.md)): filled layers and opacity first, a slider scaled in its own unit; darktable's blend modes.
- [ ] Gradients and shapes, then Feather and Edge, range parts, the brush, paths and a mask overlay, combined top to bottom, ported from darktable's master (decision 74).
- [ ] Colour Calibration's adaptation on a masked layer, for mixed light.
- [ ] Retouch layers, heal and clone, darktable's retouch ported from its master (decision 74), then AI erase.
- [ ] The Mask and Retouch cursors on the Toolbar's well, sharing one state with the Layers section's buttons, with their group settings, amounts, `[` and `]` and keys (decision 104; [cursors.md](cursors.md)), and their pointers: the brush's precise centre with the overlay's circles, the pen and the clone's target (decision 130; [gui.md](gui.md#every-pointer)).
- [ ] AI masks for subject, sky, background, people and a clicked object, and a depth part, run locally through ONNX Runtime's WebGPU provider (decision 60), recomputed once per photo when copied.
- [ ] The binary sidecar, `.apdata` (decision 49).
- [ ] Shortcuts on layers (decision 98): a shortcut's instance, darktable's preferred-instance settings mapped onto layers, `<blending>` as the layers' and masks' actions, and visual mapping's instance.

### Phase 5: libraries and the index across folders

Goal: manage hundreds of thousands of photos across folders, drives and computers. That is the saved index per folder tree, and the optional Library, a named collection of folders (decisions 46, 47, 52 to 55 and 101), the library's steps 21 to 33 with 27b ([listed below](#the-librarys-steps)). Folders, their albums and Move to… are Phase 3's, culling Phase 3's in the Photo layout, and the thumbnails come in Phase 2 (decision 37). Exit criteria:

- a query under 50 ms and an open under a second at 100,000 photos (spike L2's targets);
- the index rebuilt from the files alone;
- a folder copied to another computer, on another operating system too, opening with its edits and albums;
- a Library of 500,000 photos over five folders searched;
- a folder kept offline browsed after the cache has passed its limit, with no row lost;
- with step 27b unless it moves to Later, a Library saved in a folder opened on a second computer with its albums, and changed on both, every change kept.

- [ ] A saved index per folder tree, built in the background, the open folder first, that never drops a photo.
- [ ] Libraries: named collections of folders from any drive, kept on this computer, with search, albums and smart albums across them; folders found again when drives move.
- [ ] Keep Available Offline: a folder browsed, rated and tagged while its drive is away.
- [ ] A Library saved in one of its folders, so a second computer opens it with its albums.
- [ ] Keep Edits on This Computer, for folders where nothing may be written.
- [ ] Cloud folders; full-text search.
- [ ] The library on the command line.

### Phase 6: agents and AI

Goal: the signature features.

- [ ] Matching a look: show a photo, and get editable settings that reach it, through the differentiable pipeline, building on Phase 3's matching test.
- [ ] AI denoise and AI erase, run locally (erase removes small distractions; it never generates new content).
- [ ] `apertrust-mcp`, an MCP server of its own that joins the running app's session, so assistants edit the photo you have open through the same sliders and history as you, and check their work (decision 108; [session-protocol.md](session-protocol.md#agents)):
  - [ ] the remote protocol over a local channel only your own account reaches, bound only while assistants are allowed, with client identity and per-client renders, scopes and previews;
  - [ ] each connection approved in Apertrust's window at five levels of access from View, read-only, to Organise, a client remembered at the two lowest connecting with no sheet.
    - remembered clients and Allow assistants to connect in Settings › Assistants;
  - [ ] an agent's edit, or its opening or closing a photo, refused while you drag, retried.
    - each request one Assistant step that never merges, unless Merge an assistant's quick changes is on;
    - the agent undoing only its own newest change;
  - [ ] the Toolbar's assistant connection, with the access granted, Disconnect and Undo the assistant's last change;
  - [ ] MCP tools generated from the library's commands; `get_state` and the `through` guard on the app's session, the tools' MCP tools built with `--headless` (above, The protocol, ready for agents).

### Phase 7: remote, HDR and packaging

Goal: reach and polish.

- [ ] `apertrust-cli serve` and a web client with frame streaming, editing from a browser on a home server, from the same server; its pointers as CSS pointers from the same art (decision 130).
- [ ] HDR display, managed by the system.
- [ ] Signed installers: a notarised macOS app with a Developer ID, a code-signed Windows installer and MSIX, and Flatpak beside the Snap (decision 144).

### Later, with no phase yet

**Map, Print and Slideshow** have no phase yet (decision 37). The map is a layout of the Viewer, shown only when the user asks, after Phase 5. Its tiles, planned with the Map layout, are offline first: a low-zoom Natural Earth basemap (public domain) shipped with the app and regional PMTiles files the user adds (OpenStreetMap-derived, ODbL, attributed). Online tiles, as darktable has them (OpenStreetMap and other sources, cached on disk), stay off until the person turns them on, since tile requests tell a tile server where the photos were taken (principle 3). OpenStreetMap's own servers forbid prefetching for offline use. Their TLS is the platform's own (`native-tls`: Security framework, SChannel, the system's OpenSSL), which decision 5's rule for platform libraries loaded at run time covers, so it needs no exception. Print is a task window of the dialog host, as Import is (decision 113). It starts after Phase 5 as a print-ready file (PDF or TIFF at size, through the printer's profile, which needs a 3D-LUT kernel) on every platform, then the system's print path platform by platform. Slideshow is an action, not a view.


- [ ] A map of where photos were taken, with geotags and GPX tracks.
- [ ] Print, first as a print-ready file through the printer's profile.
- [ ] A slideshow.
- [ ] Tethering and import from a camera; later, if asked, a watched folder.
- [ ] Later, if asked:
  - a self-hosted server with sync (decision 71; [library.md](library.md#a-server)), a container on a NAS that the app optionally connects to, the originals and their sidecars in its folders, the desktop editing local copies and sending back only what changed;
  - editable previews and local copies of raws kept elsewhere;
  - cloud storage folders, behind a spike;
  - a presence note;
  - album entries carried by Move to…;
  - videos listed.
- [ ] More export formats as encoders allow.
- [ ] Scripting, with darktable's action call by Apertrust's ids for the scripts the app runs (decision 98).
- [ ] MIDI controllers and gamepads as input devices for shortcuts, on demand, through midir and gilrs (decision 98).

### The library's steps

Decisions 46, 47, 52 to 55, 71, 76 and 101. Each step delivers one thing and is reviewed before the next starts. Folders come first, in Phases 2 and 3, their albums, Include subfolders and Move to… among them; then Libraries and the index across folders in Phase 5.

**Built, in Phase 2:**

- [x] `apertrust-library` lists one folder (its raws by the decoder's extensions and their `.apxmp` sidecars, with names, sizes and modified times) on a cancellable worker, in chunks; `apertrust-cli library scan DIR` (step 1).
- [x] `apertrust-library`'s `sidecar` module, the `.apxmp` format's text layer, which the engine's typed reading sits on; the committed version-1 sidecar reads with no warning and writes back byte for byte (step 2).
- [x] Safe writes: a hidden temporary, flushed, renamed; Windows' refused renames retried; nothing written when the bytes are the same; leftover temporaries removed as a folder is listed (step 3).
- [x] The open folder's `Index` in memory: the listing plus each sidecar read 16 at a time, which photos have edits, each sidecar's version and hash, which open view-only (step 4).
- [x] The open folder through the session (step 5), on the session's outbox and the app's reducer (decision 59):
  - `apertrust-library`'s `ops`: `LibraryCommand::Open(Source::Folder)` and `Close`; `LibraryEvent`'s `Opened`, `Subfolders`, `Listed` in chunks with each photo's edit state, `Failed` and `Closed`, each naming its command's number and each a notice; the folder's subfolders as the system's file browser sorts them;
  - the reading a cancellable `UserBackground` job of the session's control, as darktable's film import, its progress `Event::Job`, a new open or a close cancelling it, as does `CancelJob` (decision 57);
  - in the app, Folders in the first tab (Open Folder…, the folder's subfolders, the recent folders) and the Browser showing the open folder, each photo's file name standing in until its thumbnail comes.
    - the reducer's arms for the library's events, an earlier open's dropped by its number.
- [x] The XMP layer (decision 50): `apertrust-library`'s `xmp` module, with `sidecar`'s `Document` parsed and written through it (step 7b).
- [x] The camera's embedded pictures as thumbnails (step 6's first part):
  - `apertrust-raw` reads a raw's embedded picture without decoding the mosaic:
    - rawler's thumbnail where it is at least the size asked, else its preview, else the larger;
    - at most the size asked on its longer side;
    - turned upright by the EXIF Orientation;
    - 8-bit RGBA;
  - `LibraryCommand::Thumbnails { photos, size }` asks for the open folder's photos by name. Each is a `SystemForeground` job of the session's control with no progress, deduplicated by the open, photo and size, the newest asked first, as darktable's thumbnail loads (decision 57).
    - each answered by `LibraryEvent::Thumbnail` with its picture or none, naming the folder's open;
    - a new open or a close cancels those not yet sent;
  - in the app:
    - the mirror keeps them by photo and size with the folder and a generation number;
    - the Browser asks for the cells it draws at the cell's size rounded up to one of four;
    - each cell draws its picture fitted in its square from a texture made of the mirror's pixels, dropped with the folder.
  - Each is read from the cache's `thumbnails` kind first, and written there on a miss.
- [x] The disk cache (decision 76; [cache.md](cache.md)):
  - base's `cache`:
    - its kinds;
    - each limited entry one file named by its slot's hash holding its version, written whole and read back with its last use;
    - the walk, the tidy of old temporaries;
    - eviction past the limit to 90% of it and clearing a limited kind;
  - its folder, chosen by `--cache-dir` or darktable's `--cachedir`, `APERTRUST_CACHE_DIR`, the user data folder's or the platform's, and created only by a program that writes it;
  - the settings `cache.limited`, `cache.limit` and `cache.unused_after`, on Settings › Storage as rows;
  - the session owning the cache the app opens: the start's tidy and walk, eviction after a write past the limit and when the limit is lowered, quitting never waiting for them;
  - the camera's embedded pictures kept in it as thumbnails, JPEG at quality 90, keyed by the photo's path, size and a version that changes with the raw and rawler's reading.
- [x] The cache's control through the session and the command line (step 6b's first part, decision 76; [cache.md](cache.md#through-the-session)):
  - `CacheCommand::Sizes`, answered by `Event::Cache`, a fact: at once with the session's own count, then again after a walk that counts other processes' writes; `NoCache` for a session with none;
  - `CacheCommand::Clear { kind }`, a limited kind cleared by a cancellable `UserBackground` job whose row's title, detail and outcome are its own messages in every language, the sizes sent again as it ends.
    - a kept kind, a Clear under way and no cache refused;
  - `apertrust-cli cache info` and `cache clear [KIND...]`, on base's `cache` with no session and no GPU, creating nothing.
- [x] Settings › Storage (step 6b's second part, decision 76; [cache.md](cache.md#settings--storage)):
  - the user data and cache folders, each with how it was chosen and Show in Finder;
  - each limited kind's entries and size with its Clear, disabled until its job ends;
  - the libraries' caches as one line, the kept indexes' with their Remove from step 23;
  - the total against the limit;
  - the sizes asked each time the page is shown and after the limit changes.

**Remaining, in Phase 2:**

- [ ] **Step 5.** (Its later part) A folder tree's calls on its own queue (decisions 53 and 57), with step 10, when a folder is listed again while other calls into it run; `CollectionChanged` with darktable's reason and property, with the first change to a collection.
- [x] **Step 6, live-photo renders.** A thumbnail of the live photo's saved edit, after a one-second settle and when it stops being live, through its viewport pipe with no second decode or pipeline.
  - a 1024 sRGB render and box averages for the three smaller slots, versioned by the sidecar bytes' hash and the render version. The grid's requested sizes update through thumbnail events, and the next open shows the cached render first. Default edits keep the embedded picture;
  - quitting starts no render.
- [ ] **Step 6.** Its remaining parts:
  - rendering the other photos and refreshing their stale thumbnails, with their own decode and memory budget;
  - the hand checks on iCloud Drive and OneDrive that nothing is read for a cloud file not on the disk. Built: the slots keyed by the photo's fingerprint and copy rather than its path;
  - nothing read for a cloud file not on the disk, its thumbnail, fingerprint or capture time.
- [ ] **The cache's cold walk on a hard disk,** apart from step 6, which does not wait for it:
  - a cold walk of 100,000 entries timed on a spinning disk by [cache.md's method](cache.md#timing-the-walk), when one is at hand (decision 76). At most 5 s keeps the walk;
  - over 5 s brings in the per-kind index of entries decision 76 keeps as its next step.
- [ ] **Step 7.** Bulk listing (`getattrlistbulk`, `FindFirstFileExW`, `statx`; in an `apertrust-fs` crate only if it needs FFI that safe crates do not cover), timed against step 1 on the NAS; spike L1 folded in.
- [x] **Step 8.** Sidecar version 2's identity and clocks: the photo's name and fingerprint, its virtual copies (one at first) with ids and clock vectors, the machine id; version 1 still read. Written through the XMP layer. Built in two parts where history needs them (decision 78; [history.md](history.md#step-8-first-in-two-parts)):
  - [x] 8.1, before 9.1: the hybrid logical clock and the machine id (`apertrust_library::clock`);
  - [x] 8.2, before 9.5:
    - the clocks' drift bound, another machine's clock read more than 5 minutes past the wall clock ignored (decision 47);
    - version 2's text layer (`sidecar::Edits`) with the photo's identity and fingerprint, and its virtual copies, each with its id, number, name, clock vector, log and end, each time an XMP Date (ISO 16684-1:2019);
    - version 1 read as a step of each tool, sharing a batch;
    - a fixture with a history that ExifTool and exiv2 read without error.
- [ ] **Step 9.** Undo, redo and the edit's history (decision 78; each part's scope in [history.md](history.md#the-plan)), one pull request each, after switched tools (decision 32, [Editing](#editing)), which history relies on throughout:
  - [x] 9.1:
    - the log in the session's memory:
      - each completed change a step of each tool it touched, several sharing a batch that Undo and Redo move whole;
      - `Reset` one step;
      - `Undo` and `Redo` with the undo records;
      - `Event::History` with its build time and size measured (its JSON over budget at 1,000 steps, so the remote protocol takes the planned fallback, [history.md](history.md#the-history-event));
    - the file still version 1;
  - [x] 9.2: `GoTo` and `Step`, and the app's changes of several commands, the tone equalizer's release and band reset, as one `Step`;
  - [x] 9.3: consecutive changes merged as darktable's undo merges them;
  - [x] 9.4: Edit › Undo and Redo and their keys, naming what they would do;
  - [x] 9.5:
    - history saved in version 2 with its end and clock vector;
    - Undo and Redo back after reopening;
    - a newer file taken in before a write;
    - an edit with an unreadable history open for viewing only with its own caption;
    - `apertrust-cli edit` adding a step of each tool;
    - the crash test and the 1,000-step measurements on the M4's SSD (read in 6 to 16 ms, written in 12 to 22 ms; over SMB still to measure);
  - [x] 9.6:
    - the History tab:
      - its lines, numbers, tags and tooltips;
      - a click going to a step or to Original;
      - Shift-click on a step opening its tool;
      - Reset in its header;
      - a tool this build does not know listed by its stored name;
    - what each line changed, the control with a direction, on a rail with the undone steps marked;
    - a batch one closed group, opened by its chevron or →, a batch's line going to its last step;
    - a heading over each day's steps;
    - the keys of a tree;
    - the header staying at the tab's top as the list scrolls;
  - [x] The default steps:
    - a photo with no history given a default step of each of darktable's default modules, written with the first change;
    - Undo stopping above them;
    - `GoTo` one showing the photo with the first k applied;
    - numbered in the History tab as one closed group, Defaults ([history.md](history.md#original-and-the-default-steps));
  - [x] 9.7: `Hide`, view only, the photo shown without a tool, as if reset, with no step and nothing saved, for H's planned peek; the History tab's rocker, a toggle sending `Enable` (decision 115);
  - [x] 9.8: Compress History, Truncate History, an item of its own (decision 93), and Discard History…, asking first with Don't ask again, in the History section's ⋯ and Edit, their commands in the engine;
  - [x] 9.9: `apertrust-cli edit --note`, and `apertrust-cli history` listing the history in words and moving it: `--undo`, `--redo`, `--go-to`, `--compress`, `--truncate` and `--discard`.
  - [x] 9.10: default steps as ordinary steps, as darktable's:
    - a change with the end among them;
    - Compress and Truncate dropping the steps after the end;
    - Exposure's, Colour Calibration's and the tone mapper's default steps among them, those tools then not applied (decision 78).
- [x] **Step 9b.** The ways in (decisions 37, 46 and 73). Built:
  - Open With and a double-click (macOS's open-documents event, a drop on the Dock icon among them; the installer's and the desktop entry's registrations, [packaging.md](packaging.md#opening-a-raw-from-the-system)). They are looked at off the interface's thread and refused with the alert in the window as a drop is;
  - `apertrust FILE` opening one photo alone, nothing written but its edit, never in the recents, the Browser holding it and Collections' Folders holding Open This Folder;
  - `apertrust FOLDER` opening folder mode, anything that is no raw, edit or folder refused;
  - the tab `photos`;
  - Collections in folder mode:
    - its top line listing the recents with Locate… and Remove from the List, ＋, ⋯ with Show in Finder;
    - Folders as the tree of the folder opened, its root fixed and a click choosing the active folder;
    - each row's Show in Folder and a subfolder's own subfolders listed as it opens (`LibraryCommand::Subfolders`);
  - File › Open… for one or more raws, and Collections' ＋ running it;
  - drag and drop onto the window, a folder as Open Folder…, raws as Open…, anything else refused with an alert, nothing under a modal dialog, the photo and the Browser outlined while something hovers;
  - View › Collections (`show-collections`, L) revealing Collections, as any tool is revealed. Every photo these ways open opens alone, several together (step 9d).
- [x] **Step 9c.** The start window:
  - what was open last reopened at the start (`library.reopen_last`, on by default), the start window with its recents and buttons, File › Close, Open Recent listing the same ([gui.md](gui.md#the-start-window)). Built: the recents' state file, `state.toml`, the one list Open Recent, Collections and the start window read (`crates/app/src/recents.rs`);
  - File › Open Recent with Clear Menu, on the Mac's bar and in the menu button's menu;
  - File › Close;
  - what was open last reopened at the start, its photo active once listed (`library.reopen_last`);
  - the start window, the main window in its start state at the start window's size whenever nothing is open (`crates/app/src/start.rs`):
    - the recents, missing ones offering Locate… and Remove from the List;
    - Open Folder… and Open, New Library… disabled until Phase 5;
    - its keys;
    - closing it hiding the app on the Mac until a click on the Dock icon and quitting elsewhere;
    - Close Window doing what Close does on the Mac's main window.
- [x] **Step 9d.** A photo opens alone (decision 46; [library.md](library.md#one-photo)):
  - Open With, a double-click on a raw or its edit, File › Open…, raws dropped onto the window or the Dock icon and `apertrust FILE...` all opening one photo;
  - with nothing in the recents or `state.toml`'s `[last]` and no folder tree, Collections' Open This Folder the one way into folder mode;
  - several files opened together held together in one photo, from any folders, the Browser showing just them, the first active;
  - each cell's thumbnail read from its own file or the cache by path (`LibraryCommand::PhotoThumbnails`), Open This Folder opening the active photo's folder;
  - the app's command line taken as a drop's, after the window opens, refusals the alert in the window with their reason on stderr, so `apertrust IMG.ARW.apxmp` opens its photo;
  - the registrations passing the files alone (`packaging/linux/org.apertrust.Apertrust.desktop`, `packaging/windows/installer.nsi`, `packaging/nightly-identity.txt`, `crates/app/tests/packaging.rs`), and `--in-folder` accepted and ignored, out of `--help`, until the first release is tagged.

**Phase 3, several computers, virtual copies, metadata, albums, Move to… and Import, in folder mode:**

- [ ] **Step 10.** Outside changes:
  - the open folder listed again on focus and every 30 s on network folders, watchers as hints;
  - a copy only older replaced, the active photo taking the newer edit;
  - every write a read first;
  - until step 12 a diverged sidecar opens view-only.
- [ ] **Step 11.** Virtual copies: New Virtual Copy and New Virtual Copy from Original, in the photo's one sidecar, named and numbered, deleted with a tombstone; darktable's duplicate manager's actions. New Virtual Copy from Original takes a key other than darktable's Ctrl+Shift+D, which is Previous Selection's (decision 90).
- [ ] **Step 12.** Two virtual copies on divergence, named after the computer and time; spike L4's harness. Notices that are not jobs (`Event::Notice`) come with it, results and problems in the bottom lane over the photo, decision 118's step 118.5 ([gui.md](gui.md#notices-and-states)).
- [ ] **Step 13.** Conflict copies found by content, handled by step 12's rule, moved into the user data folder's `conflict-copies/` and removed 30 days later, never in the cache (decision 76).
  - their count and size on Settings › Storage.
- [ ] **Step 14.** Ratings, the reject and colour labels as the photo's current values beside the edit, never history steps, each with the clock of its last change. They combine field by field and are undone with Undo, a batch on several photos with one (decision 110; [library.md](library.md#metadata-beside-the-edit)). They are written as entries of the copy's `apertrust:fields`, each with its clock:
  - the stars in `xmp:Rating`, kept under a reject, the reject in `apertrust:rejected` and the labels in `darktable:colorlabels` as darktable writes them;
  - darktable's `.xmp` read while a photo has no `.apxmp`, and its ratings, labels, keywords and metadata fields copied in at the first write, those step 15 has not yet built kept as their properties (decision 51). Built for the ratings, the reject and the labels, on the active photo and on every selected photo as one batch, darktable's read and copied in;
  - its keywords and metadata fields with step 15.
- [ ] **Step 15.** Keywords and the metadata fields as values beside the edit as step 14's. Each keyword's presence has its clock, combining keyword by keyword. IPTC Core's are under their own properties, Notes Apertrust's own `apertrust:notes`, and the copy's name is editable (decision 110).
  - darktable's keywords and metadata fields, read from its XMP while a photo has no `.apxmp` and copied into it at its first write (decisions 51 and 110). Built for the metadata fields. darktable's keywords are not read yet, so a photo's first `.apxmp` write leaves them in darktable's `.xmp` alone, which is never read for them again);
  - the Keywords tool, its list the folder's keywords with their properties and Recent in the user data folder's `keywords.toml`, and the Metadata tool's storage and editing, its slices 3 and 4 (decisions 73 and 110). Built: the Metadata fields and the copy's name for one photo, and the fields for several as one batch, stored, edited and undone, darktable's read and copied in.
- [ ] **Step 15b.** Filters in folder mode (decision 73):
  - the index's rules and counts over the open folder, the Filters tool;
  - first file name, rating and colour label (their rules showing the person's notes for them), history, date taken and file type, then camera, lens and exposure read with the capture times, then keywords and the metadata fields.
- [ ] **Step 16.** Snapshots saved in the sidecar, each its edit whole, with History's Snapshots section ([history.md](history.md)).
- [ ] **Step 17.** Photo groups: raw and JPEG by base name, a JPEG beside its raw left out of the Browser until then (decision 111), groups made by hand by id in the sidecars, the G toggle.
- [ ] **Step 18.** Renames outside Apertrust: orphan sidecars re-paired by fingerprint; Edits without a photo.
- [ ] **Step 19.** Move to…, Rename, Copy to… and Delete with their sidecars, `.apdata` and attached files, between any two folders (decision 101; [library.md](library.md#move-to-and-copy-to)), each a `UserForeground` job as darktable's:
  - move, copy and rename cancellable, delete to the system's trash with a bar and not cancellable (decision 57);
  - on one volume a move a rename, across volumes the checked copy, a photo moving whole or staying through a cancel, a crash or a write from elsewhere, its procedure settled in the step's spec;
  - its spike, reading past the system's cache on each platform (`F_NOCACHE`, `POSIX_FADV_DONTNEED`, unbuffered reads) and its cost, measured on the M4's SSD and the NAS, the SD card, Linux and Windows to measure ([library.md](library.md#the-checked-copy)).
  - [x] The checked copy, built ahead of the commands (#713): `copy::copy_photo`, a photo's files whole or not at all, never replacing a file, read back past the cache with `Check::ReadBack`, tested by fault injection.
- [ ] **Step 19b.** Include subfolders, from the tree's walk, the index in memory over the tree.
  - off by default and remembered per folder;
  - search and filters following what the Browser shows, "37 more photos in subfolders", the tree's walk's count, with the switch beside it.
- [ ] **Step 19c.** A folder's albums in its `.apertrust/` (decision 101): one file each, nested, combining entry by entry, cycles resolved; nested `.apertrust/` folders shown under their folder's name; the Albums section; Add to Album; the album entries counted on Move to….
- [ ] **Step 19d.** A folder's smart albums, after step 15b's Filters: darktable's collect rules, filters and sorts, and "in album"; the Smart albums section; Filters' Save as Smart Album into the folder's `.apertrust/`.
- [ ] **Step 20.** Import… by copy in folder mode, darktable's copy & import on the Import sheet (decisions 85 and 86; [gui.md](gui.md#the-import-sheet), [library.md](library.md#import-in-folder-mode)), in five slices, 20a1 to 20d:
  - [ ] 20a1, the first, after step 19's checked copy and the card opened view-only (#674), not waiting on steps 10 and 12:
    - the library's side, in `apertrust-library`:
      - `ListSource` (a card's `DCIM` whole, or a folder; raws only);
      - the already-imported check (the destination's and the default folder's trees, size and camera name then the fingerprint; nothing written on the card);
      - the source's embedded thumbnails;
      - the volumes mounted with their free space (`sysinfo`'s disk part);
      - a place's subfolders, `PreviewImport`;
      - the copy job on step 19's checked copy (whole or not at all, never overwriting, in path order, the sidecars and darktable's `.xmp` carried, cancellable, its failures and Try again);
    - the CLI: `apertrust-cli import SOURCE [--folder DIR] [--subfolder PATTERN] [--name NAME] [--dry-run]`;
    - the sheet frame (decision 86), built with it;
    - the Import sheet: Ctrl+I, File › Import…, the Toolbar's Import…, Collections' Import… and the card banner's Import…; the grid with embedded thumbnails, check boxes, the already-imported mark, the new photos checked; Select new, all and none; the footer's Help;
    - the Import tool:
      - Source (the volumes mounted when the sheet opens, and a folder), Destination (Import name, Folder at the folder open, else the default folder, Subfolder's fixed choices), Naming (original names), After import (open the destination);
      - tooltips and warning buttons for the sample path and problems, a problem's field in `error` text with no outline;
      - Return in Import name pressing Import;
      - the later rows drawn disabled;
    - the job: "Importing 120 of 214 photos" with Cancel; at its end, finished, stopped or cancelled, the destination opens where at least one photo landed, and the photo edited closes with its edit saved;
  - [ ] 20a2, the rest of the sheet:
    - the destination filled as photos land and After import's choices, When the import starts the default (after step 10);
    - the notice with Back to …, and a diverged sidecar's edit kept as a second virtual copy (after step 12; until then such a photo is skipped and named);
    - day headings, Checked only, Sort, Zoom and Keep open;
    - the person's own places with ＋, − and ↺ (built), Include subfolders and Select only new photos;
    - Folder's ⌄ with the default folder and Into an existing folder (built but for the folder last imported into);
    - Keep original file name and File name, with the dates-mixed fix;
    - ⋯'s Open Folder Instead;
    - the start window's Import…;
    - the counts of files not imported;
    - Settings › Import's File name pattern and Keep original file name, its Default folder and Subfolder built;
    - the CLI's other flags (`SOURCE...`, `--file-name`, `--original-names`, `--date`, `--all`);
  - [ ] 20b: Metadata, with no initial rating by default; Filters; a raw and its JPEG as one cell, a JPEG left behind imported beside its raw; non-raws listed and copied (after steps 14, 15 and 17); the larger look while W is held; Verify the copies, on by default;
  - [ ] 20c:
    - the Import tool's presets, Original names and By capture date built in, with the presets API every tool shares;
    - Folder's ⌄'s recent base folders and Subfolder's recent patterns (its recent folders built);
    - "imported before" also looked for in the recent base folders and the folders imported into, the counts' tooltip saying where it looked;
    - the card's dot on the Toolbar's and Collections' Import… and When a card is connected:
      - built: a card coming in watched for from the start, its new photos counted, the dot, Import opening with it chosen, and Settings › Import's When a card is connected, Do nothing, Mark Import or Open Import;
      - hand checks still to make with an SD card in a reader and a camera over USB on the Mac, Windows and Linux;
    - the source checked again at the job's end, "Nothing new is left on EOS_DIGITAL", with Eject EOS_DIGITAL there and on the card's source row;
  - [ ] 20d: Backup, a second destination on step 19's checked copy, the same subfolders and names under another folder.

**Phase 5, Libraries and the index across folders:**

- [ ] **Step 21.** Spike L2, widened, on the M4: the index's engine; one tree of 500,000 photos on SMB, built in the background, darktable's XMPs read; five folders totalling 500,000 queried together.
- [ ] **Step 22.** Folder records (decision 53): the user data folder's `folders/`, volume ids from the platform's volume list as a hint, Locate… confirmed by fingerprints, a clone told apart.
- [ ] **Step 23.** The saved index per folder tree (decision 55):
  - the open folder first, rescans that never block nor drop a row, Rebuild Index;
  - the kept indexes on Settings › Storage and in `apertrust-cli cache`, those unopened for `cache.unused_after` (90 days by default, or never) offered for removal, an index whose record is removed becoming limited, locked while open (decision 76).
- [ ] **Step 24.** Libraries: New Library…, Add Folder…, Add to Library…, Remove from Library, Remove Library…, Collections listing each with its folders' trees, those away marked; the recents and the start window holding a Library by its id; a newer format view-only.
- [ ] **Step 25.** Search and filters across a Library's folders.
- [ ] **Step 26.** Albums and smart albums spanning a Library's folders.
- [ ] **Step 27.** Keep Available Offline: one 256 px thumbnail per photo in the cache's kept kind `offline/`, the away mark, pending changes in the folder record written back through decision 52.
- [ ] **Step 27b.** A Library that travels: Save Library in a Folder… and Keep Library on This Computer, the offer on opening its home folder, its folders found, away or located per computer, decision 52 over its files, the last copy for while its home is away. The last Library step, so it moves to Later alone if Phase 5 runs long.
- [ ] **Step 28.** Keep Edits on This Computer, routed to a Library, with `library.keep_edits_here` and its `--conf`; the known limit said on the setting.
- [ ] **Step 29.** Synced folders, after spike L3: the flags on Windows and macOS, materialisation off on macOS, cloud marks, Make Available Offline.
- [ ] **Step 30.** Full-text search.
- [ ] **Step 31.** Ratings, labels and keywords in standard XMP where digiKam and Immich read them.
- [ ] **Step 32.** Silent winners: each machine's last-written copy of each sidecar in the user data folder's `last-written/` (decision 76); iCloud's hidden versions through `NSFileVersion`.
- [ ] **Step 33.** The whole of `LibraryCommand` and `LibraryEvent` in the session protocol, and `apertrust-cli library`'s commands; MCP tools in Phase 6.

**Later:**

- the tool-by-tool merge, as a setting;
- tethering and import from a camera through libgphoto2, an exception to decision 5 decided when they are planned;
- the map, geotags and GPX, with the Photos tab's Location;
- scripting.

**Later, if asked:**

- editable previews and local copies of raws kept elsewhere;
- cloud storage folders, behind a spike;
- the server with sync (decision 71), with changes pushed and merged tool by tool;
- the presence note, written only into an existing `.apertrust/`;
- carrying album entries on Move to…;
- videos listed;
- the watched folder, with tethering.

**Spikes:**

- L1, listing, folded into step 7;
- L2, the index's engine, step 21;
- L3, cloud folders on macOS and Windows, before step 29;
- L4, two versions, the convergence harness built with step 12;
- the checked copy's read-back, with step 19, measured on the M4's SSD and the NAS, and on Linux, Windows and SD cards in three readers, Verify the copies on by default (20b).

### The migrated tools

What the migration brings over from darktable, one module each. "Processing" is the algorithm rewritten for the GPU and matched to darktable's render; "Tool" is the panel you edit with in the app.

| darktable module | Processing | Tool | Phase |
| --- | --- | --- | --- |
| raw black/white point | [x] | [x] | 1, 2 |
| white balance | [x] | [x] | 1, 2 |
| highlight reconstruction | [x] inpaint opposed | [x] | 1, 2 |
| demosaic | [x] RCD, Markesteijn 1-pass | [x] | 1, 2 |
| exposure | [x] | [x] | 1, 2 |
| input colour profile | [x] the camera's matrix, linear Rec709 and Rec2020, gamut clipping (all four profiles), blue mapping | [x] | 1, 2 |
| AgX | [x] | [x] | 1, 2 |
| output colour profile | [x] sRGB, linear Rec709 and Rec2020 | [x] | 1, 2 |
| colour calibration | [x] | [x] | 2 |
| tone equalizer | [x] but the guided filters | [x] | 2 |
| colour balance rgb | [x] | [x] | 2 |
| rgb curve | [x] | [x] Curves | 3 |
| rgb levels | [x] | [ ] Levels, its graph, histogram, pickers and Fit to photo built, its decoder of darktable's values planned | 3 |
| grain | [x] | [x] | 2 |
| vignetting | [x] without dithering | [x] | 2 |
| haze removal | [x] | [x] | 3 |
| rgb primaries | [x] | [x] | 3 |
| soften | [x] | [x] | 3 |
| local contrast | [x] | [ ] | 3 |
| colour equalizer | [x] | [x] | 2 |
| bloom | [x] | [ ] | 3 |
| sigmoid | [x] | [x] a method of Dynamic Range | 3 |
| filmic rgb | [x] | [ ] | 3 |
| lens correction | [ ] the corrections Fujifilm, Sony, DNG, Olympus and Panasonic raws carry, as darktable reads them, and the manual vignette built, with the Lensfun method | [ ] the embedded method, the Lensfun method, Only manual vignette and Manual vignette correction built, the rest of the embedded method planned | 3 |
| chromatic aberrations | [ ] | [ ] | 3 |
| rotate and perspective | [x] | [x] | 2 |
| orientation | [x] | [x] | 2 |
| crop | [x] | [x] | 3 |
| denoise (profiled) | [ ] | [ ] | 2 |
| diffuse or sharpen | [ ] | [ ] | 3 |
| sharpen | [ ] | [ ] | 3 |

Left out on purpose: darktable's deprecated modules, and modules that do another's job (colour zones, monochrome, base curve). A darktable edit imports one edit at a time, each module it has on that is not ported yet left out with its reason ([Importing darktable's edits](#importing-darktables-edits)); darktable's ratings, labels and keywords are read from the start.

### Not planned

From [principles.md](principles.md), What we will not build: reordering the processing, several copies of a tool outside layers, expert and legacy tools; accounts, subscriptions, cloud processing or telemetry; generative image content. Video is not planned yet.
