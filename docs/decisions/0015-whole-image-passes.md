# 0015. Whole-image passes

## Context

Some operations need the whole image before their per-pixel work:

- highlight reconstruction's statistic (16 bytes);
- the tone equalizer's mask grid (about 4 MB at 2400×1600, 60 to 135 MB at 61 MP);
- haze removal's estimate;
- the blurs of bloom, soften and the colour equalizer;
- local contrast's pyramids.

How do they run on the GPU with no readback, in tiled exports, and in a viewport at another scale? A band drag must stay one pass, and every view must show the export's processing.

## Decision

**One kind of pass for all of them.** A whole-image pass sees the whole image at the pipe's scale before its operation's later passes run, or, in a zoomed round run area by area (planned, below), as much of it as each area's results read. It writes a result of any size into the operation's scratch buffers, which later passes bind. Nothing is read back. The code's `PassKind::Reduction` is to be renamed `PassKind::WholeImage`.

- A statistic runs in two dispatches, since WGSL has no float atomics: each workgroup writes a partial result, one workgroup combines them. The combination belongs to the statistic.
- Its scratch is counted in the plan's memory and the budget like any buffer.
- Its uniforms and tables hold only what it reads, never a parameter only its operation's later passes use (the tone equalizer's band curve).
- A grid's buffers are float2 halves, 8 bytes a cell at most; a full-resolution intermediate is scratch laid out as an image, bound in row strips ([0014](0014-row-strips-for-images-over-one-binding.md)).

**Its stage is at the pipe's scale.** The planner gives every RGBA image `ImageDesc::scaled_extent` beside `extent` (full resolution) and `origin`. It is:

- the stage itself, up to the viewport's downscale or an export's resample;
- the fitted size, after the downscale;
- the export's output, after an export's resample, by darktable's double floor. `ImageContext::whole_image` returns it in every pipe. It is left out of the keys.

**Lengths follow the scale** from their full-resolution values: darktable's radius at full resolution times the scale. Where an integer is needed the scaled radius rounds to the nearest, and a size darktable derives from it keeps darktable's derivation and rounding (the tone equalizer's grid radius `radius < 4 ? 1 : (int)(radius / 4.0f)`). A branch darktable takes on a length scaled to the pipe follows the full-resolution length, so every smaller view does the export's processing at its scale ([0063](0063-departures-from-darktable-and-views-below-full-scale.md)). At scale 1 (an export, its tiles, the 100% view) the result is darktable's exactly.

The zoomed view's detail pipeline takes its whole-image results from a first round over the whole image at its scale, as an export's. The round is held in its scratch under the untiled plan's key with no region. Planned: for an operation that declares how far its whole-image results reach (`Operation::whole_image_reach`), the round runs in areas of the stage, the part the detail reads first and the rest in the background at idle turns, nearest the view first, until it covers the whole stage. Each area's values are the whole stage's bit for bit, and statistics of the whole image stay in a round over the whole stage at once ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)). Haze Removal's full-resolution part is borrowed from the fitted viewport by key.

- At 100%, where the fitted viewport, tiled or with geometry, estimates at its own scale, the detail computes the estimate in its own round at full resolution.
- Below 100%, upright, with an estimate to borrow: the detail borrows it alone, and its round runs `plane_downscale` to the detail's scale.
- Below 100%, upright, with none to borrow: its round estimates at full resolution first.
- Below 100%, with geometry after haze removal, or from a tiled viewport's mosaic: it estimates at the detail's scale, as the fitted viewport at that scale does ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)).

**The viewport's target:** below scale 1 the result is the same processing within a measured target. The baseline is the per-pixel gap: every value a pixel reads from other pixels held at the export's, and every per-pixel step at the view's scale. The whole-image part's share is at most 0.15 mean ΔE2000 at 2400×1600 and at 1/2, and 0.4 at 1/4 and 1/8, through a setting only the tests reach.

**Keyed apart:** an operation's whole-image passes are keyed on their input's key in the untiled plan of the same pipe, their operation's id, version and scale, and their own bytes. The key has no region, tile or origin; a zoomed round run area by area keeps which areas are done beside it, never in it. A render restarting at the edited operation skips them while the key holds, so a tone equalizer band drag is one per-pixel pass. A viewport rebuild keeps their scratch by key.

**After demosaic, two rounds of export tiles, by opt-in.** An operation opts in through `Operation::tiles_whole_image_passes(params)` when its whole-image passes are one run, and each input-reading pass writes only the scratch its tile owns. The run is the passes that read its input, then those that read only scratch.

- The first round runs each tile up to and through that run, writing its part into scratch the export holds across rounds.
- The scratch-only passes run once.
- The second round runs the tiles again through the rest, planned without them.

Each run takes a first round at its own scale, before or after the export's resample. An operation that does not opt in runs whole with everything before it. A first-round tile is grown right and below by the operation's overlap, `Operation::first_round_overlap`, a pixel unless it says more. So each result is computed whole by a tile that holds all it reads, alike wherever two compute it. Tones' grid cells span up to 11 pixels at 61 MP, so its tiles reach a cell further.

**Full-resolution estimates in the viewport.** An operation whose estimate is not scale-invariant opts in through `Operation::whole_image_at_full_resolution(params)` (haze removal).

- In the untiled viewport without a geometry after it, its whole-image passes read the full-resolution image (`Resource::FullResolution`), keyed on that image at scale 1 so a resize keeps them.
- In a tiled viewport, or with a geometry after it until orientation's work lifts that, it estimates at the viewport's scale.
- The scratch its later passes read per pixel is downscaled by the viewport's box filter, keyed on the viewport's size.
- Its `main` runs at the viewport's scale.

Without high quality, an export's resample comes after the last such operation planned.

**Scratch an export holds** is left out of each tile's size: the tile search sizes tiles without it and logs the total under `-d memory` where it exceeds the budget. Every buffer of it must still bind.

## Options considered

- A pass kind of its own for large results: repeats every rule for the same behaviour.
- The export's grid for every view: removes little of the gap and reruns the full-resolution chain on every upstream change.
- A grid at a fixed resolution shared by every pipe: departs from darktable at export.
- darktable's preview branches below scale 1: a different processing from the export's.
- Everything up to a whole-image operation run whole for good: exceeds the budget at 61 MP and lavapipe's binding at 8.4 MP.
- The operation's input assembled whole between the rounds: 16 bytes a pixel, beyond lavapipe's and WARP's largest buffer at 150 MP.
- Haze Removal before the downscale, or its gap accepted: a pass at full resolution on every drag, or a viewport far from the export.

## Consequences

- An export with the tone equalizer pays the stretch from demosaic to it twice, about 270 ms at 61 MP on the M4.
- An upstream change reruns haze removal's estimate at full resolution, about 72 ms at 10 MP on the M4; a resize of a 61 MP viewport runs 8 passes, not 31.
- Planned before Phase 3's exit: image-shaped scratch bound in windows on a software GPU, lifting [0007](0007-a-software-gpu-instead-of-a-cpu-path.md)'s refusals of local contrast, bloom, soften, the colour equalizer, filmic rgb and haze removal.
- The zoomed view's round is built. The detail takes each operation's whole-image result from a first round over the whole image at the detail's scale: an export's tiles at 1 and detail tiles below it, held under the untiled plan's key. Haze Removal's is borrowed from the fitted viewport or estimated in the detail's own round, below 100% as decision 99 gives its three cases ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)). An upstream drag past Fit reruns it. At 100% on the M4 at 61 MP that takes about 63 ms of GPU time for the tone equalizer, 90 ms for the whole frame, and about 275 ms for local contrast, which runs whole (`docs/engine.md`, The zoomed view).
- Planned: a zoomed round area by area, the part its region reads first and the rest in the background, for an operation that declares a whole-image reach, the Colour Equalizer first ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)).
- Planned: operations between demosaic and haze removal reaching the fitted viewport's estimate through a round at scale 1; the rename; local contrast restructured to tile.
