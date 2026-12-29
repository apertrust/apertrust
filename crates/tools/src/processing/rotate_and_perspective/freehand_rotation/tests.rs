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

//! J11's rows the tool holds (`docs/tools/rotate-and-perspective.md`, Invariants): what
//! each of Freehand rotation's gestures writes, its points in `ashift`'s output; the session's
//! tests hold the mapping from the photo, Orientation turned and mirrored among it.

use super::super::{FREEHAND_ROTATION, RotateAndPerspective};
use super::*;
use crate::Base;
use crate::ProcessingTool;
use crate::photo_modes::Keys;
use apertrust_operations::OPERATIONS;
use apertrust_plugin::ImageContext;

/// A 3:2 photo and its output, uncropped at no rotation.
const STAGE: Stage = Stage {
    input: [3000, 2000],
    output: [3000, 2000],
};

fn photo() -> ImageContext {
    let mut image = crate::testing::image();
    [image.width, image.height] = STAGE.input;
    image.region = [0, 0, STAGE.input[0], STAGE.input[1]];
    image
}

/// Every control, the tool's defaults with `rotation` and `cropmode` set and the margins
/// its follow writes for them.
fn values(rotation: f32, cropmode: u32) -> Controls {
    let image = photo();
    let mut values = RotateAndPerspective.defaults(&image, &Base::new(OPERATIONS, &image));
    values.set("rotation", ControlValue::Number(rotation));
    values.set("automatic_cropping", ControlValue::Choice(cropmode));
    let follow = RotateAndPerspective.follow("rotation", &values, &image);
    for (control, value) in follow.iter() {
        values.set(control, value.clone());
    }
    values
}

/// A point at `output`, shares of the output; the input's unused here.
fn at(output: [f32; 2]) -> At {
    At {
        input: output,
        output,
    }
}

/// A drag from `from` to `to`, shares of the output, let go.
fn drag(from: [f32; 2], to: [f32; 2], secondary: bool) -> OperationGesture {
    OperationGesture::Drag {
        from: at(from),
        pressed: at(from),
        to: at(to),
        secondary,
        keys: Keys::default(),
        border: [0.0; 2],
        done: true,
    }
}

/// `gesture` still held.
fn held(gesture: OperationGesture) -> OperationGesture {
    let OperationGesture::Drag {
        from,
        pressed,
        to,
        secondary,
        ..
    } = gesture
    else {
        return gesture;
    };
    OperationGesture::Drag {
        from,
        pressed,
        to,
        secondary,
        keys: Keys::default(),
        border: [0.0; 2],
        done: false,
    }
}

/// The point `length` pixels from `from` at `degrees` counter-clockwise from the right on
/// the screen, where y runs down, in shares of the output.
fn toward(from: [f32; 2], degrees: f32, length: f32) -> [f32; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        from[0] + length * cos / STAGE.output[0] as f32,
        from[1] - length * sin / STAGE.output[1] as f32,
    ]
}

fn gesture(gesture: &OperationGesture, values: &Controls) -> Option<Controls> {
    RotateAndPerspective.gesture(FREEHAND_ROTATION, gesture, STAGE, values, &photo())
}

/// The value `writes` gives `control`, if any.
fn written(writes: &Controls, control: &str) -> Option<f32> {
    (writes.iter())
        .find(|(id, _)| *id == control)
        .map(|(_, value)| match value {
            ControlValue::Number(number) => *number,
            other => panic!("{control} {other:?}"),
        })
}

const LARGEST_AREA: u32 = 1;

/// J11: a secondary drag along a line sets Rotation as it is let go, nothing while it is
/// held, on top of the value it had, so the line is level, or upright where it is nearer vertical, darktable's
/// `_calculate_straightening`: a line rising 30° turned 30° clockwise, one at 46° 44°
/// back, one at −50° 40° on; a level line writes nothing. Only Rotation is written, the
/// margins following in the session.
#[test]
fn a_line_sets_rotation_level_or_upright_whichever_is_nearer() {
    for start in [0.0, 2.5] {
        for (degrees, turn) in [
            (-50.0, Some(40.0)),
            (-10.0, Some(-10.0)),
            (0.0, None),
            (30.0, Some(30.0)),
            (46.0, Some(-44.0)),
            (89.0, Some(-1.0)),
        ] {
            let from = [0.4, 0.6];
            let line = drag(from, toward(from, degrees, 300.0), true);
            assert_eq!(gesture(&held(line), &values(start, LARGEST_AREA)), None);
            let writes = gesture(&line, &values(start, LARGEST_AREA));
            let rotation = writes.as_ref().map(|writes| {
                assert_eq!(writes.iter().count(), 1, "{writes:?}");
                written(writes, "rotation").unwrap()
            });
            assert_eq!(
                rotation,
                turn.map(|turn: f32| start + turn),
                "{degrees}° from {start}°"
            );
        }
    }
}

/// Rotation wraps past ±180° as its slider does, darktable's `dt_bauhaus_slider_set` for a
/// value in degrees, and is rounded to the slider's two decimals.
#[test]
fn rotation_wraps_past_half_a_turn_and_is_rounded() {
    let from = [0.4, 0.6];
    let line = drag(from, toward(from, 30.0, 300.0), true);
    let writes = gesture(&line, &values(170.0, LARGEST_AREA)).unwrap();
    assert_eq!(written(&writes, "rotation"), Some(-160.0));
    let line = drag(from, toward(from, 12.345_67, 300.0), true);
    let writes = gesture(&line, &values(0.0, LARGEST_AREA)).unwrap();
    assert_eq!(written(&writes, "rotation"), Some(12.35));
}

/// J11: a drag outside the crop area, or in Largest area and Off anywhere, changes Rotation
/// by the angle the pointer sweeps about the output's centre, clockwise on the screen
/// positive, as Rotation turns the photo; it writes no margin.
#[test]
fn a_drag_rotates_by_the_angle_it_sweeps_about_the_centre() {
    let centre = [0.5, 0.5];
    // Pressed beside the photo, outside the crop area whatever the margins.
    let length = 2100.0;
    let from = toward(centre, 0.0, length);
    for cropmode in [OFF_MODE, LARGEST_AREA, ORIGINAL_FORMAT] {
        for (start, swept) in [(0.0, 5.0), (0.0, -5.0), (1.5, 5.0), (-3.0, 120.0)] {
            // Clockwise on the screen, y down, is counter-clockwise in `toward`'s degrees.
            let to = toward(centre, -swept, length);
            let values = values(start, cropmode);
            assert_eq!(
                gesture(&held(drag(from, to, false)), &values),
                gesture(&drag(from, to, false), &values),
                "live"
            );
            let writes = gesture(&drag(from, to, false), &values).unwrap();
            assert_eq!(writes.iter().count(), 1, "{writes:?}");
            let rotation = written(&writes, "rotation").unwrap();
            assert!(
                (rotation - (start + swept)).abs() < 0.011,
                "{rotation} for {swept}° from {start}° in {cropmode}"
            );
        }
    }
}

const OFF_MODE: u32 = 0;

/// J11: in Original format a drag pressed inside the crop area moves it, darktable's
/// `crop_adjust`: its centre follows the pointer, the largest rectangle of the photo's
/// aspect about it that fits; Rotation untouched. In Largest area and Off the same drag
/// rotates.
#[test]
fn in_original_format_a_drag_inside_the_crop_area_moves_it() {
    let values = values(3.0, ORIGINAL_FORMAT);
    let [cl, cr, ct, cb] = MARGINS.map(|margin| values.number(margin));
    let centre = [(cl + cr) / 2.0, (ct + cb) / 2.0];
    let to = [centre[0] + 0.01, centre[1] - 0.005];
    let writes = gesture(&drag(centre, to, false), &values).unwrap();
    assert_eq!(written(&writes, "rotation"), None);
    let [ncl, ncr, nct, ncb] = MARGINS.map(|margin| written(&writes, margin).unwrap());
    assert!(((ncl + ncr) / 2.0 - to[0]).abs() < 1e-4, "{writes:?}");
    assert!(((nct + ncb) / 2.0 - to[1]).abs() < 1e-4, "{writes:?}");
    // The photo's aspect, in the pixels of the output, the photo turned 3° uncropped.
    let (sin, cos) = 3.0f32.to_radians().sin_cos();
    let [width, height] = STAGE.input.map(|side| side as f32);
    let output = [width * cos + height * sin, width * sin + height * cos];
    let aspect = (ncr - ncl) * output[0] / ((ncb - nct) * output[1]);
    assert!((aspect - 1.5).abs() < 1e-2, "{aspect}");
    // Moved off the centre, it fits in less.
    assert!(ncr - ncl < cr - cl, "{writes:?}");

    for cropmode in [LARGEST_AREA, OFF_MODE] {
        let writes = gesture(&drag(centre, to, false), &self::values(3.0, cropmode)).unwrap();
        assert_eq!(MARGINS.map(|margin| written(&writes, margin)), [None; 4]);
        assert!(written(&writes, "rotation").is_some(), "{writes:?}");
    }
}

/// J11: a crop area dragged where its rectangle would be under 1% of the photo is refused,
/// as darktable's `crop_adjust` leaves the margins as they were: nothing is written.
#[test]
fn a_crop_area_under_one_percent_of_the_photo_is_refused() {
    let values = values(10.0, ORIGINAL_FORMAT);
    let [cl, cr, ct, cb] = MARGINS.map(|margin| values.number(margin));
    let centre = [(cl + cr) / 2.0, (ct + cb) / 2.0];
    // Nearly to the output's corner, outside the turned image.
    let corner = [0.004, 0.004];
    assert_eq!(gesture(&drag(centre, corner, false), &values), None);
    // A step short of it still moves it.
    let near = [centre[0] - 0.1, centre[1] - 0.1];
    assert!(gesture(&drag(centre, near, false), &values).is_some());
}

/// A drag back at its press writes the values it began with, whatever its steps wrote:
/// Rotation for a turn, the four margins for a crop area moved, held or let go. A line of
/// no length, as the client sends one too short to read, writes nothing.
#[test]
fn a_drag_back_at_its_press_writes_the_values_it_began_with() {
    for (cropmode, written_back) in [
        (ORIGINAL_FORMAT, &MARGINS[..]),
        (LARGEST_AREA, &["rotation"][..]),
    ] {
        let values = values(2.0, cropmode);
        for back in [
            drag([0.5, 0.5], [0.5, 0.5], false),
            held(drag([0.5, 0.5], [0.5, 0.5], false)),
        ] {
            let writes = gesture(&back, &values).unwrap();
            assert_eq!(writes.iter().count(), written_back.len(), "{writes:?}");
            for control in written_back {
                assert_eq!(
                    written(&writes, control),
                    Some(values.number(control)),
                    "{control} in {cropmode}"
                );
            }
        }
    }
    let line = drag([0.5, 0.5], [0.5, 0.5], true);
    assert_eq!(gesture(&line, &values(2.0, LARGEST_AREA)), None);
}

/// Its marks: the crop area as the margins give it, a press grabbing it in Original format
/// alone, none while the tool is off; a secondary drag's line while it is drawn, and no
/// line for a drag that rotates.
#[test]
fn its_marks_are_the_crop_area_and_the_line_drawn() {
    let image = photo();
    let marks = |values: Option<&Controls>, under_way: Option<&OperationGesture>| {
        RotateAndPerspective.marks(FREEHAND_ROTATION, values, under_way, &[], &image)
    };
    for (cropmode, grabs) in [
        (ORIGINAL_FORMAT, true),
        (LARGEST_AREA, false),
        (OFF_MODE, false),
    ] {
        let values = values(4.0, cropmode);
        let [cl, cr, ct, cb] = MARGINS.map(|margin| values.number(margin));
        assert_eq!(
            marks(Some(&values), None),
            [Mark {
                shape: Shape::Outline(vec![[cl, ct], [cr, ct], [cr, cb], [cl, cb]]),
                style: Style::Crop,
                grabs,
                label: None,
                tones: None,
            }]
        );
    }
    assert_eq!(marks(None, None), []);
    let line = drag([0.2, 0.3], [0.6, 0.4], true);
    assert_eq!(
        marks(None, Some(&line)),
        [Mark {
            shape: Shape::Line([[0.2, 0.3], [0.6, 0.4]]),
            style: Style::Normal,
            grabs: false,
            label: None,
            tones: None,
        }]
    );
    assert_eq!(marks(None, Some(&drag([0.2, 0.3], [0.6, 0.4], false))), []);
    assert_eq!(
        RotateAndPerspective.marks("vertical", None, Some(&line), &[], &image),
        []
    );
}
