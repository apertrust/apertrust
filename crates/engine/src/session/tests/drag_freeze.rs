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

//! A slow slider drag that freezes the colour equalizer's whole-image results through the
//! session (decision 176), with the budget set low so the small synthetic photo's drags
//! are slow, as a table over Fit, 50% and 100% and the Bayer and X-Trans photos, the
//! colour equalizer in the edit: a drag of Sample's brightness, Exposure's, before it
//! freezes it from its first frozen step, at the fitted scale where slow drags are not
//! lowered, never lowered zoomed, and lowered alone at Fit where they are, since freezing
//! lowers them no less there; a drag of its
//! own tool, a drag after it, a geometry drag and any drag with `engine.freeze_slow_drags`
//! off freeze nothing; the release at the last step's value and a cancel render a fresh
//! session's frame; a tool's picker measures nothing in a frozen render while the scopes
//! count it; and zoomed, the detail stays pending and borrows no frozen result, and a
//! frozen plan the detail takes past the memory budget gives way to the ordinary one.
//! Without timestamp queries no drag freezes, and the tests that need one stop there.

use apertrust_tools::processing::colour_equalizer::ColourEqualizer;
use apertrust_tools::processing::rotate_and_perspective::{
    ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
};
use apertrust_tools::processing::vignetting::Vignetting;

use super::*;
use crate::pipeline::{Chunking, Lowering, Plan};
use crate::view::{View, ViewScale};

/// Sample, whose brightness drives exposure, before the colour equalizer; the colour
/// equalizer; Vignetting, after it; and Rotate and Perspective, a geometry before it.
static TOOLS_WITH_THE_COLOUR_EQUALIZER: [&dyn ProcessingTool; 4] = [
    &Sample,
    &ColourEqualizer,
    &Vignetting,
    &RotateAndPerspective,
];

/// The colour equalizer's operation, which marks frozen passes.
const COLOREQUAL: &str = "colorequal";

/// A budget and a target below any step's cost, so every drag freezes or lowers: where
/// slow drags are lowered, to [`QUARTER`] whatever its cost, so freezing lowers it no less
/// and it is lowered alone (decisions 132 and 176).
const SLOW: [f64; 2] = [-1.0, -1.0];

/// The scale every drag lowers to within [`SLOW`].
const QUARTER: f64 = 0.25;

/// The synthetic photo's viewport (`Driven::open`).
const BOUNDS: (u32, u32) = (40, 40);

/// The photos of the table: Bayer and X-Trans.
const PHOTOS: [&str; 2] = ["synthetic.ARW", "xtrans.ARW"];

/// The zooms of the table: Fit, 50% and 100%.
const ZOOMS: [ViewScale; 3] = [
    ViewScale::Fit,
    ViewScale::Factor(0.5),
    ViewScale::Factor(1.0),
];

/// Every case of the table: each photo at each zoom, and its name.
fn cases() -> Vec<(&'static str, ViewScale, String)> {
    (PHOTOS.iter())
        .flat_map(|&photo| ZOOMS.map(|zoom| (photo, zoom, format!("{photo} at {zoom:?}"))))
        .collect()
}

fn brightness(value: f32, done: bool) -> Command {
    set("brightness", ControlValue::Number(value), done)
}

/// The colour equalizer's White point, its own tool's control.
fn white_point(value: f32, done: bool) -> Command {
    Command::SetControl {
        tool: "colour_equalizer".to_owned(),
        control: "white_point".to_owned(),
        value: ControlValue::Number(value),
        done,
    }
}

fn rotate(degrees: f32, done: bool) -> Command {
    Command::SetControl {
        tool: ROTATE_AND_PERSPECTIVE.to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(degrees),
        done,
    }
}

fn zoom(scale: ViewScale) -> Command {
    Command::View(View {
        scale,
        centre: [0.5, 0.5],
    })
}

/// An engine whose every drag is slow, its live renders in one submission, so each pass
/// is one entry of a frame's timings; slow drags lowered where `lowers`, and frozen where
/// `freezes`.
fn slow(lowers: bool, freezes: bool) -> Driven {
    let view = ViewOptions {
        lower_slow_drags: lowers,
        freeze_slow_drags: freezes,
        ..ViewOptions::default()
    };
    let mut driven = Driven::with(&TOOLS_WITH_THE_COLOUR_EQUALIZER, view);
    driven.engine.seams.drag_budget = Some(SLOW);
    driven.engine.seams.chunking = Some(Chunking::Whole);
    driven
}

/// Opens `path` with the colour equalizer on and its White point moved, at `zoom_to`, its
/// brightness set to `value`, its frames rendered, the fitted one beside a detail too: the
/// events of the brightness's change and of the idle turn after it, which past Fit brings
/// the exact frame after the interim (decision 99).
fn opened_at(driven: &mut Driven, path: &Path, zoom_to: ViewScale, value: f32) -> Vec<Event> {
    driven.open(path);
    let events = driven.run([
        Command::Enable {
            tool: "colour_equalizer".to_owned(),
            on: true,
        },
        white_point(1.5, true),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    if zoom_to != ViewScale::Fit {
        driven.run([zoom(zoom_to)]);
    }
    let mut events = driven.run([brightness(value, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    events.extend(driven.idle_turn());
    events
}

/// [`opened_at`] with the brightness at 0.5, where a drag starts.
fn opened(driven: &mut Driven, path: &Path, zoom_to: ViewScale) {
    opened_at(driven, path, zoom_to, 0.5);
}

/// Whether the device times passes, without which no drag freezes.
fn timestamps(driven: &Driven) -> bool {
    (driven.gpu.device.features()).contains(wgpu::Features::TIMESTAMP_QUERY)
}

/// The open photo's lowering, a trial as the choice it tries: the seam keeps every test
/// drag's choice whatever the GPU's times.
fn lowering(driven: &Driven) -> Lowering {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport.lowering.choice()
}

/// The fitted pipeline's plan.
fn fitted_plan(driven: &Driven) -> &Plan {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport
        .pipeline
        .as_ref()
        .expect("its pipeline")
        .plan()
}

/// The operations the fitted pipeline's plan freezes: its frozen layout's.
fn freezing(driven: &Driven) -> Vec<&'static str> {
    pipeline::frozen_operations(fitted_plan(driven))
}

/// The first frame in `events`, the step's.
fn first_frame(events: &[Event]) -> &Frame {
    (events.iter())
        .find_map(|event| match event {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a frame in {events:?}"))
}

/// The labels a render gives the colour equalizer's passes in `plan`, those it marks
/// frozen left out where `frozen`.
fn colour_equalizer_passes(plan: &Plan, frozen: bool) -> Vec<&'static str> {
    let op = (plan.operations.iter())
        .find(|op| op.id == COLOREQUAL)
        .expect("the colour equalizer planned");
    (op.passes.iter())
        .filter(|pass| !(frozen && pass.frozen_in_drag))
        .map(|pass| match pass.entry_point {
            "main" => op.id,
            entry_point => entry_point,
        })
        .collect()
}

/// Whether `frame` ran each of the colour equalizer's passes of `plan`, or where `frozen`
/// only those it does not mark frozen, in order.
fn ran(frame: &Frame, plan: &Plan, frozen: bool) -> bool {
    let names: Vec<&str> = frame.timings.passes.iter().map(|(name, _)| *name).collect();
    let runs = |passes: &[&str]| names.windows(passes.len()).any(|w| w == passes);
    let (all, rerun) = (
        colour_equalizer_passes(plan, false),
        colour_equalizer_passes(plan, true),
    );
    match frozen {
        true => runs(&rerun) && !runs(&all),
        false => runs(&all),
    }
}

/// The scale of a frame of the whole photo in `events` fitted in `bounds`.
fn fitted_in(events: &[Event], bounds: (u32, u32)) -> f64 {
    FramePlace::fitted(first_frame(events).place.extent, bounds).scale
}

/// The bytes of the frame a fresh session renders of `photo` at `zoom_to`, the colour
/// equalizer on, its brightness at `value`: the detail's past Fit; in a folder of the
/// test `name`'s own.
fn fresh(name: &str, photo: &str, zoom_to: ViewScale, value: f32) -> Vec<u8> {
    let path = scratch(&format!("{name}-fresh")).with_file_name(photo);
    let mut driven = Driven::new(&TOOLS_WITH_THE_COLOUR_EQUALIZER);
    let events = opened_at(&mut driven, &path, zoom_to, value);
    let bytes = pixels(&driven.gpu, last_frame(&events));
    remove(&path);
    bytes
}

#[test]
fn an_exposure_drag_before_the_colour_equalizer_freezes_it_from_its_first_frozen_step() {
    // At the fitted scale: at Fit with slow drags not lowered, and zoomed, where nothing
    // is lowered. The first frozen step runs every pass; each later step skips the frozen
    // ones.
    for (photo, zoom_to, case) in cases() {
        let path = scratch("drag-freeze-exposure").with_file_name(photo);
        let at_fit = zoom_to == ViewScale::Fit;
        let mut driven = slow(!at_fit, true);
        opened(&mut driven, &path, zoom_to);
        if !timestamps(&driven) {
            remove(&path);
            return;
        }
        for (step, value) in [0.6, 0.7, 0.8].into_iter().enumerate() {
            let events = driven.run([brightness(value, false)]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert_eq!(lowering(&driven), Lowering::Frozen(None), "{case}, {value}");
            assert_eq!(freezing(&driven), [COLOREQUAL], "{case}, {value}");
            let frame = first_frame(&events);
            let first = step == 0;
            let plan = fitted_plan(&driven);
            assert!(
                ran(frame, plan, !first),
                "{case}, {value}: {:?}",
                frame.timings
            );
            assert_eq!(
                frame.place.scale,
                fitted_in(&events, BOUNDS),
                "{case}, {value}"
            );
            // Zoomed, the fitted frame alone, the detail pending.
            assert_eq!(frame.detail_pending, !at_fit, "{case}, {value}");
        }
        remove(&path);
    }
}

#[test]
fn a_drag_of_the_colour_equalizer_s_own_tool_or_after_it_does_not_freeze() {
    // Its own tool's drag changes its bytes, so it would rerun every pass; one after it
    // keeps its whole-image results by decision 15's key. Neither freezes: at Fit each is
    // lowered as decision 132 lowers it.
    type Drag = fn(f32, bool) -> Command;
    let vignetting: Drag = |value, done| Command::SetControl {
        tool: "vignetting".to_owned(),
        control: "size".to_owned(),
        value: ControlValue::Number(value),
        done,
    };
    let drags: [(&str, Drag, [f32; 3]); 2] = [
        ("its own tool", white_point, [1.6, 1.7, 1.8]),
        ("a drag after it", vignetting, [60.0, 70.0, 80.0]),
    ];
    for (photo, zoom_to, case) in cases() {
        for (what, drag, values) in drags {
            let case = format!("{case}, {what}");
            let path = scratch("drag-freeze-own").with_file_name(photo);
            let mut driven = slow(true, true);
            opened(&mut driven, &path, zoom_to);
            if !timestamps(&driven) {
                remove(&path);
                return;
            }
            for value in values {
                let events = driven.run([drag(value, false)]);
                assert!(failures(&events).is_empty(), "{case}: {events:?}");
                assert!(!lowering(&driven).frozen(), "{case}, {value}");
                assert!(freezing(&driven).is_empty(), "{case}, {value}");
            }
            remove(&path);
        }
    }
}

#[test]
fn neither_a_geometry_drag_nor_any_drag_with_the_setting_off_freezes() {
    for (photo, zoom_to, case) in cases() {
        // A rotation, which moves the pixels the colour equalizer reads.
        let path = scratch("drag-freeze-geometry").with_file_name(photo);
        let mut driven = slow(true, true);
        opened(&mut driven, &path, zoom_to);
        if !timestamps(&driven) {
            remove(&path);
            return;
        }
        driven.run([rotate(1.0, true)]);
        for degrees in [1.5, 2.0, 2.5] {
            let events = driven.run([rotate(degrees, false)]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert!(!lowering(&driven).frozen(), "{case}, {degrees}°");
            assert!(freezing(&driven).is_empty(), "{case}, {degrees}°");
        }
        remove(&path);
        // An Exposure drag in a session with `engine.freeze_slow_drags` off.
        let path = scratch("drag-freeze-off").with_file_name(photo);
        let mut driven = slow(true, false);
        opened(&mut driven, &path, zoom_to);
        for value in [0.6, 0.7, 0.8] {
            let events = driven.run([brightness(value, false)]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert!(!lowering(&driven).frozen(), "{case}, {value}");
            assert!(freezing(&driven).is_empty(), "{case}, {value}");
            let frame = first_frame(&events);
            assert!(ran(frame, fitted_plan(&driven), false), "{case}, {value}");
        }
        remove(&path);
    }
}

#[test]
fn a_drag_freezing_would_lower_no_less_is_lowered_alone() {
    // At Fit, where slow drags are lowered: within `SLOW` the frozen cost lowers to 1/4
    // as the exact one does, so the drag is lowered to 1/4 in the ordinary layout, every
    // step running every pass, and nothing freezes (decision 176, The choice). That a
    // freeze lowering the drag less is chosen is held by the choice's table
    // (`pipeline/tests/drag_freeze.rs`).
    for photo in PHOTOS {
        let path = scratch("drag-freeze-lowered").with_file_name(photo);
        let mut driven = slow(true, true);
        opened(&mut driven, &path, ViewScale::Fit);
        if !timestamps(&driven) {
            remove(&path);
            return;
        }
        for value in [0.6, 0.7, 0.8] {
            let events = driven.run([brightness(value, false)]);
            assert!(failures(&events).is_empty(), "{photo}: {events:?}");
            assert_eq!(
                lowering(&driven),
                Lowering::Lowered(QUARTER),
                "{photo}, {value}"
            );
            assert!(freezing(&driven).is_empty(), "{photo}, {value}");
            let frame = first_frame(&events);
            let lowered = fitted_in(&events, pipeline::lowered(BOUNDS, QUARTER));
            assert_eq!(frame.place.scale, lowered, "{photo}, {value}");
            let plan = fitted_plan(&driven);
            assert!(
                ran(frame, plan, false),
                "{photo}, {value}: {:?}",
                frame.timings
            );
        }
        remove(&path);
    }
}

#[test]
fn the_release_and_a_cancel_of_a_frozen_drag_render_a_fresh_session_s_frame() {
    // The release at the last step's value, which changes nothing of the edit, and the
    // cancel, which puts back the brightness before the drag: each the ordinary layout's
    // exact frame, bit for bit a fresh session's, the detail's past Fit, rendered as the
    // drag left it pending, after its interim at the next idle turn (decision 99). Without
    // the GPU's timestamps no drag freezes, and a release that leaves nothing to render
    // brings no frame: the last step's is then that frame.
    let ends: [(&str, Command, f32); 2] = [
        (
            "the release at the last step's value",
            brightness(0.8, true),
            0.8,
        ),
        ("a cancel", cancel(), 0.5),
    ];
    for (photo, zoom_to, case) in cases() {
        for (end, command, value) in ends.clone() {
            let case = format!("{case}, {end}");
            let path = scratch("drag-freeze-end").with_file_name(photo);
            let mut driven = slow(false, true);
            opened(&mut driven, &path, zoom_to);
            let mut stepped = Vec::new();
            for value in [0.6, 0.7, 0.8] {
                stepped = driven.run([brightness(value, false)]);
                assert!(failures(&stepped).is_empty(), "{case}: {stepped:?}");
            }
            let frozen = timestamps(&driven);
            assert_eq!(lowering(&driven).frozen(), frozen, "{case}");
            assert_eq!(driven.engine.holds(), frozen, "{case}");
            let release = matches!(command, Command::SetControl { .. });
            let mut events = driven.run([command]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            events.extend(driven.idle_turn());
            assert_eq!(lowering(&driven), Lowering::Undecided, "{case}");
            assert!(!driven.engine.holds(), "{case}");
            assert!(freezing(&driven).is_empty(), "{case}");
            let shown = if !frozen && release && !framed(&events) {
                last_frame(&stepped)
            } else {
                assert!(framed(&events), "{case}: {events:?}");
                last_frame(&events)
            };
            let settled = pixels(&driven.gpu, shown);
            assert!(!shown.detail_pending, "{case}");
            assert!(
                settled == fresh("drag-freeze-release", photo, zoom_to, value),
                "{case}"
            );
            remove(&path);
        }
    }
}

/// What a drag's three steps and its release gave.
struct Stepped {
    /// The fitted plans each step made.
    made: Vec<usize>,
    /// Each step's frame, its pixels read back.
    frames: Vec<Vec<u8>>,
    /// The release's frame.
    settled: Vec<u8>,
}

/// A frozen drag of `photo` at `zoom_to`, in a session that plans the fitted viewport at
/// every step where `plans_fitted`; `None` without the GPU's timestamps, where no drag
/// freezes.
fn frozen_drag(photo: &str, zoom_to: ViewScale, plans_fitted: bool) -> Option<Stepped> {
    let path = scratch(&format!("drag-freeze-kept-{plans_fitted}")).with_file_name(photo);
    let mut driven = slow(false, true);
    driven.engine.seams.plans_fitted = plans_fitted;
    opened(&mut driven, &path, zoom_to);
    if !timestamps(&driven) {
        remove(&path);
        return None;
    }
    let (mut made, mut frames) = (Vec::new(), Vec::new());
    for value in [0.6, 0.7, 0.8] {
        let before = driven.engine.seams.fitted_plans;
        let events = driven.run([brightness(value, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(lowering(&driven), Lowering::Frozen(None), "{value}");
        made.push(driven.engine.seams.fitted_plans - before);
        frames.push(pixels(&driven.gpu, first_frame(&events)));
    }
    let mut events = driven.run([brightness(0.8, true)]);
    events.extend(driven.idle_turn());
    assert!(failures(&events).is_empty(), "{events:?}");
    let settled = last_frame(&events);
    assert!(!settled.detail_pending);
    let settled = pixels(&driven.gpu, settled);
    remove(&path);
    Some(Stepped {
        made,
        frames,
        settled,
    })
}

#[test]
fn a_frozen_step_keeps_to_its_own_plan_and_renders_what_planning_the_fitted_one_renders() {
    // At the fitted scale, at Fit and zoomed: the first step chooses from the fitted plan,
    // and each later one plans the frozen layout alone, where a session that plans the
    // fitted viewport at every step renders every frame the same, bit for bit. The release
    // renders a fresh session's frame.
    for (photo, zoom_to, case) in cases() {
        let Some(kept) = frozen_drag(photo, zoom_to, false) else {
            return;
        };
        assert_eq!(kept.made, [1, 0, 0], "{case}");
        let planned = frozen_drag(photo, zoom_to, true).expect("the GPU's timestamps");
        assert_eq!(planned.made, [1, 1, 1], "{case}");
        assert!(kept.frames == planned.frames, "{case}");
        assert!(kept.settled == planned.settled, "{case}");
        let fresh = fresh("drag-freeze-kept", photo, zoom_to, 0.8);
        assert!(kept.settled == fresh, "{case}");
    }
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

/// Whether two tool readings read the same input and output, bit for bit.
fn same_reading(a: &ToolReading, b: &ToolReading) -> bool {
    let stats = |r: &ToolReading| (r.input.as_ref().map(bits), r.output.as_ref().map(bits));
    stats(a) == stats(b)
}

#[test]
fn a_tool_s_picker_measures_nothing_in_a_frozen_render_and_the_scopes_count_it() {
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
    for photo in PHOTOS {
        let path = scratch("drag-freeze-picker").with_file_name(photo);
        let mut driven = slow(false, true);
        opened(&mut driven, &path, ViewScale::Fit);
        driven.run([show.clone()]);
        let picked = driven.picked();
        let last = (tool_readings(&picked).last().copied().cloned()).expect("a reading");
        if !timestamps(&driven) {
            remove(&path);
            return;
        }
        driven.run([Command::Scopes(Some(Graphs::default()))]);
        driven.readings();
        for value in [0.6, 0.7, 0.8] {
            let events = driven.run([brightness(value, false)]);
            assert!(failures(&events).is_empty(), "{photo}: {events:?}");
            assert!(lowering(&driven).frozen(), "{photo}, {value}");
            // Each frozen frame's sample comes with the tool's last exact reading.
            let picked = driven.picked();
            let readings = tool_readings(&picked);
            assert!(
                readings.iter().all(|reading| same_reading(reading, &last)),
                "{photo}, {value}: {picked:?}"
            );
            // The scopes count the frozen frame, as every frame.
            let frame = first_frame(&events);
            let readings = driven.readings();
            let counted = readings.iter().find(|r| r.through == frame.through);
            let counted = counted.unwrap_or_else(|| panic!("{photo}, {value}: {readings:?}"));
            assert_eq!((counted.width, counted.height), (frame.width, frame.height));
        }
        // The release measures again: the same input, a brighter output.
        driven.run([brightness(0.8, true)]);
        let picked = driven.picked();
        let settled = (tool_readings(&picked).last().copied().cloned()).expect("the settle's");
        assert!(
            !same_reading(&settled, &last),
            "{photo}: the settle measured"
        );
        remove(&path);
    }
}

#[test]
fn zoomed_the_detail_stays_pending_and_borrows_no_frozen_result() {
    // At 50% and 100% each frozen step renders the fitted frame alone, the detail kept
    // pending, and no operation that freezes lends the detail its result; the release
    // renders the interim, then the detail of a session that never dragged. The colour equalizer lends the
    // detail nothing here; that an operation which does never freezes zoomed is held
    // through the planner (`pipeline/tests/drag_freeze.rs`).
    for (photo, zoom_to, case) in cases() {
        if zoom_to == ViewScale::Fit {
            continue;
        }
        let path = scratch("drag-freeze-zoomed").with_file_name(photo);
        let mut driven = slow(true, true);
        opened(&mut driven, &path, zoom_to);
        if !timestamps(&driven) {
            remove(&path);
            return;
        }
        for value in [0.6, 0.7, 0.8] {
            let events = driven.run([brightness(value, false)]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert!(lowering(&driven).frozen(), "{case}, {value}");
            let frames = events.iter().filter(|e| matches!(e, Event::Frame(_)));
            assert_eq!(frames.count(), 1, "{case}, {value}: the fitted frame alone");
            assert!(first_frame(&events).detail_pending, "{case}, {value}");
            let open = driven.engine.open.as_ref().expect("a photo open");
            let detail = open.viewport.detail.as_ref().expect("the detail kept");
            assert_eq!(detail.pending, Some(DetailPending::Drag), "{case}, {value}");
            let plan = fitted_plan(&driven);
            let lent = (plan.operations.iter())
                .filter(|op| op.frozen.is_some())
                .filter_map(|op| plan.lends(op));
            assert_eq!(lent.count(), 0, "{case}, {value}");
        }
        // The release: the interim, then at the idle turn the exact frame (decision 99).
        let events = driven.run([brightness(0.8, true)]);
        assert!(failures(&events).is_empty(), "{case}: {events:?}");
        assert!(first_frame(&events).detail_pending, "{case}: the interim");
        let exact = driven.idle_turn();
        let frame = first_frame(&exact);
        assert!(!frame.detail_pending, "{case}");
        let settled = pixels(&driven.gpu, frame);
        assert!(
            settled == fresh("drag-freeze-zoomed", photo, zoom_to, 0.8),
            "{case}"
        );
        remove(&path);
    }
}

#[test]
fn zoomed_a_frozen_plan_the_detail_takes_past_the_budget_gives_way_to_the_ordinary_one() {
    // At 50% and 100%, a budget with room for the frozen plan alone, not beside the
    // detail: the step renders the plan of the ordinary layout and the gesture no longer
    // freezes, so the frozen layout's scratch never takes the memory the detail needs.
    for (photo, zoom_to, case) in cases() {
        if zoom_to == ViewScale::Fit {
            continue;
        }
        let path = scratch("drag-freeze-beside").with_file_name(photo);
        // A frozen step with room to spare, for the frozen plan's bytes and the detail's.
        let mut measured = slow(true, true);
        opened(&mut measured, &path, zoom_to);
        if !timestamps(&measured) {
            remove(&path);
            return;
        }
        let events = measured.run([brightness(0.6, false)]);
        assert!(failures(&events).is_empty(), "{case}: {events:?}");
        assert!(lowering(&measured).frozen(), "{case}");
        let frozen = fitted_plan(&measured).bytes();
        let open = measured.engine.open.as_ref().expect("a photo open");
        let detail = open.viewport.detail.as_ref().expect("the detail kept");
        let own = pipeline::detail_bytes(detail.pipeline.plan());

        let mut driven = slow(true, true);
        opened(&mut driven, &path, zoom_to);
        driven.engine.limits.budget = frozen + own / 2;
        for value in [0.6, 0.7] {
            let events = driven.run([brightness(value, false)]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert_eq!(lowering(&driven), Lowering::Fitted, "{case}, {value}");
            assert!(freezing(&driven).is_empty(), "{case}, {value}");
        }
        remove(&path);
    }
}
