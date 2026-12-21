# 0018. One submit gate for the engine and the window

## Context

The window and the engine share one wgpu device ([0017](0017-threads-and-the-engines-session.md)), and eframe reconfigures the window's surface on the UI thread as the window resizes. wgpu-core fails a reconfigure when another thread submits while it waits for the queue (`ConfigureSurfaceError::GpuWaitTimeout`). wgpu's default handler turns that into a panic, and eframe reconfigures inside winit's resize callback, which on the Mac cannot unwind. Catching the error does not recover: egui-wgpu has already recorded the new size and the next frame fails validation. How do the engine and the window share the GPU so this cannot happen?

## Decision

**The engine and the window take turns at one submit gate.**

- **The gate**, `SubmitGate` on `GpuContext`: a lock the holding thread may take again, since a toolkit's callbacks nest. Turns are given in the order asked, so a waiting thread enters after the hold under way, however soon its holder asks again.
- **Every engine submission goes through `GpuContext::submit`**, which holds the gate for `queue.submit` alone. Nothing in the engine calls `queue.submit`.
- **The window:** the app runs eframe on its own winit event loop (`eframe::create_native`, `EventLoop::run_app`) inside `Gated`, which holds the gate round every eframe callback. So every reconfigure runs while the engine cannot submit, on every platform: at start, during and after a resize, and when a frame finds the surface out of date. Dialog windows hosted beside eframe's run inside the same turns.
- Nothing waits for the engine thread while holding the gate except through `SubmitGate::released`, which frees it for the wait and takes it again, after a panic too. `Session`'s drop joins its thread so.
- **A frame is one turn:** the render, its copy into the display buffer and its timestamps in one submission (`Pipeline::render_then`). The scopes' count stays a second, so a failure of theirs never costs the frame. Planned: a frame in bounded turns, chunks of about 12 ms of GPU time, at most two in flight, its copy and timestamps in the last ([0112](0112-the-live-render-in-bounded-submissions.md)).
- **The gate's hold includes the acquire.** `Gated` holds the gate through the whole callback, so through egui-wgpu's `get_current_texture`, which waits for the window's surface image behind queued GPU work and for vsync. Each submission of the engine's therefore waits for its turn up to a display frame, longer during a resize, whose reconfigure holds the gate while the GPU finishes the work already submitted ([0112](0112-the-live-render-in-bounded-submissions.md)).

**What the UI thread waits for:**

- A submission asked for before its callback, the CPU time of one `queue.submit`.
- A reconfigure's own wait, which wgpu-core makes for everything already submitted on a shared device. It is a few milliseconds behind an edit at viewport size, longer behind a photo's first render.
- The acquire of its surface image, which waits for the GPU work queued before its earlier frames, the engine's included. That is up to a whole render while a frame is one submission, at most two chunks once it is cut, plus any other turn queued before them, such as a job's step ([0112](0112-the-live-render-in-bounded-submissions.md)).

**Resizes:** the photo's new size goes to the engine only once the window has kept its size for 150 ms; meanwhile the last frame is drawn bilinearly scaled to the size the next will have.

**Errors:** an uncaptured error on the window's device is logged under `gpu`, each kind once and up to 16 kinds, never a panic. A start that fails returns an error, where eframe would only log it.

## Options considered

- Gating only the callbacks that can reconfigure: fragile, since eframe also paints from other callbacks on some platforms, and a missed path aborts the app.
- Holding only the viewport's size during a resize: other submissions still run during a step.
- Catching wgpu's failed reconfigure: does not recover (above).
- A patched wgpu-core that waits until the queue is empty: a fork to carry through every update.
- A second device for the engine: frames would reach the window only through a host copy.
- Submitting the engine's work from the UI thread, or a gate that lets in whoever comes first: the UI waits on renders, or a frame waits seconds.
- A turn for each of a frame's render, copy and timestamps.

## Consequences

- The `desktop-architecture` skill and the GPU rule in AGENTS.md and [standards/gpu.md](../../standards/gpu.md) hold it.
- Long submissions lengthen a reconfigure's wait and hold the window's frames behind them, so background work is bounded per submission ([0057](0057-jobs-as-darktables-control-jobs.md)), and the live frame is to be ([0112](0112-the-live-render-in-bounded-submissions.md)).
- wgpu's trunk no longer fails the reconfigure ([#10296](https://github.com/gfx-rs/wgpu/pull/10296), [#10675](https://github.com/gfx-rs/wgpu/pull/10675)). Planned with wgpu 31: once a stress test of resizes during renders passes on the M4, Linux and Windows, the gate shrinks to a reconfigure's own span or goes. The reconfigure's wait stays, and the live frame's chunks drop to about 4 ms ([0112](0112-the-live-render-in-bounded-submissions.md)).
