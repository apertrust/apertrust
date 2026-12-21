# 0077. A photo opens in stages

## Context

Opening a photo is one step on the engine thread. The step does these things in order:

- decodes the raw (135 to 245 ms at 61 MP on the M4);
- uploads it;
- reads its sidecar;
- compiles its kernels (38 to 303 ms);
- renders its first frame (302 to 388 ms for the 61 MP Sony 7R V).

Until all of it is done, the Viewer says "Opening …" and the Tools panel shows every tool at its defaults, drawn disabled. `Opened`, `Values` and the first `Frame` then come together. On WARP the first open compiles the viewport's kernels in 0.9 s on a Ryzen 7 8845HS ([0080](0080-workgroup-memory-written-before-it-is-read-and-not-zeroed.md)).

Opening should feel instant, in three stages: at once a picture of the photo, within milliseconds its tool values, then the live frame. That raises four questions:

- how the picture and the early values reach clients, within decision 59's facts and notices;
- what the session does with an edit before the pipeline is live;
- where the picture comes from, keeping decision 43's rule that the engine opens no folder by itself;
- how quick switching through a folder behaves, with decision 57's cancel.

Principle 2 constrains the picture: what is not the engine's render of the edit must not be measured or worked on as if it were.

## Decision

**A photo opens in three stages,** each a state every client sees. Built, the session's side and the app's.

| Stage | When | Viewer | Tools panel | Events |
| --- | --- | --- | --- | --- |
| 1. The picture | The click's frame, then within tens of milliseconds | The best picture in hand, its own shape fitted to the room, unmarked | The photo left's values, drawn as they were and taking no input until 150 ms after the switch, then drawn disabled; with no photo shown before, every tool at its defaults, drawn disabled | `OpenPreview` |
| 2. The values | Milliseconds after the `Open` | The same picture, in the place the live frame will cover | The photo's values from its sidecar, drawn as live and taking no input until 150 ms after a switch from a live photo, then drawn disabled | `Opened`, `Values { live: false }` |
| 3. Live | Once the raw is decoded, uploaded and rendered | The live frame, in one swap, the picture fading out over it in 120 ms unless the system asks for reduced motion; then scopes | The values, enabled | `Values { live: true }`, then `Frame` |

**The photo left stays in the Tools panel until the next photo's values come.** A switch goes from one photo's values to the next's with no frame of defaults between. The opening state shows only where the opening is slow:

- **For 150 ms from a switch away from a live photo** (`HELD_PLAIN`, counted from the first switch while it lasts), the values shown are drawn as a live photo's. These are the photo left's values and then the next photo's before it is live. They look enabled to the eye and to screen readers, with no tooltip of the opening and nothing new announced. But they take no input: no processing tool's section takes a press, a drag or a hover, and a control there with the keyboard's focus loses it. A next photo live within that time changes nothing in the panel but its values.
- **From 150 ms on,** until the photo is live, they are drawn disabled with the tooltip "Opening IMG_2041…", as a photo opening is drawn.
- **Nothing of them reaches the next photo.** As the open is sent, the changes pending, the colour picker and the scopes reading go. Every command on the edit is dropped, and History's rocker on a step rests. History, the applied styles and the photo's facts stay the photo left's, with them. The Styles tool and the Metadata tool's rating row keep their look for the 150 ms. A choice made meanwhile runs only as the photo takes it.
- **The next photo's `Opened`** takes its history and facts; its values, which may come in a later drain, replace the photo left's. An open that fails, or whose values have not come 1 second after the first switch while they are held, as long as the app waits before "Rendering…", ends with every tool at its defaults, drawn disabled.

**The session's side.** `Open(path)` saves and closes the photo before it, cancels the earlier open's job, and adds a job of kind `open` on `SystemForeground`, with no progress, so it is never shown ([0057](0057-jobs-as-darktables-control-jobs.md)). Its body, on a job worker:

1. **The rendered thumbnail.** It reads the largest of the photo's rendered thumbnails in the cache, through the library's thumbnail cache, stale or not, since a reader may show a stale picture meanwhile ([0076](0076-the-cache-kinds-limits-and-control.md)). If it finds one, it sends it as `OpenPreview`.
2. **The metadata and the sidecar.** It maps the raw once for the whole open. It reads the raw's metadata without its pixels (a metadata read in `apertrust-raw`, rawler's decode with `dummy`), its EXIF, and its sidecar, after the edit writer's writes of that file, clamped as an opened edit is. It hands them to the engine thread, which sends `Opened(Photo)` and `Values { live: false }` while this open is still the latest.
3. **The embedded picture.** Where step 1 found no rendered thumbnail, it reads the camera's embedded picture at the longer side of the last `Resize`, never larger than the picture itself. It sends the picture as `OpenPreview`. Where there is no embedded picture, it sends `OpenPreview` with no picture.
4. **The decode.** It waits for the session's one decode slot through `Context::wait`, so a cancel ends the wait, then decodes. A result whose open was cancelled meanwhile is dropped; otherwise the raw goes to the engine thread.

**The engine thread's side.**

- **Kernels.** As an open's decode starts, the engine thread plans its pipeline from the edit and the image context and compiles its kernels, so they are ready when the raw arrives. Kernels are kept across photos, keyed by kernel and entry point: decision 37's kernels for the session's life, built with this.
- **The first frame.** When the raw arrives for the latest open, it is uploaded and rendered. That batch sends `Values { live: true }`, then the `Frame` or the render's failure.
- **The early image context equals the decode's.** A corpus test holds them equal for every sample. Where they differ on a file, the session takes the decode's, its live `Values` reports the values over it, and `-d raw` logs the difference.

**The protocol** ([0059](0059-one-event-system.md)):

- **`Event::OpenPreview(OpenPreview { open, picture, source })`**, a fact, `Fact::OpenPreview`.
  - `picture` is 8-bit RGBA, upright, its pixels shared (`Arc<[u8]>`), as a thumbnail's; `source` is `Rendered` or `Embedded`; there is no picture where the photo has neither.
  - It is the open photo's picture until its first live frame. A client takes it only for its latest open and before that open's live frame, and `Sync` sends it only while the photo is not live. A remote client receives it encoded.
- **`Opened(Photo)`** comes at stage 2. It carries what the metadata, the EXIF and the sidecar give: the path, the open's number, the camera, the size at full resolution, `view_only`, the shooting data and the image context. The decode and upload times leave it, for `-d perf`.
- **`Values::live`** is false from `Opened` until the pipeline is live, and true from the batch of its first live frame. It is part of the fact, so a client joining late, or sent only the latest values, knows whether the photo is live.
- **A failure after `Opened`**, of the decode or the upload, is `Failed(Open { open, error })`, as before: the photo is closed and none is open.
- **Order.** The engine thread sends `Opened`, `Values { live: false }`, then `Values { live: true }` and the `Frame`. The job body sends `OpenPreview` through the outbox, as a thumbnail's job does, so only the open's number orders it against the rest. The job looks for its cancel just before it sends it, and a client drops a stale one by its number.
- **The CLI and MCP** see the same events. `export` and `preview` wait for the frame, as now. A client that edits waits for `Values { live: true }`, as the CLI's in-process helpers and the planned MCP adapter do.

**Until it is live, the photo is read-only.**

- Every command on the edit (`on_edit`), from an `Open` until its live values, is refused as `SessionError::Refused { command, error: NotLive }`, changing nothing and writing nothing.
- Commands not on the edit run as ever: `Resize`, `Scopes`, the jobs', `Export` and `Library`.
- The app draws the values disabled, so it sends no such command; the keys on the edit (a reset, later Undo) are disabled with them.
- An opening photo has no unsaved change, so a newer open closes it with nothing to write.

Refused, not queued:

- A queue would hold commands on the edit while later ones not on the edit run, so `through` could no longer say how many commands a report includes. Holding every command instead would hold a newer `Open`, which quick switching needs taken at once.
- A held change would apply to a photo the person has not yet seen rendered.
- An open that fails, or is replaced, would refuse the held commands anyway, only later.

**The picture for stage 1.**

- **In the frame of the click,** the app shows the best picture its mirror already holds for that photo: the largest thumbnail the Browser has received. It is scaled to the place the photo takes. Before the photo's values, that place is the photo's own shape fitted to the room. From the values on, it is the place the live frame covers. This is the app's own state, with no round trip. `OpenPreview` replaces it when it is larger or rendered.
- **The session's order:** the largest cached rendered thumbnail (at most 1024 pixels, step 6's), else the camera's embedded picture at the Viewer's size, else none, the Viewer saying "Opening IMG_2041.ARW".
- **The session fetches it,** not the app through the library's `Thumbnails`. So it comes with no folder open (one photo from a terminal), to every client, at the panel's size, and with the open's number. The cache is the handle the binary hands the session ([0076](0076-the-cache-kinds-limits-and-control.md)) and the raw is the file the `Open` names, so the engine opens no folder by itself ([0043](0043-settings-and-apertrusts-folders.md)).
- **No mark.** The picture is shown scaled to the place the photo takes, the place the live frame covers once the photo's values have come, with no mark, badge or words over it. Until the live frame there is no scopes graph, no clipping overlay, no value under the cursor, no zoom past fit and no on-photo control, and the swap to the live frame is one swap.
- **Two quiet hints instead:**
  - while the photo is not live, the disabled controls' tooltip says why, "Opening IMG_2041…", a message id with the file's name, from 150 ms after a switch where the photo left's controls are drawn;
  - only if the photo is still not live about 1 second after the click (a slow share, lavapipe or WARP), a quiet "Rendering…". It is never over the photo, and it is gone when the live frame arrives. As built, it sits in the viewer bar beside its other contents. Planned, it moves to the caption after the file name, a state drawn where it lives ([0118](0118-notices-over-the-photo-states-where-they-live.md)). A fast open shows nothing.

**Switching quickly**, as with the arrow keys through a folder:

- **Every open is taken at once** and cancels the open before it: a queued job leaves at once (J14), and a running body stops at its next check. An older open's stage 2 reaching the engine thread late is dropped.
- **One decode at a time.** The newest open waits for the decode slot, and an older one still waiting is cancelled. A decode under way for a cancelled open runs to its end, since rawler cannot be stopped mid-decode, and its raw is dropped, never uploaded. So at most one raw is decoding beside the live one.
- **Each switch** shows the mirror's thumbnail in its click's frame, then its `OpenPreview` and its values. Only the open holding the decode slot decodes and compiles.
- **Clients** drop a replaced open's events by its number, as the app's mirror does.

**No low-resolution first render** between stages 2 and 3, for now.

- It cannot shorten the decode, which every render needs.
- From step 6 the rendered thumbnail already shows the edit's look.
- It would be darktable's preview-pipe shortcut that [0063](0063-departures-from-darktable-and-views-below-full-scale.md) rejects, and a second swap.
- **Measured first:** the first live frame's time split by pass (`Frame::timings`) on the M4, the RTX 5060, the Radeon 780M and lavapipe. A low-resolution first render could save at most the raw stage's and demosaic's share, less their cost at a quarter of the pixels.
- It is proposed as a decision of its own only if that saving is above 250 ms on a hardware GPU for a photo with no rendered thumbnail.

**Decision 37's open question, what a thumbnail shows before Apertrust's render, is settled.**

- Apertrust's rendered thumbnail of the photo's edit where the cache holds one, else the camera's embedded picture, else the file name.
- Unmarked everywhere: in the Browser, as darktable shows its thumbnails, for the opening photo in the Viewer, and in a still cell before its still (Phase 3).

**Timings and tests.**

- **Timings.** Each open logs its stages under `-d perf`: from the `Open` to `OpenPreview` with its source, to `Opened` and the values, to the decode's start and end, to the upload, and to the first live frame. The app logs its click to the first painted picture.
  - Recorded on the M4 and a software GPU (lavapipe, WARP when its workflow runs), and on the RTX 5060 and the Radeon 780M as they are reached.
  - For the 7R V (61 MP), the X-T5 (40 MP X-Trans) and the 40D (10 MP), with the file cache warm and cold, the session's first open and a later one, from a local SSD and from the NAS.
  - Quick switching: 20 photos at 30 a second, the last one's time to live, the decodes run and the peak memory.
- **Pass marks on the M4 from a local SSD:**
  - the picture in the click's frame where the mirror holds a thumbnail, else `OpenPreview` within 100 ms;
  - the values within 50 ms of the `Open`;
  - the live frame no later than today's one-step open.
- **Tests:**
  - an open's events in order and named by its number;
  - a command on the edit before live refused as `NotLive`, writing nothing, and taken after;
  - a second open before the first's decode ends, the first never uploaded and sending no live values or frame, one decode at a time (a decode held by a test hook, as `HoldFolder` holds a folder);
  - a decode failing after `Opened`;
  - the metadata read's image context equal to the decode's for every corpus sample;
  - `OpenPreview`'s order of sources;
  - in the app, the mirror and its kittest checks: the picture on the click, the values read-only, the swap and the controls enabled in one frame, a replaced open's picture dropped.

## Options considered

- **One step on the engine thread, as now:** the values, the picture and the frame arrive together. They arrive 0.5 to 0.9 s after the click at 61 MP on the M4, and over half a minute on WARP's first open. The engine thread is held throughout.
- **`Values` before `Opened`,** with a state saying the photo is not live: a client needs the photo's image context, which `Opened` carries, to show the views of its pending values, so `Opened` comes first.
- **A `Live` notice at stage 3** in place of `Values::live`: whether the controls take a change is state, which a notice neither resends to a client joining late nor keeps when a remote queue coalesces.
- **Edits queued until live:** `through` no longer counts what a report includes, or a newer `Open` waits; above.
- **Edits accepted at stage 2** against the metadata's image context and rendered once live: each change would be made against a picture that does not show it.
- **The Tools panel at its defaults from the click until the next photo's values:** every switch blinks, the controls going to their defaults for a few frames and back.
- **The photo left's controls drawn disabled from the click:** the panel dims and comes back on every switch, though most switches bring the next values within 150 ms.
- **A preview mark on the opening photo and on stills:** the swap is usually under a second, a mark that flashes draws the eye to the one moment best not noticed, and a thumbnail is understood to be approximate.
- **The app fetching the picture** through the library's `Thumbnails`: nothing with no folder open, no other client gets it, it is capped at the grid's sizes, and it reads the raw beside the open.
- **A low-resolution first render:** above.
- **Several decodes at once** while switching: up to seven raws of 122 MB each in flight, slowing each other, for photos the person passed.

## Consequences

- **`apertrust-raw`** gains a metadata read without pixels, held equal to the decode's by a corpus test.
- **The session** gains:
  - the `open` job and the decode slot;
  - `Event::OpenPreview` and `Fact::OpenPreview`;
  - `Values::live` and `SessionError::NotLive`;
  - kernels kept across photos.
- **`Photo`** loses its decode and upload times, and decoding leaves the engine thread for the live photo too ([0017](0017-threads-and-the-engines-session.md)).
- **The app's mirror** gains the opening states, the photo left's values held at a switch, the viewer bar its "Rendering…" after about 1 second (planned, the caption's, [0118](0118-notices-over-the-photo-states-where-they-live.md)), and the editing tabs the read-only values with their tooltip. The CLI's helpers that edit wait for `Values { live: true }`.
- **On Linux,** rawler's `RawSource::new` populates the whole mapping as it is made, so the values wait for the whole file: the measurements say whether a mapping that is not populated is needed upstream. Compiling kernels off the engine thread is an open question ([engine.md](../engine.md#open-questions)).
- **The roadmap** lists it in Phase 2's folder mode, before the ways in (step 9b). The rendered thumbnail as stage 1's first source waits for step 6's rendered thumbnails; until then the embedded picture comes first.
