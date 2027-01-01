# 0179. Slow setup work runs as a job, not on the engine thread

## Context

Planning runs on the engine thread and takes 0.06 to 0.3 ms a change ([engine.md](../engine.md#session-and-threads)). Lens correction's distort mode searches the radii where lensfun's inverses change their decision (`Rim::of`, `crates/op/lens/src/lensfun/rim.rs`; [0166](0166-lens-correction-ported-from-darktable-5-8-0.md)) inside its `prepare`, so a plan waits for the search. Half the database's inverses take under 0.1 ms. The worst take 117 to 138 ms on the 16 threads of a Ryzen 7 8845HS and 0.66 to 0.78 s on one of its cores, and up to three run a plan: the distortion's, red's and blue's. A photo opened in distort mode, a new focal length, aperture or distance, and TCA's top moved past an eighth of a binade by the scale each start them. An operation crate cannot reach the session's jobs, and the operation interface had no way to say that a plan is waiting for something. Background work is a job ([0057](0057-jobs-as-darktables-control-jobs.md)).

## Decision

**Setup work that may take long runs as a job where the plan is built on the engine thread, and the live frame is planned again when it ends.** Built: the interface and the session's part. Planned: Lens correction's and the clients'.

**The interface** (`apertrust-plugin`):

- **`ImageContext::defer_setup: bool`**, for `prepare` alone. True in every plan the engine thread builds: the live viewport's, its tiles', the zoomed detail's and its rounds', the live photo's rendered thumbnail's and the values report's plan of the notes. False, its default, everywhere else: an export's plans on its job's worker, the golden harness's, the CLI's own renders and every test's. Where it is true, `prepare` does no setup work that may take long. It uses what the operation has kept, renders as it can without the rest, and reports what is missing. The default is the plan that waits, so a plan that forgets to set it is slow, never inexact.
- **`Prepared::deferred: Vec<SetupWork>`**, the setup work `prepare` left out, empty for most operations and wherever `defer_setup` is false. `SetupWork { key: Vec<u8> }` is plain data, the operation's own bytes naming the work, enough to run it.
- **`Operation::run_setup(&self, work: &SetupWork)`** runs it on a job's worker and keeps the result where the operation's `prepare` finds it. It has no GPU and returns nothing; the default does nothing, for an operation that never defers.
- **The plan keeps them** as it keeps notes ([0171](0171-an-operations-notes-come-with-its-render-its-lists-on-request.md)), each with its operation, once however many tiles prepare it.

A key in `Prepared` and a method on the operation keep `Prepared` plain data, compared and cloned as the plan compares it, and keep the interface one a declarative package can implement later: a WebAssembly component exports a function, never a closure.

**The session:**

- For each deferred work of a live plan, it adds an `operation-setup` job on `SystemForeground`, deduplicated by the operation's id and the work's key, so a running equal discards the new one and a queued one moves to the top (0057). It is quiet: no progress, so no row in the jobs window and no spinner. Its body calls `run_setup` and never checks for a cancel: at the session's end it finishes, one search at most.
- When it ends, it sends the engine thread's inbox `Inbox::SetupDone`, which wakes the thread as a command does. The thread then plans the live frame again. Lens correction's tables now hold the exact decisions, so the plan's keys differ and the frame renders from Lens correction on, with no command from a client.
- **A frame rendered from a plan with deferred work is marked pending,** `Frame::setup_pending`, as the zoomed view's interim is (`Frame::detail_pending`, [0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)), and a client never takes it as the photo's last word. The exact frame follows when the job ends. The app draws the pending frame at once and the exact one in one cut, and the viewer bar's quiet "Rendering…" shows only if the exact frame has not come about a second after the edit, as for an interim. The search's worst is 0.14 s on 16 threads, so a person rarely sees it. The CLI's `preview` and MCP's render wait for a frame not pending, and report a frame still pending as such.
- The rendered thumbnail of the live photo is never rendered from a plan with deferred work. It waits for the job's end, so nothing inexact reaches the disk cache.
- The values report's plan of the notes starts no job: a note never depends on the search.
- An export waits. Its plans are built on its worker with `defer_setup` false, so it searches there and always renders the exact decisions.

**Lens correction:**

- Where `defer_setup` is true, `prepare` takes each inverse's decisions kept for the same top, and for an inverse with none `Rim::default()`'s, the f32 test, as past the search's top. It returns one `SetupWork` for each missing inverse, the inverse and its top as the key. `run_setup` searches it and keeps the result.
- The rim's cache keeps 24 (inverse, top) entries, where it kept 8, so the viewport and an export beside it do not push out each other's decisions.

## Options considered

- **Seed the cache as the photo opens,** through an `Operation::warm` hook: it covers opening alone, not a new focal length, aperture, distance or scale, and still changes the interface.
- **A thread inside the lens crate, with no re-plan:** a thread outside the jobs breaks 0057, and the viewport would stay on the f32 test until some other change planned it again.
- **Lowering `MOST_TRIED`,** so no search lasts long: the f32 fallback becomes common, and the viewport and every export lose lensfun's decision on more lenses.
- **A closure in `Prepared` that runs the work:** `Prepared` would no longer be plain data, comparable or cloneable, and a declarative package could not return one.
- **Reusing `Frame::detail_pending`:** its meaning is the zoomed view's, always false at Fit, and clients place the frame by it.

## Consequences

- `ImageContext`, `Prepared`, `SetupWork` and `Operation::run_setup` in `apertrust-plugin`; `Plan`'s deferred work, the `operation-setup` job, `Inbox::SetupDone` and `Frame::setup_pending` in `apertrust-engine`; the app, the CLI and MCP reading `setup_pending`; in `apertrust-op-lens`, `prepare`'s deferred path, `run_setup`, a look-up of the rim's cache that never searches, and its 24 entries.
- Tests: `prepare` with `defer_setup` and nothing kept gives `Rim::default()`'s rows and one work per missing inverse, and after `run_setup` `Rim::of`'s; a photo opened in distort mode publishes a pending frame and then, with no command, the exact one; an export's plans defer nothing; the notes plan starts no job.
- Planning stays on the engine thread and never waits for a search. Every export, and every frame a client takes as final, holds lensfun's decisions.
- [engine.md](../engine.md) (Planning, Jobs, Open questions), [plugins.md](../plugins.md) (The interface, The image context), [events.md](../events.md), [0057](0057-jobs-as-darktables-control-jobs.md)'s callers and [ports/lens-lensfun.md](../ports/lens-lensfun.md) describe it.
