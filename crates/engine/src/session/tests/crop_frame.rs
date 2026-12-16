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

//! Crop's frame on the photo (decision 124): its photo mode's `uncropped` view, the live
//! frame's alone; its frame mark with its words; a drag one step; a right-click resetting
//! the frame once; a drag outside it adding no step; a drag given up putting it back; a
//! drag while Crop is off starting from the whole photo; a frame dragged far in one step
//! moving whole, where a client's `Step` applies in order; a drag of the frame, or one
//! given up, rendering nothing, while the photo mode turned off and Exposure's change
//! render; and zoomed past Fit, a drag of the frame, with a pan inside the detail's margin
//! too, rendering nothing, while Exposure's change, a pan past the margin, another scale
//! and Fit render.

use apertrust_tools::processing::crop::Crop;
use photo_modes::{Mark, Shape, Style};

use crate::view::{View, ViewScale};

use super::*;

static CROPPING: &[&dyn ProcessingTool] = &[&Crop];

const FRAME: PhotoModeRef = PhotoModeRef::Tool {
    tool: "crop",
    mode: "crop",
};

fn set(control: &str, value: f32) -> Command {
    Command::SetControl {
        tool: "crop".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    }
}

fn frame_on() -> Command {
    Command::PhotoMode(PhotoModeCommand::On {
        mode: FRAME,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

/// A drag from `from` to `to` across the photo, the secondary press's where `secondary`.
fn drag(from: [f32; 2], to: [f32; 2], secondary: bool, done: bool) -> Command {
    Command::PhotoMode(PhotoModeCommand::Gesture {
        gesture: PhotoGesture::Drag {
            from,
            to,
            secondary,
            keys: photo_modes::Keys::default(),
            border: [0.05, 0.05],
        },
        done,
    })
}

/// The steps in the open photo's history.
fn steps(driven: &Driven) -> usize {
    let open = driven.engine.open.as_ref().unwrap();
    open.history.log().steps().len()
}

/// A photo open with Crop, its left margin at 20%, and the events of the change.
fn cropped(name: &str) -> (PathBuf, Driven, Vec<Event>) {
    let path = scratch(name);
    let mut driven = Driven::new(CROPPING);
    driven.open(&path);
    let mut events = driven.run([set("left", 20.0)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    (path, driven, events)
}

/// With the photo mode on, the viewport's extent is crop's input, the frame a mark over
/// it with its words, while an export of the same edit is the window.
#[test]
fn crop_s_uncropped_view_plans_the_photo_uncropped() {
    let (path, mut driven, events) = cropped("crop-frame-view");
    let cropped = values(&events).extent;
    let events = driven.run([frame_on()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let uncropped = values(&events).extent;
    assert!(uncropped[0] > cropped[0], "{uncropped:?} of {cropped:?}");
    assert_eq!(uncropped[1], cropped[1]);
    let marks = (events.iter()).find_map(|e| match e {
        Event::PhotoMode { on: Some(on), .. } => Some(on.marks.clone()),
        _ => None,
    });
    let Some(
        [
            Mark {
                shape: Shape::Outline(corners),
                style: Style::Frame,
                grabs: true,
                label: Some(label),
                tones: None,
            },
        ],
    ) = marks.as_deref()
    else {
        panic!("{marks:?}");
    };
    assert!((corners[0][0] - 0.2).abs() < 1e-3, "{corners:?}");
    assert_eq!(label.lines[0].id, "tool-crop-frame-size");
    // An export of the live photo crops.
    let live = driven
        .engine
        .live_among(std::slice::from_ref(&path))
        .expect("the live photo");
    let engine = &driven.engine;
    let bound = edit::instances(&live.edit, engine.operations, &engine.tools, &live.image);
    let extent = crate::pipeline::extent(&bound.instances, &live.image).unwrap();
    assert_eq!(extent, cropped);
    remove(&path);
}

/// A drag inside the frame moves it, one step at its release; a right-click resets the
/// frame, one step, and on the frame already reset writes nothing.
#[test]
fn a_drag_and_a_right_click_are_one_step_each() {
    let (path, mut driven, _) = cropped("crop-frame-gestures");
    driven.run([frame_on()]);
    let before = steps(&driven);
    let events = driven.run([drag([0.6, 0.5], [0.55, 0.5], false, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let events = driven.run([drag([0.6, 0.5], [0.5, 0.5], false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before + 1);
    let left = control(values(&events), "crop", "left").value.clone();
    let ControlValue::Number(left) = left else {
        panic!("{left:?}")
    };
    assert!((left - 10.0).abs() < 0.5, "{left}");

    let events = driven.run([drag([0.5, 0.5], [0.5, 0.5], true, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before + 2);
    for margin in ["left", "right", "top", "bottom"] {
        let value = &control(values(&events), "crop", margin).value;
        assert_eq!(*value, ControlValue::Number(0.0), "{margin}");
    }
    let events = driven.run([drag([0.5, 0.5], [0.5, 0.5], true, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before + 2);
    remove(&path);
}

/// A drag outside the frame, in the darkened photo left of it, adds no step.
#[test]
fn a_drag_outside_the_frame_adds_no_step() {
    let (path, mut driven, _) = cropped("crop-frame-outside");
    driven.run([frame_on()]);
    let before = steps(&driven);
    let events = driven.run([drag([0.05, 0.5], [0.1, 0.5], false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before);
    remove(&path);
}

/// A narrow Freehand frame, Left 60 and Right 20, dragged far left in one step to Left 10
/// and Right 70: its margins are checked together, against the frame they make, never
/// Right's 70 against the Left of 60 it is leaving.
#[test]
fn a_frame_dragged_far_in_one_step_moves_whole() {
    let path = scratch("crop-frame-far");
    let mut driven = Driven::new(CROPPING);
    driven.open(&path);
    let narrow = [
        ("aspect_first_term", 0.0),
        ("aspect_second_term", 0.0),
        ("left", 60.0),
        ("right", 20.0),
    ];
    let events = driven.run(narrow.map(|(control, value)| set(control, value)));
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.run([frame_on()]);
    let before = steps(&driven);
    let events = driven.run([drag([0.7, 0.5], [0.2, 0.5], false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before + 1);
    let margin = |id| match control(values(&events), "crop", id).value {
        ControlValue::Number(value) => value,
        ref value => panic!("{value:?}"),
    };
    for (id, near) in [("left", 10.0), ("right", 70.0)] {
        assert!((margin(id) - near).abs() < 0.5, "{id}: {}", margin(id));
    }
    remove(&path);
}

/// A client's `Step` applies in order, never together as a gesture's writes: a new crop's
/// Square, as the app sends the last aspect before a slider's write, then Top at 25%, keeps
/// the frame square, its margin written to the square already made.
#[test]
fn a_client_s_step_applies_its_controls_in_order() {
    let path = scratch("crop-frame-step-in-order");
    let mut driven = Driven::new(CROPPING);
    driven.open(&path);
    let step = Command::Step {
        source: StepSource::You,
        note: None,
        commands: vec![
            set("aspect_first_term", 1.0),
            set("aspect_second_term", 1.0),
            set("top", 25.0),
        ],
    };
    let events = driven.run([step]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let crop = (values(&events).tools.iter())
        .find(|tool| tool.tool == "crop")
        .expect("Crop's state");
    let size = |id: &str| {
        (crop.worked.iter())
            .find(|worked| worked.id == id)
            .and_then(|worked| worked.value)
            .unwrap_or_else(|| panic!("{id}: {:?}", crop.worked))
    };
    let (width, height) = (size("width"), size("height"));
    assert!((width - height).abs() <= 1.0, "{width} × {height}");
    remove(&path);
}

/// A drag given up, `CancelGesture` as Esc sends it, puts the frame back as it stood and
/// adds no step; the next drag moves the frame put back, one step.
#[test]
fn a_drag_given_up_puts_the_frame_back() {
    let (path, mut driven, _) = cropped("crop-frame-cancel");
    driven.run([frame_on()]);
    let before = steps(&driven);
    let events = driven.run([drag([0.6, 0.5], [0.5, 0.5], false, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let cancel = Command::CancelGesture {
        tool: "crop".to_owned(),
    };
    let events = driven.run([cancel]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before);
    let left = &control(values(&events), "crop", "left").value;
    assert_eq!(*left, ControlValue::Number(20.0));
    let events = driven.run([drag([0.6, 0.5], [0.55, 0.5], false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before + 1);
    let left = &control(values(&events), "crop", "left").value;
    let ControlValue::Number(left) = *left else {
        panic!("{left:?}")
    };
    assert!((left - 15.0).abs() < 0.5, "{left}");
    remove(&path);
}

/// With Crop turned off, its margins kept, a drag starts from the frame the marks show,
/// the whole photo: a press near its bottom-right corner, outside the kept frame, takes the
/// corner inward by the drag, and turns Crop on at the frame it leaves.
#[test]
fn a_drag_while_crop_is_off_starts_from_the_whole_photo() {
    let path = scratch("crop-frame-off");
    let mut driven = Driven::new(CROPPING);
    driven.open(&path);
    let events = driven.run(["left", "top", "right", "bottom"].map(|margin| set(margin, 20.0)));
    assert!(failures(&events).is_empty(), "{events:?}");
    let off = Command::Enable {
        tool: "crop".to_owned(),
        on: false,
    };
    driven.run([off, frame_on()]);
    let events = driven.run([drag([0.98, 0.98], [0.9, 0.9], false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let crop = (values(&events).tools.iter())
        .find(|state| state.tool == "crop")
        .unwrap();
    assert!(crop.enabled);
    let margin = |id| match control(values(&events), "crop", id).value {
        ControlValue::Number(value) => value,
        ref value => panic!("{value:?}"),
    };
    for (id, near) in [("left", 0.0), ("top", 0.0), ("right", 8.0), ("bottom", 8.0)] {
        assert!((margin(id) - near).abs() < 0.5, "{id}: {}", margin(id));
    }
    remove(&path);
}

/// A new crop's first drag, sent as the app sends it: the last aspect chosen as a
/// gesture's writes, then the drag, which moves the frame those leave, 16:9 centred on the
/// 84 × 62 photo, up from its middle. Given up, `CancelGesture` as Esc sends it, both go,
/// the crop back at −1:−1 with no step added; done, they are one step.
#[test]
fn a_new_crop_s_first_drag_and_its_aspect_go_together() {
    let path = scratch("crop-frame-new");
    let mut driven = Driven::new(CROPPING);
    driven.open(&path);
    driven.run([frame_on()]);
    let before = steps(&driven);
    let term = |control: &str, value: f32| Command::SetControl {
        tool: "crop".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: false,
    };
    let terms = || Command::Step {
        source: StepSource::You,
        note: None,
        commands: vec![
            term("aspect_first_term", 16.0),
            term("aspect_second_term", 9.0),
        ],
    };
    let top = |events: &[Event]| match control(values(events), "crop", "top").value {
        ControlValue::Number(top) => top,
        ref other => panic!("{other:?}"),
    };
    // The frame the terms leave is centred, its top 13.5% down once aligned; the drag moves
    // it up.
    let moved = || drag([0.5, 0.5], [0.5, 0.45], false, false);
    let events = driven.run([terms(), moved()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(top(&events) < 10.0, "moved: {}", top(&events));
    let cancel = Command::CancelGesture {
        tool: "crop".to_owned(),
    };
    let events = driven.run([cancel]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before);
    let ratio = &control(values(&events), "crop", "aspect_first_term").value;
    assert_eq!(*ratio, ControlValue::Number(-1.0));
    let events = driven.run([terms(), drag([0.5, 0.5], [0.5, 0.45], false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(top(&events) < 10.0, "moved: {}", top(&events));
    assert_eq!(steps(&driven), before + 1);
    let ratio = &control(values(&events), "crop", "aspect_first_term").value;
    assert_eq!(*ratio, ControlValue::Number(16.0));
    remove(&path);
}

/// A margin moved at an aspect writes itself back where the aspect moves it, as
/// darktable's `_update_sliders_and_limit` writes every slider back (#1281): at Square on
/// a landscape photo, Left set to 5% leaves the frame as high as the photo, so the aspect
/// moves Left back and the frame stays square.
#[test]
fn a_margin_moved_at_an_aspect_is_written_back() {
    let path = scratch("crop-frame-margin-back");
    let mut driven = Driven::new(CROPPING);
    driven.open(&path);
    let square = Command::Step {
        source: StepSource::You,
        note: None,
        commands: vec![
            set("aspect_first_term", 1.0),
            set("aspect_second_term", 1.0),
        ],
    };
    let mut events = driven.run([square]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    let [width, height] = values(&events).extent;
    assert_eq!(width, height);
    let left = |events: &[Event]| match control(values(events), "crop", "left").value {
        ControlValue::Number(left) => left,
        ref value => panic!("{value:?}"),
    };
    let was = left(&events);
    assert!(was > 10.0, "{was}");
    let mut events = driven.run([set("left", 5.0)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    let now = left(&events);
    assert!((now - was).abs() < 0.1, "{now} for {was}");
    assert_eq!(values(&events).extent, [width, height]);
    remove(&path);
}

/// The marks of the photo mode on that `events` tell, the last told.
fn marks(events: &[Event]) -> Option<Vec<Mark>> {
    (events.iter().rev()).find_map(|e| match e {
        Event::PhotoMode { on: Some(on), .. } => Some(on.marks.clone()),
        _ => None,
    })
}

/// The left and right sides of the frame `marks` outline, across the photo.
fn sides(marks: &[Mark]) -> (f32, f32) {
    let [
        Mark {
            shape: Shape::Outline(corners),
            ..
        },
    ] = marks
    else {
        panic!("{marks:?}");
    };
    let across = corners.iter().map(|corner| corner[0]);
    let left = across.clone().fold(f32::INFINITY, f32::min);
    (left, across.fold(f32::NEG_INFINITY, f32::max))
}

/// The frame among `events`.
fn the_frame(events: &[Event]) -> &Frame {
    (events.iter())
        .find_map(|event| match event {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a frame in {events:?}"))
}

/// A turn of `commands` that renders nothing, the frame shown the plan's already: no frame
/// published and nothing submitted, its marks and values told all the same.
fn unrendered(driven: &mut Driven, commands: impl IntoIterator<Item = Command>) -> Vec<Event> {
    let turns = driven.gpu.gate.turns();
    let events = driven.run(commands);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!framed(&events), "{events:?}");
    assert_eq!(driven.gpu.gate.turns(), turns, "{events:?}");
    values(&events);
    events
}

/// While the photo mode shows the photo uncropped, a drag of the frame changes nothing the
/// live frame plans: each step of a move, and of an edge's, and each release, sends the
/// frame's marks where it moved it and renders nothing; each drag is one step.
#[test]
fn a_drag_of_the_frame_renders_nothing() {
    let (path, mut driven, _) = cropped("crop-frame-unrendered");
    let events = driven.run([frame_on()]);
    assert!(framed(&events), "{events:?}");
    let before = steps(&driven);
    let mut shown = marks(&events).expect("the frame's marks");
    // A move from inside the frame, its left edge from 20% to 15%; then that edge, grabbed
    // inside its band of 5%, dragged in.
    let drags = [([0.6, 0.5], [0.55, 0.5]), ([0.16, 0.5], [0.21, 0.5])];
    let mut moved = Vec::new();
    for (drag_number, (from, to)) in drags.into_iter().enumerate() {
        let halfway = [(from[0] + to[0]) / 2.0, to[1]];
        for (step, done) in [(halfway, false), (to, false), (to, true)] {
            let events = unrendered(&mut driven, [drag(from, step, false, done)]);
            if let Some(marks) = marks(&events) {
                assert_ne!(marks, shown);
                shown = marks;
            } else {
                assert!(done, "a step tells the marks it moves: {events:?}");
            }
        }
        assert_eq!(steps(&driven), before + drag_number + 1);
        moved.push(sides(&shown));
    }
    // The move kept the width; the edge's drag moved the left side alone, by the drag's
    // length.
    let [(left, right), (resized_left, resized_right)] = moved[..] else {
        panic!("{moved:?}");
    };
    assert!((left - 0.15).abs() < 1e-3, "{left}");
    assert!((resized_left - 0.2).abs() < 1e-3, "{resized_left}");
    assert!(
        (resized_right - right).abs() < 1e-4,
        "{resized_right} for {right}"
    );
    remove(&path);
}

/// A drag given up, `CancelGesture` as Esc sends it, puts the frame back as it stood and
/// renders nothing, as its steps did.
#[test]
fn a_drag_given_up_renders_nothing() {
    let (path, mut driven, _) = cropped("crop-frame-cancel-unrendered");
    driven.run([frame_on()]);
    unrendered(&mut driven, [drag([0.6, 0.5], [0.5, 0.5], false, false)]);
    let cancel = Command::CancelGesture {
        tool: "crop".to_owned(),
    };
    let events = unrendered(&mut driven, [cancel]);
    let left = &control(values(&events), "crop", "left").value;
    assert_eq!(*left, ControlValue::Number(20.0));
    remove(&path);
}

/// The photo mode turned off after a drag of the frame renders the photo cropped where the
/// drag left the frame: the view changes the plan.
#[test]
fn the_frame_turned_off_renders_the_crop() {
    let (path, mut driven, _) = cropped("crop-frame-off-renders");
    driven.run([frame_on()]);
    let events = unrendered(&mut driven, [drag([0.2, 0.5], [0.3, 0.5], false, true)]);
    let uncropped = values(&events).extent;
    let events = driven.run([Command::PhotoMode(PhotoModeCommand::Off)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = the_frame(&events);
    // The left margin at 30% now: the window 70% of the photo's width.
    let cropped = values(&events).extent;
    assert_eq!(frame.place.extent, cropped);
    assert_eq!(cropped[1], uncropped[1]);
    assert!(
        cropped[0].abs_diff(uncropped[0] * 7 / 10) <= 1,
        "{cropped:?} of {uncropped:?}"
    );
    remove(&path);
}

/// A change that reaches a pass while the photo mode is on, Exposure's, still renders.
#[test]
fn an_exposure_change_under_the_frame_renders() {
    let (path, mut driven, _) = cropped("crop-frame-exposure");
    driven.run([frame_on()]);
    unrendered(&mut driven, [drag([0.6, 0.5], [0.55, 0.5], false, true)]);
    let turns = driven.gpu.gate.turns();
    let brighter = Command::Set {
        operation: "exposure".to_owned(),
        param: "exposure".to_owned(),
        value: Value::Float(1.0),
        instance: 0,
    };
    let events = driven.run([brighter]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(framed(&events), "{events:?}");
    assert!(driven.gpu.gate.turns() > turns);
    remove(&path);
}

#[test]
fn the_scopes_asked_with_a_drag_step_count_the_frame_shown() {
    let (path, mut driven, _) = cropped("crop-frame-scopes");
    driven.run([frame_on()]);
    let events = driven.run([
        Command::Scopes(Some(Graphs::default())),
        drag([0.6, 0.5], [0.55, 0.5], false, false),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!framed(&events), "{events:?}");
    // No frame came, so the one shown is counted, as including the step.
    let readings = driven.readings();
    let [reading] = &readings[..] else {
        panic!("{readings:?}");
    };
    assert_eq!(reading.through, driven.engine.applied);
    remove(&path);
}

#[test]
fn quick_margin_changes_under_the_frame_merge_within_the_review_of_the_frame_shown() {
    use crate::session::history::{MERGE_WITHIN, REVIEW};
    // A gesture on the photo never merges; a control does, timed from the frame shown,
    // which under the frame no change renders again.
    let (path, mut driven, _) = cropped("crop-frame-merge");
    // Apart from the crop's own step.
    let mut at = Instant::now() + MERGE_WITHIN;
    driven.run_at(at, [frame_on()]);
    let before = steps(&driven);
    let mut left = |at: Instant, value: f32| {
        let events = driven.run_at(at, [set("left", value)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert!(!framed(&events), "{events:?}");
        steps(&driven)
    };
    assert_eq!(left(at, 22.0), before + 1);
    // Within the review of the frame shown: one step.
    at += REVIEW / 2;
    assert_eq!(left(at, 24.0), before + 1);
    // Past it, though well within a merge's whole time: a step of its own.
    at += REVIEW * 2;
    assert_eq!(left(at, 26.0), before + 2);
    remove(&path);
}

/// The view at `scale` round `centre`.
fn view(scale: ViewScale, centre: [f32; 2]) -> Command {
    Command::View(View { scale, centre })
}

/// A photo open with Crop, its left margin at 20%, its photo mode on and the view at 100%
/// round the middle: the detail shown beside the fitted frame, its overview, and the
/// photo's extent, uncropped.
fn zoomed(name: &str) -> (PathBuf, Driven, [u32; 2]) {
    let (path, mut driven, _) = cropped(name);
    driven.run([frame_on()]);
    let events = driven.run([view(ViewScale::Factor(1.0), [0.5, 0.5])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = the_frame(&events);
    assert_eq!(frame.place.scale, 1.0);
    assert!(frame.overview.is_some(), "{events:?}");
    (path, driven, frame.place.extent)
}

/// Zoomed past Fit, a drag of the frame changes neither the detail's plan nor the fitted
/// one: each step of a move and its release render and publish nothing, the marks told at
/// once, and the scopes asked with a step count the fitted frame shown.
#[test]
fn a_drag_of_the_frame_while_zoomed_renders_nothing() {
    let (path, mut driven, _) = zoomed("crop-frame-zoomed-unrendered");
    let before = steps(&driven);
    for (to, done) in [
        ([0.55, 0.5], false),
        ([0.5, 0.5], false),
        ([0.5, 0.5], true),
    ] {
        let events = unrendered(&mut driven, [drag([0.6, 0.5], to, false, done)]);
        assert!(done || marks(&events).is_some(), "{events:?}");
    }
    assert_eq!(steps(&driven), before + 1);
    // The count itself a submission: no frame came, so the one shown is counted.
    let scopes = Command::Scopes(Some(Graphs::default()));
    let events = driven.run([scopes, drag([0.5, 0.5], [0.45, 0.5], false, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!framed(&events), "{events:?}");
    let readings = driven.readings();
    let [reading] = &readings[..] else {
        panic!("{readings:?}");
    };
    assert_eq!(reading.through, driven.engine.applied);
    remove(&path);
}

/// Zoomed past Fit, a change that reaches a pass under the frame, Exposure's, after a drag
/// of the frame that rendered nothing, renders the detail.
#[test]
fn an_edit_under_the_frame_while_zoomed_renders_the_detail() {
    let (path, mut driven, _) = zoomed("crop-frame-zoomed-exposure");
    unrendered(&mut driven, [drag([0.6, 0.5], [0.55, 0.5], false, true)]);
    let turns = driven.gpu.gate.turns();
    let brighter = Command::Set {
        operation: "exposure".to_owned(),
        param: "exposure".to_owned(),
        value: Value::Float(1.0),
        instance: 0,
    };
    let events = driven.run([brighter]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = the_frame(&events);
    assert_eq!(frame.place.scale, 1.0);
    assert!(!frame.detail_pending);
    assert!(driven.gpu.gate.turns() > turns);
    remove(&path);
}

/// Zoomed past Fit, a step of the frame's drag with a view in its batch: a pan inside the
/// detail's margin at its scale publishes nothing, the view told; a pan past the margin,
/// another scale and Fit render, at the scale each view renders at.
#[test]
fn a_pan_inside_the_margin_with_a_drag_step_publishes_nothing() {
    let cases = [
        ("inside", ViewScale::Factor(1.0), [0.45, 0.5], false),
        ("past", ViewScale::Factor(1.0), [1.0, 0.5], true),
        ("75", ViewScale::Factor(0.75), [0.5, 0.5], true),
        ("fit", ViewScale::Fit, [0.5, 0.5], true),
    ];
    for (name, scale, centre, renders) in cases {
        let (path, mut driven, extent) = zoomed(&format!("crop-frame-zoomed-pan-{name}"));
        let commands = [
            view(scale, centre),
            drag([0.6, 0.5], [0.55, 0.5], false, false),
        ];
        if !renders {
            let events = unrendered(&mut driven, commands);
            let told = events.iter().any(|e| matches!(e, Event::View(_)));
            assert!(told, "{name}: {events:?}");
            remove(&path);
            continue;
        }
        let turns = driven.gpu.gate.turns();
        let events = driven.run(commands);
        assert!(failures(&events).is_empty(), "{name}: {events:?}");
        let frame = the_frame(&events);
        let placed = crate::view::place(extent, (40, 40), &View { scale, centre });
        assert_eq!(frame.place.scale, placed.render, "{name}");
        assert!(driven.gpu.gate.turns() > turns, "{name}");
        remove(&path);
    }
}
