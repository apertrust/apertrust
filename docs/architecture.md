# Apertrust: Architecture

Apertrust is a free, non-destructive, cross-platform raw photo editor that will also open JPEG, TIFF and other common image files (planned, decision 111). It aims for measured image quality, controls that keep to what they say, and help in reaching the look you want. [principles.md](principles.md) says what that means for photographers (decision 1).

Technically it is:

- **a Rust engine on wgpu,** a GPU-resident, scene-referred fp32 pipeline whose kernels are written in Slang and compiled to WGSL, with derivatives that let it set the sliders;
- **darktable's trusted colour science,** migrated first, module by module, and then evolved on its own (decision 2);
- **tools over operations:** people edit tools, the first pass darktable's modules as darktable has them, with a few tools of Apertrust's own design beside them (decision 131); the engine runs operations, each bound to one owning tool;
- **one session protocol** that every client speaks: the egui desktop app, the command line, MCP agents, and later the web browser and scripts;
- **sidecars as the truth,** an `.apxmp` beside each photo, or in the user data folder for a folder set to Keep Edits on This Computer, folders the unit and Libraries optional, never a database;
- **ONNX Runtime** with its WebGPU execution provider for AI, later, and MCP for assistants, its headless server built first.

This document is the overview: what the parts are and how they fit. Each area's design is in a document of its own, linked below with its open questions ([Where things are](#where-things-are)). Every decision is a numbered file in [decisions/](decisions/README.md), with its options and reasons, and the [current state by area](decisions/README.md#the-current-state-by-area); this document cites them by number.

**Contents**

1. [At a glance](#at-a-glance)
2. [The rules that shape everything](#the-rules-that-shape-everything)
3. [The engine–UI boundary](#the-engineui-boundary)
4. [Programs](#programs)
5. [Crates](#crates)
6. [The areas](#the-areas)
7. [Naming](#naming)
8. [Platforms and language](#platforms-and-language)
9. [Background and prior art](#background-and-prior-art)
10. [Where things are](#where-things-are)
11. [Implementation plan](#implementation-plan)

## At a glance

Every client reaches the engine through one session protocol, at the level of tools. The session, in the engine, turns tool values into operation parameters through each tool's binding, serves the library's commands, and runs long work as jobs (decisions 4, 28, 54 and 57).

```mermaid
flowchart TB
    subgraph clients[" "]
        direction LR
        desktop["<b>Desktop UI</b><br/>egui, native"]
        web["<b>Web UI</b><br/>egui on wasm, later"]
        mcp["<b>apertrust-mcp</b><br/>MCP over stdio, for agents"]
        cli["<b>apertrust-cli</b><br/>export, batch, scripts"]
    end
    protocol["<b>Session protocol</b><br/>commands in, events out<br/>in-process today; IPC, WebSocket or WebTransport later"]
    subgraph session["Session · the engine thread"]
        direction LR
        tools["<b>Tools</b><br/>White balance, Exposure, Dynamic range, …<br/>bound to operation parameters"]
        jobs["<b>Jobs</b><br/>export, a folder's reading, …"]
    end
    subgraph engine["Engine · Rust, no UI dependencies"]
        direction LR
        pipeline["<b>Pipeline</b><br/>operations in a fixed order<br/>Slang → WGSL kernels"]
        ai["<b>AI nodes</b><br/>ONNX Runtime, WebGPU EP, later"]
        raw["<b>Raw and colour</b><br/>rawler, moxcms"]
    end
    library["<b>Library</b><br/>apertrust-library: folders, sidecars, index"]
    files[(".apxmp sidecars<br/>beside the photos")]
    wgpu["<b>wgpu</b><br/>Vulkan · Metal · DX12 · WebGPU"]
    desktop --> protocol
    web --> protocol
    mcp --> protocol
    cli --> protocol
    protocol --> session
    session --> engine
    session --> library
    library --> files
    engine --> wgpu
```

The desktop UI, the web UI, MCP and scripts never touch the engine's internals. They send the same commands, so undo, agents and the remote web mode work the same way (decision 58).

Inside the desktop app, the work is split across threads. The engine thread owns every GPU submission; the UI thread draws the engine's latest frame and sends commands. The window and the engine share one device, so they take turns through one submit gate (decisions 17, 18 and 57); the live frame is cut into submissions of bounded GPU time, so the window's frames run between them while a slow render lasts (decision 112). The app runs one process and one main window per user data folder, a second start on Windows and Linux handing its files to it, on macOS refused, LaunchServices sending opens to the running app (decision 89; the switch test on Windows waits).

```mermaid
flowchart LR
    ui["<b>UI thread</b><br/>egui, the app's mirror of the session"]
    engine["<b>Engine thread</b><br/>the session, the viewport pipe"]
    buffers["Two display buffers"]
    writer["<b>Edit writer</b><br/>saves the .apxmp"]
    workers["<b>Job workers</b><br/>export, a folder's reading"]
    gate{{"Submit gate"}}
    gpu["GPU device"]
    ui -->|"commands"| engine
    engine -->|"events, through one outbox"| ui
    engine -->|"frames"| buffers
    buffers -->|"paint callback"| ui
    engine --> writer
    engine -->|"jobs"| workers
    workers -->|"GPU tasks, stepped after the live frame"| engine
    engine -->|"submissions"| gate
    ui -->|"surface reconfigures"| gate
    gate --> gpu
```

## The rules that shape everything

- **GPU-resident and fp32** (decision 8). The raw is uploaded once and every intermediate stays on the GPU, with no host round trip between operations; kernels are fp32, never rely on NaN checks, and keep differentiable. Memory bandwidth is the budget, so chains of per-pixel operations are to be fused. Details: [engine.md, The GPU](engine.md#the-gpu).
- **No CPU path** (decision 7). Without a hardware GPU the same kernels run on a software one, lavapipe or WARP; what cannot bind there is refused, naming the pass. Details: [engine.md, Software GPUs](engine.md#software-gpus).
- **Rust, and no C or C++** compiled in or shipped unless no Rust option exists (decision 5); ONNX Runtime, ring for downloads (decision 129) and, on Android, GameActivity's glue the exceptions (decision 122), and the platform's own libraries, loaded at run time, outside the rule. Details: [dependencies.md](dependencies.md).
- **darktable as the migration's reference, then Apertrust's own way** (decisions 2 and 3). Each darktable module is ported from the reference release's source, never loaded or linked, and judged by ΔE2000 against darktable-cli; once the whole first pass is in, at the end of Phase 3, Apertrust's own renders are the baselines. Details: [testing.md](testing.md).
- **Tools over operations** (decision 4). A tool is what people work with, a processing tool that edits the photo through operations or a utility that edits nothing of its own (decision 93); an operation is one engine algorithm and never appears in the interface; each operation parameter has at most one owning tool. A tool at its defaults, or off, leaves the render byte for byte as it was. Details: [engine.md, The tool layer](engine.md#the-tool-layer), [tools/README.md](tools/README.md).
- **Sidecars are the truth** (decision 46). Edits, ratings and albums live in files people can see and copy; each folder tree's index is per computer and rebuilt from them. Details: [library.md](library.md).
- **Widgets only emit commands** (decision 58). No client touches engine state; the engine never depends on UI code ([below](#the-engineui-boundary)).
- **Code a person can read** (decision 119). One concept to a module, tests beside what they test, every rule written once, classifying matches exhaustive; a long file, function or struct split along its concepts or carrying its reason. Details: [standards/code.md](../standards/code.md).
- **Data files in `data/`** (decision 45), darktable's verbatim, each embedded at build time by the one crate that parses it, never read from an installed folder. Details: [engine.md, Data files](engine.md#data-files).

## The engine–UI boundary

The session protocol is commands in and events out, at the level of tools (decision 28), independent of transport: in-process today, later IPC, WebSocket or WebTransport, or behind MCP (decision 58). Clients send tool values; the session turns them into operation parameters through the tools' bindings and hands those to the pipeline, so every client, the CLI and MCP included, sees the same tools and none translates tool values itself. Each event is a fact or a notice, numbered against the commands, sent through one outbox and taken in by one reducer per client (decision 59). This keeps undo, MCP and the remote web mode working.

Details: [session-protocol.md](session-protocol.md) (the commands, their numbering and batching, the transports, the remote queue, `Sync` and versioning, the library's commands, and what stays out) and [events.md](events.md) (every event, its order and delivery).

## Programs

Three binaries, built from the same engine crates (decisions 6 and 108):

- **`apertrust`:** the desktop GUI (egui), with the engine in-process. Planned for Phase 6: while the person allows assistants, it serves its session to `apertrust-mcp` over a local channel only the user's own account reaches, so agents edit the open photo live, in the same history.
- **`apertrust-cli`:** headless, with subcommands: `gpu` (the adapters and the one the engine opens), `info` (a raw's metadata), `edit` and `history` (the edit beside a raw and its history), `export` (render edits to files, like `darktable-cli`), `preview` (the viewport pipe, timed), `import`, `library scan`, and `cache info` and `cache clear`; planned, `batch` (apply styles or presets to many images) and `serve` (the server: the engine for web clients, decision 58, and, later, if asked, sync of the desktop app's photos with a NAS, decision 71). It runs without a display, on a software GPU where there is no hardware one (decision 7).
- **`apertrust-mcp`:** the MCP server an agent's MCP client launches, speaking MCP over stdio; built, `--headless`, running a session of its own; planned for Phase 6, joining the running app's session as a remote client of the session protocol. The app never speaks MCP ([session-protocol.md](session-protocol.md#agents)).

The server is a library crate the CLI runs, not a program of its own; `apertrust-mcp` is a library and its binary.

## Crates

**The dependency rule.** The engine depends on `apertrust-plugin`, `apertrust-color`, `apertrust-raw`, `apertrust-tools`, `apertrust-base`, `apertrust-gpu-memory`, whose readings its memory budget comes from (decision 117), `apertrust-export`, whose writers and disk rules its export job uses, and `apertrust-library`, whose commands its session serves and whose `sidecar` module is the `.apxmp` format's text layer (decision 54). It never depends on an operation crate or a client: the binaries hand it `apertrust-operations` and the built-in tools (decision 20). Each crate's allowed dependencies are in the root `Cargo.toml`'s `[workspace.metadata.crate-deps]`, and `tools/check-crate-deps.py` checks every manifest against them, through pre-commit, in CI too. Few crates: new code goes into a module of an existing crate unless it needs `unsafe` FFI, a dependency direction that would otherwise break, or a decided boundary (decision 65; [settings.md, Where it lives](settings.md#where-it-lives)).

| Crate | Owns | From |
| --- | --- | --- |
| `apertrust-engine` | Pipeline, executor, buffers, caches, tiling, the session, history and `.apxmp`'s typed reading; the kernels that belong to no operation | Phase 0 |
| `apertrust-plugin` | The operation interface: manifest, schema, parameter values, passes, image context; no wgpu ([plugins.md](plugins.md)) | Phase 1 |
| `apertrust-op-<id>` | One operation each, in `crates/op/<id>`: Slang source, generated WGSL, `prepare`, manifest, schema, provenance | Phase 1 |
| `apertrust-operations` | The explicit list of built-in operations | Phase 1 |
| `apertrust-color` | Shared colour maths and numerical helpers: Slang for kernels, Rust for setups; the display's transform the app converts with (decision 26) | Phase 1 |
| `apertrust-raw` | Raw decoding with rawler, wrapped in Apertrust's own types; planned, the other images' Rust decoders (decision 111) | Phase 0 |
| `apertrust-base` | The foundations below every crate, with nothing that decodes images, nothing of colour, the GPU or the UI: logging and the banner, the version, folders, settings, the safe write, jobs, darktable's variables (decision 85), the disk cache (decision 76), the downloader (decision 129) and the check for updates (decision 149), each behind a feature ([settings.md](settings.md#where-it-lives)) | Phase 2 |
| `apertrust-export` | What an export writes and where, with no GPU: the export settings, darktable's size computation, the file-on-disk rules, the JPEG and PNG writers (decision 56), darktable's variables re-exported from `apertrust-base` (decision 85) | Phase 2 |
| `apertrust-display` | The window's platform code where wgpu and winit stop: display colour ([gui.md](gui.md#display-colour)), the window frame (decision 39), the Mac's native popup menus (decision 40), dialogs and alerts (decision 41), Windows' named pipe and Linux's peer credentials for the single-instance hand-off (decision 89), the system pointer's size and colours and the Mac's sharp pointers (decision 130), and, planned, the assistants' channel beside the hand-off (decision 108); an FFI crate allowed `unsafe` | Phase 0 |
| `apertrust-gpu-memory` | The GPU's memory as its driver reports it, which wgpu does not: each Vulkan heap's size and this process's budget and usage, and on Metal the device's working set and allocations with the memory available, from which the engine measures its memory budget (decision 117); an FFI crate allowed `unsafe` | Phase 1 |
| `apertrust-tools` | Tool definitions, bindings, transfer functions, their values and the built-in tools, depending on `apertrust-plugin`, `apertrust-color` and `apertrust-base`'s settings part, for the statics of its tools' settings (decisions 28 and 43), and on no egui, wgpu, engine or operation crate | Phase 2 |
| `apertrust-library` | One photo, folders and optional Libraries in four layers (decisions 54 and 101): the `.apxmp` text layer and the XMP layer, the library's TOML files, the model, one `Index`, and the operations; no GPU and no engine dependency; reached through the session protocol, a client calling only its presets and pure helpers directly ([library.md](library.md#four-layers)) | Phase 2 |
| `apertrust-ui` | The design system: tokens and themes, fonts, icons, pointers (decision 130; built, the API, the panning hands on Windows and the picker's precise pointer, the rest with their features), components and their gallery, translation in an egui-free `i18n` module; no engine or tool types ([gui.md](gui.md), decision 36) | Phase 2 |
| `apertrust`, `apertrust-cli` | The desktop app and the headless binary | Phase 0 |
| `apertrust-golden` | The golden-image harness: per-operation cases and the whole-pipeline test | Phase 0 |
| `apertrust-fs` | Planned only if bulk listing needs FFI that `rustix` and the `windows` crate do not cover: bulk listing, cloud placeholders' flags, macOS's materialisation turned off, later `NSFileVersion`; an FFI crate allowed `unsafe` (decisions 53 and 65) | Phase 2, if needed |
| `apertrust-protocol` | The session's commands and events, once a client must compile them without the engine (decision 58) | When needed |
| `apertrust-server` | The server: the engine for remote clients (decision 58) and, later, if asked, sync (decision 71) | Phase 7; sync later, if asked |
| `apertrust-mcp` | Agent access: a library and its binary, MCP over stdio through `rmcp`, running a session of its own with `--headless`, built, or joining the app's session over a local channel (decision 108) | Phase 1 (`--headless`), Phase 6 |

Each crate's state, what is built and what is planned, is in [crates.md](crates.md).

## The areas

### The engine

The engine turns a decoded raw and an edit into pixels on the GPU: viewport frames, their scopes, export files, later masks and gradients. It plans each render backwards from what is shown, runs the raw stage and demosaic at full resolution and the rest at the view's scale, keeps a few cache points so a slider drag reruns only what follows it, tiles exports so they equal untiled ones bit for bit, and runs passes larger than one binding in row strips (decisions 12 to 16). Zoomed past Fit, a detail pipeline renders the visible region at the zoom's scale, never above 1, beside the fitted one the scopes and pickers keep reading (decision 99; a change renders the detail first and the fitted frame after it, within one budget for both; during a drag upstream of a whole-image operation the fitted frame alone, the detail once the drag ends). Its session, on the engine thread, holds the open photo and its edit, saves the `.apxmp` after each completed change, and steps background jobs, export first, one submission at a time after the live frame (decisions 17, 56 and 57). A photo opens in stages: a picture at once; its values, read-only, before the raw is decoded on a job worker; then the live frame, which enables editing (decision 77).

Details: [engine.md](engine.md): [Planning](engine.md#planning), [Pipes](engine.md#pipes), [Caching](engine.md#caching), [Tiling](engine.md#tiling), [Session and threads](engine.md#session-and-threads), [Jobs](engine.md#jobs), [Export jobs](engine.md#export-jobs), [Edits](engine.md#edits).

### The GPU and kernels

wgpu gives one API over Vulkan, Metal, DX12 and WebGPU. Kernels are written in Slang for its modules, generics and automatic differentiation, compiled to WGSL that is committed and validated with naga, and FXC is pinned on Direct3D 12, so no kernel writes a local at a run-time index (decisions 8 to 10). Every differentiable kernel exports its derivative entry points.

Details: [engine.md, The GPU](engine.md#the-gpu), the `slang-kernels` skill.

### Operations and plugins

Every operation, built-in or third-party, is a plugin behind one interface: a manifest with its slot in darktable's order, a versioned parameter schema, Slang kernels and a CPU-side `prepare`, one crate each (decisions 20 to 22). Built-in operations are compiled in; third-party ones are to come as declarative packages with WebAssembly logic, never native shared libraries.

Details: [plugins.md](plugins.md), with the order in [engine.md, Order](engine.md#order) and each operation's slot in [crates/operations/order.md](../crates/operations/order.md).

### Tools

`apertrust-tools` describes each processing tool as static data, darktable's page with its tabs and groups, plain, collapsible and options (decision 100), and binds it to operation parameters with a pure function the session runs (decisions 28 to 33); the utilities are declared there too, History, Scopes, Collections, Styles and Export with one header and one page drawer from their definitions, their own widgets custom rows, Export's stored settings setting rows keyed by `export.*` (decision 93's last step), its presets built with the presets API every tool shares. Presets and styles are files, never a database: one preset of one tool an `.appreset`, one style an `.apstyle`, both XMP holding the `.apxmp`'s tool entries, in the user data folder (decision 106; processing tools' and Export's presets built and styles applied from the Styles tool, Import's presets and styles on export and import planned). Preset rows, lossless views and curves are other views of the same stored values; the tone mappers are one tool, Dynamic range, its Method row choosing the edit's one tone mapper (decisions 33 and 142). Where darktable's GUI writes other parameters with a control or after another module's button, the tool gives those follow writes on its own controls, in the same change: `follow` for its own controls, `after_action` for another tool's action it lists in `follows_actions`, as Crop's margins move with Orientation's turns (decision 27).

Every tool shares one declaration, `ToolDefinition`, embedded in a processing tool's `ProcessingDefinition` and a utility's `UtilityDefinition`, as darktable's processing and utility modules both begin with `dt_action_t` (decision 93). The engine runs `ProcessingTool`; the app runs `UtilityTool` and draws every tool's header, ⋯ and page alike.

Details: [engine.md, The tool layer](engine.md#the-tool-layer), [tools/README.md](tools/README.md) for every tool of the first pass and its invariants.

### The desktop interface

One egui interface for the desktop and, planned, the web browser, the photo drawn by a wgpu paint callback in the same frame (decision 35). A design system crate holds tokens, themes, fonts, icons, components and translation (decision 36). The app is one view: the Tools panel's Photos tab chooses the photos, the Viewer shows the photo, the Browser shows unless the person hides it with the `browser` action (decision 37), each part named by its role (decision 95); one instance and one main window run per user data folder (decision 89). The Tools panel shows a workspace, its tabs and their tools, each workspace a file of its own, `<user data>/workspaces/<id>.toml`, the built-in ones `data/workspaces/complete.toml` and `essentials.toml`, embedded, chosen from View › Workspace (decision 96): the Complete workspace's tabs group the tools by editing stage, Adjust, Detail, Geometry, Effects and Raw between Photos and History, and Essentials shows the tools most edits need, hiding the rest (decision 96), each with its main controls first, the rest behind More (decision 152, built); a person moves, pins and hides sections through their ⋯ items and keys, display order only, kept in the workspace's file (decisions 83 and 96, built), and will drag their headers and float them inside the window (planned). The window's frame, menus, popups and dialogs are native where the platform has them (decisions 39 to 41); Import is a sheet drawn the same everywhere, the Browser's grid of photos checked to go beside one tool, Import, in a task window of the dialog host, a modal window the person resizes, which Print will share (decisions 86 and 113), or, chosen on Settings › Import, inside the main window over the dimmed view below the Toolbar (decision 114), and Export a tool of the Photos tab, built for the selection, else the active photo (decision 90); the viewport's colour is managed by the app, by the system later for HDR. Every action is in one registry, which the buttons, menus, the Toolbar, tooltips and keys read (decisions 36 and 39); planned, darktable's action and shortcut framework ported whole on it, every control of every tool an action with darktable's elements and effects, darktable's shortcuts with presses, clicks, moves and speeds, set on Settings › Shortcuts or by visual mapping, `settings.toml` keeping only what differs from the defaults (decision 98). The interface has two modes, Standard and Touch, the same tabs, tools, rows, actions, selection and commands, Touch changing sizes, spacing and gestures and adapting the layout in three named places, the portrait bottom sheet, Select mode from the browser bar in every tab, and every dialog inside the main window (decision 114); Touch, for tablets, is planned, and interface code keeps it an add-on: no literal sizes, nothing only on hover, right-click, double-click or a modifier, sliders and pickers only through their components (decision 94).

Details: [gui.md](gui.md): [Why egui](gui.md#why-egui), [Display colour](gui.md#display-colour), [The shell](gui.md#the-shell), [Tool panels from definitions](gui.md#tool-panels-from-definitions), [Keyboard and actions](gui.md#keyboard-and-actions), and the [UI wireframe](https://claude.ai/artifact/V4r2xReSqn344AQstUgeiK) for how it looks.

### Settings and folders

Every setting is declared once in `data/settings.schema.toml`, from which each owner's crate generates typed statics; `apertrust-base` holds the store, `--conf` and the user data folder. The engine never opens a folder or a settings file: the binaries read the store and hand it plain options. No build overwrites an edit a newer Apertrust wrote (decision 43). The cache folder, its choice, flag, variable and settings built and the rest planned, holds only what can be rebuilt with nothing lost, each kind's size shown and cleared in Settings › Storage and by `apertrust-cli cache`, thumbnails and later previews kept within one limit, oldest removed first, or unlimited by the person's choice, the indexes of folders with a record and their offline thumbnails kept until the person removes them; what clearing would lose, folder records, pending changes and conflict copies, is in the user data folder (decisions 76 and 101).

Nothing is fetched on its own: a download starts on a person's click or a feature's first use, after the app says what and how big (Welcome's Download and Open what only, decision 155), and every download is a checked file, its URL fixed and its size and SHA-256 known before it starts, pinned by the build for a model and published with the release for the sample photos, through `apertrust-base`'s one downloader on ureq and rustls with ring, built; the sample photos first, Help › Get Sample Photos…, built, the models later, planned (decision 129).

Details: [settings.md](settings.md); the cache, [cache.md](cache.md); the downloader's libraries, [dependencies.md](dependencies.md#downloads-ureq-rustls-with-ring-and-webpki-roots).

### The library and sidecars

The library's design and API are in [library.md](library.md), decisions 46 to 55, 71, 73, 85 and 101. In short:

- **Sidecars are the truth; no database ever is** (decision 46). Folders are the unit, a Library optional (decision 101): a photo opened by any route opens alone, never in the recents; a folder opens as it is, from a folder or the photo's Open This Folder, with Include subfolders, its own albums and smart albums in a hidden `.apertrust/` made with its first album or smart album, or a Library saved there, and Move to… and Copy to… with a checked copy; a Library, from Phase 5, is a named collection of folders kept on this computer, or saved in one of its folders to travel, adding search and albums across them and folders kept while their drives are away. Each feature's data is made where it belongs, when it is first used ([library.md](library.md#what-the-library-is)).
- **Edits** live in `.apxmp` beside the photos, or, for a folder set to Keep Edits on This Computer, in its folder record in the user data folder, with the optional binary `.apdata`; version 2 holds the photo's identity, its virtual copies and its history as a log of steps (decisions 47 to 50; [library.md](library.md#sidecars)).
- **Several computers** compare two copies of a sidecar by clock vectors, keeping a diverged edit as a second virtual copy and combining metadata, with no locks; folders are found again by folder records on each computer, a volume's id a hint and the photos' fingerprints confirming, and photos by folder, path and fingerprint (decisions 52, 53 and 101; [library.md](library.md#finding-photos-and-several-computers)).
- **Import…** in folder mode, planned: darktable's copy & import on the Import sheet (decision 86), the source's photos in the Browser's grid checked to import beside the Import tool, into the folder open in the app by default; photos already imported told by Folder's tree and, where that does not hold it, the default folder's, by size and camera name then fingerprint, with nothing written on the card; a copy that never moves or overwrites, carrying the sidecars (decision 85; [library.md](library.md#import-in-folder-mode), [gui.md](gui.md#the-import-sheet)).
- **A server,** later, if asked: a self-hosted container on a NAS that the app optionally connects to, the originals and sidecars in its folders, the desktop editing local copies and sending back sidecars, merged as several computers' copies are (decision 71; [library.md](library.md#a-server)).
- **The code** is `apertrust-library`, in four layers, a storage interface waiting for a second backend, clients seeing only `LibraryCommand` and `LibraryEvent`, served by the engine's session as jobs (decisions 54 and 57; [library.md](library.md#the-code), [The API](library.md#the-api)); the saved index is one per folder tree per computer, rebuilt from the files (decision 55; [library.md](library.md#the-saved-index)).

The library is built in steps, folder mode first ([roadmap.md, The library's steps](roadmap.md#the-librarys-steps)).

### History and undo

Each virtual copy's history is one log of steps, a step being one tool's change with its source and note, as darktable's history item, a change of several tools a step of each sharing a batch that Undo and Redo move whole and Reset one step, and Undo and Redo take back the session's undo records, as darktable's, or move the log's end. Built (steps 9.1 to 9.7, 9.8 in the engine, and 9.9): the log in the session's memory, saved in the sidecar so Undo survives reopening the photo, `Undo`, `Redo`, `GoTo`, `Reset` as one step, `Step` making several commands one change of a source and note, a control's quick repeats merged into one step as darktable's undo merges them, a new photo's default steps, `Compress`, `Truncate` and `DiscardHistory`, one `History` fact every client of a session draws, the app's Edit › Undo and Redo and History tab with its rocker, and `apertrust-cli edit --note` and `history` working on the sidecar through the same engine functions. Planned: the app's Compress history and Discard History… (decisions 47 and 78).

Details: [history.md](history.md).

### Colour pickers

One active picker per session, a tool's or the Colour picker's, and stored samples beside it. Built: 79.1, the Colour picker's own picker through the session, its region kept through the geometry and measured on the frame; 79.2, each tool's pickers declared in its definition with `ProcessingTool::pick`; 79.3, tool pickers in the engine, measured at their operation in the render or a sample-only render and applied through the tool's `pick`; 79.17, the one-shot pick, `Once`, and `Region::pressed`; the rest planned. The engine reduces the area on the GPU at the tool's operation in the fitted viewport pipe and on the frame, reads back a few numbers without waiting, and the session applies a reading through the tool's own pure `pick` as one change of source Auto, the same for every client. A picker has two doors, its button in the tool and its cursor in the Toolbar's well, which send the same `On` and show one state (decision 104). A one-shot pick, `Once`, reads one region and applies it as one step (79.17, built), for scripts, the MCP and assistants. The marks on the photo use the design system's one overlay language (decision 79). On the photo a press is a click while it stays within 6 points, and the kinds a picker declares decide what a click and a drag make, with no switch on the photo (decision 105, planned).

Details: [pickers.md](pickers.md).

### Photo modes

A photo mode is a way of working on the photo, one on at a time, held by the session as view state (decision 124): **Pick**, a picker; **Adjust**, a tool's controls on the photo, Rotate and perspective's Straighten the first, in place of darktable's focus; **Mask**, a layer's mask drawn (Phase 4). Its owner declares it as data, and one command family, `Command::PhotoMode`, turns any kind on and off, the `PhotoMode` fact saying which is on. What the viewport shows while an Adjust photo mode is on is a view word its declaration names and its operation's manifest lists, given to the viewport's plans alone, so Straighten shows the photo uncropped while an export crops; its gestures and its marks go through the tool's pure functions in the session, and the app draws and dispatches them with no code of the tool's. A photo mode's button and its cursor are two doors to one state; Esc and another cursor end any kind, Esc during an Adjust photo mode's drag giving the drag up first, a picker also as another photo opens or its tool changes, an Adjust one staying on across photos. Built: the commands, `On` and `Off` for an Adjust photo mode with its view and `Gesture`, and the fact with its marks, Straighten's gestures and marks among them, and in the app Straighten turned on and off from its button and its cursor, the well and the buttons following the fact for every kind, an Adjust photo mode's gestures sent and its marks drawn; and in the session an Adjust photo mode that reads (decision 139), the Tone equalizer's Adjust on the photo first, its places, the pointer's and one fixed, kept by the session, its tool's readout measured there on the GPU and sent in the fact, its scroll a gesture the tool turns into writes from that reading, a run of scrolls one history step, and in the app the pointer sent, a click fixing a point, the scroll and ↑ ↓ going to the mode and the marks drawn with the system pointer hidden.

Details: [cursors.md](cursors.md#photo-modes), [session-protocol.md](session-protocol.md#photo-modes).

### Cursors

One cursor is chosen at a time and decides what a press on the photo does: Select, the default, pans a zoomed photo by a drag, darktable's drag-to-pan, and selects and moves marks once there are marks to take (stored samples and masks, planned), a drag that starts on a mark moving it; A held pans with any cursor, over a tool's picker too, a held action and no cursor; a picker cursor is a second door to its tool's picker, darktable's, turning it on with the same `On` as the tool's button and chosen exactly while that picker is on; mask, retouch, annotation and Copy and apply cursors come with their features. They sit in one sunken well on the Toolbar, one button per group, whose list holds the group's cursors and settings; tools keep their own buttons. Every owner declares its cursors the same way, a tool as data in `ToolDefinition::cursors`, the rest through the app's `CursorOwner`; the engine never hears of cursors (decision 104; Phase 2's built: Select and Pick with White balance, Exposure's two, Colour calibration and Colour balance's four hue pickers on the Toolbar's well, a tool's advanced pickers having none, the picker cursors as doors to `On`, the area's label and the pointer's badge; the rest with their features).

Details: [cursors.md](cursors.md).

### Export

An export is a job of the engine's session, beside live editing: darktable's sizes, resample, formats, variables and file-on-disk rules, written by `apertrust-export`, which has no GPU (decision 56). Export is one utility, the last tool of the Photos tab, holding darktable's export module row for row, its sections as groups, and acting on the selection, else the active photo; Export… and Ctrl+E reveal it, and Export Again exports at once, on Ctrl+Shift+E (decision 90). The tool is built with its groups, Summary, warnings, button states, folder button and keys, and exports the selection with its count, its presets built (decision 106); the preview's in-view rule is planned.

Details: [engine.md, Export jobs](engine.md#export-jobs), [gui.md, The Export tool](gui.md#the-export-tool).

### Layers

Planned for Phase 4: a layer is masked tool instances at their normal pipeline positions, in a fixed order, not compositing on top of the finished image, so local edits keep darktable's scene-referred quality (decision 34).

Details: [layers.md](layers.md), with the scene and display domains.

### AI, agents and matching

Models run through ONNX Runtime's WebGPU execution provider, vendor providers as optional packs (decision 60). Agents are to connect, in Phase 6, through `apertrust-mcp`, a thin MCP adapter over the session protocol that joins the app's session while the person allows it, changing the photo only through tools, in the history like a person's edits (decision 108). The pipeline's derivatives are to fit editable tool values to a reference photo, Phase 3's first engine work (decision 11).

Details: [ai.md](ai.md).

### Testing

During the migration, every ported operation is compared with darktable-cli by ΔE2000 with its own tolerance, its references rendered by darktable's official build, never one compiled for the local CPU (decision 103), the whole pipeline is compared on the raw.pixls.us corpus, gradients are checked against finite differences, and every tool's invariants are tests (decisions 61 to 63).

Details: [testing.md](testing.md), the `golden-tests` skill.

### Web, tablets and remote access

The engine always runs natively; browsers are to be remote clients over the network, on a home server or the user's machine (decision 58). An Android tablet runs the engine itself on its own GPU, and the one interface in Touch mode, experimental (decisions 94 and 122). The same server, `apertrust-cli serve`, may later, if asked, sync the desktop app's photos with a NAS (decision 71).

Details: [session-protocol.md, Web, tablets and remote access](session-protocol.md#web-tablets-and-remote-access).

## Naming

**Apertrust** is the app's name (decision 65), written with a capital A where people read it, and `apertrust` in crates, binaries and identifiers. Internal parts are descriptive under one prefix, so agents and contributors understand them without explanation ([Crates](#crates)). User-facing concepts stay plain: Folder, Library, Album, Smart album, Edit, Export, Layers, Styles.

| Part | Name |
| --- | --- |
| Desktop app | Apertrust, binary `apertrust` |
| Command-line tool | `apertrust-cli` |
| Headless server | `apertrust-server`, a library run by `apertrust-cli serve` |
| MCP server | `apertrust-mcp`, a library and its binary, a session of its own with `--headless`, and planned, joining the app's session (decision 108) |
| Web client | Apertrust Web |
| Session protocol | `apertrust-protocol`, a module of the engine until a client must compile it without the engine (decision 58) |
| Edit files | `.apxmp` and `.apdata` sidecars; the `.apxmp` format is `apertrust-library`'s `sidecar` module (decision 54) |
| A folder's own data | a hidden `.apertrust/` at its top, holding its albums and smart albums, and a Library saved there by choice (decision 101) |
| The safe write | `apertrust_base::fs` |

**The library's words** are decisions 46's and 101's ([library.md](library.md#words)):

- The interface says Folder, Library, Album, Smart album, Virtual copy and Snapshot, and Collections for the tool that chooses which folder, album or smart album the Browser shows (decision 95), with Include subfolders, Move to…, Copy to…, Keep Available Offline and Keep Edits on This Computer.
- The code and docs add **folder record**, **home folder**, **folder tree** and **collection**, for any set of photos Collections chooses; the tree's root is the folder opened in Collections.
- Never: project; film roll; catalogue; workspace for a Library; session for a Library ("session" is the engine's); version for a virtual copy.

**The window's words** (decisions 37 and 95): the app is one view; its parts are the Toolbar, Tools (the Tools panel), the Viewer and the Browser, with the viewer bar and the browser bar; the Viewer's Photo and Map are its layouts; Collections, the Photos tab's first tool, chooses what the Browser shows; a workspace is a named, saved set of the Tools panel's tabs.

## Platforms and language

Windows, macOS and Linux are equal first-class desktop platforms; the web browser is an additional target (decision 6). Android tablets are an experimental platform, the app and the engine on the tablet's own GPU (decision 122). The engine and the UI are written in Rust (decision 5).

**Why Rust:**

- **The compiler checks the agents' code.** The pipeline is concurrent everywhere: parallel tiles, preview and full pipes, thumbnails, AI inference. The borrow checker and the `Send` and `Sync` rules reject most memory and data-race mistakes at compile time, and agents fix their own code from the error messages.
- **The libraries exist:** wgpu, egui, `ort`, `rmcp`, rayon, serde, tokio, moxcms, jxl-oxide, zune.
- **One toolchain for every target:** Windows x64 and ARM64, macOS, Linux and wasm32, through Cargo.
- **C libraries still work** through FFI where no Rust option exists, though the project avoids compiling them in or shipping them. The platform's own libraries, which Apertrust never ships and loads at run time, are outside that rule: wgpu and winit reach the GPU and the window system through them.
- **Proven for this kind of app:** LightCraft and RapidRaw are both Rust, built with heavy AI assistance.

**Costs accepted:** a learning curve when reviewing Rust, graph structures held with arenas and indices instead of pointers, no copy-paste from darktable, longer compile times, and `unsafe` at FFI boundaries.

**Languages rejected:** C++, the credible alternative (Dear ImGui, Dawn, ONNX Runtime's C++ API, darktable's code compiling almost unchanged), for vcpkg or Conan on three platforms, undefined behaviour in agents' code and slower iteration, its one real advantage smaller than it looks since the GPU kernels and darktable's glue code are rewritten either way; C, for manual memory in a concurrent GPU pipeline written mostly by agents, no package manager and no good native UI toolkit; Zig, pre-1.0 with a thin ecosystem and agents less fluent in it, despite excellent C interop; Swift, too weak for GPU and UI work on Windows and Linux; Go and C#, garbage-collected, with weak GPU ecosystems for this work.

`tools/package.sh` builds every package (decision 68; [packaging.md](packaging.md)): cargo-packager the app bundle, the disk images, the installer, the AppImage and the `.deb` from `packaging/Packager.toml`, cargo-generate-rpm the `.rpm` from `packaging/linux/rpm.toml`, and the script itself the portable zip and the tarball:

| Platform | Packaging | Notes |
| --- | --- | --- |
| Windows | An NSIS installer for the person installing, and a portable zip; code signing planned, MSIX later | Windows on ARM nearly free: wgpu's DX12 works, and the QNN execution provider covers the NPU |
| macOS | An app bundle and a disk image for each architecture, Apple silicon and Intel, signed ad hoc; a Developer ID and notarisation planned | Core ML bundled at no cost |
| Android, experimental | An APK on GitHub's releases and the nightly pre-release, signed with the maintainer's key, from a Gradle project in `packaging/android/` with cargo-ndk, outside cargo-packager (decision 122) | arm64 at API level 30 with Vulkan 1.1, tablets alone; GameActivity's glue compiled in, an exception to decision 5 |
| Linux | An AppImage, a `.deb`, an `.rpm`, a tarball and a Snap (strict, base `core24`, decision 144), built on Ubuntu 22.04's glibc; Flatpak planned | Execution providers load at run time instead of being bundled; the platform's libraries (the Vulkan loader, libwayland, libxkbcommon, the X11 libraries, libdbus) never bundled, the Flatpak taking them from its runtime, the Snap from its content snaps, the AppImage from the system, and the `.deb` and the `.rpm` depending on the system's (decision 5) |

The main libraries, rawler for raws, lensfun's data and models, moxcms for colour and Apertrust's own XMP layer, and why each, are in [dependencies.md](dependencies.md#the-main-libraries).

## Background and prior art

Apertrust builds a raw editor on darktable's trusted colour science, with a disciplined engineering workflow and heavy AI assistance, not vibe coding.

**What shapes the design:**

- Windows, macOS and Linux, all first-class.
- The engine separate from the UI, with a web UI and MCP possible from the start.
- GPU processing from day one, on a wide-gamut, scene-referred canvas.
- No Qt, and themes in the UI.
- A multi-vendor GPU homelab for validation: an RTX 5060, a Radeon RX 9060, a Radeon 780M and an Apple M4.
- Existing work on darktable's AI modules and ONNX Runtime execution providers (CUDA, ROCm, OpenVINO), which carries over. ONNX Runtime has the best capabilities but is hard to install on Linux.
- Leading commercial editors and many new apps ship almost the same desktop and web interface.

**Reference projects and prior art,** from a survey of open-source raw editors and what photographers ask for, as of October 2026:

- **LightCraft:** an open-source, clean-room reimplementation of a commercial raw editor in Rust, built by four to six AI agents in parallel. Its roadmap of 24 October 2026 rates feature breadth at about 80% but colour and render fidelity at 35%: agents produce features fast, and colour fidelity is slow.
- **RapidRaw:** a raw editor written from scratch, evidently with heavy AI assistance.
- **vkdt**, Johannes Hanika's GPU-first node-graph engine with darktable heritage, is the closest prior art. Study its graph, memory and kernel design; check its licence before reusing code.
- **darktable's [RFC #22732](https://github.com/darktable-org/darktable/issues/22732):** replacing OpenCL with Slang kernels and native Metal and Vulkan. It reports native Metal running about 40% slower than OpenCL on an M1 Max because of redundant memory copies, and documents the duplicate-kernel and unified-memory problems this design avoids.

## Where things are

| Document | What it holds | Open questions |
| --- | --- | --- |
| [principles.md](principles.md) | What Apertrust is and how it should feel to use | — |
| [roadmap.md](roadmap.md) | The plan: the phases with their exit criteria, effort and gates, what is built and what remains, the library's steps | — |
| [decisions/](decisions/README.md) | Every architecture decision, one file each, and the current state by area | — |
| [engine.md](engine.md) | The GPU and kernels, the pipeline (planning, regions, geometry, pipes, caching, tiling), the session and threads, jobs, export jobs, edits, the tool layer, data files, software GPUs | [Yes](engine.md#open-questions) |
| [plugins.md](plugins.md) | The operation interface, operation crates, manifests and schemas, passes, slots, the image context, loading third-party plugins | — |
| [session-protocol.md](session-protocol.md) | The commands every client sends, their numbers and batches, transports, remote clients, the web and tablets | [Yes](session-protocol.md#open-questions) |
| [events.md](events.md) | Every event the session sends, their order and delivery, and the app's one reducer | — |
| [gui.md](gui.md) | The desktop app's interface: why egui, display colour, the design system, translation, the window, menus, popups, dialogs, the shell, tool panels, keys, settings, accessibility, tests | [Yes](gui.md#open-questions) |
| [settings.md](settings.md) | The settings schema, the store, `--conf`, the user data folders, edits in another folder | — |
| [library.md](library.md) | One photo, folders and optional Libraries, where each feature's data lives, sidecars, the XMP layer, finding folders and photos, several computers, the library's API | [Yes](library.md#open-questions) |
| [cursors.md](cursors.md) | Cursors: the well on the Toolbar, the groups and their settings, the keys, the pointer on the photo, the API every owner uses | [Yes](cursors.md#open-questions) |
| [layers.md](layers.md) | Layers and masks, and the scene and display domains | — |
| [ai.md](ai.md) | AI inference, models, agents and MCP, the differentiable pipeline | — |
| [testing.md](testing.md) | The golden-image harness, the migration's baselines, departures from darktable | [Yes](testing.md#open-questions) |
| [dependencies.md](dependencies.md) | How a dependency is chosen and tracked, the main libraries, the licence | — |
| [packaging.md](packaging.md) | The packages on each platform, what they hold, how to build one, the unsigned state and signing to come | — |
| [crates.md](crates.md) | Each crate's role, and its state, built and planned | — |
| [tools/](tools/README.md) | Every tool of the first pass, its rules, and each tool's page with its invariants | — |
| `docs/ports/` | One spec per darktable port, from darktable's source, with its deliberate differences | — |

The rules for working on the code are not here: [standards/](../standards/README.md) holds them in full, and AGENTS.md in short (decision 158).

## Implementation plan

Thin vertical slices, each ending in something usable and testable, with early go/no-go gates so the project can stop cheaply if the core bet fails. The phases with their exit criteria, effort and gates, what is built and what remains, and the library's steps are in [roadmap.md](roadmap.md), the one place for the plan.
