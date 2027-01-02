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

//! A slow slider drag at Fit through the session (decision 132): with the budget set low,
//! so the small synthetic photo's drag is slow, its steps render at 1/4 of the fitted
//! scale from the first step whose passes have times, at one scale and place, the plan
//! taken in place; the release, a cancel or any other batch renders the fitted frame a
//! fresh render gives; a geometry drag's hold holds the lowered scale; past Fit nothing is
//! lowered; the scopes count a lowered frame, and a tool's picker measures nothing in it.
//! Without timestamp queries no drag is lowered, and the tests that need one stop there.

use apertrust_tools::processing::levels::Levels;
use apertrust_tools::processing::rotate_and_perspective::{
    ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
};
use apertrust_tools::processing::vignetting::Vignetting;

use super::*;
use crate::pipeline::Lowering;
use crate::view::{View, ViewScale};

/// The synthetic photo's viewport (`Driven::open`).
const BOUNDS: (u32, u32) = (40, 40);

/// A budget and a target below any step's cost, one whose passes the GPU timed at nothing
/// included, so every drag lowers, to [`QUARTER`] (decision 132).
const SLOW: [f64; 2] = [-1.0, -1.0];

/// A budget above any step's cost, so every drag that decides stays at the fitted scale.
const FAST: [f64; 2] = [f64::MAX, f64::MAX];

/// The scale every drag lowers to within [`SLOW`].
const QUARTER: f64 = 0.25;

/// An engine with `tools` whose every drag lowers, to [`QUARTER`].
fn slow(tools: &'static [&'static dyn ProcessingTool]) -> Driven {
    let mut driven = Driven::new(tools);
    driven.engine.seams.drag_budget = Some(SLOW);
    driven
}

/// Whether the device times passes, without which no drag is lowered.
fn timestamps(driven: &Driven) -> bool {
    (driven.gpu.device.features()).contains(wgpu::Features::TIMESTAMP_QUERY)
}

fn brightness(value: f32, done: bool) -> Command {
    set("brightness", ControlValue::Number(value), done)
}

/// The open photo's lowering, a trial as the choice it tries: the seam keeps every test
/// drag's choice whatever the GPU's times.
fn lowering(driven: &Driven) -> Lowering {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport.lowering.choice()
}

/// The scale of a frame of the photo in `events` lowered to `scale` of the fitted one in
/// `bounds`.
fn lowered_to(events: &[Event], bounds: (u32, u32), scale: f64) -> f64 {
    let lowered = pipeline::lowered(bounds, scale);
    FramePlace::fitted(placed(events).extent, lowered).scale
}

/// The last frame's pixels in `events`, read back.
fn last_pixels(gpu: &GpuContext, events: &[Event]) -> Vec<u8> {
    pixels(gpu, last_frame(events))
}

/// The frame a fresh session renders of the synthetic photo with Sample's brightness at
/// `value`, its pixels read back.
fn fresh(name: &str, value: f32) -> Vec<u8> {
    let path = scratch(name);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([brightness(value, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let bytes = last_pixels(&driven.gpu, &events);
    remove(&path);
    bytes
}

/// The tool picker's readings in `events`.
fn tool_readings(events: &[Event]) -> Vec<&ToolReading> {
    (events.iter())
        .filter_map(|e| match e {
            Event::Picker {
                reading: Some(reading),
                ..
            } => reading.tool.as_ref(),
            _ => None,
        })
        .collect()
}

#[test]
fn a_fast_drag_stays_at_the_fitted_scale() {
    let path = scratch("drag-scale-fast");
    let mut driven = Driven::new(&[&Sample]);
    driven.engine.seams.drag_budget = Some(FAST);
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    for value in [0.6, 0.7, 0.8] {
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(placed(&events).scale, fitted(&events, BOUNDS), "{value}");
        let decided = if timestamps(&driven) {
            Lowering::Fitted
        } else {
            Lowering::Undecided
        };
        assert_eq!(lowering(&driven), decided, "{value}");
    }
    remove(&path);
}

#[test]
fn a_slow_drag_lowers_from_its_first_step_at_one_scale_and_place_taken_in_place() {
    let path = scratch("drag-scale-slow");
    let mut driven = slow(&[&Sample]);
    driven.open(&path);
    let events = driven.run([brightness(0.5, true)]);
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    let fitted_frame = last_frame(&events);
    let fitted_size = (fitted_frame.width, fitted_frame.height);
    let live = |driven: &Driven| {
        let open = driven.engine.open.as_ref().expect("a photo open");
        open.viewport
            .pipeline
            .as_ref()
            .expect("its pipeline")
            .bytes()
    };
    let (bytes, compiled) = (live(&driven), driven.engine.seams.compiled);
    driven.run([Command::Scopes(Some(Graphs::default()))]);
    driven.readings();
    let mut places = Vec::new();
    for value in [0.6, 0.7, 0.8] {
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(lowering(&driven), Lowering::Lowered(QUARTER), "{value}");
        let place = placed(&events);
        assert_eq!(place.scale, lowered_to(&events, BOUNDS, QUARTER), "{value}");
        assert!(place.scale < fitted(&events, BOUNDS), "{value}");
        let frame = last_frame(&events);
        assert!(
            frame.width < fitted_size.0 && frame.height < fitted_size.1,
            "{value}: {}×{} against {fitted_size:?}",
            frame.width,
            frame.height
        );
        // The scopes count the lowered frame, as every frame.
        let readings = driven.readings();
        let counted = readings
            .iter()
            .find(|reading| reading.through == frame.through);
        let counted = counted.unwrap_or_else(|| panic!("{value}: {readings:?}"));
        assert_eq!((counted.width, counted.height), (frame.width, frame.height));
        places.push(place);
        // Taken in the fitted pipeline's buffers: nothing rebuilt or compiled.
        assert_eq!(live(&driven), bytes, "{value}");
        assert_eq!(driven.engine.seams.compiled, compiled, "{value}");
    }
    assert!(
        places.windows(2).all(|pair| pair[0] == pair[1]),
        "{places:?}"
    );
    remove(&path);
}

/// A drag of Sample's brightness through `values`, undone by its release at 0.5, the
/// scale it took and the place each step's frame had.
fn dragged(driven: &mut Driven, values: [f32; 3]) -> (Lowering, Vec<f64>) {
    let mut scales = Vec::new();
    let mut lowered = Lowering::default();
    for value in values {
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        scales.push(placed(&events).scale);
        lowered = lowering(driven);
    }
    driven.run([brightness(0.5, true)]);
    (lowered, scales)
}

/// `engine.lower_slow_drags` off, a drag the budget would lower stays at the fitted scale
/// at every step, as one in a session started with it off; on again, from the next drag it
/// lowers (decision 132).
#[test]
fn a_drag_is_lowered_only_while_the_setting_is_on() {
    let path = scratch("drag-scale-setting");
    let mut driven = slow(&[&Sample]);
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    let values = [0.6, 0.7, 0.8];
    let (lowered, scales) = dragged(&mut driven, values);
    assert_eq!(lowered, Lowering::Lowered(QUARTER));
    assert!(scales.iter().all(|&scale| scale < fitted_scale_of(&driven)));

    let events = driven.run([Command::LowerSlowDrags(false)]);
    assert!(
        events.iter().all(|e| !matches!(e, Event::Frame(_))),
        "no render"
    );
    let (kept, scales) = dragged(&mut driven, values);
    assert_eq!(kept, Lowering::Fitted);
    assert!(
        scales
            .iter()
            .all(|&scale| scale == fitted_scale_of(&driven))
    );

    driven.run([Command::LowerSlowDrags(true)]);
    let (again, _) = dragged(&mut driven, values);
    assert_eq!(again, Lowering::Lowered(QUARTER));
    remove(&path);
}

/// Levels on at its defaults, which plans no `rgblevels` but hosts its histogram's readout
/// where it would run (decision 150), a drag the budget would lower lowers, as with Levels
/// off: its cost is of the plan as it renders, its readouts hosted.
#[test]
fn a_drag_lowers_with_levels_on_at_its_defaults() {
    static TOOLS: [&dyn ProcessingTool; 2] = [&Sample, &Levels];
    let path = scratch("drag-scale-levels");
    let mut driven = slow(&TOOLS);
    driven.open(&path);
    driven.run([
        Command::Enable {
            tool: "levels".to_owned(),
            on: true,
        },
        brightness(0.5, true),
    ]);
    // No instance planned, its readout hosted.
    let open = driven.engine.open.as_ref().expect("a photo open");
    let pipeline = open.viewport.pipeline.as_ref().expect("its pipeline");
    let ops = pipeline.plan().operations.iter();
    assert!(ops.clone().all(|op| op.id != "rgblevels"));
    let mut hosted = ops.flat_map(|op| &op.readouts);
    assert!(hosted.any(|readout| readout.operation == "rgblevels"));
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    let (lowered, scales) = dragged(&mut driven, [0.6, 0.7, 0.8]);
    assert_eq!(lowered, Lowering::Lowered(QUARTER));
    assert!(scales.iter().all(|&scale| scale < fitted_scale_of(&driven)));
    remove(&path);
}

/// The states a drag of Sample's brightness through `values` took at each step, undone by
/// its release at 0.5: a trial as its choice, marked.
fn tried(driven: &mut Driven, values: [f32; 3]) -> Vec<(bool, Lowering)> {
    let mut states = Vec::new();
    for value in values {
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let open = driven.engine.open.as_ref().expect("a photo open");
        let state = open.viewport.lowering;
        states.push((matches!(state, Lowering::Trying { .. }), state.choice()));
    }
    driven.run([brightness(0.5, true)]);
    states
}

/// A drag's trial holds for the tool's next drags: a scale that did not pay is not tried
/// again, and one that paid needs no new trial, until the viewport's bounds or the edit's
/// operations change, when the next drag is tried afresh (decision 132).
#[test]
fn a_drag_s_trial_holds_until_the_bounds_or_the_operations_change() {
    static TOOLS: [&dyn ProcessingTool; 2] = [&Sample, &Vignetting];
    let path = scratch("drag-scale-remembered");
    let mut driven = slow(&TOOLS);
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    let values = [0.6, 0.7, 0.8];
    let (fitted, low) = (Lowering::Fitted, Lowering::Lowered(QUARTER));
    let (trying, kept) = ((true, low), (false, low));
    // The first drag's trial does not pay: fitted from its second step.
    driven.engine.seams.trials_fail = true;
    let back = [trying, (false, fitted), (false, fitted)];
    assert_eq!(tried(&mut driven, values), back, "the trial");
    // The next stays fitted though a trial would pay now.
    driven.engine.seams.trials_fail = false;
    let not_tried = [(false, fitted); 3];
    assert_eq!(tried(&mut driven, values), not_tried, "remembered");
    // Other bounds: tried afresh, and it pays.
    let resize = Command::Resize {
        width: 48,
        height: 48,
    };
    driven.run([resize]);
    assert_eq!(tried(&mut driven, values), [trying, kept, kept], "resized");
    // Kept at once though a trial would fail now.
    driven.engine.seams.trials_fail = true;
    assert_eq!(tried(&mut driven, values), [kept; 3], "remembered, kept");
    // Vignetting's first change adds its operation: tried afresh, and it fails.
    driven.run([Command::SetControl {
        tool: "vignetting".to_owned(),
        control: "size".to_owned(),
        value: ControlValue::Number(60.0),
        done: true,
    }]);
    assert_eq!(tried(&mut driven, values), back, "another operation");
    remove(&path);
}

/// The fitted scale of the synthetic photo in [`BOUNDS`].
fn fitted_scale_of(driven: &Driven) -> f64 {
    let open = driven.engine.open.as_ref().expect("a photo open");
    let extent = open
        .viewport
        .pipeline
        .as_ref()
        .expect("its pipeline")
        .plan()
        .extent();
    FramePlace::fitted(extent, BOUNDS).scale
}

/// A session started with the setting off never lowers, and the default is on.
#[test]
fn a_session_started_with_the_setting_off_never_lowers() {
    assert!(ViewOptions::default().lower_slow_drags);
    let path = scratch("drag-scale-setting-off");
    let view = ViewOptions {
        lower_slow_drags: false,
        ..ViewOptions::default()
    };
    let mut driven = Driven::with(&[&Sample], view);
    driven.engine.seams.drag_budget = Some(SLOW);
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    let (lowered, scales) = dragged(&mut driven, [0.6, 0.7, 0.8]);
    assert!(matches!(lowered, Lowering::Fitted | Lowering::Undecided));
    assert!(
        scales
            .iter()
            .all(|&scale| scale == fitted_scale_of(&driven))
    );
    remove(&path);
}

#[test]
fn a_cold_drag_renders_its_first_step_fitted_then_lowers() {
    // Grain's first change adds its operation, so the first step's plan has passes with no
    // time yet.
    let path = scratch("drag-scale-cold");
    let mut driven = slow(TOOLS);
    driven.open(&path);
    let strength = |value: f32| Command::SetControl {
        tool: "grain".to_owned(),
        control: "strength".to_owned(),
        value: ControlValue::Number(value),
        done: false,
    };
    let events = driven.run([strength(10.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    assert_eq!(lowering(&driven), Lowering::Undecided);
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    for value in [20.0, 30.0] {
        let events = driven.run([strength(value)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(lowering(&driven), Lowering::Lowered(QUARTER), "{value}");
        let scale = placed(&events).scale;
        assert_eq!(scale, lowered_to(&events, BOUNDS, QUARTER), "{value}");
    }
    remove(&path);
}

#[test]
fn every_end_of_a_lowered_drag_renders_the_fitted_frame_a_fresh_render_gives() {
    // The release where the drag stopped, at a value of its own, and the cancel, which puts
    // back the brightness before the drag; then another command.
    let ends: [(&str, Command, f32); 4] = [
        ("the release where it stopped", brightness(0.8, true), 0.8),
        ("a release elsewhere", brightness(0.9, true), 0.9),
        ("a cancel", cancel(), 0.5),
        (
            "another command",
            set("grain", ControlValue::Number(0.0), true),
            0.8,
        ),
    ];
    for (end, command, value) in ends {
        let name = format!("drag-scale-end-{}", end.replace(' ', "-"));
        let path = scratch(&name);
        let mut driven = slow(&[&Sample]);
        driven.open(&path);
        driven.run([brightness(0.5, true)]);
        for value in [0.6, 0.7, 0.8] {
            let events = driven.run([brightness(value, false)]);
            assert!(failures(&events).is_empty(), "{end}: {events:?}");
        }
        let lowered = timestamps(&driven);
        assert_eq!(driven.engine.holds(), lowered, "{end}");
        let events = driven.run([command]);
        assert!(failures(&events).is_empty(), "{end}: {events:?}");
        assert_eq!(lowering(&driven), Lowering::Undecided, "{end}");
        assert!(!driven.engine.holds(), "{end}");
        if lowered {
            assert_eq!(placed(&events).scale, fitted(&events, BOUNDS), "{end}");
            let settled = last_pixels(&driven.gpu, &events);
            assert!(settled == fresh(&format!("{name}-fresh"), value), "{end}");
        }
        remove(&path);
    }
}

/// What a drag's three steps and its release gave.
struct Stepped {
    /// The fitted plans each step made.
    made: Vec<usize>,
    /// Each step's frame: its place and its pixels read back.
    frames: Vec<(FramePlace, Vec<u8>)>,
    /// The release's frame.
    settled: Vec<u8>,
}

/// A lowered drag of `photo`, in a session that plans the fitted viewport at every step
/// where `plans_fitted`; `None` without the GPU's timestamps, where no drag is lowered.
fn lowered_drag(photo: &str, plans_fitted: bool) -> Option<Stepped> {
    let path = scratch(&format!("drag-scale-kept-{plans_fitted}")).with_file_name(photo);
    let mut driven = slow(&[&Sample]);
    driven.engine.seams.plans_fitted = plans_fitted;
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    if !timestamps(&driven) {
        remove(&path);
        return None;
    }
    let (mut made, mut frames) = (Vec::new(), Vec::new());
    for value in [0.6, 0.7, 0.8] {
        let before = driven.engine.seams.fitted_plans;
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(lowering(&driven), Lowering::Lowered(QUARTER), "{value}");
        made.push(driven.engine.seams.fitted_plans - before);
        frames.push((placed(&events), last_pixels(&driven.gpu, &events)));
    }
    let events = driven.run([brightness(0.8, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    let settled = last_pixels(&driven.gpu, &events);
    remove(&path);
    Some(Stepped {
        made,
        frames,
        settled,
    })
}

#[test]
fn a_lowered_step_keeps_to_its_own_plan_and_renders_what_planning_the_fitted_one_renders() {
    // Bayer and X-Trans: the first step chooses from the fitted plan, and each later one
    // plans at the lowered scale alone, where a session that plans the fitted viewport at
    // every step renders every frame the same, at the same place, bit for bit. The release
    // renders a fresh session's frame.
    for photo in ["synthetic.ARW", "xtrans.ARW"] {
        let Some(kept) = lowered_drag(photo, false) else {
            return;
        };
        assert_eq!(kept.made, [1, 0, 0], "{photo}");
        let planned = lowered_drag(photo, true).expect("the GPU's timestamps");
        assert_eq!(planned.made, [1, 1, 1], "{photo}");
        assert!(kept.frames == planned.frames, "{photo}");
        assert!(kept.settled == planned.settled, "{photo}");
        let path = scratch("drag-scale-kept-fresh").with_file_name(photo);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let events = driven.run([brightness(0.8, true)]);
        assert!(failures(&events).is_empty(), "{photo}: {events:?}");
        assert!(kept.settled == last_pixels(&driven.gpu, &events), "{photo}");
        remove(&path);
    }
}

#[test]
fn two_drags_in_a_row_each_lower_and_a_release_batched_with_the_next_renders_fitted() {
    let path = scratch("drag-scale-twice");
    let mut driven = slow(&[&Sample]);
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    let step = |driven: &mut Driven, value: f32| {
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(lowering(driven), Lowering::Lowered(QUARTER), "{value}");
        assert_eq!(placed(&events).scale, lowered_to(&events, BOUNDS, QUARTER));
    };
    step(&mut driven, 0.6);
    let events = driven.run([brightness(0.6, true)]);
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    // The second drag lowers from its first step, by the release's times.
    step(&mut driven, 0.7);
    step(&mut driven, 0.8);
    // Its release in one batch with the next gesture's first step: no drag's step, so
    // fitted; the next step lowers again.
    let events = driven.run([brightness(0.8, true), brightness(0.9, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    assert_eq!(lowering(&driven), Lowering::Undecided);
    step(&mut driven, 1.0);
    remove(&path);
}

#[test]
fn a_lowered_geometry_drag_holds_the_lowered_scale() {
    let rotate = |degrees: f32, done: bool| Command::SetControl {
        tool: ROTATE_AND_PERSPECTIVE.to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(degrees),
        done,
    };
    let path = scratch("drag-scale-geometry");
    let mut driven = slow(&[&RotateAndPerspective]);
    driven.open(&path);
    // A geometry drag whose frames move is never lowered (decision 181): this one's do not.
    driven.run([Command::MoveGeometryDrags(false)]);
    let events = driven.run([rotate(1.0, true)]);
    let on_screen = placed(&events).scale;
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    let held = |driven: &Driven| {
        let open = driven.engine.open.as_ref().expect("a photo open");
        open.viewport.holding.scale()
    };
    let mut lowered = None;
    for degrees in [1.5, 2.0, 2.5, 3.0] {
        let events = driven.run([rotate(degrees, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let scale = placed(&events).scale;
        match lowering(&driven) {
            // The hold's first step changes the plan's buffers, so its passes have no
            // time yet: held at the scale on screen.
            Lowering::Undecided => {
                assert_eq!(lowered, None, "{degrees}°: undecided after lowering");
                assert_eq!(scale, on_screen, "{degrees}°");
            }
            // The cost taken on the plan the hold gives, then that plan held at the
            // lowered scale, one held scale for the rest of the drag.
            Lowering::Lowered(QUARTER) => {
                assert_eq!(held(&driven), Some(scale), "{degrees}°");
                let ratio = scale / on_screen;
                assert!((0.2..0.3).contains(&ratio), "{degrees}°: {ratio}");
                assert!(lowered.is_none_or(|lowered| lowered == scale), "{degrees}°");
                lowered = Some(scale);
            }
            other => panic!("{degrees}°: {other:?}"),
        }
    }
    assert!(lowered.is_some(), "lowered by the drag's second step");
    let events = driven.run([rotate(3.0, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        (held(&driven), lowering(&driven)),
        (None, Lowering::Undecided)
    );
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    remove(&path);
}

#[test]
fn past_fit_no_drag_is_lowered() {
    let path = scratch("drag-scale-zoomed");
    let mut driven = slow(&[&Sample]);
    driven.open(&path);
    driven.run([Command::View(View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    })]);
    let mut events = driven.run([brightness(0.5, true)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    for value in [0.6, 0.7, 0.8] {
        let mut events = driven.run([brightness(value, false)]);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(lowering(&driven), Lowering::Undecided, "{value}");
        assert_eq!(placed(&events).scale, 1.0, "{value}: the detail's frame");
    }
    remove(&path);
}

/// Whether two tool readings read the same input and output, bit for bit.
fn same_reading(a: &ToolReading, b: &ToolReading) -> bool {
    let stats = |r: &ToolReading| (r.input.as_ref().map(bits), r.output.as_ref().map(bits));
    stats(a) == stats(b)
}

#[test]
fn a_tool_picker_measures_nothing_lowered_and_again_once_settled() {
    let show = Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "sample",
            mode: "show",
        },
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    });
    let path = scratch("drag-scale-picker");
    let mut driven = slow(&[&Sample]);
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    driven.run([show]);
    let picked = driven.picked();
    let mut last = tool_readings(&picked)
        .last()
        .copied()
        .cloned()
        .expect("a reading");
    if !timestamps(&driven) {
        remove(&path);
        return;
    }
    // Each lowered frame's sample comes with the tool's last reading, the fitted render's.
    let lowered_step = |driven: &mut Driven, value: f32, last: &ToolReading| {
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(lowering(driven), Lowering::Lowered(QUARTER), "{value}");
        let picked = driven.picked();
        let readings = tool_readings(&picked);
        assert!(
            readings.iter().all(|reading| same_reading(reading, last)),
            "{value}: {picked:?}"
        );
    };
    lowered_step(&mut driven, 0.6, &last);
    lowered_step(&mut driven, 0.7, &last);
    // A picker's own command mid-drag is no drag's step: the fitted frame, measured.
    let point = Command::PhotoMode(PhotoModeCommand::Point {
        at: [0.4, 0.4],
        done: true,
        keys: PickKeys::default(),
    });
    let events = driven.run([point]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    let picked = driven.picked();
    let measured = tool_readings(&picked)
        .last()
        .copied()
        .cloned()
        .expect("the point's");
    assert!(!same_reading(&measured, &last), "the point measured");
    last = measured;
    lowered_step(&mut driven, 0.8, &last);
    // The release measures again, at the fitted scale: the same input, a brighter output.
    let events = driven.run([brightness(0.8, true)]);
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    let picked = driven.picked();
    let settled = tool_readings(&picked)
        .last()
        .copied()
        .cloned()
        .expect("the settle's");
    assert_eq!(
        settled.input.as_ref().map(bits),
        last.input.as_ref().map(bits)
    );
    assert!(!same_reading(&settled, &last), "the settle measured");
    remove(&path);
}

/// What a lowered drag's step through a session's thread gives as `command` arrives while
/// its frame's chunks are submitted, and the bounds after it: every frame in the order of
/// its `through`, the step's lowered, the last fitted.
fn interrupted(name: &str, command: Command, bounds: (u32, u32)) {
    let gpu = gpu();
    let path = scratch(name);
    let other = scratch(&format!("{name}-other"));
    let command = match command {
        Command::Open(_) => Command::Open(other.clone()),
        command => command,
    };
    let zooms = matches!(command, Command::View(_));
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: BOUNDS.0,
        height: BOUNDS.1,
    });
    let opened = open_live(&session, &wakes, &path);
    if !opened.iter().any(|e| matches!(e, Event::Frame(_))) {
        until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
    }
    if !(gpu.device.features()).contains(wgpu::Features::TIMESTAMP_QUERY) {
        drop(session);
        remove(&path);
        return;
    }
    session.send(Command::Test(TestCommand::DragBudget(SLOW)));
    let done = session.send(brightness(0.5, true));
    until(
        &session,
        &wakes,
        |e| matches!(e, Event::Frame(f) if f.through == done),
    );
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldChunks(hold)));
    let step = session.send(brightness(0.6, false));
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the step's first chunk submitted");
    let after = session.send(command);
    permit.send(()).expect("the engine waits");
    // Another photo's frame once it is live; zoomed, the fitted frame that follows the
    // detail's, the detail first (decision 99).
    let done = |f: &Frame| f.through >= after && (!zooms || f.overview.is_some());
    let last = |e: &Event| matches!(e, Event::Frame(f) if done(f));
    let events = until(&session, &wakes, last);
    let frames: Vec<&Frame> = (events.iter())
        .filter_map(|e| match e {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .collect();
    let through: Vec<u64> = frames.iter().map(|frame| frame.through).collect();
    assert!(through.is_sorted(), "{name}: {through:?}");
    let first = frames.first().expect("the step's frame");
    assert_eq!(first.through, step, "{name}");
    let fitted_scale = |frame: &Frame, bounds| FramePlace::fitted(frame.place.extent, bounds).scale;
    let lowered = FramePlace::fitted(first.place.extent, pipeline::lowered(BOUNDS, QUARTER));
    assert_eq!(
        first.place.scale, lowered.scale,
        "{name}: the step's lowered"
    );
    let last = frames.last().expect("a frame");
    if zooms {
        assert_eq!(last.place.scale, 1.0, "{name}: the detail's");
        assert!(last.overview.is_some(), "{name}: with the fitted frame");
    } else {
        assert_eq!(last.place.scale, fitted_scale(last, bounds), "{name}");
    }
    drop(session);
    remove(&path);
    remove(&other);
}

#[test]
fn a_resize_mid_drag_renders_after_the_lowered_frame_and_fitted() {
    let resize = Command::Resize {
        width: 48,
        height: 48,
    };
    interrupted("drag-scale-resize", resize, (48, 48));
}

#[test]
fn a_view_past_fit_mid_drag_renders_after_the_lowered_frame_and_unlowered() {
    let view = Command::View(View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    });
    interrupted("drag-scale-view", view, BOUNDS);
}

#[test]
fn another_photo_mid_drag_renders_after_the_lowered_frame_and_fitted() {
    let open = Command::Open(PathBuf::new());
    interrupted("drag-scale-open", open, BOUNDS);
}

/// A slow drag's lowered step tiles where the fitted plan does, though its smaller
/// buffers alone would fit the budget, so it never runs demosaic's scratch at full
/// resolution the fitted plan gave up (decision 14): at a budget between a lowered step's
/// buffers and the fitted plan's, its first step and the kept steps after it.
#[test]
fn a_lowered_step_tiles_where_the_fitted_plan_does() {
    let path = scratch("drag-scale-tiled");
    let plan = |driven: &Driven| {
        let open = driven.engine.open.as_ref().expect("a photo open");
        let pipeline = open.viewport.pipeline.as_ref().expect("its pipeline");
        pipeline.plan().clone()
    };
    // The plans with room for both: the fitted one and a lowered step's.
    let mut roomy = slow(&[&Sample]);
    roomy.open(&path);
    roomy.run([brightness(0.5, true)]);
    if !timestamps(&roomy) {
        remove(&path);
        return;
    }
    let fitted = plan(&roomy);
    let (_, _, reserved) = taken(&roomy);
    roomy.run([brightness(0.6, false)]);
    assert_eq!(lowering(&roomy), Lowering::Lowered(QUARTER));
    let lowered = plan(&roomy);
    assert!(fitted.tiled.is_none() && lowered.tiled.is_none());
    assert!(lowered.bytes() < fitted.bytes());
    let budget = (lowered.bytes() + fitted.bytes()) / 2;
    let mut driven = Driven::within(&[&Sample], reserved + budget);
    driven.engine.seams.drag_budget = Some(SLOW);
    driven.open(&path);
    driven.run([brightness(0.5, true)]);
    assert!(plan(&driven).tiled.is_some());
    for value in [0.6, 0.7, 0.8] {
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{value}: {events:?}");
        assert_eq!(lowering(&driven), Lowering::Lowered(QUARTER), "{value}");
        assert!(plan(&driven).tiled.is_some(), "{value}");
    }
    remove(&path);
}
