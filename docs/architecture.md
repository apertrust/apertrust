# Apertrust: Architecture

## In short

Apertrust is a free, non-destructive, cross-platform raw photo editor that will also open JPEG, TIFF and other common image files (planned, decision 111). It aims for measured image quality, controls that keep to what they say, and help in reaching the look you want. [principles.md](principles.md) says what that means for photographers ([decision 1](decisions/0001-what-apertrust-is-the-principles.md)). This document is the overview: what the parts are and how they fit. Each area's design is in a document of its own, linked below with its open questions ([Where things are](#where-things-are)). Every decision is a numbered file in [decisions/](decisions/README.md), with its options and reasons, and the [current state by area](decisions/README.md#the-current-state-by-area). This document cites decisions by number.

### How it is built

- **A Rust engine on wgpu,** a GPU-resident, scene-referred fp32 pipeline. Its kernels are written in Slang and compiled to WGSL, with derivatives that let it set the sliders.
- **darktable's trusted colour science,** migrated first, module by module, and then evolved on its own ([decision 2](decisions/0002-rewrite-darktable-first-then-apertrusts-own-way.md)).
- **Tools over operations:** people edit tools; the engine runs operations, each bound to one owning tool ([decision 4](decisions/0004-tools-for-people-operations-for-algorithms.md)). The first pass has darktable's modules as darktable has them, with a few tools of Apertrust's own design beside them ([decision 131](decisions/0131-tones-a-tool-of-apertrusts-own.md)).
- **One session protocol** that every client speaks: the egui desktop app, the command line, MCP agents, and later the web browser and scripts.
- **Sidecars as the truth:** an `.apxmp` beside each photo, never a database. A folder set to Keep Edits on This Computer keeps it in the user data folder instead. Folders are the unit and Libraries are optional.
- **ONNX Runtime** with its WebGPU execution provider for AI, later, and MCP for assistants, its headless server built first.

### The layers and the crates

Few crates: new code goes into a module of an existing crate unless it needs `unsafe` FFI, a dependency direction that would otherwise break, or a decided boundary ([decision 65](decisions/0065-names-and-crates.md)). Each crate's allowed dependencies are in the root `Cargo.toml`'s `[workspace.metadata.crate-deps]`, checked by `tools/check-crate-deps.py`. Each crate's state is in [crates.md](crates.md). The full table is under [Crates](#crates).

| Layer | Crates | What it holds |
| --- | --- | --- |
| Foundations | `apertrust-base` | Logging, settings, folders, the safe write, jobs, the disk cache, the downloader; below every crate |
| Colour and operations | `apertrust-color`, `apertrust-plugin`, `apertrust-op-<id>`, `apertrust-operations` | Shared colour maths; the operation interface; one operation per crate; the list of built-in operations |
| Input and output | `apertrust-raw`, `apertrust-export`, `apertrust-library` | Raw decoding with rawler; what an export writes, with no GPU; folders, sidecars and the index, with no GPU |
| Tools | `apertrust-tools` | Tool definitions, bindings and values; no egui, wgpu, engine or operation crate |
| GPU memory | `apertrust-gpu-memory` | The GPU's memory as its driver reports it; an FFI crate |
| Engine | `apertrust-engine` | Pipeline, executor, buffers, caches, tiling, the session, history; no UI, never an operation crate |
| Window and design system | `apertrust-display`, `apertrust-ui` | The window's platform code (an FFI crate); tokens, fonts, icons, components, translation |
| Programs | `apertrust`, `apertrust-cli`, `apertrust-mcp`, `apertrust-golden` | The desktop app; the headless command line; the MCP server; the golden-image harness |

### The path of a frame

1. **Opening.** A photo opens in stages: a picture at once; then its values, read-only, before the raw is decoded on a job worker; then the live frame, which enables editing (decision 77).
2. **Decoding.** `apertrust-raw` decodes the raw with rawler. The raw is uploaded to the GPU once, and every intermediate stays there, with no host round trip (decision 8).
3. **Planning.** The session plans each render backwards from what is shown. The raw stage and demosaic run at full resolution, and the rest at the view's scale. A few cache points mean a slider drag reruns only what follows it (decisions 12 to 16).
4. **Running the operations.** The tools' bindings turn tool values into operation parameters, and the pipeline runs the operations in darktable's fixed order as Slang kernels compiled to WGSL.
5. **Showing it.** The engine thread submits the frames to the GPU and writes them into two display buffers. The UI thread draws the latest frame through a paint callback and sends commands.
6. **Saving.** The session saves the `.apxmp` after each completed change, through an edit writer.

An export is a job of the same session, stepped one submission at a time after the live frame (decisions 17, 56 and 57). The window and the engine share one device and take turns through one submit gate. The engine thread owns every GPU submission (decisions 17, 18 and 57; [At a glance](#at-a-glance)).

### Where the engine ends and the UI begins

The session protocol is commands in and events out, at the level of tools (decision 28), independent of transport: in-process today, later IPC, WebSocket or WebTransport, or behind MCP (decision 58).

- **Clients send tool values.** The session turns them into operation parameters through the tools' bindings, so no client translates tool values itself.
- **Events are facts or notices,** sent through one outbox and taken in by one reducer per client (decision 59).
- **Widgets only emit commands.** No client touches engine state, and the engine never depends on UI code.
- **This is what keeps** undo, MCP and the remote web mode working.

The details are in [The engine–UI boundary](#the-engineui-boundary), [session-protocol.md](session-protocol.md) and [events.md](events.md).

### Rules a change keeps

- **GPU-resident and fp32** (decision 8): the raw is uploaded once, kernels are fp32 and never rely on NaN checks ([engine.md, The GPU](engine.md#the-gpu)).
- **No CPU path** (decision 7): without a hardware GPU the same kernels run on a software one ([engine.md, Software GPUs](engine.md#software-gpus)).
- **Rust, and no C or C++** compiled in or shipped unless no Rust option exists (decision 5); the exceptions are listed in [The rules that shape everything](#the-rules-that-shape-everything).
- **Tools over operations** (decision 4): an operation never appears in the interface, each operation parameter has at most one owning tool, and a tool at its defaults, or off, leaves the render byte for byte as it was.
- **Sidecars are the truth** (decision 46): edits, ratings and albums live in files people can see and copy; the index is per computer and rebuilt from them.
- **The engine never depends on UI code or an operation crate** (decision 20); the binaries hand it `apertrust-operations` and the built-in tools.
- **Code a person can read** (decision 119), with [standards/code.md](../standards/code.md) holding the rules in full.

### Where to read next

| To work on | Read |
| --- | --- |
| The pipeline, session, jobs, export jobs, edits, data files | [engine.md](engine.md) |
| An operation | [plugins.md](plugins.md), [ports/](ports/) |
| A tool | [tools/README.md](tools/README.md) |
| Commands and events | [session-protocol.md](session-protocol.md), [events.md](events.md) |
| The desktop interface | [gui.md](gui.md), [cursors.md](cursors.md), [pickers.md](pickers.md) |
| Settings and the cache | [settings.md](settings.md), [cache.md](cache.md) |
| Folders, sidecars, Libraries | [library.md](library.md) |
| History and undo | [history.md](history.md) |
| Layers | [layers.md](layers.md) |
| AI, agents and MCP | [ai.md](ai.md) |
| Tests and golden images | [testing.md](testing.md) |
| Dependencies and packaging | [dependencies.md](dependencies.md), [packaging.md](packaging.md) |
| The plan | [roadmap.md](roadmap.md) |

[Where things are](#where-things-are) lists every document with its open questions.

### What is built and what is planned

The phases, what is built and what remains are in [roadmap.md](roadmap.md), the one place for the plan. The status of each area is in its section under [The areas](#the-areas), and of each crate in [crates.md](crates.md).

### Checking a change

- `cargo build --workspace` and `cargo test --workspace`.
- `tools/check-crate-deps.py` checks every crate's manifest against the layer rule, through pre-commit and in CI.
- The rest of the checks are in [standards/checks.md](../standards/checks.md).

## Details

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

### At a glance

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
        tools["<b>Tools</b><br/>White Balance, Exposure, Dynamic Range, …<br/>bound to operation parameters"]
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

Inside the desktop app, the work is split across threads. The engine thread owns every GPU submission; the UI thread draws the engine's latest frame and sends commands. The window and the engine share one device, so they take turns through one submit gate (decisions 17, 18 and 57). The live frame is cut into submissions of bounded GPU time, so the window's frames run between them while a slow render lasts (decision 112).

The app runs one process and one main window per user data folder (decision 89). A second start on Windows and Linux hands its files to the running app. On macOS a second start is refused, and LaunchServices sends opens to the running app. The switch test on Windows waits.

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

### The rules that shape everything

- **GPU-resident and fp32** (decision 8). The raw is uploaded once and every intermediate stays on the GPU, with no host round trip between operations; kernels are fp32, never rely on NaN checks, and keep differentiable. Memory bandwidth is the budget, so chains of per-pixel operations are to be fused. Details: [engine.md, The GPU](engine.md#the-gpu).
- **No CPU path** (decision 7). Without a hardware GPU the same kernels run on a software one, lavapipe or WARP; what cannot bind there is refused, naming the pass. Details: [engine.md, Software GPUs](engine.md#software-gpus).
- **Rust, and no C or C++** compiled in or shipped unless no Rust option exists (decision 5); ONNX Runtime, ring for downloads (decision 129) and, on Android, GameActivity's glue the exceptions (decision 122), and the platform's own libraries, loaded at run time, outside the rule. Details: [dependencies.md](dependencies.md).
- **darktable as the migration's reference, then Apertrust's own way** (decisions 2 and 3). Each darktable module is ported from the reference release's source, or a newer release the maintainer names for it (Lens correction's 5.8.0), never loaded or linked, and judged by ΔE2000 against darktable-cli; once the whole first pass is in, at the end of Phase 3, Apertrust's own renders are the baselines. Details: [testing.md](testing.md).
- **Tools over operations** (decision 4). A tool is what people work with: a processing tool that edits the photo through operations, or a utility that edits nothing of its own (decision 93). An operation is one engine algorithm and never appears in the interface. Each operation parameter has at most one owning tool. A tool at its defaults, or off, leaves the render byte for byte as it was. Details: [engine.md, The tool layer](engine.md#the-tool-layer), [tools/README.md](tools/README.md).
- **Sidecars are the truth** (decision 46). Edits, ratings and albums live in files people can see and copy; each folder tree's index is per computer and rebuilt from them. Details: [library.md](library.md).
- **Widgets only emit commands** (decision 58). No client touches engine state; the engine never depends on UI code ([below](#the-engineui-boundary)).
- **Code a person can read** (decision 119). One concept to a module, tests beside what they test, every rule written once, classifying matches exhaustive; a long file, function or struct split along its concepts or carrying its reason. Code for one platform lives only in `apertrust-display`, the base's `platform` module or the app's (decision 164). Details: [standards/code.md](../standards/code.md).
- **Data files in `data/`** (decision 45), darktable's verbatim, each embedded at build time by the one crate that parses it, never read from an installed folder; the one exception is Lensfun's database, shipped as files beside the program for its licence and checked against the hashes the binary holds (decision 165). Details: [engine.md, Data files](engine.md#data-files).

### The engine–UI boundary

The session protocol is commands in and events out, at the level of tools (decision 28), independent of transport: in-process today, later IPC, WebSocket or WebTransport, or behind MCP (decision 58). Clients send tool values; the session turns them into operation parameters through the tools' bindings and hands those to the pipeline, so every client, the CLI and MCP included, sees the same tools and none translates tool values itself. Each event is a fact or a notice, numbered against the commands, sent through one outbox and taken in by one reducer per client (decision 59). This keeps undo, MCP and the remote web mode working.

Details: [session-protocol.md](session-protocol.md) (the commands, their numbering and batching, the transports, the remote queue, `Sync` and versioning, the library's commands, and what stays out) and [events.md](events.md) (every event, its order and delivery).

### Programs

Three binaries, built from the same engine crates (decisions 6 and 108):

- **`apertrust`:** the desktop GUI (egui), with the engine in-process. Planned for Phase 6: while the person allows assistants, it serves its session to `apertrust-mcp` over a local channel only the user's own account reaches, so agents edit the open photo live, in the same history.
- **`apertrust-cli`:** headless, with these subcommands:
  - `gpu` (the adapters and the one the engine opens);
  - `info` (a raw's metadata);
  - `edit` and `history` (the edit beside a raw and its history);
  - `export` (render edits to files, like `darktable-cli`);
  - `preview` (the viewport pipe, timed);
  - `import`, `library scan`, and `cache info` and `cache clear`;
  - planned, `batch` (apply styles or presets to many images);
  - planned, `serve` (the server: the engine for web clients, decision 58, and, later, if asked, sync of the desktop app's photos with a NAS, decision 71).

  It runs without a display, on a software GPU where there is no hardware one (decision 7).
- **`apertrust-mcp`:** the MCP server an agent's MCP client launches, speaking MCP over stdio; built, `--headless`, running a session of its own; planned for Phase 6, joining the running app's session as a remote client of the session protocol. The app never speaks MCP ([session-protocol.md](session-protocol.md#agents)).

The server is a library crate the CLI runs, not a program of its own; `apertrust-mcp` is a library and its binary.

### Crates

**The dependency rule.** The engine depends on these crates:

- `apertrust-plugin`, `apertrust-color`, `apertrust-raw`, `apertrust-tools` and `apertrust-base`;
- `apertrust-gpu-memory`, whose readings its memory budget comes from (decision 117);
- `apertrust-export`, whose writers and disk rules its export job uses;
- `apertrust-library`, whose commands its session serves and whose `sidecar` module is the `.apxmp` format's text layer (decision 54).

It never depends on an operation crate or a client: the binaries hand it `apertrust-operations` and the built-in tools (decision 20). Each crate's allowed dependencies are in the root `Cargo.toml`'s `[workspace.metadata.crate-deps]`, and `tools/check-crate-deps.py` checks every manifest against them, through pre-commit, in CI too. Few crates: new code goes into a module of an existing crate unless it needs `unsafe` FFI, a dependency direction that would otherwise break, or a decided boundary (decision 65; [settings.md, Where it lives](settings.md#where-it-lives)).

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
| `apertrust-ui` | The design system: tokens and themes, fonts, icons, pointers (decision 130; built, the API, the panning hands on Windows, the pickers' pointers and the Geometry cursors' icons, the rest with their features), components and their gallery, translation in an egui-free `i18n` module; no engine or tool types ([gui.md](gui.md), decision 36) | Phase 2 |
| `apertrust`, `apertrust-cli` | The desktop app and the headless binary | Phase 0 |
| `apertrust-golden` | The golden-image harness: per-operation cases and the whole-pipeline test | Phase 0 |
| `apertrust-fs` | Planned only if bulk listing needs FFI that `rustix` and the `windows` crate do not cover: bulk listing, macOS's materialisation turned off, later `NSFileVersion`; an FFI crate allowed `unsafe` (decisions 53 and 65). Cloud placeholders' flags are read already, through the standard library in `apertrust-base`'s `fs` | Phase 2, if needed |
| `apertrust-protocol` | The session's commands and events, once a client must compile them without the engine (decision 58) | When needed |
| `apertrust-server` | The server: the engine for remote clients (decision 58) and, later, if asked, sync (decision 71) | Phase 7; sync later, if asked |
| `apertrust-mcp` | Agent access: a library and its binary, MCP over stdio through `rmcp`, running a session of its own with `--headless`, built, or joining the app's session over a local channel (decision 108) | Phase 1 (`--headless`), Phase 6 |

Each crate's state, what is built and what is planned, is in [crates.md](crates.md).

### The areas

#### The engine

The engine turns a decoded raw and an edit into pixels on the GPU: viewport frames, their scopes, export files, later masks and gradients. It works as follows (decisions 12 to 16):

- it plans each render backwards from what is shown;
- it runs the raw stage and demosaic at full resolution and the rest at the view's scale;
- it keeps a few cache points so a slider drag reruns only what follows it;
- it tiles exports so they equal untiled ones bit for bit;
- it demosaics the viewport in tiles, to the same frame, where its plan would otherwise pass the memory budget or the GPU's binding;
- it runs passes larger than one binding in row strips.

Zoomed past Fit, a detail pipeline renders the visible region at the zoom's scale, never above 1, beside the fitted one the scopes and pickers keep reading (decision 99). A change renders the detail first and the fitted frame after it, within one budget for both. During a drag upstream of a whole-image operation, the fitted frame alone renders, and the detail follows once the drag ends. Outside a drag, a change that reruns such an operation's round first shows an interim detail, its whole-image results the fitted pipeline's resampled, marked pending, and then the exact one. An operation whose whole-image results reach a bounded distance says so, and its round then runs in areas: the part of the photo the detail reads first, for the exact frame, then the rest in the background, nearest the view first, giving way to any command. Each area's values are the whole photo's bit for bit. A slow slider drag at Fit may render at a lower scale, unless `engine.lower_slow_drags` is off or the lower scales would not halve its cost (decision 132). It freezes a heavy operation's whole-image results where that keeps it sharper than lowering alone, or where it is not lowered, rerunning only the passes the operation does not mark frozen, at Fit and in the fitted frame beside a zoomed detail (decision 176). Every frame at rest is exact, the release's first included. The one exception is the zoomed interim, which is marked pending and followed by the exact frame.

Its session, on the engine thread, holds the open photo and its edit, saves the `.apxmp` after each completed change, and steps background jobs, export first, one submission at a time after the live frame (decisions 17, 56 and 57). A photo opens in stages: a picture at once; its values, read-only, before the raw is decoded on a job worker; then the live frame, which enables editing (decision 77).

Details: [engine.md](engine.md): [Planning](engine.md#planning), [Pipes](engine.md#pipes), [Caching](engine.md#caching), [Tiling](engine.md#tiling), [Session and threads](engine.md#session-and-threads), [Jobs](engine.md#jobs), [Export jobs](engine.md#export-jobs), [Edits](engine.md#edits).

#### The GPU and kernels

wgpu gives one API over Vulkan, Metal, DX12 and WebGPU. Kernels are written in Slang for its modules, generics and automatic differentiation. They are compiled to WGSL that is committed and validated with naga. FXC is pinned on Direct3D 12, so no kernel writes a local at a run-time index (decisions 8 to 10). Every differentiable kernel exports its derivative entry points.

Details: [engine.md, The GPU](engine.md#the-gpu), the `slang-kernels` skill.

#### Operations and plugins

Every operation, built-in or third-party, is a plugin behind one interface: a manifest with its slot in darktable's order, a versioned parameter schema, Slang kernels and a CPU-side `prepare`, one crate each (decisions 20 to 22). Built-in operations are compiled in; third-party ones are to come as declarative packages with WebAssembly logic, never native shared libraries. `prepare` refuses as not ported, a setting the port does not cover yet, or as unavailable, a ported operation that cannot render without what the install should give it; every client says which (decision 170). A render that is made but leaves its correction out, or one to warn of, carries notes from `prepare`, which the plan keeps (decision 171). Lens correction's Lensfun method gives them without a camera, a lens or lensfun's database. The session reports them with the tool's state and with an export's result, and the CLI and MCP say them as warnings. A text parameter's lists, the cameras and lenses, come on request, and a choice writes its operation's follow writes in the same change (decision 171). The app shows the notes and the lists on Lens Correction's rows.

Details: [plugins.md](plugins.md), with the order in [engine.md, Order](engine.md#order) and each operation's slot in [crates/operations/order.md](../crates/operations/order.md).

#### Tools

`apertrust-tools` describes each processing tool as static data: darktable's page with its tabs and groups, plain, collapsible and options (decision 100). It binds the tool to operation parameters with a pure function the session runs (decisions 28 to 33). A tool's defaults for a photo read its operations' defaults from the same `Base` its binding gets, which the session builds once a photo (decision 173).

The utilities are declared there too: History, Scopes, Collections, Styles and Export, with one header and one page drawer from their definitions.

- Their own widgets are custom rows.
- Export's stored settings are setting rows keyed by `export.*` (decision 93's last step).
- Its presets are built with the presets API every tool shares.

Presets and styles are files, never a database (decision 106):

- one preset of one tool is an `.appreset`, and one style is an `.apstyle`;
- both are XMP holding the `.apxmp`'s tool entries, in the user data folder;
- processing tools' and Export's presets are built, and styles are applied from the Styles tool; Import's presets and styles on export and import are planned.

Preset rows, lossless views and curves are other views of the same stored values. The tone mappers are one tool, Dynamic Range, its Method row choosing the edit's one tone mapper (decisions 33 and 142).

Where darktable's GUI writes other parameters with a control or after another module's button, the tool gives those follow writes on its own controls, in the same change. `follow` is for its own controls, and `after_action` is for another tool's action it lists in `follows_actions`, as Crop's margins move with Orientation's turns (decision 27).

Every tool shares one declaration, `ToolDefinition`, embedded in a processing tool's `ProcessingDefinition` and a utility's `UtilityDefinition`, as darktable's processing and utility modules both begin with `dt_action_t` (decision 93). The engine runs `ProcessingTool`; the app runs `UtilityTool` and draws every tool's header, ⋯ and page alike.

Details: [engine.md, The tool layer](engine.md#the-tool-layer), [tools/README.md](tools/README.md) for every tool of the first pass and its invariants.

#### The desktop interface

One egui interface serves the desktop and, planned, the web browser. The photo is drawn by a wgpu paint callback in the same frame (decision 35). A new frame replaces the last one in a cut, but for two blends. The opening picture fades out over the first live frame (decision 77). A slow control drag's frames, and the frame that settles the drag, blend in over the one before for the time between them, at most 100 ms, a cut with reduced motion (decision 177). A design system crate holds tokens, themes, fonts, icons, components and translation (decision 36).

The app is one view:

- the Tools panel's Photos tab chooses the photos;
- the Viewer shows the photo;
- the Browser shows unless the person hides it with the `browser` action (decision 37);
- each part is named by its role (decision 95);
- one instance and one main window run per user data folder (decision 89).

The Tools panel shows a workspace, its tabs and their tools (decision 96).

- Each workspace is a file of its own, `<user data>/workspaces/<id>.toml`. The built-in ones, `data/workspaces/complete.toml` and `essentials.toml`, are embedded. The person chooses one from View › Workspace.
- The Complete workspace's tabs group the tools by editing stage: Adjust, Detail, Geometry, Effects and Raw, between Photos and History.
- Essentials shows the tools most edits need and hides the rest (decision 96). Each tool shows its main controls first and the rest behind More (decision 152, built).
- A person moves, pins and hides sections through their ⋯ items and keys. This changes display order only, and is kept in the workspace's file (decisions 83 and 96, built). Planned: dragging their headers and floating them inside the window.

The window's frame, menus, popups and dialogs are native where the platform has them (decisions 39 to 41).

- Import is a sheet drawn the same everywhere: the Browser's grid of photos checked to go beside one tool, Import. It opens in a task window of the dialog host, a modal window the person resizes, which Print will share (decisions 86 and 113). Chosen on Settings › Import, it opens instead inside the main window over the dimmed view below the Toolbar (decision 114).
- Export is a tool of the Photos tab, built for the selection, else the active photo (decision 90).
- The viewport's colour is managed by the app, by the system later for HDR.

Every action is in one registry, which the buttons, menus, the Toolbar, tooltips and keys read (decisions 36 and 39). Planned, on that registry (decision 98):

- darktable's action and shortcut framework, ported whole;
- every control of every tool as an action, with darktable's elements and effects;
- darktable's shortcuts, with presses, clicks, moves and speeds, set on Settings › Shortcuts or by visual mapping;
- `settings.toml` keeping only what differs from the defaults.

The interface has two modes, Standard and Touch. They share the same tabs, tools, rows, actions, selection and commands. Touch changes sizes, spacing and gestures, and adapts the layout in three named places (decision 114):

- the portrait bottom sheet;
- Select mode from the browser bar in every tab;
- every dialog inside the main window.

Touch, for tablets, is planned. Interface code keeps it an add-on (decision 94):

- no literal sizes;
- nothing only on hover, right-click, double-click or a modifier;
- sliders and pickers only through their components.

Details: [gui.md](gui.md): [Why egui](gui.md#why-egui), [Display colour](gui.md#display-colour), [The shell](gui.md#the-shell), [Tool panels from definitions](gui.md#tool-panels-from-definitions), [Keyboard and actions](gui.md#keyboard-and-actions), and the [UI wireframe](https://claude.ai/artifact/V4r2xReSqn344AQstUgeiK) for how it looks.

#### Settings and folders

Every setting is declared once in `data/settings.schema.toml`, from which each owner's crate generates typed statics; `apertrust-base` holds the store, `--conf` and the user data folder. The engine never opens a folder or a settings file: the binaries read the store and hand it plain options. No build overwrites an edit a newer Apertrust wrote (decision 43).

The cache folder holds only what can be rebuilt with nothing lost (decisions 76 and 101).

- Its choice, flag, variable and settings are built, and the rest is planned.
- Each kind's size is shown and cleared in Settings › Storage and by `apertrust-cli cache`.
- Thumbnails and later previews are kept within one limit, the oldest removed first, or unlimited by the person's choice.
- The indexes of folders with a record, and their offline thumbnails, are kept until the person removes them.
- What clearing would lose is in the user data folder: folder records, pending changes and conflict copies.

Nothing is fetched on its own. A download starts on a person's click or a feature's first use, after the app says what and how big (Welcome's Download and Open what only, decision 155). Every download is a checked file: its URL is fixed, and its size and SHA-256 are known before it starts. They are pinned by the build for a model and published with the release for the sample photos. All downloads go through `apertrust-base`'s one downloader on ureq and rustls with ring, built (decision 129). The sample photos come first, Help › Get Sample Photos…, built; the models come later, planned.

Details: [settings.md](settings.md); the cache, [cache.md](cache.md); the downloader's libraries, [dependencies.md](dependencies.md#downloads-ureq-rustls-with-ring-and-webpki-roots).

#### The library and sidecars

The library's design and API are in [library.md](library.md), decisions 46 to 55, 71, 73, 85 and 101. In short:

- **Sidecars are the truth; no database ever is** (decision 46). Folders are the unit, a Library optional (decision 101):
  - a photo opened by any route opens alone, never in the recents;
  - a folder opens as it is, from a folder or the photo's Open This Folder, with Include subfolders;
  - its own albums and smart albums live in a hidden `.apertrust/`, made with its first album or smart album, or a Library saved there;
  - Move to… and Copy to… make a checked copy;
  - a Library, from Phase 5, is a named collection of folders kept on this computer, or saved in one of its folders to travel. It adds search and albums across them, and keeps folders while their drives are away.

  Each feature's data is made where it belongs, when it is first used ([library.md](library.md#what-the-library-is)).
- **Edits** live in `.apxmp` beside the photos, with the optional binary `.apdata`. For a folder set to Keep Edits on This Computer, they live in its folder record in the user data folder. Version 2 holds the photo's identity, its virtual copies and its history as a log of steps (decisions 47 to 50; [library.md](library.md#sidecars)).
- **Several computers** compare two copies of a sidecar by clock vectors, with no locks. A diverged edit is kept as a second virtual copy, and metadata is combined. Folders are found again by folder records on each computer, a volume's id being a hint and the photos' fingerprints confirming. Photos are found by folder, path and fingerprint (decisions 52, 53 and 101; [library.md](library.md#finding-photos-and-several-computers)).
- **Import…** in folder mode, planned: darktable's copy & import on the Import sheet (decision 86).
  - The source's photos are in the Browser's grid, checked to import beside the Import tool, into the folder open in the app by default.
  - Photos already imported are told by Folder's tree and, where that does not hold it, the default folder's, by size and camera name then fingerprint, with nothing written on the card.
  - A copy never moves or overwrites, and carries the sidecars (decision 85; [library.md](library.md#import-in-folder-mode), [gui.md](gui.md#the-import-sheet)).
- **A server,** later, if asked: a self-hosted container on a NAS that the app optionally connects to. The originals and sidecars are in its folders. The desktop edits local copies and sends back sidecars, merged as several computers' copies are (decision 71; [library.md](library.md#a-server)).
- **The code** is `apertrust-library`, in four layers, a storage interface waiting for a second backend, clients seeing only `LibraryCommand` and `LibraryEvent`, served by the engine's session as jobs (decisions 54 and 57; [library.md](library.md#the-code), [The API](library.md#the-api)); the saved index is one per folder tree per computer, rebuilt from the files (decision 55; [library.md](library.md#the-saved-index)).

The library is built in steps, folder mode first ([roadmap.md, The library's steps](roadmap.md#the-librarys-steps)).

#### History and undo

Each virtual copy's history is one log of steps. A step is one tool's change with its source and note, as darktable's history item. A change of several tools is a step of each, sharing a batch that Undo and Redo move whole and Reset one step. Undo and Redo take back the session's undo records, as darktable's, or move the log's end.

Built (steps 9.1 to 9.7, 9.8 in the engine, and 9.9):

- the log in the session's memory, saved in the sidecar so Undo survives reopening the photo;
- `Undo`, `Redo`, `GoTo`, `Reset` as one step;
- `Step`, making several commands one change of a source and note;
- a control's quick repeats merged into one step, as darktable's undo merges them;
- a new photo's default steps;
- `Compress`, `Truncate` and `DiscardHistory`;
- one `History` fact every client of a session draws;
- the app's Edit › Undo and Redo and History tab with its rocker;
- `apertrust-cli edit --note` and `history`, working on the sidecar through the same engine functions.

Planned: the app's Compress history and Discard History… (decisions 47 and 78).

Details: [history.md](history.md).

#### Colour pickers

One active picker per session, a tool's or the Colour picker's, and stored samples beside it.

Built:

- 79.1, the Colour picker's own picker through the session, its region kept through the geometry and measured on the frame;
- 79.2, each tool's pickers declared in its definition with `ProcessingTool::pick`;
- 79.3, tool pickers in the engine, measured at their operation in the render or a sample-only render and applied through the tool's `pick`;
- 79.17, the one-shot pick, `Once`, and `Region::pressed`.

The rest is planned.

The engine reduces the area on the GPU at the tool's operation in the fitted viewport pipe and on the frame. It reads back a few numbers without waiting. The session applies a reading through the tool's own pure `pick` as one change of source Auto, the same for every client.

A picker has two doors, its button in the tool and its cursor in the Toolbar's well, which send the same `On` and show one state (decision 104). A one-shot pick, `Once`, reads one region and applies it as one step (79.17, built), for scripts, the MCP and assistants. The marks on the photo use the design system's one overlay language (decision 79). On the photo a press is a click while it stays within 6 points, and the kinds a picker declares decide what a click and a drag make, with no switch on the photo (decision 105, planned).

Details: [pickers.md](pickers.md).

#### Photo modes

A photo mode is a way of working on the photo, one on at a time, held by the session as view state (decision 124):

- **Pick,** a picker;
- **Adjust,** a tool's controls on the photo, Rotate and Perspective's Freehand rotation the first, in place of darktable's focus;
- **Mask,** a layer's mask drawn (Phase 4).

Its owner declares it as data, and one command family, `Command::PhotoMode`, turns any kind on and off, the `PhotoMode` fact saying which is on.

What the viewport shows while an Adjust photo mode is on is a view word. Its declaration names the word and its operation's manifest lists it, and it is given to the viewport's plans alone, so Freehand rotation shows the photo uncropped while an export crops. Its gestures and its marks go through the tool's pure functions in the session, and the app draws and dispatches them with no code of the tool's.

A photo mode's button and its cursor are two doors to one state. Esc and another cursor end any kind. Esc during an Adjust photo mode's drag gives the drag up first. A picker also ends as another photo opens or its tool changes, and an Adjust one stays on across photos.

Built:

- the commands: `On` and `Off` for an Adjust photo mode with its view, and `Gesture`;
- the fact, with its marks, Freehand rotation's gestures and marks among them;
- in the app:
  - Freehand rotation turned on and off from its button and its cursor;
  - the well and the buttons following the fact for every kind;
  - an Adjust photo mode's gestures sent and its marks drawn;
- in the session, an Adjust photo mode that reads (decision 139), the Tone Equalizer's Adjust on the photo first:
  - its places, the pointer's and one fixed, are kept by the session;
  - its tool's readout is measured there on the GPU and sent in the fact;
  - its scroll is a gesture the tool turns into writes from that reading, and a run of scrolls is one history step;
  - in the app, the pointer is sent, a click fixes a point, the scroll and ↑ ↓ go to the mode, and the marks are drawn with the system pointer hidden.

Details: [cursors.md](cursors.md#photo-modes), [session-protocol.md](session-protocol.md#photo-modes).

#### Cursors

One cursor is chosen at a time and decides what a press on the photo does:

- **Select,** the default, pans a zoomed photo by a drag, darktable's drag-to-pan. It also selects and moves marks once there are marks to take (stored samples and masks, planned), a drag that starts on a mark moving it.
- **A held** pans with any cursor, over a tool's picker too. It is a held action and no cursor.
- **A picker cursor** is a second door to its tool's picker, darktable's. It turns the picker on with the same `On` as the tool's button, and is chosen exactly while that picker is on.
- **Mask, retouch, annotation and Copy and apply cursors** come with their features.

The cursors sit in one sunken well on the Toolbar, one button per group, whose list holds the group's cursors and settings. Tools keep their own buttons. Every owner declares its cursors the same way: a tool as data in `ToolDefinition::cursors`, the rest through the app's `CursorOwner`. The engine never hears of cursors (decision 104).

Phase 2's built:

- Select and Pick, with White Balance, Exposure's two, Colour Calibration and Colour Balance's four hue pickers on the Toolbar's well, a tool's advanced pickers having none;
- the picker cursors as doors to `On`;
- the area's label and the pointer's badge.

The rest comes with their features.

Details: [cursors.md](cursors.md).

#### Export

An export is a job of the engine's session, beside live editing: darktable's sizes, resample, formats, variables and file-on-disk rules, written by `apertrust-export`, which has no GPU (decision 56). Export is one utility, the last tool of the Photos tab, holding darktable's export module row for row, its sections as groups, and acting on the selection, else the active photo; Export… and Ctrl+E reveal it, and Export Again exports at once, on Ctrl+Shift+E (decision 90). The tool is built with its groups, Summary, warnings, button states, folder button and keys, and exports the selection with its count, its presets built (decision 106); the preview's in-view rule is planned.

Details: [engine.md, Export jobs](engine.md#export-jobs), [gui.md, The Export tool](gui.md#the-export-tool).

#### Layers

Planned for Phase 4: a layer is masked tool instances at their normal pipeline positions, in a fixed order, not compositing on top of the finished image, so local edits keep darktable's scene-referred quality (decision 34).

Details: [layers.md](layers.md), with the scene and display domains.

#### AI, agents and matching

Models run through ONNX Runtime's WebGPU execution provider, vendor providers as optional packs (decision 60). Agents are to connect, in Phase 6, through `apertrust-mcp`, a thin MCP adapter over the session protocol. It joins the app's session while the person allows it, and changes the photo only through tools, in the history like a person's edits (decision 108). The pipeline's derivatives are to fit editable tool values to a reference photo, Phase 3's first engine work (decision 11).

Details: [ai.md](ai.md).

#### Testing

During the migration:

- every ported operation is compared with darktable-cli by ΔE2000 with its own tolerance, its references rendered by darktable's official build, never one compiled for the local CPU (decision 103);
- the whole pipeline is compared on the raw.pixls.us corpus;
- gradients are checked against finite differences;
- every tool's invariants are tests (decisions 61 to 63).

Details: [testing.md](testing.md), the `golden-tests` skill.

#### Web, tablets and remote access

The engine always runs natively; browsers are to be remote clients over the network, on a home server or the user's machine (decision 58). An Android tablet runs the engine itself on its own GPU, and the one interface in Touch mode, experimental (decisions 94 and 122). The same server, `apertrust-cli serve`, may later, if asked, sync the desktop app's photos with a NAS (decision 71).

Details: [session-protocol.md, Web, tablets and remote access](session-protocol.md#web-tablets-and-remote-access).

### Naming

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

- The interface says Folder, Library, Album, Smart album, Virtual copy and Snapshot. It says Collections for the tool that chooses which folder, album or smart album the Browser shows (decision 95). It also says Include subfolders, Move to…, Copy to…, Keep Available Offline and Keep Edits on This Computer.
- The code and docs add **folder record**, **home folder**, **folder tree** and **collection**, for any set of photos Collections chooses; the tree's root is the folder opened in Collections.
- Never: project; film roll; catalogue; workspace for a Library; session for a Library ("session" is the engine's); version for a virtual copy.

**The window's words** (decisions 37 and 95):

- the app is one view;
- its parts are the Toolbar, Tools (the Tools panel), the Viewer and the Browser, with the viewer bar and the browser bar;
- the Viewer's Photo and Map are its layouts;
- Collections, the Photos tab's first tool, chooses what the Browser shows;
- a workspace is a named, saved set of the Tools panel's tabs.

### Platforms and language

Windows, macOS and Linux are equal first-class desktop platforms; the web browser is an additional target (decision 6). Android tablets are an experimental platform, the app and the engine on the tablet's own GPU (decision 122). The engine and the UI are written in Rust (decision 5).

**Why Rust:**

- **The compiler checks the agents' code.** The pipeline is concurrent everywhere: parallel tiles, preview and full pipes, thumbnails, AI inference. The borrow checker and the `Send` and `Sync` rules reject most memory and data-race mistakes at compile time, and agents fix their own code from the error messages.
- **The libraries exist:** wgpu, egui, `ort`, `rmcp`, rayon, serde, tokio, moxcms, jxl-oxide, zune.
- **One toolchain for every target:** Windows x64 and ARM64, macOS, Linux and wasm32, through Cargo.
- **C libraries still work** through FFI where no Rust option exists, though the project avoids compiling them in or shipping them. The platform's own libraries, which Apertrust never ships and loads at run time, are outside that rule: wgpu and winit reach the GPU and the window system through them.
- **Proven for this kind of app:** LightCraft and RapidRaw are both Rust, built with heavy AI assistance.

**Costs accepted:** a learning curve when reviewing Rust, graph structures held with arenas and indices instead of pointers, no copy-paste from darktable, longer compile times, and `unsafe` at FFI boundaries.

**Languages rejected:**

- **C++,** the credible alternative (Dear ImGui, Dawn, ONNX Runtime's C++ API, darktable's code compiling almost unchanged), for vcpkg or Conan on three platforms, undefined behaviour in agents' code and slower iteration. Its one real advantage is smaller than it looks, since the GPU kernels and darktable's glue code are rewritten either way.
- **C,** for manual memory in a concurrent GPU pipeline written mostly by agents, no package manager and no good native UI toolkit.
- **Zig,** pre-1.0 with a thin ecosystem and agents less fluent in it, despite excellent C interop.
- **Swift,** too weak for GPU and UI work on Windows and Linux.
- **Go and C#,** garbage-collected, with weak GPU ecosystems for this work.

`tools/package.sh` builds every package (decision 68; [packaging.md](packaging.md)): cargo-packager the app bundle, the disk images, the installer, the AppImage and the `.deb` from `packaging/Packager.toml`, cargo-generate-rpm the `.rpm` from `packaging/linux/rpm.toml`, and the script itself the portable zip and the tarball:

| Platform | Packaging | Notes |
| --- | --- | --- |
| Windows | An NSIS installer for the person installing, and a portable zip; code signing planned, MSIX later | Windows on ARM nearly free: wgpu's DX12 works, and the QNN execution provider covers the NPU |
| macOS | An app bundle and a disk image for each architecture, Apple silicon and Intel, signed ad hoc; a Developer ID and notarisation planned | Core ML bundled at no cost |
| Android, experimental | An APK on GitHub's releases and the nightly pre-release, signed with the maintainer's key, from a Gradle project in `packaging/android/` with cargo-ndk, outside cargo-packager (decision 122) | arm64 at API level 30 with Vulkan 1.1, tablets alone; GameActivity's glue compiled in, an exception to decision 5 |
| Linux | An AppImage, a `.deb`, an `.rpm`, a tarball and a Snap (strict, base `core24`, decision 144), built on Ubuntu 22.04's glibc; Flatpak planned | Execution providers load at run time instead of being bundled; the platform's libraries (the Vulkan loader, libwayland, libxkbcommon, the X11 libraries, libdbus) never bundled, the Flatpak taking them from its runtime, the Snap from its content snaps, the AppImage from the system, and the `.deb` and the `.rpm` depending on the system's (decision 5) |

The main libraries, rawler for raws, lensfun's data and models, moxcms for colour and Apertrust's own XMP layer, and why each, are in [dependencies.md](dependencies.md#the-main-libraries).

### Background and prior art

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

### Where things are

| Document | What it holds | Open questions |
| --- | --- | --- |
| [principles.md](principles.md) | What Apertrust is and how it should feel to use | None |
| [roadmap.md](roadmap.md) | The plan: the phases with their exit criteria, effort and gates, what is built and what remains, the library's steps | None |
| [decisions/](decisions/README.md) | Every architecture decision, one file each, and the current state by area | None |
| [engine.md](engine.md) | The GPU and kernels, the pipeline (planning, regions, geometry, pipes, caching, tiling), the session and threads, jobs, export jobs, edits, the tool layer, data files, software GPUs | [Yes](engine.md#open-questions) |
| [plugins.md](plugins.md) | The operation interface, operation crates, manifests and schemas, passes, slots, the image context, loading third-party plugins | None |
| [session-protocol.md](session-protocol.md) | The commands every client sends, their numbers and batches, transports, remote clients, the web and tablets | [Yes](session-protocol.md#open-questions) |
| [events.md](events.md) | Every event the session sends, their order and delivery, and the app's one reducer | None |
| [gui.md](gui.md) | The desktop app's interface: why egui, display colour, the design system, translation, the window, menus, popups, dialogs, the shell, tool panels, keys, settings, accessibility, tests | [Yes](gui.md#open-questions) |
| [settings.md](settings.md) | The settings schema, the store, `--conf`, the user data folders, edits in another folder | None |
| [library.md](library.md) | One photo, folders and optional Libraries, where each feature's data lives, sidecars, the XMP layer, finding folders and photos, several computers, the library's API | [Yes](library.md#open-questions) |
| [cursors.md](cursors.md) | Cursors: the well on the Toolbar, the groups and their settings, the keys, the pointer on the photo, the API every owner uses | [Yes](cursors.md#open-questions) |
| [layers.md](layers.md) | Layers and masks, and the scene and display domains | None |
| [ai.md](ai.md) | AI inference, models, agents and MCP, the differentiable pipeline | None |
| [testing.md](testing.md) | The golden-image harness, the migration's baselines, departures from darktable | [Yes](testing.md#open-questions) |
| [dependencies.md](dependencies.md) | How a dependency is chosen and tracked, the main libraries, the licence | None |
| [packaging.md](packaging.md) | The packages on each platform, what they hold, how to build one, the unsigned state and signing to come | None |
| [crates.md](crates.md) | Each crate's role, and its state, built and planned | None |
| [tools/](tools/README.md) | Every tool of the first pass, its rules, and each tool's page with its invariants | None |
| `docs/ports/` | One spec per darktable port, from darktable's source, with its deliberate differences | None |

The rules for working on the code are not here: [standards/](../standards/README.md) holds them in full, and AGENTS.md in short (decision 158).

### Implementation plan

Thin vertical slices, each ending in something usable and testable, with early go/no-go gates so the project can stop cheaply if the core bet fails. The phases with their exit criteria, effort and gates, what is built and what remains, and the library's steps are in [roadmap.md](roadmap.md), the one place for the plan.
