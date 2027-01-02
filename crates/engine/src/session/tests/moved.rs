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
//! the frame sent last where the step's geometries put each of its points, a drag's first
//! step from the default value and a step back to it among them; a step that
//! changes anything but a projective geometry places nothing, nor does any step with the
//! setting off; a step read between a frame's chunks is placed before that frame goes out,
//! a slider's and Freehand rotation's alike, and the frame carries its placement at the
//! newest step; a drag whose frames move is never lowered; and the release's frame is a
//! fresh render's, bit for bit.

use apertrust_tools::processing::crop::{CROP, Crop};
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::orientation::Orientation;
use apertrust_tools::processing::rotate_and_perspective::{
    FREEHAND_ROTATION, ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
};

use super::*;
use crate::picker::Geometries;
use crate::pipeline::Lowering;
use crate::session::moved::{homography, project, rectangle};
use crate::view::{Moved, View, ViewScale};

static MOVING: &[&dyn ProcessingTool] = &[&RotateAndPerspective, &Crop, &Exposure, &Orientation];

/// An engine of the moving tools with the setting on.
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

fn freehand_rotation_on() -> Command {
    Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: ROTATE_AND_PERSPECTIVE,
            mode: FREEHAND_ROTATION,
        },
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

/// A step of a Freehand rotation drag pressed right of the photo's centre, to `to`: it
/// turns the photo about its centre.
fn sweep(to: [f32; 2], done: bool) -> Command {
    Command::PhotoMode(PhotoModeCommand::Gesture {
        gesture: PhotoGesture::Drag {
            from: [0.9, 0.5],
            to,
            secondary: false,
            keys: photo_modes::Keys::default(),
            border: [0.0; 2],
        },
        done,
    })
}

/// The steps of a Freehand rotation drag: its first, a later one, and its release.
fn sweeps() -> [Command; 3] {
    [
        sweep([0.9, 0.55], false),
        sweep([0.88, 0.6], false),
        sweep([0.86, 0.66], true),
    ]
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
    /// The developed image at full resolution, the input of the first geometry.
    developed: [u32; 2],
}

/// The step `step` of a drag begun at `from`, after a frame of `from` settled.
fn stepped(name: &str, from: impl IntoIterator<Item = Command>, step: Command) -> Stepped {
    let path = scratch(name);
    let mut driven = moving();
    driven.open(&path);
    let events = driven.run(from);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = last_frame(&events).clone();
    let before = geometries(&driven);
    driven.saved.events();
    let events = driven.run([step]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let own = last_frame(&events).clone();
    let after = geometries(&driven);
    let moved = only_placement(name, &driven.saved.events());
    let live = driven
        .engine
        .open
        .as_ref()
        .expect("a photo open")
        .live_image();
    remove(&path);
    Stepped {
        frame,
        own,
        before,
        after,
        moved,
        developed: [live.width, live.height],
    }
}

/// The map the step's `after` geometries make from the developed image, `developed` at
/// full resolution, to the step's output, `extent`: fitted to the four points furthest out
/// of a grid of the output taken back through them that land inside the developed image, so
/// neither a clamp nor crop's `forward`, which gives no place outside its window, moves one.
fn through_points(after: &Geometries, developed: [u32; 2], extent: [u32; 2]) -> [[f64; 3]; 3] {
    let (source, output) = (developed.map(f64::from), extent.map(f64::from));
    let mut pairs = Vec::new();
    for i in 1..16 {
        for j in 1..16 {
            let at = [f64::from(i) / 16.0, f64::from(j) / 16.0];
            let back = after.back(at.map(|v| v as f32));
            if back.iter().any(|v| !(0.02..0.98).contains(v)) {
                continue;
            }
            let from = [0, 1].map(|a| f64::from(back[a]) * source[a]);
            pairs.push((from, [at[0] * output[0], at[1] * output[1]]));
        }
    }
    assert!(pairs.len() > 20, "{} points inside the photo", pairs.len());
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
    homography(quad.map(|(from, _)| from), quad.map(|(_, to)| to)).expect("a map")
}

fn automatic_cropping(option: u32) -> Command {
    Command::SetControl {
        tool: ROTATE_AND_PERSPECTIVE.to_owned(),
        control: "automatic_cropping".to_owned(),
        value: ControlValue::Choice(option),
        done: true,
    }
}

#[test]
fn a_placement_s_outline_is_where_the_step_s_geometries_put_the_photo_s_corners() {
    let (off, largest_area) = (0, 1);
    let steps = [
        (
            "rotation, no cropping",
            vec![automatic_cropping(off), rotate(1.0, true)],
            rotate(3.0, false),
            true,
        ),
        (
            "rotation, largest area",
            vec![automatic_cropping(largest_area), rotate(1.0, true)],
            rotate(3.0, false),
            false,
        ),
        // Orientation's turn in the run: the outline starts at the photo's top left, where
        // the turn puts it, not at the output's.
        (
            "rotation of a turned photo, no cropping",
            vec![
                super::interim::quarter_turn(),
                automatic_cropping(off),
                rotate(1.0, true),
            ],
            rotate(3.0, false),
            true,
        ),
        (
            "crop margin",
            vec![change(CROP, "left", 5.0, true)],
            change(CROP, "left", 15.0, false),
            false,
        ),
    ];
    for (name, from, step, inside) in steps {
        let Stepped {
            own,
            after,
            moved,
            developed,
            ..
        } = stepped(&format!("moved-outline-{name}"), from, step);
        assert_eq!(moved.extent, own.place.extent, "{name}: the step's output");
        let map = through_points(&after, developed, moved.extent);
        let photo = rectangle([0.0, 0.0], developed.map(f64::from));
        for (corner, source) in moved.outline.iter().zip(photo) {
            let wanted = project(&map, source).expect("placed");
            for a in 0..2 {
                assert!(
                    (corner[a] - wanted[a]).abs() < 0.05,
                    "{name}: the photo's corner {source:?} at {corner:?}, not {wanted:?}"
                );
            }
        }
        // With no cropping the photo lies inside the output, its corners on its edges;
        // cropped, they lie past it.
        let [w, h] = moved.extent.map(f64::from);
        let within =
            |[x, y]: [f64; 2]| (-0.5..=w + 0.5).contains(&x) && (-0.5..=h + 0.5).contains(&y);
        assert_eq!(
            moved.outline.iter().all(|&corner| within(corner)),
            inside,
            "{name}: {:?} in {:?}",
            moved.outline,
            moved.extent
        );
    }
}

/// Asserts that `stepped`, the case `name`, placed the frame where the step's geometries
/// put each of its points and corners.
fn assert_placed_where_geometries_put_it(name: &str, stepped: Stepped) {
    let Stepped {
        frame,
        own,
        before,
        after,
        moved,
        ..
    } = stepped;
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
            // A geometry that gives the point no place, as crop's `forward` outside its
            // window, leaves it where it is: no place to check it against.
            let round_trip = after.back(expected);
            if (0..2).any(|a| (round_trip[a] - source[a]).abs() > 1e-4) {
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
        let stepped = stepped(&format!("moved-{name}"), [from], step);
        assert_placed_where_geometries_put_it(name, stepped);
    }
}

#[test]
fn a_drag_from_the_default_value_places_its_first_step_and_a_step_back_to_it() {
    // Rotate and Perspective and Crop are off on a photo not yet edited, so their operation
    // is not planned: a drag's first step turns the tool on and adds it. A step back to 0
    // keeps the tool on and its operation planned, so the two "back to 0" cases plan the
    // same instances at both edits and only guard against a regression; no drag's step
    // leaves out an instance its frame planned, and the unit tests in `session::moved`
    // cover that match (`placed(&tilted, &none)`).
    let exposure = || change("exposure", "exposure", 0.5, true);
    let steps = [
        ("rotation from 0", exposure(), rotate(3.0, false)),
        (
            "lens shift from 0",
            exposure(),
            change(ROTATE_AND_PERSPECTIVE, "lens_shift_vertical", 0.15, false),
        ),
        (
            "crop margin from 0",
            exposure(),
            change(CROP, "left", 5.0, false),
        ),
        // Wide enough that some of the points checked fall outside the crop.
        (
            "wide crop margin from 0",
            exposure(),
            change(CROP, "left", 15.0, false),
        ),
        ("rotation back to 0", rotate(3.0, true), rotate(0.0, false)),
        (
            "crop margin back to 0",
            change(CROP, "left", 15.0, true),
            change(CROP, "left", 0.0, false),
        ),
    ];
    for (name, from, step) in steps {
        let stepped = stepped(&format!("moved-default-{name}"), [from], step);
        assert_placed_where_geometries_put_it(name, stepped);
    }
}

#[test]
fn a_step_that_changes_more_than_a_projective_geometry_places_nothing_nor_any_with_the_setting_off()
{
    // Each with the setting as given.
    let cases = [
        (
            "exposure",
            change("exposure", "exposure", 0.5, true),
            vec![change("exposure", "exposure", 1.0, false)],
            true,
        ),
        (
            "two tools",
            rotate(1.0, true),
            vec![
                rotate(2.0, false),
                change("exposure", "exposure", 1.0, true),
            ],
            true,
        ),
        (
            "setting off",
            rotate(1.0, true),
            vec![rotate(2.0, false)],
            false,
        ),
    ];
    for (name, from, batch, on) in cases {
        let path = scratch(&format!("moved-none-{name}"));
        let mut driven = Driven::new(MOVING);
        driven.open(&path);
        driven.run([Command::MoveGeometryDrags(on), from]);
        driven.saved.events();
        let events = driven.run(batch);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert!(framed(&events), "{name}: it renders");
        let sent = driven.saved.events();
        assert!(placements(&sent).is_empty(), "{name}: {sent:?}");
        remove(&path);
    }
    // A drag placed with the setting on by default; then, the setting turned off after that
    // drag, with its frames kept, the next drag's step places nothing.
    let path = scratch("moved-none-on");
    let mut driven = Driven::new(MOVING);
    driven.open(&path);
    driven.run([rotate(1.0, true)]);
    driven.saved.events();
    driven.run([rotate(2.0, false)]);
    only_placement("on by default", &driven.saved.events());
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
    let (start, first, waiting) = ([rotate(1.0, true)], rotate(2.0, false), rotate(3.0, false));
    let (events, before, first, waiting) = held(&gpu(), name, &start, first, vec![waiting]);
    (events, before, first, waiting[0])
}

/// A drag through a session on `gpu` with `start` applied and settled, the frame of its
/// `first` step held at its first chunk while its `waiting` steps arrive: the events up to
/// the last waiting step's frame, the number of the frame before the drag, and the steps'
/// numbers.
fn held(
    gpu: &GpuContext,
    name: &str,
    start: &[Command],
    first: Command,
    waiting: Vec<Command>,
) -> (Vec<Event>, u64, u64, Vec<u64>) {
    let path = scratch(name);
    let (session, wakes) = start_with(gpu, MOVING, synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    session.send(Command::MoveGeometryDrags(true));
    let opened = open_live(&session, &wakes, &path);
    if !opened.iter().any(|e| matches!(e, Event::Frame(_))) {
        until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
    }
    let mut started = 0;
    for command in start {
        started = session.send(command.clone());
    }
    let settled = |e: &Event| matches!(e, Event::Frame(frame) if frame.through == started);
    let before = last_frame(&until(&session, &wakes, settled)).through;
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldChunks(hold)));
    let first = session.send(first);
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the frame's first chunk submitted");
    let waiting: Vec<u64> = (waiting.into_iter())
        .map(|command| session.send(command))
        .collect();
    permit.send(()).expect("the engine waits");
    let newest = *waiting.last().expect("a waiting step");
    let last = |e: &Event| matches!(e, Event::Frame(frame) if frame.through == newest);
    let events = until(&session, &wakes, last);
    drop(session);
    remove(&path);
    (events, before, first, waiting)
}

/// The placements and frames among `events`, in order, by their numbers.
fn order(events: &[Event]) -> Vec<(&'static str, u64)> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Moved(moved) => Some(("moved", moved.through)),
            Event::Frame(frame) => Some(("frame", frame.through)),
            _ => None,
        })
        .collect()
}

/// The frame among `events` numbered `through`.
fn frame_of(events: &[Event], through: u64) -> &Frame {
    (events.iter())
        .find_map(|event| match event {
            Event::Frame(frame) if frame.through == through => Some(frame),
            _ => None,
        })
        .unwrap_or_else(|| panic!("frame {through}"))
}

#[test]
fn a_step_read_between_a_frame_s_chunks_is_placed_before_that_frame_goes_out() {
    let (events, before, first, second) = held_drag("moved-between");
    // The first step placed as its turn starts, the second as it is read between the
    // chunks of the first's frame, both of the frame before the drag, and before the
    // first step's frame.
    let order = order(&events);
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
    let frame = frame_of(&events, first);
    let moved = frame.moved.as_ref().expect("placed at the newer step");
    assert_eq!((moved.frame, moved.through), (first, second));
    // The second step's frame is of the newest step: no placement of its own.
    assert_eq!(last_frame(&events).moved, None);
}

/// A rotation drag held as [`held_drag`] holds it, `view` sent after its first step and
/// before its second: the events up to the second step's frame, and the steps' numbers.
fn held_past(name: &str, view: View) -> (Vec<Event>, u64, u64) {
    let (start, first) = ([rotate(1.0, true)], rotate(2.0, false));
    let waiting = vec![Command::View(view), rotate(3.0, false)];
    let (events, _, first, waiting) = held(&gpu(), name, &start, first, waiting);
    (events, first, waiting[1])
}

#[test]
fn a_view_of_the_view_held_between_a_drag_s_steps_is_passed_over_as_they_are_read() {
    // As a client sends the view again once an exact frame changed the photo's extent.
    let (events, first, second) = held_past("moved-past-view", View::default());
    let order = order(&events);
    let at = |wanted: (&str, u64)| order.iter().position(|seen| *seen == wanted);
    let (read, framed) = (at(("moved", second)), at(("frame", first)));
    assert!(read.is_some() && read < framed, "{order:?}");
    // The first step's frame carries the second's placement, numbered as the session
    // numbers the second step: the view counted once, between them.
    let frame = frame_of(&events, first);
    let moved = frame.moved.as_ref().expect("placed at the second step");
    assert_eq!((moved.frame, moved.through), (first, second));
    // The next turn applies the view and the second step once each: its frame is the
    // last, numbered as the second step, and nothing failed.
    assert_eq!(last_frame(&events).through, second);
    assert!(
        !events.iter().any(|event| matches!(event, Event::Failed(_))),
        "{events:?}"
    );
}

#[test]
fn a_view_that_differs_from_the_one_held_stops_the_reading_of_a_drag_s_steps() {
    let small = View {
        scale: ViewScale::Small,
        ..View::default()
    };
    let (events, first, second) = held_past("moved-stopped-view", small);
    let order = order(&events);
    let at = |wanted: (&str, u64)| order.iter().position(|seen| *seen == wanted);
    let framed = at(("frame", first)).expect("the first step's frame");
    // Nothing read past the view: the second step is placed, if at all, after that frame,
    // which carries no placement of its own.
    assert!(
        at(("moved", second)).is_none_or(|read| read > framed),
        "{order:?}"
    );
    let frame = frame_of(&events, first);
    assert_eq!(frame.moved, None);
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
    let events = driven.run([freehand_rotation_on()]);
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

/// The Freehand rotation drag's steps through a session on `gpu`, held as [`held`] holds
/// them: its first step's frame held while its later step and its release arrive, Freehand
/// rotation on and a rotation settled first.
fn held_sweeps(gpu: &GpuContext, name: &str) -> (Vec<Event>, u64, u64, Vec<u64>) {
    let [first, later, release] = sweeps();
    let start = [freehand_rotation_on(), rotate(1.0, true)];
    held(gpu, name, &start, first, vec![later, release])
}

/// What a placement says of where the frame lies, whatever the frames' numbers.
fn place_of(moved: &Moved) -> impl PartialEq + std::fmt::Debug + use<> {
    (
        moved.extent,
        moved.corners,
        moved.overview,
        moved.marks.clone(),
    )
}

#[test]
fn a_freehand_rotation_drag_s_step_read_between_a_frame_s_chunks_is_placed_as_its_turn_would_place_it()
 {
    let (events, before, first, waiting) = held_sweeps(&gpu(), "moved-freehand-between");
    let later = waiting[0];
    // The first step placed as its turn starts, the later one as it is read between the
    // chunks of the first's frame, before that frame, both of the frame before the drag.
    let order = order(&events);
    let at = |wanted: (&str, u64)| order.iter().position(|seen| *seen == wanted);
    let (placed, read, framed) = (
        at(("moved", first)),
        at(("moved", later)),
        at(("frame", first)),
    );
    assert!(
        placed.is_some() && read.is_some() && framed.is_some(),
        "{order:?}"
    );
    assert!(placed < read && read < framed, "{order:?}");
    let read = (placements(&events).into_iter())
        .find(|moved| moved.through == later)
        .expect("the later step's placement");
    assert_eq!(read.frame, before, "of the frame the drag began from");
    assert!(!read.marks.is_empty(), "with Freehand rotation's marks");

    // The same two steps in one turn, placed as it starts, from the same frame.
    let path = scratch("moved-freehand-between-turn");
    let mut driven = moving();
    driven.open(&path);
    driven.run([freehand_rotation_on(), rotate(1.0, true)]);
    driven.saved.events();
    let [first, later, _] = sweeps();
    let events = driven.run([first, later]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let turned = only_placement("freehand in a turn", &driven.saved.events());
    remove(&path);
    let unmoved = rectangle([0.0, 0.0], turned.extent.map(f64::from));
    assert_ne!(turned.corners, unmoved, "the frame moves");
    assert_eq!(place_of(read), place_of(&turned));
}

#[test]
fn a_freehand_rotation_drag_read_between_chunks_releases_on_a_fresh_render_s_frame() {
    let gpu = gpu();
    let (events, _, first, waiting) = held_sweeps(&gpu, "moved-freehand-release");
    // The later step read between the chunks of the first's frame, and placed before it.
    let order = order(&events);
    let at = |wanted: (&str, u64)| order.iter().position(|seen| *seen == wanted);
    let (read, framed) = (at(("moved", waiting[0])), at(("frame", first)));
    assert!(
        read.is_some() && read < framed,
        "read between chunks: {order:?}"
    );
    let released = last_frame(&events);
    assert_eq!(released.through, waiting[1]);
    assert_eq!(released.moved, None);
    let pixels_released = pixels(&gpu, released);
    let controls = |events: &[Event]| -> Vec<ControlValue> {
        let values = values(events);
        [
            "rotation",
            "left_edge",
            "right_edge",
            "top_edge",
            "bottom_edge",
        ]
        .map(|id| control(values, ROTATE_AND_PERSPECTIVE, id).value.clone())
        .to_vec()
    };
    let edited = controls(&events);

    // The steps read between the chunks are applied at the next turn, as each in a turn
    // of its own is.
    let path = scratch("moved-freehand-release-turns");
    let mut driven = moving();
    driven.open(&path);
    driven.run([freehand_rotation_on(), rotate(1.0, true)]);
    let mut events = Vec::new();
    for step in sweeps() {
        events = driven.run([step]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    remove(&path);
    assert_eq!(edited, controls(&events), "the drag's edit");

    // A fresh render of the same edit.
    let ControlValue::Number(rotation) = edited[0] else {
        panic!("{edited:?}");
    };
    let path = scratch("moved-freehand-release-fresh");
    let mut fresh = Driven::new(MOVING);
    fresh.open(&path);
    let events = fresh.run([freehand_rotation_on(), rotate(rotation, true)]);
    remove(&path);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(edited, controls(&events), "the fresh render's edit");
    let rendered = pixels(&fresh.gpu, last_frame(&events));
    assert!(pixels_released == rendered, "the release's frame differs");
}
