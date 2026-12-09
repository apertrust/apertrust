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

//! A geometry drag's hold of the fitted viewport (decision 16; `docs/engine.md`, Drags):
//! small rotations within the held scale's band and the padded region keep the downscale
//! and take their plans in place, both ways, the photo whole or cropped to its middle; a
//! held frame is a fresh render at the held scale, padded or not, bit for bit, and the
//! release a fresh fitted render; the hold restarts outside the band, moves its region at
//! its size where the first geometry reads past it, and falls back where it alone passes the
//! budget, holding beside a fitted plan already past it.

mod common;

use common::raw::Raw;

use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{
    self, DOWNSCALE, Hold, Holding, Instance, Limits, Pipe, Pipeline, Plan, REGION,
};
use apertrust_operations::ashift::Ashift;
use apertrust_plugin::{ParamValues, Value};

const VIEWPORT: Pipe = Pipe::Viewport {
    width: 100,
    height: 75,
};

fn gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

/// A Bayer photo of 1200 × 800, its middle three times the viewport.
fn photo() -> Raw {
    Raw::bayer((1210, 810), [2, 2, 1206, 806], [5, 4, 1200, 800])
}

/// The default pipeline with rotate and perspective at `rotation`, its margins keeping the
/// photo's middle where `middle`, so the warp reads part of its stage, else the whole
/// photo; `shift` moves the middle across.
fn instances(raw: &Raw, rotation: f32, middle: bool, shift: f32) -> Vec<Instance<'static>> {
    let mut params = ParamValues::new();
    params.set("rotation", Value::Float(rotation));
    if middle {
        for (name, value) in [
            ("cl", 0.3 + shift),
            ("cr", 0.6 + shift),
            ("ct", 0.3),
            ("cb", 0.6),
        ] {
            params.set(name, Value::Float(value));
        }
    }
    let mut instances = raw.instances();
    instances.push(Instance {
        operation: &Ashift,
        params,
    });
    instances
}

fn fitted(raw: &Raw, instances: &[Instance]) -> Plan {
    pipeline::plan(
        instances,
        &raw.image(),
        raw.sensor(),
        VIEWPORT,
        &Limits::NONE,
    )
    .unwrap()
}

fn held(raw: &Raw, instances: &[Instance], hold: Hold) -> Plan {
    pipeline::plan_held(
        instances,
        &raw.image(),
        raw.sensor(),
        VIEWPORT,
        &Limits::NONE,
        hold,
    )
    .unwrap()
}

/// One step of a drag: the plan `holding` takes for `instances` over what `pipeline` holds.
fn step(
    raw: &Raw,
    holding: &mut Holding,
    pipeline: &Pipeline,
    instances: &[Instance],
    limits: &Limits,
) -> Plan {
    let fitted = fitted(raw, instances);
    let plan_at = |hold| {
        pipeline::plan_held(
            instances,
            &raw.image(),
            raw.sensor(),
            VIEWPORT,
            limits,
            hold,
        )
    };
    holding.plan(true, Some(pipeline.plan()), fitted, limits, plan_at)
}

fn downscale_key(plan: &Plan) -> u64 {
    let op = plan.operations.iter().find(|op| op.id == DOWNSCALE.name);
    op.expect("a downscale").key
}

/// Whether the render `names` its passes reran the downscale.
fn downscaled(names: &[(&str, f64)]) -> bool {
    (names.iter()).any(|(name, _)| *name == DOWNSCALE.name || *name == "main_region")
}

fn render(gpu: &GpuContext, pipeline: &mut Pipeline) -> Vec<[f32; 4]> {
    let timings = pipeline.render(gpu).unwrap();
    assert!(!timings.passes.is_empty());
    pipeline.output().download(gpu).unwrap()
}

fn fresh(gpu: &GpuContext, raw: &Raw, plan: Plan) -> Vec<[f32; 4]> {
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, raw.upload(gpu))).unwrap();
    render(gpu, &mut pipeline)
}

#[test]
fn held_steps_keep_the_downscale_and_their_buffers() {
    let (gpu, raw) = (gpu(), photo());
    for middle in [false, true] {
        for (from, to) in [(0.5, 3.0), (3.0, 0.5)] {
            let case = format!("middle {middle}, {from}° to {to}°");
            let start = fitted(&raw, &instances(&raw, from, middle, 0.0));
            let mut pipeline =
                pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
            pipeline.render(&gpu).unwrap();
            let mut holding = Holding::default();
            let mut kept = None;
            for k in 1..=10 {
                let rotation = from + (to - from) * k as f32 / 10.0;
                let stepped = instances(&raw, rotation, middle, 0.0);
                let plan = step(&raw, &mut holding, &pipeline, &stepped, &Limits::NONE);
                let fitting = plan.fitting.unwrap();
                assert!(fitting.held, "{case}, step {k}");
                assert_eq!(holding.scale(), Some(fitting.scale), "{case}, step {k}");
                let key = downscale_key(&plan);
                // The first step pads the region and gives the buffers their headroom;
                // every later one keeps them.
                if k > 1 {
                    assert_eq!(Some(key), kept, "{case}, step {k}: the downscale's key");
                    assert!(pipeline.accepts(&plan), "{case}, step {k}: rebuilt");
                }
                kept = Some(key);
                pipeline = pollster::block_on(pipeline.update(&gpu, plan)).unwrap();
                let timings = pipeline.render(&gpu).unwrap();
                // The first step reruns the downscale where it pads the region.
                if k > 1 {
                    assert!(!downscaled(&timings.passes), "{case}, step {k}");
                }
            }
        }
    }
}

#[test]
fn a_held_frame_is_a_fresh_render_at_the_held_scale_and_the_release_a_fitted_one() {
    let (gpu, raw) = (gpu(), photo());
    for middle in [false, true] {
        let start = fitted(&raw, &instances(&raw, 0.5, middle, 0.0));
        let mut pipeline =
            pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
        pipeline.render(&gpu).unwrap();
        let mut holding = Holding::default();
        let mut plan = None;
        for rotation in [1.0, 1.5, 2.0] {
            let stepped = instances(&raw, rotation, middle, 0.0);
            let planned = step(&raw, &mut holding, &pipeline, &stepped, &Limits::NONE);
            pipeline = pollster::block_on(pipeline.update(&gpu, planned.clone())).unwrap();
            plan = Some(planned);
        }
        let plan = plan.unwrap();
        let shown = render(&gpu, &mut pipeline);
        assert_eq!(shown, fresh(&gpu, &raw, plan.clone()), "middle {middle}");

        // At the held scale with the region the first geometry reads, unpadded: what a
        // `region` copy cuts from the padded downscale, or the downscale's own.
        let scale = plan.fitting.unwrap().scale;
        let tight = (plan.operations.iter())
            .find(|op| op.id == REGION.name)
            .map_or(plan.fitting.unwrap().region, |op| op.output_desc.region());
        let unpadded = held(
            &raw,
            &instances(&raw, 2.0, middle, 0.0),
            Hold {
                scale,
                region: Some(tight),
            },
        );
        assert_eq!(unpadded.fitting.unwrap().region, tight);
        assert_eq!(shown, fresh(&gpu, &raw, unpadded), "middle {middle}");

        // The release: the fitted plan, sharp.
        let release = fitted(&raw, &instances(&raw, 2.0, middle, 0.0));
        let plan_at = |_| unreachable!("the release holds nothing");
        let taken = holding.plan(
            false,
            Some(pipeline.plan()),
            release,
            &Limits::NONE,
            plan_at,
        );
        assert!(!taken.fitting.unwrap().held);
        assert_eq!(holding.scale(), None);
        pipeline = pollster::block_on(pipeline.update(&gpu, taken.clone())).unwrap();
        assert_eq!(render(&gpu, &mut pipeline), fresh(&gpu, &raw, taken));
    }
}

#[test]
fn the_hold_restarts_outside_its_band() {
    let raw = photo();
    let previous = fitted(&raw, &instances(&raw, 0.5, true, 0.0));
    let scale = previous.fitting.unwrap().scale;
    // A viewport `ratio` the size of the one the hold started in, as no drag gives one,
    // fits the next step at about `ratio` times the scale held.
    let viewport = |ratio: f64| Pipe::Viewport {
        width: (100.0 * ratio).round() as u32,
        height: (75.0 * ratio).round() as u32,
    };
    for (ratio, stays) in [(0.85, true), (1.05, true), (0.75, false), (1.15, false)] {
        let mut holding = Holding::default();
        let first = instances(&raw, 1.0, true, 0.0);
        let plan_at = |hold| Ok(held(&raw, &first, hold));
        let today = fitted(&raw, &first);
        holding.plan(true, Some(&previous), today, &Limits::NONE, plan_at);
        assert_eq!(holding.scale(), Some(scale), "the scale on screen");
        let second = instances(&raw, 1.5, true, 0.0);
        let (image, sensor) = (raw.image(), raw.sensor());
        let pipe = viewport(ratio);
        let today = pipeline::plan(&second, &image, sensor, pipe, &Limits::NONE).unwrap();
        let now = today.fitting.unwrap().scale;
        let plan_at = |hold| Ok(held(&raw, &second, hold));
        let plan = holding.plan(true, Some(&previous), today, &Limits::NONE, plan_at);
        let expected = if stays { scale } else { now };
        assert_eq!(plan.fitting.unwrap().scale, expected, "{ratio}");
        assert_eq!(holding.scale(), Some(expected), "{ratio}");
    }
}

#[test]
fn a_first_geometry_reading_past_the_padded_region_moves_it_at_its_size() {
    let (gpu, raw) = (gpu(), photo());
    let start = fitted(&raw, &instances(&raw, 1.0, true, 0.0));
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let mut holding = Holding::default();
    let mut padded = Vec::new();
    // The middle moved across a little, within the padding, then past it.
    for shift in [0.0, 0.005, 0.3] {
        let stepped = instances(&raw, 1.2, true, shift);
        let plan = step(&raw, &mut holding, &pipeline, &stepped, &Limits::NONE);
        let rebuilt = !pipeline.accepts(&plan);
        padded.push((plan.fitting.unwrap().region, downscale_key(&plan), rebuilt));
        pipeline = pollster::block_on(pipeline.update(&gpu, plan)).unwrap();
        pipeline.render(&gpu).unwrap();
    }
    let [
        (first, key, _),
        (kept, kept_key, kept_rebuilt),
        (moved, moved_key, moved_rebuilt),
    ] = padded[..]
    else {
        unreachable!()
    };
    assert_eq!((kept, kept_key, kept_rebuilt), (first, key, false));
    assert_ne!(moved, first, "the region moves");
    assert_eq!(moved[2..], first[2..], "at its size");
    assert_ne!(moved_key, key, "one downscale");
    assert!(!moved_rebuilt, "no rebuild");
}

#[test]
fn a_hold_past_the_budget_falls_back_to_the_fitted_plan() {
    let (gpu, raw) = (gpu(), photo());
    let start = fitted(&raw, &instances(&raw, 0.5, true, 0.0));
    let pipeline = pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
    let stepped = instances(&raw, 1.0, true, 0.0);
    let today = fitted(&raw, &stepped);
    // Room for today's plan, not for the held plan's headroom.
    let limits = Limits {
        budget: today.bytes(),
        ..Limits::NONE
    };
    let mut holding = Holding::default();
    let plan = step(&raw, &mut holding, &pipeline, &stepped, &limits);
    assert_eq!(plan.fitting, today.fitting);
    assert_eq!(holding.scale(), None);
}

#[test]
fn a_hold_beside_a_fitted_plan_already_past_the_budget_still_holds() {
    // A viewport tiles by demosaic's image alone, so its plan may pass the budget, as a
    // large raw's does at an unmeasured budget: the hold's headroom is then no reason to
    // fall back.
    let (gpu, raw) = (gpu(), photo());
    let start = fitted(&raw, &instances(&raw, 0.5, true, 0.0));
    let pipeline = pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
    let stepped = instances(&raw, 1.0, true, 0.0);
    let today = fitted(&raw, &stepped);
    let limits = Limits {
        budget: today.bytes() - 1,
        ..Limits::NONE
    };
    let mut holding = Holding::default();
    let plan = step(&raw, &mut holding, &pipeline, &stepped, &limits);
    assert!(plan.fitting.unwrap().held);
    assert!(plan.tiled.is_none());
    assert!(holding.scale().is_some());
}

#[test]
fn a_step_that_moves_neither_the_scale_nor_the_region_holds_nothing() {
    let (gpu, raw) = (gpu(), photo());
    let stepped = instances(&raw, 1.0, true, 0.0);
    let start = fitted(&raw, &stepped);
    let pipeline = pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
    let mut holding = Holding::default();
    let plan = step(&raw, &mut holding, &pipeline, &stepped, &Limits::NONE);
    assert!(!plan.fitting.unwrap().held);
    assert_eq!(holding.scale(), None);
}
