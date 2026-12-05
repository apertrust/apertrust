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

//! An Adjust photo mode's gestures and marks (decision 124): a gesture applied through its
//! tool, a drag one change of a gesture its release completes, one history step; refused
//! with no photo mode on that takes it; the tool's marks in the `PhotoMode` fact, mapped to
//! the photo as the viewport shows it.

use apertrust_tools::testing::NUDGE;

use super::*;

/// Sample's nudge.
const NUDGING: PhotoModeRef = PhotoModeRef::Tool {
    tool: "sample",
    mode: NUDGE,
};

fn nudge_on() -> Command {
    Command::PhotoMode(PhotoModeCommand::On {
        mode: NUDGING,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

/// A drag from `from` to `to` across the photo, at mid height, the secondary press's
/// where `secondary`.
fn drag(from: f32, to: f32, secondary: bool, done: bool) -> Command {
    Command::PhotoMode(PhotoModeCommand::Gesture {
        gesture: PhotoGesture::Drag {
            from: [from, 0.5],
            to: [to, 0.5],
            secondary,
        },
        done,
    })
}

fn brightness(events: &[Event]) -> ControlValue {
    control(values(events), "sample", "brightness")
        .value
        .clone()
}

/// The marks each `Event::PhotoMode` in `events` tells, in order.
fn marks(events: &[Event]) -> Vec<Vec<on_photo::Mark>> {
    (events.iter())
        .filter_map(|e| match e {
            Event::PhotoMode { on: Some(on), .. } => Some(on.marks.clone()),
            _ => None,
        })
        .collect()
}

/// A photo open with Sample, its nudge on.
fn nudging(name: &str) -> (PathBuf, Driven) {
    let path = scratch(name);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.settle();
    let events = driven.run([nudge_on()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    (path, driven)
}

/// A drag's steps each write what the tool makes of the drag from its press, worked from
/// the values as it began, not added up; they are one change, no step until the release,
/// which completes them as one step of source You.
#[test]
fn a_drag_is_one_change_its_release_one_step() {
    let (path, mut driven) = nudging("gesture-drag");
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        open.history.log().steps().len()
    };
    let before = steps(&driven);

    let events = driven.run([drag(0.25, 0.5, false, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(brightness(&events), ControlValue::Number(1.0));
    let events = driven.run([drag(0.25, 0.75, false, false)]);
    assert_eq!(brightness(&events), ControlValue::Number(2.0));
    assert_eq!(steps(&driven), before);
    assert!(driven.engine.open.as_ref().unwrap().gesture.is_some());

    let events = driven.run([drag(0.25, 0.625, false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(brightness(&events), ControlValue::Number(1.5));
    assert_eq!(steps(&driven), before + 1);
    let step = history(&events).steps.last().unwrap().clone();
    assert_eq!(step.source, StepSource::You);
    assert_eq!(step.changes[0].tool, "sample");
    assert!(driven.engine.open.as_ref().unwrap().gesture.is_none());

    // The next drag starts from where the last one left it.
    let events = driven.run([drag(0.5, 0.375, false, true)]);
    assert_eq!(brightness(&events), ControlValue::Number(1.0));
    remove(&path);
}

/// A release that writes nothing, a step past the nudge's range, completes the steps
/// before it as one step, the value the last step wrote kept.
#[test]
fn a_release_that_writes_nothing_completes_the_drag() {
    let (path, mut driven) = nudging("gesture-release");
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        open.history.log().steps().len()
    };
    let before = steps(&driven);
    driven.run([drag(0.25, 0.5, false, false)]);
    let events = driven.run([drag(0.25, 1.5, false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(steps(&driven), before + 1);
    assert!(driven.engine.open.as_ref().unwrap().gesture.is_none());
    assert_eq!(brightness(&events), ControlValue::Number(1.0));
    remove(&path);
}

/// A drag let go back at its press writes the value it began with, not the last step's:
/// one step, the photo as it was.
#[test]
fn a_drag_back_at_its_press_writes_the_value_it_began_with() {
    let (path, mut driven) = nudging("gesture-back");
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        open.history.log().steps().len()
    };
    let before = steps(&driven);
    driven.run([drag(0.25, 0.5, false, false)]);
    let events = driven.run([drag(0.25, 0.25, false, true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(brightness(&events), ControlValue::Number(0.0));
    assert_eq!(steps(&driven), before + 1);
    assert!(driven.engine.open.as_ref().unwrap().gesture.is_none());
    remove(&path);
}

/// A gesture is refused, `NoGesture`, with no photo mode on, with a picker on, and with an
/// Adjust photo mode on that takes no such gesture, the nudge's secondary drag; the edit as
/// it was. With no photo live, `NotLive`, and while `Hide` hides a tool, `Hidden`.
#[test]
fn a_gesture_is_refused_with_no_photo_mode_on_that_takes_it() {
    let path = scratch("gesture-refused");
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.run([nudge_on(), drag(0.25, 0.5, false, true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NotLive]),
        "{events:?}"
    );
    driven.open(&path);
    driven.settle();
    let unedited = edit(&driven);
    let events = driven.run([drag(0.25, 0.5, true, true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NoGesture]),
        "{events:?}"
    );
    let events = driven.run([Command::PhotoMode(PhotoModeCommand::Off)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let events = driven.run([drag(0.25, 0.5, false, true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NoGesture]),
        "{events:?}"
    );
    driven.run([Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::ColourPicker,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })]);
    let events = driven.run([drag(0.25, 0.5, false, true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NoGesture]),
        "{events:?}"
    );
    assert_eq!(edit(&driven), unedited);

    let events = driven.run([
        nudge_on(),
        hide("sample", true),
        drag(0.25, 0.5, false, true),
    ]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Hidden]),
        "{events:?}"
    );
    assert_eq!(edit(&driven), unedited);
    remove(&path);
}

/// The tool's marks ride in the `PhotoMode` fact, mapped to the photo as the viewport shows
/// it, told as they change: the nudge's drag under way, a line from its press to the
/// pointer, and none once it is released.
#[test]
fn marks_ride_in_the_fact_as_they_change() {
    let (path, mut driven) = nudging("gesture-marks");
    let line = |from: f32, to: f32| on_photo::Mark {
        shape: on_photo::Shape::Line([[from, 0.5], [to, 0.5]]),
        style: on_photo::Style::Normal,
        grabs: false,
    };
    let events = driven.run([drag(0.25, 0.5, false, false)]);
    assert_eq!(marks(&events), [vec![line(0.25, 0.5)]]);
    let events = driven.run([drag(0.25, 0.75, false, false)]);
    assert_eq!(marks(&events), [vec![line(0.25, 0.75)]]);
    // The same drag again moves nothing, and nothing is told.
    let events = driven.run([drag(0.25, 0.75, false, false)]);
    assert_eq!(marks(&events), Vec::<Vec<_>>::new());
    let events = driven.run([drag(0.25, 0.75, false, true)]);
    assert_eq!(marks(&events), [Vec::new()]);
    remove(&path);
}
