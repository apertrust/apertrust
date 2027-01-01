# Session protocol

## In short

Every client reaches the engine through one session protocol: the desktop app, the command line, and later the web client, MCP agents and scripts. A client sends commands and receives events. It never calls into the engine's state, so the CLI and MCP see what the app sees, and undo, agents and the remote web mode behave as the app does ([Every client through the session](#every-client-through-the-session)).

[Decision 58](decisions/0058-a-native-engine-every-client-through-the-session-protocol.md) records why every client goes through the protocol, [decision 17](decisions/0017-threads-and-the-engines-session.md) the session and its threads, [decision 28](decisions/0028-tools-bound-to-operations.md) the tools bound to operations and [decision 108](decisions/0108-agents-through-apertrust-mcp-joining-the-apps-session.md) agents through `apertrust-mcp`. The events, their kinds, order and delivery, are in [events.md](events.md). The session's behaviour behind each command is in [engine.md](engine.md#session-and-threads).

### The rules a change keeps

- **The engine depends on no UI code** (rule 17 of [AGENTS.md](../AGENTS.md)). Every client reaches it through the session protocol, and widgets only emit commands, never touching engine state ([Every client through the session](#every-client-through-the-session)).
- **Clients speak tools, not operations** (decisions 4 and 28). A client sets, resets and keeps a tool's controls by the tool's and the control's ids, and the session turns tool values into operation parameters through each tool's binding. `Set` is the one operation-level command, and it leaves before the first release.
- **A match on `Command`, `Event`, `Intent` or `Output` lists every variant** (rule 13 of [AGENTS.md](../AGENTS.md)): no `_ =>`, no `#[cfg]` arm. A new command is decided by every classifier of the session, and states its access in `Command::access()`. It is also put on one side of `on_edit`. None compiles until it has all of these ([Where it lives](#where-it-lives)).
- **Every type moves unchanged:** plain data, no references, no GPU objects, deriving serde. `Event::Frame`, which carries a GPU buffer in process, and the tests' own commands are the exceptions. A new variant of an enum the round-trip test indexes fails the test until it has a sample ([Where it lives](#where-it-lives), [Tests](#tests)).
- **Every command is numbered,** by `Session::send` or a `Sender` on one counter. Events name the commands they include or answer. The engine thread coalesces the commands that have arrived into one batch, so a fast drag renders only its latest value ([Numbers and batches](#numbers-and-batches)).
- **A command on the edit is refused** on a photo open for viewing only (`ViewOnly`) and from an `Open` until its `Values { live: true }` (`NotLive`). A client that edits waits for `live` ([Numbers and batches](#numbers-and-batches)).
- **A refused command changes nothing.** A value out of range, of the wrong kind or not listed for the photo is refused whole, and reported as `SessionError::Refused` with the command's number.
- **Every command states its access,** one of five levels or `Person`, which is never granted to an agent. The headless MCP adapter checks it before it sends a command (`access::needs`). The session itself checks nothing until agents join it ([Access](#access)).
- **Some things stay out on purpose:** operations, engine state held by a client, files a client should read, a bus, a second API for the library, history in the client and MCP in the app ([What stays out](#what-stays-out)).

### The command families

Each command, with what it does and its access, is in the [Commands](#commands) table.

| Family | Commands | Access |
| --- | --- | --- |
| Opening | `Open`, `Close` | `Photos` |
| Editing | `SetControl`, `SetControls`, `Compute`, `AutoAdjust`, `ResetControl`, `ResetTool`, `SetTool`, `Enable`, `CancelGesture`, `Keep`, `ApplyPreset`, `Set`, `Step`; `TextChoices`, which asks for a text control's lists | `EditOpenPhoto` (a `Step` takes the most its commands need); `View` for `TextChoices` |
| History | `Undo`, `Redo`, `UndoBatch`; `Reset`, `GoTo`, `Compress`, `Truncate`, `DiscardHistory` | `Photos` for the first three, `Person` for the rest |
| Styles, rating and metadata | `ApplyStyle`, `ApplyEdit`, `ClearStyle`, `Rate`, `SetMetadata`, `RenameCopy` | `EditOpenPhoto`, `Photos` where they name photos |
| View state | `Resize`, `View`, `FreeMemory`, `Hide`, `ShowView`, `Scopes`, `Readouts` | `Person` |
| Photo modes | `PhotoMode(...)`, with `Once` | `Person`; `Once` is `EditOpenPhoto` |
| Settings | `WarpInterpolator`, `LowerSlowDrags`, `MoveGeometryDrags`, `ToneMapper` | `Organise` |
| Jobs and export | `CancelJob`, `RetryJob`, `Export`, `PreviewExport`, `Summarise`, `DownloadUpdate` | `Organise` for the jobs, `Export` for the exports, `View` for `Summarise`, `Person` for `DownloadUpdate` |
| Cache | `Cache(Limit)`, `Cache(Sizes)`, `Cache(Clear)` | `Organise`, `View` for `Sizes` |
| Library | `Library(LibraryCommand)`: the folder's reading, thumbnails, Import, the sample photos | `Photos` for most; `View` for thumbnails and subfolders; `Organise` for Import's copy, the samples and `RawThumbnails` |
| Selection | `Selection(SelectionCommand)` | `Photos` |

The five levels are `View`, `EditOpenPhoto`, `Photos`, `Export` and `Organise`, each including those before it ([Access](#access)). A photo mode is one of Pick, Adjust or Mask, one on at a time ([Photo modes](#photo-modes)). A tool's `View` end item is shown on the photo with `ShowView` ([Views](#views)).

### How a command travels

1. A client calls `Session::send(command) -> u64`, or `Sender::send` from another thread. Both number the command and never wait.
2. The engine thread waits for a command, takes every other that has arrived, and applies them in order as one batch.
3. A batch on the edit sends one `Values` after its commands, and renders one `Frame` where the frame shown is not already the one its plans would render.
4. The session's outbox sends the events ([events.md](events.md#one-outbox-per-session)). The client drains `Session::events()`, which never waits. The app does it in `App::logic`, through its `SessionLink`.
5. A remote client, planned, gets commands and events as JSON tagged by `type`, whose shape is built, with frames and stills as binary messages, planned ([Remote clients](#remote-clients)). In process the client holds the engine's own `Event` values.

### Its code

- The protocol's types, `Command` and `Event` and what they carry, are in `crates/engine/src/session/protocol.rs`. `Access`, `Command::access()` and `on_edit` are there too. `session` re-exports them.
- The handle is `Session` and `Sender`, in `crates/engine/src/session/handle.rs`. The history's classifiers are in `session/history.rs`, and `changed_tool` is in `crates/engine/src/session.rs`.
- `LibraryCommand` and what its events carry are `apertrust_library::ops`'s (`crates/library/src/ops.rs`), re-exported as `session::library`.
- The wire helpers, `apertrust_base::wire`, are in `crates/base/src/wire.rs`.
- The app reaches its session through `SessionLink`, in `crates/app/src/session_link.rs`. The CLI's export runs the same session in `crates/cli/src/export.rs`. `apertrust-mcp` is `crates/mcp`.

### Built and planned

- **Built:**
  - the in-process protocol, and every type's JSON shape (decision 108);
  - each command's access, which the headless MCP adapter checks and the session does not yet;
  - the library's commands for a folder, thumbnails, Import and the sample photos, and the selection (decisions 37 and 85);
  - photo modes (decision 124) and tool views (decision 107);
  - a render's notes with each tool's state, `ToolState::notes`, and with each photo an export writes, `PhotoResult::Written`'s `notes` (decision 171);
  - a text control's lists on request, `TextChoices`, and a choice's follow writes from its operation (decision 171);
  - `apertrust-mcp --headless`, a session of its own with `--access view` or `edit` and six MCP tools.
- **Planned:** `ImportDarktableEdit`; a tool's action run by the session; `Samples`; `Show` and `Page`; `CacheCommand::Remove`; `Sync` and the handshake; remote transports and the local channel; the agents' `Render`, `seen` and refusals; masks and layers; several photos in one session ([Commands planned](#commands-planned), [Transports](#transports)).

### Checking a change

- `cargo test -p apertrust-engine` runs the session's tests, in `crates/engine/src/session/tests/`.
- `protocol.rs` there holds `every_command_round_trips_through_json` and `every_event_round_trips_through_json`, which fail until a new variant has a sample. It also holds `every_command_states_its_access`, `every_command_on_the_edit_needs_at_least_edit_open_photo` and `each_access_includes_those_before_it`.
- `classifiers.rs` holds each classifier's answers for each command: `each_classifier_answers_each_command_as_its_list_says`.
- `cargo test -p apertrust` runs the app's frame on a recorded session, through `SessionLink`.
- A change to a command updates the [Commands](#commands) table and [Tests](#tests).

## Details

### Status

This document describes the protocol: who speaks it, the commands as they are today, how they are numbered and batched, the transports, the commands planned, and what stays out on purpose. The events, their kinds, order and delivery, are in [events.md](events.md). The session's behaviour behind each command is in [engine.md](engine.md#session-and-threads).

- **Built:**
  - the in-process protocol, as `apertrust_engine::session`'s `Command` and `Event` (decisions 17 and 28, and the decisions that add commands);
  - the library's first commands, a folder opened and closed, and the selection of the folder's photos (decision 37);
  - for agents, the two foundation pieces and `apertrust-mcp --headless`, a session of its own (decision 108; [Agents](#agents)).
- **Planned:**
  - the library's other commands, remote transports and several photos in one session (decisions 37, 54 and 59);
  - agents through `apertrust-mcp`, the remote protocol's first client, in Phase 6, but for their two foundation pieces and `apertrust-mcp --headless`, a session of its own, which are built (decision 108; [Agents](#agents)).

### Every client through the session

- **The engine never depends on UI code** ([standards/code.md](../standards/code.md#the-engine-and-the-ui)). Every client, the desktop UI, the web UI, MCP and scripts, reaches it through the session protocol. Widgets only emit commands; they never touch engine state. This keeps undo, agents and the remote web mode behaving as the app does.
- **Clients speak tools, not operations** (decisions 4 and 28). A client sets, resets and keeps a tool's controls by the tool's and the control's ids. The session turns tool values into operation parameters through each tool's binding. No client translates tool values itself, so the CLI and MCP see what the app sees. Operations never appear in the protocol, apart from `Set`, which leaves it before the first release.
- **One session per window** (decision 37, planned until spike W1 measures it): the session holds every photo the window shows, the active one live, and serves the library's commands too, so every client sees one protocol.

```mermaid
flowchart TB
    subgraph clients["Clients"]
        app["apertrust (egui)"]
        cli["apertrust-cli"]
        web["web client (later)"]
        mcp["MCP agents (later)"]
        scripts["scripts (later)"]
    end
    clients -- "commands" --> session
    session -- "events" --> clients
    session["Session: tools bound to operation parameters; jobs"] --> engine["Engine: the pipeline, its caches and tiles; the edit writer; the library's calls"]
```

### Where it lives

The protocol's types are `Command` and `Event`, with the types they carry, in `crates/engine/src/session/protocol.rs`, which `session` re-exports, so a client names them `apertrust_engine::session::Command` and the rest. They are plain data, so that they can move unchanged.

They stay in the engine, in that module, until a client must compile them without the engine. That will be the web client, and `apertrust-protocol` is to be made for it then, for decision 65's dependency-direction reason (decision 59). `Frame`, which carries a GPU buffer in process, maps to an encoded frame there.

**Built (decision 108):** every one of them derives serde's `Serialize` and `Deserialize`, across the engine, base, plugin, raw, tools, library and export, with no feature, in the JSON shape of [Remote clients](#remote-clients):

- **`Event::Frame` is the one exception,** skipped: serializing it is serde's error, and deserializing never gives it. The remote protocol sends a frame as a binary message. The tests' own commands, `Command::Test`, are skipped too: its `TestCommand` (`Synthetic` and the `Hold…` ones) has no value outside the engine's tests, so none leaves a test.
- **Ids are interned on the way in.** A `&'static str` id is a tool's, a control's, a preset's, an operation's or a job's kind. It is written as text and read through `apertrust_base::wire::id`, which leaks each distinct text once into a process-wide set. The set holds at most 4096 ids of at most 256 bytes, and past that reading fails. The session's own ids are a few hundred, and in-process clients never deserialize, so the app leaks nothing. Such a field is written `wire::Id`, the same type, where it is the id alone or an `Option` of it, so serde's derive does not take it as borrowed.
- **`apertrust_base::wire`** also writes:
  - an `io::Error` as its kind and its words, and an `io::ErrorKind` by its name;
  - the scopes' GPU time, NaN where the device has no timestamps, as `null`;
  - a file's modified time and a job's end through `wire::system_time`, as signed seconds and nanoseconds from 1970, since serde's own refuses a time before it, as a camera with its clock unset gives;
  - a cache kind as its id, and the raw's histogram as its counts, read back through `RawHistogram::new`;
  - wgpu's poll and map errors through serde's remote definitions.
- **Floats are finite.** The scopes' GPU time is the one float non-finite by design. Any other has no JSON form, since serde_json writes it as `null`, which reads back as an error. So a client sends `ViewScale::Fit`, never a factor that is not finite, and a value it sends is finite, as is what a refusal echoes of it. A number past an `f32`'s range, `1e39`, would read as infinite. So the numbers of a command's values and points (a control's number and curve, an operation's float, the view's factor and centre, a picker's point, area and region) are read through `wire::finite`, which refuses one.
- **A render's refusal** (decision 170) is `SessionError::Plan`, carrying `PlanError`: `NotPorted { operation, what }` for a setting combination not ported, and `Unavailable { operation, what, why }` for a ported operation that cannot render without what the install should give it, `{"type":"Unavailable","data":{"operation":"lens","what":"the Lensfun method","why":"…"}}`. No shipped operation gives it now, since Lens correction's Lensfun method renders with a note where lensfun's database is unavailable (decision 171); the sample shows the shape. A client shows its text, never "not ported" for a broken install. A new variant of a carried error is an addition: every existing variant's JSON stays as it was, and no version rises (decision 43's rule). The round-trip test's `SessionError` samples hold one of each.
- **A render's notes** (decision 171) are `apertrust_plugin::Note { id, kind, text }`, its `kind` `NotApplied`, `Unavailable` or `Warning`. They go out in `ToolState::notes`, and for an export in `PhotoResult::Written`'s `notes`, each a `ToolNote { tool, note }`, both built. `tool` is the tool that owns the parameters of the note's instance (`session::tool_notes`), and `Values::notes` gives every tool's notes so named. Both fields are `#[serde(default)]`, additions that raise no version. A render with a note is a result: the CLI prints each note as a warning on stderr, `apertrust-cli: FILE: warning: lens_correction: TEXT`, and exits 0. MCP's `render` and `get_state` results carry them in `notes`, each `{ tool, kind, text }` with `kind` `warning` for all three, never as an error.
- **An `Option` read through a helper** is marked `default`, so a field left out is `None`, as a plain `Option`'s is.

Shape a new command so it moves unchanged: plain data, no references, no GPU objects (the `desktop-architecture` skill). A new command also meets these rules:

- **Serde.** A new command, event or carried type derives serde with the rest, or nothing that carries it compiles.
- **The round-trip sample.** A new variant of an enum the round-trip test indexes fails the test until it has a sample ([Tests](#tests)). Those enums are `Command`, `Event`, the picker's, library's, selection's and cache's commands, the library's, job, export, batch and cache events, an exported photo's result and `SessionError`. Other carried enums, `ViewScale` among them, are not gated.
- **Its access.** A new command states its access, or `Command::access()`'s match does not compile (decision 108; [Numbers and batches](#numbers-and-batches)).
- **The classifiers.** A new command is decided by every classifier of the session, each a match naming every command with no wildcard, clippy's `wildcard_enum_match_arm` denied on it (decision 119). They are `on_edit`, `changed_tool`, the history's `history_move`, `completes`, `resets`, `gesture_of`, `keeps_gesture`, `writes`, `wrote`, `target` and `in_step`, and the turn's arms (`apply_batch`, `apply_edits`, `apply_edit`, `apply_command`). None compiles until the command is in it, and `session/tests/classifiers.rs` holds each one's answers.

### The in-process session

Built. A client starts a session and talks to it through its handle:

- `Session::start(gpu, operations, tools, build, view, cache, wake)` starts the engine thread on `gpu`. Its other arguments:
  - `operations` and `tools`: the binaries' `OPERATIONS` and `TOOLS`;
  - `build`: the build that every edit written records (decision 44);
  - `view: ViewOptions`: how the session renders its photo:
    - the memory budget (decision 12);
    - the ceiling the zoomed view's rounds stay within and, on Metal, what both are read again from (decision 117);
    - the margin the detail renders past the visible rectangle (decision 99);
    - the warp interpolator (decision 123);
    - whether slow drags are lowered (decision 132);
    - the method a photo with no edit starts on (decision 142);
  - `cache`: the disk cache the binary opened with its limit, or none (decision 76; [cache.md](cache.md#through-the-session));
  - `wake`: which the session calls when events arrive ([events.md](events.md#one-outbox-per-session)).
- `Session::send(command) -> u64` sends a command and returns its number. It never waits.
- `Session::sender() -> Sender` (decision 113): a handle of the same session that can be cloned and sent to any thread.
  - `Sender::send(command) -> u64` numbers on the session's one counter. The number is taken and the command queued under one lock, so the engine thread's order is the numbers' whichever handle sent.
  - A task window of the app's sends through one, being drawn outside the app's frame ([gui.md](gui.md#task-windows)).
  - Once the session has dropped, its commands go nowhere, still numbered.
- `Session::events() -> Vec<Event>` drains the events that have arrived, oldest first. It never waits.
- `Session::loss_saved() -> LossSaved` (decision 145): a flag any thread can read without a lock, set once the turn that finds the device lost has saved the open photo's edit and waited for its write. It is for a client that ends without reading the events, as the app's panic hook does. It says the turn ran, not that the write succeeded.
- Dropping the handle ends the session, in this order:
  1. The edit commands still queued apply, rendering nothing. They stop at one that opens another photo or closes this one: `Close`, a `Selection` command that leaves it out or a `Previous` that opens another. One among them naming photos is a batch, as in a turn.
  2. The edit is saved.
  3. A batch on several photos still to end (a style's, a copied edit's, a rating's or the Metadata fields'), sent then or earlier, is carried out on every photo it names. The end waits for it, unless the client cancelled its job (`CancelJob`) or took it back then.
     - A take-back is an `UndoBatch`, or an Undo or Redo crossing the batch, among the commands still queued.
     - It moves the batch on the open photo as in a turn. An `UndoBatch` takes a rating or Metadata fields back there from the record the batch kept, where a later change to its edit means its own Undo no longer moves them.
     - It stops the batch on the others as `CancelJob` would. The end starts no move of a batch, so it reaches no photo it had not reached, and a photo its job wrote already keeps it.
  4. A batch's take-back or put-back still running is cancelled. A take-back or put-back of fields still queued behind another job is first taken on the open photo from the record the batch kept, as its job's route would take it live.
  5. Then the jobs end, as the control's shutdown ends them.

The app sends commands from its frame and drains in `App::logic`, its `wake` `egui::Context::request_repaint`. The app reaches its session through a trait of its own, `SessionLink` (decision 120). It holds the four calls the app's frame makes: `send`, `sender`, `events` and `values_due` (the number of the last command sent that a `Values` reports after). So the app's tests run its frame on a recorded session, and the engine's handle does not change. The CLI runs the same session in-process: `apertrust-cli export` sends `Export` and waits on a channel its `wake` sends to, printing each photo's result as the job reports it (`crates/cli/src/export.rs`, `export_in_session`).

### Numbers and batches

- **Numbers.** Commands are numbered in the order sent, 1 for the first, by `Session::send` and every `Sender` on one counter. The engine thread counts them in the same order, since one channel carries them, each queued under the lock its number is taken under. Events name the commands they include or answer ([events.md](events.md#numbers)).
- **Batches coalesce commands** (decision 17). The engine thread waits for a command, then takes every other that has arrived, and applies them in order as one batch. A folder's listing chunk that arrives after a command of the batch ends it: the chunk is applied first next turn, and the commands sent after it wait with it. A batch sends one `Values` after its commands on the edit, failed or not. It renders one `Frame`, none where the frame shown, at Fit or zoomed past it, is already the one its plans would render, as a drag of Crop's frame leaves it ([engine.md](engine.md#a-render-end-to-end)). So a fast drag renders only its latest value, and a client's pending value is replaced by the engine's either way. Nothing else merges commands: each is applied, and each refusal reported.
- **Commands on the edit.** Every command acts on the open photo's edit except these: `Open`, `Close`, `Resize`, `View` (decision 99), `FreeMemory` (decision 122), `Scopes`, `WarpInterpolator` (decision 123), `LowerSlowDrags` (decision 132), `MoveGeometryDrags` (decision 181), `ToneMapper` (decision 142), `Readouts` (decision 19). The rest of the exceptions are `Hide`, `ShowView` (decision 107), `PhotoMode`, `AutoAdjust` (decision 143), `CancelJob`, `RetryJob`, `Export`, `PreviewExport`, `Summarise`, `TextChoices`, `DownloadUpdate`, `Library`, `Selection`, `Rate`, `SetMetadata`, `RenameCopy` and `Cache` (`on_edit` in `session/protocol.rs`). A command on the edit ends a gesture under way (decision 42), except a change that goes on with it or takes it in, a `Step` refused as `DefaultSource` or `EmptyStep`, `RetrySave` and a `CancelGesture` naming another tool. It is followed by a `Values`. It is refused on a photo open for viewing only (decision 43). The exceptions are `DiscardHistory` on an edit view-only because of a `sidecar::Problem`, never a newer build's (decision 78), and an `ApplyStyle` naming photos, which skips a view-only active photo and changes the rest (below). It is also refused from an `Open` until its `Values { live: true }`, as `NotLive` (decision 77). It is refused rather than held, so `through` keeps counting what a report includes and a newer `Open` is never held behind it. A client that edits waits for `live`. `on_edit` names every command, so a new one, as `Samples` will be, does not compile until it is put on one side.
- **Access** (decision 108; [Access](#access)). Every command states what a client must be granted to send it, `Command::access()`, an `Access`: `View`, `EditOpenPhoto`, `Photos`, `Export` or `Organise`, five levels each including those before it, or `Person`, the person's own, never granted to an agent ([Commands](#commands) gives each command's). It reads the command alone, so where the session's state decides what a command does, the active picker's moves, `CancelJob` by its job's kind and `RetryJob` by the command it runs again, it takes the most it can do. A `Step` takes the most its commands need, at least `EditOpenPhoto`, so one holding `Reset` needs `Person`; `Rate`, `SetMetadata` and `ApplyStyle` take `Photos` where they name photos, which may not be open. Every command on the edit needs at least `EditOpenPhoto`. Nothing checks it until agents join the session; the match has no wildcard, so a new command, or a new picker, library, selection or cache command, does not compile until it states its access.
- **Gestures.** A gesture is the `SetControl { done: false }` changes on one tool, of one source and note. They merge into one change on the `done: true` that ends them, or on a `Step` of their source and note writing their tool. A change of another source or note on the tool ends the gesture as a step of its own. Only a completed change saves the edit. `CancelGesture` takes a gesture back ([engine.md](engine.md#session-and-threads)). Another command on the edit that ends a gesture makes the gesture a step of its own first, as its own release refused does. Planned (decision 108), an agent's command on the edit is refused instead, `GestureUnderway`, while another client's gesture is under way ([Gestures](#gestures)). A client's quick completed changes to one control, or one preset row, may merge into the step before them, timed from when the client sent them, as darktable's undo merges a widget's ([history.md](history.md#merging-consecutive-changes)), so one `Undo` takes them all back.
- **Refusals.** A value out of range or of the wrong kind (decision 21) is refused whole, the command changing nothing, and reported as `SessionError::Refused` with the command's number. So is a value out of the range its tool's values give (decision 30), or an option the photo does not list (decision 30). `SetTool` is the exception for a number outside its range, which it brings inside and takes (decision 106). A `Step` of source `Default` and one holding nothing are refused as `DefaultSource` and `EmptyStep` in any state, before `NotLive` and `ViewOnly`.

### Commands

`Command` today. Each is described more fully on the session's side in [engine.md](engine.md#session-and-threads), and the export's in [engine.md](engine.md#export-jobs).

| Command | What it does | On the edit | Access |
| --- | --- | --- | --- |
| `Open(path)` | Opens a raw with the edit saved beside it, saving and closing the photo before it, in three stages (decision 77): `OpenPreview`, the opening photo's picture; `Opened` and `Values { live: false }` before the decode; then `Values { live: true }` and the first `Frame`, or `Failed(Open { open, .. })`, which may follow `Opened`. A newer `Open` cancels the older one's job ([events.md](events.md#a-photo-opening)) | no | `Photos` |
| `Close` | Closes the photo open, as File › Close does, and cancels the open under way: its edit saved first where anything in it is not on disk, reported `Saved` or failed as any write is, and nothing else sent of it but `Rated` where a command before it in the turn changed its rating; with none open, nothing. A client drops the photo's events whose `open` is below this command's number ([events.md](events.md#numbers)) | no | `Photos` |
| `Resize { width, height }` | The most physical pixels the photo may be shown in; renders again if it changed | no | `Person` |
| `FreeMemory` | Frees the GPU memory the engine can render again, as a client leaves the screen or is short of memory, the app on Android as it leaves the screen and on a low-memory warning (decision 122; [engine.md](engine.md#freeing-memory)): the open photo's zoomed detail, and its viewport pipeline's buffers, its edit cache, cache points and whole-image results among them, but the raw stage's output and the compiled kernels. Last in its turn, after the frames the turn renders, the fitted frame that follows the detail included; renders nothing and sends nothing, the frame shown staying in its display buffers, which a client draws again; the next render builds what was freed again from the raw stage's output. It ends no gesture, a batch of it alone or beside a gesture's changes counting as the gesture's, so a detail a drag left pending stays pending; it starts the edited thumbnail the photo owes before the pipeline goes, and leaves the edit, the view and the jobs as they are; with no photo live, nothing | no | `Person` |
| `View(View { scale, centre })` | The zoom and its centre (decision 99; [engine.md](engine.md#the-zoomed-view)): `scale` a `ViewScale`, `Small` (half of Fit, the fitted frame drawn at half), `Fit`, `Fill` or `Factor(f32)`, 1.0 being 100%, one photo pixel per physical pixel, a factor clamped to Fit and 16, one not finite or not above 0 Fit; `centre` in the photo's coordinates, 0 to 1, clamped so the view never passes the photo's edges. View state, as `Resize` is: one per session, shared by every client of it, the last `View` any client sends winning, within a batch too; it ends no gesture, makes no step, writes nothing and sends no `Values`; one of the view the session holds, which a client sends again as a drag moves the photo's extent, moves nothing, so it ends neither decision 16's held scale nor a pending detail; and is taken while the photo opens and while it is open for viewing only; kept across photos, its centre clamped to each, the clamp kept once that photo is live and not before, so a photo that fails to open leaves the view as asked, and the photo after a live one carries the centre the session holds as it is left, clamped at its latest placement, a live `Resize` or crop after the last `View` included, and mapped through its turns, a `View` in the batch that leaves the photo, never placed on it, going on as asked; a turn or a flip of the photo maps it onto the same point of the scene, as a client maps its own centre (`apertrust_engine::view::reoriented`). Answered by the `View` fact ([events.md](events.md#the-events-the-session-sends)) where it or its placement changed. `apertrust_engine::view::place(extent, bounds, &view)` places it, the client and the session alike. At Fit and Small the frame is the whole photo at the fitted scale, or during a slow slider drag at a lower scale (decision 132), and a `View` between them renders nothing, but while a drag's frame is held or lowered, which the `View` settles at the fitted scale. Past Fit the frame is the visible region from the detail pipeline at the zoom's scale, at most 1, with the fitted frame as `Frame::overview`, but during a gesture whose change would rerun a whole-image round of the detail, the fitted frame alone, marked `Frame::detail_pending`, the detail following the gesture's end, its cancel or any other command that keeps the photo open; outside a gesture, a change that reruns a round sends an interim frame first, the detail with its overview, pending too, and the exact frame after it; a `View` at the region's scale inside it renders nothing, but for a pending detail, which it renders unless it is the view the session holds, sent again during a gesture, and one that moves the region or changes the scale renders the detail alone. Where the detail cannot render (an operation or a region its plan refuses, or no memory for its buffers) the `View` is refused with `SessionError::Zoom`, before the batch's facts, and the frame stays at Fit; the view is the session's all the same; the refusal planned to go (decision 116) | no | `Person` |
| `SetControl { tool, control, value, done }` | Sets a tool's control, or a lossless view's coordinate (decision 2), which keeps it; its tool's follow writes in the same change (decision 27); `done` on a gesture's last change, which saves; a text control's, the follow writes its operation gives for the name it now holds (`Operation::text_chosen`, decision 171), each parameter as the control that maps it, in the same change; zoomed past Fit, a batch of nothing but a gesture's changes that would rerun a whole-image round renders the fitted frame alone, the detail pending until the gesture ends, its cancel or another command in a later batch, `Scopes` among them (decision 99) | yes | `EditOpenPhoto` |
| `SetControls { tool, values }` | Sets several of a tool's controls as one change, each kept, as a typed aspect writes Crop's two terms, a worked field its controls or a tool's action its writes: each value refused as `SetControl` refuses it, a number's range the one the tool's values give once all are written, all or none; then the tool's follow writes run once over every control it moved (decision 27), leaving out those to the controls it set but the followed control's declared fallback (decision 126); a view's coordinate refused as a control the tool lacks; one step of the tool, which saves | yes | `EditOpenPhoto` |
| `Compute { tool, compute }` | Decision 107: a tool's `Compute` end item run by the session, the tone equalizer's Fit zones first: the tool's pure `ProcessingTool::apply` works out its writes from the current reading of each of its readouts (decision 19), what operations compute that the end item reads (`ComputeEnd::computed`, decision 87), worked out for the edit as it stands on the photo's own context, and the tool's values, applied as the `SetControls` of them, one change and one step of the tool. Refused for a tool the session lacks (`UnknownTool`), a compute its tool does not declare or has not built (`UnknownCompute`; one a tool's auto adjust names, `AutoAdjust::Compute`, is declared, so it runs here too, decision 147), and where no reading is current, as after a command on the edit earlier in its batch, or the tool works out nothing from it (`NotComputed`) | yes | `EditOpenPhoto` |
| `TextChoices { tool, control, typed }` | Decision 171: what a tool's text control chooses from, as Lens Correction's cameras and lenses, asked for only when a client shows them, since they come to about 100 KB. The session finds the parameter through the control's one mapping row, which maps it as it is, and asks the operation's `text_choices` with the parameters the edit renders, its defaults for the photo where the tool is off, and `typed`, the name typed so far. Answered in this command's number by `Event::TextChoices { command, tool, control, choices }`, `choices` the matches for the photo and every choice, or `all` a typed name's matches, or the operation's `Unavailable`, as without lensfun's database. Changes nothing and ends no gesture. Refused for a tool the session lacks (`UnknownTool`), a control it lacks (`UnknownControl`), one with no choices (`NoTextChoices`) and with no photo open (`NoPhoto`). Choosing one is a `SetControl` | no | `View` |
| `AutoAdjust { tools }` | Decision 143: each tool's auto adjust, each entry a tool and its pickers' settings, run in pipeline order, each measured on the render with the earlier ones' writes, a `Pick` read as `PhotoMode(Once)` reads its picker over its default area, a `Compute` (decision 147) its tool turned on as `Once` turns it on, its readouts asked for the run whether or not the client asked (its own asks and readings untouched) and, once each reading is current, handed to its `apply`, its writes held for the run's one change, a tool whose readings give nothing to write, or whose readings never come, left as it was, turned off again where the run turned it on, and told as `Event::Notice` `auto-adjust-skipped` with the tool and its reason (as is a tool not ready), a tool with none, one not ready and one whose picker cannot start skipped, but one whose exclusion hands back for its picker's reason first writes the other tool's option, as White Balance's sets Colour Calibration's Light to From White Balance in the handed-over state, a step of that tool in the batch (a `Compute` measured first, its hand-back written with its writes or not at all, decision 156); each tool asked whether it is ready with the readings of its readouts current as its turn comes; two exclusive tools both named both run; one change of source Auto, a step of each tool it writes in one batch, never merged, none where nothing changes, answered by its save or, with nothing written, by the edit reported held. A picker turned on or off or a move through the history before its last reading arrives ends it, what it wrote so far its change, the tool being measured and those after it dropped; a command on the edit ends it so too, but a picked tool still applies its reading, as a step of its own, and a compute not yet worked out is dropped, its tool put back; a pick refused ends it, the earlier tools' writes one step, the rest dropped, the command answered `Refused`. Refused as `Once` is: `NotLive`, `ViewOnly`, `Hidden`, `Pickers`, and for a tool the session lacks or a setting none of its pickers reads. The wand sends it with one tool, the Toolbar's Auto adjust with the checked ones | no, though its picks write the edit | `EditOpenPhoto` |
| `ResetControl { tool, control }` | A control, or a coordinate, back to its default for the photo, no longer kept | yes | `EditOpenPhoto` |
| `ResetTool { tool }` | Every control of a tool back to its default, a switched tool off and one on by default on, or off where its photo sets it off by default (decisions 32 and 115; planned, 174), but for the controls the tool's reset keeps at their values, unmarked, as Dynamic Range's `method` (`ProcessingTool::reset_keeps`, decision 142): the header's reset | yes | `EditOpenPhoto` |
| `SetTool { tool, values }` | A tool's values become exactly `values` as one change, as a preset, a style or an applied edit sets them (decision 106): each control `values` holds takes its value and its mark, every other back to its default, unmarked; a tool that is not always on on or off as `values` says, off holding its values and marks (decisions 32 and 115). Refused as `SetControl` is, for an unknown tool or control (`UnknownTool`, `UnknownControl`), a value of another kind, a value other than its default for a control that is not ported (`NotPorted`) or an option the photo does not list (`NotListed`); a number outside its range brought inside, as a saved edit's is. No follow writes, as `ApplyPreset`'s; one step of the tool. `sidecar::tool_values` turns a file's tool entry into `values`, or says why it is parked (`Parked`) | yes | `EditOpenPhoto` |
| `Enable { tool, on }` | Decision 115: a tool turned on, with the values it kept and darktable's defaults for the rest, or off, keeping its values and marks, a switched one then rendering nothing and one on by default, as Exposure, leaving its operations out of the plan, White Balance's too, coefficients 1 and no late correction; one step of the tool, toggles of one tool in a row merged into one whatever the times and dropped where it ends where it began ([history.md](history.md#merging-consecutive-changes)); a tool so already, as `ToolState::enabled` reports it, changes nothing, so `on: false` on a tool the history leaves not applied changes nothing and `on: true` there is one step of the tool; refused for a tool the session lacks (`UnknownTool`) and an always-on tool (`AlwaysOn`); turns its tool's picker off; allowed in a `Step`. `ToolState::always_on` says whether the tool is always on for the photo, and `ToolState::edited` whether a control is off its default for the photo, the tool on or off. The header's rocker sends it, and so do `tool-<tool>-enable` and the History tab's rocker ([gui.md](gui.md#a-tools-on-state)) | yes | `EditOpenPhoto` |
| `CancelGesture { tool }` | Puts the tool back as before the gesture's first `done: false` change, with no history step (decision 42) | yes | `EditOpenPhoto` |
| `Keep { tool, control, kept }` | Keeps or releases a control, leaving its value | yes | `EditOpenPhoto` |
| `ApplyPreset { tool, preset, option }` | Applies a preset row's option as one change (decision 2) | yes | `EditOpenPhoto` |
| `Set { operation, param, value, instance }` | A parameter no tool owns, of an operation an unedited photo runs; `instance` 0 where left out and refused at any other, `EditError::Instance` (decision 140); leaves the protocol before the first release | yes | `EditOpenPhoto` |
| `Reset` | The whole edit back to nothing, as one history step noted `history-reset`, holding every tool it reset, switched tools off and tools on by default on, but those their photo sets off by default (decisions 32, 78 and 115; planned, 174) | yes | `Person` |
| `Undo` | Takes back the newest undo record, one change's steps added, a batch's whole, the steps they dropped coming back; with none, as after reopening, moves the end back over the step before it and its batch, which the next `Redo` reverses, never over a new photo's default steps; a change not yet a step is made one first; answered by `History` (decision 78; [history.md](history.md#behaviour)) | yes | `Photos` |
| `Redo` | Puts back the newest record `Undo` took back; with none, moves the end forward over the next step and its batch, which the next `Undo` reverses; the `History` fact before it names the steps it would put back from outside the log in `held`, so a client names them ([history.md](history.md#the-history-event)) | yes | `Photos` |
| `GoTo { step }` | Moves the end just after a step, one inside a batch among them, or to Original with `None`, as a click on a step in the History tab; the later steps stay until the next change drops them, the default steps among them, but for the steps of modules darktable has on by default with no step up to the end, which it keeps, moved below it; Exposure, Colour Calibration and Dynamic Range, the tools darktable's workflow applies, are not applied while no step up to the end holds them, so a change there leaves them so but where it touches them (decision 78); `Undo` takes it back, and after it a change, bringing the dropped steps back; a step not in the log refused, `UnknownStep`; the end where it is already changes nothing | yes | `Person` |
| `Compress { up_to }` | Compress History, darktable's compress (decision 78), at the end, or with `up_to` at that step, the end first just after it in the same undo record, a step not in the log refused (`UnknownStep`), as `GoTo`'s is: among the steps up to the end, each tool's last kept as it was, a default step among them, one whose entry is empty dropped but a default step and the last step of a tool darktable's workflow applies; every step after the end dropped, the default ones among them; no step made, the end the last step kept, so what the photo shows at the end does not change, with `up_to` once the end is at that step, which the photo then shows; at end 0 every step dropped and the default steps given again; `Undo` puts the log back, `Redo` compresses it again; one that changes nothing records nothing ([history.md](history.md#behaviour)) | yes | `Person` |
| `Truncate { after }` | darktable's Ctrl-click on compress: the person's steps after the end, or after `after`, the end then just after it, dropped, the rest kept as they are, the default steps after the end dropped too, as `Compress` otherwise | yes | `Person` |
| `DiscardHistory` | Discard History, darktable's discard: going to Original and then `Compress`, one undo record; the photo given its default steps again, the file holding no step until the first change. On a photo view-only because of a `sidecar::Problem`, the one command taken: a fresh log of a new photo's default steps and a step of each tool the edit holds as read, sharing a batch, noted `history-discard`, what could not be read dropped with the old log, `Opened` sent again, editable; refused on a newer build's edit, `ViewOnly` | yes, and on an edit view-only for a `sidecar::Problem` | `Person` |
| `Step { source, note, commands }` | Several commands on the edit, only `SetControl`, `SetControls`, `ResetControl`, `ResetTool`, `SetTool`, `Enable`, `Keep`, `ApplyPreset`, `Set` and `Reset`, as one change of that source and note, a history step of each tool it writes, in the order written, sharing a batch id, which one `Undo` takes back, applied in order, all or none: one refused refuses the whole, `InStep { index, error }`, any other command inside `NotInStep`; the source `Default` refused, `DefaultSource`, and a `Step` holding nothing, `EmptyStep`, both before the gesture under way is touched; it takes in the gesture under way on a tool it writes when its source and note are the gesture's, one source per gesture, and a `Step` refused begins none; a `Step` of gesture changes alone, whatever tools they write, goes on with or begins the gesture of its last change's tool ([history.md](history.md#commands)) | yes | the most its commands need, at least `EditOpenPhoto` |
| `ApplyStyle { name, file, mode, tools, photos }` | Decision 106: a style applied as one change of source Style, `Reset` first for `StyleMode::Replace`, then each tool's values as `SetTool` sets them, a step of each in the command's batch, one step's too (decision 109); the style put at the top of the edit's list of styles applied with each tool's state before and after it, the list a part of the log, so Undo puts the list back as it was before, a newly applied style off it and a re-applied one back to its earlier place; not allowed in a `Step`, `NotInStep`; on the active photo alone, or, with `photos`, on each photo it names as one batch, the others by a job (decision 109, [below](#commands-planned)); a batch still to end as the session ends, sent then or earlier, is carried out on every photo it names before the session ends, unless the client cancelled its job (`CancelJob`); an `UndoBatch`, or an Undo or Redo crossing it, sent then moves it on the open photo as in a turn and stops it on the others as `CancelJob` would | yes | `EditOpenPhoto`; `Photos` where it names photos |
| `ApplyEdit { from, tools, photos }` | Decisions 106 and 109: an edit copied from the photo `from`, the app's Apply Edit, applied as `ApplyStyle` applies a style in Append mode: each tool's values as `SetTool` sets them, all or none, a step of each in the command's batch, one step's too, source Style, noted `history-applied-from` with `from`'s file name; it has no name, file or mode, and the list of styles applied stays as it was; not allowed in a `Step`, `NotInStep`; `photos` as `ApplyStyle`'s, the session's end too, the others by an `apply-edit` job ([below](#commands-planned)) | yes | `EditOpenPhoto`; `Photos` where it names photos |
| `UndoBatch { batch }` | Decision 109: the notice's Undo of a batch on several photos, from any photo: on each of its photos what Undo would do there for it, the active one by its own Undo once live, the others by an `undo-batch` job moving their ends back, an active photo still opening among them, never refused `NotLive`, each routed as the batch's job routes it, any other batch still to reach the active photo applied to it first, a batch whose job still runs cancelled first, a photo changed since kept and named; a batch the session no longer remembers, of the latest 64, refused, `UnknownBatch`. `Undo` and `Redo` on the active photo cross such a batch on all its photos the same way. | yes | `Photos` |
| `ClearStyle { name, file }` | Decisions 106 and 109: the item of the list that is the style `name` from `file`, by its file where either is a built-in's, else by its name; each tool the style set that still holds its state after it put back to its state before, the style taken off the list, one change of source Style noted `history-clear-style`; a tool changed since keeps its value; refused, `UnknownStyle`, where no item of the list is that style; not allowed in a `Step` | yes | `EditOpenPhoto` |
| `Rate { photos, change }` | Decision 110: the rating, reject or a colour label set, `RatingChange::Stars(n)` (0 to 5, the reject taken back), `Rejected(bool)` (the stars kept beneath it), `Label { label, on }` (0 red to 4 purple) or `ClearLabels`, the value given, never a toggle, so a script's command means one thing; each changed field the photo's current value with its clock in its `.apxmp`, never a history step, the log written as the file holds it, so a photo only rated keeps no default step and stays unedited. `photos` empty, or naming the active photo alone, for the active photo; naming others, one batch on all of them (decision 109): the active photo at once, the others by a quiet `UserForeground` job of kind `rate` reading no raw, written over the file as read, a photo with no sidecar given one with darktable's fields copied in, a raw not on the disk skipped, `Event::Batch` and `Rated` as each lands, `UndoBatch` taking it back where the fields still hold the values the batch left; for the active photo alone, refused with none open (`NoPhoto`, or `NotLive` while one opens before its values) and on a photo open for viewing only; allowed before it is live. Answered by `Rating` and `Rated` where it changed the rating and `History` for Undo's words; no `Values`. Sent as the client drops its handle, the active photo's is set and saved as an edit's change is, and a batch naming others is one as in a turn, refused whole while the photo opens; a batch of it still to end as the session ends, sent then or earlier, is carried out on every photo it names before the session ends, unless the client cancelled its job (`CancelJob`); an `UndoBatch`, or an Undo or Redo crossing it, sent then moves it on the open photo as in a turn and stops it on the others as `CancelJob` would. `Undo` takes it back, a quick repeat of one key within the merge times merged; `Reset`, `Compress`, `Truncate` and `DiscardHistory` leave it | no | `EditOpenPhoto`; `Photos` where it names photos |
| `SetMetadata { photos, fields, values }` | Decision 110: the Metadata tool's fields of the open copy of each photo `photos` names, or of the active photo where it names none, each named by its property's qualified name (`dc:title`, `apertrust_library::fields::FIELDS`) with what was typed, made a value by its kind: trimmed, a language alternative's `x-default` with its other languages kept, a list split at `;`, `True` or `False`, an XMP date; `None` or empty clears it. Each changed field the photo's current value with its clock in its `.apxmp`, never a history step, the log written as the file holds it, so a photo only titled stays unedited; several fields one change. Refused whole for a field none of `FIELDS` is, or the rating's (`UnknownField`), and for a value its field cannot hold (`FieldValue`), and as `Rate` is with no photo or one open for viewing only; allowed before it is live. Answered by `Metadata` and `History` for Undo's words (`Move::Metadata`), one that changes nothing by `Saved` with no write; no `Values`. Sent as the client drops its handle, the active photo's is set and saved as an edit's change is, and a batch naming others is one as in a turn, refused whole while the photo opens; a batch of it still to end as the session ends, sent then or earlier, is carried out on every photo it names before the session ends, unless the client cancelled its job (`CancelJob`); an `UndoBatch`, or an Undo or Redo crossing it, sent then moves it on the open photo as in a turn and stops it on the others as `CancelJob` would. `Undo` takes it back, a commit of the same fields again within the merge times merged; `Reset`, `Compress`, `Truncate` and `DiscardHistory` leave it. Naming another photo, each by its absolute path as `Selection::photos` names it, it is one batch, as `Rate`'s (decision 109): refused whole first for a field or a value as above, and while the active photo opens; the active photo at once, skipped and named where it is view-only; the others by a quiet, cancellable `set-metadata` job on `UserForeground`, in the queue of `apply-style`'s, reading each sidecar through the edit writer and no raw, a photo with no sidecar given one with darktable's fields copied in, each field's clock the batch's wall time after the photo's latest, written over the file as read; `Batch`'s `Changed` and `Ended`, its `what` `Batched::Metadata` with the properties; `UndoBatch`, or Undo on the active photo, takes it back on every photo whose field still holds the batch's value and clock. `values`, each field's value as it is (a `FieldValue`), never typed again, sets what a client chose from the values several photos hold, a list's item holding "; " kept whole; a value of another kind refused (`FieldValue`, `TypedError::WrongKind`) | no | `EditOpenPhoto`; `Photos` where it names photos |
| `RenameCopy { name }` | Decision 110: the open copy's name, `name` on one line and trimmed, an empty one clearing it, its `apertrust:name` with its clock, as `SetMetadata` sets a field; `Undo` names it `Move::CopyName` | no | `EditOpenPhoto` |
| `Scopes(graphs)` | What the scopes count of each frame, or nothing with `None` (decision 19) | no | `Person` |
| `Readouts(asked)` | The readouts a client shows, by tool, each a `ReadoutId { tool, readout }` one of `ProcessingDefinition::readouts`, a tool's over several instances read at its input whatever tab is shown (decision 140), replacing the last ask, empty for none (decision 19; [engine.md](engine.md#readouts)): each counted at its operation while its key changes and sent as `Event::Readout`, one already current sent again; one its tool does not declare refused (`UnknownReadout`), the rest taken | no | `Person` |
| `WarpInterpolator(choice)` | The warp interpolator setting, `processing.warp_interpolator`, as it applies at once (decision 123; [engine.md](engine.md#interpolation)): every plan's image context takes it from then on, the viewport's, an export's asked for after it, a thumbnail's and a still's; a change renders the open photo's frame again, re-planned, the edit cache starting again at the first warp; the same, nothing. The edit does not store it | no | `Organise` |
| `LowerSlowDrags(on)` | The setting `engine.lower_slow_drags` (decision 132; [engine.md](engine.md#the-live-frame-in-bounded-submissions)), as it applies at once: off, no slider drag from the next one on renders at a lower scale, a drag under way keeping its own; on, a slow one may. Renders nothing; the edit does not store it | no | `Organise` |
| `MoveGeometryDrags(on)` | The setting `engine.move_geometry_drags` (decision 181; [engine.md](engine.md#geometry)), as it applies at once: on, a geometry drag's steps place the last frame sent (`Event::Moved`) and the drag is never lowered; off, none is placed from the next step on. Renders nothing; the edit does not store it | no | `Organise` |
| `ToneMapper(method)` | The setting `engine.tone_mapper`, the Default tone mapper (decisions 33 and 142; [settings.md](settings.md)), as it applies to the next photo: the method Dynamic Range starts on in a photo with no edit, recorded in its default steps. An edit already made, the open one among them, keeps its own. Renders nothing; the edit does not store it. A render of a photo with no edit kept on another method is not that photo's thumbnail: the photo is rendered again when it is next live | no | `Organise` |
| `Hide { tool, hidden }` | For H's planned peek, view only; no client sends it yet, the History tab's rocker sending `Enable`: the live frame shows the tool as if it were reset, off where switched, its operations out of the plan as an off tool's, and at its defaults where every photo runs it, its operation kept, until `hidden` is false, the photo closes or another opens; view state, no step, nothing written, no export, still or thumbnail changed, taken on a photo opening or open for viewing only; answered by `Values`, `ToolState::hidden`, and a `Frame` where it changed; while a tool is hidden, a tool's picker on measures and applies nothing, its reading, and the answer that reading owes a command, waiting until all are shown, `PhotoMode(Settings)` answered at once, its settings kept and nothing applied, and `PhotoMode(On)` for a tool's picker refused at once, `Hidden`; a tool the session lacks refused, `UnknownTool` (decision 78; [history.md](history.md#commands)) | no | `Person` |
| `ShowView(Option<ViewRef { tool, view }>)` | Decision 107: a tool's view on the photo in place of the render, the View end item's, or with `None` none, one across the edit ([Views](#views)); view state, no step, nothing written, no export, still or thumbnail changed; answered by `Values`, `ToolState::view`, and a `Frame` where it changed; with no photo open, nothing. Refused for a tool the session lacks (`UnknownTool`), a view the tool does not declare (`UnknownView`), and one of a tool that is off or hidden (`ViewOff`) | no | `Person` |
| `PhotoMode(PhotoModeCommand::On { mode, area, keys, settings, channel })` | Turns a photo mode on, the one on before it off, whatever their kinds (decision 124; [Photo modes](#photo-modes)), sent in `Event::PhotoMode`. **A picker** (Pick) starts at its last point or area this session, else darktable's default, the photo's centre or 2 % to 98 % of it; answered by `Event::Picker` once it is measured. The Colour picker's, `PhotoModeRef::ColourPicker`, works on a photo open for viewing only. A tool's, `PhotoModeRef::Tool { tool, mode }`, turns its tool on, a change of the edit, makes its operation the edited instance and has its first reading applied through the tool's pick as a completed change; `settings` are the settings its pickers read, `channel` the channel tab the tool shows; refused on a photo open for viewing only, `ViewOnly`, while `Hide` hides a tool from the view, `Hidden` (decision 78), for a setting none of its pickers reads, `UnknownSetting`, for a picker its tool says cannot start with the settings sent, `NotReady`, as Exposure's toward a reference with none set (`ProcessingTool::picker_ready`, decision 88), and before the photo is live, `NotLive` (decision 79; [pickers.md](pickers.md#commands)). **An Adjust photo mode** (`PhotoModeRef::Tool` naming one of the tool's `adjust`) is taken with or without a photo, on one open for viewing only too, and kept across photos; one that reads turns its tool on where it is off, as a picker's does, on a live photo that takes a pick, one step of source Auto (decision 139); while it is on the live frame's plans alone give its operation `ImageContext::photo_mode` with its view, the frame rendered again where that operation is in the shown edit, Freehand rotation's `uncropped` showing Rotate and Perspective's photo uncropped, answered by `Values` and a `Frame`; `area`, `settings` or `channel` with it refused, `NotPick`. A photo mode no tool declares is refused, `UnknownPhotoMode` | no, though a tool's picker writes the edit | `Person` |
| `PhotoMode(Point { at, done, keys })`, `PhotoMode(Area { from, to, done, keys })` | The active picker's point, or its area from one corner to the other, in the photo's coordinates clamped to 0 to 1, which it then measures; the frame shown measured again where nothing renders, and a tool's picker at its operation by a sample-only render, the reading applied, a drag's `done: false` steps one change its release completes; refused with no picker on, `NoPicker`, with an Adjust photo mode on, `NotPick`, but a `Point` with one that reads, and a `Point` for an area picker or an `Area` for a point picker, `OneKind` (decision 105). With an Adjust photo mode on that reads (decision 139), a `Point` is the point it fixes, view state kept in the original image's coordinates, measured as below; refused with no photo open, `NotLive` | no | `Person` |
| `PhotoMode(Pointer { at })` | Decision 139: the pointer over the photo for the Adjust photo mode on that reads, in the photo's coordinates clamped to 0 to 1, `None` as it leaves the photo, and none kept with no photo open; its place kept in the photo's coordinates, mapped back into the original image's through the live frame's geometries each turn it is measured, so an edit or a history move that changes them, an undo of a crop, reads what is now under a pointer held still, and measured after the turn's commands, no step, nothing written, no frame but after `FreeMemory`, where the frame that builds the pipeline again is rendered to read it (decision 122); refused with no such mode on, `NoGesture` | no | `Person` |
| `PhotoMode(Switch)`, `PhotoMode(Reset)` | For a picker with both kinds, point to area or back, each at its last place, darktable's Ctrl-click on the photo; and the kind measured back to its default; a tool's picker's reading applied as a completed change; refused with no picker on, `NoPicker`, with an Adjust photo mode on, `NotPick`, and `Switch` for a picker that takes one kind, `OneKind` (decision 105) | no | `Person` |
| `PhotoMode(Settings { tool, settings })` | The settings `tool`'s pickers read, kept, and the tool's latest reading measured, darktable's `picked_color`, applied again as a completed change where its picker reads one of them; refused for a setting none reads, `UnknownSetting`, and a pick refused turns the tool's picker off; settings that leave the tool's picker on not ready turn it off, applying nothing (`NotReady`'s rule, decision 88) | no | `Person` |
| `PhotoMode(Channel { channel })` | The channel tab the active picker's tool shows, kept for its next pick, applying nothing; with no picker on, nothing | no | `Person` |
| `PhotoMode(Off)` | The photo mode on off, `Event::PhotoMode` with none; a picker's also `Event::Picker` with no reading, through this command, its places kept for its next `On`, a pick's change under way completed; an Adjust photo mode's view leaving the plans, the frame rendered again where it changed; with none on, nothing. The session also turns a picker off as another photo opens or the photo closes, and a tool's as a command on the edit changes its tool, unless it is darktable's keep-active; an Adjust photo mode only `Off` and another `On` end (decision 124) | no | `Person` |
| `PhotoMode(Gesture { gesture, done })` | A gesture of the Adjust photo mode on, `PhotoGesture::Drag { from, to, secondary, keys, border }` first, its points 0 to 1 across the photo as the viewport shows it with the photo mode on, `keys` the keys held at the press, `Keys { shift, command }`, `command` Ctrl or Cmd on the Mac (decision 105), each false where a client leaves them out, `border` how near a frame's corner or edge a press grabs it, darktable's 30 points in the photo's shares at the zoom pressed at, 0 where left out, which the session gives the tool in its operation's input's shares (`photo_modes::frame_grab`); the session maps the points to the photo mode's operation's input and output, a drag's press once as it begins, keeps the keys its first step carried for the whole drag, as darktable keeps `shift_hold` and `ctrl_hold` from the press to the release, and applies what the tool's pure `ProcessingTool::gesture` writes, worked from the tool's values as the drag began, together, each checked against the others' new values, a drag's `done: false` steps one change its release completes, one step of source You, merging with the change before it as any control's change does; refused with no photo mode on that takes it, `NoGesture`, and as a picker's moves are, `NotLive`, `ViewOnly` and `Hidden` (decision 124). `PhotoGesture::Scroll { at, steps, size }` (decision 139), notches over the photo or ↑ ↓, `size` `Normal`, `Coarse` or `Fine`, at the pointer `at`, or with `None` at the fixed place, refused with none; worked by the tool from the reading at its place, waiting for that reading where it is not current; each one completed change whose target is the photo mode, so a run of them is one step; while the tool is off it turns the tool on and writes no band | no, though it writes the edit | `Person` |
| `PhotoMode(Once { mode, region, keys, settings, channel })` | A one-shot pick, for scripts, the MCP and assistants (decisions 79 and 104; the app sends it from a one-shot picker's button over the whole photo, `Picker::once`, its picker cursors sending `On`): the tool's picker on for one reading of `region`, in the photo's coordinates, an area read as sent and a point as darktable's click reads it, an area picker reading the area a press there starts; its pick applied and the picker off again, its tool's turning on and the pick's writes one completed change of source Auto and one step, which never merges, or none where neither changes anything; the picker's own point and area untouched; a picker on turned off first and an Adjust photo mode on left on, the pick never on itself nor told in `Event::PhotoMode`; answered by `Saved` as `On` is; refused with `On`'s reasons, the Colour picker's picker as `UnknownPhotoMode` and an Adjust photo mode as `NotPick` ([pickers.md](pickers.md#a-one-shot-pick)) | no, though it writes the edit | `EditOpenPhoto` |
| `CancelJob { job }` | Cancels a job with a progress; refused for one that cannot be cancelled (decision 57) | no | `Organise` |
| `RetryJob { job }` | Runs what a failed job offered to try again, once, as if sent now, its `Added` naming this command and the job it `retries`; refused for one with no retry kept, `NotRetryable` (decision 72) | no | `Organise` |
| `Export { photos, settings, places }` | An export job, one at a time, its `Added` naming this command (decision 56) | no | `Export` |
| `PreviewExport { photos, settings, places }` | Export's lines (`focus`, the photo they give in full: the window's active photo, or the first photo exported where the active one is left out; planned with the preview of the whole selection), answered by `ExportPreview`; the preview before it is cancelled | no | `Export` |
| `Summarise { photos }` | The Metadata tool's summary of several photos (decision 110), any of the collection's as `Selection` names them, answered by `Summary`: a `UserForeground` job with no progress, which reads the facts of the photos the session has none of yet, each photo's once (`Shot::read`) on a thread of its own, kept in the selection's collection for the next summary, answering as it reads, at most every 250 ms, the rows not read yet `Waiting`, then once all are; a later `Summarise` cancels it at once, a read blocked on a share that does not answer left to its thread, the facts read by then kept and the thread's last once its read returns; a photo the collection lacks counts as one with no facts | no | `View` |
| `DownloadUpdate { url, size, sha256, destination }` | A newer version's package for the app to install (decision 149): the file the app's verified version list pins, downloaded by base's downloader into `destination`, its folder made where it is missing, by a cancellable `UserForeground` job of kind `update`, "Downloading the update", its progress the file's bytes and its `Added` naming this command; a file of another size or SHA-256 refused and deleted. Answered by `UpdateDownload { open, result }`, the path or why not in the downloader's words, a failure also ending the job with its cause; a cancel answers nothing and keeps the partial file. The app installs it ([packaging.md](packaging.md#the-macos-apps-updates)) | no | `Person` |
| `Cache(CacheCommand::Limit(limit))` | The disk cache's limit as `cache.limited` and `cache.limit` now give it: lowered or turned on, an eviction, a `SystemBackground` job with no progress, unless one is queued or running, which takes it in; raised or turned off, none; with no cache, nothing (decision 76) | no | `Organise` |
| `Cache(CacheCommand::Sizes)` | The disk cache's sizes, answered by `Event::Cache`: at once with what the session's handle counts, once a walk has run, then by a `SystemBackground` walk with no progress, one at a time, which counts what other processes did; with no cache, `CacheEvent::NoCache`; a walk that fails, `Failed(CacheWalk { command, .. })` ([cache.md](cache.md#through-the-session)) | no | `View` |
| `Cache(CacheCommand::Clear { kind })` | A limited kind's entries removed: a cancellable `UserBackground` job of kind `cache-clear`, its progress as `Event::Job`, `Added` naming this command, `Event::Cache` sent again as it ends; refused for a kept kind (`CacheKept`), for a kind a Clear is clearing already (`CacheClearing`) and with no cache (`NoCache`) | no | `Organise` |
| `Library(LibraryCommand::Open(Source::Folder(path)))` | Opens a folder: a cancellable `UserBackground` job, its progress as `Event::Job`, `Added` naming this command, what it finds as `Event::Library` naming it too ([events.md](events.md#the-librarys-events)); the reading of the folder before it is cancelled. A folder outside the tree, or the tree's root again, starts the tree's walk, a `SystemBackground` job with no progress whose `LibraryEvent::Walked` batches name this command, cancelling the walk before it. Opens no photo | no | `Photos` |
| `Library(LibraryCommand::Close)` | Cancels the folder's reading and the tree's walk, and answers `LibraryEvent::Closed` naming this command | no | `Photos` |
| `Library(LibraryCommand::Open(Source::Photos(paths)))` | The photos opened alone ([library.md](library.md#one-photo)), in the order opened: the selection's collection ([The selection](#the-selection)). Closes the folder open as `Close` does; nothing is read but each photo's sidecar, by a `SystemBackground` job with no progress, as a listing reads it, the next open or close cancelling it, each photo's rating told as its sidecar is read, `LibraryEvent::PhotoRating { open, path, rating }` in this command's number. Opens no photo | no | `Photos` |
| `Library(LibraryCommand::Thumbnails { photos, size })` | The open folder's photos' thumbnails, by file name, at most `size` pixels on their longer side, the first the most wanted: a `SystemForeground` job each with no progress, deduplicated by photo and size, the newest asked first, each answered by `LibraryEvent::Thumbnail` naming the folder's open ([events.md](events.md#the-librarys-events)); a new open or a close cancels those not yet sent; nothing with no folder open | no | `View` |
| `Library(LibraryCommand::PhotoThumbnails { paths, size })` | The thumbnails of photos opened alone, by path, as `Thumbnails` serves a folder's: from each photo's own file or the cache, its folder never listed, whatever is open, deduplicated by the latest open or close, the path and the size, each answered by `LibraryEvent::PhotoThumbnail` naming its path and the latest `Open` or `Close`; the next `Open` or `Close` cancels those not yet sent | no | `View` |
| `Library(LibraryCommand::Subfolders { folder })` | The subfolders of a folder inside the tree's root, the first folder opened, kept while each later `Open` lies inside it, as Collections opens it: a cancellable `UserBackground` job with no progress, answered by `LibraryEvent::SubfoldersOf` naming the folder's open, or why it could not be listed; a folder outside that root is refused; a new open or a close cancels it; nothing with no folder open | no | `View` |
| `Library(LibraryCommand::RawThumbnails(raw))` | From which size a photo with no edit, and no render made from it live of the raw as it is (`thumbnails::Origin::Opened`, its stamp the raw's and its method the Default tone mapper's; one of a raw changed since, or on another method, is judged by the rule), shows a render of its raw rather than the camera's embedded picture, the setting `library.raw_thumbnails_from`, for the thumbnails and opening pictures asked for from then on; answered by nothing | no | `Organise` |
| `Library(LibraryCommand::ListSource { source, include_subfolders, base_folder, default_folder, places })` | Import's source listed (decision 85; [library.md](library.md#import-in-folder-mode)), whatever folder is open: a cancellable `UserBackground` job of kind `import-source` with no progress, a card's `DCIM` whole where the source is on a card, else the folder, raws only, nothing written on it, answered by `SourceListed` chunks then `SourceTaken`, or `SourceFailed`, naming this command, then checked against the trees of `base_folder` and `default_folder`, the patterns as the settings hold them, expanded from the client's `places`: `SourceChecked`, its check 1; the next `ListSource` cancels it | no | `Photos` |
| `Library(LibraryCommand::CancelListing { listing })` | Cancels the latest listing of Import's source and its check where `listing` names it, as the Import sheet closes: they send nothing more | no | `Photos` |
| `Library(LibraryCommand::CheckSource { listing, base_folder, default_folder, places })` | The latest listing checked again against these trees, as Folder changes: its next check, a `UserBackground` job with no progress once the listing is done, the check before cancelled, answered by `SourceChecked` in the listing's number | no | `Photos` |
| `Library(LibraryCommand::SourceThumbnails { listing, photos, size })` | The latest listing's photos' thumbnails, by their paths under the folder listed, as `Thumbnails` serves a folder's: `SystemForeground` jobs, from the cache by fingerprint or each photo's own file, whatever folder is open, each a `Thumbnail` in the listing's number naming the path asked; a path that is absolute or holds a `..` is refused; the next listing or a `CancelListing` cancels those not yet sent | no | `Photos` |
| `Library(LibraryCommand::ListVolumes)` | The cards and drives mounted, for Import's Source: a `UserBackground` job with no progress, answered by `Volumes`, which carries no number | no | `Photos` |
| `Library(LibraryCommand::WatchCards { base_folder, default_folder, places })` | Watches for a card coming in (decision 85; [library.md](library.md#import-in-folder-mode)): the volumes read every 3 s on a thread of its own, each card in counted for its photos not imported before against these trees, as `ListSource` checks, by a `SystemBackground` job with no progress, answered by `CardIn` as each count ends and `CardOut` as a card goes, its count cancelled, both with no number; the next `WatchCards` replaces it, every card in told again and one gone since the watch before told out | no | `Photos` |
| `Library(LibraryCommand::StopWatchingCards)` | Ends the watch, its counts cancelled: nothing more is told of the cards | no | `Photos` |
| `Library(LibraryCommand::PreviewImport { photos, settings })` | Where each of the source's checked photos would go and what stands in the way (decision 85; [library.md](library.md#import-in-folder-mode)): a `UserForeground` job of kind `import preview` with no progress, as Export's preview, the one before cancelled, answered by `ImportPreview` naming this command; nothing written or made | no | `Photos` |
| `Library(LibraryCommand::Import { photos, settings })` | The checked photos copied into their destination (decision 85; [library.md](library.md#import-in-folder-mode)): a cancellable `UserForeground` job of kind `import`, its progress as `Event::Job`, `Added` naming this command, each photo it reaches told by `Imported` naming it too; one that had photos fail or not reached offers Try again, unless it was cancelled or refused before any photo | no | `Organise` |
| `Library(LibraryCommand::LookUpSamples { release })` | The sample photos' release, the one `release` names or the build's, looked up from its own downloads, its zip's SHA-256 from its `SHA256SUMS` and its size from a `HEAD` (decision 129; [library.md](library.md#the-sample-photos)): a `UserForeground` job with no progress, off the session's thread, which shows nowhere; answered by `SamplesRelease` with the release, or `SamplesFailed` with why, naming this command | no | `Organise` |
| `Library(LibraryCommand::GetSamples { release, parent, replace })` | The sample photos, `release` as `LookUpSamples` answered it, its number, size and SHA-256, the zip's address the session's own from the number, got into `parent`, the Pictures folder, the folder there already answered at once unless `replace`, which moves each file of the release over the file of the same path in it and leaves the others (decision 129; [library.md](library.md#the-sample-photos)): a cancellable `UserForeground` job of kind `samples`, its progress as `Event::Job`, `Added` naming this command, its destination the folder; answered by `SamplesGot` with the folder, there already or downloaded, checked against the release's size and SHA-256 and unpacked, or `SamplesFailed` with why, naming this command; a cancel answers nothing | no | `Organise` |
| `Library(LibraryCommand::SourceSubfolders { folder })` | A place's subfolders, for the Import tool's Folders tree, as `Subfolders` lists the open folder's but whatever folder is open: a cancellable `UserBackground` job with no progress, answered by `SubfoldersOf` naming this command; refused for a relative folder or one with a `..`; a second ask for the folder or a `CancelListing` cancels it | no | `Photos` |
| `Selection(SelectionCommand::Set(photos))` | These photos in place of the selection (decision 37; [The selection](#the-selection)); the active photo closes unless it is among them | no | `Photos` |
| `Selection(Add(photo))`, `Selection(Remove(photo))` | A photo added to the selection, or taken out, the active photo closing should it be the one taken out; one selected already, or not selected, nothing | no | `Photos` |
| `Selection(Range { to, order })` | The photos from the active photo to `to` in `order`, the client's sort of the collection, in place of the selection, the active photo staying, as a Shift-click selects them; with no active photo, or where `order` lacks the active photo or `to`, as an order sent before the listing brought `to`, `to` alone with the active photo; a photo of `order` not in the collection passed over | no | `Photos` |
| `Selection(All)`, `Selection(Clear)` | Select All, every photo of the collection, the active photo staying; Select None, which closes the active photo | no | `Photos` |
| `Selection(Invert)` | The collection's photos not selected, in place of the selection: the active photo, selected before, closes | no | `Photos` |
| `Selection(Unedited)` | The collection's photos with no edit, in place of the selection, by the edit state the Browser's pencil and its Edited sort read: the folder's reading's, the open photo's as its edit stands then, a change earlier in the same batch included, though no `Values` has said so yet, and a photo closed as its sidecar holds it, which the edit writer classifies after its last write, so a change whose write failed or a panic dropped counts for nothing; one open for viewing only, one a newer Apertrust wrote, or whose sidecar cannot be read, counts as edited; the active photo closes unless it is among them | no | `Photos` |
| `Selection(Previous)` | The selection as it stood just before its last change, its photos and its active photo, which opens as `Open` opens one where it is not the photo open, numbered by this command, or closes where there was none; the selection it replaces becomes the earlier one, so a second goes forward again (decision 90; [The selection](#the-selection)). Always answered by a `Selection`, though nothing changed; refused with no earlier selection, `NoPreviousSelection`, changing nothing | no | `Photos` |

`places` are the person's folders and name, which the client passes since the engine reads no platform folder (decision 43). `LibraryCommand` and what its events carry are `apertrust_library::ops`'s, re-exported as `session::library`. `RetrySave`, a client's Try again after a failed write ([engine.md](engine.md#session-and-threads)), needs `EditOpenPhoto`, and `UndoBatch` ([Commands planned](#commands-planned)) `Photos`. A command planned takes its access as it lands, the match asking for it: `Samples` `View`, unless a pick from it writes the edit, decided with it; `CacheCommand::Remove` `Organise`, as Move to…, Copy to…, Rename, Delete and Import… are. One more variant, `Test`, carries the tests' own commands, `TestCommand`'s `Synthetic` and `Hold…` ones, with no value outside the engine's tests: `Organise`, the top level granted, so none is the loosest case.

#### Photo modes

A photo mode is a way of working on the photo, of one of three kinds (decision 124): **Pick**, a picker measuring the photo ([pickers.md](pickers.md)); **Adjust**, a tool's controls on the photo, taking gestures and possibly changing what the viewport shows, as Freehand rotation; **Mask**, a layer's mask drawn (planned, [layers.md](layers.md)). One is on per session, view state never in the edit, through one command family:

```rust
pub enum PhotoModeRef {
    /// A picker or an Adjust photo mode the tool declares, by the tool's id and the mode's.
    Tool { tool: &'static str, mode: &'static str },
    /// The Colour picker's own picker.
    ColourPicker,
    // Planned with layers: Mask { layer, shape },
}

/// Fact::PhotoMode: the photo mode on, or none.
pub struct PhotoModeOn {
    pub mode: PhotoModeRef,
    pub kind: PhotoModeKind, // Pick, Adjust; Mask planned with layers
    /// An Adjust photo mode's controls on the photo, 0 to 1 across the photo as the viewport
    /// shows it; none for a picker.
    pub marks: Vec<Mark>,
    /// Decision 139: an Adjust photo mode that reads, its places and what was read there;
    /// none for any other.
    pub reading: Option<ModeReading>,
}

/// Decision 139.
pub struct ModeReading {
    /// As `Frame::through` counts them: every command applied when the newest reading that
    /// arrived was counted, 0 before the first.
    pub through: u64,
    /// The pointer's place while it is over the photo, and the point a click fixed.
    pub pointer: Option<PlaceReading>,
    pub fixed: Option<PlaceReading>,
    /// The tool's readouts that show the reading (`ReadoutDef::mode`), of the place shown,
    /// the pointer's, else the fixed one's (`ModeReading::shown`), their dash while nothing
    /// is read.
    pub readouts: Vec<ReadoutState>,
}

pub struct PlaceReading {
    pub at: [f32; 2], // the point, as drawn, in the photo's coordinates
    /// In the readout's unit, PlaceStats { mean }; none until read at this place,
    /// while the tool is off, or where the place misses the image.
    pub stats: Option<PlaceStats>,
}

/// One control on the photo: its shape, drawn as which kind of mark, whether a drag
/// pressed on it takes hold of it, and the words in an outline's centre.
pub struct Mark {
    pub shape: Shape, // Line([[f32; 2]; 2]), Outline(Vec<[f32; 2]>), Point([f32; 2]), or Pointer, at the live pointer
    pub style: Style, // Normal; Crop, the area outside it shaded; Frame, a crop's, with handles; Tone and Pin
    pub grabs: bool,
    pub label: Option<MarkLabel>, // none where a client leaves it out
    pub tones: Option<Tones>, // Tones { before, after } in EV, which Tone and Pin draw
}

/// Words a client draws in an outline's centre, one line each: a message id of the app's
/// and its numbers, which the client translates and writes in its locale.
pub struct MarkLabel {
    pub lines: Vec<MarkWords>, // MarkWords { id: String, args: Vec<(String, f32)> }
}
```

- **`On` and `Off`** for every kind; the Pick kind's moves, `Point`, `Area`, `Switch`, `Reset`, `Settings`, `Channel` and `Once`, as the table above has them; `Gesture` for the Adjust kind, and later the Mask kind.
- **An Adjust photo mode that reads** (decision 139): `Pointer` and `Point` are its places.
  - `Point`'s is kept by the session in the original image's coordinates, as a picker's point. `Pointer`'s is kept in the photo's, and mapped back through the live frame's geometries each turn it is measured. So an edit or a history move that changes them reads what is now under the pointer with no new `Pointer`.
  - `Area` is refused (`NotPick`). A drag fixes nothing, and is mapped through the live frame's geometries into its operation's input.
  - Both places are dropped as another photo opens and as the mode turns off or another turns on.
  - Its tool's readout is the session's own ask, measured there at its operation in the viewport. It is measured by the render that runs it where its key changed or, where a place moved with no edit, by one sample-only render after the turn's commands, however many moves the turn held.
  - The readings go out in the fact as they arrive: a place's reading only while it was counted at that place and its operation is planned, none while its tool is off.
  - `Gesture`'s `Scroll` writes from them, waiting for its place's reading where it is not current. The readouts of the tool's line that show them go out with them (`ModeReading::readouts`), and its tool's marks at its places with the fact's marks.
- **`Event::PhotoMode { through, on }`** is sent as a photo mode turns on or off, whatever turned it off, and as its marks or its reading change; a client follows it for what is on. `Event::Picker` carries a picker's readings alone ([pickers.md](pickers.md#events)).
- **What ends one,** by kind:
  - every kind: `Off` and another `On`;
  - a picker also as another photo opens or its tool changes by anything but its picks;
  - an Adjust photo mode nothing else, kept across photos and with no photo open;
  - a mask's, planned, as another photo opens or its layer is removed.
- **Built:**
  - the commands under these names;
  - `On` and `Off` for an Adjust photo mode with its view in the viewport's plans, and `NotPick`;
  - `Gesture` with `NoGesture`;
  - a reading mode's `Pointer` and `Point`;
  - the fact with its marks and its `ModeReading`.
  - The app follows the fact for every kind, draws an Adjust photo mode's marks and sends its gestures, and a reading mode's `Pointer` as the pointer moves over the photo or leaves it.

#### Views

A tool's `View` end item shows on the photo, in place of the render, what one of its controls acts on, as the tone equalizer's Show zones shows its zones (decision 107, rule 6). One view is on across the edit, view state as `Hide` is:

- **`Command::ShowView(Some(ViewRef { tool, view, checkerboard }))`** turns it on, any other off; `ShowView(None)` turns it off. `checkerboard` is the client's, from its theme. A view laying the render over one draws it, as Colour Balance's Show eyes. It is two sRGB colours and a square's side in the pipe's pixels: darktable's white, 0.18 grey and 8 where a client sends none. A client follows `ToolState::view`, the view on of each tool, `None` for every other.
- **What the frame shows:** the view's operation, `ViewEnd::operation`, lists it in `Manifest::views`; the live frame's plans alone carry it as `ImageContext::view`, which the operation's `prepare` reads. For a view shown alone (`ViewDef::alone`), the tone equalizer's zones, the planner leaves out the operations after it but those that move pixels, as darktable's passthrough does; Colour Balance's ranges, laid over the checkerboard, the rest of the pipe renders, as darktable's does. Exports, stills and thumbnails never see it.
- **What ends it:** `ShowView(None)` or another view; its tool turned off, reset or hidden, checked as each batch ends; another photo opening, or the photo closing. The app's Esc, Select's key, sends `ShowView(None)`.
- **While one is on,** a tool's picker measures and applies nothing, as while a tool is hidden: the frame is not the edit's.
  - The scopes and the Colour picker stay on the edit, as darktable's histogram does, its preview pipe never showing the mask.
  - They read the edit's own frame: the live frame's plan without the view at its size. The session renders it beside the view's only while they read a frame, reading the live pipeline's cache points in place. It keeps it while that plan's output stays the same. The view ending renders nothing more.
  - The app marks no clipping on the view's frame, its toggles kept for the edit's.
- **Built:**
  - the command, the fact, the tone equalizer's view `zones` and Colour Balance's `shadows`, `mid_tones` and `highlights`;
  - the app draws the eye at the line's end, or as a slider's quad, lit while on. It sends its theme's checkerboard, and draws a label naming the view at the photo's top-left corner.

#### The selection

The selection and the active photo are the session's (decision 37; [gui.md](gui.md#selection-and-the-active-photo)), so a script reads and sets them with the commands the app sends, `Command::Selection(SelectionCommand)`, as the Browser's gestures do, and hears them as one fact, `Event::Selection` ([events.md](events.md#the-selection)).

- **The collection** is the folder open or the photos opened alone:
  - **The folder open,** as its reading lists it, each chunk taken after the commands sent before it and before those after.
  - **The photos opened alone,** `Source::Photos`, in the order given, each told by its absolute path. `Unedited` reads their sidecars as a background job reads them. It never waits for those reads, so a photo whose sidecar is still being read is not known as unedited and is left out, but for the open photo, read by its edit as it stands.
  - Photos opened alone again replace them, and a folder opened replaces them. With neither, the collection is empty, and the selection holds the active photo alone.
- **A photo named** by `Set`, `Add` or `Range`'s `to` must be one of the collection's or the active photo; any other refuses the command, `NotInCollection { photo }`, and the selection is as it was. `Remove` of such a photo, and one in `Range`'s `order`, are passed over.
- **A photo is known by its path made absolute,** as the client spelled it, with no disk asked: a listed photo as its folder's path joined with its name. Another spelling of the same file, through `..` or a link, names another photo, so a client names photos as the listing does.
- **The active photo** is the photo open or opening. `Open` of a photo outside the selection selects it alone; of a selected one keeps the selection.
- **The selection holds the active photo:** a command whose result leaves it out closes it, as `Close` does, its edit saved. A client that knows its sort then opens the nearest selected photo, as the Browser's Ctrl-click does ([gui.md](gui.md#selection-and-the-active-photo), The pointer).
- **A folder listed again,** opened anew while it is open, keeps the selection by photo, told in the new spelling. It is the same folder under its path or another with the same absolute form (a relative path and the absolute one it names; not a link to it, which is another folder).
  - The photos its listing brings can be selected as they come. A photo of the folder opened before the listing brings it is one of the collection's too. A photo is dropped only once a listing is done without it, whatever a listing it replaced had brought.
  - Every command names the photos the selection tells.
  - A listing cancelled before it is done, as the jobs window's Cancel does, leaves the folder with no photo, as one that failed.
  - A cancel after the reading has claimed its last chunk changes nothing, as the Browser keeps the photos. The reading claims its last chunk or failure just before sending it, and that claim or a cancel, whichever comes first, stands, the other dropped.
  - Another folder, or a close, leaves the active photo selected alone.
- **One earlier selection** (decision 90), which `Previous` puts back: the photos selected and the active photo as they stood just before the last change of the photos selected, by any `Selection` command or an `Open` selecting a photo alone. Three things leave it: the active photo moving within the same photos, as an `Open` of a selected photo; a command that changes nothing; and a change from no photo selected and none active, as the first `Open`. `Previous` from an empty selection, after `Clear`, still swaps, so a second goes back to none. View state, never a history step nor saved. Photos no longer in the collection when it comes back are left out. Where the active photo is one, the nearest of those put back in the listing's order is active, the later of two as near, or none. An active photo opened alone outside the collection comes back. Another folder or photos opened alone, or a close, leave none; `Selection::previous` says whether there is one.
- **The sort** is the client's until the protocol carries it ([gui.md](gui.md#the-browser-bar)), so `Range` carries the client's order of the collection; the session works the range out from it.

### Commands planned

- **`ImportDarktableEdit`** (decision 51; [roadmap](roadmap.md#importing-darktables-edits)): the open photo's darktable edit imported as one batch, source `Darktable`, noted "Imported from darktable", undone whole. Each module the gate cannot take is left out with its reason (`LeftOut`) and the rest imported. It is refused where the photo has no darktable history or an unreadable one, and while it is open for viewing only. The `Photo` fact's `darktable_edit` reports the result as a photo opens: none, `Imported(DarktableImport)`, `Offered(DarktableImport)` where the photo has an `.apxmp` or is open for viewing only, or `Unreadable`. A `DarktableImport` holds the tools set, the left-out modules with their reasons and the reordered ones. A photo with a darktable history and no `.apxmp` imports it by itself as it opens, unless open for viewing only.
- **A tool's action run by the session,** for scripts (decision 107), as `Compute` runs a compute. Until then a client runs one itself, as its writes, one `SetControls` ([gui.md](gui.md#line-rows-and-end-items)), by the availability `Values` reports with the tool's state ([events.md](events.md#the-events-the-session-sends)).
- **`Samples(SamplesCommand)`,** the stored samples, answered by the `Samples` fact (decision 79; [pickers.md](pickers.md#through-the-session)).
- **`Show(cells)`,** the cells on screen, each a photo id and a size, with commands naming photos by id, the selection and the active photo the session's (decision 37).
- **The library's commands,** `Command::Library(LibraryCommand)` (decision 54). `LibraryCommand`, about forty commands in the end, is layer 4 of the library's API, served by the session from `apertrust-library`.
  - The long ones run as jobs of the session's control on darktable's queues: a folder's reading on `UserBackground`; thumbnails on `SystemForeground`; Move to…, Copy to…, Rename, Delete and Import… on `UserForeground`. Each call into a folder tree runs on that tree's queue (decisions 53 and 57).
  - Built (see [Commands](#commands)):
    - the first five, `Open(Source::Folder)` and `Open(Source::Photos)`, `Close`, `Thumbnails`, `PhotoThumbnails` and `Subfolders`;
    - Import's (decision 85): its reading before a copy, `ListSource`, `CancelListing`, `CheckSource`, `SourceThumbnails`, `ListVolumes`, `SourceSubfolders` and `PreviewImport`, the copy, `Import`, and a card coming in watched for, `WatchCards` and `StopWatchingCards`;
    - the sample photos, `LookUpSamples` and `GetSamples` (decision 129).
  - `Show` and `Page` are planned. Meanwhile the client keeps the photos listed and asks for the thumbnails of the cells it draws.
  - Clients see `PhotoRef`, `Target` and `Rules`, never the library's lower layers ([library.md](library.md#planned)). Its events are `Event::Library(LibraryEvent)` ([events.md](events.md#lower-crates-report-through-an-observer)).
- **A kept index removed,** `CacheCommand::Remove { index }`, with the library's step 23 (decisions 76 and 101): a `cache-clear` job as Clear's, skipping an index another process has open, and `Event::Cache` listing each kept index. The cache's types are `apertrust-base`'s `cache`, as the jobs' are its `jobs`.
- **`Sync`** and the handshake, for remote clients ([below](#remote-clients)).
- **For agents** (decision 108; [Agents](#agents)): `Render { size, region }`, a still for the client that asks, of its own topic; `Step`'s `seen`, the `through` the client last saw, refused as `Stale` when the open photo's edit changed after it, or another photo opened after it; `PhotoMode(Once)`'s source and note, Assistant and the request's, from an agent; the refusals `GestureUnderway`, `NotOwnChange`, `NoAccess { needs }` and `PhotoModeInUse`.
- **Masks and layers,** later phases.

### Transports

- **In process,** built: the app and the CLI, as above.
- **IPC, WebSocket or WebTransport,** later: `apertrust-cli serve` for web clients on a home server (`apertrust-server`; [architecture.md](architecture.md#programs)). The engine is the same; only the transport differs. The same server may later, if asked, sync the desktop app's photos (decision 71), through the library's storage protocol, not this one ([library.md](library.md#a-server)).
- **A local channel,** Phase 6: `apertrust-mcp` joining the running app's session, the remote protocol's first client, over a named pipe on Windows, an abstract socket on Linux and a socket in the per-user temporary folder on macOS, each only the user's own (decision 108; [The local channel](#the-local-channel)).
- **MCP,** Phase 6: `apertrust-mcp`, a program of its own, speaks MCP over stdio through `rmcp` and the session protocol on the local channel, a thin adapter between them; the app never speaks MCP and has no HTTP endpoint. Its MCP tools are generated from the tools' definitions and `LibraryCommand`'s schema, off until the person allows them and read-only unless writes are allowed (principle 8; decisions 54 and 108).

### Web, tablets and remote access

Planned (decision 58). The web browser is a remote client of a native engine, and an Android tablet runs the engine itself on its own GPU, in the app's process (decision 122); [gui.md](gui.md#why-egui) holds why the desktop and the web browser share one egui interface.

**Web mode** (decision 58). Desktop and web browser share mouse, keyboard and a large screen, so they share the UI. Two pieces are pluggable: the engine connection (in-process on the desktop, remote over WebSocket or WebTransport on the web) and the viewport's source (a GPU display buffer on the desktop, decision 17; streamed frames on the web). The remote engine on a GPU machine gives full native performance and full AI models.

**Why there is no in-browser processing.** It faces:

- uneven WebGPU on Linux (as of September 2026, Chrome enables it only on Intel Gen12+ and recent NVIDIA, Firefox not at all);
- memory and buffer limits that force tiling;
- cross-origin isolation for threads;
- smaller AI models through ONNX Runtime Web.

The engine always runs natively, on the user's machine, a home server or an Android tablet (decision 122), and browsers connect to it on the local network or over the Internet.

**Remote access.** The main web use is a home server running the engine, reached from a browser or tablet at home or over the Internet. That adds requirements a local app does not have:

- Authentication and encrypted transport (HTTPS, secure WebSocket or WebTransport over TLS). Access through a VPN is the recommended default for Internet use, rather than exposing the server directly.
- Bandwidth-aware frame streaming: compressed frames at reduced resolution while dragging sliders, full quality when idle. Wide-gamut and HDR frames need a codec that keeps them.
- The photo library lives on the server; the client only browses and edits it.

**Touch** comes with the mobile phase, after Phase 3 (decisions 1 and 94). On tablets it is Touch mode of the one interface. Its tabs, tools, actions and session commands are the same as Standard's, and Touch changes sizes, spacing and gestures, with three named layout adaptations ([gui.md](gui.md#touch-mode)). A phone's layout is a later, separate design. A tablet's app reaches the engine it runs through the session protocol, in-process, as the desktop app does (decision 122).

### Remote clients

Planned (decision 59), with MCP, its first client (decision 108):

- **Per connection, notices are queued** in order, to a bound, 1024 to start with. **Facts are coalesced by topic:** a later fact replaces the queued one of its topic and takes its place after the notices before it, so the order guarantees still hold ([events.md](events.md#order-and-delivery)). A frame or a still is encoded only while none is in flight to that client.
- **A connection that overflows its notices is closed as lagged.** Its client reconnects and syncs; the engine never waits for it.
- **`Command::Sync`** sends the current facts and the open folder's listing again, as to a client joining late.
- **Versioning:** `Hello { protocol, client }` and `Welcome { protocol, build }`, with one protocol number, raised only by a change a client cannot ignore. New variants and fields with defaults keep it, and a client ignores what it does not know.
- **Encoding:** commands and events as JSON tagged by `type`, built ([Where it lives](#where-it-lives)).
  - An enum with data is adjacently tagged, its variant's name as `type` and its content as `data` (`{"type":"Open","data":"/photos/a.cr3"}`, `{"type":"Reset"}`, `{"type":"Library","data":{"type":"Close"}}`).
  - A unit-only enum is its variant's name (`"You"`).
  - Fields and variants are named as in the code, and unknown fields are ignored.
  - Step and batch ids are 16 hex digits, as `.apxmp` writes them, since a random 64-bit number would lose its last digits in a JavaScript client. Job ids, clocks and command numbers stay numbers.
  - Frames and stills as binary messages, planned.
- **Numbers** stay one sequence across connections, assigned as a command enters the inbox, each connection learning its own from the acknowledgement.
- **Client identity** (decision 108): every connection, the app's in-process handle among them, has a `ClientId`, and each command is tagged with it as it enters the inbox. A refusal goes to the client whose command it names.
- **Per-client facts** (decision 108): a client's renders, scopes readings, readouts, stored samples and Export's preview are facts of its own topic, keyed by its `ClientId` and sent to it alone, extending decision 90's rule for `ExportPreview`. `Sync` sends the shared facts and the client's own.

### Agents

Planned for Phase 6 with MCP, but for 108.1 ([Tests](#tests)), 108.2 ([Access](#access)) and the headless slice ([The headless slice](#the-headless-slice)), built (decision 108). An agent reaches the person's session through `apertrust-mcp`, so the person sees its edits live, in the same history, and can undo them.

```mermaid
sequenceDiagram
    participant C as MCP client
    participant M as apertrust-mcp
    participant A as apertrust
    participant P as The person
    C->>M: launches it; a tool call over stdio
    M->>A: connect on the local channel; Hello with its name and the access it asks
    A->>P: the approval sheet: name, access
    P-->>A: Allow
    A-->>M: Welcome
    M->>A: Step of source Assistant, its note, seen
    A-->>M: Values and History with through, or a refusal
    M-->>C: the tool's result, with the new through
```

#### Where it runs

- **`apertrust-mcp`** is a program of its own, the binary of the `apertrust-mcp` crate. It speaks MCP over stdio through `rmcp`, its stdout JSON-RPC alone and its logs on stderr, and the session protocol on the local channel. There is no `apertrust-cli mcp`, and the app never speaks MCP.
- **With no app running,** each MCP tool answers "Apertrust isn't running; open it to edit live". With the folder's lock held and no channel to join, it answers "Apertrust has this folder open with assistants not allowed (Settings › Assistants), or another assistant has it open headless". That is the app running with assistants not allowed, or a headless run on the folder. The adapter tells the two apart by trying the user data folder's `instance.lock`, letting it go at once where it takes it.
- **`--headless`** starts a session of its own in the adapter's process, as `apertrust-cli export` does, never as a silent fallback. It holds `instance.lock` while it runs, so the app refuses to start on that folder meanwhile, with decision 89's refusal worded for an assistant, and it is refused itself on a folder the app holds. A run with its own `--user-data-dir` works beside the app.
- **`--access LEVEL`** names the level of access it asks for and the MCP tools it lists, `view` by default ([Access](#access)).

#### The headless slice

Built first, with no interface (decision 108; [crates.md](crates.md#apertrust-mcp)): `apertrust-mcp --headless`, a session of its own in its process holding the folder's `instance.lock`. The app started on that folder meanwhile is refused as decision 89 refuses a start whose holder does not answer the hand-off (on macOS, as a second start), not yet in words for an assistant. `--headless` is required until the live connection lands; without it the binary says that joining the running app is not built yet.

- **Two levels,** `--access view` and `--access edit`, `View` and `EditOpenPhoto`; Photos, Export and Organise come with their MCP tools.
- **Six MCP tools:** `list_tools`, `open_photo`, `get_state` and `render` at View; `edit` and `undo` at Edit the open photo. `list_tools` gives each processing tool's controls from its definition, each with a JSON Schema; `edit` is one `Step { source: Assistant, note }` with `seen`; `undo` takes back the run's own newest step alone. `get_state` and `render` give the open photo's notes in `notes` (decision 171), part of the result, never an error.
- **Its own session, its own view:** `open_photo` sends `Open` and `render` a `Resize` of the long edge asked, which need View here, the session being the adapter's alone. `undo` sends `Undo`, Edit the open photo here, as it reaches no other photo's batch. The adapter checks every command an MCP tool sends against the level through `Command::access()` with that narrowing, and keeps `Stale` and the run's own steps itself, until the session holds them with the remote side.

#### The local channel

A second endpoint beside decision 89's hand-off ([gui.md](gui.md#instances-and-windows)), with its own name and format version, bound by the app only while Allow assistants to connect is on, so with it off nothing listens. `<hash>` is the hand-off's.

| Platform | The channel | Who may connect |
| --- | --- | --- |
| Windows | `\\.\pipe\apertrust-mcp-<hash>`, created with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so the app's bind fails, binding nothing, where another process already holds the name, and with `PIPE_REJECT_REMOTE_CLIENTS` | A security descriptor for the current user alone; the app checks the client's token, and `apertrust-mcp` checks the server's user (`GetNamedPipeServerProcessId`) |
| Linux | The abstract socket `apertrust-mcp-<uid>-<hash>` | `SO_PEERCRED`, both ways |
| macOS | A Unix socket in the per-user temporary folder, `confstr(_CS_DARWIN_USER_TEMP_DIR)`, mode 0700, named by the hash | `getpeereid`, both ways; a stale file removed as the app binds when nothing answers on it |

- **Sandboxed Linux packages:** a Flatpak sits in a network namespace of its own, which an abstract socket does not cross, so there the channel is a socket file in a runtime folder both sides share, decided with the Flatpak. A strict Snap shares the host's network namespace. The name `apertrust-mcp-<uid>-<hash>` is not one it may bind, strict confinement allowing only names under its own prefix, as the hand-off's socket takes (decision 144). The channel there is decided with the MCP feature.
- **Limits:**
  - A message from the adapter over 4 MiB, or one that is not a protocol message, closes the connection. The app's stills to it are binary messages of the size `Render` asks, which the session caps.
  - No `Hello` within 5 s closes it.
  - An idle connection closes after 10 minutes with a notice saying so. The adapter reconnects on its next call. Its approval and its `ClientId` are kept for the app's run by a token the app gives it as it approves, held in its memory alone, so its own changes stay its own for Undo.
  - The adapter rate-limits every tool call, reads and renders as well as edits, as MCP's tools page requires of a server.
- **One agent connection at a time:** a second asks "Replace *name*?", naming the client connected, in the app. Client identity is per connection from the start, so several can be added later without changing it.

#### Shared and per client

| State | Shared or per client |
| --- | --- |
| The edit, its values and the history | Shared |
| The selection and the active photo | Shared: read under View, changed only under Photos |
| `View`, `Resize`, `Hide`, `ShowView`, `Scopes`, `FreeMemory` | The person's, acting on the one view every client shares: `Access::Person`, refused from an assistant's connection |
| Renders, scopes readings, readouts, stored samples, Export's preview | Per client ([Remote clients](#remote-clients)); a render through `Render { size, region }`, which MCP returns as an image |
| The photo mode on, the live picker among them | The person's: its `On`, `Off`, `Gesture`, `Point`, `Area`, `Switch`, `Reset`, `Settings` and `Channel` are `Access::Person`, whatever its kind (decision 124); an agent sends `PhotoMode(Once)` alone, refused as `PhotoModeInUse` while the person's photo mode is on, rather than turning it off, and straightens or crops by writing the controls in a `Step` |

#### Gestures

- **An agent's command is refused, `GestureUnderway`,** while another client's gesture is under way ([Numbers and batches](#numbers-and-batches)). This holds for:
  - its command on the edit;
  - its `PhotoMode(Once)`, which writes the edit;
  - any command of its that would close or replace the open photo (`Open`, `Close`, a `Selection` that leaves the active photo out or opens another).
  - The adapter retries for a few seconds, then tells the agent "the person is adjusting *tool*; try again", naming the tool.
- **The person's commands are never refused because of the agent:** the adapter sends edits as `Step`s alone, holding no `SetControl { done: false }`, each one completed change, so an agent never holds a gesture.
- **Gestures per client and per tool** come only if agents are often blocked in practice.

#### History

- **Each request that edits is one `Step { source: Assistant, note }`,** its note the agent's own words, a step of each tool it writes in one batch, one Undo for the request ([history.md](history.md#commands)). A one-shot pick is `PhotoMode(Once)` alone, which no `Step` holds. It is one Undo too, unless the person's command splits it ([pickers.md](pickers.md#a-one-shot-pick)). The session sets the source of every `Step` from an agent's connection to Assistant itself, whatever it sends, so no agent's change is recorded as the person's.
- **An Assistant step never merges,** unless Merge an assistant's quick changes is on, and then only with a step of the same client (`ClientId`) and note ([history.md](history.md#merging-consecutive-changes)).
- **An agent's `PhotoMode(Once)`** is a step of source Assistant with the request's note.
- **The agent undoes and redoes only its own newest change,** planned with MCP: today `Undo` and `Redo` are the session's, whoever sends them (decision 78). From an agent's connection they are refused, `NotOwnChange`, unless the newest done record, or for Redo the newest undone one, is that connection's Assistant step. `GoTo`, `Compress`, `Truncate`, `DiscardHistory` and `Reset` are `Access::Person`, refused from an assistant's connection. The person's Undo stays global and linear.

#### Access

Five levels, each including those above it, and a class for the person alone, `Access` in the code (not "scope", which names the Scopes tool's graphs). A connection asks one level in `Hello`. The person approves it in the app's own window, never through MCP elicitation. A remembered client at View or Edit the open photo, and a reconnect within the app's run, connect with no sheet. A command beyond the level is refused, `NoAccess { needs }`.

| `Access` | Commands |
| --- | --- |
| `View` | Reading: `Sync`, `Render`, the facts the session sends, `Summarise`, the library's thumbnails and subfolders, `Cache(Sizes)`; the default |
| `EditOpenPhoto` | Commands on the edit inside a `Step`, `PhotoMode(Once)`, `AutoAdjust` (decision 143), the open photo's rating, metadata, copy name and styles |
| `Photos` | `Open`, `Close`, `Selection`, the library's `Open` and `Close`, and Import's reading of a source, any folder as the library's `Open`, its `ListSource`, `CancelListing`, `CheckSource`, `SourceThumbnails`, `ListVolumes` and `SourceSubfolders`, its `PreviewImport`, and the watch for a card coming in, `WatchCards` and `StopWatchingCards`; edits of photos not open, `Rate`, `SetMetadata`, `ApplyStyle` and `ApplyEdit` naming photos, and `UndoBatch`; `Undo` and `Redo`, which move a batch on its other photos as they cross it (decision 109) |
| `Export` | `Export`, `PreviewExport`, allowed for the connection once granted; an export writes only new files, by the person's pattern |
| `Organise` | Move to…, Copy to…, Rename and Delete, each put to the person as a question before it runs, every time; the person's settings and files, Import's copy (`Library(Import)`), the sample photos' lookup and download (`Library(LookUpSamples)`, `Library(GetSamples)`), `Cache(Clear)`, `Cache(Limit)`, `Library(RawThumbnails)`, `WarpInterpolator`, `LowerSlowDrags`, `MoveGeometryDrags` and `ToneMapper`; `CancelJob` and `RetryJob`, the most they can stop or run again |
| `Person` | Never granted to an agent, at any level: `Resize`, `View`, `Scopes`, `Hide`, the `PhotoMode` commands of the photo mode on, of every kind (all but `Once`; decision 124), `GoTo`, `Compress`, `Truncate`, `DiscardHistory` and `Reset`, and `DownloadUpdate`, an app to install |

**`Command::access()`** (108.2, built, called by the headless MCP adapter through `access::needs`, not yet by the session) gives each command's class through an exhaustive match beside `on_edit`, so each new command states where it belongs ([Numbers and batches](#numbers-and-batches); [Commands](#commands) gives each command's). A command whose effect depends on the session's state takes the most it can do; the session may narrow it later. Each command inside a `Step` is checked against its own class, so a `Step` holding `Reset` is refused whole, `NoAccess { needs: Person }`, applying none of its commands. The Toolbar's assistant connection shows the access granted ([gui.md](gui.md#the-toolbar)). The app remembers a client by its self-declared name for View and Edit the open photo alone. A remembered client connects at that level with no sheet, in later runs of the app too, as does any process of the same account that sends the name, so no higher level is remembered ([settings.md](settings.md#the-settings-dialog), Settings › Assistants).

#### What the agent learns

- **Tools first.** `get_state` returns the open photo's values, the history's tail, the selection and `through`; every editing tool's result carries the new `through`.
- **The guard:** an editing call may carry the `through` the agent last saw, `Step`'s `seen`. It is refused as `Stale` when the open photo's edit changed after it, or another photo opened after it. The adapter words it "the photo has changed; read it again".
- **Resources later,** with `subscriptions/listen` and `notifications/resources/updated` ([MCP, revision 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/subscriptions)), once the major MCP clients forward them to the model.
- **MCP tools generated** from the tools' definitions and `LibraryCommand`'s schema, each with a real JSON Schema, grouped by level of access.

### What stays out

On purpose, so that the protocol stays one boundary:

- **Operations.** Clients name tools and controls; `Set` is the one operation-level command, and it leaves before the first release.
- **Engine state.** No client holds a reference into the session, a GPU object outside the in-process `Frame`, or a lock; widgets never touch engine state.
- **Files the client should read.** The engine opens no settings file or folder (decision 43): a client reads its settings and an export preset and sends their values.
- **A bus.** No subscriptions and no handlers run inside the engine on a client's behalf ([events.md](events.md#against-darktable)).
- **A second API.** The library has no API beside its commands here: no SQL or query language beyond darktable's rules, no traits with one implementation (decision 54).
- **History in the client.** Undo and history are the session's; a client asks for them and draws the `History` fact ([history.md](history.md)).
- **MCP in the app.** The protocol is the one boundary; `apertrust-mcp` turns MCP into it outside the app (decision 108).

### Tests

Built (decision 108, 108.1):

- `crates/engine/src/session/tests/protocol.rs` sends a sample of every command and event to JSON and back, and the text read back writes the same again, a command reading back equal. `Frame`'s GPU buffer and the tests' own commands are the exceptions.
- For each enum of commands or events, a match on every variant, with no wildcard, gives its index. The enums are `Command`, `Event`, the picker's, library's, selection's and cache's commands, the library's, job, export, batch and cache events, an exported photo's result and `SessionError`; no other. A new variant does not compile until it has an index, and the test fails until it has a sample.

Built too (108.2): `every_command_states_its_access` holds each command's access, by its content where that decides it, to the [Commands](#commands) table, a row of every variant of each enum of commands; `every_command_on_the_edit_needs_at_least_edit_open_photo` and `each_access_includes_those_before_it`.

Planned with the remote protocol:

- an encoded frame for remote clients;
- a JSON fixture for each variant, read and written byte for byte, so a change on the wire is deliberate;
- a client that syncs mid-session mirrors what a client there from the start mirrors;
- a slow connection closed as lagged while the live frame keeps its time.

The in-process side is held by the session's tests ([events.md](events.md#tests)).

### Open questions

- **Remote access:** which codec streams wide-gamut and HDR viewport frames efficiently over the Internet, and how does authentication work beyond VPN access?
