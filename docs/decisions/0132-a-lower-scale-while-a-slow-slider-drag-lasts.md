# 0132. A lower scale while a slow slider drag lasts

## Context

Decision [0112](0112-the-live-render-in-bounded-submissions.md)'s A keeps the window at its rate while a slow render runs, but the photo still follows a drag at the render's own rate. Its B, a lower resolution while a slow drag lasts, left four things to design: the trigger and its budget, the scale, what the scopes and pickers read meanwhile, and how the drag settles.

The slowest slider known is the Colour Equalizer with its guided filter: 72 to 78 ms a render at Fit on the M4 and the Radeon 780M at 1424×1899 (#702). On the Sony 7R V's 61 MP raw at 2400×1600, its drag through the session at Fit takes 119 ms a step to the frame on the M4 at the median, 133 ms at the 95th percentile.

How its cost falls with the scale decides what a lower scale can buy. The drag measured through the viewport pipe at five sizes, on the M4 (Metal), the 7R V, one release run each, 10 steps of `colorequal.sat_red` from 1 to 1.5:

| Viewport | Linear scale | GPU a step, median | Share of the fitted | To the frame, median |
| --- | --- | --- | --- | --- |
| 2400×1600 | 1 | 120.8 ms | 1 | 132.6 ms |
| 1697×1131 | 0.71 | 73.9 ms | 0.61 | 80.9 ms |
| 1200×800 | 0.5 | 43.9 ms | 0.36 | 49.5 ms |
| 849×566 | 0.35 | 27.0 ms | 0.22 | 37.6 ms |
| 600×400 | 0.25 | 26.2 ms | 0.22 | 34.5 ms |

Its per-pixel passes scale with the pixels (`sample` 1.39 ms at 1, 0.05 ms at 0.25). Its recursive Gaussians do not: each invocation walks one line in order, so a line pass is latency-bound and scales nearer the side, and stops shrinking about 0.35. At 0.25 they are most of the step: `blur_rows2` 11.9 ms over 15 dispatches, `blur_columns2` 4.8 ms. The step's CPU work, the re-plan and the operation's setup, is about 4.4 ms on top at every scale.

## Decision

**At Fit, a slider drag whose step would pass a budget renders its steps through the fitted viewport pipeline at a lower scale.** The scale is chosen once for the gesture, from the passes' last times, measured or carried through a rebuild (decision [0112](0112-the-live-render-in-bounded-submissions.md)). It is tried on the first lowered step and then held until the gesture ends, or dropped once for the fitted scale where that step does not pay. The trial's verdict holds for the tool's next drags on the photo until the edit's operations, the viewport's bounds or the stage fitted in them change. Every other render, the release first, is at the fitted scale, so every settled frame is the fitted pipeline's, the same frame as without this decision. Built.

**Adaptive resolution while dragging** (`engine.lower_slow_drags`, Settings › Processing, its While dragging group) turns it off: a boolean, on by default, applied at once, so the next drag takes it and a drag under way keeps the scale it has. Off, no drag is lowered, every step renders at the fitted scale however slow its tool is, and nothing else changes. The app sends each change as `Command::LowerSlowDrags`; a session starts with it from `ViewOptions`, and `--conf engine.lower_slow_drags=false` gives it to the CLI, whose `preview --change` then keeps every step at the fitted scale.

```mermaid
stateDiagram-v2
    [*] --> Undecided: a gesture's first step
    Undecided --> Undecided: a pass has no time, the step rendered at the fitted scale
    Undecided --> Fitted: within 16.7 ms, no scale would halve it, or the tool's last trial of the scale did not pay
    Undecided --> Trying: past 16.7 ms, a scale that at least halves it
    Undecided --> Lowered: past 16.7 ms, a scale the tool's last trial kept
    Trying --> Lowered: its step's GPU time is a quarter or more below the fitted step's
    Trying --> Fitted: it is not, the gesture returns to the fitted scale
    Fitted --> [*]: any batch that is not the gesture's step
    Lowered --> [*]: any batch that is not the gesture's step, rendered at the fitted scale
```

### Which drags

- **A slider gesture:** the run of `SetControl { done: false }` on one tool (decision [0042](0042-numbers-shown-typed-and-stored.md)), or a `Step` of them. Its batch is a drag's step (`Engine::dragging`: the gesture's changes alone, with `FreeMemory`, a `View` of the view held and a test's own command, `Command::Test`, among them).
- **Never lowered:**
  - any drag while `engine.lower_slow_drags` is off;
  - a click, a typed value, a reset, an undo, a preset or any other completed change;
  - a picker's drag, whose picks read at the fitted scale ([Scopes and pickers](#scopes-and-pickers));
  - any drag past Fit ([Zoom](#zoom));
  - a geometry drag whose steps change only projective geometries, whose frames the Viewer moves, while `engine.move_geometry_drags` is on ([0181](0181-a-geometry-drag-moves-the-last-frame-in-the-viewer.md)).

### The trigger

- **The timings:** the per-pass GPU times the fitted pipeline already keeps for its chunks (`Pipeline::timings`, decision 112), each from the last render that ran the pass in its plan. They are this photo's, at this viewport's size, on this adapter.
- **The step's cost:** the sum of the times of the passes a step of this gesture reruns once under way. They run from the first operation the gesture's tool binds to the end of the plan the step renders (the plan decision [0016](0016-geometry-for-operations-that-move-pixels.md)'s hold gives, during a geometry drag). Passes a step reruns only because its plan changed, as the hold's first step reruns the downscale, are not counted.
  - It splits into `full` and `scaled`. `full` is the passes at full resolution:
    - up to and including the viewport's downscale (the raw stage, demosaic, the downscale);
    - every pass where the image fits the viewport undownscaled;
    - an operation's whole-image passes over the full-resolution image (decision [0015](0015-whole-image-passes.md)).

    `scaled` is the passes after it. Whole-image passes whose result the step keeps are not counted, nor, where the gesture freezes them (decision 176), a heavy operation's frozen passes. So such a gesture is lowered only where its frozen step still passes the budget, at the scale its frozen cost gives.
  - `Pipeline::drag_cost(plan, operation, frozen) -> Option<DragCost { full_ms, scaled_ms }>`, `None` where any of those passes has no time. `frozen` lists, as indices into the plan's operations, those a step would freeze, whose frozen passes are left out (decision [0176](0176-a-slow-slider-drag-freezes-a-heavy-operations-whole-image-results.md)); empty, every pass counts.
- **The cold start:** while the cost is `None` the gesture is undecided, and its steps render at the fitted scale. Each such render measures its passes. The first step whose passes all have times decides. After a photo opens, that is the drag's first or second step. After a tool's first change it is too, since the operation the change adds has no time yet. After a resize that rebuilds the pipeline, the times it carried decide at the first step. A pass has no time where no pipeline before it ran it, or on a device without timestamp queries, where a drag is never lowered.
- **The budget,** `DRAG_BUDGET`: 16.7 ms of GPU time a step, one frame at 60 Hz, the frame decision 112 aims for. A gesture whose cost is within it stays at the fitted scale: an Exposure drag, 7.3 ms on the M4 at 2400×1600.

### The scale

- **The steps,** `DRAG_SCALES`: 1/√2, 1/2, 1/(2√2) and 1/4 of the fitted scale, each half the pixels of the one before.
- **The model:** a step at linear scale `f` costs `full + scaled × f²`: the passes at full resolution keep their cost, the rest scale with their pixels.
- **The choice,** `drag_scale(cost) -> Option<f64>`, a pure function: the largest step whose predicted cost is within `DRAG_TARGET`, `CHUNK_BOUND`'s 12 ms, so a lowered step is about one chunk and leaves the window its frame; else 1/4.
- **Only where it helps:** where even 1/4 would not halve the step, `full + scaled / 16 > (full + scaled) / 2`, the gesture stays at the fitted scale. Its cost is in passes at full resolution that no scale shortens, as a White Balance drag's raw stage and demosaic, about 240 ms at 61 MP on the M4.
- **The minimum, 1/4:** a 600×400 frame at 2400×1600, enlarged four times, still shows tone and colour for judging the edit, and the colour equalizer, the slowest drag known, gains nothing below about 0.35 (the table).
- **The model under-predicts latency-bound passes**, the line passes above, which scale nearer the side. The target, below the budget, absorbs part of it; what is left is reported as the drag's remaining fixed cost, the colour equalizer's line passes and setup (#702). On the M4 the colour equalizer's 113 to 121 ms step predicts 1/4, which measures 26 ms of GPU time and about 35 ms to the frame.
- **A trial first:** the scale is a prediction, and the model above under-predicts passes that do not shrink with the pixels. So the first lowered step is a trial: once a step at the scale has times, `DRAG_GAIN` (a quarter) decides, by `pays`. A lowered step whose GPU time is at most three quarters of the fitted step's keeps the scale. Otherwise the gesture returns to the fitted scale for the rest of its steps, since a lower scale that does not pay costs sharpness for nothing. Until the trial's step has times the steps render lowered. A frozen and lowered choice (decision [0176](0176-a-slow-slider-drag-freezes-a-heavy-operations-whole-image-results.md)) is a trial too, judged against the frozen step at the fitted scale, and where it does not pay the gesture stays frozen at the fitted scale.
- **Remembered:** a trial's verdict holds for the next drags of the same tool on the photo, until the edit's operations, the viewport's bounds or the stage fitted in them change (`DragMemory`, kept in `Viewport::drag_memory`). A scale that did not pay is not tried again, and one that paid is taken at once with no trial, so a drag does not start soft and turn sharp every time. A verdict is kept for the choice it tried, its scale and whether it froze, so a drag whose times give another choice is tried afresh. The memory holds only the verdicts: the steps' times still make the choice.
- **Held for the gesture:** chosen once, kept or dropped once by the trial and never changed after it, so the photo's sharpness and place stay steady. A step of another gesture, with no release between, decides afresh.

### Rendering

- **The lowered plan** is the viewport pipe's, `Pipe::Viewport`, planned for the bounds times the scale, each side rounded. It is the same planner, with every operation at that scale as at any fitted scale and its lengths the full-resolution ones times the scale (decision [0015](0015-whole-image-passes.md)). It is a lower scale of the fitted pipeline, not a pipe of its own.
- **Its first step** reruns from demosaic's full-resolution cache point through the downscale; each later step from the edited instance, as now. Coalescing (decision [0017](0017-threads-and-the-engines-session.md)) and the bounded submissions (decision 112) are unchanged.
- **During a geometry drag** the lowered plan is the plan decision 16's hold is handed as the fitted one. So the hold restarts at the lowered scale and holds it within its band, its padding and headroom at that scale. There is one held scale, never a second. A slider drag's lowered step goes through the hold as well. Every one of `DRAG_SCALES` lies below `BAND`'s 0.8 of the fitted scale, so the first lowered step restarts the hold at the lowered scale, and every lowered step is planned by `plan_held`.
- **A lowered step plans at its scale alone,** once, as an ordinary drag's step plans (`Lowering::plan`). The fitted plan is made while the gesture is undecided, which chooses from it: its first step, or on a cold start each step until every pass has a time. After that, only where a step falls back to it: a scale that does not plan, a lowered trial that does not pay, or, past Fit, a kept step's plan that passes the budget beside the detail. A frozen and lowered trial that does not pay plans the frozen layout at the fitted scale, not the fitted plan. Only the fitted plan checks the trials' verdicts against the operations and the bounds, so a lowered step's are those the step that decided its gesture checked.

### Presenting

- **The frame carries its scale** in `Frame::place`: the place of the whole photo at the plan's scale, as a held frame's (`FramePlace::held`). A client draws it resampled to the fitted size, as it draws decision 16's held frame: its corners on the photo's corners, so the photo does not move as its sharpness changes. No client code is added.
- **Memory:** every buffer of a lowered plan is no larger than the fitted plan's, so it is taken in place in the fitted pipeline's buffers (`Pipeline::accepts`), with no allocation or rebuild. Where an operation's passes change with the scale, as where the downscale moves, it is rebuilt within the same budget. That rebuild gives each buffer the lowered plan makes one of the fitted pipeline's free buffers: one of its own size first, then the smallest larger one, the largest buffers first (`Reuse::Larger`, through `Pipeline::update_for_drag`). Where every buffer finds one, it holds no more than the fitted pipeline did, and the release takes those buffers back at their own size. wgpu clears a buffer it has just made at its first use, outside the passes' times: on the M4, `mire1.cr2`'s Exposure drag at 2400×1600, lowered to 1/(2√2), had a release of 63 to 68 ms with new buffers, and of 49 to 56 ms with the fitted ones taken back. The display pair follows the frame's size, as a held frame's does. It is a smaller pair at the first lowered step, and the fitted size's again at the settle.

### The settle

- **Every batch that is not a drag's step ends the lowering and renders at the fitted scale,** through decision 16's rule for a hold (`Engine::holds`, which counts a lowered gesture):
  - the release, `done: true`, even at the last step's value, where today the frame shown would be current;
  - a cancel (`CancelGesture`), rendering the edit it restores;
  - any other command on the edit, a resize, a `View` that moves the view, another photo, or any render that is not a drag's step, even one that fails. A drag's step that fails leaves the gesture lowered until then.
- **The settled frame** is the fitted pipeline's frame of the final edit, bit-identical to a fresh render of it. The lowered frames before it are the approximate picture [principle 2](../principles.md#2-what-you-see-is-true) allows while a slider moves faster than the photo can follow, and the release makes it exact again. It reruns from the downscale, about one full render: an estimated 130 ms for the colour equalizer on the M4 at 2400×1600, where a release at the last step's value renders nothing today.
- **Order:** one engine thread renders and publishes frames in the order of their commands, each `Frame::through` larger than the last, and a stale render is finished, not dropped (decisions 17 and 112). So a lowered frame never follows the settled frame of a later command, and a photo, view or gesture that supersedes it only renders after it.
- **History, saves and exports are untouched:** the scale is view state, never in the edit; a gesture's step is made and merged as now (decision [0078](0078-undo-redo-and-the-edits-history.md)).

### Scopes and pickers

- **The scopes** count the lowered frame, as they count every frame (decision [0019](0019-scopes-and-readouts-counted-on-the-gpu.md)), and **the Colour picker's frame samples** measure it: both only show, so they follow the drag, and the settled frame's replace them.
- **A tool's picker measures nothing in a lowered render** (decision [0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)). Its reading and key stay those of the last fitted render, so the settle's render, whose key differs, measures again and its reading follows.
- **No sample-only render reads a lowered plan:** a picker command is not a drag's step, so its turn ends the lowering and renders the fitted plan first, its probe in that render.
- So every reading a pick applies, and the latest that `PhotoMode(Settings)` applies again, is measured at its declared place in the fitted pipe.
- **Readouts** (decision 19) are counted as a tool's picker is: never in a lowered render. **The values under the cursor** (planned) show nothing while the frame shown is lowered, as while a zoomed drag shows the small frame.
- **Rendered thumbnails** are unchanged: a still reads the live pipe's images only at its own keys and sizes.

### Zoom

- **Only where the frame shown is the fitted pipeline's whole photo:** at Fit and Small, and at a Fill or factor the view renders at Fit.
- **Past Fit nothing changes:** the detail renders first, and a drag upstream of a whole-image round renders the fitted frame alone at the fitted scale, the detail pending (decision [0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)). The fitted pipeline beside a detail is never lowered. Whether such a drag's fitted frame is lowered too is measured after this is built.

### Measuring

- **Under `-d perf`** the engine's line for each live frame adds its latency (`Frame::latency_ms`, from the first command it answers to its publication) and its scale, with a lowered one marked. So a drag in the app gives its input-to-frame latency and its frame rate.
- **`apertrust-cli -d perf preview FILE --changes N --change OPERATION.PARAM=FROM:TO --drags 2`** makes the drag twice from its start, the second taking the first's verdict, and its step line says so (`its earlier trial paid`, or `did not pay`).
- **`apertrust-cli -d perf preview FILE --zoom 0.1 --changes N --change OPERATION.PARAM=FROM:TO`** drives the drag through the session at Fit (a factor below Fit's is Fit) and prints each step's latency and scale, then the release's.
- **Each pull request reports,** for the colour equalizer's drag on the 7R V at 2400×1600 and #702's workload at 1424×1899, before and after:
  - the median and 95th percentile input-to-frame latency;
  - the frame rate (frames over the drag's time, in the app under `-d perf`);
  - the release's final-frame latency;
  - the scale chosen and the passes still over the budget at it.

  It is measured on the M4 for development and the Radeon 780M for acceptance. **The bar** for a drag's step, input to frame at the median, is 16.7 ms on the M4 and a discrete GPU. It is 33 ms on an integrated GPU such as the Radeon 780M, whose bandwidth-bound passes keep it past one 60 Hz frame. Meeting 16.7 ms there waits for fusion ([engine.md](../engine.md#fusion)), after 0.1. An Exposure drag stays at the fitted scale.
- **Measured, the second pull request.** On the M4 (Metal), the 7R V's 61 MP raw at 2400×1600, 20 steps and the release, three runs each, before and after, with a release build each in its own folder. The before runs' spread is the GPU's, the first run of each set cooler than the next two:

| Drag | | To the frame, median | 95th percentile | GPU, median | Scale | The release |
| --- | --- | --- | --- | --- | --- | --- |
| Colour Equalizer, `preview --change colorequal.sat_red=1:1.5` | before | 121.4 to 187.5 ms | 124.0 to 211.3 ms | 122.4 to 188.4 ms | fitted | 10.4 to 13.8 ms |
| | after | 22.1 to 31.0 ms | 30.8 to 35.2 ms | 17.3 to 21.1 ms | 1/4 | 137.3 to 153.4 ms |
| Colour Equalizer through the session, `preview --zoom 0.1 --change colorequal.white_level=0:1` | before | 160.3 to 186.9 ms | 195.9 to 208.6 ms | 158.7 to 177.4 ms | fitted | nothing rendered |
| | after | 33.2 to 38.8 ms | 38.0 to 46.0 ms | 20.2 to 24.1 ms | 1/4 | 160.8 to 172.6 ms |
| Exposure, `preview --change exposure.exposure=0.7:1.7` | before | 9.1 to 11.2 ms | 10.4 to 12.9 ms | 8.2 to 10.2 ms | fitted | 7.7 to 8.8 ms |
| | after | 10.8 to 11.6 ms | 11.5 to 12.3 ms | 9.3 to 10.3 ms | fitted | 8.0 to 12.0 ms |

The colour equalizer's cost by the start's times, 118 to 145 ms, all at the viewport's scale, predicts 7.4 to 9.0 ms at 1/4. Its first lowered step, which reruns the downscale, takes 40 to 51 ms to the frame. At 1/4 its line passes stay over the budget, as the model under-predicts them. `blur_rows2` takes 8.9 to 10.4 ms over 15 dispatches and `blur_columns2` 4.4 to 4.9 ms. The release reruns from the downscale at the fitted scale. Where the pipeline takes its plan in place, each pass keeps the time its lowered dispatches took, scaled by their workgroups (`Chunking::resized_time`), and the release is cut by that estimate; where it is rebuilt, its passes take the times of the pipelines before it, scaled the same way, and the release is cut by those ([0112](0112-the-live-render-in-bounded-submissions.md)). On the GPU, measured with every pass a chunk of its own: about a fitted step and the downscale, 15 ms. Before, the CLI's release rendered from the colour equalizer and the session's rendered nothing. An Exposure drag, 7.4 to 12.4 ms by the start's times, stays at the fitted scale, as before.

**Measured again on the M4** with the downscale reading each footprint's rows through workgroup memory (#1822), from one release build, three runs each, the 7R V with no sidecar and an empty user data folder. The downscale takes 12.1 to 12.8 ms at 1/4 of the fitted scale and 10.5 to 10.7 ms at the fitted scale. The first lowered step, which reruns it, takes 32.7 to 39.3 ms to the frame, 27.6 to 32.0 ms on the GPU, where it took 40 to 51 ms. The later steps take 20.1 to 21.4 ms at the median under `preview --change` and 22.1 to 24.1 ms through the session, 15.4 to 16.8 ms on the GPU, at about the 16.7 ms budget. Through the session the GPU time does not climb through the drag as on the Radeon 780M: 15 to 19 ms at the first steps and 15 to 17 ms at the last. The release takes 127.2 to 138.3 ms to the frame, where it took 137.3 to 172.6 ms. Waiting for each frame before the next change, as the CLI does, the session's drag gives 40 to 42 frames a second and `preview --change`'s 46 to 47.

**Measured on the Radeon 780M,** the acceptance GPU: the Ryzen 7 8845HS's integrated Radeon 780M (Vulkan, RADV, Mesa 26.2.4), chosen with `--adapter`, from one release build. The before runs take `--conf engine.lower_slow_drags=false`, which renders every step at the fitted scale and, through the session, leaves a release at the last step's value unrendered, as before this decision. The same drags, 20 steps and the release, three runs each, before and after in turn, each run started with no build running and the processor idle. The 7R V's raw has no sidecar, so each drag starts from a new photo's edit. #702's workload is darktable's `mire1.cr2` at 1424×1899, a 1424×948 frame, and at those bounds turned, 1899×1424, whose 1899×1266 frame costs the 78 ms a step that #702 measured:

| Drag | | To the frame, median | 95th percentile | GPU, median | Scale | The release |
| --- | --- | --- | --- | --- | --- | --- |
| Colour Equalizer, 7R V, `preview --change colorequal.sat_red=1:1.5` | before | 119.5 to 146.8 ms | 120.9 to 150.3 ms | 112.6 to 140.4 ms | fitted | 11.9 to 12.2 ms |
| | after | 22.5 to 25.3 ms | 27.1 to 28.4 ms | 13.5 to 14.5 ms | 1/4 | 138.6 to 139.8 ms |
| Colour Equalizer through the session, 7R V, `preview --zoom 0.1 --change colorequal.white_level=0:1` | before | 124.6 to 129.3 ms | 127.4 to 132.5 ms | 112.8 to 118.9 ms | fitted | nothing rendered |
| | after | 33.8 to 34.6 ms | 37.4 to 37.7 ms | 19.2 to 20.2 ms | 1/4 | 147.9 to 154.3 ms |
| Exposure, 7R V, `preview --change exposure.exposure=0.7:1.7` | before | 9.1 to 9.2 ms | 9.2 to 9.6 ms | 8.2 to 8.3 ms | fitted | 9.1 ms |
| | after | 9.1 to 9.5 ms | 9.2 to 9.8 ms | 8.2 to 8.4 ms | fitted | 9.1 to 9.2 ms |
| Colour Equalizer, `mire1.cr2` at 1424×1899, `preview --change colorequal.sat_red=1:1.5` | before | 55.2 to 55.8 ms | 57.4 to 57.9 ms | 49.2 to 50.0 ms | fitted | 7.1 to 7.2 ms |
| | after | 25.5 to 26.1 ms | 28.0 to 28.4 ms | 15.8 to 16.3 ms | 1/(2√2) | 68.3 to 69.2 ms |
| Colour Equalizer through the session, `mire1.cr2` at 1424×1899 | before | 59.7 to 60.7 ms | 61.2 to 62.7 ms | 49.8 to 50.5 ms | fitted | nothing rendered |
| | after | 26.5 to 37.3 ms | 27.9 to 41.6 ms | 16.4 to 24.1 ms | 1/(2√2) | 72.8 to 85.6 ms |
| Colour Equalizer, `mire1.cr2` at 1899×1424, `preview --change colorequal.sat_red=1:1.5` | before | 84.0 to 85.1 ms | 86.0 to 88.5 ms | 77.8 to 78.7 ms | fitted | 8.5 to 9.4 ms |
| | after | 22.5 to 25.9 ms | 27.3 to 29.5 ms | 13.5 to 15.5 ms | 1/4 | 96.0 to 97.5 ms |
| Colour Equalizer through the session, `mire1.cr2` at 1899×1424 | before | 88.9 to 89.4 ms | 90.7 to 91.1 ms | 78.7 to 79.2 ms | fitted | nothing rendered |
| | after | 33.7 to 37.8 ms | 39.6 to 41.2 ms | 19.3 to 23.5 ms | 1/4 | 119.4 to 122.8 ms |

Every colour equalizer drag is lowered. The 7R V's cost by the start's times, 142 to 144 ms, predicts 8.9 to 9.0 ms at 1/4. `mire1.cr2`'s 81 to 82 ms at 1424×1899 gives 1/(2√2), predicting 10.1 to 10.2 ms. Under `preview --change` a lowered step is within the 16.7 ms budget on the GPU, 13.5 to 16.3 ms at the median.

Through the session it is not. Its GPU time climbs through the drag, from 12 to 14 ms at the first steps to 22 to 24 ms at the last, where `colorequal.white_level` dragged under `preview --change` stays at 14 to 15 ms. On one run of `mire1.cr2` at 1424×1899 it stayed at 15 to 17 ms. Its cause is not found yet.

The colour equalizer's line passes are most of a lowered step. At 1/4 on the 7R V, `blur_rows2` takes 6.9 to 7.8 ms over 15 dispatches and `blur_columns2` 3.4 to 3.7 ms. The first lowered step reruns the downscale. Its workgroups read each footprint's rows side by side through workgroup memory (#1822). On the 7R V's raw it takes 12.5 to 13.0 ms at 1/4 of the fitted scale and 13.6 to 13.9 ms at the fitted scale, and 13 to 15.4 ms at every scale between. On the RTX 5060 (Vulkan, NVIDIA 595.112.07) it takes 2.4 to 2.6 ms at each. That step takes 42 to 45 ms to the frame and 26 ms on the GPU, a fitted downscale more than a later step's 31 ms and 16 to 17 ms at the median. On `mire1.cr2` it takes 29 to 36 ms, its downscale 2.2 ms. The release reruns from the downscale at the fitted scale.

Waiting for each frame before the next change, as the CLI does, the session's drag gives 8 frames a second before and 26 after on the 7R V, and 11 before and 28 to 30 after on `mire1.cr2` at 1899×1424. An Exposure drag, 8.3 to 8.5 ms by the start's times, stays at the fitted scale.

In the app under `-d perf`, the 7R V at Fit in a 1671×1114 viewport, dragging White point and Red saturation:
- on the RTX 5060 at 1/2:
  - 27 to 30 photo frames a second;
  - 35.8 to 35.9 ms input to frame at the median and 43.6 to 43.8 at the 95th percentile;
  - a step 20 to 24 ms from its start to its frame and 13.0 to 13.5 ms on the GPU;
  - the release 53 to 59 ms;
  - the window at 60 fps with no frame over 20 ms;
- on the Radeon 780M at 1/(2√2) and 1/4:
  - 20 to 21 photo frames a second;
  - 59.6 to 67.5 ms input to frame at the median and 76.9 to 89.4 at the 95th percentile;
  - a step 29.8 to 33.7 ms from its start to its frame and 18.6 to 22.4 ms on the GPU;
  - the release 137 to 141 ms;
  - the window at 51 to 62 frames a second with up to 11 over 20 ms in a second.

The app sends a value at each display frame, so a value waits for the step before it and then takes its own, and its input-to-frame time is about two steps. `preview --change` waits for each frame before the next value, which hides the wait. Neither GPU meets the bar above. The wait and the rest of a step's CPU time are #1868.

**A lowered step's planning,** measured on the M4 through the session, the 7R V at Fit in 2400×1600, nine runs each against the build that planned the fitted viewport at every step too, in turn. A lowered step of the colour equalizer plans in 1.13 ms at the median, 1.91 ms at the 95th percentile, where it took 1.98 and 2.88 ms. Its time outside its submissions, from its command to its frame, is 3.01 ms at the median, where it was 3.89 ms. An Exposure drag with the colour equalizer on, frozen and lowered to 1/2, plans in 1.73 ms, where it took 3.66 ms. A drag at the fitted scale plans as before. The method and the rest of the numbers are in [engine.md](../engine.md#the-live-frame-in-bounded-submissions).

**Measured with the trial and its memory** on the M4, the 7R V's raw with no sidecar, three runs each against the build before, interleaved, the new build's with `--drags 2`:

| Drag | Choice | Its trial | To the frame, median, before | First drag | Second drag |
| --- | --- | --- | --- | --- | --- |
| Exposure with the colour equalizer held at `sat_red` 1.5, 1900×1266 | frozen and lowered to 1/√2 | paid, on the third step | 11.65 to 11.74 ms | 11.69 to 11.94 ms | 11.67 to 11.75 ms |
| The same at 2400×1600 | lowered to 1/2 | paid, on the second step | 11.92 to 12.00 ms | 12.00 ms | 11.96 to 11.98 ms |
| Exposure alone, 2400×1600 | exact at the fitted scale | none | 7.11 to 7.45 ms | 7.42 to 7.47 ms | 7.09 to 7.47 ms |

The second drag takes the first's verdict at its first step, with no trial. On the M4 every trial pays, so neither the trial nor its memory changes a time.

## Options considered

**The trigger:**

- **The drag's own first step, measured:** every slow drag would start with one slow frame, 120 ms on the M4, and the first step after a tool is turned on includes its compile.
- **A history of steps across drags,** kept by photo, size, adapter and tool: more state for what the passes' times already hold.
- **The wall time to the frame:** it includes the gate's wait and the CPU, which a lower scale does not shorten, and it is noisier.
- **A fixed list of slow tools:** no measurement of this photo, size or GPU; a fast GPU would lose sharpness for nothing.

**The trial:**

- **A new trial at every drag:** each drag of a tool whose scale does not pay would start lowered and turn sharp at its first steady step.
- **A verdict kept whatever changes:** a tool turned on, or a larger window, changes what a scale costs, so the verdict would no longer be measured.

**The scale:**

- **Only 1/2 and 1/4:** where the model gives 1/(2√2), as #702's colour equalizer on the 780M, 1/4 blurs more than needed.
- **A continuous scale solving the model:** a new size each gesture, harder to test, no gain the steps miss.
- **Adapting within the gesture:** the photo's sharpness would change mid-drag, and each change reruns the downscale.
- **Cost proportional to the side, not the pixels:** right for the line passes, but it would drop every per-pixel drag a step too far.
- **No minimum:** below 1/4 the photo stops being useful to judge an edit, and the slowest drag gains nothing there.

**The pipe:**

- **A smaller pipe of its own,** borrowing the fitted pipeline's image at the edited instance as the detail borrows demosaic's, with the fitted cache points kept. So the release would save the downscale and the passes before the edited instance, about 10 to 25 ms on the M4 at 61 MP. It needs buffers and a pipe kind of its own, which decisions 99 and 112 rejected.
- **The engine enlarging the lowered frame to the fitted size:** a pass and a buffer each step for what the client already draws.

**Scopes and pickers:**

- **Holding the scopes too:** the histogram would freeze through the drags where watching it matters most.
- **Tool pickers reading the lowered frame:** their readings would become the tool's latest, which `Settings` applies again, measured at another scale than the pick declares; marking them would add a flag through the readings, the events and the client.
- **A fitted render now and then for the scopes,** as decision 99's `OVERVIEW_LAG`: it would spend during the drag the very render the lower scale avoids.

**The settle:**

- **No render on a release at the last step's value:** it would leave a lowered frame on screen.

**Zoom:**

- **Lowering the detail:** it would undo decision 99's detail-first sharpness.

## Consequences

- **The code, built.** `apertrust-engine`'s pipeline has `pipeline/drag_scale.rs`:
  - `DragCost`, `DRAG_BUDGET`, `DRAG_TARGET`, `DRAG_SCALES` and `drag_scale`, pure, with `Pipeline::drag_cost` beside the chunks' use of the same times;
  - `Lowering`, the gesture's choice: undecided, fitted, on trial (`Trying`), lowered or frozen. Its `plan` makes each step's plan, hands it to the hold, decides once from the cost of the held plan and judges a trial once, as `Holding` does for decision 16, so the session and `preview --change` share it;
  - `DragJudge`, what `Lowering::plan` judges a trial with: the step's cost, `pays`, and the tool's verdicts in `pipeline/drag_memory.rs`'s `DragMemory`, which forgets them when the fitted plan's operations or bounds change.

  The session keeps it beside decision 16's `Viewport::holding`, and the verdicts in `Viewport::drag_memory`, which a render's fitted plan is checked against where it makes one, a lowered or frozen step's being those of the step that decided its gesture. It uses it in `render` for a drag's step at Fit, clears it with the hold and as another gesture begins, and counts it in `Engine::holds`. It places a lowered frame at its own bounds' scale, as `FramePlace::held` places a held one, and skips a tool picker's probe in a lowered render and alone (`session/drag_scale.rs`). The setting `engine.lower_slow_drags` is read in `render`, where the scale is chosen, and held in `Engine::lower_slow_drags`, set from `ViewOptions` and `Command::LowerSlowDrags`. The CLI's `drag::Planner` carries it for `preview --change`, and `--drags N` makes the drag N times, each later one taking the verdicts before it. No change to the edit, history or export. The golden cases do not move: settled frames are the fitted ones.
- **Decisions it touches:**
  - 112's B is this decision;
  - decision 16's hold is handed the lowered plan;
  - decision 79's tool pickers measure nothing in a lowered render;
  - decision 99's zoomed view is unchanged;
  - decision 17's order makes a lowered frame never follow a settled one.
- **It builds on decision 16's hold** (#1135): its `Holding`, `FramePlace::held`, `Engine::dragging` and `Engine::holds`. Nothing in the hold changes first.
- **The build, three pull requests, each reviewed before the next:**
  1. **The cost and the choice,** built, in the pipeline alone, no behaviour changed. `drag_scale.rs` and `Pipeline::drag_cost`. `preview --change` prints each drag's cost from its start's times and the scale it would choose. Tests:
     - a table of costs to scales:
       - within the budget and at exactly 16.7 ms, the fitted scale;
       - the colour equalizer's 0 + 113 ms, 1/4;
       - 0 + 40 ms, 1/2;
       - 0 + 20 ms, 1/√2;
       - 5 + 30 ms, 1/(2√2);
       - White Balance's 230 + 10 ms, the fitted scale;
       - a pass with no time, undecided;
     - `drag_cost` summing from the tool's first operation and splitting at the downscale, `None` where the plan cannot be taken in place (`Pipeline::accepts`) or a pass it counts has no time, and on a freshly rebuilt pipeline reading the times it took from the pipelines before it ([0112](0112-the-live-render-in-bounded-submissions.md)).

     It reports the M4's predicted against measured costs at each step for the colour equalizer and Exposure.
  2. **The session at Fit,** built, after decision 16's hold. It covers the choice at a drag's step, the lowered plan held through the gesture and handed to the hold, the settle, the tool picker's probe skipped, the `-d perf` line and the CLI's printed scale. Tests, a table through the session with the budget set low:
     - a fast drag stays fitted at every step;
     - a slow one lowers from its first step with times, the same scale and place at each step;
     - a cold start renders its first step fitted, then lowers;
     - the release at the last step's value and at a new one, and a cancel, render the fitted frame byte for byte equal to a fresh render;
     - two drags in a row, and a release batched with the next gesture's first step;
     - a resize, a `View` past Fit and an `Open` of another photo while a lowered frame's chunks run, the frames in the order of `through` and the last one fitted;
     - a lowered geometry drag holding the lowered scale, and `drag_cost` on its held plan;
     - no lowering past Fit;
     - a tool picker on reading nothing in a lowered render and reading again on the settle, a picker command mid-drag measuring at the fitted scale, the scopes counted on every frame;
     - a lowered plan taken in place, no rebuild and the pipeline's bytes unchanged (`session/tests/drag_scale.rs`, the budget and the target set below any cost through `Seams::drag_budget` and `TestCommand::DragBudget`);
     - a drag's smaller step rebuilt in the fitted pipeline's buffers at least its size, the smallest that fits, and the release taking every one back, where a step that is not a drag's leaves some to be made again, each frame equal to a fresh pipeline's (`pipeline/tests/reuse.rs`).

     It reports the measurements above, on the M4 and on the Radeon 780M, and the app's under `-d perf` on the Radeon 780M and the RTX 5060.
  3. **The trial and its memory,** built. A lower scale, frozen or not, is tried before it is kept, and the verdict is kept for the tool's next drags. Tests:
     - each of the four choices against a trial that pays, one at the edge and one that does not, a frozen trial judged on its second frozen step, and a trial stepping back at most once (`pipeline/drag_scale/tests.rs`);
     - a verdict taken at once by the tool's next drag, for both lower choices, kept and dropped, where another tool or another choice is tried afresh, and the verdicts kept while the fitted plan's operations and bounds hold and forgotten when either changes (`pipeline/tests/drag_memory.rs`);
     - through the session, a next drag that is not tried again, and a resize and an operation added that each make it tried afresh (`session/tests/drag_scale.rs`, the trial's verdict set by `Seams::trials_fail`);
     - `preview --change` marking a step that took an earlier verdict, and `--drags` refused without a drag, below one, or with `--zoom`.
- **Docs:** [engine.md](../engine.md#the-live-frame-in-bounded-submissions) describes it; the roadmap's Smooth dragging step 6 is these three pull requests.
