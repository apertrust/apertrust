# Events

## In short

The engine answers its clients with events: a photo opened, the values after a change, a frame to show, a job's progress, an edit saved, a failure. One event system serves every layer, the session, the jobs and the library, and each client has one place where events enter. There is no event bus. Nothing subscribes, and no code runs inside the code that caused an event. A client applies each event to its mirror of the engine's state at its next look, and draws from the mirror ([The idea](#the-idea)).

[Decision 59](decisions/0059-one-event-system.md) records the design, with the options considered. How a client sends commands, and how events travel to a client in another process, is the [session protocol](session-protocol.md).

### The rules a change keeps

- **Every event is a fact or a notice,** and `Event::topic()` says which. A fact states the whole current state of one topic and supersedes the earlier fact of that topic, so it never carries half a topic. A notice reports something that happened once, and a client takes in every one. A new variant must state its kind ([Facts and notices](#facts-and-notices)).
- **Numbers name commands.** `through`, `open` and `command` say which commands an event includes or answers. A client never compares arrival times, and it shows a value it has just sent until a `Values` includes that command ([Numbers](#numbers)).
- **One outbox, and no send blocks.** Every thread of the session sends through the one `Outbox`, whose channel is unbounded. No producer waits on a client, and no code keeps a channel or a `wake` of its own ([One outbox per session](#one-outbox-per-session), [No send blocks](#no-send-blocks)).
- **The order within a batch is fixed.** After a batch's `Opened` and `Failed` come its `Values`, `History`, `View` and `Frame`, then the scopes readings and the colour picker's. Across producers only the numbers order events ([Order and delivery](#order-and-delivery)).
- **An event carries what a client shows,** so no client asks again for each item. One event names many photos, a listing sends chunks, and progress comes at most every 0.5 s ([One event per change](#one-event-per-change)).
- **A photo is read-only until it is live.** A command on the edit from `Open` until `Values { live: true }` is refused as `NotLive`. A script waits for `live` before an edit ([A photo opening](#a-photo-opening)).
- **A crate below the engine knows nothing of `Event`.** It takes an observer closure, and the session wraps what it hears into an event ([Lower crates report through an observer](#lower-crates-report-through-an-observer)).
- **A refused command names itself** and changes nothing. Errors come in plain words ([Failures](#failures)).
- **A client drops what a replaced open sent,** by its `open` number, as the app's mirror does.
- **In process every event is delivered exactly once, in order.** Nothing is coalesced there ([Order and delivery](#order-and-delivery)).

### The main events

Every variant, with its numbers and its sender, is in [The events the session sends](#the-events-the-session-sends).

| Event | Kind | What it carries |
| --- | --- | --- |
| `OpenPreview` | fact | The opening photo's picture, until its first live frame (decision 77) |
| `Opened(Photo)` | notice | The photo's metadata from the raw and the sidecar, before the decode |
| `Values` | fact | Every tool's state, the unowned parameters, whether anything is edited, and `live` |
| `Frame` | fact | The display buffer to show, with its `place` in the output image |
| `Moved` | fact | Where a geometry drag's step places the last frame sent (decision 181) |
| `Scopes`, `Picker`, `PhotoMode` | fact | The scopes' reading, the colour picker's reading, the photo mode on and its marks |
| `History`, `View`, `Selection` | fact | The open photo's history, the session's one view and its placement, the selection and the active photo |
| `Rating`, `Metadata` | fact | The open photo's rating and its Metadata fields (decision 110) |
| `Saved { path, through }` | notice | The file holds the edit as it stood after `through` commands |
| `Job { event, command }` | fact or notice | A job's row: `Added` and `Ended` are notices, each other value a fact by job |
| `Library(LibraryEvent)` | notice | A folder opened and listed, thumbnails, Import's source, the tree's walk |
| `Cache(CacheEvent)` | fact | The disk cache's sizes (decision 76) |
| `Failed(SessionError)` | notice | An error in plain words |

### How an event travels

1. A producer builds the event: the engine thread, the edit writer, the job control's observer or a job's body.
2. `Outbox::send` puts it on the channel, and `Outbox::send_all` puts a batch on it in order. The outbox calls `wake` only when the client may not have looked since the last call, so a burst wakes the client once. The app makes `wake` `egui::Context::request_repaint`.
3. The client drains `Session::events()`, which never waits. In the app, `App::drain` runs first in `App::logic`.
4. `Mirror::apply(event) -> Vec<Reaction>` applies each event to the mirror. Panels draw from the mirror, and each `Reaction` is carried out once.

### Its code

- The session's side is in `crates/engine/src/session.rs`: `session/protocol.rs` holds the events, `session/outbox.rs` the outbox and `session/selection.rs` the selection's fact.
- Base's job events, `JobEvent`, are in `crates/base/src/jobs/progress.rs`.
- The library's events are in `crates/library/src/ops.rs`.
- The app's reducer is `crates/app/src/mirror.rs`, with `mirror/latest.rs` (a fact kept by its `through`) and `mirror/selection.rs`. The library's events in the app are `crates/app/src/folder.rs`, and the jobs' rows `crates/app/src/jobs.rs`.

### Built and planned

- **Built:**
  - the session's events, numbers and outbox, and the app's reducer;
  - the library's first events: a folder opened and listed, thumbnails, Import's source and the tree's walk;
  - a job's whole row as events (decision 72);
  - the selection's fact (decision 37), a photo opening in stages (decision 77) and the view's fact (decision 99);
  - the batch events (decision 109) and the events' round trip through JSON, every event but `Frame` (decision 108).
- **Planned:** `CollectionChanged`; notices for the user with `severity`, `key` and `photo`; the stored samples' `Samples`; the `View` fact to a client that syncs mid-session; the rest of the remote protocol ([What is planned](#what-is-planned)).

### Checking a change

- `cargo test -p apertrust-engine` runs the session's tests. In `session/tests/numbering.rs`, `every_event_states_whether_it_is_a_fact_or_a_notice` fails until a new variant states its kind, and `through_never_decreases_over_a_drag` holds the numbers. `outbox.rs` holds the outbox's tests.
- `session/tests/protocol.rs`'s `every_event_round_trips_through_json` fails until a new variant has a sample; `Frame` stays out of it.
- `cargo test -p apertrust` runs the app's reducer, with no egui, in `crates/app/src/mirror/tests.rs`. `cargo test -p apertrust-base` and `cargo test -p apertrust-library` run the job events' and the library's.
- `-d event` logs each event sent and each drain ([`-d event`](#-d-event)).
- A change to an event updates [The events the session sends](#the-events-the-session-sends) and [Tests](#tests).

## Details

### Status

[Decision 59](decisions/0059-one-event-system.md) records the design, with the options considered.

- **Built:**
  - the session's side, in `crates/engine/src/session.rs`, `crates/engine/src/session/protocol.rs`, which holds the events, and `crates/engine/src/session/outbox.rs`;
  - the app's reducer, in `crates/app/src/mirror.rs`;
  - the library's first events, a folder opened and listed and its photos' thumbnails, in `crates/library/src/ops.rs`, the session and `crates/app/src/folder.rs`;
  - the disk cache's sizes, `Event::Cache`, whose types are base's `cache` (decision 76).
- **Built for decision 72:**
  - base's job events, every field of a job's row, and their throttle ([A job's events](#a-jobs-events));
  - the export reporting its whole row through them;
  - the session carrying them, each of a job's values a fact by job;
  - the app folding them into its rows, in `crates/app/src/jobs.rs`.
- **Built for decision 37:** the selection's fact, `Event::Selection`, in the session (`session/selection.rs`) and the app's mirror ([The selection](#the-selection)).
- **Built for decision 77:** the events of a photo opening in stages, `OpenPreview`, `Values::live` and the `NotLive` refusal ([A photo opening](#a-photo-opening)), in the session and its tests, and the app's mirror taking them in.
- **Built for decision 99:** the view's fact, `Event::View`, `Frame::place` and, past Fit, `Frame::overview` and `Frame::detail_pending`, in the session and the app's mirror ([engine.md](engine.md#the-zoomed-view)).
- **Planned:** `CollectionChanged`, notices for the user and the remote protocol ([What is planned](#what-is-planned)).

### The idea

One event system serves every layer: the session, the jobs and the library. Each client has one place where events enter.

There is no event bus. Nothing subscribes, and no code runs inside the code that caused an event. A client applies each event to its mirror of the engine's state at its next look, and draws from the mirror.

```mermaid
flowchart LR
    engine["Engine thread"] --> outbox
    writer["Edit writer"] --> outbox
    observer["Job control's observer"] --> outbox
    bodies["Job bodies:<br/>export, preview, folder"] --> outbox
    outbox["One outbox<br/>(unbounded channel)"] -- "wake, once a burst" --> client
    client["Client drains<br/>Session::events()"] --> mirror["The app's mirror:<br/>Mirror::apply"]
    mirror --> panels["Panels draw<br/>from the mirror"]
    mirror --> reactions["Reactions<br/>carried out once"]
```

### Facts and notices

Every `Event` is one of two kinds, which `Event::topic()` returns as a `Topic`:

- **A fact**, `Topic::Fact(Fact)`, states the whole current state of one topic and supersedes the earlier fact of the same topic. The latest fact of a topic is enough: a client may overwrite what it holds with each one, and a remote client may be sent only the latest ([Remote clients](session-protocol.md#remote-clients)). A fact always carries its whole topic, never half of it.
- **A notice**, `Topic::Notice`, reports something that happened once. A client takes in every notice.

The topics, `Fact`, as built:

| `Fact` | Its event |
| --- | --- |
| `OpenPreview` | `Event::OpenPreview`, the opening photo's picture (decision 77) |
| `Values` | `Event::Values` |
| `Frame` | `Event::Frame` |
| `Moved` | `Event::Moved`, a geometry drag's newest placement of the last frame (decision 181) |
| `Scopes` | `Event::Scopes` |
| `PhotoMode` | `Event::PhotoMode`, the photo mode on, of any kind, and its marks (decision 124) |
| `Picker` | `Event::Picker`, the active colour picker's reading (decision 79) |
| `ExportPreview` | `Event::ExportPreview`, the latest answer kept |
| `Summary` | `Event::Summary`, the latest answer kept |
| `Progress(job)` | a job's `JobEvent::Progress`, by job |
| `Title(job)` | a job's `JobEvent::Title`, by job |
| `Detail(job)` | a job's `JobEvent::Detail`, by job |
| `Destination(job)` | a job's `JobEvent::Destination`, by job |
| `State(job)` | a job's `JobEvent::State`, by job |
| `Cache` | `Event::Cache`, the whole disk cache |
| `History` | `Event::History`, the open photo's whole history |
| `Selection` | `Event::Selection`, the selection and the active photo (decision 37) |
| `View` | `Event::View`, the session's one view and its placement (decision 99) |

Each of a job's values is a topic of its own, since each event carries only its own ([A job's events](#a-jobs-events)).

Planned facts: a readout, by tool (decision 19), sent as a notice, `Event::Readout`, until then; the stored samples, `Fact::Samples` (decision 79; [pickers.md](pickers.md#events)); and a page of the collection shown, by page.

### The events the session sends

Every variant of `Event` today, with its kind. "Through" is the number of commands it includes ([Numbers](#numbers)).

| Event | Kind | Numbers | Sent by | What it carries |
| --- | --- | --- | --- | --- |
| `OpenPreview(OpenPreview)` | fact | `open`, the open's number | the open's job body | the opening photo's picture and where it came from, until its first live frame (decision 77; [A photo opening](#a-photo-opening)) |
| `Opened(Photo)` | notice | `Photo::open`, the open's number | engine thread | from the raw's metadata and the sidecar, before the decode (decision 77): the path, the camera's name, the size at full resolution, `view_only` when a newer Apertrust wrote the edit (decision 43) or part of its history cannot be read (decision 48), the shooting data for the caption, the raw's EXIF as the open's one parse of its metadata read it (`exif`, `apertrust_raw::Exif`), its format as its decoder names it (`format`), its size on disk (`file_size`) and its full readout (`sensor`), which the Metadata tool shows (decision 110), and the photo's image context (decision 27); sent again for the same open where the photo turns view-only as a newer sidecar is taken in, and, editable, with no `view_only`, where `DiscardHistory` starts afresh an edit view-only because of a `sidecar::Problem` ([history.md](history.md#behaviour)) |
| `Values(Values)` | fact | `through` | engine thread | every tool's state, the unowned parameters and whether anything is edited (below) |
| `Frame(Frame)` | fact | `through` | engine thread | the display buffer to show (decision 17), RGBA `f32` in the output profile's encoding, its fourth channel colorout's mark of a colour outside that profile's gamut, 1 or 0 (`ImageContext::marks_gamut`), its size, the GPU timings, the latency from the first command it answers, and `place`, a `FramePlace { scale, origin, extent }` (decision 99, [engine.md](engine.md#the-zoomed-view)): the scale it was rendered at, at most 1, kept as `f64` as the pipe rounds with it, its corner in the output image at that scale and the output image at full resolution, as `Values::extent`: at Fit, the whole photo at the fitted scale, its corner (0, 0), or during a geometry drag at the scale decision 16 holds, or during a slow slider drag at the lower scale decision 132 chooses, either drawn by a client resampled to the fitted size; past Fit the detail's region at the scale it renders, at most 1, its corner the region's. And `overview`, an `Overview { buffer, width, height }`: past Fit, the fitted pipeline's frame beside the detail, during a geometry drag at the scale decision 16 holds, `None` at Fit and in a change's detail frame, whose fitted frame follows in a later `Frame` with the detail again, the next one of the same `through` where no command comes first, so no frame shows two edits; a change whose frame renders both pipelines (decision 99's exceptions: a raw-stage change, a tool's picker, a drag past 100 ms) carries its overview in that frame, and nothing follows. A client draws it enlarged where the detail frame does not reach; the scopes count it and the Colour picker samples it. And `detail_pending`: past Fit, during a gesture whose change would rerun a whole-image round of the detail, the frame is the fitted one, its `place` the fitted one and no `overview`, which a client draws enlarged where the detail would be, and which the scopes count and the Colour picker samples, as at Fit; the detail, its rounds run, comes in the frame of the gesture's end, its cancel or any other command that keeps the photo open (not `Close`, an `Open` of another photo, nor a `View` of the view the session holds). Also `true` on the interim frame: outside a drag, a change that reruns a round first sends the detail at its `place` with its `overview`, its whole-image results the fitted pipeline's resampled, then the exact frame of the same `through` with the same overview (decision 99); a client never takes a pending frame as the view's last; `false` otherwise. And `setup_pending` (decision 179, [engine.md](engine.md#planning)): `true` on a frame rendered while an operation's setup work, left out of the plan, runs as a job, as Lens correction's search for distort mode's decisions, the exact frame following when it ends with no command; a client never takes it as the photo's last word either; `false` otherwise. And `moved` (decision 181): on a frame published while a newer step of a geometry drag was read, that step's placement of this frame, the `Moved` below; `None` otherwise |
| `Moved(Moved)` | fact | `through`, the commands the step it answers includes, as a frame's count them; `frame`, the `through` of the frame it moves | engine thread, at a turn's start and between a frame's chunks | where a geometry drag's step places the last frame the session sent (decision 181; [engine.md](engine.md#geometry)): `extent`, the step's output image at full resolution; `corners`, the frame's four corners, top left first and clockwise, as points of that image, unclamped; `overview`, zoomed past Fit, the overview's corners the same way, `None` at Fit; `outline`, where the photo's own edges land in that image, unclamped: the corners of the input of the step's last run of projective geometries, top left first, mapped through it, so an Orientation turn or mirror changes where they start and which way they wind; one for the frame and the overview; `marks`, the Adjust photo mode on's marks at the step, as `PhotoMode` gives them. Sent only where every geometry that changed is projective, nothing else changed and the corners make a convex quad, and never with `engine.move_geometry_drags` off. An interim placement, never a frame: a client ignores one whose `frame` is not the frame it shows, and the frame it names always went out before it |
| `Scopes(Reading)` | fact | `through`, the frame's | engine thread | what the frame holds, counted for the scopes, about a frame after it (decision 19; [engine.md](engine.md#scopes)) |
| `PhotoMode { through, on: Option<PhotoModeOn> }` | fact | `through`, every command the session had applied as the photo mode turned on or off, its marks changed or a reading arrived; a reading's own `through` the commands it was counted after | engine thread | the photo mode on, `PhotoModeRef` and its kind, Pick, Adjust or Mask, and an Adjust photo mode's marks, its controls on the photo in the photo's coordinates as the viewport shows it, and a reading one's places and what was read there (`ModeReading`, decision 139); sent as one turns on, as it turns off, whatever turned it off, and as its marks, its places or its reading change; `None` with none on (decision 124; [session-protocol.md](session-protocol.md#photo-modes)) |
| `Picker { through, reading: Option<PickerReading> }` | fact | `through`, the reading's, every command the session had applied when it measured: the frame's, and any after it that rendered nothing; with no reading, every command it had applied as the picker turned off, so a client knows which of its commands the end answers, a picker it just turned on included | engine thread | the active colour picker's region as drawn, in the photo's coordinates; for a tool's picker, its tool part, the statistics of its operation's input and, with its `output`, output, and what the tool's pick last showed; and the frame's RGB and Lab D50 under it, mean, minimum and maximum, `None` where the region misses the frame; sent after the frame it measured, and before the `Values` of the change a pick applies, as the picker turns on and when its region, its tool part or the frame's reading changes, each part arriving apart; no reading as it turns off. A command that changes nothing brings no reading with a newer `through`, so a client must not wait for one. (decision 79; [pickers.md](pickers.md#events)) |
| `Readout(ReadoutReading)` | notice | `through`, the frame's shown as it was read | engine thread | what an operation measured for its tool's panel, by tool and readout, after a render whose readout key changed, or again when a client asks for one already current; `None` while the tool's operation is not planned, or with `too_large` where its input is larger than one binding (decision 19; [engine.md](engine.md#readouts)) |
| `Saved { path, through }` | notice | `through` | edit writer | the file holds the edit as it stood after `through` commands: written, or, where the file held it already, reported with no write, as after a `CancelGesture` or a tool picker's completed command whose pick wrote nothing ([pickers.md](pickers.md#what-a-pick-writes)); never proof of a new write |
| `Job { event, command }` | fact or notice by `event` | `command` on `Added` | job control's observer | a job with a progress (decision 57; [engine.md](engine.md#jobs)): `Added` (notice), its values as facts by job, `Ended` (notice), everything its row in the jobs window shows ([A job's events](#a-jobs-events)) |
| `Export { job, status }` | notice | `job` | the export job's body | the export's record for scripts and the CLI: each photo's `Started` and `Done` with its result, then `Finished` with the counts ([engine.md](engine.md#export-jobs)); no client draws a row from it (decision 72) |
| `ExportPreview { through, preview }` (and the asking client, its topic that client's own, once several share a session: decisions 90 and 108) | fact | `through`, the `PreviewExport`'s | the preview job's body | Export's lines: each photo's file and what On conflict would do, the pattern's errors, the active photo's size, each folder's preflight |
| `Summary { through, summary }` | fact | `through`, the `Summarise`'s, the same for each answer while its job reads the photos' facts | the summary job's body | The Metadata tool's rows for several photos (decision 110): an `apertrust_library::summary::Summary`, each fact row's `FactSummary`, `Waiting { read, of }` while facts are read |
| `TextChoices { command, tool, control, choices }` | notice | `command`, the `TextChoices`' | engine thread | Decision 171: a text control's lists, answering that one command: the matches for the photo, then every choice, or a typed name's matches, or why the operation cannot list them (`Unavailable`) |
| `UpdateDownload { open, result }` | notice | `open`, the `DownloadUpdate`'s | the update job's body | the package of a newer version, downloaded and checked, at its path, or why not in the downloader's words (decision 149); none for a cancel |
| `Library(LibraryEvent)` | notice | `open`, the number of the `Library` command that opened or closed the folder, or Import's command it answers | the folder's job body and each thumbnail's, and Import's listing, preview and copy job bodies and the sample photos', through the library's observer; `Closed` the engine thread | `Opened { name, folder }`; `Subfolders { names }`, once, before the photos; `Listed { photos, done }`, chunks of at most 256 photos, the last `done`; `Taken { times }`, the photos' capture times, after the last chunk; `Failed { reason }`; `Closed`; `Thumbnail { photo, size, image }`, one for each thumbnail asked for; `PhotoThumbnail { path, size, image }`, a photo opened alone's, in the latest open's or close's number; `PhotoRating { path, rating }`, a photo opened alone's rating as its sidecar is read, in the `Open(Source::Photos)`'s number; `Walked { folders, done }`, the tree's walk in batches, naming the open that made its root ([below](#the-librarys-events)); Import's `SourceListed { folder, files, done, left_out }` chunks, `SourceTaken { shots }`, `SourceFailed { failure }` and `SourceChecked { check, folders, not_answering, states, checked, of, done }` chunks and its photos' `Thumbnail`s, in the `ListSource`'s number; `ImportPreview { preview }`, in its `PreviewImport`'s number; `Imported { photos }`, one for each photo the copy reaches and ends, none for those a cancel, a stop or a refusal leaves unreached, in their `Import`'s number; `Volumes { volumes }`, in no number, `open()` 0; `CardIn { mount_point, name, new }` and `CardOut { mount_point }`, a card watched for coming in and going, in no number either; a `SourceSubfolders`' `SubfoldersOf`, in its own command's number ([library.md](library.md#import-in-folder-mode)); `SamplesRelease { release }` in its `LookUpSamples`' number, `SamplesGot { folder }` in its `GetSamples`', or `SamplesFailed { failure }` in either's, the sample photos' job bodies' ([library.md](library.md#the-sample-photos)) |
| `Cache(CacheEvent)` | fact | none | engine thread, and the cache's walk and Clear jobs | the disk cache's sizes (decision 76; [cache.md](cache.md#through-the-session)): `Sizes { sizes, limited, limit }`, each kind's entries and bytes, the limited kinds' together and the limit, or `NoCache` for a session handed none; answering `CacheCommand::Sizes`, at once and again after a walk, and sent again as a Clear ends |
| `History(History)` | fact | `through` | engine thread | the open photo's history (decision 78; [history.md](history.md#the-history-event)): its steps, oldest first, each behind an `Arc` with its id, clock, source, note, batch id and its tool's changes, before → after, a Reset's each tool's, a new photo's default steps first; the end; what Undo and Redo would do, the steps of one change, a batch's whole, a `GoTo`, a `Compress`, a `Truncate` or a `DiscardHistory`; and the steps Redo would put back where Undo took them out of the log (`held`). After `Values { live: false }` as the photo opens, then once in each batch that changed the log, its end or the undo records, after the batch's `Values` and before its `Frame` |
| `View(ViewState)` | fact | `through` | engine thread | the session's one view (decision 99, [engine.md](engine.md#the-zoomed-view)), shared by every client of it: `view`, as the session places it, its centre clamped to the open photo, the clamp the session's own once the photo is live and provisional before, so the photo after carries the centre the session holds as the photo is left, clamped at its latest placement, a resize or a crop after the last `View` included, and mapped through its turns, and `placement`, `view::place` of it for the open photo and the last `Resize`'s bounds, `None` with no photo or no bounds as it is told. Once in each batch whose commands changed either (a `View`, a `Resize`, an `Open` of a photo of another extent, an edit that turns the photo, which maps the view onto the same point of the scene), after the batch's `Values` and `History` and before its `Frame`, sent where nothing renders too; as a photo opens, after its `Values { live: false }` and `History`, and as it goes live, where its placement differs. A live photo closing sends none, so the latest fact keeps the closed photo's placement, and another photo of the same extent sends none either; a photo that fails to open, or is left while it opens by an `Open` of another photo or a `Close`, after its values placed the view sends it after the failure or as it is left, the view as asked, a `View` sent while the photo opened included, with no placement. A turn that panics, whose events are lost, sends it again with no placement. Planned: to a client that syncs mid-session |
| `Selection(Selection)` | fact | `through` | engine thread | the selection and the active photo (decision 37; [below](#the-selection)): `photos`, the collection's selected in its order, then the active photo where it is not the collection's; `active`, the photo open or opening, as `Open` named it; `previous`, whether there is an earlier selection `Previous` puts back; once a turn in which any of them changed, after the turn's other events |
| `Rating(RatingState)` | fact | `through` | engine thread | the open photo's rating (decision 110): `photo`, its path, and `rating`, a `Rating { stars, rejected, labels }`, the stars kept under a reject, the labels a bit each, 0 red to 4 purple; as the photo opens, after its `History`, then once in each turn that changed it: a `Rate`, its `Undo` or `Redo`, or a newer file taken in |
| `Rated { photo, rating }` | notice | none | engine thread | a photo's rating changed, as its write was handed over, so a client's cell follows (decision 110): the open photo's in the turn that changed it, after its `Rating`, or as that turn closes it, by `Close`, another photo's `Open` or a `Selection` command; a batch's other photos as each write lands |
| `Metadata(MetadataState)` | fact | `through` | engine thread | the open photo's Metadata fields (decision 110): `photo`, its path; `fields`, each field its open copy holds but the rating's, by its property, `None` for one cleared, in the order of the properties, its value a `FieldValue` (text, a language alternative, a list, a mark or a date); `copy`, the open copy's name, its number counting from 1 and how many copies the photo has (`CopyState`); `preserved_file_name`, the sidecar's `xmpMM:PreservedFileName`; `darktable`, whether any of it was read from darktable's `.xmp` and is not yet written. As the photo opens, after its `Rating`, then once in each turn that changed them, after the turn's write: a `SetMetadata`, a `RenameCopy`, a rating, their `Undo` or `Redo`, darktable's fields copied in, or a newer file taken in |
| `Notice { message }` | notice | none | engine thread | something the person should hear of that is no job and no failure, a message id with its arguments, never translated text: a tool's follow write setting a control to its declared fallback, as Rotate and Perspective's failed crop fit sets Automatic cropping off, `tool-<tool>-control-<control>-fallback` (decision 126), once, in the turn of the change that fell back, after that command's own events; or an auto adjust's run leaving a tool as it was, `auto-adjust-skipped` with the tool's id as `tool` and the id of its reason's message as `why` (decision 143), once for each tool, as the run finds it so ([Notices for the user](#notices-for-the-user)) |
| `Failed(SessionError)` | notice | `open` or `command` where it answers one | any | an error, in plain words ([Failures](#failures)) |

**What `Values` holds** (decisions 17, 27, 28 and 30). For each tool, in the tools' order:

- its controls, each with its value, its default for the photo, its marks (kept, Auto) and whether it can change the photo (`ProcessingTool::available`, recomputed after each change; a choice whose photo lists only the option it holds is unavailable);
- for a number, its range, track and step for the tool's values (`ControlState::range`, from `ProcessingTool::range`; the definition's where the tool's code panics or gives one that does not hold, warned of once);
- for a choice, the options this photo lists (`ControlState::options`, computed once as the photo opens; every option where the tool's code fails, warned of once);
- whether its row shows on this photo (`ControlState::visible`, from `ProcessingTool::visible`), and a value of the photo's for its label (`ControlState::label_value`, from `ProcessingTool::label_value`). Both are computed as the photo opens and again where its decode's context replaces the metadata's. They read true and none where the tool's code panics (decision 88);
- each preset row's matching option, its own or one the photo lists (`PresetState`), the options the photo lists beside its own with their labels (`PresetState::listed`, decision 27; [engine.md](engine.md#a-photos-options)) and the words over them in the row's list (`PresetState::heading`), and for a row that says its own Custom the arguments of its words while none matches (`PresetState::custom`), and each view's coordinates (`CoordinateState`, [engine.md](engine.md#preset-rows-and-lossless-views));
- each computed value, the number its operation computes from the photo as the edit renders it, while its row shows, else none (`ToolState::computed`, `ComputedState`, decision 87; [engine.md](engine.md#the-raws-histogram)). A value a field's list is cut to (`FieldList::reads`) is computed the same way while the tool is on, and as if it were on while it is off, kept while the tool's own values stay as they are;
- each readout of its lines, what the tool gives for the values (`ToolState::readouts`, `ReadoutState`);
- each action at its rows' ends, a menu button's and its items' among them (`ToolState::actions`, `ActionState`, decision 107), and whether it can run. The tool's availability rule decides that, never while the photo is open for viewing only nor for one not ported. An action drawn with an icon of each of two states also carries the state the values are in (`ActionState::on`);
- each warning at its sliders' ends and whether it shows by the tool's check (`ToolState::warnings`, `WarningState`, decision 107), a panic in either rule reading available and off, warned of once; a warning also shows where a note of the tool's operation has its id (decision 171);
- the notes of the tool's instances that render, each `Note { id, kind, text }`, a correction left out or a warning, none for a tool off or hidden (`ToolState::notes`, decision 171; [plugins.md](plugins.md#notes));
- whether the photo is turned a quarter after the tool's operation, darktable's `isflipped` (`ToolState::turned`). It comes from the plan's geometries, or from the photo's own quarter turn where they cannot be worked out. A slider whose label swaps then reads it (`Slider::turned`, Rotate and Perspective's lens shifts);
- for a tool that reads it (`ProcessingDefinition::reads_stage`), the size at full resolution of the stage its first operation reads (`ToolState::stage`). It is as the edit plans it, a tool `Hide` hides counted, as its commands read it. The app sets it on the context it hands that tool's code (`ImageContext::stage`). For Crop it is its input, turned with the photo;
- each value its lines of fields work out (`ToolState::worked`, `WorkedState`, decision 107): what the tool gives for the values on the photo with its stage. It is none where the tool gives none or panics, warned of once. The app shows it in the field and writes a value typed in through the tool's `field`, as one `SetControls`;
- whether the tool is edited.

Then come these fields:

- `settings`: the parameters no tool owns of the operations an unedited photo runs, over the photo's defaults.
- `edited`: whether anything differs from its default. Today marks alone do not count. Planned: kept and Auto marks count too, so Reset clears them.
- `through`.

What each tool's state says:

- Whether the tool is on: `ToolState::enabled` (decision 32).
- Whether it is always on for the photo: `ToolState::always_on`.
- Whether the edit holds it off: `ToolState::off`, a switched tool not on or one on by default turned off. It is apart from the history, so a tool the history leaves not applied is not `enabled` but not `off`.
- Planned: whether its photo sets it off by default, and why: `ToolState::off_by_default`, the reason's message id, Highlight Reconstruction's `nothing_clipped` on a raw with no clipped photosite. While the person has not turned it on, such a tool is not `enabled` and not `off` (decision 174).
- `ToolState::edited`: a control off its default for the photo, the tool on or off. One turned off holding the person's changes is not always on, not enabled and edited. One on at its defaults is not edited (decision 115).
- `Values::edited` counts a control off its default, the tool on or off, a switched tool on and a tool on by default turned off.
- Whether `Hide`, for H's planned peek, hides each tool from the view: `ToolState::hidden` (decision 78). Its controls, `enabled` and `edited` stay the edit's. A `Hide` that changes it is answered by `Values`.
- Which view a tool shows on the photo: `ToolState::view`, its `View` end item's id, `None` for every tool but the one whose view is on (decision 107; [session-protocol.md](session-protocol.md#views)). A `ShowView` that changes it, and the session ending it, are answered by `Values`.
- The History tab's rocker turns its tool on and off through `Enable` (decision 115).

And `styles`, `StyleState`s: the styles applied to the photo, newest first, as the history holds them at its end. Each holds its name, file name and the ids of the tools it set. `ApplyStyle`, `ClearStyle` and every move of the history change them (decision 106).

Last, `live` (decision 77): whether the photo is live and commands on the edit are taken, false from `Opened` until its raw is decoded and uploaded, true from the batch of its first live frame ([A photo opening](#a-photo-opening)).

Jobs with no progress, the export preview among them, send no `Job` events.

Built: `Batch(BatchEvent)`, a batch on several photos (decision 109; [history.md](history.md#a-batch-on-several-photos)). It names a style's, a copied edit's, a rating's or the Metadata tool's fields' batch by its `BatchId`, apart from the session's batches of commands. Its events are notices:

- `Changed { batch, photo, edit }`, as each photo's change lands, the active photo's in the command's turn. `edit` is its `EditState` after it, so a client marks the Browser's pencil and asks for its thumbnail again.
- `Ended { command, batch, action, what, named, changed, skipped, cancelled, moved }`:
  - `what` is a `Batched`: the style's name (`Style`), the file name of the photo a copied edit came from (`Edit`), or the `RatingChange` or the fields' properties written (decision 110);
  - `command` is the number of the command that started it;
  - `named` is how many photos it named;
  - `action` is `Applied`, `TakenBack` or `PutBack`;
  - each skipped photo has its `Skip`, `ChangedSince` for a take-back's photo changed since, which the app's notice words;
  - `moved` is, for a style applied in Replace mode that sets no Dynamic Range, each photo it changed whose method the reset moved to the Default tone mapper's, as a `MovedMethod { photo, from, to }` with the methods' ids (decision 142); empty otherwise.

The `apply-style`, `apply-edit`, `rate`, `set-metadata` and `undo-batch` jobs' icons are in the design system's table.

Planned events: `Samples`, the stored samples' readings, after the frame they measured (decision 79; [pickers.md](pickers.md#events)); the library's other events, `CollectionChanged` first ([below](#lower-crates-report-through-an-observer)); each kept index in `Event::Cache`, with its folder's name, last path and last opening, with the library's step 23 (decisions 76 and 101); `Notice`'s `severity`, `key` and `photo` for the user ([below](#notices-for-the-user)); and, with several photos, each cell's still (decision 37).

### A job's events

Decision 72: each job reports everything its row in the jobs window shows, so a client folds its events into the row with no code for any kind of job ([gui.md](gui.md#the-jobs-window)). The events are base's `JobEvent` (`apertrust_base::jobs::progress`), which the session sends as `Event::Job { event, command }`; their API for a job's body is in [engine.md](engine.md#bases-part-apertrust_basejobs).

- **Built:** every event and field below, in base, with the throttle and the end's time.
- **What each job reports today:**
  - The export reports its whole row ([engine.md](engine.md#the-job)):
    - as it is added: its total, folder and queued detail;
    - per photo: its title, detail and photos done;
    - its first file;
    - at its end: its outcome, the failure that ended it or else its first photo's, and `Retry` unless cancelled or refused, its retry left with the session.
  - The cache's Clear reports its title, progress, detail, outcome and failure ([cache.md](cache.md#through-the-session)).
  - Every other job reports its title, progress and failure.
- **What the session sends:** every event below as `Event::Job`. `Added` and `Ended` are notices, and each other is a fact by job (`Fact::Progress`, `Title`, `Detail`, `Destination` and `State`, each naming the job). So a remote client's coalescing keeps the latest of each value of each job.
- **What the app does with them:** its mirror folds them, each event setting its part of its job's row, an export and a folder's reading through the same code ([gui.md](gui.md#in-the-app)); Try again on a failed row sends `RetryJob`, and the new job's row takes the old one's place.

| Event | Field | What it is |
| --- | --- | --- |
| `Added` (notice) | `job` | The job's number, from 1 within the session, never reused |
| | `kind` | What it does, `export`, `folder`, `import`: the row's icon, by the design system's table |
| | `queue` | darktable's queue, `None` for `run_now` |
| | `title` | Its title, a `Message`, darktable's message: "Exporting 0 / 5 to file on disk", "Reading 2026-10 Lisbon" |
| | `cancellable` | Whether `CancelJob` stops it, darktable's `cancellable` |
| | `destination` | Where its results go, if it says: `Destination::Folder(path)` or `File(path)` |
| | `detail` | The line under the bar while it waits, if it gives one: "Next in line: 5 photos, to ~/Pictures/Exports" |
| | `progress` | `Progress { done, total }` as it starts: `done` 0, `total` where it knows it |
| | `retries` | The ended job it tries again, for one a `RetryJob` started |
| | `quiet` | Built (decision 109): whether a client leaves its jobs window closed for it though the person started it, `Job::quiet`, its end told by its caller's own notice, as a style on several photos and its Undo |
| `Progress` (fact) | `done`, `total` | Items done, and of how many (`Option<u64>`): the bar fills at `done / total`, `done` clamped to `total`; with no total the bar is indeterminate |
| `Title` (fact) | `title` | Its new title, darktable's `message_updated`: "Exporting 3 / 12 to file on disk" |
| `Detail` (fact) | `detail` | The one line under the bar, `Option<Message>`, `None` clearing it: "3 of 12 done · now IMG_2044.ARW" |
| `Destination` (fact) | `destination` | Where its results go now: an export's first file written |
| `State` (fact) | `state` | `Queued`, `Running`, or `Cancelled` while a running job stops |
| `Ended` (notice) | `state` | `Finished`, `Cancelled` or `Discarded`; a discarded job leaves no row |
| | `outcome` | The ended row's title, `Option<Message>`: "10 of 12 exported"; without it the client words the title with the state |
| | `failure` | `Option<Failure>`; set exactly when the job failed |
| | `at` | When it ended, the wall clock as the control ended it (`SystemTime`; milliseconds since the Unix epoch in the remote protocol) |
| | `offers` | `Vec<Offer>`, what it can do once ended: `Retry { items }`, sent back as `Command::RetryJob { job }` |

- **`Failure`** is `{ cause, item, file, reason }`: `cause` a code a client words with Fluent as `job-cause-<cause>` (the export's are `Cause::id`'s, `panicked` for a panic); `item` the photo or file it failed on, `file` the file it could not write, each `Option<PathBuf>`; `reason` the error in plain words, for the log and a client with no words for the code.
- **`Message`** is an id and named arguments, numbers (with at least so many decimals where it says, as a size's "1.0 MB"), text or paths, worded by the client with Fluent (decision 36).
- **The throttle** is darktable's 0.5 s for each of `Progress`, `Title`, `Detail` and `Destination`, each on its own, the first and the last always; the outcome and the offers go out in `Ended`, after the last of them.
- **`Progress::fraction()`** is the bar's fill for a client: `done / total`, `done` clamped to `total`, an empty bar for a total of 0, `None` with no total.
- **Try again.** A job that offers `Retry` has left the session what it runs, an export the photos that failed and those not reached with the same settings. The session keeps the latest 64. `RetryJob { job }` runs it as if sent then; its job's `Added` names `retries: Some(job)`, and a client puts its row in the old one's place. A retry is used once; one not kept is refused, `NotRetryable`.

### A photo opening

Decision 77 ([engine.md](engine.md#opening-a-photo)). A photo opens in three stages, each a state every client sees; the session sends them, and the app shows them ([gui.md](gui.md#the-viewers-states)):

| Stage | Events | What a client shows |
| --- | --- | --- |
| 1. The picture | `OpenPreview { open, picture, source }`, a fact, from the open's job | The picture at the zoom the photo opens at, Fit or the one carried from the photo before, placed as its live frame will be, unmarked; no scopes, clipping overlays, values under the cursor, zooming or on-photo controls |
| 2. The values | `Opened(Photo)`, then `Values { live: false }`, from the engine thread | The photo's values, read-only |
| 3. Live | `Values { live: true }`, then the `Frame` or the render's failure, in one batch | The live frame in one swap, the values enabled, then the scopes |

- **`OpenPreview`:** `picture` is a `library::Thumbnail`, 8-bit RGBA, upright, its pixels shared (`Arc<[u8]>`); `source` is `PreviewSource::Rendered`, the largest of the photo's rendered thumbnails in the cache, stale or not, or `Embedded`, the camera's picture at the longer side of the last `Resize`, never enlarged; `picture` is `None`, with `Embedded`, where the photo has neither. Each open sends one, unless it is cancelled first. It is the open photo's picture until its first live frame: a client takes it only for its latest open and before that open's live frame. Planned: `Sync` sends it only while the photo is not live, and a remote client receives it encoded.
- **Order.** The engine thread's events come in the order above. `OpenPreview` comes through the outbox from the job's body, as a thumbnail does, so only the open's number orders it against them; the job looks for its cancel just before it sends it. A failure of the decode or the upload comes after `Opened`, as `Failed(Open { open, error })`.
- **Read-only until live.** A command on the edit from the `Open` until `Values { live: true }` is refused, `Refused { command, error: NotLive }`. The app sends none, drawing the values disabled; a script and the planned MCP adapter wait for `live` before an edit.
- **Quick switching.** Each newer `Open` cancels the older one's job; a client drops a replaced open's events by its number, as the app's mirror does.
- **What the CLI sees:** the same events. `export` and `preview` render without the session; `preview --beside-export`'s session waits for the first frame, as before, and `-d perf` logs each open's stages ([engine.md](engine.md#opening-a-photo)).

### The selection

Decision 37 ([session-protocol.md](session-protocol.md#the-selection), [gui.md](gui.md#selection-and-the-active-photo)). The selection and the active photo are the session's, told as one fact, `Event::Selection(Selection { photos, active, previous, through })`.

- **Its photos** are the collection's selected, then the active photo where it is not one of the collection's, as a photo opened alone. The collection's selected are the folder open's, each the folder's path as opened joined with its name, in the listing's order, or the photos opened alone's, each by its absolute path, in the order opened. While the folder is listed again, the collection is, until that listing is done:
  - the photos of the listing last done;
  - then those the listing under way brought that it lacks;
  - and those of the folder opened before any listing brought them, as they came.

  Every photo told is one a command may name. A client sorts them as it shows them.
- **`active`** is the photo open or opening, as `Command::Open` named it, none with none; the selection always holds it.
- **`previous`** is whether the session keeps an earlier selection, the one `SelectionCommand::Previous` puts back (decision 90). It is true from the first change of the photos selected away from a selection, never from no photo, as the first `Open`. It is false again once another folder or photos opened alone open, or the collection closes.
- **When:** once a turn, after its other events.
  - It is worked out only where the photos selected, the listing or the active photo may have changed. It is sent where the photos, the active photo or `previous` changed since the last told.
  - What changes them: a `Command::Selection`, an `Open`, a `Close`, an open that fails, a turn that panics, closing the photo unsaved, a folder opened or closed, photos opened alone, and a listing's chunk or failure. The folder's reading hands the engine thread a chunk or failure as well as the client (`Inbox::Listing`).
  - The engine thread applies a chunk after the commands sent before it and before those after, as the next turn's first where it comes after a command of the batch.
  - A command that changes nothing sends none. `SelectionCommand::Previous` always sends one, though it tells what the last did, so a client waiting for its answer gets one.
  - A fact may change `previous` alone, its photos and active photo as the last told: a client applies it as any.
- **What it follows of the edits:** `Unedited` reads each photo's edit state as the folder's reading found it, as the Browser's pencil does. While a photo is open, its edit as it stands in memory counts over that, a change earlier in the same batch included. As it closes, by any path, the override ends and the listing takes what its sidecar holds, which the edit writer classifies after its last write, off the engine thread; `Unedited` waits for the classifications asked for.
- **In the app** the mirror keeps the latest by its `through`, `Mirror::selection` (`mirror/selection.rs`). The selection commands the app has sent since are laid over it until a fact includes them (`Mirror::selecting`). The Browser's cells and the viewer bar's count draw from that.

### Numbers

Every command has a number, which `Session::send` returns, or a `Sender` of the session on the same counter: 1 for the first, then up by one each. An event that includes or answers commands names them, so a client knows which of its commands an event reflects and never compares arrival times:

- `through` on `Values`, `Frame`, `Scopes`, `PhotoMode`, `Picker`, `History`, `Selection`, `View`, `Saved`, `ExportPreview` and `Summary`: how many commands it includes. It never decreases on each of `Values`, `Frame`, `Scopes`, `PhotoMode`, `Picker`, `History`, `Selection` and `View`, nor on `Saved` for one file. It counts commands, not events, so two of one kind can carry the same `through`, as the `Selection` of an open and the one after it fails before another command. A client takes an equal one as the later, in the order it arrives, as the app's mirror does (`mirror/latest.rs`). A client shows a value it has just sent until a `Values` includes that command, so a slider never jumps back (decision 17).
- `open` on `Opened`, on `OpenPreview` and on `SessionError::Open`, the `Open` command's number, so a client drops what an earlier open sent. After a `Close` numbered n, a client drops the photo's events whose `open` is below n: its `OpenPreview`, `Opened` and `SessionError::Open`, and the values, frames and scopes readings that follow them until another `Open`. On every `LibraryEvent`, the number of the `Command::Library` it answers: an open's for what that open found, a close's on its `Closed`, so a client keeps the number of its latest library open or close and drops the rest.
- `command` on a job's `Added`: the number of the command that started the job, so a client knows its own job; for a job a `RetryJob` started, that command's, with `retries` naming the job it tries again (decision 72). The rest of a job's events name the job.
- A refused command names itself: `SessionError::Refused { command, error }`. It changed nothing. An edit refused, a change on a photo open for viewing only or not yet live, a job that cannot be cancelled and a job with no retry kept are refusals.

### One outbox per session

Every thread of the session sends through one `Outbox` (`session/outbox.rs`), each holding a clone:

- the engine thread;
- the edit writer;
- the job control's observer;
- the job bodies that report themselves: an export's `Export`, a preview's `ExportPreview`, and a folder's reading's `Library`, through the library's observer;
- later, the library's queues, one per folder tree.

No code in the session keeps a channel or a `wake` of its own.

- `Outbox::send(event)` sends one event; `Outbox::send_all(events)` sends a batch in order as one burst. The engine thread sends each batch's events with one `send_all`.
- **`wake` is coalesced.** `Session::start` takes `wake`, a `Fn() + Send + Sync` closure: the app makes it `egui::Context::request_repaint`, the CLI a channel's send. The outbox calls it only when the client may not have looked since the last call, which a flag records: the send that wakes sets it, and the client's drain clears it. A burst from any number of threads wakes the client once, and the first send after a drain wakes it again. The flag is cleared before the drain reads, so an event sent during a drain wakes the client again and is never left unseen.
- **The client drains** with `Session::events()`, which never waits: one loop of `try_recv` until the channel is empty, oldest first, so an event sent between two looks is taken by the next, never lost. Once every outbox has gone, the drain adds one `SessionError::Stopped`, once.
- **After the client drops its handle**, nothing more is sent, as darktable ignores signals once its control has stopped.

### No send blocks

The channel is unbounded, and no producer waits on a client. Its volume is bounded by the work:

- one `Values` and one `Frame` a batch;
- a scopes reading a frame while asked;
- a colour picker's reading a frame while one is on;
- a job's progress at most every 0.5 s (decision 57).

A job that needs the person's answer is to send a notice naming its question, and wait for the answering command through `Context::wait`, which a cancel ends. None does yet.

### Order and delivery

- **The channel orders every send.** One producer's events arrive in the order it sent them.
- **Within a batch** (the commands the engine thread took together, [session-protocol.md](session-protocol.md#numbers-and-batches)), events come in this order:
  - an `Opened` or a command's `Failed`, in the commands' order;
  - then the `Values` after them;
  - then the batch's `Frame`, or the render's failure;
  - then any scopes readings that arrived, then the colour picker's, a frame's reading always after its frame.

  Also:
  - A tool picker's reading that its pick applies is followed by that change's `Values` and `Frame`, in the same turn.
  - A `PhotoMode` and a `Picker` with no reading come in the commands' order, before the events of an `Open` that turned the picker off.
  - A GPU error during the batch drops its frame, and its `Failed` comes after the batch's other events, before the scopes readings.
  - An `Opened` comes in the turn its open's metadata reaches the engine thread, after the commands sent before that turn, followed by its `Values { live: false }`. The turn its raw arrives sends `Values { live: true }`, then the `Frame` (decision 77, [A photo opening](#a-photo-opening)).
- **The history (decision 78):** a batch whose commands changed the log, its end or the undo records sends its `History` once, after its `Values` and before its `Frame`; a gesture's `done: false` changes send none. At an open, `History` follows `Values { live: false }`, and again after `Values { live: true }` where the decode's image context differs from the metadata's, which describes the steps anew ([history.md](history.md#the-history-event)).
- **The view (decision 99):** a batch whose commands changed the view or its placement sends its `View` once, after its `Values` and `History` and before its `Frame`, also where it renders nothing.
- **The selection (decision 37):** once a turn in which it or the active photo changed, after the turn's other events: after a batch's `Frame`, after the `Values` of a photo opening, after a listing's chunk reaching the engine thread.
- **A job's events come in order**, since the observer runs under the control's lock. Its `Added` is sent as it is added, before a worker can take it, so its body's own events, such as an export's, come after it.
- **Across producers only the numbers order events.** The writer's `Saved` may arrive before the `Values` it includes.
- **In process every event is delivered exactly once, in order.** Nothing is coalesced in process: a client applies each fact over the last.

### One event per change

A command on many photos sends one notice naming them; a listing sends chunks; progress comes at most every 0.5 s.

An event says what changed and why, as darktable's `COLLECTION_CHANGED` passes its reason and property. It carries what a client shows (the values, a job's progress and detail, the changed photos' ratings), so no client asks again for each item. The one exception is planned: a collection's photos, which a client reads by page after `CollectionChanged`.

### Failures

`Failed(SessionError)` carries errors in plain words, which the app shows and the CLI logs. Those that answer a command are wrapped with its number:

- `Open { open, error }`: an `Open` that failed; the photo before it is closed, its edit saved, and none is open. It comes after the open's `Opened` when the decode or the upload fails (decision 77).
- `Refused { command, error }`: a refused command. `error` is one of:
  - `Edit`, `ViewOnly`, `NotCancellable`, `NotRetryable`;
  - `NotLive`: a command on the edit or a picker's `On` from an `Open` until the photo is live (decision 77);
  - `UnknownPhotoMode`: a photo mode no tool declares;
  - `NotPick`: a picker's `area`, `settings` or `channel` with an Adjust photo mode, a `Once` naming one, or a picker's move while one is on;
  - `NoGesture`: a `Gesture` with no photo mode on that takes it;
  - `UnknownSetting`: a setting no picker of the tool reads;
  - `NoPicker`: a picker's move with none on;
  - `Pickers`: `On` after the pickers failed;
  - `NotReady`: `On` for a picker its tool says is not ready (decision 88);
  - `Edit(PickFailed)`: a pick its tool got wrong, naming the command that asked for the reading (decision 79);
  - `UnknownReadout`: a readout no tool declares (decision 19);
  - `UnknownCompute`: a `Compute` its tool does not declare;
  - `NotComputed`: a `Compute` with no current reading or nothing worked out from it (decision 107);
  - `NoTextChoices`: a `TextChoices` for a control with no choices (decision 171);
  - `CacheKept`, `CacheClearing` or `NoCache`: a cache's Clear refused (decision 76).
- `CacheWalk { command, source }`: the walk for a `CacheCommand::Sizes` failed, its folder or a kind's not listed, one for each `Sizes` that walk's pass answers.

The others stand alone:

| Error | What it means |
| --- | --- |
| `Tool` | A tool left out of the session at its start, or out of the render until it binds again |
| `Save { path, through }` | A write that failed; the edit stays in memory and is written again |
| `Plan`, `Compute`, `Gpu` | A render that failed; the frame is not shown |
| `Scopes` | The scopes off for the rest of the session, never the frame |
| `Pickers` | The colour pickers off for the rest of the session, never the frame; a `Picker` with no reading follows where one was on |
| `Readouts` | The readouts off for the rest of the session, never the frame |
| `Panicked` | A bug; the photo is dropped unsaved |
| `Stopped` | The engine thread has ended |
| `DeviceLost` | The graphics card's device is lost: the open photo's edit is saved and the photo closed, told once, and every later command refused with it (decision 145); the app says so in the system's alert and ends |

### Who sends and who receives

| Thread | Sends | Receives |
| --- | --- | --- |
| Engine | its batch's events, scopes readings, colour picker readings and readouts, through the outbox | commands, its jobs' GPU tasks and what an open's job read (the inbox) |
| Edit writer | `Saved`, a failed save | the edits handed to it |
| Job workers | `Job` events through the control's observer; their bodies' own (an export's `Export`, a preview's `ExportPreview`, a folder's reading's `Library` events, the cache's walk's and Clear's `Cache`, an open's `OpenPreview`) through the outbox | `Context::wait`'s answers, later |
| Library's threads, a folder tree's queue (decision 53; planned) | `Library` events through its observer | its calls |
| UI | commands | every event, drained in `App::logic` ([gui.md](gui.md#a-frame)) |
| Server, tokio (later) | each connection's commands | the events, fanned out per connection ([session-protocol.md](session-protocol.md#remote-clients)) |

### Lower crates report through an observer

A crate below the engine knows nothing of `Event`. It takes an observer closure, and the session wraps what it hears into an event and sends it through the outbox:

- **Base's jobs**, built: `apertrust_base::jobs::Control::start` takes a `Fn(JobEvent) + Send + Sync` observer, which runs under the control's lock and so must be quick. The session's observer notes which jobs can be cancelled, adds the starting command's number to `Added`, and sends `Event::Job`.
- **The library**, its first operation built (decision 54): `apertrust_library::ops::open` takes a `Fn(LibraryEvent) + Send + Sync` observer and a cancel closure, and the session's folder job hands it one that wraps each event into `Event::Library` and the job's `Context::cancelled`; `ops::thumbnail` takes the same two, from each thumbnail's job, and `ops::walk` from the tree's walk's. Each `LibraryEvent` carries the number of the open or close it is about. Planned: one `CollectionChanged` per change with darktable's reason and property, a fact or a notice by its kind.

#### The library's events

Built, in `crates/library/src/ops.rs` and the session's `Command::Library`.

The library's design and its whole API, built and planned, are in [library.md](library.md#the-api).

`Command::Library(LibraryCommand::Open(Source::Folder(path)))` adds a cancellable job, kind `folder`, on darktable's `UserBackground` queue, as darktable reads a film roll. Its message is `job-folder` with its `folder` argument, so its progress comes as `Event::Job`, its `Added` naming the command. It cancels the reading of the folder opened before.

Its body lists the folder and reads its sidecars (`Index::build`, 16 at a time), then sends, in order:

1. `Opened { open, name, folder, card }`, once the folder is listed and its sidecars read. It holds the folder's last part as its name, the path as asked for, and the camera card it is on, if any, which opens it view-only (decision 85). A folder the listing finds missing, a file in its place, one that cannot be read or one that goes while it is listed sends `Failed { open, reason }` in its place, ending the open.
2. `Subfolders { open, names }`, once: the folder's subfolders, hidden ones left out, a link to a folder counted as one, empty where there is none. They are sorted as the system's file browser sorts them (`listing::browser_order`: spaces, punctuation and symbols, then digits, then letters, case left aside, a run of digits by its number). This approximates the system's collation. Rust's standard library decomposes no character, so an accented letter sorts after every unaccented one rather than by its base letter, and no language's own order of its letters is followed.
3. `Listed { open, photos, done }`, in chunks of at most 256 photos (`ops::CHUNK`) in name order, the last `done`; an empty folder sends one, empty and done. Each `Photo` has its file name, size and modified time and its `edit`: `None` (no sidecar, or one with nothing in it), `Edited`, `ViewOnly(Newer)` (decision 43), or `Unreadable(reason)`.
4. `Taken { open, times }`, once the last chunk is sent. It tells when each photo was taken, one for each photo listed in the listing's order. The time is the camera's clock from the raw's EXIF (`apertrust_raw::read_capture_exif_file`, from the raw's first 2 MiB, DateTimeOriginal with its milliseconds, never the pixels). It is read 16 at a time, `None` where a raw holds none or cannot be read. The photos show first, sorted by their files' modified times, and the Browser is sorted once when the times come ([gui.md](gui.md#the-browser-bar)). A reading cancelled before then sends none.

**Cancelling.** The cancel closure is asked between calls into the folder, while the listing is waited for, and before each event. A cancelled reading returns at once. A listing stuck in a call into a network share is left to end on its own thread, so it holds neither a job's worker nor the session's end. The cancelled reading sends nothing more, no chunk says `done`, or no `Taken` follows the last, and its job ends cancelled.

A reading that fails still ends its job finished: the failure is told by the `Library` event. `Command::Library(LibraryCommand::Close)` cancels the reading and answers `Closed { open }` at once from the engine thread, naming the close. Opening a folder opens no photo; `Command::Open` does.

**Thumbnails.** `Command::Library(LibraryCommand::Thumbnails { photos, size })` asks for the open folder's `photos`, each by its file name, at most `size` pixels on their longer side, the first the most wanted. Each is a job of its own, kind `thumbnail`, on darktable's `SystemForeground` queue, as darktable's thumbnail loads:

- with no progress, so it shows in neither the spinner nor the jobs window;
- deduplicated by the open, the photo and the size;
- added from the last, so the first asked sits on the stack's top and is read first.

One asked again while queued moves to the top, and one being read is not read twice. Past 30 the oldest not yet begun is dropped, which a client covers by asking again for a photo that comes back into sight. Its body reads the raw's embedded picture (`apertrust_raw::read_preview_file`, without decoding the mosaic) and sends one `Thumbnail { open, photo, size, image }`, naming the open of its folder. `image` is the picture as 8-bit RGBA, upright, its pixels shared (`Arc<[u8]>`), or `None` where the raw holds none that can be read, which is said too so the client asks no more. A new open or a close cancels the thumbnails not yet sent, and each body asks its cancel before it reads and before it sends. With no folder open the command reads nothing.

**Thumbnails of photos alone.** `Command::Library(LibraryCommand::PhotoThumbnails { paths, size })` asks for the thumbnails of photos opened alone ([library.md](library.md#one-photo)) by path, whatever is open. Each is served as a folder's photo is: the same jobs, cache and rules. Its photo is read as a file of its own folder, and nothing else of that folder is read. It is deduplicated by the latest open or close, the path and the size. Its picture comes as `PhotoThumbnail { open, path, size, image }`, the path as asked, in the number of the latest `Open` or `Close`, 0 before any. A new open, photos alone's `Source::Photos` among them, or a close cancels those not yet sent. A client asks again for those it still needs, as the app does once the latest number changes. The live photo's render, once written, comes the same way where it was asked for by path.

**Ratings of photos alone.** `Command::Library(LibraryCommand::Open(Source::Photos(paths)))` reads each photo's sidecar by a job of its own, as a listing reads a folder's ([session-protocol.md](session-protocol.md)). It tells each one's rating as it is read, `PhotoRating { open, path, rating }`, the path as given, in that command's number. The rating is its `.apxmp`'s, else darktable's `.xmp`'s, else none, what a `Listed` photo carries of a folder's (decision 110). A new open or a close cancels the job, so the photos not read by then are told nothing.

**A subfolder's subfolders.** `Command::Library(LibraryCommand::Subfolders { folder })` asks for the subfolders of a folder inside the tree's root. The root is the first folder opened, kept while each later `Open` lies inside it, as Collections opens it. So Collections can list the siblings of the folder open now. It is a job of its own, kind `subfolders`, on darktable's `UserBackground` queue as the folder's reading is, with no progress, cancelled by a new open or a close.

Its body (`library::subfolders`) refuses a folder outside that root, relative or holding a `..`, sending nothing. Otherwise it lists the folder alone through the listing's own thread (`listing::subfolders`, folders only):

- their names only, hidden ones and names that are not text left out;
- a link counted as what it points to;
- nothing measured inside them.

Then it sends one `SubfoldersOf { open, folder, names, unreadable }` in the open folder's number, in the system file browser's order, empty where there is none. `unreadable` says why a folder could not be listed. With no folder open the command lists nothing.

**Import's source.** `Command::Library(LibraryCommand::ListSource { source, include_subfolders, base_folder, default_folder, places })` lists Import's source, whatever folder is open or none. It is to be checked against the trees of `base_folder` and `default_folder`, the patterns as the settings hold them, expanded from the client's `places` (decision 85; [library.md](library.md#import-in-folder-mode)). It is a job of kind `import-source` on darktable's `UserBackground` queue, cancellable, with no progress, so it shows in the Import sheet alone.

- Its body (`library::list_source`) lists a card's `DCIM` whole where the source is on a card, else the folder, on a thread of its own, raws only, nothing written on the source. It sends:
  - `SourceListed { open, folder, files, done, left_out }` chunks of at most 256 files, each by its path under `folder`, the folder listed, the last `done` with the files left out counted;
  - then `SourceTaken { open, shots }`, each raw's capture time, make and model;
  - or `SourceFailed { open, failure }` in their place;
  - then its check against the destination's trees, Folder's and the default folder's, sent as `SourceChecked` chunks. Each photo is new, imported before with its copy, or probably imported, and each chunk says how many are checked of how many.
- `CheckSource` checks the latest listing again, each check numbered within its listing, a newer one stopping the one before.
- The next `ListSource`, or `CancelListing { listing }` naming it, cancels it and its check. An open or a close leaves them.
- `SourceThumbnails { listing, photos, size }` asks for its photos' thumbnails by their paths under the folder listed, served as a folder's are, each a `Thumbnail` in the listing's number, `photo` the path asked. The next listing or a `CancelListing` cancels those not yet sent.
- `ListVolumes` is answered by `Volumes { volumes }`, the cards and drives mounted, in no number. Each has its name, its mount point, whether it is a card and removable, its space and the system's identity for it.
- `WatchCards { base_folder, default_folder, places }` reads the volumes every 3 s on a thread of its own. It counts each card in for its photos not imported before, against those trees, by a job of kind `card` on darktable's `SystemBackground` queue with no progress, never in the jobs window (`library::count_card`). Each is answered by `CardIn { mount_point, name, new }`. A card gone has its count cancelled and is told `CardOut { mount_point }`, never `CardIn` after it. Both are in no number. The next `WatchCards` replaces the watch: every card in is told again, and one the watch before knew that is gone by its first read is told `CardOut`. `StopWatchingCards` ends it.
- `SourceSubfolders { folder }` lists a place's subfolders as `Subfolders` does, whatever folder is open, its `SubfoldersOf` in its own command's number.
- `PreviewImport { photos, settings }` is a job of kind `import preview` on darktable's `UserForeground` queue with no progress, as Export's preview, the next one cancelling it. Its body (`library::preview_import`) works out where each checked photo would go and what stands in the way, writing and making nothing, and sends one `ImportPreview { open, preview }`.
- `Import { photos, settings }` is a job of kind `import` on `UserForeground`, cancellable, with its progress as `Event::Job`. Its body (`library::run_import`) copies the photos one at a time in the order of their paths, each whole or not at all, sending an `Imported { open, photos }` for each it reaches as it ends. It offers Try again where photos failed or were not reached, unless it was cancelled or refused before any photo.

**The tree's walk.** An `Open` that makes a new root, or opens the root again, adds a job of kind `walk` on darktable's `SystemBackground` queue, as its background thumbnail job (backthumbs) runs. It has no progress, so it shows in neither the spinner nor the jobs window. It waits until the root's own photos are listed, then walks the whole tree under the root (`ops::walk`, on a thread of its own). It sends `Walked { open, folders, done }` in batches of at most 64 folders, each folder waiting at most 250 ms, naming the open that made the root. Each `WalkedFolder` holds its folder, its raws counted by the decoder's extensions, its subfolders, or why it could not be read ([library.md](library.md#the-trees-walk)). An `Open` inside the tree leaves it running. A new root, a `Close` or the session's end cancels it.

**All are notices.** Each but `Volumes`, `CardIn` and `CardOut`, which carry no open number, is about one open and comes once. A chunk is part of a listing, never the whole of a topic. `Subfolders`, though whole, is sent once an open, as `Opened` is. A thumbnail answers one ask. A thumbnail is one event per photo rather than per command, since each is its own job of darktable's queue and its pixels are large. A remote client is to receive it encoded. The remote protocol's `Sync` is to send the open folder's listing again to a client that joins late ([session-protocol.md](session-protocol.md#remote-clients)).

Today the whole folder is listed and its sidecars read before the first chunk. Chunks sent as the listing goes are planned with bulk listing (the library's step 7, [roadmap.md](roadmap.md#the-librarys-steps)).

### In the app: one reducer

Built ([gui.md](gui.md#a-frame)). Events enter the app in one place, `Mirror::apply(event) -> Vec<Reaction>` in `crates/app/src/mirror.rs`, free of egui and tested by feeding it events.

- **Draining.** `App::drain`, first in `App::logic`, takes the session's events and applies each. eframe runs it while the window is minimised too, so a save or a job's end is taken in while nothing is drawn.
- **Drawing.** Panels draw from the mirror each frame. A cache derived from it compares a generation number the mirror raises: the Browser's thumbnails' textures compare the folder's (`FolderState::generation`), raised with every change of the folder or its thumbnails.
- **Reactions.** What must happen once in reply to an event, the reducer returns as a `Reaction`, which `App::drain` carries out: `Reaction::Jobs(Show)`, the jobs window opening as the person's own job starts or updating, its rows a fold of `Event::Job` alone once decision 72 is built ([gui.md](gui.md#in-the-app)); `Reaction::Preview { through, preview }`, an export preview handed to the Export tool; and `Reaction::FolderOpened` and `Reaction::FolderFailed`, for the recent folders. Planned, `Reaction::Notice`, a notice for the app's one queue (decision 118).
- **Refusals.** A refusal's command number drops that command's pending value and the save it would have waited for. `Saving` keeps the set of unsaved command numbers, so a refused change never leaves "Not saved yet" behind.
- **Stale events.** The mirror drops what an earlier open left on its way (`PhotoState::stale`).
- **The app's own state.** The app's own changes, a theme, a setting, a tab, are its state, with no event.

**The library's events in the app** (`crates/app/src/folder.rs`, held by the mirror):

- The mirror keeps the number of the latest folder open or close and drops every `LibraryEvent` naming another open. A thumbnail's and a capture time's carry their folder's open's number. `Walked` is the exception: it is taken by the number of the open that made the session's tree, which later opens inside it keep, so the walk goes on while a folder chosen in the tree is shown. A walk of an earlier tree, or after a close, is dropped.
- It accumulates the photos from `Listed` chunks until `done`, then takes the capture times from `Taken`. It keeps the order the Browser draws, the browser bar's sort of the listing (`FolderState::order`), worked out again as each of them comes and as the sort changes.
- A `Failed`, or the folder's job ending `Cancelled`, ends the open. The job's id is noted from its `Added`, whose `command` is the open's number. `Opened` and `Failed` come back as reactions for the recent folders, and the folder's job never opens the jobs window.
- Each `Thumbnail` is kept with the listing by photo and size, its picture or `None`, with the generation it came at, so the thumbnails go with their folder.
- Each `PhotoThumbnail` is kept the same way with the photos alone, by path and size, where its path is among them. So one asked for by an earlier set of photos alone and no longer among them is dropped. Photos opened alone again keep the thumbnails of those among them still, and a folder's opening drops them all.
- Each `PhotoRating` sets the rating of the photo alone at its path, where it is among them, as `Rated` does (`FolderState::rated`).

### Notices for the user

`Event::Notice`, for what the person should hear of that is no job and no failure. It is a notice in this document's sense, sent once. Built with its `message` alone, for a tool's fallback taken (decision 126) and for a tool an auto adjust's run left as it was (decision 143), which the app says over the photo for a status message's time, darktable's log's 5 s, until decision 118's queue. Planned, with the library's step 12 ([roadmap.md](roadmap.md#the-librarys-steps)) and decision 118's step 118.5: `Event::Notice { severity, key, message, photo }`.

| Field | What |
| --- | --- |
| `severity` | `Info`, something that ended, or `Problem`, something gone wrong that needs the person |
| `key` | A later notice of the same key replaces the one a client shows, as a second rename re-paired replaces the first, and a client withdraws a problem by it once resolved: optional for `Info`, required for `Problem`, which every producer's test holds |
| `message` | A message id with its arguments (decision 57), never translated text |
| `photo` | Optional: the photo it is about |

How it shows is each client's. The app's mirror returns it as `Reaction::Notice`, its words said over the photo as the shell's status message, for 5 s. Planned: a result for `Info` and a problem for `Problem` in the one notice queue, in the bottom lane over the photo. A result stays for its time, a problem until closed, with no history of them (decision 118; [gui.md](gui.md#notices-and-states)). The CLI shows none. `-d event` logs it with its message id, as every event.

### `-d event`

`-d event` (`signal` an alias, darktable's name for its domain; `apertrust_base::log::ALIASES`) logs each event sent with its kind, its numbers and its topic, and each drain with its count and kinds, a run of one kind counted (`Saved ×2, Failed`). With `-d verbose` it also logs, once a second while events are sent, how many of each kind were sent, to catch a storm.

### Against darktable

darktable's signals were read at the tag (`src/control/signal.c`, `signal.h`, `control.c` and their raise and connect sites).

| # | darktable | Apertrust | Why |
| --- | --- | --- | --- |
| S1 | One global bus, `DarktableSignals`, 51 signals; any code connects handlers, disconnected at its cleanup | No bus: the session's events go to one reducer per client | The engine–UI rule; immediate mode redraws from state; nothing left connected (#15662) |
| S2 | A raise on the GUI thread runs its handlers inside the raise (`g_main_context_invoke_full` on the owning thread) | An event is applied at the client's next drain, never inside the code that caused it | #4584's deadlock; the lock order `develop.c:1416` works round |
| S3 | `DEVELOP_MODULE_REMOVE`, `IMAGE_EXPORT_TMPFILE` and `LOCATION_CHANGED` stop a worker until the GUI has run | No producer waits on a client; a question is a notice and an answering command | Decisions 17 and 18; a remote client may never answer |
| S4 | `dt_control_signal_block_by_func` round a module's own raise | The numbers: a client knows its own change by `through` and shows its pending value until a report includes it (decision 17) | The block works only through S2's re-entrancy |
| S5 | Signals carry ids; each handler reads the database and caches again | Events carry what a client shows; a collection's photos read by page | #4584, #9042; a remote client cannot re-read cheaply |
| S6 | Six handlers per thumbnail (`thumbnail.c:1463`) | The grid draws from the mirror | #5381 |
| S7 | Some changes raised per image | One event per command or batch, chunks, progress at 0.5 s | #7111, PR #8080 |
| S8 | No stated order between signals | [Order and delivery](#order-and-delivery)'s guarantees, held by tests | `color_picker_proxy.c:355`'s FIXME |
| S9 | `dt_control_log`'s translated text, a ring of two | `Notice` with a message id and arguments (decision 57), a severity and a key, shown in the app's bottom lane, two results at most, a problem kept until closed (decision 118) | Decision 36; a problem never vanishes unread |
| S10 | Redraw signals by area, `CONTROL_REDRAW_ALL`, `_CENTER`, `NAVIGATION_REDRAW` | `request_repaint`; egui draws the whole frame | Immediate mode |

Kept from darktable:

- one event per thing that changed, named as darktable's where they map:
  - `COLLECTION_CHANGED` as `CollectionChanged`, with its reason and property;
  - `SELECTION_CHANGED` as the selection's fact, `Selection`;
  - `IMAGE_INFO_CHANGED` as `PhotosChanged`;
  - `FILMROLLS_IMPORTED` as an import job's end;
  - `DEVELOP_MIPMAP_UPDATED` as a still's or a thumbnail's arrival;
  - `DEVELOP_PREVIEW_PIPE_FINISHED` and `DEVELOP_UI_PIPE_FINISHED` as `Frame` and `Readout`;
  - `CONTROL_PICKERDATA_READY` as `Picker`, a picker's reading ([pickers.md](pickers.md#events));
- a worker's events queued for the GUI thread, as `G_PRIORITY_HIGH_IDLE` queues them;
- nothing sent after shutdown;
- `-d signal`.

### Tests

- **The session, built.**
  - In `session/tests/numbering.rs`:
    - `every_event_states_whether_it_is_a_fact_or_a_notice`: every variant's kind through an exhaustive match, so a new variant must state its kind. It covers every `JobEvent`, sent by jobs that report their whole row, each job's five values facts of its own, and `-d event`'s line naming each kind;
    - `a_batch_s_refusal_comes_before_its_values_and_its_values_before_its_frame`;
    - `through_never_decreases_over_a_drag`, over the values, frames, scopes readings and saves.
  - In `session/tests/tasks.rs`:
    - `a_job_s_events_reach_the_client_in_order_its_added_naming_its_command`, one job reporting its whole row and one its title and progress alone;
    - `the_observer_keeps_each_job_shown_from_its_added_to_its_end`, with whether it can be cancelled, its other events leaving the map as it was;
    - the refused cancel numbered in `a_session_ends_with_a_gpu_job_that_cannot_be_cancelled_in_flight`.
  - In `session/tests/pickers.rs`: `a_reading_follows_the_frame_it_measured`, and a `Picker` with no reading before another photo's events in `the_picker_turns_off_as_another_photo_opens_and_its_readings_never_arrive`.
  - In `outbox.rs`: `no_event_is_lost_while_three_threads_send_and_a_fourth_drains`, `a_burst_wakes_the_client_once_and_a_send_after_a_drain_again`, `nothing_is_sent_once_the_client_drops_its_handle` and `a_drain_s_kinds_count_runs`.
- **A geometry drag's placement, built (decision 181).**
  - In `session/moved/tests.rs`: `the_outline_is_the_input_of_the_last_projective_run_through_the_whole_run`, over a bend before the run, an unchanged shift before the one that changed and nothing changed.
  - In `session/tests/moved.rs`: `a_placement_s_outline_is_where_the_step_s_geometries_put_the_photo_s_corners`, for a rotation with No cropping, one with Largest area, one of a turned photo and a Crop margin step.
- **A photo opening, built (decision 77).** In `session/tests/opening.rs`: `an_open_s_events_come_in_order_named_by_its_number`, `a_command_on_the_edit_before_the_photo_is_live_is_refused_and_writes_nothing`, `a_newer_open_cancels_the_older_whose_decode_runs_alone_and_is_never_uploaded` (the decode held by `TestCommand::HoldDecode`), `a_decode_failing_after_opened_fails_the_open` and `an_open_s_picture_is_the_cache_s_rendered_thumbnail_else_the_embedded_one`; `OpenPreview`'s kind in `session/tests/numbering.rs`'s `every_event_states_whether_it_is_a_fact_or_a_notice`. In the app: `mirror/tests.rs`'s `a_photo_opens_in_stages_read_only_until_it_is_live`, `a_stale_open_preview_is_dropped`, `rendering_shows_only_a_second_after_the_click_while_not_live` and `a_not_live_refusal_shows_nothing_and_a_late_failure_ends_the_open`; `tests/photo_opening.rs`'s `a_photo_opening_shows_its_values_disabled_until_it_is_live`, with the tooltip, and `a_photo_opening_shows_its_picture_unmarked_then_rendering`, with the snapshots `opening-picture` and `opening-rendering`. Through a real session on synthetic raws (`session::testing`, the engine's `testing` feature): `a_real_session_opens_a_photo_in_stages`, `a_real_session_s_view_only_photo_ends_not_editable` and `a_real_session_switched_quickly_shows_only_the_last_photo`.
- **The app's reducer, built:** event sequences in, the mirror and its reactions out, with no egui.
  - `crates/app/src/mirror/tests.rs`:
    - a drag;
    - a frame replacing the last and clearing a failure;
    - refusals with and without an earlier unsaved change;
    - a failed save;
    - a failed open with stale events dropped;
    - a scopes failure;
    - a job from added to ended;
    - the engine stopping;
    - opening another photo.
  - `mirror/export_preview/tests.rs`: the preview floor.
  - `mirror/latest.rs`: a fact kept by its `through`.
- **The selection, built (decision 37).**
  - In `session/selection/tests.rs`, the selection's state alone: `each_command_sets_the_selection_in_the_listing_s_order`, `a_range_runs_from_the_active_photo_in_the_client_s_order`, `a_command_leaving_the_active_photo_out_closes_it`, `unedited_selects_the_photos_with_no_edit`, `opening_a_photo_outside_the_selection_selects_it_alone`, `a_photo_outside_the_collection_is_refused`, `a_folder_listed_again_drops_the_photos_gone_from_it`, `the_active_photo_stays_selected_before_the_next_fact`, `the_open_photo_s_edit_outlasts_a_listing_of_its_folder`, `the_open_photo_s_edit_outlasts_its_folder_s_first_listing`, `a_photo_closed_during_a_listing_keeps_its_edit_through_it`, `the_selection_is_worked_out_only_when_it_may_have_changed`, `a_folder_opened_again_under_another_spelling_tells_its_photos_so`, `a_listing_under_way_brings_its_photos_into_the_collection`, `a_photo_closed_before_its_first_listing_brings_it_stays_edited`, `a_photo_opened_alone_is_selected_only_while_active`, `a_photo_selected_from_a_listing_replaced_stays_until_one_is_done_without_it`, `a_photo_abandoned_unsaved_is_read_as_its_listing_finds_it`, `a_photo_closed_unsaved_reads_as_listed`, `a_reading_cancelled_leaves_no_photo_but_not_its_replacement_s`, `a_photo_no_listing_has_brought_stays_in_the_selection_told` and `the_writer_s_classification_wins_over_the_listing_under_way`, `a_listing_under_way_gives_the_photos_it_brought_its_edit_state`, `a_photo_told_selected_can_be_named_by_a_command`, `a_refresh_replaced_leaves_the_edit_state_it_found`, `a_cancel_after_the_listing_is_done_keeps_the_photos`, `reopening_the_active_photo_keeps_the_selection`, `a_photo_whose_open_failed_leaves_the_collection`, `a_name_not_in_utf_8_is_not_held` and `a_photo_whose_edit_state_is_not_known_is_not_unedited`, and Previous's `previous_puts_back_the_earlier_selection_and_swaps_with_it`, `previous_with_no_earlier_active_photo_closes_the_one_open` and `previous_putting_back_the_selection_as_it_stands_is_told`.
  - In `session/tests/selection.rs`, through a session on synthetic raws:
    - `a_session_keeps_the_selection_of_the_folder_s_photos`: each command, a refusal, opening outside the selection and inside it, Unedited after an edit, the active photo closing and a folder listed again with a photo gone;
    - `unedited_reads_the_photo_as_its_own_batch_changed_it`: a change and `Unedited`, or a change and Select None, taken as one batch;
    - `a_panicked_turn_tells_the_selection_with_no_active_photo`: the photo a panic closes, through every command its turn took;
    - `a_folder_closed_while_the_handle_drops_counts_for_the_selection`;
    - `a_listing_cancelled_leaves_the_folder_with_no_photo`;
    - `a_cancel_after_the_last_chunk_was_sent_keeps_the_listing`;
    - `a_command_and_a_chunk_in_one_batch_apply_in_the_order_sent`;
    - `a_photo_whose_write_failed_reads_as_listed`, `a_photo_a_panic_closes_mid_gesture_reads_as_listed` and `a_photo_saved_then_closed_by_a_panic_reads_as_its_sidecar` and `a_cancel_queued_as_the_handle_drops_counts_only_when_taken`;
    - `photos_opened_alone_are_the_collection`: each command over photos of two folders opened alone, a photo of their folder not among them refused, `Unedited` by a sidecar their job read, and photos opened alone again and a folder replacing them;
    - `photos_alone_read_before_a_stuck_sidecar_count_at_once` and `a_session_ends_at_once_while_a_photo_alone_s_sidecar_read_is_stuck`: a sidecar's read held as on a share that does not answer (`selection::stall`, a test hook);
    - `previous_puts_back_the_selection_before_its_last_change`:
      - Previous refused with nothing earlier;
      - putting back the selection before a `Set`, a Select None, a `Set` of one and an `Open` outside it with its active photo opened under its number;
      - swapping;
      - the active photo moving and a command that changes nothing recording nothing;
      - a photo gone since left out and the nearest made active;
      - and another folder leaving none, `previous` told throughout.
  - `Selection`'s kind is in `every_event_states_whether_it_is_a_fact_or_a_notice`.
  - In the app:
    - `mirror/selection/tests.rs`'s `the_mirror_keeps_the_session_s_latest_selection`, `an_earlier_open_failing_late_stops_showing_its_photo_selected`, `a_range_sent_after_an_open_that_fails_runs_from_no_photo`, `a_range_keeps_its_anchor_when_an_earlier_open_of_the_same_photo_fails` and `a_range_drops_its_anchor_when_its_open_fails_after_a_fact_told_the_open`;
    - `src/selection/tests.rs`'s tests of the Browser's gestures, among them:
      - gestures before the session's next fact (`the_selection_sent_shows_until_a_fact_includes_it`);
      - Previous Selection following the photo the session made active (`previous_selection_shows_the_photo_the_session_made_active`, `previous_selection_then_a_command_that_tells_nothing_still_shows_its_photo`, and `mirror/selection/tests.rs`'s `previous_selection_shows_the_session_s_photo_at_the_first_fact_to_include_it` and `a_failed_write_reported_before_previous_selection_s_photo_is_kept`).
- **The view, built (decision 99).** In `session/tests/view.rs`: `a_view_is_no_command_on_the_edit`, `a_view_is_kept_across_photos`, `a_photo_commits_the_view_s_clamp_once_it_is_live`, `a_turn_maps_the_view_onto_the_same_point_of_the_scene`, `a_view_change_sends_the_view_fact_once_a_batch`, `a_resize_that_moves_the_placement_sends_the_view_fact`, `a_frame_says_its_place_at_fit_and_at_fill` and `a_pan_inside_the_margin_renders_nothing`, the `View` fact with no frame; `View`'s kind in `every_event_states_whether_it_is_a_fact_or_a_notice`, and its `through` in `through_never_decreases_over_a_drag`. In the app, `mirror/tests.rs`'s `the_mirror_keeps_the_session_s_latest_view`.
- **The history, built (decision 78).** In `session/tests/history.rs`: `a_photo_opens_with_its_history_after_its_values_not_yet_live`; `one_history_a_batch_that_changed_it_and_none_during_a_gesture`, its `through` never decreasing and the steps it shares with the last fact the same `Arc`s; `go_to_moves_the_end_and_undo_brings_back_the_steps_an_edit_after_it_dropped`, its `undo` and `redo` naming a `GoTo` (`Move::GoTo`) and Redo's fallback step; `a_step_of_two_tools_is_two_steps_in_one_batch_which_one_undo_takes_back`, the steps' source and note as the `Step` gave them, their batch, and `undo` and `redo` naming both (`Move::Steps`), `held` holding them after the Undo and none after the Redo; `History`'s kind in `every_event_states_whether_it_is_a_fact_or_a_notice`.
- **The library, built.** In `crates/library/src/ops/tests.rs`: `an_open_reports_the_folder_its_subfolders_and_every_photo_with_its_edit` (every edit state, subfolders sorted with the hidden one left out, chunks in order, done once), `an_empty_folder_sends_one_empty_chunk_done`, `a_missing_folder_or_a_file_fails_without_opening`, `a_cancel_between_chunks_ends_the_open_with_no_chunk_done`, `a_cancel_while_the_folder_is_read_sends_nothing` and `a_cancel_returns_at_once_while_a_call_into_the_folder_is_stuck` (a listing held by `listing::stall`, a test hook); `listing::tests::names_sort_as_a_file_browser_lists_them`. In `session/tests/folders.rs`: `a_folder_opens_as_a_job_whose_events_name_the_open` and `a_second_open_cancels_the_first_and_a_close_the_second`, and each `LibraryEvent`'s kind in `numbering.rs`'s `every_event_states_whether_it_is_a_fact_or_a_notice`. In `crates/app/src/folder/tests.rs`: the reducer's side, among them `a_second_open_drops_the_first_one_s_late_events`, `a_close_empties_the_folder_and_drops_what_the_reading_still_sends` and `a_reading_cancelled_through_its_job_ends_the_open_with_no_reason`. Planned: one `CollectionChanged` per change.
- **A job's events, built in base (decision 72):**
  - the throttle's table for each of the four values and the four on one clock (`crates/base/src/jobs/progress.rs`);
  - the control sending the first and last of each before `Ended`, and a held one once due, as the body sets another or waits;
  - `Ended` carrying the outcome, offers, failure and time, and a panic as `panicked` (`crates/base/src/jobs/tests.rs`).
  - The export's, in `crates/engine/src/export_job/tests.rs`:
    - its events in order, from `Added` with its title at 0, total, folder and queued detail to `Ended` with its outcome (`an_export_s_events_come_in_order`);
    - its failure's cause, photo and file and its `Retry` (`a_refused_readback_render_fails_the_photo_and_writes_no_file`, `a_photo_s_failure_is_its_own_and_the_destination_s_ends_the_job`);
    - a destination that does not answer stopping the job before any photo within the bound, every photo left for Try again (`a_destination_that_does_not_answer_stops_the_job_before_any_photo_within_the_bound`);
    - no `Retry` after a cancel or a refusal (`a_cancel_mid_photo_leaves_no_temporary_file`, `a_cancel_after_a_failed_photo_offers_no_retry`, `a_refused_export_offers_no_retry`).
  - Try again through the session:
    - `RetryJob` exporting the photo that failed alone, its edit as it is then, its `Added` naming `retries`, refused a second time and for a job that offered none (`a_failed_photo_tried_again_exports_alone_once`);
    - the photos that failed and those not reached, in order, after the destination ended a job (`the_retry_of_a_job_its_destination_ended_takes_the_photos_failed_and_not_reached`);
    - each keeping its `$(SEQUENCE)` and the first count's `_$(SEQUENCE)` (`a_retry_keeps_each_photo_s_sequence`, `a_retry_numbers_a_pattern_with_no_variable_as_the_first_export_did`);
    - the latest 64 kept, each taken once (`session/tests/tasks.rs`, `the_latest_64_retries_are_kept_and_each_is_taken_once`).
  - The app's fold, in `crates/app/src/jobs/tests.rs`, events in and rows out:
    - an export's whole sequence (`an_exports_events_fold_into_its_row`);
    - a folder's reading through the same code (`a_folders_reading_folds_through_the_same_code_and_never_opens_the_window`);
    - a failure in words with its retry;
    - a cancel ended cancelled or, with a failure, failed;
    - the window opening only for a user queue's job this app started;
    - Try again sending `RetryJob` once and the new row taking the failed one's place (`try_again_sends_retry_job_and_its_row_takes_the_failed_one_s_place`);
    - a refused one leaving the row failed (`a_refused_try_again_leaves_the_row_failed_and_is_not_waited_for`).
- **The remote protocol.** Built (decision 108): `session/tests/protocol.rs`'s `every_event_round_trips_through_json`, every event but `Frame` to JSON and back, every variant of `Event`, the library's, job, export, batch and cache events and `SessionError` covered through exhaustive matches, so a new variant fails it until it has a sample. Planned: the rest of [session-protocol.md](session-protocol.md#tests)'s.

### What is planned

- **The `View` fact to a client that syncs mid-session**, with the remote protocol.
- **`CollectionChanged`**, with darktable's reason and property, with the first change to a collection ([Lower crates report through an observer](#lower-crates-report-through-an-observer)).
- **Notices for the user**, `Event::Notice`'s `severity`, `key` and `photo`, shown through the app's one notice queue (decision 118), with the library's step 12 ([Notices for the user](#notices-for-the-user)).
- **`Event::Batch`**, a style on several photos and its Undo across photos, built (decision 109).
- **The remote protocol**, with MCP, its first client (decision 108; [session-protocol.md](session-protocol.md#remote-clients)): each connection's `ClientId`, and a client's renders, scopes readings, readouts, stored samples and Export's preview facts of its own topic, keyed by its `ClientId` and sent to it alone, as `ExportPreview`'s is (decision 90). Every event but `Frame` is serializable already (108.1, [Tests](#tests)).
