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

//! Photo modes (decision 124): one on at a time across kinds, as `Event::PhotoMode` tells
//! it; an Adjust photo mode kept across photos and changes to the edit, its view given to
//! the live frame's plans alone; a picker's commands refused for it.

use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;

use super::*;
use photo_modes::{Mark, Shape, Style};

static ROTATING: &[&dyn ProcessingTool] = &[&RotateAndPerspective];
static BOTH: &[&dyn ProcessingTool] = &[&RotateAndPerspective, &Exposure];

/// Rotate and perspective's Freehand rotation.
const FREEHAND_ROTATION: PhotoModeRef = PhotoModeRef::Tool {
    tool: "rotate_and_perspective",
    mode: "freehand_rotation",
};

/// What `Event::PhotoMode` tells while Freehand rotation is on.
const FREEHAND_ROTATING: PhotoModeOn = PhotoModeOn {
    mode: FREEHAND_ROTATION,
    kind: PhotoModeKind::Adjust,
    marks: Vec::new(),
    reading: None,
};

/// What `Event::PhotoMode` tells while the Colour picker's picker is on.
const COLOUR_PICKING: PhotoModeOn = PhotoModeOn {
    mode: PhotoModeRef::ColourPicker,
    kind: PhotoModeKind::Pick,
    marks: Vec::new(),
    reading: None,
};

/// A photo rotated 2° in a session with `tools`, its largest area cropping it as the
/// rotation's follow writes the margins, and the events of the change.
fn rotated_with(
    name: &str,
    tools: &'static [&'static dyn ProcessingTool],
) -> (PathBuf, Driven, Vec<Event>) {
    let path = scratch(name);
    let mut driven = Driven::new(tools);
    driven.open(&path);
    let mut events = driven.run([rotate(2.0)]);
    events.extend(driven.settle());
    (path, driven, events)
}

fn rotated(name: &str) -> (PathBuf, Driven, Vec<Event>) {
    rotated_with(name, ROTATING)
}

fn rotate(degrees: f32) -> Command {
    Command::SetControl {
        tool: "rotate_and_perspective".to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(degrees),
        done: true,
    }
}

fn photo_mode(command: PhotoModeCommand) -> Command {
    Command::PhotoMode(command)
}

/// `On` for `mode`, an area where `area`.
fn on(mode: PhotoModeRef, area: bool) -> Command {
    photo_mode(PhotoModeCommand::On {
        mode,
        area,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

fn off() -> Command {
    photo_mode(PhotoModeCommand::Off)
}

/// What each `Event::PhotoMode` in `events` tells, in order, its marks apart, which
/// `photo_gestures.rs` holds.
fn told(events: &[Event]) -> Vec<Option<PhotoModeOn>> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::PhotoMode { on, .. } => Some(on.clone().map(|on| PhotoModeOn {
                marks: Vec::new(),
                ..on
            })),
            _ => None,
        })
        .collect()
}

/// Whether Freehand rotation stays on through `events`: each `Event::PhotoMode` in them, told as
/// its marks change, tells it on.
fn kept(events: &[Event]) -> bool {
    told(events).iter().all(|on| *on == Some(FREEHAND_ROTATING))
}

/// With its margins cropping, Freehand rotation on gives the uncropped extent and frame, as
/// darktable's focused module, and off the cropped ones again, each told; the edit is
/// unchanged, and the session keeps it as another photo opens.
#[test]
fn freehand_rotation_on_gives_the_uncropped_extent_and_frame_and_off_the_cropped_ones() {
    let (path, mut driven, events) = rotated("photo-mode-extent");
    let cropped = values(&events).extent;
    let cropped_frame = frame(&driven.gpu, &events);
    let edit = driven.engine.open.as_ref().unwrap().edit.clone();

    let events = driven.run([on(FREEHAND_ROTATION, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(told(&events), [Some(FREEHAND_ROTATING)]);
    // Its marks the crop area, inside the uncropped photo, which no press grabs in Largest
    // area.
    let crop = (events.iter()).find_map(|e| match e {
        Event::PhotoMode { on: Some(on), .. } => Some(on.marks.clone()),
        _ => None,
    });
    let Some(
        [
            Mark {
                shape: Shape::Outline(corners),
                style: Style::Crop,
                grabs: false,
                label: None,
                tones: None,
            },
        ],
    ) = crop.as_deref()
    else {
        panic!("{crop:?}");
    };
    assert!(
        (corners.iter().flatten()).all(|v| *v > 0.0 && *v < 1.0),
        "{corners:?}"
    );
    let uncropped = values(&events).extent;
    assert!(
        uncropped[0] > cropped[0] && uncropped[1] > cropped[1],
        "{uncropped:?} of {cropped:?}"
    );
    assert_ne!(frame(&driven.gpu, &events), cropped_frame);
    assert_eq!(driven.engine.open.as_ref().unwrap().edit, edit);
    // Turned on again, nothing changes and nothing is told.
    let again = driven.run([on(FREEHAND_ROTATION, false)]);
    assert!(
        !again
            .iter()
            .any(|e| matches!(e, Event::Frame(_) | Event::PhotoMode { .. })),
        "{again:?}"
    );

    let events = driven.run([off()]);
    assert_eq!(told(&events), [None]);
    assert_eq!(values(&events).extent, cropped);
    assert_eq!(frame(&driven.gpu, &events), cropped_frame);

    // Kept across photos: the next open is uncropped, and only its marks are told.
    driven.run([on(FREEHAND_ROTATION, false)]);
    let mut events = driven.open(&path);
    events.extend(driven.settle());
    assert_eq!(values(&events).extent, uncropped);
    assert!(kept(&events), "{events:?}");
    remove(&path);
}

/// An export of the open photo while Freehand rotation is on takes the photo's own context,
/// cropped: `photo_mode` is the live frame's alone.
#[test]
fn an_export_while_freehand_rotation_is_on_is_cropped() {
    let (path, mut driven, events) = rotated("photo-mode-export");
    let cropped = values(&events).extent;
    driven.run([on(FREEHAND_ROTATION, false)]);
    let live = driven
        .engine
        .live_among(std::slice::from_ref(&path))
        .expect("the live photo");
    assert_eq!(live.image.photo_mode, None);
    let engine = &driven.engine;
    let bound = edit::instances(&live.edit, engine.operations, &engine.tools, &live.image);
    let extent = crate::pipeline::extent(&bound.instances, &live.image).unwrap();
    assert_eq!(extent, cropped);
    remove(&path);
}

/// With no photo mode on, the live frame's plan is the one it was: each operation's key
/// as before Freehand rotation was on and off again; and a photo mode no tool declares is
/// refused, the plan as it was.
#[test]
fn a_plan_with_no_photo_mode_on_keeps_its_keys() {
    let (path, mut driven, _) = rotated("photo-mode-keys");
    let keys = |driven: &Driven| -> Vec<u64> {
        let open = driven.engine.open.as_ref().unwrap();
        let pipeline = open.viewport.pipeline.as_ref().expect("a frame rendered");
        pipeline.plan().operations.iter().map(|op| op.key).collect()
    };
    let before = keys(&driven);
    driven.run([on(FREEHAND_ROTATION, false)]);
    assert_ne!(keys(&driven), before);
    driven.run([off()]);
    assert_eq!(keys(&driven), before);

    let unknown = PhotoModeRef::Tool {
        tool: "rotate_and_perspective",
        mode: "nothing",
    };
    let refused = driven.run([on(unknown, false)]);
    assert!(
        failures(&refused)
            .iter()
            .any(|error| matches!(error, SessionError::UnknownPhotoMode)),
        "{refused:?}"
    );
    assert_eq!(told(&refused), []);
    assert_eq!(keys(&driven), before);
    remove(&path);
}

/// One photo mode is on at a time, whatever their kinds: a picker turning on ends
/// Freehand rotation, the photo cropped again, and Freehand rotation turning on ends the picker, each
/// told by the fact; a one-shot pick, never on itself, leaves Freehand rotation on.
#[test]
fn one_photo_mode_is_on_across_kinds() {
    let (path, mut driven, events) = rotated_with("photo-mode-kinds", BOTH);
    let cropped = values(&events).extent;
    let events = driven.run([on(FREEHAND_ROTATION, false)]);
    let uncropped = values(&events).extent;

    let events = driven.run([on(PhotoModeRef::ColourPicker, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(told(&events), [Some(COLOUR_PICKING)]);
    assert_eq!(values(&events).extent, cropped);
    assert!(driven.engine.pickers.on());

    let events = driven.run([on(FREEHAND_ROTATION, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Picker { reading: None, .. })),
        "{events:?}"
    );
    assert_eq!(told(&events), [Some(FREEHAND_ROTATING)]);
    assert_eq!(values(&events).extent, uncropped);
    assert!(!driven.engine.pickers.on());

    // A one-shot pick, never on itself, leaves Freehand rotation on.
    let mut events = driven.run([photo_mode(PhotoModeCommand::Once {
        mode: PhotoModeRef::Tool {
            tool: "exposure",
            mode: "exposure",
        },
        region: Region::Point([0.5, 0.5]),
        keys: PickKeys::default(),
        settings: vec![
            ("picker_target", ControlValue::Choice(1)),
            ("lightness", ControlValue::Number(50.0)),
        ],
        channel: None,
    })]);
    events.extend(driven.picked());
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(told(&events), []);
    assert_eq!(values(&events).extent, uncropped);
    assert_eq!(told(&driven.run([off()])), [None]);
    remove(&path);
}

/// Freehand rotation is taken with no photo open, and stays on across photos and through
/// another tool's change, Undo and Redo, and its own tool turned off and on: only `Off`
/// and another `On` end it.
#[test]
fn freehand_rotation_stays_on_across_photos_and_changes_to_the_edit() {
    let path = scratch("photo-mode-kept");
    let mut driven = Driven::new(BOTH);
    let events = driven.run([on(FREEHAND_ROTATION, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(told(&events), [Some(FREEHAND_ROTATING)]);

    driven.open(&path);
    let mut events = driven.run([rotate(2.0)]);
    events.extend(driven.settle());
    let uncropped = values(&events).extent;
    let events = driven.run([
        Command::SetControl {
            tool: "exposure".to_owned(),
            control: "exposure".to_owned(),
            value: ControlValue::Number(1.0),
            done: true,
        },
        Command::Undo,
        Command::Undo,
        Command::Redo,
        Command::Enable {
            tool: "rotate_and_perspective".to_owned(),
            on: false,
        },
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(kept(&events), "{events:?}");
    let events = driven.run([Command::Enable {
        tool: "rotate_and_perspective".to_owned(),
        on: true,
    }]);
    assert_eq!(values(&events).extent, uncropped);

    let mut events = driven.open(&path);
    events.extend(driven.settle());
    assert!(kept(&events), "{events:?}");
    assert_eq!(values(&events).extent, uncropped);
    let events = driven.run([Command::Close]);
    assert!(kept(&events), "{events:?}");
    assert_eq!(told(&driven.run([off()])), [None]);
    remove(&path);
}

/// A turn that panics loses the events it made, a `PhotoMode` among them: the session
/// tells the photo mode on again, Freehand rotation kept as the zoom is.
#[test]
fn a_panicked_turn_tells_the_photo_mode_on_again() {
    let (path, mut driven, _) = rotated("photo-mode-panic");
    driven.run([on(FREEHAND_ROTATION, false)]);
    let payload: Box<dyn std::any::Any + Send> = Box::new("a bug");
    let taken = driven.engine.applied;
    let events = driven.engine.recover(payload.as_ref(), taken);
    assert_eq!(told(&events), [Some(FREEHAND_ROTATING)]);
    remove(&path);
}

/// A picker still ends as another photo opens, which the fact tells.
#[test]
fn a_picker_ends_as_another_photo_opens() {
    let (path, mut driven, _) = rotated("photo-mode-picker-photo");
    let events = driven.run([on(PhotoModeRef::ColourPicker, false)]);
    assert_eq!(told(&events), [Some(COLOUR_PICKING)]);
    let events = driven.run([Command::Open(path.clone())]);
    assert_eq!(told(&events), [None]);
    driven.settle();
    remove(&path);
}

/// A picker's commands are refused for an Adjust photo mode (`NotPick`): its `On` with an
/// area, settings or a channel, a one-shot pick naming it, and a picker's moves while it
/// is on, which then stays on; with none on, a move still finds no picker.
#[test]
fn a_picker_s_commands_are_refused_for_an_adjust_photo_mode() {
    let (path, mut driven, _) = rotated("photo-mode-not-pick");
    let not_pick = |events: &[Event]| {
        failures(events)
            .iter()
            .all(|error| matches!(error, SessionError::NotPick))
            && failures(events).len() == 1
    };
    let refused = [
        on(FREEHAND_ROTATION, true),
        photo_mode(PhotoModeCommand::On {
            mode: FREEHAND_ROTATION,
            area: false,
            keys: PickKeys::default(),
            settings: vec![("chart", ControlValue::Bool(true))],
            channel: None,
        }),
        photo_mode(PhotoModeCommand::On {
            mode: FREEHAND_ROTATION,
            area: false,
            keys: PickKeys::default(),
            settings: Vec::new(),
            channel: Some("red"),
        }),
        photo_mode(PhotoModeCommand::Once {
            mode: FREEHAND_ROTATION,
            region: Region::Point([0.5, 0.5]),
            keys: PickKeys::default(),
            settings: Vec::new(),
            channel: None,
        }),
    ];
    for command in refused {
        let events = driven.run([command.clone()]);
        assert!(not_pick(&events), "{command:?}: {events:?}");
        assert_eq!(told(&events), [], "{command:?}");
    }
    let point = photo_mode(PhotoModeCommand::Point {
        at: [0.5, 0.5],
        done: true,
        keys: PickKeys::default(),
    });
    let events = driven.run([point.clone()]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NoPicker]),
        "{events:?}"
    );

    driven.run([on(FREEHAND_ROTATION, false)]);
    let moves = [
        point,
        photo_mode(PhotoModeCommand::Area {
            from: [0.2, 0.2],
            to: [0.8, 0.8],
            done: true,
            keys: PickKeys::default(),
        }),
        photo_mode(PhotoModeCommand::Switch),
        photo_mode(PhotoModeCommand::Reset),
    ];
    for command in moves {
        let events = driven.run([command.clone()]);
        assert!(not_pick(&events), "{command:?}: {events:?}");
        assert_eq!(told(&events), [], "{command:?}");
    }
    // The channel tab changing does nothing, as with no picker on, Freehand rotation staying on.
    let events = driven.run([photo_mode(PhotoModeCommand::Channel {
        channel: Some("red"),
    })]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(told(&events), []);
    let events = driven.run([photo_mode(PhotoModeCommand::Off)]);
    assert_eq!(told(&events), [None]);
    remove(&path);
}

/// Each tool's Adjust photo mode asks its operation for a view the operation's manifest
/// lists (`Manifest::photo_mode_views`), which `apertrust-tools`, depending on no operation
/// crate, cannot check.
#[test]
fn each_adjust_photo_mode_s_view_is_one_its_operation_lists() {
    let mut checked = 0;
    for tool in apertrust_tools::TOOLS {
        for adjust in tool.definition().adjust {
            let operation = OPERATIONS
                .iter()
                .find(|op| op.manifest().id == adjust.operation)
                .unwrap_or_else(|| panic!("{}: no {}", adjust.id, adjust.operation));
            if let Some(view) = adjust.view {
                assert!(
                    operation.manifest().photo_mode_views.contains(&view),
                    "{}: {view} is not {}'s",
                    adjust.id,
                    adjust.operation
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
}
