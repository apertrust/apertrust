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

//! Show on photo (decision 124): the tool shown on the photo given to the live frame's
//! plans alone.

use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;

use super::*;

static ROTATING: &[&dyn ProcessingTool] = &[&RotateAndPerspective];

/// A photo rotated 2° in a session with Rotate and perspective alone, its largest area
/// cropping it as the rotation's follow writes the margins, and the events of the change.
fn rotated(name: &str) -> (PathBuf, Driven, Vec<Event>) {
    let path = scratch(name);
    let mut driven = Driven::new(ROTATING);
    driven.open(&path);
    let mut events = driven.run([Command::SetControl {
        tool: "ashift".to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(2.0),
        done: true,
    }]);
    events.extend(driven.settle());
    (path, driven, events)
}

fn on_photo(tool: Option<&str>) -> Command {
    Command::OnPhoto {
        tool: tool.map(str::to_owned),
    }
}

/// With its margins cropping, Rotate and perspective's Show on photo gives the uncropped
/// extent and frame, as darktable's focused module, and off the cropped ones again; the
/// edit is unchanged, and the session keeps it as another photo opens.
#[test]
fn show_on_photo_gives_the_uncropped_extent_and_frame_and_off_the_cropped_ones() {
    let (path, mut driven, events) = rotated("on-photo-extent");
    let cropped = values(&events).extent;
    let cropped_frame = frame(&driven.gpu, &events);
    let edit = driven.engine.open.as_ref().unwrap().edit.clone();

    let events = driven.run([on_photo(Some("ashift"))]);
    let uncropped = values(&events).extent;
    assert!(
        uncropped[0] > cropped[0] && uncropped[1] > cropped[1],
        "{uncropped:?} of {cropped:?}"
    );
    assert_ne!(frame(&driven.gpu, &events), cropped_frame);
    assert_eq!(driven.engine.open.as_ref().unwrap().edit, edit);
    // Shown again, nothing changes.
    let again = driven.run([on_photo(Some("ashift"))]);
    assert!(
        !again.iter().any(|e| matches!(e, Event::Frame(_))),
        "{again:?}"
    );

    let events = driven.run([on_photo(None)]);
    assert_eq!(values(&events).extent, cropped);
    assert_eq!(frame(&driven.gpu, &events), cropped_frame);

    // Kept across photos: the next open is uncropped.
    driven.run([on_photo(Some("ashift"))]);
    let mut events = driven.open(&path);
    events.extend(driven.settle());
    assert_eq!(values(&events).extent, uncropped);
    remove(&path);
}

/// An export of the open photo while its tool is shown on the photo takes the photo's
/// own context, cropped: `on_photo` is the live frame's alone.
#[test]
fn an_export_while_shown_on_the_photo_is_cropped() {
    let (path, mut driven, events) = rotated("on-photo-export");
    let cropped = values(&events).extent;
    driven.run([on_photo(Some("ashift"))]);
    let live = driven
        .engine
        .live_among(std::slice::from_ref(&path))
        .expect("the live photo");
    assert!(live.image.on_photo.is_empty());
    let engine = &driven.engine;
    let bound = edit::instances(&live.edit, engine.operations, &engine.tools, &live.image);
    let extent = crate::pipeline::extent(&bound.instances, &live.image).unwrap();
    assert_eq!(extent, cropped);
    remove(&path);
}

/// Nothing shown, the live frame's plan is the one it was: each operation's key as before
/// a tool was shown and hidden again, and a tool unknown to the session is refused.
#[test]
fn a_plan_with_nothing_shown_keeps_its_keys() {
    let (path, mut driven, _) = rotated("on-photo-keys");
    let keys = |driven: &Driven| -> Vec<u64> {
        let open = driven.engine.open.as_ref().unwrap();
        let pipeline = open.viewport.pipeline.as_ref().expect("a frame rendered");
        pipeline.plan().operations.iter().map(|op| op.key).collect()
    };
    let before = keys(&driven);
    driven.run([on_photo(Some("ashift"))]);
    assert_ne!(keys(&driven), before);
    driven.run([on_photo(None)]);
    assert_eq!(keys(&driven), before);

    let refused = driven.run([on_photo(Some("nothing"))]);
    assert!(
        failures(&refused)
            .iter()
            .any(|error| matches!(error, SessionError::Edit(EditError::UnknownTool(_)))),
        "{refused:?}"
    );
    assert_eq!(keys(&driven), before);
    remove(&path);
}

/// The crop area Rotate and perspective's state reports: `tool`'s.
fn crop_area(events: &[Event], tool: &str) -> Option<[[f32; 2]; 4]> {
    let state = values(events).tools.iter().find(|t| t.tool == tool);
    state.expect("the tool's state").crop_area
}

/// Whether two crop areas' corners lie within a rounding of each other.
fn near(ours: [[f32; 2]; 4], theirs: [[f32; 2]; 4]) -> bool {
    (ours.iter().flatten())
        .zip(theirs.iter().flatten())
        .all(|(a, b)| (a - b).abs() < 1e-5)
}

/// The margins' corners, left top, left bottom, right bottom and right top, as the session
/// holds them.
fn margins(driven: &Driven) -> [[f32; 2]; 4] {
    let open = driven.engine.open.as_ref().unwrap();
    let set = open.edit.tools.get("ashift").expect("the tool's values");
    let number = |id| match set.get(id) {
        Some(ControlValue::Number(value)) => *value,
        other => panic!("{id}: {other:?}"),
    };
    let [cl, ct, cr, cb] = ["cl", "ct", "cr", "cb"].map(number);
    [[cl, ct], [cl, cb], [cr, cb], [cr, ct]]
}

/// Shown on the photo, Rotate and perspective's crop area is its margins on the uncropped
/// frame, nothing after it to move them; hidden, the frame cropped, it is the whole frame.
/// A tool with no crop area reports none.
#[test]
fn the_crop_area_is_the_margins_on_the_uncropped_frame() {
    let (path, mut driven, events) = rotated("on-photo-crop-area");
    let whole = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    assert!(near(crop_area(&events, "ashift").unwrap(), whole));
    let events = driven.run([on_photo(Some("ashift"))]);
    let shown = crop_area(&events, "ashift").unwrap();
    assert!(near(shown, margins(&driven)), "{shown:?}");
    assert!(shown[0][0] > 0.0 && shown[0][1] > 0.0, "{shown:?}");
    let events = driven.run([on_photo(None)]);
    assert!(near(crop_area(&events, "ashift").unwrap(), whole));
    remove(&path);

    use apertrust_tools::processing::exposure::Exposure;
    static EXPOSING: &[&dyn ProcessingTool] = &[&Exposure];
    let path = scratch("on-photo-no-crop-area");
    let mut driven = Driven::new(EXPOSING);
    let opened = driven.open(&path);
    assert_eq!(crop_area(&opened, "exposure"), None);
    remove(&path);
}

/// Orientation's quarter turn after the operation turns the crop area with the photo, as
/// its geometry maps each corner forward: clockwise, the output's left top at the frame's
/// right top, its x down the frame and its y to the left.
#[test]
fn the_crop_area_turns_with_the_geometries_after_the_operation() {
    use apertrust_tools::processing::orientation::{ORIENTATIONS, Orientation};
    static TURNING: &[&dyn ProcessingTool] = &[&RotateAndPerspective, &Orientation];
    let path = scratch("on-photo-crop-area-turned");
    let mut driven = Driven::new(TURNING);
    driven.open(&path);
    let at = ORIENTATIONS
        .iter()
        .position(|o| *o == "rotate_cw_90")
        .unwrap();
    let events = driven.run([
        Command::SetControl {
            tool: "flip".to_owned(),
            control: "orientation".to_owned(),
            value: ControlValue::Choice(at as u32),
            done: true,
        },
        Command::SetControl {
            tool: "ashift".to_owned(),
            control: "rotation".to_owned(),
            value: ControlValue::Number(2.0),
            done: true,
        },
        on_photo(Some("ashift")),
    ]);
    let turned = crop_area(&events, "ashift").unwrap();
    let expected = margins(&driven).map(|[x, y]| [1.0 - y, x]);
    assert!(near(turned, expected), "{turned:?} {expected:?}");
    remove(&path);
}
