// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! The buffers a rebuild keeps for its new plan's buffers that hold nothing yet: an old
//! one of the same size, from any place, and in a slider drag's step any old one at least
//! that size, the smallest, so the release takes the fitted plan's buffers back
//! (decisions 132 and 176).

use super::super::{Reuse, fill, smallest_serving};
use super::{synthetic_plan, synthetic_plan_with, viewport};
use crate::compute::GpuImage;
use crate::gpu::GpuContext;
use crate::pipeline::{Pipe, Pipeline};
use crate::testing::gpu;
use apertrust_plugin::Value;

#[test]
fn the_same_size_serves_alone_and_in_a_drag_the_smallest_larger_one() {
    let old = [Some(64), None, Some(16), Some(32), Some(16)];
    let size = |&bytes: &u64| Some(bytes);
    for (made, same, larger) in [
        (16, Some(2), Some(2)),
        (20, None, Some(3)),
        (32, Some(3), Some(3)),
        (48, None, Some(0)),
        (65, None, None),
    ] {
        assert_eq!(
            smallest_serving(&old, made, Reuse::Same, size),
            same,
            "{made}"
        );
        assert_eq!(
            smallest_serving(&old, made, Reuse::Larger, size),
            larger,
            "{made}"
        );
    }
    // A buffer `size` refuses, as a working buffer of another format, never serves.
    let refused = |&bytes: &u64| (bytes != 64).then_some(bytes);
    assert_eq!(smallest_serving(&old, 48, Reuse::Larger, refused), None);
}

#[test]
fn a_drag_s_fill_matches_sizes_first_then_gives_the_largest_slots_the_larger_buffers() {
    let size = |&bytes: &u64, _: usize| Some(bytes);
    // `(old, made)`, and the old buffer each slot gets, as `Same` and as `Larger`.
    for (old, made, same, larger) in [
        // A small slot first in order does not take the one buffer a larger one needs.
        (
            vec![100],
            vec![50, 90],
            vec![None, None],
            vec![None, Some(100)],
        ),
        // Each exact size before any larger one.
        (
            vec![60, 100, 50],
            vec![50, 100, 55],
            vec![Some(50), Some(100), None],
            vec![Some(50), Some(100), Some(60)],
        ),
        // A slot no old buffer serves stays empty, to be made.
        (
            vec![10],
            vec![20, 5],
            vec![None, None],
            vec![None, Some(10)],
        ),
    ] {
        for (reuse, expected) in [(Reuse::Same, same), (Reuse::Larger, larger)] {
            let mut pool: Vec<Option<u64>> = old.iter().copied().map(Some).collect();
            let mut slots = vec![None; made.len()];
            fill(&mut slots, &made, &mut pool, reuse, size);
            assert_eq!(slots, expected, "{old:?} into {made:?}, {reuse:?}");
        }
    }
}

/// The synthetic photo's pipeline at `pipe`, rendered once.
fn rendered(gpu: &GpuContext, pipe: Pipe) -> Pipeline {
    let mosaic = apertrust_tools::testing::mosaic();
    let input = GpuImage::upload_mosaic(gpu, 96, 72, &mosaic).expect("it uploads");
    let plan = synthetic_plan(gpu, &input.desc(), 0.0, pipe);
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
    pipeline.render(gpu).expect("it renders");
    pipeline
}

/// Its working and scratch buffers.
fn buffers(pipeline: &Pipeline) -> Vec<wgpu::Buffer> {
    (pipeline.work.iter().map(|image| image.buffer().clone()))
        .chain(pipeline.scratch.iter().cloned())
        .collect()
}

/// Its frame's pixels, rendered.
fn frame(gpu: &GpuContext, pipeline: &mut Pipeline) -> Vec<[f32; 4]> {
    pipeline.render(gpu).expect("it renders");
    pipeline.output().download(gpu).expect("it downloads")
}

#[test]
fn after_a_drag_s_smaller_step_the_release_takes_back_the_fitted_buffers() {
    // At 100 the synthetic photo's 96 × 72 is not downscaled; a step at 40 is, so it
    // rebuilds with smaller buffers, as a lowered drag's step does. Its release takes
    // every buffer of the fitted plan back where the step kept them, larger than it
    // needed, and only some after a step that is not a drag's; each frame equals a fresh
    // pipeline's.
    let gpu = gpu();
    let (fitted, step) = (viewport(100), viewport(40));
    for drag in [true, false] {
        let pipeline = rendered(&gpu, fitted);
        let before = buffers(&pipeline);
        let input = pipeline.plan().input;
        let stepped = synthetic_plan(&gpu, &input, 0.5, step);
        assert!(!pipeline.accepts(&stepped), "the step rebuilds");
        let updated = if drag {
            pollster::block_on(pipeline.update_for_drag(&gpu, stepped))
        } else {
            pollster::block_on(pipeline.update(&gpu, stepped))
        };
        let mut pipeline = updated.expect("it updates");
        let exact = |pipeline: &mut Pipeline, pipe, ev| {
            let plan = synthetic_plan(&gpu, &input, ev, pipe);
            let mut fresh = rendered(&gpu, pipe);
            fresh = pollster::block_on(fresh.update(&gpu, plan)).expect("it updates");
            assert_eq!(
                frame(&gpu, pipeline),
                frame(&gpu, &mut fresh),
                "{drag}, {pipe:?}"
            );
        };
        exact(&mut pipeline, step, 0.5);
        let release = synthetic_plan(&gpu, &input, 0.5, fitted);
        let mut pipeline = pollster::block_on(pipeline.update(&gpu, release)).expect("it updates");
        let after = buffers(&pipeline);
        let taken_back = after
            .iter()
            .filter(|buffer| before.contains(buffer))
            .count();
        if drag {
            assert_eq!(taken_back, after.len(), "every buffer the fitted one's");
        } else {
            // The raw stage's, the same size at both, but not those past the downscale.
            assert!(taken_back < after.len(), "{taken_back} of {}", after.len());
        }
        exact(&mut pipeline, fitted, 0.5);
    }
}

#[test]
fn a_drag_s_steps_after_its_rebuild_copy_only_their_images_through_the_edit_cache() {
    // The step at 40 keeps the fitted plan's larger buffers, but its edit cache is made
    // at the step's size: each later step editing `colorin`, whose input the edit cache
    // takes, captures and gives back only that input's image, not the larger buffer
    // holding it, and renders a fresh pipeline's frame.
    let gpu = gpu();
    let (fitted, step) = (viewport(100), viewport(40));
    let pipeline = rendered(&gpu, fitted);
    let input = pipeline.plan().input;
    let clipping = |to| {
        synthetic_plan_with(
            &gpu,
            &input,
            ("colorin", "normalize", Value::Choice(to)),
            step,
        )
    };
    let mut pipeline =
        pollster::block_on(pipeline.update_for_drag(&gpu, clipping(0))).expect("it updates");
    let colorin = (pipeline.plan().operations.iter()).position(|op| op.id == "colorin");
    let colorin = colorin.expect("colorin");
    let edit = pipeline
        .plan()
        .edit_cache
        .expect("an edit cache")
        .buffer_size();
    let held = pipeline
        .image(pipeline.plan().operations[colorin].input)
        .buffer()
        .size();
    assert!(
        pipeline.plan().edit_cache_takes(colorin) && held > edit,
        "{held}, {edit}"
    );
    for value in [1, 2, 4, 2] {
        pipeline = pollster::block_on(pipeline.update_for_drag(&gpu, clipping(value)))
            .expect("it updates");
        let mut fresh = rendered(&gpu, step);
        fresh = pollster::block_on(fresh.update(&gpu, clipping(value))).expect("it updates");
        assert_eq!(
            frame(&gpu, &mut pipeline),
            frame(&gpu, &mut fresh),
            "{value}"
        );
    }
}
