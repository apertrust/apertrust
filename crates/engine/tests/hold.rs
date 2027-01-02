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
//! budget, holding beside a fitted plan already past it. The zoomed view's detail holds
//! too: at 100% and between Fit and 100%, its steps keep its copy or its downscale, its
//! frame a fresh detail's at the scale held, at 100% the zoom's.

mod common;

use common::raw::Raw;

use apertrust_engine::detail::Results;
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{
    self, DOWNSCALE, Hold, Holding, Instance, Limits, Pipe, Pipeline, Plan, REGION,
};
use apertrust_operations::ashift::Ashift;
use apertrust_operations::colorequal::ColorEqual;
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
        number: 0,
        second_slot: false,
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

/// A rotation drag in the fitted viewport with the colour equalizer's guided filter after
/// it, whose scratch grows with the rotated image: every step after the first is taken in
/// place, so the pipeline keeps the passes' times the drag's cost is read from (decision
/// 132), where a rebuild would drop them.
#[test]
fn a_whole_image_pass_s_scratch_after_the_start_is_taken_in_place() {
    let (gpu, raw) = (gpu(), photo());
    let with_filter = |rotation| {
        let mut instances = instances(&raw, rotation, false, 0.0);
        instances.push(Instance {
            operation: &ColorEqual,
            params: ParamValues::new(),
            number: 0,
            second_slot: false,
        });
        instances
    };
    let start = fitted(&raw, &with_filter(0.5));
    assert!(
        !start.scratch.is_empty(),
        "the colour equalizer has scratch"
    );
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let mut holding = Holding::default();
    for k in 1..=10 {
        let rotation = 0.5 + 2.5 * k as f32 / 10.0;
        let plan = step(
            &raw,
            &mut holding,
            &pipeline,
            &with_filter(rotation),
            &Limits::NONE,
        );
        if k > 1 {
            assert!(pipeline.accepts(&plan), "step {k}: rebuilt");
        }
        pipeline = pollster::block_on(pipeline.update(&gpu, plan)).unwrap();
        pipeline.render(&gpu).unwrap();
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
    // A viewport whose plan passes the budget tiles, but its tiled plan may pass it still,
    // where the raw stage at full resolution fills the budget alone, as a 1 MiB budget
    // against this photo's 3.9 MB float mosaic: the hold's headroom is then no reason to
    // fall back.
    let (gpu, raw) = (gpu(), photo());
    let limits = Limits {
        budget: 1 << 20,
        ..Limits::NONE
    };
    let within = |instances: &[Instance]| {
        pipeline::plan(instances, &raw.image(), raw.sensor(), VIEWPORT, &limits).unwrap()
    };
    let start = within(&instances(&raw, 0.5, true, 0.0));
    let pipeline = pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
    let stepped = instances(&raw, 1.0, true, 0.0);
    let today = within(&stepped);
    assert!(today.tiled.is_some() && today.bytes() > limits.budget);
    let plan_at = |hold| {
        pipeline::plan_held(
            &stepped,
            &raw.image(),
            raw.sensor(),
            VIEWPORT,
            &limits,
            hold,
        )
    };
    let mut holding = Holding::default();
    let plan = holding.plan(true, Some(pipeline.plan()), today, &limits, plan_at);
    assert!(plan.fitting.unwrap().held);
    assert!(plan.tiled.is_some());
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

/// The detail at `scale` of `region` over `fitted`'s source for `instances`: today's plan,
/// or through a hold `hold`'s.
fn detail_plan(
    raw: &Raw,
    fitted: &Pipeline,
    instances: &[Instance],
    (region, scale): ([u32; 4], f64),
    hold: Option<Hold>,
) -> Plan {
    let (source, _) = fitted.detail_source().expect("the viewport's source");
    let after = pipeline::detail_instances(instances, fitted.plan());
    let image = pipeline::detail_image(&raw.image(), fitted.plan());
    let pipe = Pipe::Detail { region, scale };
    let desc = source.desc();
    match hold {
        Some(hold) => pipeline::plan_held(&after, &image, desc, pipe, &Limits::NONE, hold),
        None => pipeline::plan(&after, &image, desc, pipe, &Limits::NONE),
    }
    .unwrap()
}

/// `plan`'s detail pipeline over `fitted`'s source, `old` updated or a new one, with the
/// whole-image results `results` holds, rendered: its pixels and its passes.
fn detail(
    gpu: &GpuContext,
    fitted: &Pipeline,
    results: &mut Results,
    (plan, instances): (Plan, &[Instance<'static>]),
    old: Option<Pipeline>,
) -> (Pipeline, Vec<&'static str>) {
    let (source, key) = fitted.detail_source().expect("the viewport's source");
    let after = pipeline::detail_instances(instances, fitted.plan());
    let image = plan.image.clone();
    let budget = Limits::NONE.budget;
    let planned = results.plan(
        plan,
        key,
        &after,
        &image,
        &Limits::NONE,
        budget,
        None,
        Some(fitted),
        None,
    );
    let (plan, rounds) = planned.unwrap();
    assert!(rounds.operations().is_empty(), "no whole-image results");
    let mut pipeline = pollster::block_on(results.pipeline(gpu, plan, source, old)).unwrap();
    let timings = pipeline.render(gpu).unwrap();
    (
        pipeline,
        timings.passes.iter().map(|(name, _)| *name).collect(),
    )
}

/// The key of `plan`'s start, its last cache point: the detail's copy or downscale.
fn start_key(plan: &Plan) -> u64 {
    plan.operations[*plan.cached.last().expect("a start")].key
}

#[test]
fn a_held_detail_keeps_its_start_and_is_a_fresh_detail_at_the_scale_held() {
    let (gpu, raw) = (gpu(), photo());
    for middle in [false, true] {
        for scale in [1.0, 0.5] {
            let case = format!("middle {middle}, at {scale}");
            let first = instances(&raw, 1.0, middle, 0.0);
            let mut fitted =
                pollster::block_on(Pipeline::new(&gpu, fitted(&raw, &first), raw.upload(&gpu)))
                    .unwrap();
            fitted.render(&gpu).unwrap();
            // The middle half of the output at the zoom's scale.
            let size = (fitted.plan().extent()).map(|side| (f64::from(side) * scale) as u32);
            let at = ([size[0] / 4, size[1] / 4, size[0] / 2, size[1] / 2], scale);
            let mut results = Results::default();
            let today = detail_plan(&raw, &fitted, &first, at, None);
            let (mut pipeline, _) = detail(&gpu, &fitted, &mut results, (today, &first), None);
            let mut holding = Holding::default();
            let mut kept = None;
            let mut last = None;
            for k in 1..=5 {
                let stepped = instances(&raw, 1.0 + 0.1 * k as f32, middle, 0.0);
                let today = detail_plan(&raw, &fitted, &stepped, at, None);
                let plan_at = |hold| Ok(detail_plan(&raw, &fitted, &stepped, at, Some(hold)));
                let plan = holding.plan(true, Some(pipeline.plan()), today, &Limits::NONE, plan_at);
                let fitting = plan.fitting.unwrap();
                assert!(fitting.held, "{case}, step {k}");
                if scale == 1.0 {
                    assert_eq!(fitting.scale, 1.0, "{case}: the zoom's scale");
                }
                let key = start_key(&plan);
                if k > 1 {
                    assert_eq!(Some(key), kept, "{case}, step {k}: the start's key");
                }
                kept = Some(key);
                let ran;
                (pipeline, ran) = detail(
                    &gpu,
                    &fitted,
                    &mut results,
                    (plan.clone(), &stepped),
                    Some(pipeline),
                );
                // The first step pads the region; every later one starts after the start,
                // the engine's `region` copy cutting the first region from it.
                if k > 1 {
                    let starts = (ran.iter())
                        .filter(|name| [REGION.name, DOWNSCALE.name, "main_region"].contains(name));
                    assert_eq!(starts.count(), 1, "{case}, step {k}: {ran:?}");
                }
                last = Some((plan, stepped));
            }
            let (plan, stepped) = last.unwrap();
            let shown = pipeline.output().download(&gpu).unwrap();
            // At the scale held with the region the first geometry reads, unpadded; at 100%
            // the zoom's own, today's plan.
            let tight = (plan.operations.iter())
                .rfind(|op| op.id == REGION.name)
                .map_or(plan.fitting.unwrap().region, |op| op.output_desc.region());
            let hold = Hold {
                scale: plan.fitting.unwrap().scale,
                region: Some(tight),
            };
            let mut fresh = vec![detail_plan(&raw, &fitted, &stepped, at, Some(hold))];
            if scale == 1.0 {
                fresh.push(detail_plan(&raw, &fitted, &stepped, at, None));
            }
            for plan in fresh {
                let (fresh, _) = detail(
                    &gpu,
                    &fitted,
                    &mut Results::default(),
                    (plan, &stepped),
                    None,
                );
                assert_eq!(shown, fresh.output().download(&gpu).unwrap(), "{case}");
            }
        }
    }
}
