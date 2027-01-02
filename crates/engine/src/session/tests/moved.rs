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

//! A geometry drag's placement of the last frame through the session (decision 181;
//! `docs/engine.md`, Drags): a rotation's, a lens shift's and a crop margin's step places
//! the frame sent last where the step's geometries put each of its points; a step that
//! changes anything but a projective geometry places nothing, nor does any step with the
//! setting off; a step read between a frame's chunks is placed before that frame goes out,
//! and the frame carries its placement at the newest step; a drag whose frames move is
//! never lowered; and the release's frame is a fresh render's, bit for bit.

use apertrust_tools::processing::crop::{CROP, Crop};
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::rotate_and_perspective::{
    ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
};

use super::*;
use crate::picker::Geometries;
use crate::pipeline::Lowering;
use crate::session::moved::{homography, project, rectangle};
use crate::view::Moved;

static MOVING: &[&dyn ProcessingTool] = &[&RotateAndPerspective, &Crop, &Exposure];

/// An engine of the moving tools with the setting on, off by default until the Viewer draws
/// placements.
fn moving() -> Driven {
    let view = ViewOptions {
        move_geometry_drags: true,
        ..ViewOptions::default()
    };
    Driven::with(MOVING, view)
}

fn change(tool: &str, control: &str, value: f32, done: bool) -> Command {
    Command::SetControl {
        tool: tool.to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done,
    }
}

fn rotate(degrees: f32, done: bool) -> Command {
    change(ROTATE_AND_PERSPECTIVE, "rotation", degrees, done)
}

/// The placements among `events`.
fn placements(events: &[Event]) -> Vec<&Moved> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Moved(moved) => Some(moved),
            _ => None,
        })
        .collect()
}

/// The one placement among `events`, of the case `name`.
fn only_placement(name: &str, events: &[Event]) -> Moved {
    match placements(events)[..] {
        [moved] => moved.clone(),
        ref other => panic!("{name}: one placement, not {other:?}"),
    }
}

/// The maps of the open photo's live frame, as a picker's point takes them.
fn geometries(driven: &Driven) -> Geometries {
    let engine = &driven.engine;
    let open = engine.open.as_ref().expect("a photo open");
    let live = open.live_image();
    let bound = edit::instances_over(
        &open.shown(),
        engine.operations,
        &engine.tools,
        &live,
        &open.base,
    );
    Geometries::of(&bound.instances, &live).expect("its geometries")
}

/// A step of a drag: the frame it places, the step's own frame, the maps before and after
/// it, and the placement it sent.
struct Stepped {
    frame: Frame,
    own: Frame,
    before: Geometries,
    after: Geometries,
    moved: Moved,
}

/// The step `step` of a drag begun at `from`, after a frame of `from` settled.
fn stepped(name: &str, from: Command, step: Command) -> Stepped {
    let path = scratch(name);
    let mut driven = moving();
    driven.open(&path);
    let events = driven.run([from]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = last_frame(&events).clone();
    let before = geometries(&driven);
    driven.saved.events();
    let events = driven.run([step]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let own = last_frame(&events).clone();
    let after = geometries(&driven);
    let moved = only_placement(name, &driven.saved.events());
    remove(&path);
    Stepped {
        frame,
        own,
        before,
        after,
        moved,
    }
}

#[test]
fn a_rotation_a_lens_shift_and_a_crop_margin_step_place_the_frame_where_their_geometries_put_it() {
    let steps = [
        ("rotation", rotate(1.0, true), rotate(3.0, false)),
        (
            "lens shift",
            rotate(0.5, true),
            change(ROTATE_AND_PERSPECTIVE, "lens_shift_vertical", 0.15, false),
        ),
        (
            "crop margin",
            change(CROP, "left", 5.0, true),
            change(CROP, "left", 15.0, false),
        ),
    ];
    for (name, from, step) in steps {
        let Stepped {
            frame,
            own,
            before,
            after,
            moved,
        } = stepped(&format!("moved-{name}"), from, step);
        assert_eq!(moved.frame, frame.through, "{name}");
        assert_eq!(moved.through, frame.through + 1, "{name}");
        assert_eq!(moved.overview, None, "{name}: at Fit");
        // The frame's photo at full resolution, where its four corners are.
        let old = frame.place.extent.map(f64::from);
        let into = homography(rectangle([0.0, 0.0], old), moved.corners).expect("a map");
        // The step's output is the step's own frame's.
        assert_eq!(moved.extent, own.place.extent, "{name}: the step's output");
        let new = own.place.extent.map(f64::from);
        assert_ne!(
            moved.corners,
            rectangle([0.0, 0.0], old),
            "{name}: the frame moves"
        );
        // Each point of the frame where the step's maps put the same point of the original
        // image: inside it, so neither edit's maps clamp it.
        let mut pairs = Vec::new();
        for i in 1..8 {
            for j in 1..8 {
                let at = [f64::from(i) / 8.0, f64::from(j) / 8.0];
                let source = before.back(at.map(|v| v as f32));
                let expected = after.forward(source);
                if expected.iter().any(|v| !(0.05..0.95).contains(v)) {
                    continue;
                }
                let point = [at[0] * old[0], at[1] * old[1]];
                let wanted = [0, 1].map(|a| f64::from(expected[a]) * new[a]);
                let placed = project(&into, point).expect("placed");
                for a in 0..2 {
                    assert!(
                        (placed[a] - wanted[a]).abs() < 0.05,
                        "{name}: {at:?} at {placed:?}, not {wanted:?} on axis {a}"
                    );
                }
                pairs.push((point, wanted));
            }
        }
        assert!(pairs.len() > 20, "{name}: {} points checked", pairs.len());
        // Each corner where the step's maps put it, though crop's `forward` gives no place
        // outside its window: the map the step's maps give the four points checked furthest
        // out, taken to the frame's corners, judged by no solve of the placement's own.
        let furthest = |score: &dyn Fn([f64; 2]) -> f64| {
            (pairs.iter().copied())
                .max_by(|a, b| score(a.0).total_cmp(&score(b.0)))
                .expect("points checked")
        };
        let quad = [
            furthest(&|[x, y]| -x - y),
            furthest(&|[x, y]| x - y),
            furthest(&|[x, y]| x + y),
            furthest(&|[x, y]| y - x),
        ];
        let steps = homography(quad.map(|(from, _)| from), quad.map(|(_, to)| to)).expect("a map");
        for (corner, [x, y]) in moved.corners.iter().zip(rectangle([0.0, 0.0], old)) {
            let [u, v, w] = steps.map(|row| row[0] * x + row[1] * y + row[2]);
            let wanted = [u / w, v / w];
            for a in 0..2 {
                assert!(
                    (corner[a] - wanted[a]).abs() < 0.05,
                    "{name}: the corner {:?} at {corner:?}, not {wanted:?} on axis {a}",
                    [x, y]
                );
            }
        }
    }
}

#[test]
fn a_step_that_changes_more_than_a_projective_geometry_places_nothing_nor_any_with_the_setting_off()
{
    // Each with the setting as given, none left off by default.
    let cases = [
        (
            "exposure",
            change("exposure", "exposure", 0.5, true),
            vec![change("exposure", "exposure", 1.0, false)],
            Some(true),
        ),
        (
            "two tools",
            rotate(1.0, true),
            vec![
                rotate(2.0, false),
                change("exposure", "exposure", 1.0, true),
            ],
            Some(true),
        ),
        (
            "setting off",
            rotate(1.0, true),
            vec![rotate(2.0, false)],
            Some(false),
        ),
        (
            "off by default",
            rotate(1.0, true),
            vec![rotate(2.0, false)],
            None,
        ),
    ];
    for (name, from, batch, on) in cases {
        let path = scratch(&format!("moved-none-{name}"));
        let mut driven = Driven::new(MOVING);
        driven.open(&path);
        driven.run(on.map(Command::MoveGeometryDrags).into_iter().chain([from]));
        driven.saved.events();
        let events = driven.run(batch);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert!(framed(&events), "{name}: it renders");
        let sent = driven.saved.events();
        assert!(placements(&sent).is_empty(), "{name}: {sent:?}");
        remove(&path);
    }
    // A drag placed with the setting on; then, the setting turned off after that drag, with
    // its frames kept, the next drag's step places nothing.
    let path = scratch("moved-none-on");
    let mut driven = Driven::new(MOVING);
    driven.open(&path);
    driven.run([Command::MoveGeometryDrags(true), rotate(1.0, true)]);
    driven.saved.events();
    driven.run([rotate(2.0, false)]);
    only_placement("on", &driven.saved.events());
    driven.run([rotate(2.5, true)]);
    driven.run([Command::MoveGeometryDrags(false)]);
    driven.saved.events();
    let events = driven.run([rotate(3.0, false)]);
    assert!(framed(&events), "turned off: it renders");
    let sent = driven.saved.events();
    assert!(placements(&sent).is_empty(), "turned off: {sent:?}");
    remove(&path);
}

/// A rotation drag through a session whose frame of its first step is held at its first
/// chunk while its second step arrives: the events up to the second step's frame, the
/// number of the frame before the drag, and the steps' numbers.
fn held_drag(name: &str) -> (Vec<Event>, u64, u64, u64) {
    let gpu = gpu();
    let path = scratch(name);
    let (session, wakes) = start_with(&gpu, MOVING, synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    session.send(Command::MoveGeometryDrags(true));
    let opened = open_live(&session, &wakes, &path);
    if !opened.iter().any(|e| matches!(e, Event::Frame(_))) {
        until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
    }
    let clicked = session.send(rotate(1.0, true));
    let settled = |e: &Event| matches!(e, Event::Frame(frame) if frame.through == clicked);
    let before = last_frame(&until(&session, &wakes, settled)).through;
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldChunks(hold)));
    let first = session.send(rotate(2.0, false));
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the frame's first chunk submitted");
    let second = session.send(rotate(3.0, false));
    permit.send(()).expect("the engine waits");
    let last = |e: &Event| matches!(e, Event::Frame(frame) if frame.through == second);
    let events = until(&session, &wakes, last);
    drop(session);
    remove(&path);
    (events, before, first, second)
}

#[test]
fn a_step_read_between_a_frame_s_chunks_is_placed_before_that_frame_goes_out() {
    let (events, before, first, second) = held_drag("moved-between");
    // The first step placed as its turn starts, the second as it is read between the
    // chunks of the first's frame, both of the frame before the drag, and before the
    // first step's frame.
    let order: Vec<(&str, u64)> = (events.iter())
        .filter_map(|event| match event {
            Event::Moved(moved) => Some(("moved", moved.through)),
            Event::Frame(frame) => Some(("frame", frame.through)),
            _ => None,
        })
        .collect();
    let at = |wanted: (&str, u64)| order.iter().position(|seen| *seen == wanted);
    let (placed, read, framed) = (
        at(("moved", first)),
        at(("moved", second)),
        at(("frame", first)),
    );
    assert!(
        placed.is_some() && read.is_some() && framed.is_some(),
        "{order:?}"
    );
    assert!(placed < read && read < framed, "{order:?}");
    let named: Vec<u64> = (placements(&events).iter().take(2))
        .map(|moved| moved.frame)
        .collect();
    assert!(
        named.len() == 2 && named.iter().all(|frame| *frame < first),
        "both of a frame before the drag: {named:?}"
    );
    assert_eq!(
        named,
        [before, before],
        "both of the frame the drag began from"
    );
}

#[test]
fn a_frame_published_with_a_newer_step_read_carries_that_step_s_placement() {
    let (events, _, first, second) = held_drag("moved-carried");
    let frame = (events.iter())
        .find_map(|event| match event {
            Event::Frame(frame) if frame.through == first => Some(frame),
            _ => None,
        })
        .expect("the first step's frame");
    let moved = frame.moved.as_ref().expect("placed at the newer step");
    assert_eq!((moved.frame, moved.through), (first, second));
    // The second step's frame is of the newest step: no placement of its own.
    assert_eq!(last_frame(&events).moved, None);
}

#[test]
fn a_geometry_drag_whose_frames_move_is_never_lowered() {
    let path = scratch("moved-unlowered");
    let mut driven = moving();
    driven.engine.seams.drag_budget = Some([-1.0, -1.0]);
    driven.open(&path);
    driven.run([rotate(1.0, true)]);
    let timestamps = (driven.gpu.device.features()).contains(wgpu::Features::TIMESTAMP_QUERY);
    for degrees in [1.5, 2.0, 2.5, 3.0] {
        let events = driven.run([rotate(degrees, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let open = driven.engine.open.as_ref().expect("a photo open");
        let choice = open.viewport.lowering.choice();
        assert!(
            !matches!(choice, Lowering::Lowered(_)),
            "{degrees}°: {choice:?}"
        );
    }
    assert_eq!(placements(&driven.saved.events()).len(), 4);
    // With the setting off the same drag lowers, where the GPU times its passes.
    driven.run([Command::MoveGeometryDrags(false), rotate(1.0, true)]);
    let mut lowered = false;
    for degrees in [1.5, 2.0, 2.5, 3.0] {
        driven.run([rotate(degrees, false)]);
        let open = driven.engine.open.as_ref().expect("a photo open");
        lowered |= matches!(open.viewport.lowering.choice(), Lowering::Lowered(_));
    }
    assert_eq!(lowered, timestamps);
    remove(&path);
}

#[test]
fn the_release_s_frame_is_bit_identical_to_a_fresh_render() {
    let path = scratch("moved-release");
    let mut driven = moving();
    driven.open(&path);
    driven.run([rotate(1.0, true)]);
    for degrees in [1.5, 2.0, 2.5] {
        driven.run([rotate(degrees, false)]);
    }
    let events = driven.run([rotate(3.0, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let released = pixels(&driven.gpu, last_frame(&events));
    assert_eq!(last_frame(&events).moved, None);
    assert!(!placements(&driven.saved.events()).is_empty());
    remove(&path);

    let path = scratch("moved-release-fresh");
    let mut fresh = Driven::new(MOVING);
    fresh.open(&path);
    let events = fresh.run([rotate(3.0, true)]);
    let rendered = pixels(&fresh.gpu, last_frame(&events));
    remove(&path);
    assert!(released == rendered, "the release's frame differs");
}

#[test]
fn a_step_with_freehand_rotation_on_carries_the_marks_the_photo_mode_tells_of_it() {
    let path = scratch("moved-marks");
    let mut driven = moving();
    driven.open(&path);
    driven.run([rotate(1.0, true)]);
    let freehand = Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: ROTATE_AND_PERSPECTIVE,
            mode: "freehand_rotation",
        },
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    });
    let events = driven.run([freehand]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.saved.events();
    let events = driven.run([rotate(3.0, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let told = (events.iter().rev())
        .find_map(|event| match event {
            Event::PhotoMode { on: Some(on), .. } => Some(on.marks.clone()),
            _ => None,
        })
        .expect("the photo mode's marks of the step");
    let moved = only_placement("marks", &driven.saved.events());
    assert!(!told.is_empty());
    assert_eq!(moved.marks, told);
    remove(&path);
}
