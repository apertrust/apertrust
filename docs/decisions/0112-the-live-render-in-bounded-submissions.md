# 0112. The live render in bounded submissions

## Context

The window and the engine share one wgpu device and its one queue ([0017](0017-threads-and-the-engines-session.md)), and a queue runs its work in order. A live frame is one submission ([0018](0018-one-submit-gate-for-the-engine-and-the-window.md)), so while a slow render runs the window's own frames wait behind it. egui-wgpu's `get_current_texture` blocks on the UI thread until the frames queued behind the render have run. The window, a slider's knob with it, moves at the render's rate. A Colour Equalizer drag with its guided filter renders for 78 ms on the Radeon 780M, 72 ms on the M4 and 39 ms on the RTX 5060 at 1424×1899.

A second cause sits beside it: `Gated` holds the submit gate round every eframe callback, the acquire's wait for its surface image included, both behind queued GPU work and for vsync. So each submission of the engine's waits up to a display frame for the gate, longer during a resize, whose reconfigure holds the gate while the GPU finishes the work already submitted.

darktable stays smooth because its interface never touches the compute device's queue: GTK draws on the CPU and its pipes run on worker threads. The editors that, as Apertrust, share their window's queue keep the work ahead of each window frame short: Greycard bounds its background work to 8 ms submissions, half a frame at 60 Hz, and CalibRaw cuts its workers' renders into chunks by measured cost. How does the live render stop holding the window back, at 60 Hz, with the same frame on every computer?

## Decision

**A, built at Fit and in the zoomed view: the live render in bounded submissions.** The fitted viewport's render and the detail pipeline's are cut into chunks between passes, and between the row strips of a longer pass (below). Each chunk is its own submission through `GpuContext::submit`, with at most two in flight. The frame is bit-identical to the one submission's.

- **Chunks from the last render's times.** Each chunk takes passes in order while the sum of their GPU times, measured by timestamps in the last render, stays within the bound.
  - **A plan taken in place** keeps each pass's time. A pass whose dispatches change size in it, as every pass after a geometry drag's held frame, which grows a few pixels a step, keeps its last time scaled by the ratio of its workgroups (`Chunking::resized_time`), floored as an export's tile's is (below). A line pass's workgroups count its lines, not their length, so its time is scaled by its lines alone, an error a drag's few pixels a step make negligible.
  - **A rebuilt pipeline** takes its passes' times from the pipelines before it: the one it replaces, and the times that one carried but never ran, newest first, so a time passes through each rebuild until a render measures the pass again, which replaces it. The fitted pipeline's come from the fitted ones, the detail's from the detail's (`PassTimes`, `Pipeline::take_pass_times`, as an export's later rounds take theirs). A pass is matched by its operation's id and instance, its entry point, and how many passes of that entry point come before it in its operation. A matched time is scaled by its workgroups as in place. Across a rebuild the sizes can differ more than a drag's step: a viewport that grows, or a release that takes a time the lowered pipeline measured. A line pass's time is then low by about the ratio of its line lengths, still far nearer than its size's estimate. A tiled pipeline's tiles share one time for each pass, the last tile's, scaled to each tile's workgroups. Every pipeline carries its times through a rebuild, an export's or the detail's round tiles as well as the live frame's. So a drag's first held step, its release and a geometry joining the plan are cut by the times the renders before them measured.
  - **A pass with no time** is given the time its size says, 4 ms per million invocations (`chunks::untimed_ms`). That is a pass with no match in the pipelines before it (an operation just added, an entry point none of them ran), every pass of a pipeline with none before it, and every pass on a device without timestamp queries, where no pass has a time. So a plan of thousands of small tiles' passes is a few hundred submissions, not one a pass. A pass that costs more is found by the render after, where the device has timestamp queries. On a device without them, the estimate stays.
  - **Why the times are kept:** a line pass, one invocation a line, is a fiftieth to a hundredth of its time by its size. On the Sony ILCE-6400's raw at 1680×1528 with the Colour Equalizer on, a rotation drag's steps, taken in place, keep their chunks within about 12 ms: the longest 11.1 to 12.6 ms on the Radeon 780M. A render by sizes groups the Colour Equalizer's line passes into one chunk of 20 to 33 ms on the 780M and 13.3 ms on the RTX 5060, at a drag's first held step, at its release and where a geometry joins the plan; at the first held step decision [0181](0181-a-geometry-drag-moves-the-last-frame-in-the-viewer.md) moves the last frame, so a long chunk there is a hitch. After a lowered drag on the Radeon 780M the release rebuilds from the lowered pipeline, whose guide ran the short blur with other entry points, so by the replaced pipeline's times alone the fitted `blur_columns2` and `blur_rows2` would find no match, take 0.01 to 0.04 ms by their sizes and pile into one chunk: the release's longest chunk went from 30.2 to 30.4 ms to 50.0 to 51.2 ms. Carried through the lowered pipeline, they take the fitted pipeline's times from before the lowering. The RTX 5060, whose lowered scale of 1/√2 keeps the same blurs, is unaffected.
  - A pass's time, kept, scaled or carried, is the pipeline's time for it: the planner reads it, and so does a slow drag's cost ([0132](0132-a-lower-scale-while-a-slow-slider-drag-lasts.md)), as it reads a time scaled in place. A pass longer than the bound is cut into row strips where it takes them (below), and is a chunk of its own where it does not. A render within the bound stays one submission, as an exposure change on the RTX 5060 is. The planner is a pure function of the times and the bound.
- **The bound,** `CHUNK_BOUND`: about 12 ms of GPU time now, one chunk per window frame under today's gate. About 4 ms once the gate shrinks or goes (below).
- **Two in flight.** Chunk i + 2 is submitted once chunk i's work is done (`on_submitted_work_done`, polled without waiting every 0.25 ms, [0017](0017-threads-and-the-engines-session.md)). The GPU is to stay busy between chunks, a target rather than a guarantee: chunks shorter than the poll can both finish before it. A window frame waits for at most the chunk under way and the one after it, plus any turn of its own queued before them: a job's step, the scopes' count, a sample-only render (decision 79).
- **The last chunk** holds the copy into the display buffer and the timestamps' resolve and copy. A picker's probe and a readout's pass stay in the chunk of their operation's last pass, their copies into staging with them. The frame is published once the last chunk is done. A sample-only render ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)) stays a turn of its own, short and not chunked, outside the two in flight. Each chunk settles the cache points, the edit cache and the scratch's results it wrote at its end, so their keys always match their buffers.
- **No command between a frame's chunks.** Commands that arrive while a frame's chunks run wait in the channel and are taken, coalesced, at the engine thread's next turn. A later command's `write_buffer` of its uniforms would reach the chunks still to submit, mixing two edits in one frame. Between them, a geometry drag's waiting steps are read for the last frame's placement alone, which writes nothing on the GPU, and applied at the next turn ([0181](0181-a-geometry-drag-moves-the-last-frame-in-the-viewer.md)).
- **A render already stale when a new value arrives is finished, not dropped.** The newest value wins at the next render ([0017](0017-threads-and-the-engines-session.md)'s coalescing).
- **The zoomed view** ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)): one frame is a sequence of bounded turns, published with its last. The detail's chunks come first and the fitted frame's follow in a frame of their own. Where decision 99 joins the two in one encoder, the fitted passes' chunks come first and the detail's after them, one frame. A whole-image round's tiles are cut as the detail's passes are, and each tile's chunks are waited for before the next. On a 61 MP photo one tile holds the guided filter's whole-image passes, 2.2 s of GPU time together, none longer than 73 ms.
- **Background work** ([0057](0057-jobs-as-darktables-control-jobs.md)): a job's step comes only after the live frame's last chunk, one step on the GPU at a time, each step within spike X1's bound, unchanged.
- **An export's renders** ([0056](0056-export-as-an-engine-job.md)), built:
  - They are cut the same way, here and in its job, so no submission of one runs for seconds, past a driver's limit, amdgpu's 2 s.
  - A pass with no time yet is a chunk of its own, its size placing only its row strips (`Chunking::Measured`).
  - A line pass's size, one invocation a row, says a thousandth of its time. A first round's last tile runs the guided filter's whole-image passes with none timed before. On a 61 MP raw on the M4 that is one submission of 1.7 s, or 13 chunks the longest 486 ms by their sizes, or 55 to 59 ms a chunk a pass.
  - In the job each chunk is a step. Its timestamps are mapped with the last as the readback is, so the next tile is cut by its times. A tile of another size at the photo's edge is cut by those times scaled by its workgroups, each no shorter than the pass's untimed estimate, or than its measured time where that is shorter. A round of tiles after the first takes the times the rounds before it measured for the passes they share, scaled the same way, so its first tile is cut by them too.
  - The bound is never traded for throughput. Through the job a 61 MP default export's tiles took 1.2 to 1.3 s on a busy M4, against 0.9 to 1.0 s in a step a tile, the waits between steps. They take 0.66 s in 143 steps on a quiet one, where every edge tile a chunk a pass took 0.75 to 0.82 s in 351. Rendered here, two in flight, it costs nothing measurable.
- **The cost target:** a chunked frame's time from its command at most 3% over the one submission's. Measured on the X-T5's 40 MP raw at 2400×1600, over 30 exposure changes, one submission's round trip costs:
  - 0.45 ms on the Radeon 780M (8.79 ms against 8.33 ms of GPU time);
  - 0.35 ms on the RTX 5060 (1.93 against 1.56 ms).

  The round trip is the recording, `queue.submit`, the 0.25 ms poll and reading the timestamps. Two in flight are to hide most of it behind the GPU.

**The gate's second cause, planned with wgpu 31.** wgpu 30 fails a reconfigure while another thread submits, which is why the gate exists. wgpu's trunk no longer does: [#10296](https://github.com/gfx-rs/wgpu/pull/10296) makes `configure` unconfigure first and wait for the queue with no failure, and [#10675](https://github.com/gfx-rs/wgpu/pull/10675) holds the queue's submission lock round the HAL's configure, so submissions on other threads wait for it. Once wgpu 31 and an egui-wgpu on it are out, and a stress test of resizes during renders passes on the M4, Linux and Windows, the gate shrinks to a reconfigure's own span, or goes. The bound then drops to about 4 ms.

**What the UI thread waits for:** its turn at the gate; a reconfigure's wait for everything submitted; and the acquire of its surface image, which waits for the GPU work queued before its earlier frames, the engine's included. Today that is up to a whole render; with A, at most two chunks, plus any turn of its own queued before them: a job's step, the scopes' count, a sample-only render (decision 79).

**The target:**

- With A under today's gate, a window frame time under about 20 ms (Done for A, below).
- 60 Hz once the gate shrinks with wgpu 31 and the chunks drop to about 4 ms.
- 120 Hz needs chunks of about 2 ms: planned later.

**Scope.** The viewport at Fit first, then the zoomed view, then an export's renders. **Row strips, built:** at 100% and on 61 MP photos a pass can be longer than the bound (one full-resolution pass 27 to 29 ms on the M4 and the 780M). Such a pass is cut into row strips when both of these hold:

- It takes decision [0014](0014-row-strips-for-images-over-one-binding.md)'s row strips, or bands (`Pass::bands`: a kernel that takes its rows from its header with its images bound whole, as demosaic's and the downscale's).
- The plan binds its images whole.

It is cut into as few strips as keep each within the bound by its share of the pass's time, its last or the one its size gives it, at most 16. Each strip is a unit the chunks are cut between. Each binds the images whole with its rows in its header, so the strips are byte for byte the whole pass.

On the M4, at Fit and at 100% on the 7R V's 61 MP raw, the longest submission of a drag's step is 13.4 to 14.2 ms at the median of its steps, against 25 to 28 ms whole. That is past the bound by what a pass's time moves between renders. On the Radeon 780M it is 11.8 ms against 25.2 ms whole. On the RTX 5060 no pass is longer than the bound.

**Measurement, before A and after it:**

- in the app under `-d perf`, a line once a second while a gesture or a render is under way, giving:
  - the window's frame interval (median, 95th percentile, worst and how many passed 20 ms);
  - its CPU time (eframe's `frame.info().cpu_usage`);
  - the rest of the frame, the interval less the CPU time: the acquire, the present, vsync's pacing and any idle time, not a wait (the gate's wait is measured in the engine, next);
- in the engine under `-d perf`, the time `GpuContext::submit` waits for the gate, logged above 0.5 ms, and per render its submissions, their summed gate wait, the GPU time and the wall time;
- checks that need no code: Mesa's overlay layer with `acquire_timing` on Linux, and the Metal HUD (`MTL_HUD_ENABLED=1`) on macOS.

**Done for A:** the window's frame time stays under about 20 ms during a render of 100 ms or more, on the Radeon 780M, the M4 and the RTX 5060. **A hand check before A is built:** whether the whole desktop stutters on the 780M during a long render, the GPU's hardware queue being shared by every app; a bounded chunk would help there too.

**B, built after A: a lower resolution while a slider moves,** designed in [0132](0132-a-lower-scale-while-a-slow-slider-drag-lasts.md). At Fit, a slider drag whose step the passes' last measured times put past 16.7 ms renders through the fitted pipeline at a lower scale. The scale goes down a step of half the pixels at a time, to a quarter of the side. It is chosen once for the gesture, tried on its first steady lowered step and dropped for a sharper one where that step does not pay, then held until the gesture ends. Every other render, the release (`done: true`) first, is at the fitted scale, as decision 99's `detail_pending` does for a zoomed drag. It is a lower scale of the fitted pipeline itself, not a third pipe. During a geometry drag it is the scale [0016](0016-geometry-for-operations-that-move-pixels.md)'s hold holds (#1135), never a second one. The scopes and the Colour picker's frame samples follow the lowered frame; a tool's picker measures nothing in it.

## Options considered

- **A small preview pipe, as darktable's:** rejected by decision 99, a third size whose values would differ from the fitted view's; and it does not bound the window's wait.
- **Decoupling the window's drawing from the queue:** egui and wgpu offer no way to draw the window elsewhere. Present modes change how many frames queue, not that they queue behind the render, and drawing the interface on the CPU needs a host copy of the photo every frame.
- **A second queue or device:** wgpu has one queue per device. A second device on the same adapter is still the graphics ring with RADV, so on the 780M nothing runs in parallel without a compute-only queue family, reached only through `unsafe` hal code. The frame would also cross by a host copy each frame or per-backend interop.
- **B alone:** it helps drags only, and is unbounded: an expensive operation still holds the window for its whole render.
- **Dropping a stale render** at a chunk boundary, as darktable's pipe stops at the next module: it can starve a continuous drag, the photo updating only when the pointer pauses.
- **Chunks of about 4 ms under today's gate:** each chunk could wait a display frame for the gate, starving the GPU.
- **Driving the main window's painter in the app now,** the gate held round `configure` alone: egui-wgpu configures inside its paint, so it needs a painter of the app's own or a fork. It is also the gating of selected callbacks that decision 18 found fragile.
- **One chunk in flight:** the GPU idles for each round trip, 0.35 to 0.45 ms a chunk. **A fixed number of passes a chunk:** a full-resolution pass and a viewport one differ by twenty times.
- **For a rebuilt live pipeline, starting with no times,** each pass by its size: the line passes grouped into chunks of 20 to 33 ms on the Radeon 780M.
- **Times from the replaced pipeline alone,** without those it carried: a release after a lowered drag on the 780M finds no match for the fitted blurs, and its longest chunk is 50.0 to 51.2 ms. **Accepting that chunk:** a hitch at every such release.
- **A chunk of its own for each untimed line pass,** as an export's gives each untimed pass: about 30 more chunks in a render with none timed, and a slower one. Kept to the passes with no match, it needs every pass to declare that it walks lines.
- **A line pass estimated by the pixels it walks:** each pass would declare its line length, and it is still a guess for every pass, where the pipelines before it have measured nearly all of them.
- **For an export, a pass with no time grouped by its size,** as the live frame's: the guided filter's line passes in chunks of up to 486 ms on the M4. **A job's render in one step of all its chunks, submitted one after another:** each submission within the bound, but a step of seconds, which a window's frame waits behind; and a step makes one submission at most ([0057](0057-jobs-as-darktables-control-jobs.md)).

## Consequences

- Decision 18's frame of one turn becomes a sequence of bounded turns, and its account of what the UI thread waits for gains the acquire; decision 17's does too. Decisions 99 and 57 order the detail's chunks and the job steps after them.
- Tests:
  - the chunked frame equal to the one submission's byte for byte on the fitted, detail and tiled viewport pipes;
  - an export in chunks, here and handed, untiled in row strips and tiled through first rounds, on Bayer and X-Trans, equal to one a submission a render;
  - the planner's chunks within the bound but for a single pass, a pass with no time alone, and the last chunk holding the copy and the timestamps;
  - a pass resized in place keeping its time scaled by its workgroups, and a rebuilt pipeline's passes taking the times of the pipelines before it, matched and scaled, a time carried through a rebuild that did not run it, a measured time replacing a carried one, and a pass with no match taking its size's estimate;
  - the turns' order;
  - a command sent during a frame's chunks rendering only in the next frame.

  The golden cases do not move.
- The plan (roadmap, Phase 2, Smooth dragging): the measurement and the hand check, A at Fit, A in the zoomed view, row strips, the gate after wgpu 31, then B; 120 Hz later.
- The photo's own rate is each operation's speed, unchanged by A: the colour equalizer's guided filter (#702) and fusion in Phase 2.
