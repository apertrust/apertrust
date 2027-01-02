# 0181. A geometry drag moves the last frame in the Viewer

## Context

A geometry drag, as Rotate and Perspective's Rotation, reruns every operation after the geometry at each step. Decision [0016](0016-geometry-for-operations-that-move-pixels.md)'s hold keeps only demosaic, lens correction and the downscale. Freezing (decision [0176](0176-a-slow-slider-drag-freezes-a-heavy-operations-whole-image-results.md)) leaves geometry drags out, since whole-image results would be misplaced against the moved image. Lowering (decision [0132](0132-a-lower-scale-while-a-slow-slider-drag-lasts.md)) gains little on a heavy edit, because the colour equalizer's guided filter blurs do not shrink with the scale.

So a rotation drag on a heavy edit follows the pointer slowly (#2194):

- On the Radeon 780M, with the colour equalizer, the tone equalizer, colour balance and dynamic range on, the app showed live frames of 95 to 160 ms and a latency of 230 to 350 ms.
- `preview --change ashift.rotation=0:3` at 1680 × 1528 took a median 74.5 ms a step to the frame, 58.0 ms of it on the GPU, about 44 ms of that in the guided filter's four blur passes.
- Lowered to 1/4 once the drag's cost was known (#2378), the median step took 47 ms, where it took 98 ms.
- The drag runs at about 7 to 20 frames a second on the Radeon 780M and on the M4.

A geometry change moves pixels and leaves their tones and colours as they were, apart from operations whose result depends on where a pixel lies. So the Viewer can show the last frame the engine rendered, moved to the new geometry, at the window's rate, and replace it with the engine's exact frame when that lands. Issue #1372 named this reprojection as the drag work's last step, and #2194's idea 3 proposes it.

Five questions constrain it:

- **The revealed edges:** a moved frame leaves parts of the view it never rendered.
- **Operations that depend on position:** vignetting's centre, the tone equalizer's mask and a guided filter's neighbourhoods are slightly wrong on a moved frame.
- **Softness:** the engine's warp has resampled the frame once, and the Viewer resamples it again.
- **Scope:** rotation, perspective, orientation and crop are homographies, which four corners define. Lens correction's distortion is not.
- **Drawing:** a strong keystone must not bend.

The rules it keeps: the engine does not depend on the UI, and widgets emit commands (rule 17). Partial behaviour is never presented as final (rule 20). The pipeline stays on the GPU (rule 22). Principle 2 allows an approximate picture while a control is dragged faster than the photo can follow, exact again the moment it is let go.

## Decision

**During a geometry drag the engine sends, for each step, where the last frame it published lies in the step's geometry. The Viewer draws that frame there at once, moved as a projective quad, and the engine's exact frame of a later step replaces it as it lands. The release's frame is exact.** All of it is built: the engine's part, the Viewer's drawing and the setting.

### What moves and what stays

- **A moved frame** is the last frame the session published, drawn by the Viewer at the place the step's geometry gives it. It is never a new frame: no buffer is written, no pass runs and no scope counts it.
- **Always from an exact frame:** a placement maps the last published frame, never a moved frame, so the Viewer resamples a frame once, whatever the number of steps.
- **The exact frames still render** during the drag, coalesced as now (decision [0017](0017-threads-and-the-engines-session.md)), at the held scale of decision 16 ([What the engine renders](#what-the-engine-renders-during-the-drag)). Each one lands moved to the newest step the engine has read, so the picture's geometry never steps back.
- **The release,** `SetControl { done: true }`, and a cancel render exactly at the fitted scale, as now: the settled frame is bit-identical to a fresh render of the final edit.

### Who computes the placement

**The engine does, so a client knows no geometry.** The placement is `view::Moved` (in `crates/engine/src/view.rs`, beside `FramePlace`):

- `through`: how many commands the step it answers includes, as `Frame::through` counts them;
- `frame`: the `through` of the published frame it moves;
- `extent`: the step's output image at full resolution, as `Values::extent` will be for it, which the client fits as it fits any extent;
- `corners`: the frame's four corners, top-left, top-right, bottom-right, bottom-left, as points of the step's output image at full resolution, `[[f64; 2]; 4]`;
- `overview`: zoomed past Fit, the overview's four corners the same way; `None` at Fit.
- `outline`: where the photo's own edges land in the step's output image at full resolution, unclamped: the corners of the input of the step's last projective run, top left first, so an Orientation turn or mirror changes where they start and which way they wind. The frame and the overview share it, since their corners are points of the same image.

**How the session finds the corners** (`crates/engine/src/session/moved.rs`):

- It keeps the geometries of the last published frame's edit (`picker::Geometries`, decision 16's points).
- It maps each corner of that frame back through them, from the last geometry to the first one whose parameters differ, and forward through the step's geometries. Unlike a picker's point, the corners are not clamped to the image: a rotated photo's corners lie outside the source.
- **Only for projective changes:** `Geometry::projective() -> bool` (in `apertrust-plugin`), false by default, is true for rotate and perspective, orientation and crop. The session sends a placement only where every geometry whose parameters differ between the two edits says so, and no other parameter differs. Through such a chain the four corners define the map exactly, since lens correction and every geometry before the first that changed cancel out.
- **The outline:** the input rectangle of the first geometry in the step's last run of projective geometries, mapped through that run by the same four-point fit. With Lens correction before Rotate and Perspective, the run starts at Rotate and Perspective, so the photo's edge is Lens correction's output: what Rotate and Perspective writes black outside. Black that Lens correction itself leaves inside its output is in the frame's pixels and moves with them.
- **Only for a convex quad:** where the four corners do not form one, as an extreme shear or lens shift can give, no placement goes, and the Viewer keeps the last frame as now.
- **With the photo mode's marks:** while an Adjust photo mode is on, as Freehand rotation, the placement carries the marks the step gives (decision [0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)), mapped as the `PhotoMode` fact maps them, so the crop area moves with the photo.

**How it reaches the client:**

- `Event::Moved(Moved)`, a fact: only the newest counts.
- `Frame::moved: Option<Moved>`: a frame published while a newer step of the gesture waits carries its placement for the newest step. So a client never draws a newly landed frame at its own, older geometry for a moment.
- A client ignores a `Moved` whose `frame` is not the frame it shows. The outbox orders a frame before every placement that names it.

### When the engine sends it

**Between a frame's chunks, the engine thread reads the gesture's waiting steps and answers each with its placement.** Decision [0112](0112-the-live-render-in-bounded-submissions.md) keeps a frame's chunks free of commands, because a command's uniforms would reach the chunks still to submit. A placement writes nothing on the GPU: the session applies the step to a copy of the edit, with its follow writes (Rotate and Perspective's crop fit among them), takes its geometries and maps the corners. The step itself is applied at the next turn, coalesced with the rest, as now.

- The engine thread already waits between chunks, polling every 0.25 ms (`POLL_INTERVAL`). The placement's CPU work is expected well under a millisecond; it is measured in the build.
- So a placement reaches the client within about one chunk of its step, 12 ms (`CHUNK_BOUND`), where a step's frame takes 47 to 160 ms on the Radeon 780M.
- Only a run of the open gesture's steps is read so, its release included. A `View` equal to the one the session holds moves nothing and is passed over, as a client sends the view again when an exact frame changes the photo's extent. Any other command, another view included, stops the reading until the next turn.
- At the start of a turn that renders a step, the placement of that step goes out before the render starts.

### Drawing

**The Viewer draws a moved frame through a projective map in its own shader.** The Viewer's paint callback draws one triangle over the photo area, and `viewport.wgsl` maps each physical pixel's centre to a frame pixel through `View`'s matrix, below. No egui mesh draws the photo. So a moved frame needs no quad of two affine triangles, which would bend a strong keystone along its diagonal.

- `View` (the shader's uniform) gains a 3 × 3 matrix from the view's physical pixels to frame pixels. The fragment divides by its third component. The matrix is exact for any homography, and the axis-aligned draw is its special case.
- `viewport.rs` solves the matrix from the four corners and the current placement: a pure function, `homography(from, to)`, unit-tested. The app holds no geometry, only this generic four-point solve.
- **The whole output is drawn.** The photo area is the step's output image (`Moved::extent`), and the layer of the whole photo fills it: the frame at Fit, the overview zoomed. Outside `outline` it is black, the 0 ashift writes there, which the exact frame also shows unless an operation after the geometry changes it (a lifted black point, a bloom), marked as a clipped shadow where that overlay is on. Inside `outline`, where the moved quad does not reach, the frame's position is clamped to its pixels, so the sliver takes the frame's nearest edge pixels. The surround shows only outside the output, as it does round any frame.
- **A detail and an outgoing copy** draw only inside their own quad, so what is under them shows: the moved overview under the detail, the incoming frame under the copy.
- **Zoomed**, the overview is drawn moved by its own corners under the moved detail, as it fills what the detail does not reach today (decision [0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)).
- **Each frame through its own matrix.** The blend's outgoing copy (decision [0177](0177-a-slow-drags-frames-blend-in-the-viewer.md), `Held`) is a copy of the older exact frame, in that frame's geometry, and the incoming exact frame is in a newer one. So each is drawn through the matrix of its own placement to the newest step: the outgoing copy through the newest `Moved` that names its frame, the incoming frame through its `Frame::moved`, or the identity where it is already of the newest step, as the release's frame is. The two then line up on screen and the blend never steps back from the pointer.
- **The outgoing copy's matrix is composed in the app.** The engine names only the last frame it sent, so once a newer frame B lands over the shown frame A it sends A no more placements. B lands with its own step, `Frame::moved`'s or its own `through` where it has none. The app keeps A's matrix to that step where it holds A's placement for it, the last `Moved` that named A. Each later `Moved` naming B moves A's copy by the homography that takes B's place at the step it landed for to its place at the new one. Both frames are images of one plane through projective geometries, so the composition is exact, not an approximation. Where the app holds no placement of A for B's step, the blend cuts, as decision 177 cuts where a frame's place moves.
- **The photo's extent follows the placement.** While the frame shown has a placement, the Viewer fits the photo's extent, and so its area and the view's placement, from `Moved::extent` in place of the values' extent, which is of an older step. The moved frame and the exact frames of the drag then share one place, and the exact frame of a step blends in without the area stepping.
- **The marks follow the placement.** While an Adjust photo mode is on and the frame shown has a placement of a newer step than the photo mode's last `PhotoMode` fact, the Viewer draws its marks, and reads presses against them, from `Moved::marks`. So Crop's frame moves with the photo. The fact of the step, once it comes, gives the marks again.

### The revealed edges

**Outside the photo the moved frame is black, and the slivers inside it take the frame's edge pixels until the next exact frame lands; zoomed, the moved overview fills what the detail does not reach.** No margin is rendered.

- **Uncropped, nothing of the photo is revealed.** In Freehand rotation's uncropped view (decision 124), or with Automatic cropping off, the last frame holds the whole source image. A new angle maps the whole source inside the moved frame. The new output's bounding box then shows black outside the photo's outline, in the shape the exact frame gives it, where the old frame's own black corners no longer reach.
- **Cropped, slivers are revealed.** With Automatic cropping at Largest area or Original format, or with Crop's margins dragged, the new crop reaches parts the old one cut away: thin wedges at the corners as a rotation grows, bands along the edges as it shrinks towards 0°. They show the frame's nearest edge pixels, stretched, and the next exact frame, 47 to 160 ms later on the Radeon 780M, fills them.
- **A margin is not rendered:** decision 16's padding is of the downscale's input region, upstream of the geometry, so it gives no pixels beyond the output. A margin beyond the output's extent would need regions past the extent in every stage after the geometry. Whole-image passes after it, the guided filter's among them, would then see a larger image than the exact frame's. At a sixteenth of the longer side on each edge, as the hold pads, it adds about 34% of pixels to every exact frame of a drag that is already slow. It stays the next step if the edge pixels look wrong on screen, and then only for a cropped drag, since an uncropped one reveals nothing.

### An interim, marked so

**A moved frame is an interim picture of the step, never the photo's last word** (rule 20). It carries no mark on screen, as a lowered or frozen frame carries none (decisions 132 and 176).

- **What is slightly wrong on it:** each operation after the geometry whose result depends on where a pixel lies. Vignetting's centre moves with the photo, where the exact frame keeps it at the new frame's centre. The tone equalizer's mask and the guided filters' neighbourhoods near the edges reflect the old crop. Tones and colours elsewhere are the exact frame's. The next exact frame corrects each, and the release's frame is exact.
- **In the protocol,** `Moved` is a placement, never a `Frame`. A client never takes it as the view's last word. The CLI and MCP never draw it: `preview --change` waits for frames as now.
- **Readings:** the values under the cursor (planned) show nothing while a moved frame shows, as over an interim. The scopes show the last exact frame's reading, which is of an edit one or a few steps behind. A tool's picker measures only exact renders, as now.
- **"Rendering…":** none during the drag, as for a slider's drag. After the release, only if its exact frame has not come about 1 second after it, as for an interim ([gui.md](../gui.md#while-the-view-renders)).

### Softness

**The Viewer draws a moved frame with its `Smooth` filter, bilinear between the four frame pixels round where a pixel falls, as it draws a held or lowered frame today.** The frame has been warped once in the engine (bicubic by default, decision [0123](0123-the-warp-interpolator-a-setting.md)) and is resampled once more in the window. Since every placement maps the last exact frame, the second resample never compounds. The softness lasts until the next exact frame, which is drawn pixel for pixel. A bicubic filter in the Viewer's shader (16 taps a pixel) stays open until a hand check on the first build shows whether the moving photo looks soft beside the exact frame.

### Which drags

**A gesture (a run of `SetControl { done: false }` on one tool, or a `Step` of them) whose steps change only projective geometries:**

- Rotate and Perspective's sliders: Rotation, Lens shift (vertical) and (horizontal), Shear, and in the Specific model Focal length, Crop factor and Aspect adjust. darktable's homography takes all of them ([0125](0125-rotate-and-perspectives-geometry-on-the-cpu-in-apertrust-color.md)).
- Freehand rotation's drag, the rotation cursor: its gestures set Rotation.
- Crop's four margin sliders, Left, Right, Top and Bottom.

**Left out:**

- **Lens correction's sliders, a later step.** Its distortion and TCA fine-tuning are not homographies, so four corners cannot place the frame. Its Scale and Image scale are scalings about the centre and would be projective. A later step could place a frame by a grid of points, drawn as a mesh, once the lens port's maps are checked for it.
- **Orientation's turns,** clicks: a completed change renders exactly and shows in one cut, as now. An instant turn from the last frame is #1372's third step, taken only if a turn measurably misses the frame.
- **Crop's frame in its photo mode:** a drag changes no key of the live frame's plans, so it renders nothing already.
- **Freehand rotation's right-drag line and the structure cursors' Apply:** each applies once, a completed change.

### What the engine renders during the drag

**Exact frames, as fast as the GPU allows, coalesced to the newest step, at decision 16's held fitted scale, never lowered, once no chunk holds the GPU past the bound.** Each exact frame refreshes the revealed edges and the position-dependent operations within 47 to 160 ms on the Radeon 780M, and its placement keeps it on the pointer.

- **Not lowered:** a geometry drag whose frames move is left out of decision 132's lowering. A lowered exact frame would be what the Viewer moves for the rest of the drag, so the photo would stay soft throughout, while the motion is smooth either way.
- The bounded submissions (decision 112) stay: a window frame still waits for at most two chunks. So the moved frame follows the pointer at the window's rate, under about 20 ms a window frame under today's submit gate.
- **Long passes split first:** rendering exact frames during the drag waits on no chunk passing `CHUNK_BOUND`, 12 ms. Today a single pass may pass it, and the colour equalizer's `blur_rows2` runs about 26 ms unbroken on the Radeon 780M, where the window stutters behind it ([#2194](https://github.com/apertrust/apertrust/issues/2194), idea 1). That pass is cut into passes or bands the planner chunks within the bound before the drag renders exact frames, or the window, and with it the moved frame, would jerk. The drag's first held step, where the last frame is first moved, rebuilds its pipeline, which takes its passes' times from the pipelines before it, so its line passes are chunked by their times, not grouped by their sizes into one chunk of 20 to 33 ms on the Radeon 780M (decision 112).
- **If the window still stutters** on a hand check on the Radeon 780M after that, the drag renders exact frames only where the pointer rests, about 100 ms still, and none while it moves.

### With the decisions it touches

- **16, the hold:** unchanged. The exact frames of the drag are held frames. Decision 16 no longer rejects reprojection.
- **99, the zoomed view:** the detail and its overview move together, each by its own corners. A drag that leaves the detail pending moves the fitted frame it shows.
- **112, bounded submissions:** a frame's chunks still take no command. Between them the engine thread reads a geometry drag's waiting steps for their placements alone.
- **132, lowering:** a geometry drag whose frames move is never lowered.
- **176, freezing:** unchanged: a geometry drag still freezes nothing.
- **177, blending:** an exact frame landing during the drag blends in over the moved frame, each drawn through its own placement to the newest step, as a slider step's frame does. The release's frame blends in as a settle does. Where reduced motion is on, each is a cut. Decision 177's cut for "a frame whose place differs" does not apply, since both frames are drawn at the same place.
- **179, setup pending:** a moved frame of a setup-pending frame stays pending; the exact frame follows as now.

### Exports and golden cases

Untouched. A placement is view state in the session: no plan, pass, kernel or rendered pixel changes. Exports, stills, thumbnails and golden cases never move a frame, and every frame the engine renders is the one it renders now.

### The setting

**`engine.move_geometry_drags`,** a boolean, on by default, applied at once, from the next step on, a drag under way's among them. It has a row on Settings › Processing, its While dragging group, beside Adaptive resolution while dragging, labelled "Instant geometry preview while dragging". Its tooltip says that while a rotation, a perspective or a crop is dragged the photo follows the pointer at once, and the exact render replaces it as it finishes.

- Off, the session sends no placement, and a geometry drag renders as now, lowered as decision 132 says.
- The app sends each change as `Command::MoveGeometryDrags`, a command that changes no edit, and a session starts with it from `ViewOptions`. `--conf engine.move_geometry_drags=false` gives it to the CLI.

### Measuring

- **Under `-d perf`,** the engine's line for each placement gives its latency from its step's command to its publication, and the app's line the window frames during the drag.
- **`apertrust-cli -d perf preview FILE --changes 20 --change ashift.rotation=0:3`** reports the placements' latency beside each step's frame.
- **Before and after,** on the Radeon 780M and the M4, with #2194's heavy edit and with an Exposure-only edit: the placement's median and 95th percentile latency, the window's frame interval, the exact frames' rate and the release's latency.
- **The target:** a placement within one chunk, about 12 ms, of its step, and the photo following the pointer at the window's rate.

## Options considered

**Revealed edges:**

- **Black outside the photo's outline and the frame's edge pixels in the slivers, until the next exact frame** (chosen): no extra GPU work, and the area outside the photo has the exact frame's shape at every step. A sliver shows a smear of the photo's edge for up to one exact frame's time.
- **The surround where the moved quad does not reach:** the old frame's black corners keep the old outline, the new bounding box shows grey beside them, and the slivers show grey, each jumping as an exact frame lands.
- **A margin beyond the output during the drag:** about 34% more pixels in each exact frame at a sixteenth of the side, a planner change to regions past the output's extent, and whole-image passes that would see a larger image than the exact frame's. Kept as the next step, for cropped drags alone, if the edge pixels look wrong on screen.
- **An uncropped frame rendered beside the cropped one for the drag:** a second render per step on a drag that is already slow.

**What the engine renders during the drag:**

- **Exact frames, coalesced, never lowered** (chosen, once long passes are split): the picture refreshes while the drag lasts, at the cost of GPU work and the between-chunk reading.
- **Exact frames only where the pointer rests:** smooth while it moves and exact at each pause, with the GPU idle meanwhile. Kept as the fallback if the window still stutters.
- **Nothing until the release:** the simplest. Placements need no reading between chunks, since the engine thread stays idle, and the GPU is free. But the revealed slivers and the position-dependent errors last the whole drag, and the release's frame changes most.
- **Lowered exact frames, as now** (rejected): they land about twice as often on the Radeon 780M (47 against 98 ms), but the photo stays soft for the whole drag.

**Who computes the placement:**

- **The engine** (chosen): the client knows no geometry, and every client gets the same placement.
- **The app, from `apertrust_engine` functions and the edit:** the app would need the operations' geometries and the crop fit, a second place that knows them, against rule 17's spirit. A turn is mapped on both sides today only because `view::reoriented` is a fixed, small map.
- **The engine sends a 3 × 3 matrix in place of corners:** the same information, less readable in a test and tied to the Viewer's pixel space.

**When the engine sends it:**

- **Between chunks, read without applying** (chosen): about one chunk's latency.
- **Only at each turn:** the placement would follow the exact frames' rate, 7 to 20 a second, which is the problem.
- **Applying the step between chunks:** its uniforms could reach the chunks still to submit (decision 112).

**Drawing:**

- **A projective matrix in the Viewer's shader** (chosen): exact, and the shader already maps each pixel.
- **An egui textured quad:** two affine triangles, which bend a keystone's straight lines at the diagonal, and a copy into an egui texture the Viewer avoids.
- **A mesh of many triangles:** needed only for a non-projective map, lens correction's later step.

**The outgoing copy's placement:**

- **The app composes homographies** (chosen): no engine change and no state in the engine for the frame before. The Viewer keeps the outgoing frame's matrix and moves it with each placement of the frame that replaced it.
- **The engine sends a placement for both frames** (rejected): a second event at each step, and state in the engine for the frame before the last, for a blend that runs only in a slow drag.

**Softness:**

- **Bilinear, the `Smooth` filter** (chosen): what held and lowered frames already use.
- **Bicubic in the Viewer:** sharper mid-drag for 16 taps a pixel, a second sampling path to keep. Open until the first build's hand check.

**Scope:**

- **Projective geometries only** (chosen, Lens correction a later step): exact placement by four corners.
- **Lens correction too, placed by a grid:** a mesh placement and a check of its maps. A later step.

**Reprojection at all:**

- **Accepting the drag's rate:** 7 to 20 frames a second on a heavy edit on the Radeon 780M and the M4, and the window stuttering behind the chunks.
- **Cheaper guided filter blurs (#702) and split passes (#2194's ideas 1, 2, 4 and 5):** each helps every drag and stays open, but none brings a heavy edit's geometry drag to the window's rate.

## Consequences

- **The engine** (built): `view::Moved`, its `outline` among it; `Event::Moved` and `Frame::moved` in `session/protocol.rs`, the event's sample in the JSON round trip; the reading between chunks and the placement in `session/moved.rs`; `Geometry::projective` in `apertrust-plugin`, true in `apertrust-op-ashift`, `apertrust-op-flip` and `apertrust-op-crop`; `Command::MoveGeometryDrags` in the commands that change no edit; `ViewOptions`'s field, on by default; and a geometry drag's steps left out of decision 132's lowering while the setting is on. A slider's drag and Freehand rotation's drag are both read between chunks ([engine.md](../engine.md#geometry)).
- **The app** (built): the placement in the Viewer's state (`Frame::moved` in the mirror, `mirror.replaced` for the frame before), the projective matrix in `viewport.rs` and `viewport.wgsl`, the whole photo's layer filled by the outline there, the outgoing copy and the incoming frame each drawn through the matrix of its own placement, and the blend of decision 177 for a geometry drag's frames.
- **The settings** (built): `engine.move_geometry_drags` in the schema, so in the registry, read into `Options` and `ViewOptions` for the session and the CLI's `--conf`, and its row in Settings › Processing; the app's `Keeper::move_geometry_drags` and `follow_move_geometry_drags` send each change.
- **Tests** (the engine's built, in `session/moved/tests.rs` and `session/tests/moved.rs`; the app's in `viewport/tests.rs`, `viewport/homography/tests.rs`, `blend/tests.rs` and `tests/moved_frame.rs`):
  - the placement of a rotation, a lens shift and a crop margin step puts each corner where the step's geometries put the same source point, against `Geometries` at both edits, a drag's first step among them, which turns its tool on and so plans its operation at the step's edit alone;
  - the outline of a rotation with Automatic cropping off and at Largest area, and of a crop margin step, puts the photo's corners where the step's `Geometries` put them;
  - no placement for a step that changes a non-projective geometry or any other parameter, nor with the setting off;
  - a placement published between chunks, with a test operation that renders slowly (`Command::Test`), for a slider's drag and for Freehand rotation's;
  - a frame published with a newer step waiting carries that step's placement;
  - the release's frame bit-identical to a fresh render, as decision 16's tests hold;
  - the four-point solve and the matrix's mapping in the app, and a frame test through the benches (`App::with`): a placement draws the last frame moved, black outside the outline and the frame's edge pixels in a sliver inside it, the exact frame replaces it, blended, and a frame with no placement draws as before.
- **Exports, golden cases and their tolerances:** unchanged.
- **The docs:** `docs/engine.md`'s Drags and `docs/gui.md`'s Viewer states and While the view renders say what is built; `docs/settings.md` lists the setting; `docs/events.md` gains the event once it is built. Decisions 16, 112, 132 and 177 say how each meets this one.
- **Open:** the margin, bicubic drawing and lens correction's grid placement, each after the build's measurements ([engine.md](../engine.md#open-questions)).
