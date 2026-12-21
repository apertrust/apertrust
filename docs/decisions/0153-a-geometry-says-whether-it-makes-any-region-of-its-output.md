# 0153. A geometry says whether it makes any region of its output

## Context

An export at a size with high quality resamples at finalscale's place, after every geometry ([0016](0016-geometry-for-operations-that-move-pixels.md), [0056](0056-export-as-an-engine-job.md)). darktable's input length for the resample can leave the last row or column of its stage unread, at a third for one. A whole-image pass before the resample lays its scratch out as that whole stage. Its first round of tiles covers the whole stage ([0015](0015-whole-image-passes.md)). So the untiled plan has to make the whole stage there too. Otherwise the pass covers only part of it, and the tiles differ from the untiled export ([0013](0013-tiled-exports-equal-to-untiled-ones.md)). After a turn the part left out is no longer at the stage's far edge, so the pass's layout moves.

The planner made the whole stage where only turns and mirrors came before the resample. After rotate and perspective followed by a turn it made only what the resample reads. With the tone equalizer after them, at a third, up to 27 of 720 pixels of the engine tests' 98 × 76 photo differed between the tiled and the untiled export, by up to 0.003. The planner could not tell a warp, which can make any region of its output from its bounds, from crop, whose output is its input region moved, with no pass.

## Decision

**Every geometry says whether it makes any region of its output from its bounds:** `Geometry::makes_any_region(&self, input: [u32; 2]) -> bool`, `input` its input's extent at full resolution, with no default, so every geometry answers.

| Geometry | Answer | Why |
| --- | --- | --- |
| Rotate and perspective | Yes, but with darktable's insane data | A warp: it clamps its positions to its bounds and mirrors its taps at them, as in every tile. With insane data it runs no pass, its output its input. |
| Crop | No | Its window is a translation with no pass: its output is its input region moved. |
| Orientation | No | Its output is exactly the pixels it reads, turned. The planner hands a turn the whole stage after it (`Geometry::whole_pixels`). |

finalscale is the engine's resample, not a `Geometry`, so it has no answer.

**The planner** (`pipeline/regions.rs`): in an untiled export at a size, where the resample makes its whole stage, the plan makes that whole stage before the resample. It does so when every geometry before the resample is of whole pixels or makes any region of its output. A warp then makes the whole stage from the bounds of what the resample reads, and reads all of them, as the untiled plan does everywhere else. So the operations before it make what their whole-image passes are laid out as. Otherwise the plan makes what the resample reads, as before. Tiles are unchanged.

So rotate and perspective's untiled export with high quality makes the row or column the resample leaves unread, and every pixel the resample reads is the same as before. Each whole-image pass between the warp and finalscale, after a turn too, covers the stage it is laid out as. One before the warp, haze removal's, still covers the warp's bounds. The tiled export is the untiled one bit for bit. The test is `whole_image_passes_after_a_turn_cover_their_stage_before_finalscale` (`crates/engine/tests/geometry.rs`). It runs:

- the tone equalizer after every orientation, with and without rotate and perspective
- bloom, soften, the colour equalizer and Tones after rotate and perspective, with a mirror and with a quarter turn
- haze removal before rotate and perspective, with the same turns

## Options considered

- **A `Geometry` method saying whether it makes any region of its output from its bounds** (chosen): an interface change, every geometry answering, with no pass added and no export refused.
- **Crop runs a copy pass at an export's size,** so every geometry could make the whole stage: one pass more in every such export, to fix a case crop does not cause.
- **A window for the whole-image operations after such a geometry,** as haze removal covers before a crop (`Operation::whole_image_covers_window`): bloom, soften and the colour equalizer cover no window, so those exports would be refused.

## Consequences

- An interface change in `apertrust-plugin`: each geometry answers, the test geometries too. Lens correction's warp, planned ([0025](0025-lens-correction.md)), answers yes.
- `docs/plugins.md` describes the method, and `docs/engine.md` (Size and resampling) and `docs/ports/finalscale.md` describe the whole stage before finalscale.
