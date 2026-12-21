# 0116. A zoom is never refused

## Context

The zoomed view renders the visible region in a detail pipeline beside the fitted one ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)). Where the detail cannot render, the session refuses the `View`: no plan of the region binds even with its margin shrunk, no round of a whole-image operation fits the memory budget at any tile size, or the GPU runs out of memory building or running it (`SessionError::Zoom`). It renders the fitted frame and answers the `View` with the refusal, and the app goes back to Fit. On a software GPU the whole-image rounds meet the export's refusals ([0007](0007-a-software-gpu-instead-of-a-cpu-path.md)).

On the Radeon 780M, with the default budget of 2 GB, a 61 MP photo with the Colour equalizer's guided filter on is refused at 100% and at 74%: the zoom jumps back to Fit as soon as the person lets go (#771).

Zooming in is how a person checks focus, noise and edges, and at 100% the screen shows what the export will be (principle 2). A view that cannot be zoomed loses where the person was looking and tells them nothing they can act on. The question: what the zoomed view shows when the detail cannot render, and what such a case is.

## Decision

**A zoom is never refused** (planned). Every `View` a client sends is taken and placed, on every GPU, for every photo and every edit; the frame follows it.

- **Where the detail renders,** nothing changes: the detail as decision 99 says.
- **Where it cannot,** whatever the cause (a plan that does not bind, a round with no tile size within the budget, the GPU out of memory, a failed submission), the frame at the zoom is the fitted frame enlarged to it, placed where the detail would be, as during a drag upstream of a whole-image operation (`Frame::detail_pending`). The view stays where the person put it, pans and zooms as any view does, and every later change, view or edit tries the detail again.
- **Where the fitted frame cannot render either,** the GPU out of memory or a submission failed, the frame is the last one shown, placed at the zoom, with the same mark.
- **The zoom value says so** while the frame stands in for the detail: the viewer bar's zoom value reads **⚠ 100%**, or whatever the zoom is, in the warning colour, and its tooltip gives the reason, such as "Shown enlarged: this zoom could not be rendered (…). It's tried again with your next change." Never an alert, never taking the view away.
- **It is a fault.** Each case is logged as an error with the target `pipe`, naming its cause, and each known cause is a bug with an issue of its own until the detail renders there: never an outcome a design accepts, on a hardware GPU or a software one. `SessionError::Zoom` and the `View` refusal go; a client never has to bring the view back.
- **Exports are unchanged:** an export that cannot render is refused, naming the pass and the sizes ([0007](0007-a-software-gpu-instead-of-a-cpu-path.md), [0015](0015-whole-image-passes.md)), since its file would otherwise be wrong.

## Options considered

- **Refusing the zoom and going back to Fit,** as decision 99 did: the person loses the view they asked for, on a photo and a GPU they cannot change.
- **Keeping the zoom on the last frame shown:** a view that no longer follows the edit, the stale frame #763 reported: before the round's search was made fast, the refusal came after 42 seconds, the zoomed view standing on its last frame meanwhile. It stays only for a fitted frame that cannot render either, marked.
- **A notice in the viewer bar,** text beside its controls: the viewer bar is kept for controls.
- **Rendering the detail approximately where it cannot be exact,** the guided filter with a reach, as darktable's tiling does with its overlap: sharper than the fitted frame enlarged, but different from the export at 100%. It remains a way for #771 to make more details render, chosen there, not the rule for what a failure shows.
- **A memory budget taken from the GPU,** instead of 2 GB for every GPU: fewer refusals (the 780M's 61 MP case renders at 6 GB), never none, and a larger budget alone exposed a GPU reset from an unbounded round. It is a fix for one cause, not this rule.

## Consequences

- Decision 99 no longer refuses a zoom: on a GPU that binds less the margin still shrinks to fit the binding first, and where the detail still cannot render, the zoom shows the fitted frame enlarged. On a software GPU, whole-image rounds that cannot bind show the zoom so too, where the same photo's export is refused.
- `SessionError::Zoom` goes from the session protocol; a frame standing in for a detail that failed, the fitted one enlarged or the last one, says so and why, beside `detail_pending` (planned).
- Tests: no `View` is refused; a detail that cannot render gives the fitted frame at the zoom's place, marked with its cause, and the next change tries the detail again; the Viewer keeps the zoom, its zoom value marked ⚠ with the reason in its tooltip.
- The faults left, each an issue: the round of the Colour equalizer's guided filter fitting no budget on a 61 MP photo (#771) and a lost GPU ending the app (#840). The budget is taken from the GPU (#832, decision 117), and every submission is bounded, the live frame's, a round's and an export's (#833, decision 112).
