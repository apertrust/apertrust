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

use apertrust_tools::processing::orientation::{
    FLIP_X, ORIENTATION, Orientation, SWAP_XY, TRANSFORM,
};
use apertrust_tools::processing::rotate_and_perspective::{
    FREEHAND_ROTATION, ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
};
use apertrust_tools::testing::NUDGE;
use photo_modes::{Mark, Shape, Style};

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
            keys: photo_modes::Keys::default(),
            border: [0.0; 2],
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
fn marks(events: &[Event]) -> Vec<Vec<photo_modes::Mark>> {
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

/// A drag is read with the keys held at its press for every step, whatever its later
/// steps carry, as darktable keeps `shift_hold` from the press to the release: the
/// nudge's Shift, held at the press and let go, still moves it twice as far, and pressed
/// during a drag begun without it, not at all.
#[test]
fn a_drag_keeps_the_keys_held_at_its_press() {
    let (path, mut driven) = nudging("gesture-keys");
    let with = |command: Command, shift: bool| match command {
        Command::PhotoMode(PhotoModeCommand::Gesture {
            gesture:
                PhotoGesture::Drag {
                    from,
                    to,
                    secondary,
                    border,
                    ..
                },
            done,
        }) => Command::PhotoMode(PhotoModeCommand::Gesture {
            gesture: PhotoGesture::Drag {
                from,
                to,
                secondary,
                keys: photo_modes::Keys {
                    shift,
                    command: false,
                },
                border,
            },
            done,
        }),
        other => other,
    };
    let events = driven.run([with(drag(0.25, 0.375, false, false), true)]);
    assert_eq!(brightness(&events), ControlValue::Number(1.0));
    let events = driven.run([with(drag(0.25, 0.5, false, true), false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(brightness(&events), ControlValue::Number(2.0));

    let events = driven.run([with(drag(0.5, 0.625, false, false), false)]);
    assert_eq!(brightness(&events), ControlValue::Number(2.5));
    let events = driven.run([with(drag(0.5, 0.75, false, true), true)]);
    assert_eq!(brightness(&events), ControlValue::Number(3.0));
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
    let line = |from: f32, to: f32| photo_modes::Mark {
        shape: photo_modes::Shape::Line([[from, 0.5], [to, 0.5]]),
        style: photo_modes::Style::Normal,
        grabs: false,
        label: None,
        tones: None,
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

/// Rotate and perspective with Orientation after it.
static FREEHAND_ROTATING: &[&dyn ProcessingTool] = &[&RotateAndPerspective, &Orientation];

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

/// Orientation's `bits`, darktable's `dt_image_orientation_t`.
fn orient(bits: u8) -> Command {
    Command::SetControl {
        tool: ORIENTATION.to_owned(),
        control: TRANSFORM.to_owned(),
        value: ControlValue::Choice(u32::from(bits) + 1),
        done: true,
    }
}

fn set_ashift(control: &str, value: ControlValue) -> Command {
    Command::SetControl {
        tool: ROTATE_AND_PERSPECTIVE.to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    }
}

/// A photo open with Orientation's `bits` and `before` applied, Freehand rotation on, and the
/// events of that.
fn freehand_rotating(name: &str, bits: u8, before: Vec<Command>) -> (PathBuf, Driven, Vec<Event>) {
    let path = scratch(name);
    let mut driven = Driven::new(FREEHAND_ROTATING);
    driven.open(&path);
    driven.settle();
    let mut commands = vec![orient(bits)];
    commands.extend(before);
    commands.push(freehand_rotation_on());
    let mut events = driven.run(commands);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    (path, driven, events)
}

/// The point `length` pixels on the screen from `from` at `degrees` counter-clockwise from
/// the right, y running down, in shares of `extent`.
fn toward(extent: [u32; 2], from: [f32; 2], degrees: f32, length: f32) -> [f32; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        from[0] + length * cos / extent[0] as f32,
        from[1] - length * sin / extent[1] as f32,
    ]
}

fn freehand_rotation_drag(from: [f32; 2], to: [f32; 2], secondary: bool, done: bool) -> Command {
    Command::PhotoMode(PhotoModeCommand::Gesture {
        gesture: PhotoGesture::Drag {
            from,
            to,
            secondary,
            keys: photo_modes::Keys::default(),
            border: [0.0; 2],
        },
        done,
    })
}

fn rotation(events: &[Event]) -> f32 {
    match control(values(events), ROTATE_AND_PERSPECTIVE, "rotation").value {
        ControlValue::Number(number) => number,
        ref other => panic!("{other:?}"),
    }
}

/// Upright, turned a quarter, and mirrored, with what a turn clockwise on the screen is in
/// Rotation's sign: a mirror after the tool reverses it.
const ORIENTATIONS: [(u8, f32); 3] = [(0, 1.0), (SWAP_XY | FLIP_X, 1.0), (FLIP_X, -1.0)];

/// J11 through the session: a secondary drag along a line rising 30° on the screen sets
/// Rotation so it is level on the screen, upright, turned or mirrored by Orientation, its
/// points taken back to the tool's output; a drag sweeping 5° clockwise about the centre
/// turns the photo with the pointer, live, pressed on an axis of the centre or off both.
/// Each one change of source You, the margins following.
#[test]
fn freehand_rotation_s_drags_turn_the_photo_as_the_screen_shows_it() {
    for (bits, sign) in ORIENTATIONS {
        let (path, mut driven, events) =
            freehand_rotating(&format!("freehand_rotation-{bits}"), bits, Vec::new());
        let extent = values(&events).extent;
        let steps = |driven: &Driven| {
            let open = driven.engine.open.as_ref().unwrap();
            open.history.log().steps().len()
        };
        let before = steps(&driven);
        let from = [0.3, 0.7];
        let to = toward(extent, from, 30.0, 40.0);
        let events = driven.run([freehand_rotation_drag(from, to, true, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(
            steps(&driven),
            before,
            "a line sets nothing until it is let go"
        );
        let events = driven.run([freehand_rotation_drag(from, to, true, true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let levelled = rotation(&events);
        assert!((levelled - sign * 30.0).abs() < 0.02, "{bits}: {levelled}");
        assert_eq!(steps(&driven), before + 1);
        assert_eq!(
            history(&events).steps.last().unwrap().source,
            StepSource::You
        );
        let cl = control(values(&events), ROTATE_AND_PERSPECTIVE, "left_edge")
            .value
            .clone();
        assert_ne!(cl, ControlValue::Number(0.0), "the margins follow");

        // Pressed beside the photo as the viewport now shows it, uncropped and turned,
        // swept 5° clockwise about its centre.
        let extent = values(&events).extent;
        let length = 0.7 * extent[0] as f32;
        let from = toward(extent, [0.5, 0.5], 0.0, length);
        // Halfway, live, then let go at 5°: the pointer measured against the photo as it
        // shows each time, which the turn grows.
        let to = toward(extent, [0.5, 0.5], -2.5, length);
        let events = driven.run([freehand_rotation_drag(from, to, false, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let halfway = rotation(&events);
        assert!(
            (halfway - (levelled + sign * 2.5)).abs() < 0.02,
            "{bits}: {halfway} after {levelled}"
        );
        let grown = values(&events).extent;
        let scale = grown[0] as f32 / extent[0] as f32;
        let to = toward(grown, [0.5, 0.5], -5.0, length * scale);
        let events = driven.run([freehand_rotation_drag(from, to, false, true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let turned = rotation(&events);
        assert!(
            (turned - (levelled + sign * 5.0)).abs() < 0.02,
            "{bits}: {turned} after {levelled}"
        );

        // Pressed off both axes, up and to the right at 45°, and swept 10° clockwise in two
        // steps: the press stays where it was pressed as the turn grows the photo.
        let extent = values(&events).extent;
        let length = 0.3 * extent[0].min(extent[1]) as f32;
        let from = toward(extent, [0.5, 0.5], 45.0, length);
        let to = toward(extent, [0.5, 0.5], 40.0, length);
        let events = driven.run([freehand_rotation_drag(from, to, false, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let grown = values(&events).extent;
        let to = toward(grown, [0.5, 0.5], 35.0, length);
        let events = driven.run([freehand_rotation_drag(from, to, false, true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let off_axis = rotation(&events);
        assert!(
            (off_axis - (turned + sign * 10.0)).abs() < 0.02,
            "{bits}: {off_axis} after {turned}"
        );
        // Straight after the line, each of Rotation alone, they merge into the line's step,
        // as a slider's changes in a row do (`docs/history.md`, Merging consecutive changes).
        assert_eq!(steps(&driven), before + 1);
        remove(&path);
    }
}

/// J11 through the session: in Original format a drag pressed inside the crop area moves
/// it with the pointer on the screen, upright, turned or mirrored, the crop area in the
/// fact, mapped forward, following; one step.
#[test]
fn the_crop_area_follows_the_pointer_on_the_screen() {
    let original_format = || set_ashift("automatic_cropping", ControlValue::Choice(2));
    for (bits, _) in ORIENTATIONS {
        let rotate = set_ashift("rotation", ControlValue::Number(3.0));
        let (path, mut driven, events) = freehand_rotating(
            &format!("freehand_rotation-crop-{bits}"),
            bits,
            vec![original_format(), rotate],
        );
        let crop = |events: &[Event]| -> Vec<[f32; 2]> {
            let told = marks(events);
            match &told.last().expect("the crop area told")[..] {
                [
                    Mark {
                        shape: Shape::Outline(corners),
                        style: Style::Crop,
                        grabs: true,
                        label: None,
                        tones: None,
                    },
                ] => corners.clone(),
                other => panic!("{other:?}"),
            }
        };
        let centre = |corners: &[[f32; 2]]| {
            [0, 1].map(|axis| corners.iter().map(|c| c[axis]).sum::<f32>() / 4.0)
        };
        let at = centre(&crop(&events));
        let to = [at[0] + 0.02, at[1] - 0.01];
        let events = driven.run([freehand_rotation_drag(at, to, false, true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let moved = centre(&crop(&events));
        assert!(
            (moved[0] - to[0]).abs() < 1e-3 && (moved[1] - to[1]).abs() < 1e-3,
            "{bits}: {moved:?} for {to:?}"
        );
        assert_eq!(rotation(&events), 3.0);
        remove(&path);
    }
}

/// In Original format a drag pressed just outside the crop area, in the darkened band,
/// turns the photo to its release, whatever its steps do: whether it moves the crop area
/// is decided once, from the press as the drag began, though the turn grows the photo and
/// brings the press, measured from the centre, inside the crop area as it began.
#[test]
fn a_drag_pressed_beside_the_crop_area_turns_the_photo_to_its_release() {
    let original_format = set_ashift("automatic_cropping", ControlValue::Choice(2));
    let rotate = set_ashift("rotation", ControlValue::Number(3.0));
    let (path, mut driven, events) =
        freehand_rotating("freehand_rotation-band", 0, vec![original_format, rotate]);
    let number = |events: &[Event], id: &str| match control(
        values(events),
        ROTATE_AND_PERSPECTIVE,
        id,
    )
    .value
    {
        ControlValue::Number(number) => number,
        ref other => panic!("{other:?}"),
    };
    let cr = number(&events, "right_edge");
    let press = [(cr + 1.0) / 2.0, 0.5];
    let mut extent = values(&events).extent;
    let mut turned = 3.0;
    for (degrees, done) in [(2.0, false), (4.0, false), (6.0, false), (7.0, true)] {
        let length = (press[0] - 0.5) * extent[0] as f32;
        let to = toward(extent, [0.5, 0.5], -degrees, length);
        let events = driven.run([freehand_rotation_drag(press, to, false, done)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let now = rotation(&events);
        assert!(
            (now - (3.0 + degrees)).abs() < 0.02,
            "{now} at {degrees}° after {turned}, pressed at {press:?} beside {cr}"
        );
        turned = now;
        extent = values(&events).extent;
    }
    remove(&path);
}

/// A right-drag of no length, as the client sends a line too short to read, writes
/// nothing: its press reaches the tool exactly where it is let go.
#[test]
fn a_line_of_no_length_writes_nothing() {
    let rotate = set_ashift("rotation", ControlValue::Number(3.0));
    let (path, mut driven, _) = freehand_rotating("freehand_rotation-still", 0, vec![rotate]);
    for at in [[0.1, 0.2], [0.01, 0.01], [0.13, 0.07], [0.9, 0.85]] {
        let events = driven.run([freehand_rotation_drag(at, at, true, true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let turned = events.iter().filter_map(|event| match event {
            Event::Values(values) => {
                Some(&control(values, ROTATE_AND_PERSPECTIVE, "rotation").value)
            }
            _ => None,
        });
        for value in turned {
            assert_eq!(
                *value,
                ControlValue::Number(3.0),
                "a line of no length at {at:?}"
            );
        }
    }
    remove(&path);
}
