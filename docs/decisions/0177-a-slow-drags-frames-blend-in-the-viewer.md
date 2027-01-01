# 0177. A slow drag's frames blend in the Viewer

## Context

A control's drag whose step renders slower than the display refreshes shows each new frame as a jump. Decisions [0132](0132-a-lower-scale-while-a-slow-slider-drag-lasts.md) and [0176](0176-a-slow-slider-drag-freezes-a-heavy-operations-whole-image-results.md) make such steps cheaper, but a drag can still step at 20 to 30 frames a second, and the settled frame after a lowered or frozen drag replaces the soft one in a single cut.

Three things constrain a blend:

- **It has to stay in the window.** The engine and the frames it renders stay as they are.
- **The Viewer draws the engine's own buffers.** The paint callback reads the session's two display buffers, and the session writes each frame into the one it did not publish last. So the frame a blend fades out is the buffer the next frame is written into.
- **It must not hide a change the person asked for.** An ordinary edit, a move of the view or another photo must show at once.

## Decision

**When a control's drag brings a new frame, the Viewer blends it in over the step's frame before it, for about the time between the two frames. The settled frame that ends such a drag blends in the same way. Every other new frame is a cut.** Built in `crates/app/src/blend.rs`.

- **What blends:** the frames of a control's drag's steps, a slider's, a curve's, a colour wheel's or a band graph's: a run of `SetControl { done: false }` on one tool or a `Step` of them, and the frame that settles it, the release's `SetControl { done: true }` on the same tool or its `CancelGesture`. The app tells them by what it sent: it records each edit command's kind by its number, and a frame takes the kind of the run of them its `through` lies in, else it is a cut, as for a command the app sends past that record. No engine API is added.
- **What cuts:**
  - a drag's first step, since the frame before it is no step's and has no copy, but after a release that brought no frame (below);
  - an ordinary edit, a click, a typed value, a reset, an undo or a preset;
  - a frame whose place differs from the frame before it: another photo area or view, a move of the zoom or a pan, another photo extent or origin, or a frame with an overview, as a zoomed detail;
  - a resize, a re-render with nothing new in it, a failed render and another photo;
  - two frames less than about one and a half display frames apart (`blend::SLOWER` times egui's `predicted_dt`), so a fast tool's frames, a display frame apart give or take their jitter, stay cuts; and a new frame written into the buffer the old one is in.

  A lowered frame at the same place blends. During a geometry drag an exact frame blends in over the moved frame, each drawn through its own placement to the newest step, and so does the release's ([0181](0181-a-geometry-drag-moves-the-last-frame-in-the-viewer.md)), the copy's place following the placements the session sends. It cuts where the Viewer holds no placement of the older frame for the new frame's step; a zoomed detail's frames stay cuts.
- **How long:** the time since the frame it replaces arrived, at most 100 ms (`blend::LONGEST`), so each blend follows the step's own interval.
- **How it looks:** the new frame is drawn at full strength, and the old one over it, its alpha falling linearly from 1 to 0. A frame that arrives during a blend starts a new one from the frame before it. The outgoing frame of the earlier blend is dropped.
- **Reduced motion:** with the system's reduce-motion preference on (`apertrust_display::reduce_motion`), or the theme's motion at zero (`animation_time` at 0), every frame is a cut, as the opening fade is.
- **The outgoing frame's pixels:** the Viewer copies each step's frame into a buffer of its own as it is first drawn, with motion on. The copy is a GPU copy recorded in egui's command encoder by a paint callback, so it is part of the window's own submission, under the submit gate (decision [0018](0018-one-submit-gate-for-the-engine-and-the-window.md)), with no host round trip. The session writes a step's frame's buffer again only after publishing the next frame. The window holds the gate for its whole frame, the drain of the session's events and the paint in it, so a frame drawn for the first time had no frame after it published at the drain, and the engine's write after that next frame waits at the gate until the window's submission, copy included, is queued. A copy made only when the next frame arrives would come too late: by then the engine's following write may be waiting at the gate, queued before the copy, and the blend would fade out a frame from ahead. The copy counts as made only once its callback paints: egui records the callbacks' work before it asks for the window's target, and drops its encoder unsubmitted where there is none that frame, so the next frame records the copy again. A new frame that comes while the copy is still to make is a cut, not a blend: the copy would be made from a buffer the session may have written since. This costs one GPU copy for each step's frame and up to two held buffers while a drag blends, the frame fading out and the one shown; a blend reuses the buffer the one before it let go. Outside a drag none is kept, but for one case: a release at the last step's value brings no frame, so the last step's copy stays until the next frame arrives, and a drag started before that blends its first step over it, which shows the frame already on screen. The app repaints only while a blend runs.

## Options considered

- **A fixed-length crossfade,** 120 ms as the opening fade: too long for a fast step, which then blends three frames into each other, and too short for a 10-a-second step, which still jumps.
- **The length from the step's interval** (chosen): the blend lasts about as long as the frame it replaces stayed, so the picture moves continuously at any step rate, and the cap keeps a long pause from smearing the next step.
- **Motion-interpolated frames,** estimating the frames between two steps: an optical-flow pass on every frame costs GPU time a slow drag cannot spare, and its artefacts at edges and in noise would be shown as if they were the photo (principle 2).
- **A blend in the engine,** the session drawing the two frames mixed into the display buffer: the engine would need the display's timing and the theme's motion, which are the window's, and every client would get frames it did not ask for. The engine stays unchanged.
- **A third display buffer in the engine,** so the frame fading out is never written over: it costs a full frame of GPU memory at all times, for a blend that runs only during a slow drag, and changes the engine.
- **No blend:** keeps the cut and the jumps it shows.

## Consequences

- **The app:** `blend.rs` holds the blend: the kinds of the edits sent, the blend's state, which takes the time as an argument and is unit-tested so, and the drawing of the outgoing frame. `viewport.rs` gains the held copy and the outgoing frame's draw at an alpha. `App::send_edit` records each edit's kind.
- **A small lag and ghosting:** a step shows in full a step later than its first pixel. On large changes the two frames show together for a moment.
- **The docs:** `docs/gui.md`'s Viewer states and While the view renders, and the opening fade's module doc, say which frames blend.
- **Not covered:** the zoomed detail's frames, which have an overview, are cuts. An optical-flow or engine-side blend is not planned.
