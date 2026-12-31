# 0176. A slow slider drag freezes a heavy operation's whole-image results

## Context

A slider drag reruns the edited operation and every pass after it. Where a heavy operation follows, its whole-image passes rerun at every step, because its input has changed (decision [0015](0015-whole-image-passes.md) keeps them only while their input's key holds). The colour equalizer with its guided filter takes 27 to 33 ms of GPU time a step on the M4 at Fit, darktable's `mire1.cr2` shown at 1424×1899. About 12 ms of the M4's 26 are its blurs, and `guide_init`, `guide_coefficients` and `guide_apply` take about 2 ms each ([its port](../ports/colorequal.md#results)). An Exposure drag with the colour equalizer after it pays all of that at every step. Decision [0132](0132-a-lower-scale-while-a-slow-slider-drag-lasts.md) lowers the scale of such a drag, down to a quarter of the side, which blurs the photo until the release.

A guided filter computes coefficients over the whole image and then applies them pixel by pixel. If the coefficients are kept from the start of the drag, a step saves their work. The passes that make the per-pixel guide and apply the coefficients still rerun, and so does a filter's blur of the chromaticity where it blurs in place, as the colour equalizer's do at darktable's defaults. The picture during the drag is then approximate, and the release renders exactly. [Principle 2](../principles.md#2-what-you-see-is-true) allows that: while a slider is dragged faster than the photo can follow, the picture may be approximate so that it keeps up, and it is exact again the moment the slider is let go. What it rules out is a picture at rest made by cheaper processing than the export.

Three things in the code constrain how this can work:

- **`PassKind::Reduction` marks every pass up to an operation's last whole-image pass,** the per-pixel ones between them included. The colour equalizer's `sample`, `prefilter_apply`, `corrections_pass` and `guide_apply` are among them. So the kind alone cannot say what may freeze.
- **An operation reuses its scratch buffers within a plan.** The colour equalizer's `Places` writes the guide's grids into the buffers where the prefilter's coefficients were, and its short blurs write into whatever buffer is free at that pass. So in the plan as it is, a result that a step skipped would not survive to the passes that read it.
- **The zoomed view's detail** (decision [0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)) renders only the passes after an operation's whole-image ones, from results its rounds hold. During a drag upstream of a round it shows the fitted frame and leaves the detail pending.

## Decision

**During a slow slider drag, an operation that declares frozen passes keeps their results from the gesture's first frozen step, and each later step reruns only its other passes. Any batch that is not a drag's step renders exactly, as now.** "Frozen" means what it means for decision [0011](0011-a-differentiable-pipeline-and-matching-a-reference-photo.md)'s derivatives: whole-image results held constant. It is not decision [0016](0016-geometry-for-operations-that-move-pixels.md)'s hold of a geometry drag's scale. Built for the colour equalizer; the other operations are planned, as Consequences lists.

### What an operation declares

- **`Pass::frozen_in_drag: bool`,** false by default and in every constructor (`crates/plugin/src/operation.rs`). It is true for a pass whose result a drag upstream may keep from an earlier render: a pass that computes from the whole image, such as a guided filter's means, covariances and coefficients, and the blurs between them. The passes that make the per-pixel guide and apply the coefficients to it stay unfrozen and rerun.
- **The planner refuses a frozen pass that is not one of its operation's whole-image passes** (`PassKind::Reduction`, up to and including its last such pass), or that binds the operation's output, with `PlanError::Frozen`. Working buffers pass from one operation to the next, so a frozen result left in the output would not survive a step.
- **`ImageContext::drag_freeze: bool`** (`crates/plugin/src/image.rs`). It is true only in the viewport plan of a gesture that freezes, outside a tiled viewport. False in every other plan: an export, its rounds, the detail, a still, a thumbnail and a golden case. Where it is true, `prepare` lays out its scratch as the **frozen layout:**
  - every frozen pass's result that a later unfrozen pass reads is in a buffer of its own, which no unfrozen pass writes and no pass uses as a free buffer;
  - the passes are those of the ordinary layout, in the same order, with the same kinds, flags, sizes, uniforms and tables. Only their scratch bindings and the scratch sizes differ.
- **The two layouts render the same frame bit for bit.** The frozen layout costs memory only while a gesture freezes.
- **An operation marks frozen passes only where its port measured that freezing pays,** and where the frozen step's picture follows the drag: a guided filter's coefficients applied to the current guide, never a frozen copy of the operation's output. Local laplacian, whose pyramid is its output, freezes nothing.

### The frozen key and the step

- **`PlannedOperation::frozen: Option<Frozen>`** is the planner's, in `pipeline/drag_freeze.rs`. It is set in a frozen-layout plan where the operation marks a frozen pass. Its key hashes the operation's id, instance number, version and scale, its output's size and format, and every pass's entry point, kind, size, uniforms, tables and bindings, frozen or not. It hashes neither the input's key nor the scratch sizes. Nor does it hash the rest of the output's description, which an operation before it can change at every step without changing the pixels: temperature and colorin set its `maximum` from the white balance, and the colour equalizer passes its input's description on. Two instances with the same parameters have different keys, so results moved by key never pass from one to the other.
- **The scratch's results** (`Results` in `pipeline.rs`) gain the frozen key their buffers hold. It is set by any render that runs every pass of the operation, and kept by a step that skips its frozen passes.
- **A frozen step** is a drag's step in a gesture that freezes. Each operation whose scratch holds its plan's frozen key skips its frozen passes and runs the rest. An operation whose key differs runs every pass and holds the new key. Its own parameters have then changed, so its input is not the only thing that has.
- **A frozen step clears the operation's whole-image key** (decision 15), since its unfrozen passes have rewritten scratch that key describes. It clears every later operation's whole-image key too, since their input was the frozen step's approximate image, whose keys the ordinary layout's plan may share. So the next exact render reruns every pass, even one whose input's key is that of the last exact render, as a cancel's is.

### Which drags freeze

- **A drag's step,** as decision 132 says (`Engine::dragging`): a slider gesture of `SetControl { done: false }` on one tool, or a `Step` of them.
- **An operation freezes in it** where its own bytes are what they were when its results were made. That is where the frozen key holds and only its input has changed. It is then after the first operation the gesture's tool binds, so:
  - **a drag of a tool before the heavy operation freezes it,** as an Exposure drag freezes the colour equalizer;
  - **a drag of the heavy operation's own tool never does.** Its uniforms or tables change, and the step reruns every pass, as now, lowered where decision 132 says;
  - **a drag after it** changes nothing of it, and decision 15's exact skip keeps every whole-image pass, as now.
- **Several heavy operations after the drag's first operation** each freeze on their own key, all from the same first frozen step. A later one's input comes from an earlier one that is frozen. Its rerun passes see that approximate input, and its frozen results stay those of the first frozen step.
- **Never frozen:**
  - a geometry drag: a tool binding an operation that moves pixels re-plans each step (decision 16), and whole-image results would be misplaced against the moved image;
  - a click, a typed value, a reset, an undo, a preset or any other completed change;
  - a picker's drag;
  - a tiled viewport, which plans no frozen key;
  - anything with `engine.freeze_slow_drags` off.

### The choice, with decision 132's scale

The gesture's choice, `Lowering` in `pipeline/drag_scale.rs`, gains whether the gesture freezes. `DragChoice` in `pipeline/drag_freeze.rs` makes it, for the session and for `preview --change`. It is made once, at the first step whose passes all have times, from the plan the last render ran. The ordinary layout has the same passes as the frozen one, so its times serve both.

1. **The exact cost** is decision 132's: the passes the step reruns, from the gesture's first operation to the end. Within `DRAG_BUDGET`, 16.7 ms, the gesture is exact at the fitted scale, as an Exposure drag alone is.
2. **The frozen cost** is the same sum less the frozen passes of the operations that would freeze (`Pipeline::drag_cost` given the frozen operations). Where an operation would freeze and this cost is within the budget, a frozen gesture would stay at the fitted scale.
3. **Still past the budget,** decision 132 would lower the frozen gesture, choosing the scale from the frozen cost, so that it would be frozen and lowered.
4. **Only where freezing is sharper:** the gesture freezes only where the scale steps 2 and 3 give it is sharper than the one decision 132 gives the exact cost, or where decision 132 gives none, as with `engine.lower_slow_drags` off. Otherwise decision 132 lowers it alone. A freeze that lowers the drag no less shows the same picture, while its first step and its release each pay for the change of layout: in `preview --change` on the M4, the 7R V's first step took 30.2 to 31.3 ms frozen and lowered to 1/2 against 22.0 to 22.6 ms lowered to 1/2 alone, and its release 63.2 to 65.7 ms against 50.1 to 54.3.
5. **Where no operation would freeze,** or `engine.freeze_slow_drags` is off, decision 132's choice is made as now. With `engine.lower_slow_drags` off, a gesture may freeze but is never lowered.
6. **A frozen and lowered choice is a trial,** as decision 132's lowered one is, since its scale is the same prediction. The first frozen step runs every pass to fill the frozen results, so the trial is judged on the second, the first steady one, once it has times. It is kept where that step's GPU time, its frozen passes left out, is at least a quarter below the frozen cost at the fitted scale (`DRAG_GAIN`). Otherwise the gesture stays frozen at the fitted scale for the rest of its steps, `Frozen(None)`, which keeps the freeze's gain and drops only the lowering that did not pay. The step that goes there re-plans the frozen layout at the fitted scale and runs every pass again, as any change of the gesture's scale does (Rendering). A gesture steps back at most once and never forward again. Frozen at the fitted scale needs no trial, since its cost is measured, not predicted. The verdict holds for the tool's next drags on the photo, as decision 132's does, until the edit's operations, the viewport's bounds or the stage fitted in them change.

Freezing comes before lowering where it keeps the photo sharper. Its approximation is in a heavy operation's whole-image results alone, which a lower scale changes too (decision 15's measured gap).

### Rendering

- **The first frozen step re-plans** the viewport at the gesture's scale, with `ImageContext::drag_freeze` true. It runs every pass, so its frame is exact at its scale and the frozen results are from its input. Each later step runs only the unfrozen passes of the frozen operations. The first frozen step's rebuild keeps the fitted pipeline's buffers at least the size it needs, as decision 132's lowered rebuild does, so the release takes them back. The frozen layout's extra scratch, and any buffer no old one serves, is new, and wgpu clears it at its first use. On the M4, `mire1.cr2` at 2400×1600, frozen and lowered to 1/2: the first step takes 25 to 28 ms and the release 49 to 51 ms, against 30 to 36 ms and 61 to 69 ms with new buffers.
- **A change of the gesture's scale** re-plans the frozen layout at the new scale (decision 132). That step runs every pass of the frozen operations again, so one scale is frozen, never a second.
- **Memory:** the frozen layout's extra scratch is counted in the plan's budget, as all scratch is. Where the frozen plan does not fit the budget, the gesture does not freeze, logged under `-d memory`, and decision 132 chooses from the exact cost. The colour equalizer's frozen layout takes 64 bytes a pixel more than its ordinary 84 where both filters blur in place, darktable's defaults, as measured. That is about 246 MB at 2400×1600 and a sixteenth of it at a quarter of the side. At Fit, near the budget, a frozen plan may free the detail kept at Fit, as any larger plan does, and zooming in then renders it again.
- **The settle:** every batch that is not a drag's step ends the freezing (`Engine::holds` counts a frozen gesture). These are the release, even at the last step's value, a cancel, any other command, a resize, a `View` that moves, and another photo. The settle re-plans the ordinary layout at the fitted scale and runs every pass. Its frame is the fitted pipeline's frame of the final edit, bit-identical to a fresh render of it.
- **Order and history** are decision 132's: frames publish in the order of their commands, so a frozen frame never follows a settled one. Freezing is view state, never in the edit, and history, saves and exports are untouched.

### The zoomed view

- **Past Fit,** a drag upstream of a whole-image round still renders the fitted frame alone, the detail pending (decision 99). That fitted frame freezes as at Fit, but is never lowered (decision 132).
- **An operation whose whole-image result the detail borrows** from the fitted pipeline does not freeze while zoomed. Haze removal's estimate, borrowed whole at 100%, is one. So the detail never reads a frozen result.
- **The detail never freezes.** Its rounds run once the gesture ends, and its frame is exact, as now.

### What people see

- **No mark on the frame.** A frozen frame is drawn as any frame, as a lowered one is. The release replaces it with the exact frame, as with decision 132. So every picture at rest is exact, as principle 2 asks, and only a drag's own steps are approximate.
- **The clipping and out-of-gamut marks** (`marks_gamut`) follow the frozen frame, as the scopes do, and the settled frame's replace them.
- **The scopes and the Colour picker's frame samples** measure the frozen frame, as they measure a lowered one. Both only show, so they follow the drag, and the settled frame's replace them.
- **A tool's picker and the readouts measure nothing in a frozen render.** Their readings stay those of the last exact render, and the settle's render measures them again (decisions 79 and 19), as in a lowered one. A picker command is not a drag's step, so no pick is ever measured in a frozen render.
- **The values under the cursor** (planned) read the frozen frame at the fitted scale, as the Colour picker's samples do. In a lowered frame they show nothing, as decision 132 says.
- **The setting, `engine.freeze_slow_drags`:** a boolean, on by default, with no page in Settings, set with `--conf` for a run or in `settings.toml`. A session takes it from `ViewOptions`, and `apertrust-cli preview --change` reads it. Off, no drag freezes, and decision 132 alone applies. With no page, the app sends no command for it.

### Which operations freeze

The colour equalizer is first. Every other operation is planned, one pull request each, only where its measured frozen step pays.

| Operation | What freezes | What reruns |
| --- | --- | --- |
| Colour equalizer (`colorequal`), first | The guided filters' `*_coefficients`, the blurs of `a` and `b` and of the means, and `guide_downsample`; a filter's `*_init` and its blur of the chromaticity only where it does not blur in place; a blur of several contents only where all of them freeze ([its port](../ports/colorequal.md#the-frozen-layout)) | `sample`, the saturation's and the gradient's blurs, `prefilter_apply`, `corrections_pass`, `guide_apply`, `main`; where a filter blurs in place, as at darktable's defaults, its `*_init` and its blur of the chromaticity, which for the prefilter is its whole blur of the means, and the guide's blurs of the image's own corrections |
| Tone equalizer (`toneequal`), planned | Its mask filter's coefficients: the guided filter's or EIGF's grid, means and coefficients | The luminance, the coefficients' apply into the mask, `main` |
| Tones (`tones`), planned | Its edge-aware guide's grid on its fixed coarse grid, and the photo's median, top and floor | The guide's apply and `main` |
| Haze removal (`hazeremoval`), planned | The ambient light and the transmission's guided-filter coefficients; never while zoomed, where the detail borrows them | The transmission's apply and `main` |
| Local contrast (`bilat`), planned | In bilateral grid mode, the grid (`bl_splat`, `bl_blur`); local laplacian nothing | The grid's slice in `main` |
| Bloom (`bloom`), planned | The blurred bright layer: `threshold` and its `box_mean` passes | `main` |
| Soften (`soften`), planned | The blurred overexposed layer: `overexpose` and its `box_mean` passes | `main` |
| Filmic rgb (`filmicrgb`), planned | Its highlight reconstruction's wavelet passes | The tone mapping |
| Highlight reconstruction (`highlights`, opposed), planned | Its chroma statistic, `opposed_sums` and `opposed_chroma` | The mask, its dilation and the inpainting. It pays least: a drag before it is a raw-stage drag, whose demosaic at full resolution nothing frozen shortens |

### Measuring

- **Under `-d perf`** the live frame's line names the operations the step's plan freezes (`frozen: colorequal`), the first frozen step's too, which runs them in full. `preview --change` prints the gesture's choice, exact, frozen, frozen and lowered, or lowered alone, and each step's GPU time beside its predicted cost, marking the steps on trial and the step that judges the trial with its verdict, and with `--drags` the step of a later drag that took it.
- **The issue's measurement,** `apertrust-cli -d perf preview FILE --changes 20 --change exposure.exposure=0:1` with the colour equalizer in the edit, then through the session, `preview --zoom 0.1`. It is run before and after (`--conf engine.freeze_slow_drags=false` for before), on the M4, the Radeon 780M and the RTX 5060, on the 7R V's 61 MP raw at 2400×1600 and `mire1.cr2` at 1424×1899. Each pull request reports:
  - each step's GPU time and its input-to-frame time, the median and the 95th percentile;
  - the release's time and the gesture's choice;
  - the frozen layout's extra memory;
  - **the frozen frame's error:** the mean and the 95th percentile ΔE2000 between the last step's frame and the release's, computed as the golden harness computes it, with `engine.lower_slow_drags=false` so both are at the fitted scale. It is reported, with no bar.
- **The colour equalizer's frozen step from its pass times,** an Exposure drag on the M4 at 2400×1600 at darktable's defaults (`mire1.cr2`, Follow colour areas on): its frozen passes take about 15.7 ms of the colour equalizer's 42.4, so a step of about 29 ms against 45. That is still past the budget, so such a drag is lowered, and frozen too only where freezing lowers it less (The choice).
- **Measured on the M4** (Metal), the issue's command with Follow colour areas on, from an empty user data folder so that only `--conf` sets the two settings. `preview --change` ran three times before and after, and the session twice:
  - **The 7R V at 2400×1600:** the step's exact cost is 42.7 to 46.6 ms and its frozen cost 30.3 to 33.8 ms. Both lower to 1/2, so the drag is lowered alone, as with freezing off: its first step takes 23 to 28 ms to the frame, a step 12.2 to 12.5 ms at the median, and the release 51 to 57 ms. Frozen as well at the same 1/2, in three runs that froze it, a step took 9.4 to 9.8 ms, 7.7 to 7.8 ms of it on the GPU, but the first step 30.2 to 31.3 ms, which runs every pass and builds the frozen layout, and the release 63.2 to 65.7 ms, which builds the ordinary one again: the same picture for a slower start and release.
  - **With `engine.lower_slow_drags=false`,** both at the fitted scale: a frozen step takes 28.2 to 28.9 ms to the frame, 33.4 ms on the GPU, against 38.7 ms and 44.4 ms exact. The release takes 40.7 ms, against 10.5 ms after an exact drag. The last step's frame differs from the release's by a mean ΔE2000 of 0.011, 0.041 at the 95th percentile and 0.18 at most.
  - **`mire1.cr2` at 2400×1600:** a frozen cost of 32.4 to 40.4 ms against 47.5 to 55.5 exact. Where the exact cost lowers to 1/(2√2), two runs of three, the drag freezes and is lowered to 1/2: a step takes 9.5 ms to the frame, and 11.6 ms through the session against 9.0 ms at 1/(2√2) with freezing off, the frame sharper, the step a little slower. Where the exact cost lowers to 1/2 as well, it is lowered alone, 12.1 ms a step. The release takes 62 to 63 ms. The ΔE2000 at the fitted scale: a mean of 0.0045, 0.027 at the 95th percentile, 0.13 at most.
  - **`mire1.cr2` at 1424×1899,** a 1424×949 frame: the exact cost is 16.5 to 17.1 ms, about the budget, so the choice changes from run to run. Where it passes the budget, two runs of three, the drag freezes at the fitted scale, frozen cost 12.3 to 12.5 ms, a step 12.1 to 12.3 ms to the frame, where with freezing off it is lowered to 1/√2, 9.7 to 10.0 ms. The release takes 16.6 to 19.1 ms. The ΔE2000: a mean of 0.0045, 0.027 at the 95th percentile, 0.13 at most.
  - **The frozen layout's memory** at 2400×1600: 234 MiB more scratch, 2107 MiB against 1873, as the port measured.
- **The Radeon 780M and the RTX 5060** are to be measured with the same commands.

### Tests

- **Without a GPU** (`pipeline/drag_freeze.rs` and `pipeline/tests/drag_freeze.rs`):
  - the frozen key ignores the input's key, the scratch sizes and the output's `maximum` and white balance;
  - it changes with any pass's uniforms, tables, size or bindings, with the instance number and with the scale;
  - the planner refuses a frozen pass that is not a whole-image pass, or that binds the output;
  - a step freezes only the operations after its first, none where the frozen layout passes the budget, and none the detail borrows while zoomed;
  - the choice gives exact, frozen, frozen and lowered, or lowered alone where freezing would lower no less, from a table of exact and frozen costs;
  - a frozen and lowered choice's trial is judged on its second frozen step, not its first, against the frozen cost at the fitted scale, and falls back to frozen at the fitted scale where it does not pay (`pipeline/drag_scale.rs`), the tool's next drag taking that verdict with no trial (`pipeline/tests/drag_memory.rs`).
- **In each operation's crate:** its two layouts have the same passes, kinds, flags, sizes, uniforms and tables, at each case's settings.
- **On a GPU** (`crates/engine/tests/drag_freeze.rs`), for every operation of `apertrust-operations` whose `prepare` marks a frozen pass at its defaults, so such a new one is checked without a test of its own. Each is run at its golden cases' settings, on the synthetic Bayer and X-Trans raws:
  - the frozen layout's render equals the ordinary layout's bit for bit;
  - a frozen step over an unchanged input equals the full render bit for bit, at the fitted scale and lowered to 1/2, so the frozen results survive the passes that rerun;
  - after a change upstream, a frozen step runs only the unfrozen passes;
  - the next exact render equals a fresh pipeline's bit for bit.
- **The session** (`session/tests/drag_freeze.rs`), as a table over Fit, 50% and 100%, Bayer and X-Trans, the budget set through `Seams::drag_budget`:
  - an Exposure drag before the colour equalizer freezes it from its first frozen step;
  - a drag of the colour equalizer's own tool and a drag after it do not;
  - neither does a geometry drag, nor any drag with `engine.freeze_slow_drags` off;
  - a drag that freezing would lower no less is lowered alone, and nothing freezes;
  - the release at the last step's value and a cancel each render a frame equal to a fresh session's bit for bit;
  - a tool's picker measures nothing in a frozen render, and the scopes count it;
  - zoomed, the detail stays pending and borrows no frozen result.

## Options considered

**What an operation declares:**

- **A flag on the ordinary layout's passes alone,** with no second layout: every render would keep each frozen result in a buffer of its own. That is 64 bytes a pixel more for the colour equalizer in every viewport plan and every export, 3.9 GB more at 61 MP, for a gain only drags use.
- **A split of `Prepared` into whole-image state and apply passes:** the colour equalizer's frozen and rerun passes interleave (`sample`, the prefilter, its apply, the corrections, the guide, its apply, `main`). So the apply list would be a second copy of most of the plan, kept in step with the first by hand.
- **The engine inferring what freezes,** say every whole-image pass that binds neither the input nor the output: `prefilter_apply` and `guide_apply` bind neither and must rerun, and the planner cannot tell a read from a write in a binding.
- **A `PassKind` of its own:** the kind says what a pass reads, for regions and tiles; freezing is another question about the same whole-image passes, and `Reduction`'s rename to `WholeImage` stays as planned.
- **The operation copying its results aside after a full run:** the same memory as the frozen layout, plus a copy each first step and a description of what to copy.

**When the frozen layout is planned:**

- **Always, in the viewport:** the first step would freeze from the last settled render with no re-plan. But every viewport would hold the extra scratch, about 246 MB for the colour equalizer at 2400×1600, whether or not anyone drags.

**When a gesture freezes:**

- **Every drag past a heavy operation:** an Exposure drag within the budget would show an approximate picture for no gain.
- **Lowering first, freezing only below a quarter:** the photo would blur where freezing keeps it sharp at the fitted scale.
- **A key with the input's key in it, as decision 15's:** it never holds during a drag upstream, which is the case this decision is for.
- **A key that ignores the operation's own uniforms:** a drag of its own tool would freeze coefficients computed from its old values, and the slider would seem to do nothing until the release.

**The zoomed view:**

- **Freezing the detail too,** its unfrozen whole-image passes over its region: at 100% on 61 MP the colour equalizer's per-pixel whole-image passes cover the whole image, about 20 ms each, and decision 99 rejected a stale result for the detail. It stays an open question.

**What people see:**

- **A mark on a frozen frame:** the release replaces it within one step's time, as a lowered frame, which carries none.
- **One switch with `engine.lower_slow_drags`:** the two could no longer be measured apart, and that setting's label speaks of resolution.

## Consequences

**In pull requests, one deliverable each, each reviewed before the next:**

1. **The interface and the planner:** `Pass::frozen_in_drag`, `ImageContext::drag_freeze`, the planner's refusal, `PlannedOperation::frozen` and its key in `pipeline/drag_freeze.rs`, with the tests without a GPU. No operation marks a pass yet, so nothing renders differently. `docs/plugins.md` says what an operation declares.
2. **The executor:** the scratch's frozen key, a frozen step's skip, the whole-image key cleared after it, and `Pipeline::drag_cost` given the frozen operations. They are tested on a GPU with a test operation in `crates/engine/tests/drag_freeze.rs`.
3. **The colour equalizer's frozen layout:** its flags and `Places` keeping the frozen results apart, with its layout test, and the GPU tests over every operation that marks a frozen pass. Its port spec gains a section on it, with the frozen layout's memory measured.
4. **The session:** the gesture's choice with decision 132's, the re-plan at the first frozen step, the settle, the pickers and readouts, `engine.freeze_slow_drags` in `data/settings.schema.toml`, the `-d perf` and `preview --change` output with the frozen frame's ΔE2000, `session/drag_freeze.rs` and its tests. It includes the issue's measurements on the M4; the Radeon 780M's and the RTX 5060's follow.
5. **Each other operation of the table,** one pull request each, only where its measured frozen step pays, with its layout test and its measurements.

**The documents:** [engine.md](../engine.md#the-live-frame-in-bounded-submissions) describes it beside decision 132's lower scale, and [plugins.md](../plugins.md#passes) describes the pass's flag and the frozen layout. The agent kit's `new-plugin` and `port-module` skills gain the frozen passes and their tests, in a pull request to the kit once this lands.

**Open:** whether the zoomed view's detail freezes too, its unfrozen whole-image passes over its region; and whether `engine.freeze_slow_drags` gets a page in Settings, beside Adaptive resolution while dragging.
