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

//! The Colour picker's picker through the session (decision 79; `docs/pickers.md`,
//! Tests): every command, its region kept on its part of the scene through every
//! orientation, its reading after the frame it measured and equal to the frame's own
//! statistics under it, the refusals, turning off, and a failure that leaves the frames;
//! and tool pickers: read at their operation, applied through their pick as a gesture,
//! turning their tool on and off with it, and in the raw stage per CFA colour.

use apertrust_color::WorkingProfile;
use apertrust_tools::processing::colour_balance::ColourBalance;
use apertrust_tools::processing::curves::{self, Curves};
use apertrust_tools::processing::orientation::Orientation;
use apertrust_tools::{End, Picker, PickerKind, Space};

use super::*;
use crate::picker::{DEFAULT_AREA, DEFAULT_POINT, pixels};

fn picker(command: PhotoModeCommand) -> Command {
    Command::PhotoMode(command)
}

fn on(area: bool) -> Command {
    picker(PhotoModeCommand::On {
        mode: PhotoModeRef::ColourPicker,
        area,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

/// `On` for [`Sample`]'s picker `id`, an area where it takes both.
fn on_tool(id: &'static str, area: bool) -> Command {
    on_picker("sample", id, area)
}

/// `On` for the picker `id` of `tool`.
fn on_picker(tool: &'static str, id: &'static str, area: bool) -> Command {
    picker(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool { tool, mode: id },
        area,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

fn point(at: [f32; 2]) -> Command {
    picker(PhotoModeCommand::Point {
        at,
        done: true,
        keys: PickKeys::default(),
    })
}

fn area(from: [f32; 2], to: [f32; 2]) -> Command {
    picker(PhotoModeCommand::Area {
        from,
        to,
        done: true,
        keys: PickKeys::default(),
    })
}

/// The `through` of the picker's end in `events`: a `Picker` with no reading.
fn end(events: &[Event]) -> Option<u64> {
    events.iter().find_map(|e| match e {
        Event::Picker {
            through,
            reading: None,
        } => Some(*through),
        _ => None,
    })
}

/// The pickers' events in `events`.
fn readings(events: &[Event]) -> Vec<&Option<PickerReading>> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Picker { reading, .. } => Some(reading),
            _ => None,
        })
        .collect()
}

impl Driven {
    /// The one reading that `commands` bring, measured on the frame shown.
    fn reading(&mut self, commands: impl IntoIterator<Item = Command>) -> PickerReading {
        let events = self.run(commands);
        assert!(failures(&events).is_empty(), "{events:?}");
        let picked = self.picked();
        match &picked[..] {
            [
                Event::Picker {
                    reading: Some(reading),
                    ..
                },
            ] => reading.clone(),
            _ => panic!("{events:?} then {picked:?}"),
        }
    }
}

/// darktable's statistics of the frame's `pixels`, of `size`, under `region`, in f64, as
/// the reading's `FrameReading` is made from them; `None` where the region misses it.
fn expected(pixels_: &[[f32; 4]], size: [u32; 2], region: Region) -> Option<FrameReading> {
    let [left, top, right, bottom] = pixels(region, size)?;
    let (mut sum, mut low, mut high) = ([0.0f64; 4], [f32::MAX; 4], [-f32::MAX; 4]);
    for y in top..bottom {
        for x in left..right {
            let v = pixels_[(y * size[0] + x) as usize];
            for c in 0..4 {
                sum[c] += f64::from(v[c]);
                low[c] = low[c].min(v[c]);
                high[c] = high[c].max(v[c]);
            }
        }
    }
    let count = f64::from((right - left) * (bottom - top));
    Some(FrameReading::of(&Stats {
        mean: sum.map(|s| (s / count) as f32),
        min: low,
        max: high,
    }))
}

/// Whether `read` is `want`, the means within float rounding, the rest exactly.
fn agrees(read: Option<FrameReading>, want: Option<FrameReading>) -> bool {
    match (read, want) {
        (None, None) => true,
        (Some(read), Some(want)) => {
            let near = |a: f32, b: f32, by: f32| (a - b).abs() <= by * b.abs().max(1.0);
            read.rgb[1..] == want.rgb[1..]
                && (0..3).all(|c| near(read.rgb[0][c], want.rgb[0][c], 1e-5))
                && (0..3).all(|s| (0..3).all(|c| near(read.lab[s][c], want.lab[s][c], 1e-3)))
        }
        _ => false,
    }
}

/// Whether two regions are the same within float rounding.
fn same(a: Region, b: Region) -> bool {
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    match (a, b) {
        (Region::Point(a), Region::Point(b)) => near(&a, &b),
        (Region::Area(a), Region::Area(b)) => near(&a, &b),
        _ => false,
    }
}

#[test]
fn every_command_measures_the_frame_shown_under_its_region() {
    let path = scratch("picker-commands");
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.open(&path);
    let (pixels_, _) = frame_pixels(&driven.gpu, &events);
    let size = [40, 30];
    let check = |driven: &mut Driven, commands: Vec<Command>, region: Region| {
        let reading = driven.reading(commands);
        assert!(same(reading.region, region), "{reading:?}");
        assert_eq!(reading.mode, PhotoModeRef::ColourPicker);
        // The frame shown, measured with no render, with every command so far.
        assert_eq!(reading.through, driven.engine.applied);
        let want = expected(&pixels_, size, reading.region);
        assert!(agrees(reading.frame, want), "{reading:?}, {want:?}");
    };

    // On, at darktable's default point; a point, then the default area by a switch.
    check(&mut driven, vec![on(false)], DEFAULT_POINT);
    check(
        &mut driven,
        vec![point([0.25, 0.5])],
        Region::Point([0.25, 0.5]),
    );
    check(
        &mut driven,
        vec![picker(PhotoModeCommand::Switch)],
        DEFAULT_AREA,
    );
    // An area by its corners in any order, then back to the last point.
    let moved = Region::Area([0.1, 0.2, 0.6, 0.7]);
    check(&mut driven, vec![area([0.6, 0.7], [0.1, 0.2])], moved);
    check(
        &mut driven,
        vec![picker(PhotoModeCommand::Switch)],
        Region::Point([0.25, 0.5]),
    );
    // A reset takes the kind measured back to its default, the other kind kept.
    check(
        &mut driven,
        vec![picker(PhotoModeCommand::Reset)],
        DEFAULT_POINT,
    );
    check(&mut driven, vec![picker(PhotoModeCommand::Switch)], moved);
    check(
        &mut driven,
        vec![picker(PhotoModeCommand::Reset)],
        DEFAULT_AREA,
    );
    // A reading that changes nothing a client shows is not sent again.
    let events = driven.run([picker(PhotoModeCommand::Reset)]);
    assert!(
        events.is_empty() && driven.picked().is_empty(),
        "{events:?}"
    );
    // Coordinates outside the photo are clamped to it.
    check(
        &mut driven,
        vec![area([-1.0, 0.5], [f32::NAN, 2.0])],
        Region::Area([0.0, 0.5, 0.0, 1.0]),
    );

    // Off, sent at once, its places kept for its next `On`, each kind at its last.
    check(
        &mut driven,
        vec![point([0.75, 0.25])],
        Region::Point([0.75, 0.25]),
    );
    let events = driven.run([picker(PhotoModeCommand::Off)]);
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert!(driven.picked().is_empty());
    check(
        &mut driven,
        vec![on(true)],
        Region::Area([0.0, 0.5, 0.0, 1.0]),
    );
    check(&mut driven, vec![on(false)], Region::Point([0.75, 0.25]));

    // A point on the photo's right edge falls in no pixel, as darktable's: no frame part.
    let reading = driven.reading([point([1.0, 0.5])]);
    assert_eq!(reading.frame, None);
    remove(&path);
}

#[test]
fn a_reading_follows_the_frame_it_measured() {
    let path = scratch("picker-frames");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.reading([on(true)]);
    // Each frame is measured as it renders, its reading picked up after it, never
    // waited for: before anything looks at the GPU, it has not arrived.
    for (i, value) in [0.2, 0.4, 0.6].into_iter().enumerate() {
        let events = driven.run([set("brightness", ControlValue::Number(value), i == 2)]);
        let through = frame_through(&events);
        assert!(readings(&events).is_empty(), "{events:?}");
        assert!(
            driven
                .engine
                .pickers
                .reducer
                .as_mut()
                .is_some_and(|reducer| reducer.awaits(|sampled| sampled.through == through))
        );
        let (pixels_, _) = frame_pixels(&driven.gpu, &events);
        let picked = driven.picked();
        let [
            Event::Picker {
                reading: Some(reading),
                ..
            },
        ] = &picked[..]
        else {
            panic!("{picked:?}");
        };
        assert_eq!(reading.through, through);
        let want = expected(&pixels_, [40, 30], reading.region);
        assert!(agrees(reading.frame, want), "{reading:?}");
    }
    remove(&path);

    // Through a session's thread, with no command after its frame: the frame, then its
    // reading.
    let path = scratch("picker-session");
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    open_live(&session, &wakes, &path);
    session.send(on(true));
    let sent = session.send(set("brightness", ControlValue::Number(0.3), true));
    let measured =
        |e: &Event| matches!(e, Event::Picker { reading: Some(r), .. } if r.through >= sent);
    let events = until(&session, &wakes, measured);
    let frame = events
        .iter()
        .position(|e| matches!(e, Event::Frame(frame) if frame.through == sent));
    let reading = events.iter().position(measured);
    assert!(
        matches!((frame, reading), (Some(frame), Some(reading)) if frame < reading),
        "{events:?}"
    );
    drop(session);
    remove(&path);
}

#[test]
fn on_is_refused_before_the_photo_is_live_and_a_move_with_no_picker_on() {
    let path = scratch("picker-refused");
    let mut driven = Driven::new(&[&Sample]);
    let refused = |events: &[Event]| match &failures(events)[..] {
        [error] => format!("{error:?}"),
        _ => panic!("{events:?}"),
    };
    // No photo, then one still opening.
    assert_eq!(refused(&driven.run([on(false)])), "NotLive");
    driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    assert_eq!(refused(&driven.run([on(false)])), "NotLive");
    driven.settle();
    // A picker no tool declares, and one of a tool the session lacks.
    assert_eq!(
        refused(&driven.run([on_tool("contrast", true)])),
        "UnknownPhotoMode"
    );
    assert_eq!(
        refused(&driven.run([on_picker("exposure", "exposure", true)])),
        "UnknownPhotoMode"
    );
    // Settings no picker of the tool reads.
    let unread = vec![("target", ControlValue::Number(50.0))];
    let mut tool = on_tool("brightness", true);
    if let Command::PhotoMode(PhotoModeCommand::On {
        settings: asked, ..
    }) = &mut tool
    {
        *asked = unread.clone();
    }
    assert_eq!(refused(&driven.run([tool])), "UnknownSetting(\"target\")");
    let settings = picker(PhotoModeCommand::Settings {
        tool: "sample",
        settings: unread,
    });
    assert_eq!(
        refused(&driven.run([settings])),
        "UnknownSetting(\"target\")"
    );
    // A move, a switch or a reset with no picker on; an `Off` changes nothing.
    for command in [
        point([0.5, 0.5]),
        area([0.1, 0.1], [0.2, 0.2]),
        picker(PhotoModeCommand::Switch),
        picker(PhotoModeCommand::Reset),
    ] {
        assert_eq!(refused(&driven.run([command])), "NoPicker");
    }
    assert!(driven.run([picker(PhotoModeCommand::Off)]).is_empty());
    assert!(driven.picked().is_empty());
    remove(&path);

    // On a photo open for viewing only, the Colour picker's picker measures.
    let path = scratch("picker-view-only");
    let newer = brightened("0.9.0").replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    std::fs::write(sidecar::path_for(&path), newer).unwrap();
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    assert!(matches!(opened.first(), Some(Event::Opened(photo)) if photo.view_only.is_some()));
    assert!(driven.reading([on(false)]).frame.is_some());
    // A tool's picker writes the edit: refused there, the Colour picker's left on.
    let events = driven.run([on_tool("brightness", true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::ViewOnly(_)]),
        "{events:?}"
    );
    assert!(driven.engine.pickers.on());
    remove(&path);
}

#[test]
fn the_picker_turns_off_as_another_photo_opens_and_its_readings_never_arrive() {
    let path = scratch("picker-photos");
    let other = scratch("picker-photos-other");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.reading([on(true), area([0.1, 0.1], [0.5, 0.5])]);
    // A frame measured, its reading on its way as another photo opens: off at once.
    driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    let events = driven.run([
        Command::Open(other.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    assert!(
        matches!(events.first(), Some(Event::Picker { reading: None, .. })),
        "{events:?}"
    );
    // Its end is through every command applied as it turned off: the open's own number,
    // the resize after it in the batch.
    assert_eq!(end(&events), Some(driven.engine.applied - 1));
    driven.settle();
    assert!(driven.picked().is_empty());
    // Its place is kept for the session, on the new photo too.
    let reading = driven.reading([on(true)]);
    assert!(same(reading.region, Region::Area([0.1, 0.1, 0.5, 0.5])));
    // And off again as the photo closes.
    let events = driven.run([Command::Close]);
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(end(&events), Some(driven.engine.applied));
    remove(&path);
    remove(&other);
}

/// darktable's flip bits for each of the Orientation tool's choices: the rows flipped,
/// the columns flipped, the axes swapped. None comes last, from transverse, so each choice
/// changes the photo.
const ORIENTATIONS: [(u32, u8); 8] = [
    (2, 1),
    (3, 2),
    (4, 3),
    (5, 4),
    (6, 5),
    (7, 6),
    (8, 7),
    (1, 0),
];

/// `region`, an area on the photo as it develops, as the orientation `bits` shows it.
fn oriented([left, top, right, bottom]: [f32; 4], bits: u8) -> Region {
    let [x0, x1] = if bits & 2 != 0 {
        [1.0 - right, 1.0 - left]
    } else {
        [left, right]
    };
    let [y0, y1] = if bits & 1 != 0 {
        [1.0 - bottom, 1.0 - top]
    } else {
        [top, bottom]
    };
    Region::Area(if bits & 4 != 0 {
        [y0, x0, y1, x1]
    } else {
        [x0, y0, x1, y1]
    })
}

#[test]
fn an_area_stays_on_its_part_of_the_scene_through_every_orientation() {
    let path = scratch("picker-orientation");
    let mut driven = Driven::new(&[&Sample, &Orientation]);
    driven.open(&path);
    let orient = |choice: u32| Command::SetControl {
        tool: "orientation".to_owned(),
        control: "transform".to_owned(),
        value: ControlValue::Choice(choice),
        done: true,
    };
    let scene = [0.1, 0.2, 0.4, 0.7];
    driven.run([orient(1)]);
    driven.reading([on(true), area([0.1, 0.2], [0.4, 0.7])]);
    for (choice, bits) in ORIENTATIONS {
        // Each turn renders a frame, measured under the area where it now lies.
        let events = driven.run([orient(choice)]);
        let (pixels_, through) = frame_pixels(&driven.gpu, &events);
        let Some(Event::Frame(frame)) = events.iter().find(|e| matches!(e, Event::Frame(_))) else {
            unreachable!()
        };
        let size = [frame.width, frame.height];
        let picked = driven.picked();
        let reading = match &picked[..] {
            [
                Event::Picker {
                    reading: Some(reading),
                    ..
                },
            ] => reading,
            _ => panic!("{picked:?}"),
        };
        assert_eq!(reading.through, through);
        assert!(
            same(reading.region, oriented(scene, bits)),
            "{choice}: {reading:?}"
        );
        let want = expected(&pixels_, size, reading.region);
        assert!(
            agrees(reading.frame, want),
            "{choice}: {reading:?}, {want:?}"
        );
    }
    // A point set on the turned photo maps back, so it lies at the same place of the
    // scene when the photo is upright again: turned clockwise, the scene's (x, y) shows
    // at (1 − y, x).
    driven.run([orient(6)]);
    driven.picked();
    let reading = driven.reading([point([0.75, 0.25])]);
    assert!(
        same(reading.region, Region::Point([0.75, 0.25])),
        "{reading:?}"
    );
    driven.run([orient(1)]);
    let picked = driven.picked();
    let [
        Event::Picker {
            reading: Some(reading),
            ..
        },
    ] = &picked[..]
    else {
        panic!("{picked:?}");
    };
    assert!(
        same(reading.region, Region::Point([0.25, 0.25])),
        "{reading:?}"
    );
    remove(&path);
}

#[test]
fn a_failure_of_the_pickers_is_reported_once_and_the_frames_go_on() {
    let path = scratch("picker-failed");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.reading([on(false)]);
    // A reduction the GPU refuses: a frame larger than its buffer.
    let small = driven.gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let mut events = Vec::new();
    driven.engine.sample(&small, [40, 30], &mut events);
    assert!(
        matches!(
            &events[..],
            [
                Event::Failed(SessionError::Pickers(_)),
                Event::Picker { reading: None, .. }
            ]
        ),
        "{events:?}"
    );
    assert_eq!(end(&events), Some(driven.engine.applied));
    // The frames go on, with nothing measured or reported; `On` is refused from then on.
    let events = driven.run([set("brightness", ControlValue::Number(0.4), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    frame_pixels(&driven.gpu, &events);
    assert!(driven.picked().is_empty());
    let events = driven.run([on(false)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Pickers(_)]),
        "{events:?}"
    );
    remove(&path);
}

/// The tool parts of the pickers' readings in `events`.
/// The tool parts of the pickers' readings in `events`, each once: a reading whose frame
/// part alone changed carries the tool part the one before it did.
fn tool_parts(events: &[Event]) -> Vec<&ToolReading> {
    let mut parts: Vec<&ToolReading> = readings(events)
        .into_iter()
        .filter_map(|reading| reading.as_ref()?.tool.as_ref())
        .collect();
    parts.dedup();
    parts
}

/// The tool part last sent in `events`.
fn latest(events: &[Event]) -> &ToolReading {
    let parts = tool_parts(events);
    parts
        .last()
        .copied()
        .unwrap_or_else(|| panic!("a tool part in {events:?}"))
}

/// The mean of the first three channels, [`Sample`]'s stand-in for luminance.
fn grey(stats: &Stats) -> f32 {
    (stats.mean[0] + stats.mean[1] + stats.mean[2]) / 3.0
}

fn number(values: &Values, tool: &str, id: &str) -> f32 {
    match control(values, tool, id).value {
        ControlValue::Number(number) => number,
        ref value => panic!("{value:?}"),
    }
}

fn moved(from: [f32; 2], to: [f32; 2], done: bool) -> Command {
    picker(PhotoModeCommand::Area {
        from,
        to,
        done,
        keys: PickKeys::default(),
    })
}

#[test]
fn a_tool_picker_applies_its_first_reading_and_each_move_never_an_edit_upstream() {
    let path = scratch("picker-tool");
    let mut driven = Driven::new(&[&Orientation, &Sample]);
    driven.open(&path);
    driven.writes();
    // On, with no edit: no frame, a sample-only render at exposure.
    let events = driven.run([on_tool("brightness", true)]);
    assert!(
        failures(&events).is_empty() && !events.iter().any(|e| matches!(e, Event::Frame(_))),
        "{events:?}"
    );
    let picked = driven.picked();
    // Its reading, then the change its pick makes and the frame; then the reading that
    // frame measured at exposure, sent and never applied. The frame's own parts come
    // between them as they arrive.
    let parts = tool_parts(&picked);
    let [part, again] = parts[..] else {
        panic!("{picked:?}");
    };
    let at = |which: &dyn Fn(&Event) -> bool| {
        (picked.iter().position(which)).unwrap_or_else(|| panic!("{picked:?}"))
    };
    let carries = |e: &Event, part: &ToolReading| matches!(e, Event::Picker { reading: Some(r), .. } if r.tool.as_ref() == Some(part));
    let order = [
        at(&|e| carries(e, part)),
        at(&|e| matches!(e, Event::Values(_))),
        at(&|e| matches!(e, Event::Frame(_))),
        at(&|e| carries(e, again)),
    ];
    assert!(order.is_sorted(), "{picked:?}");
    let changes = picked.iter().filter(|e| matches!(e, Event::Values(_)));
    assert_eq!(changes.count(), 1, "{picked:?}");
    let applied = values(&picked);
    let first = readings(&picked)[0].as_ref().expect("a reading");
    let brightness_picker = PhotoModeRef::Tool {
        tool: "sample",
        mode: "brightness",
    };
    assert_eq!(first.mode, brightness_picker);
    assert!(same(first.region, DEFAULT_AREA), "{first:?}");
    let output = part.output.expect("its output read");
    assert!(part.input.is_some());
    assert!(part.picked.is_some());
    let brightness = number(applied, "sample", "brightness");
    let expected = (0.18 / grey(&output)).log2();
    assert!(
        (brightness - expected).abs() < 1e-5,
        "{brightness} against {expected}"
    );
    // Exposure's output under the area is middle grey now; the panel still shows the pick.
    assert!(
        (grey(&again.output.unwrap()) / 0.18 - 1.0).abs() < 1e-3,
        "{again:?}"
    );
    assert_eq!(again.input, part.input);
    assert_eq!(again.picked, part.picked);
    // One completed change, saved.
    assert_eq!(written(&driven.writes()).len(), 1);

    // A move: the reading of the new area applied the same way.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    let picked = driven.picked();
    let moved_to = number(values(&picked), "sample", "brightness");
    let part = (tool_parts(&picked).into_iter())
        .find(|part| {
            part.output
                .is_some_and(|output| (grey(&output) / 0.18 - 1.0).abs() > 1e-3)
        })
        .expect("the moved area's reading");
    let expected = brightness + (0.18 / grey(&part.output.unwrap())).log2();
    assert!(
        (moved_to - expected).abs() < 1e-5,
        "{moved_to} against {expected}"
    );

    // A turn upstream moves what exposure reads under the area: measured and sent, never
    // applied, so the pick never feeds on its own write.
    let events = driven.run([Command::SetControl {
        tool: "orientation".to_owned(),
        control: "transform".to_owned(),
        value: ControlValue::Choice(6),
        done: true,
    }]);
    assert!(driven.engine.pickers.on());
    let picked = driven.picked();
    assert!(
        !picked.is_empty()
            && picked.iter().all(|e| matches!(
                e,
                Event::Picker {
                    reading: Some(_),
                    ..
                }
            )),
        "{events:?} then {picked:?}"
    );
    assert_ne!(latest(&picked).output, part.output);
    assert_eq!(number(values(&events), "sample", "brightness"), moved_to);
    remove(&path);
}

#[test]
fn a_sample_only_reading_is_the_one_a_render_measures() {
    let path = scratch("picker-sample-only");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    // `show` reads exposure's input and output and writes nothing: its first reading,
    // from a sample-only render.
    driven.run([on_tool("show", false)]);
    let picked = driven.picked();
    let first = latest(&picked);
    let (input, output) = (first.input.unwrap(), first.output.unwrap());
    // A change to the tool, which keeps `show` on: the render measures at exposure.
    driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(driven.engine.pickers.on());
    let picked = driven.picked();
    let brighter = latest(&picked);
    assert_eq!(bits(&brighter.input.unwrap()), bits(&input));
    assert_ne!(bits(&brighter.output.unwrap()), bits(&output));
    // Back where it was: the render's reading is the sample-only one, bit for bit.
    driven.run([set("brightness", ControlValue::Number(0.0), true)]);
    let picked = driven.picked();
    let back = latest(&picked);
    assert_eq!(bits(&back.output.unwrap()), bits(&output));
    // Moves away and back, each a sample-only render from the edit cache, give the
    // render's values for the same box.
    driven.run([point([0.3, 0.6])]);
    driven.picked();
    driven.run([point([0.5, 0.5])]);
    let picked = driven.picked();
    let moved_back = latest(&picked);
    assert_eq!(bits(&moved_back.input.unwrap()), bits(&input));
    assert_eq!(bits(&moved_back.output.unwrap()), bits(&output));
    remove(&path);
}

#[test]
fn a_drag_is_one_change_completed_by_its_release_or_by_turning_off() {
    let path = scratch("picker-drag");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    // A drag's steps are applied, the edit not saved until the release.
    for to in [[0.3, 0.3], [0.4, 0.5]] {
        driven.run([moved([0.1, 0.1], to, false)]);
        let picked = driven.picked();
        assert!(
            picked.iter().any(|e| matches!(e, Event::Values(_))),
            "{picked:?}"
        );
        assert!(driven.writes().is_empty());
    }
    // A release where the drag left the area: nothing more to read, the change complete.
    let events = driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    assert!(driven.picked().is_empty(), "{events:?}");
    assert_eq!(written(&driven.writes()).len(), 1);
    // A step, then the picker off: the change it began is complete.
    driven.run([moved([0.2, 0.2], [0.6, 0.6], false)]);
    driven.picked();
    assert!(driven.writes().is_empty());
    let events = driven.run([picker(PhotoModeCommand::Off)]);
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(written(&driven.writes()).len(), 1);
    remove(&path);
}

#[test]
fn a_tool_picker_turns_its_tool_on_and_off_as_the_tool_changes_unless_it_keeps() {
    let path = scratch("picker-switched");
    let mut driven = Driven::new(&[&Sample, &ColourBalance]);
    driven.open(&path);
    driven.writes();
    let enabled = |values: &Values| {
        (values.tools.iter())
            .find(|m| m.tool == "colour_balance")
            .is_some_and(|m| m.enabled)
    };
    // Colour balance, switched and off: its picker turns it on, a change of its own.
    let events = driven.run([on_picker("colour_balance", "global_hue", true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(enabled(values(&events)));
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert_eq!(written(&driven.writes()).len(), 1);
    // Its operation's input read; its pick writes the wheel's hue and chroma.
    let picked = driven.picked();
    let parts = tool_parts(&picked);
    assert!(
        matches!(parts[..], [part] if part.input.is_some() && part.output.is_none()),
        "{picked:?}"
    );
    assert!(picked.iter().any(|e| matches!(e, Event::Values(_))));
    // A change to its tool turns it off, as darktable's `gui_changed` does.
    let events = driven.run([Command::ResetTool {
        tool: "colour_balance".to_owned(),
    }]);
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    // Its end is through the reset, so a client knows it answers its `On`.
    assert_eq!(end(&events), Some(driven.engine.applied));
    // A change to another tool leaves it on; Sample's `show`, darktable's keep-active,
    // stays on through its own tool's.
    driven.run([on_tool("show", true)]);
    driven.picked();
    let events = driven.run([
        Command::ResetTool {
            tool: "colour_balance".to_owned(),
        },
        set("grain", ControlValue::Number(20.0), true),
    ]);
    assert!(
        readings(&events).is_empty() && driven.engine.pickers.on(),
        "{events:?}"
    );
    // `spread` does not keep: off as its tool changes.
    driven.run([on_tool("spread", true)]);
    driven.picked();
    let events = driven.run([set("grain", ControlValue::Number(30.0), true)]);
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(end(&events), Some(driven.engine.applied));
    // So does its tool's values set whole, as a preset sets them.
    driven.run([on_tool("spread", true)]);
    driven.picked();
    let events = driven.run([Command::SetTool {
        tool: "sample".to_owned(),
        values: ToolValues::new(),
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(end(&events), Some(driven.engine.applied));
    // `Off` ends it through itself.
    driven.run([on_tool("show", true)]);
    driven.picked();
    let events = driven.run([picker(PhotoModeCommand::Off)]);
    assert_eq!(end(&events), Some(driven.engine.applied));
    remove(&path);
}

/// A `Step` of `commands`, as a style sends its tools.
fn style(commands: Vec<Command>) -> Command {
    Command::Step {
        source: StepSource::Style,
        note: Some(Note::Text("Warm film".to_owned())),
        commands,
    }
}

/// A `Step`'s commands turn a tool's picker off as they would on their own: its tool's
/// values set whole, or its reset, end it through the `Step`.
#[test]
fn a_step_turns_off_the_picker_of_a_tool_its_commands_change() {
    let path = scratch("picker-step");
    let mut driven = Driven::new(&[&Sample, &ColourBalance]);
    driven.open(&path);
    driven.writes();
    driven.run([on_tool("spread", true)]);
    driven.picked();
    let events = driven.run([style(vec![Command::SetTool {
        tool: "sample".to_owned(),
        values: ToolValues::new(),
    }])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(end(&events), Some(driven.engine.applied));
    assert!(!driven.engine.pickers.on());
    // A tool's reset inside a `Step` too.
    driven.run([on_picker("colour_balance", "global_hue", true)]);
    driven.picked();
    let events = driven.run([style(vec![Command::ResetTool {
        tool: "colour_balance".to_owned(),
    }])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(end(&events), Some(driven.engine.applied));
    assert!(!driven.engine.pickers.on());
    remove(&path);
}

/// A `Step` on two tools ends only a picker that does not keep: Sample's `show`,
/// darktable's keep-active, stays on through it, Colour balance's picker does not.
#[test]
fn a_step_on_two_tools_leaves_a_keeping_picker_on() {
    let path = scratch("picker-step-keeps");
    let mut driven = Driven::new(&[&Sample, &ColourBalance]);
    driven.open(&path);
    driven.writes();
    let both = |strength| {
        style(vec![
            set("grain", ControlValue::Number(strength), true),
            Command::ResetTool {
                tool: "colour_balance".to_owned(),
            },
        ])
    };
    driven.run([on_tool("show", true)]);
    driven.picked();
    let events = driven.run([both(20.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        readings(&events).is_empty() && driven.engine.pickers.on(),
        "{events:?}"
    );
    driven.run([on_picker("colour_balance", "global_hue", true)]);
    driven.picked();
    let events = driven.run([both(30.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(end(&events), Some(driven.engine.applied));
    remove(&path);
}

/// Undo, Redo and a move through the history turn a tool's picker off where they change
/// its tool, as darktable's `gui_update` does, and leave it on where they change another
/// tool alone; a keep-active picker stays on through its own tool's.
#[test]
fn a_move_through_the_history_turns_off_the_picker_of_the_tool_it_changes() {
    let path = scratch("picker-history");
    let mut driven = Driven::new(&[&Sample, &ColourBalance]);
    driven.open(&path);
    driven.writes();
    driven.run([set("grain", ControlValue::Number(20.0), true)]);
    driven.run([set("grain", ControlValue::Number(30.0), true)]);
    // Colour balance's picker on: Undo takes back Sample's change alone.
    driven.run([on_picker("colour_balance", "global_hue", true)]);
    driven.picked();
    driven.run([set("grain", ControlValue::Number(40.0), true)]);
    let events = driven.run([Command::Undo]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        readings(&events).is_empty() && driven.engine.pickers.on(),
        "{events:?}"
    );
    // Sample's own: Undo changes its tool and turns it off, through the Undo.
    driven.run([on_tool("spread", true)]);
    driven.picked();
    let events = driven.run([Command::Undo]);
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert_eq!(end(&events), Some(driven.engine.applied));
    // And so does Redo.
    driven.run([on_tool("spread", true)]);
    driven.picked();
    let events = driven.run([Command::Redo]);
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    // `show` keeps: on through Undo.
    driven.run([on_tool("show", true)]);
    driven.picked();
    let events = driven.run([Command::Undo]);
    assert!(
        readings(&events).is_empty() && driven.engine.pickers.on(),
        "{events:?}"
    );
    remove(&path);
}

/// A style or copied edit applied turns a tool's picker off only where it changes that
/// tool: one that sets its tool's values as they are leaves the picker on.
#[test]
fn an_applied_edit_turns_off_a_picker_only_where_it_changes_the_tool() {
    let path = scratch("picker-applied-edit");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.writes();
    driven.run([set("grain", ControlValue::Number(20.0), true)]);
    let sample = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        open.edit.tool("sample").cloned().unwrap()
    };
    let applied = |values: ToolValues| Command::ApplyEdit {
        from: PathBuf::from("/photos/IMG_2041.ARW"),
        tools: vec![("sample".to_owned(), values)],
        photos: Vec::new(),
    };
    driven.run([on_tool("spread", true)]);
    driven.picked();
    // Its tool's values as they are: no change, the picker stays on.
    let same = sample(&driven);
    let events = driven.run([applied(same.clone())]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        readings(&events).is_empty() && driven.engine.pickers.on(),
        "{events:?}"
    );
    // Its tool changed: the picker turns off.
    driven.run([set("grain", ControlValue::Number(30.0), true)]);
    driven.run([on_tool("spread", true)]);
    driven.picked();
    let events = driven.run([applied(same)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert!(!driven.engine.pickers.on());
    remove(&path);
}

#[test]
fn a_pick_reads_the_channel_and_keys_shown_as_it_reads() {
    let path = scratch("picker-channel");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let grain = |events: &[Event]| number(values(events), "sample", "grain");
    let spread = |part: &ToolReading, c: usize| {
        let input = part.input.unwrap();
        100.0 * (input.max[c] - input.min[c])
    };
    // `spread` with the red channel shown: red's spread, denoised, in percent.
    let mut on = on_tool("spread", true);
    if let Command::PhotoMode(PhotoModeCommand::On { channel, .. }) = &mut on {
        *channel = Some("red");
    }
    driven.run([on]);
    let picked = driven.picked();
    let part = latest(&picked);
    assert_eq!(grain(&picked), spread(part, 0).clamp(0.0, 100.0));
    // Another channel shown changes nothing, until the next reading applied.
    let events = driven.run([picker(PhotoModeCommand::Channel {
        channel: Some("blue"),
    })]);
    assert!(
        events.is_empty() && driven.picked().is_empty(),
        "{events:?}"
    );
    let keys = PickKeys {
        command: false,
        shift: true,
    };
    driven.run([picker(PhotoModeCommand::Area {
        from: [0.2, 0.2],
        to: [0.7, 0.7],
        done: true,
        keys,
    })]);
    let picked = driven.picked();
    let part = latest(&picked);
    assert_eq!(grain(&picked), spread(part, 2).clamp(0.0, 100.0));
    // With Shift held, coarse grain.
    assert_eq!(
        control(values(&picked), "sample", "size").value,
        ControlValue::Choice(2)
    );
    // No settings: kept, and nothing applied, since no picker of Sample reads one.
    let events = driven.run([picker(PhotoModeCommand::Settings {
        tool: "sample",
        settings: Vec::new(),
    })]);
    assert!(events.is_empty(), "{events:?}");
    remove(&path);
}

/// A picker reads at its instance's place whether or not that instance runs (decision
/// 140): at its own index where it runs, else at the next operation's, the input there
/// its input; past the last where nothing follows; nowhere where no instance runs.
#[test]
fn a_picker_reads_at_its_instance_s_place_whether_or_not_it_runs() {
    let planned = [("colorin", 0), ("rgbcurve", 0), ("rgbcurve", 2), ("agx", 0)];
    let place = |operation, number| {
        crate::session::pickers::place(planned.iter().copied(), operation, number, None)
    };
    assert_eq!(place("rgbcurve", 0), Some(1));
    // Instance 1 does not run: read at instance 2's input, which is its own.
    assert_eq!(place("rgbcurve", 1), Some(2));
    assert_eq!(place("rgbcurve", 2), Some(2));
    // Instance 3 would run after 2: agx's input.
    assert_eq!(place("rgbcurve", 3), Some(3));
    assert_eq!(place("agx", 1), Some(4));
    assert_eq!(place("exposure", 0), None);
}

/// A tool that plans none of its operation at its defaults (Levels', decision 150) reads
/// where the operation would run, given the order of the operations: the input of the first
/// planned one after it, past the last where none follows; the same where an instance runs.
#[test]
fn a_picker_reads_where_its_operation_would_run_when_none_of_it_does() {
    let planned = [("colorin", 0), ("rgbcurve", 0), ("agx", 0), ("colorout", 0)];
    let order = [
        "colorin",
        "rgbcurve",
        "rgblevels",
        "agx",
        "colorout",
        "gamma",
    ];
    let place = |operation, number, order| {
        crate::session::pickers::place(planned.iter().copied(), operation, number, order)
    };
    // After rgbcurve, before agx.
    assert_eq!(place("rgblevels", 0, Some(&order)), Some(2));
    assert_eq!(place("rgblevels", 1, Some(&order)), Some(2));
    // Without the order, as every other tool's: nowhere.
    assert_eq!(place("rgblevels", 0, None), None);
    // Before the first, past the last, and an operation the order does not know.
    assert_eq!(place("colorin", 1, Some(&order)), Some(1));
    assert_eq!(place("gamma", 0, Some(&order)), Some(4));
    assert_eq!(place("exposure", 0, Some(&order)), None);
    // One that runs reads at its own place, with or without the order.
    assert_eq!(place("rgbcurve", 0, Some(&order)), Some(1));
    assert_eq!(place("rgbcurve", 1, Some(&order)), Some(2));
}

/// `On` for Curves' Area on the tab `tab`.
fn on_curves(tab: &'static str) -> Command {
    picker(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "curves",
            mode: "area",
        },
        area: true,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: Some(tab),
    })
}

/// Curves' pickers read on each tab at that tab's instance (decision 140), whether or not
/// it runs: Luma at instance 0's input, RGB after Luma's curve, Red, Green and Blue after
/// RGB's; Luma's and RGB's tone the luminance, the others their channel,
/// each marked on its tab's curve.
#[test]
fn curves_pickers_read_each_tab_at_its_instance_in_its_tone() {
    static TOOLS: [&dyn ProcessingTool; 1] = [&Curves];
    let path = scratch("picker-curves");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let read = |driven: &mut Driven, tab: &'static str| {
        let events = driven.run([on_curves(tab)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let picked = driven.picked();
        latest(&picked).clone()
    };
    let luminance = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1];
    let dot = |w: [f32; 3], m: [f32; 4]| w[0] * m[0] + w[1] * m[1] + w[2] * m[2];
    let close = |a: f32, b: f32| (a - b).abs() <= 1e-4 * b.abs().max(1.0);
    let luma = read(&mut driven, "luma");
    let input = luma.input.unwrap();
    assert!(
        close(input.mean[3], dot(luminance, input.mean)),
        "{input:?}"
    );
    let mark = luma.picked.as_ref().and_then(|shown| shown.curve).unwrap();
    assert_eq!(
        (mark.curve, mark.mean),
        ("luma", input.mean[3].clamp(0.0, 1.0))
    );
    // Straight, RGB's instance does not run, and its tab reads where it would: Luma's
    // output, which is its input while Luma's curve is straight.
    let rgb = read(&mut driven, "rgb").input.unwrap();
    assert!(close(rgb.mean[3], dot(luminance, rgb.mean)), "{rgb:?}");
    assert!((0..3).all(|c| close(rgb.mean[c], input.mean[c])), "{rgb:?}");
    // Luma's curve bent, RGB's tab reads after it. The photo's values reach past 1, where
    // the curve is extrapolated, so the reading moves, either way.
    let bent = || ControlValue::Points(vec![[0.0, 0.0], [0.25, 0.6], [1.0, 1.0]]);
    driven.run([Command::SetControl {
        tool: "curves".to_owned(),
        control: "luma".to_owned(),
        value: bent(),
        done: true,
    }]);
    let rgb = read(&mut driven, "rgb").input.unwrap();
    let moved = |a: Stats, b: Stats, c: usize| (a.mean[c] - b.mean[c]).abs() > 1e-3;
    assert!((0..3).all(|c| moved(rgb, input, c)), "{rgb:?} {input:?}");
    // RGB's curve bent too, Red, Green and Blue's tabs read after it, each its channel.
    driven.run([Command::SetControl {
        tool: "curves".to_owned(),
        control: "rgb".to_owned(),
        value: bent(),
        done: true,
    }]);
    for (c, tab) in ["red", "green", "blue"].into_iter().enumerate() {
        let part = read(&mut driven, tab);
        let channels = part.input.unwrap();
        assert!(moved(channels, rgb, c), "{tab}: {channels:?} {rgb:?}");
        let mark = part.picked.as_ref().and_then(|shown| shown.curve).unwrap();
        assert_eq!(mark.curve, tab);
        assert_eq!(mark.mean, channels.mean[c].clamp(0.0, 1.0), "{tab}");
    }
    // Luma's tab still reads before every curve.
    let again = read(&mut driven, "luma").input.unwrap();
    assert!(
        (0..4).all(|c| close(again.mean[c], input.mean[c])),
        "{again:?}"
    );
    remove(&path);
}

/// On Final tones each tab's picker reads at its instance where it runs, right after the
/// tone mapper (decision 151): Luma's at AgX's output rather than the light AgX reads, and
/// RGB's, its instance not running, where it would, Luma's straight output there.
#[test]
fn curves_pickers_read_where_works_on_places_the_instances() {
    static TOOLS: [&dyn ProcessingTool; 1] = [&Curves];
    let path = scratch("picker-curves-final-tones");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let read = |driven: &mut Driven, tab: &'static str| {
        let events = driven.run([on_curves(tab)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        latest(&driven.picked()).input.unwrap()
    };
    let captured = read(&mut driven, "luma");
    let events = driven.run([Command::SetControl {
        tool: "curves".to_owned(),
        control: "works_on".to_owned(),
        value: ControlValue::Choice(curves::FINAL_TONES),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let finished = read(&mut driven, "luma");
    let moved = |a: Stats, b: Stats, c: usize| (a.mean[c] - b.mean[c]).abs() > 1e-3;
    assert!(
        (0..3).all(|c| moved(finished, captured, c)),
        "{finished:?} {captured:?}"
    );
    let close = |a: f32, b: f32| (a - b).abs() <= 1e-4 * b.abs().max(1.0);
    let rgb = read(&mut driven, "rgb");
    assert!(
        (0..3).all(|c| close(rgb.mean[c], finished.mean[c])),
        "{rgb:?} {finished:?}"
    );
    remove(&path);
}

/// A reading still on its way as the tab changes read the tab before: it is dropped and
/// read again at the new tab's instance, in its tone, so Luma's reading never lands in
/// RGB's curve.
#[test]
fn a_reading_on_its_way_as_the_tab_changes_is_read_again_on_the_new_tab() {
    static TOOLS: [&dyn ProcessingTool; 1] = [&Curves];
    let path = scratch("picker-curves-tab-change");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    driven.run([on_curves("luma")]);
    driven.picked();
    let curve = |driven: &Driven, id: &str| {
        let open = driven.engine.open.as_ref().unwrap();
        let curves = open.edit.tool("curves").unwrap();
        curves.get(id).cloned()
    };
    let luma = curve(&driven, "luma");
    // A step on Luma, its reading on its way as RGB's tab is shown.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    driven.run([picker(PhotoModeCommand::Channel {
        channel: Some("rgb"),
    })]);
    let picked = driven.picked();
    let part = latest(&picked);
    assert_eq!(
        part.picked
            .as_ref()
            .and_then(|shown| shown.curve)
            .unwrap()
            .curve,
        "rgb"
    );
    // The area's tone on RGB, the luminance as on Luma, not the mean of the three. Luma's
    // curve stays straight, so both tabs read the same channels.
    let input = part.input.unwrap();
    let dot = |w: [f32; 3], m: [f32; 4]| w[0] * m[0] + w[1] * m[1] + w[2] * m[2];
    let close = |a: f32, b: f32| (a - b).abs() <= 1e-4 * b.abs().max(1.0);
    let luminance = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1];
    let (rgb_tone, mean) = (dot(luminance, input.mean), dot([1.0 / 3.0; 3], input.mean));
    assert!(!close(rgb_tone, mean), "{input:?}");
    // RGB's curve has one point, at the luminance, none at the mean; Luma's is as it was
    // before the step.
    let Some(ControlValue::Points(rgb)) = curve(&driven, "rgb") else {
        panic!("RGB's curve");
    };
    let inner: Vec<_> = rgb.iter().filter(|p| p[0] > 0.0 && p[0] < 1.0).collect();
    assert!(
        matches!(inner[..], [p] if close(p[0], rgb_tone)),
        "{rgb:?}: luminance {rgb_tone}, mean {mean}"
    );
    assert_eq!(curve(&driven, "luma"), luma);
    remove(&path);
}

/// A tool with one area picker on temperature's input, the mosaic, as White balance's
/// `spot` reads it, which writes nothing: its one control is temperature's red
/// coefficient, which it owns and binds to nothing.
struct Spot;

static SPOT: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "spot",
        &[Tab {
            id: None,
            rows: &[Row::Slider(Slider::new("red").end(End::Picker("red")))],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &[Control {
        id: "red",
        kind: ControlKind::Number {
            min: 0.0,
            max: 8.0,
            step: 0.01,
            default: 1.0,
        },
        unit: None,
        unported: false,
    }],
    preset_rows: &[],
    views: &[],
    pickers: &[Picker {
        id: "red",
        operation: "temperature",
        kind: PickerKind::Area,
        denoise: false,
        output: false,
        space: Space::Operation,
        keep: false,
        writes: &[],
        settings: &[],
        words_by: None,
        once: None,
        icon: None,
    }],
    facts: None,
};

static SPOT_OWNS: [Owned; 1] = [Owned::new("temperature", "red")];

impl ProcessingTool for Spot {
    fn definition(&self) -> &'static ProcessingDefinition {
        &SPOT
    }

    fn owns(&self) -> &'static [Owned] {
        &SPOT_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// [`Spot`] with a point picker, as RGB levels' take a point alone.
struct Dot;

static DOT: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing("dot", SPOT.tool.tabs),
    pickers: &[Picker {
        kind: PickerKind::Point,
        ..SPOT.pickers[0]
    }],
    ..SPOT
};

impl ProcessingTool for Dot {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DOT
    }

    fn owns(&self) -> &'static [Owned] {
        &SPOT_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// The one failure in `events`, as its variant prints.
fn refused(events: &[Event]) -> String {
    match &failures(events)[..] {
        [error] => format!("{error:?}"),
        _ => panic!("{events:?}"),
    }
}

/// Whether `events` hold a reading, a change of the values or a step.
fn changed(events: &[Event]) -> bool {
    (events.iter()).any(|e| {
        matches!(
            e,
            Event::Picker { .. } | Event::Values(_) | Event::History(_)
        )
    })
}

/// A tool's picker that takes one kind keeps it (decision 105): with the area picker on,
/// `Switch` and a `Point` are refused as `OneKind`, nothing read, changed or stepped, the
/// picker on at its area; a drag under way goes on, one step; with none on, `Switch` is
/// still `NoPicker`.
#[test]
fn an_area_picker_refuses_a_switch_and_a_point() {
    let path = scratch("picker-one-kind-area");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    assert_eq!(
        refused(&driven.run([picker(PhotoModeCommand::Switch)])),
        "NoPicker"
    );
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    driven.picked();
    driven.writes();
    for command in [picker(PhotoModeCommand::Switch), point([0.5, 0.5])] {
        let events = driven.run([command]);
        assert_eq!(refused(&events), "OneKind { takes: Area }");
        assert!(!changed(&events), "{events:?}");
        assert!(driven.picked().is_empty());
        assert!(driven.engine.pickers.on());
    }
    assert!(written(&driven.writes()).is_empty());
    // On again, it starts where it was: the area.
    driven.run([on_tool("brightness", true)]);
    let picked = driven.picked();
    let reading = readings(&picked)[0].as_ref().expect("a reading");
    assert!(
        same(reading.region, Region::Area([0.1, 0.1, 0.4, 0.5])),
        "{reading:?}"
    );

    // A switch refused mid-drag: the drag goes on, and its release is one step.
    driven.writes();
    let before = sources(&driven).len();
    driven.run([moved([0.2, 0.2], [0.5, 0.5], false)]);
    driven.picked();
    assert_eq!(
        refused(&driven.run([picker(PhotoModeCommand::Switch)])),
        "OneKind { takes: Area }"
    );
    driven.run([moved([0.2, 0.2], [0.6, 0.6], false)]);
    assert!(changed(&driven.picked()));
    driven.run([moved([0.2, 0.2], [0.6, 0.6], true)]);
    driven.picked();
    assert_eq!(written(&driven.writes()).len(), 1);
    assert_eq!(sources(&driven).len(), before + 1);
    remove(&path);
}

/// A point picker refuses an area and a switch; a picker that takes both kinds, a tool's
/// and the Colour picker's, still switches, reading the other kind.
#[test]
fn a_point_picker_refuses_an_area_and_both_kinds_still_switch() {
    let path = scratch("picker-one-kind-point");
    let mut driven = Driven::new(&[&Dot]);
    driven.open(&path);
    driven.run([on_picker("dot", "red", false)]);
    driven.picked();
    for command in [
        area([0.1, 0.1], [0.4, 0.5]),
        picker(PhotoModeCommand::Switch),
    ] {
        let events = driven.run([command]);
        assert_eq!(refused(&events), "OneKind { takes: Point }");
        assert!(!changed(&events), "{events:?}");
        assert!(driven.picked().is_empty());
    }
    remove(&path);

    let path = scratch("picker-both-kinds");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("spread", true)]);
    driven.picked();
    let events = driven.run([picker(PhotoModeCommand::Switch)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    let reading = readings(&picked)[0].as_ref().expect("a reading");
    assert!(matches!(reading.region, Region::Point(_)), "{reading:?}");
    assert!(reading.tool.is_some(), "{reading:?}");
    driven.reading([on(true)]);
    let reading = driven.reading([picker(PhotoModeCommand::Switch)]);
    assert!(matches!(reading.region, Region::Point(_)), "{reading:?}");
    remove(&path);
}

/// `OneKind` names the kind the picker takes.
#[test]
fn one_kind_says_which_kind_the_picker_takes() {
    let words = |takes| SessionError::OneKind { takes }.to_string();
    assert_eq!(
        words(PickerKind::Area),
        "the colour picker takes only an area"
    );
    assert_eq!(
        words(PickerKind::Point),
        "the colour picker takes only a point"
    );
}

#[test]
fn a_picker_in_the_raw_stage_reads_the_mosaic_per_cfa_colour() {
    let path = scratch("picker-mosaic");
    let mut driven = Driven::new(&[&Spot]);
    driven.open(&path);
    driven.run([on_picker("spot", "red", true)]);
    let picked = driven.picked();
    let input = latest(&picked).input.expect("its input read");
    // darktable's box of the default area on the 84 × 62 developed image, [1, 82) by
    // [1, 60), lies on the sensor from the declared area's corner, (6, 4): the
    // photosites [7, 88) by [5, 64) of the synthetic mosaic, prepared as value / 4000.
    let mosaic = testing::mosaic();
    let (mut sum, mut count) = ([0.0f64; 4], [0u32; 4]);
    let (mut low, mut high) = ([f32::MAX; 4], [-f32::MAX; 4]);
    for y in 5..64u32 {
        for x in 7..88u32 {
            let c = [0, 1, 1, 2][((y % 2) * 2 + x % 2) as usize];
            let v = f32::from(mosaic[(y * 96 + x) as usize]) / 4000.0;
            sum[c] += f64::from(v);
            count[c] += 1;
            low[c] = low[c].min(v);
            high[c] = high[c].max(v);
        }
    }
    for c in 0..3 {
        let mean = sum[c] / f64::from(count[c]);
        assert!(
            (f64::from(input.mean[c]) - mean).abs() < 1e-5,
            "{c}: {input:?}"
        );
        assert!((input.min[c] - low[c]).abs() < 1e-6, "{c}: {input:?}");
        assert!((input.max[c] - high[c]).abs() < 1e-6, "{c}: {input:?}");
    }
    // No photosite of a fourth colour: darktable's empty channel.
    assert_eq!(
        (input.mean[3], input.min[3], input.max[3]),
        (0.0, f32::MAX, -f32::MAX)
    );
    // A move reruns rawprepare, with no frame, and reads the new box.
    let events = driven.run([moved([0.5, 0.5], [0.6, 0.6], true)]);
    assert!(
        !events.iter().any(|e| matches!(e, Event::Frame(_))),
        "{events:?}"
    );
    let picked = driven.picked();
    let moved = latest(&picked).input.expect("its input read");
    assert!(moved.mean[0] > input.mean[0], "{picked:?}");
    remove(&path);
}

/// The moved area's budgets (`docs/pickers.md`, Cost): with the 7R V's 61 MP raw open at
/// 2400×1600, each of 50 moves of an area, after 10 to warm up, from its command to its
/// reading at the operation picked up as the thread picks it up, polling as it does:
/// Exposure's picker after the downscale, its operation the edited instance, and a picker
/// on temperature's input in the raw stage, as White balance's reads it.
#[test]
#[ignore = "a measurement with the raw.pixls.us corpus: cargo test --release -p \
            apertrust-engine --lib -- moved_area --ignored --nocapture"]
fn a_moved_area_s_reading_at_its_operation_on_the_7r_v() {
    use apertrust_tools::processing::exposure::Exposure;

    let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    );
    let raw = corpus.join("Sony/ILCE-7RM5/7RM5-LosslessCompressedLarge.ARW");
    let path = scratch("picker-budget").with_extension("ARW");
    std::fs::hard_link(&raw, &path)
        .or_else(|_| std::fs::copy(&raw, &path).map(|_| ()))
        .expect("the corpus raw");
    let cases: [(&str, &'static [&'static dyn ProcessingTool], &str, &str); 2] = [
        (
            "exposure, after the downscale",
            &[&Exposure],
            "exposure",
            "exposure",
        ),
        ("temperature, in the raw stage", &[&Spot], "spot", "red"),
    ];
    for (name, tools, tool, id) in cases {
        let mut driven = Driven::new(tools);
        driven.engine.load = open::files();
        let mut opened = driven.run([
            Command::Open(path.clone()),
            Command::Resize {
                width: 2400,
                height: 1600,
            },
        ]);
        opened.extend(driven.settle());
        let photo = opened.iter().find_map(|e| match e {
            Event::Opened(photo) => Some((photo.width, photo.height)),
            _ => None,
        });
        assert_eq!(photo, Some((9504, 6336)), "{opened:?}");
        driven.run([on_picker(tool, id, true)]);
        driven.picked();
        let mut latencies = Vec::new();
        for run in 0..60u32 {
            // Never the default area the picker started at, which would move nothing.
            let at = 0.021 + 0.001 * (run % 30) as f32;
            let start = Instant::now();
            driven.run([moved([at, at], [1.0 - at, 1.0 - at], true)]);
            let read = loop {
                let events = driven.engine.picked();
                if !tool_parts(&events).is_empty() {
                    break start.elapsed();
                }
                std::thread::sleep(POLL_INTERVAL);
            };
            if run >= 10 {
                latencies.push(read.as_secs_f64() * 1e3);
            }
        }
        latencies.sort_by(f64::total_cmp);
        println!(
            "{name}: a moved area's reading {:.2} ms after its command (median of {}; min {:.2}, max {:.2})",
            latencies[latencies.len() / 2],
            latencies.len(),
            latencies[0],
            latencies[latencies.len() - 1],
        );
    }
    remove(&path);
}

#[test]
fn a_release_while_a_drag_s_reading_is_on_its_way_completes_with_that_reading() {
    let path = scratch("picker-release-in-flight");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    // A step, its reading still on its way as the release comes where it left the area:
    // nothing saved yet, and the reading, once applied, completes the change.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    assert!(driven.writes().is_empty());
    let picked = driven.picked();
    assert!(
        picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    assert_eq!(written(&driven.writes()).len(), 1);
    // The next drag's first step is a step: nothing saved.
    driven.run([moved([0.2, 0.2], [0.6, 0.6], false)]);
    let picked = driven.picked();
    assert!(
        picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    assert!(driven.writes().is_empty());
    // Its release where it left the area saves it.
    driven.run([moved([0.2, 0.2], [0.6, 0.6], true)]);
    assert_eq!(written(&driven.writes()).len(), 1);

    // Two steps' readings on their way as the release comes: the newer completes the
    // change, after both are applied, and nothing is left to save.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.run([moved([0.1, 0.1], [0.7, 0.8], false)]);
    driven.run([moved([0.1, 0.1], [0.7, 0.8], true)]);
    assert!(driven.writes().is_empty());
    let picked = driven.picked();
    let changes = picked.iter().filter(|e| matches!(e, Event::Values(_)));
    assert_eq!(changes.count(), 2, "{picked:?}");
    assert_eq!(written(&driven.writes()).len(), 1);
    assert!(!driven.engine.needs_save());
    // Releasing again where the area is reads nothing and changes nothing: it is
    // answered all the same, the edit reported held.
    let events = driven.run([moved([0.1, 0.1], [0.7, 0.8], true)]);
    assert!(driven.picked().is_empty(), "{events:?}");
    assert_eq!(written(&driven.writes()).len(), 1);
    remove(&path);

    // A release while only a reading an edit caused is on its way, never applied:
    // complete at once, and the next drag's first step still a step.
    let path = scratch("picker-release-edit-reading");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.picked();
    driven.writes();
    // A larger viewport: exposure's buffer, and so the box, change, and the render
    // measures again, applying nothing.
    driven.run([Command::Resize {
        width: 60,
        height: 60,
    }]);
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    assert_eq!(written(&driven.writes()).len(), 1);
    let picked = driven.picked();
    assert!(
        !picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    driven.writes();
    driven.run([moved([0.3, 0.3], [0.7, 0.7], false)]);
    let picked = driven.picked();
    assert!(
        picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    assert!(driven.writes().is_empty());
    remove(&path);
}

#[test]
fn a_picker_on_an_operation_in_the_viewport_s_tiles_reads_nothing_and_applies_nothing() {
    let path = scratch("picker-tiled");
    let budget = 64 << 10;
    let mut driven = Driven::within(&[&Spot], budget);
    // Open with no viewport yet, so nothing renders and the reading `On` asks for is
    // still to be taken.
    driven.run([Command::Open(path.clone())]);
    driven.settle();
    let events = driven.run([on_picker("spot", "red", true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    // A viewport in tiles with no highlight reconstruction, whose whole-image passes
    // would keep the raw stage whole: temperature runs once a tile.
    let gpu = driven.gpu.clone();
    let open = driven.engine.open.as_ref().expect("a photo open");
    let bound = edit::instances(
        &open.edit,
        driven.engine.operations,
        &driven.engine.tools,
        &open.image,
    );
    let order = bound.order;
    let instances: Vec<Instance> = (bound.instances.into_iter())
        .filter(|instance| instance.operation.manifest().id != "highlights")
        .collect();
    let limits = Limits {
        budget,
        ..Limits::of(&gpu)
    };
    let pipe = Pipe::Viewport {
        width: 40,
        height: 40,
    };
    let plan =
        pipeline::plan(&instances, &open.image, open.raw.sensor, pipe, &limits).expect("a plan");
    let temperature = (plan.operations.iter())
        .position(|op| op.id == "temperature")
        .expect("white_balance");
    assert!(
        plan.tiled
            .as_ref()
            .is_some_and(|tiles| tiles.contains(&temperature)),
        "{:?}",
        plan.tiled
    );
    let applied = driven.engine.applied;
    let probing = crate::session::pickers::probing(
        &mut driven.engine.pickers,
        &plan,
        &instances,
        &order,
        &open.image,
        applied,
    )
    .expect("a reading due");
    assert!(probing.missed());
    let mut events = Vec::new();
    driven.engine.probed(Some(probing), None, &mut events);
    assert!(events.is_empty(), "{events:?}");
    // Its reading has no tool part, and nothing is applied.
    let picked = driven.picked();
    assert!(
        matches!(&picked[..], [Event::Picker { reading: Some(reading), .. }] if reading.tool.is_none()),
        "{picked:?}"
    );
    remove(&path);
}

#[test]
fn a_release_whose_reading_misses_completes_the_drag_s_change() {
    let path = scratch("picker-release-missed");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.picked();
    assert!(driven.writes().is_empty());
    // Released on the photo's right edge: an area no pixel holds, so nothing to pick, and
    // the change the step wrote is complete.
    driven.run([moved([1.0, 0.1], [1.0, 0.5], true)]);
    let picked = driven.picked();
    assert!(
        !picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    assert_eq!(written(&driven.writes()).len(), 1);
    assert!(!driven.engine.needs_save());
    remove(&path);
}

/// A tool with one area picker on exposure's input, which reads the setting `gain`:
/// its pick sets `level` to the gain times the mean's first channel, and with no gain
/// writes `other`, which its picker does not write, as a tool's bug would. It owns
/// exposure's exposure and binds nothing.
struct Configured;

static CONFIGURED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "configured",
        &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("level").end(End::Picker("level"))),
                Row::Slider(Slider::new("other")),
                Row::Setting(apertrust_tools::SettingRow {
                    id: "gain",
                    kind: ControlKind::Number {
                        min: 0.0,
                        max: 4.0,
                        step: 0.1,
                        default: 1.0,
                    },
                    decimals: 1,
                    track: apertrust_tools::Track::Plain,
                    key: None,
                    words: None,
                    end: &[],
                }),
            ],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &[
        Control {
            id: "level",
            kind: ControlKind::Number {
                min: 0.0,
                max: 10.0,
                step: 0.01,
                default: 0.0,
            },
            unit: None,
            unported: false,
        },
        Control {
            id: "other",
            kind: ControlKind::Number {
                min: 0.0,
                max: 10.0,
                step: 0.01,
                default: 0.0,
            },
            unit: None,
            unported: false,
        },
    ],
    preset_rows: &[],
    views: &[],
    pickers: &[Picker {
        id: "level",
        operation: "exposure",
        kind: PickerKind::Area,
        denoise: false,
        output: false,
        space: Space::Operation,
        keep: false,
        writes: &["level"],
        settings: &["gain"],
        words_by: None,
        once: None,
        icon: None,
    }],
    facts: None,
};

static CONFIGURED_OWNS: [Owned; 1] = [Owned::new("exposure", "exposure")];

impl ProcessingTool for Configured {
    fn definition(&self) -> &'static ProcessingDefinition {
        &CONFIGURED
    }

    fn owns(&self) -> &'static [Owned] {
        &CONFIGURED_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn pick(
        &self,
        _: &str,
        reading: &apertrust_tools::pick::Reading,
        _: &Controls,
        _: &ImageContext,
        settings: &[(&str, ControlValue)],
        _: Option<&str>,
        _: Option<&apertrust_tools::pick::Reading>,
        _: PickKeys,
    ) -> Option<apertrust_tools::pick::Picked> {
        let gain = settings
            .iter()
            .find_map(|&(setting, ref value)| match (setting, value) {
                ("gain", &ControlValue::Number(gain)) => Some(gain),
                _ => None,
            })
            .unwrap_or(1.0);
        let mut writes = Controls::new();
        let control = if gain == 0.0 { "other" } else { "level" };
        writes.set(control, ControlValue::Number(gain * reading.input.mean[0]));
        Some(apertrust_tools::pick::Picked {
            writes,
            // The gain it measured, as a measure mode gives its settings back.
            shown: apertrust_tools::pick::Shown {
                settings: vec![("gain", ControlValue::Number(gain + 1.0))],
                ..Default::default()
            },
        })
    }
}

fn gain(gain: f32) -> Command {
    picker(PhotoModeCommand::Settings {
        tool: "configured",
        settings: vec![("gain", ControlValue::Number(gain))],
    })
}

#[test]
fn settings_apply_the_latest_reading_measured_and_a_refused_pick_turns_the_picker_off() {
    let path = scratch("picker-settings");
    let mut driven = Driven::new(&[&Configured]);
    driven.open(&path);
    driven.run([on_picker("configured", "level", true)]);
    let picked = driven.picked();
    let shown = |events: &[Event]| match readings(events).last() {
        Some(Some(reading)) => reading.tool.as_ref().and_then(|m| m.picked.clone()),
        _ => None,
    };
    // A reading's pick hands its settings back.
    assert_eq!(shown(&picked).unwrap().settings.len(), 1, "{picked:?}");
    let (last, latest) = driven.engine.pickers.readings_of("configured");
    assert_eq!(last, latest);
    // A larger viewport: exposure's input measured again, never applied, so the latest
    // reading is no longer the last applied.
    driven.run([Command::Resize {
        width: 64,
        height: 64,
    }]);
    driven.picked();
    let (last, latest) = driven.engine.pickers.readings_of("configured");
    let (last, latest) = (last.unwrap(), latest.unwrap());
    assert_ne!(last.input.mean[0], latest.input.mean[0]);
    // A new gain applies the latest, darktable's `picked_color`, and sends the reading.
    let events = driven.run([gain(2.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        number(values(&events), "configured", "level"),
        (2.0 * latest.input.mean[0]).clamp(0.0, 10.0)
    );
    assert!(matches!(readings(&events)[..], [Some(_)]), "{events:?}");
    // The settings the client has just sent are never handed back.
    let shown = shown(&events).unwrap();
    assert!(shown.settings.is_empty(), "{shown:?}");
    assert_eq!(
        driven.engine.pickers.readings_of("configured").0,
        Some(latest)
    );
    // A pick its tool gets wrong is refused, the picker off, the last reading kept.
    driven.run([Command::Resize {
        width: 50,
        height: 50,
    }]);
    driven.picked();
    let events = driven.run([gain(0.0)]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::PickFailed { .. })]
        ),
        "{events:?}"
    );
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert!(!driven.engine.pickers.on());
    assert_eq!(
        driven.engine.pickers.readings_of("configured").0,
        Some(latest)
    );
    remove(&path);
}

#[test]
fn a_waiting_reading_replaced_passes_its_application_on() {
    let path = scratch("picker-keep-due");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    // Three steps and nothing polled: two staging buffers mapping, the third waiting.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.run([moved([0.1, 0.1], [0.5, 0.6], false)]);
    driven.run([moved([0.1, 0.1], [0.6, 0.7], false)]);
    let (drag, _) = driven.engine.pickers.drags();
    let third = (driven.engine.applied, drag);
    assert_eq!(driven.engine.pickers.waiting_due(), Some(Some(third)));
    // A render's reading, applying nothing, replaces it: the step's application with it.
    driven.run([Command::Resize {
        width: 64,
        height: 64,
    }]);
    assert_eq!(driven.engine.pickers.waiting_due(), Some(Some(third)));
    let picked = driven.picked();
    let changes = picked.iter().filter(|e| matches!(e, Event::Values(_)));
    assert_eq!(changes.count(), 3, "{picked:?}");
    remove(&path);
}

#[test]
fn a_gpu_error_retries_without_the_reduction_only_where_one_was_in_the_render() {
    let path = scratch("picker-retry");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("show", true)]);
    driven.picked();
    // A render with no reduction at exposure, grain after it changing: the error is the
    // frame's, and the picker stays on.
    driven.engine.seams.poison = Some(Poison::Always);
    let events = driven.run([set("grain", ControlValue::Number(20.0), true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Gpu(_)]),
        "{events:?}"
    );
    assert!(driven.engine.pickers.on());
    // A render with one, failing only with it: again without it, the frame shown and the
    // pickers off.
    driven.engine.seams.poison = Some(Poison::WithReduction);
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Pickers(_)]),
        "{events:?}"
    );
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(matches!(readings(&events)[..], [None]), "{events:?}");
    assert!(!driven.engine.pickers.on());
    remove(&path);

    // One that fails with and without the reduction: the frame's error, the picker on.
    let path = scratch("picker-retry-both");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("show", true)]);
    driven.picked();
    driven.engine.seams.poison = Some(Poison::Always);
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Gpu(_)]),
        "{events:?}"
    );
    assert!(driven.engine.pickers.on());
    remove(&path);
}

#[test]
fn a_release_that_misses_waits_for_its_drag_s_step_on_its_way() {
    let path = scratch("picker-missed-in-flight");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    // A step, its reading still on its way, then a release on the photo's right edge,
    // which reads nothing: the step's pick is applied first, and the drag saved once.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.run([moved([1.0, 0.1], [1.0, 0.5], true)]);
    let picked = driven.picked();
    let changes = picked.iter().filter(|e| matches!(e, Event::Values(_)));
    assert_eq!(changes.count(), 1, "{picked:?}");
    assert_eq!(written(&driven.writes()).len(), 1);
    assert!(!driven.engine.needs_save());
    // The last reading sent is the release's region.
    let last = readings(&picked)
        .into_iter()
        .flatten()
        .last()
        .map(|r| r.region);
    assert!(
        last.is_some_and(|region| same(region, Region::Area([1.0, 0.1, 1.0, 0.5]))),
        "{picked:?}"
    );
    remove(&path);
}

#[test]
fn a_release_and_the_next_drag_s_first_step_in_one_batch_save_apart() {
    let path = scratch("picker-release-and-step");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.picked();
    // The release, moving, and the next drag's first step in one batch: the first drag
    // saved before the second's step applies.
    driven.run([
        moved([0.1, 0.1], [0.5, 0.6], true),
        moved([0.2, 0.2], [0.7, 0.7], false),
    ]);
    driven.picked();
    assert_eq!(written(&driven.writes()).len(), 1);
    assert!(driven.engine.needs_save());
    // The second drag's release, where its step left it, saves it on its own.
    driven.run([moved([0.2, 0.2], [0.7, 0.7], true)]);
    driven.picked();
    assert_eq!(written(&driven.writes()).len(), 1);
    assert!(!driven.engine.needs_save());
    remove(&path);
}

#[test]
fn a_gpu_error_keeps_a_release_that_missed() {
    let path = scratch("picker-discard-release");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.picked();
    // A second step on its way, then the release off the photo with a render that fails:
    // the readings dropped, the next render measures again and completes the drag.
    driven.run([moved([0.1, 0.1], [0.5, 0.6], false)]);
    driven.engine.seams.poison = Some(Poison::Always);
    let events = driven.run([
        moved([1.0, 0.1], [1.0, 0.5], true),
        Command::Resize {
            width: 64,
            height: 64,
        },
    ]);
    assert!(!failures(&events).is_empty(), "{events:?}");
    driven.engine.seams.poison = None;
    driven.picked();
    driven.run([Command::Resize {
        width: 48,
        height: 48,
    }]);
    driven.picked();
    assert_eq!(written(&driven.writes()).len(), 1);
    assert!(!driven.engine.needs_save());
    remove(&path);
}

#[test]
fn settings_save_a_drag_under_way_before_their_pick() {
    let path = scratch("picker-settings-mid-drag");
    let mut driven = Driven::new(&[&Configured]);
    driven.open(&path);
    driven.run([on_picker("configured", "level", true)]);
    driven.picked();
    driven.writes();
    // A step applied, unsaved, then a new gain: the step saved, then the gain's pick.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.picked();
    assert!(driven.writes().is_empty());
    // Counted as handed to the writer, which writes the two as one where the second comes
    // before it has taken the first.
    let handed = driven.engine.seams.handed;
    let events = driven.run([gain(2.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(driven.engine.seams.handed - handed, 2);
    let writes = driven.writes();
    assert!(
        matches!(written(&writes)[..], [(_, true)] | [(_, true), (_, true)]),
        "{writes:?}"
    );
    // The release, where the step left it, has nothing left to save: it is answered, the
    // edit reported held.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    driven.picked();
    assert_eq!(written(&driven.writes()).len(), 1);
    assert!(!driven.engine.needs_save());
    remove(&path);
}

/// Every completing command of a tool's picker is answered with a `Saved` through it,
/// a pick that wrote nothing included, the edit reported held (decision 79): `show`'s
/// `On` and a release of its, neither of which writes.
#[test]
fn a_pick_that_writes_nothing_is_answered_with_a_save() {
    let path = scratch("picker-answered");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.writes();
    let saved = |writes: &[Event]| {
        (writes.iter())
            .filter_map(|e| match e {
                Event::Saved { through, .. } => Some(*through),
                _ => None,
            })
            .max()
    };
    driven.run([on_tool("show", true)]);
    driven.picked();
    let on = driven.engine.applied;
    assert!(saved(&driven.writes()).is_some_and(|t| t >= on));
    driven.run([area([0.2, 0.2], [0.4, 0.4])]);
    driven.picked();
    let release = driven.engine.applied;
    assert!(saved(&driven.writes()).is_some_and(|t| t >= release));
    assert!(driven.engine.pickers.owed.is_empty());
    remove(&path);
}

/// A pick that writes nothing, after the edit's last write failed, writes the edit again as
/// it answers: held, as after a cancel, which writes only a failed write's edit.
#[test]
fn a_pick_that_writes_nothing_writes_again_after_a_failed_write() {
    let folder = scratch("picker-missing").with_file_name("picker not yet");
    let path = folder.join("synthetic.ARW");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(0.4), true)]);
    let writes = driven.writes();
    assert!(
        matches!(&writes[..], [Event::Failed(SessionError::Save { .. })]),
        "{writes:?}"
    );
    std::fs::create_dir_all(&folder).unwrap();
    driven.run([on_tool("show", true)]);
    driven.picked();
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    assert!(sidecar.exists());
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

/// A write answering an earlier command never answers a picker's `On` whose first pick is
/// still to come: `Settings` with no reading kept, answered held in the batch, then `On` for
/// a tool already on, the `Saved` through `Settings` alone until the pick arrives.
#[test]
fn a_write_never_answers_a_pick_still_to_come() {
    let path = scratch("picker-pick-to-come");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.writes();
    let saved = |writes: &[Event]| {
        (writes.iter())
            .filter_map(|e| match e {
                Event::Saved { through, .. } => Some(*through),
                _ => None,
            })
            .max()
    };
    let settings = picker(PhotoModeCommand::Settings {
        tool: "sample",
        settings: Vec::new(),
    });
    driven.run([settings, on_tool("show", true)]);
    let on = driven.engine.applied;
    assert_eq!(saved(&driven.writes()), Some(on - 1));
    driven.picked();
    assert!(saved(&driven.writes()).is_some_and(|t| t >= on));
    assert!(driven.engine.pickers.owed.is_empty());
    remove(&path);
}

/// A tool picker's `On` replacing one with a drag under way is never answered by the
/// writes that close the drag and turn the old picker off: those are through the command
/// before it, and only its pick's answer covers it.
#[test]
fn replacing_a_picker_never_answers_the_new_one_early() {
    let path = scratch("picker-replaced");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let saved = |writes: &[Event]| {
        (writes.iter())
            .filter_map(|e| match e {
                Event::Saved { through, .. } => Some(*through),
                _ => None,
            })
            .max()
    };
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    // A step written, unsaved: a drag under way.
    driven.run([moved([0.1, 0.1], [0.4, 0.5], false)]);
    driven.picked();
    assert!(driven.engine.unsaved());
    driven.writes();
    driven.run([on_tool("show", true)]);
    let on = driven.engine.applied;
    assert_eq!(saved(&driven.writes()), Some(on - 1));
    driven.picked();
    assert!(saved(&driven.writes()).is_some_and(|t| t >= on));
    assert!(driven.engine.pickers.owed.is_empty());
    remove(&path);
}

/// Exposure's Picker target at Lightness, at this target lightness (decision 88).
fn mapping(lightness: f32) -> Vec<(&'static str, ControlValue)> {
    vec![
        ("picker_target", ControlValue::Choice(1)),
        ("lightness", ControlValue::Number(lightness)),
    ]
}

/// A pick that gives a value that is not finite, the sample's brightness of an area below
/// black at exposure's output, exposure's black set at 1 under a white of about 5, its
/// brightness at −3 EV: that write is left out, the brightness as it was, and the pick
/// still sent, as darktable reads the area before it sets anything (`exposure.c:885-897`).
#[test]
fn a_value_a_pick_gives_that_is_not_finite_is_left_out_and_what_it_shows_kept() {
    let path = scratch("picker-not-finite");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([
        Command::SetControl {
            tool: "sample".to_owned(),
            control: "brightness".to_owned(),
            value: ControlValue::Number(-3.0),
            done: true,
        },
        Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(1.0),
            instance: 0,
        },
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = number(values(&events), "sample", "brightness");
    let mut events = driven.run([on_tool("brightness", true)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let parts = tool_parts(&events);
    let part = parts.first().unwrap_or_else(|| panic!("{events:?}"));
    // `log2` of a grey at or below 0, which is not finite.
    assert!(
        grey(&part.output.expect("its output read")) <= 0.0,
        "{part:?}"
    );
    assert!(part.picked.is_some(), "a pick shown in {events:?}");
    for event in &events {
        if let Event::Values(values) = event {
            assert_eq!(number(values, "sample", "brightness"), before);
        }
    }
    remove(&path);
}

/// Exposure's pick toward a target lightness of 0 %, which darktable 5.8.0 declines
/// (commit 362a3b8288): nothing written, Exposure as it was, and the pick still sent with
/// its warning saying the target is black. The same reading at 50 % writes Exposure.
#[test]
fn exposure_s_pick_toward_black_is_declined_and_says_so() {
    use apertrust_tools::pick::Declined;
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("picker-declined");
    let mut driven = Driven::new(&[&Exposure]);
    let opened = driven.open(&path);
    let before = number(values(&opened), "exposure", "exposure");
    let mut events = driven.run([picker(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "exposure",
            mode: "exposure",
        },
        area: true,
        keys: PickKeys::default(),
        settings: mapping(0.0),
        channel: None,
    })]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let declined = (tool_parts(&events).into_iter())
        .filter_map(|part| part.picked.as_ref())
        .any(|shown| shown.warnings.declined == Some(Declined::BlackTarget));
    assert!(declined, "a declined pick shown in {events:?}");
    for event in &events {
        if let Event::Values(values) = event {
            assert_eq!(number(values, "exposure", "exposure"), before);
        }
    }
    // The latest reading again, by a target that gives a value.
    let events = driven.run([picker(PhotoModeCommand::Settings {
        tool: "exposure",
        settings: mapping(50.0),
    })]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let after = number(values(&events), "exposure", "exposure");
    assert!(
        after.is_finite() && after != before,
        "{after} after {before}"
    );
    remove(&path);
}

/// Exposure's Picker target at Reference, with the reference at `lightness`, or none.
fn toward_reference(lightness: Option<f32>) -> Vec<(&'static str, ControlValue)> {
    let mut settings = vec![("picker_target", ControlValue::Choice(2))];
    if let Some(lightness) = lightness {
        settings.push(("reference_lightness", ControlValue::Number(lightness)));
    }
    settings
}

/// Exposure's `picker` turned on as an area with these settings.
fn on_exposure(id: &'static str, settings: Vec<(&'static str, ControlValue)>) -> Command {
    picker(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "exposure",
            mode: id,
        },
        area: true,
        keys: PickKeys::default(),
        settings,
        channel: None,
    })
}

/// Exposure's pickers are manual mode's: with one on, Mode set to Automatic turns it off,
/// as darktable's `_autoexp_disable` does, writing no Exposure after it; neither `On` is
/// accepted while Automatic holds, the refusal `NotReady`, and both are again in manual mode.
#[test]
fn exposure_s_pickers_are_refused_and_turned_off_in_automatic_mode() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("picker-automatic");
    let mut driven = Driven::new(&[&Exposure]);
    driven.open(&path);
    let mode = |option| Command::SetControl {
        tool: "exposure".to_owned(),
        control: "mode".to_owned(),
        value: ControlValue::Choice(option),
        done: true,
    };
    let mut events = driven.run([on_exposure("exposure", Vec::new())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.pickers.on());
    // Automatic: the picker goes off with the switch, and neither starts again.
    let events = driven.run([mode(1)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!driven.engine.pickers.on(), "the picker stays on");
    assert!(end(&events).is_some(), "{events:?}");
    for id in ["exposure", "reference"] {
        let events = driven.run([on_exposure(id, Vec::new())]);
        assert_eq!(refused(&events), "NotReady", "{id}");
        assert!(!driven.engine.pickers.on(), "{id}");
    }
    // Manual again: both are offered.
    let events = driven.run([mode(0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    for id in ["exposure", "reference"] {
        let mut events = driven.run([on_exposure(id, Vec::new())]);
        events.extend(driven.picked());
        assert!(failures(&events).is_empty(), "{id}: {events:?}");
        assert!(driven.engine.pickers.on(), "{id}");
        driven.run([picker(PhotoModeCommand::Off)]);
    }
    driven.writes();
    remove(&path);
}

/// Exposure's picker toward a reference with none set cannot start: its `On` is refused,
/// `NotReady`, and no picker is on (decision 88). With one set it starts; clearing the
/// reference by `Settings` turns it off, applying nothing.
#[test]
fn exposure_s_picker_waits_for_a_reference_and_turns_off_when_it_goes() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("picker-not-ready");
    let mut driven = Driven::new(&[&Exposure]);
    let opened = driven.open(&path);
    let before = number(values(&opened), "exposure", "exposure");
    let events = driven.run([on_exposure("exposure", toward_reference(None))]);
    match &failures(&events)[..] {
        [error] => assert_eq!(format!("{error:?}"), "NotReady"),
        _ => panic!("{events:?}"),
    }
    assert!(!driven.engine.pickers.on());
    // With a reference it starts and picks toward it.
    let mut events = driven.run([on_exposure("exposure", toward_reference(Some(62.0)))]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.pickers.on());
    let picked = number(values(&events), "exposure", "exposure");
    assert_ne!(picked, before);
    // The reference cleared: off, nothing applied.
    let events = driven.run([picker(PhotoModeCommand::Settings {
        tool: "exposure",
        settings: toward_reference(None),
    })]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!driven.engine.pickers.on());
    for event in &events {
        if let Event::Values(values) = event {
            assert_eq!(number(values, "exposure", "exposure"), picked);
        }
    }
    remove(&path);
}

/// A tool picker's reading carries its operation's input's maximum, each channel's, which
/// Exposure's pick reads clipped pixels by (decision 88).
#[test]
fn a_reading_carries_its_operation_s_input_maximum() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("picker-input-maximum");
    let mut driven = Driven::new(&[&Exposure]);
    driven.open(&path);
    let mut events = driven.run([on_exposure("exposure", Vec::new())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let open = driven.engine.open.as_ref().unwrap();
    let plan = (open.viewport.pipeline.as_ref())
        .expect("a live pipeline")
        .plan();
    let at = (plan.operations.iter())
        .position(|operation| operation.id == "exposure")
        .unwrap();
    let expected = match at.checked_sub(1) {
        Some(before) => plan.operations[before].output_desc.maximum,
        None => plan.input.maximum,
    };
    let reading = driven.engine.pickers.latest_reading("exposure").unwrap();
    assert_eq!(reading.input_maximum, expected);
    assert!(expected.iter().all(|channel| *channel > 0.0));
    remove(&path);
}

/// The camera matrix of [`synthetic_with_a_camera_s_matrix`], a Canon's, far from sRGB's,
/// so each input profile reads an area at a luminance of its own.
const CAMERA_S_MATRIX: [[f32; 3]; 3] = [
    [0.4716, 0.0603, -0.0830],
    [-0.7798, 1.5474, 0.2480],
    [-0.1496, 0.1937, 0.6651],
];

/// `testing::image`'s photo with [`CAMERA_S_MATRIX`].
fn synthetic_with_a_camera_s_matrix(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    let (mut metadata, mosaic) = synthetic(path)?;
    if let Some(camera) = metadata.image.camera.as_mut() {
        camera.xyz_to_camera = Some(CAMERA_S_MATRIX);
    }
    Ok((metadata, mosaic))
}

/// The Input colour profile tool's option for one of colorin's choices.
fn input_profile_id(choice: &str) -> &'static str {
    match choice {
        "standard_matrix" => "standard_colour_matrix",
        "lin_rec709" => "linear_rec709_rgb",
        "lin_rec2020" => "linear_rec2020_rgb",
        other => panic!("no option for {other}"),
    }
}

/// The photo with [`CAMERA_S_MATRIX`] opened as `path`, Input colour profile set to
/// `profile`, and Exposure's picker turned on and its reading applied: the session and
/// the events of the pick.
fn picked_through(profile: &str, path: &Path) -> (Driven, Vec<Event>) {
    use apertrust_tools::processing::exposure::Exposure;
    use apertrust_tools::processing::input_colour_profile::{INPUT_PROFILES, InputColourProfile};
    let mut driven = Driven::new(&[&InputColourProfile, &Exposure]);
    driven.engine.load = loading(synthetic_with_a_camera_s_matrix);
    driven.open(path);
    let image = &driven.engine.open.as_ref().unwrap().image;
    let id = input_profile_id(profile);
    assert!(
        InputColourProfile
            .options("input_profile", image)
            .contains(&id)
    );
    let at = INPUT_PROFILES.iter().position(|o| *o == id).unwrap();
    let events = driven.run([Command::SetControl {
        tool: "input_colour_profile".to_owned(),
        control: "input_profile".to_owned(),
        value: ControlValue::Choice(at as u32),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{profile}: {events:?}");
    let mut events = driven.run([on_exposure("exposure", Vec::new())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{profile}: {events:?}");
    (driven, events)
}

/// What colorin reports as the pipe's input profile for `profile` on the photo open.
fn colorin_reports(driven: &Driven, profile: &str) -> Option<[[f32; 3]; 3]> {
    use apertrust_operations::colorin::{Colorin, PROFILES};
    let image = &driven.engine.open.as_ref().unwrap().image;
    let mut values = ParamValues::new();
    let at = PROFILES.iter().position(|p| *p == profile).unwrap();
    values.set("type", apertrust_plugin::Value::Choice(at as u32));
    let params = (Colorin.schema())
        .resolve_over(&Colorin.defaults(image), &values)
        .unwrap();
    Colorin.input_profile(&params, image)
}

/// A tool picker's reading carries the pipe's input profile, darktable's
/// `pipe->input_profile_info`: what colorin reports for the profile the edit chose
/// (decision 26), for each profile Input colour profile lets the photo choose.
#[test]
fn a_reading_carries_the_input_profile_the_edit_chose() {
    for profile in ["standard_matrix", "lin_rec709", "lin_rec2020"] {
        let path = scratch(&format!("picker-reading-input-profile-{profile}"));
        let (driven, _) = picked_through(profile, &path);
        let expected = colorin_reports(&driven, profile);
        assert!(expected.is_some(), "{profile}");
        let reading = driven.engine.pickers.latest_reading("exposure").unwrap();
        assert_eq!(reading.input_profile, expected, "{profile}");
        remove(&path);
    }
}

/// The profile changed while the area stays, colorin after Exposure so its input the same,
/// the reading is taken again through the new profile, never kept through the old.
#[test]
fn a_reading_follows_the_input_profile_changed_under_it() {
    use apertrust_tools::processing::input_colour_profile::INPUT_PROFILES;
    let path = scratch("picker-reading-input-profile-changed");
    let (mut driven, _) = picked_through("lin_rec709", &path);
    let at = INPUT_PROFILES
        .iter()
        .position(|o| *o == "standard_colour_matrix")
        .unwrap();
    let mut events = driven.run([Command::SetControl {
        tool: "input_colour_profile".to_owned(),
        control: "input_profile".to_owned(),
        value: ControlValue::Choice(at as u32),
        done: true,
    }]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let reading = driven.engine.pickers.latest_reading("exposure").unwrap();
    assert_eq!(
        reading.input_profile,
        colorin_reports(&driven, "standard_matrix")
    );
    assert_ne!(
        reading.input_profile,
        colorin_reports(&driven, "lin_rec709")
    );
    remove(&path);
}

/// Exposure's pick reads its area through the input profile the edit chose, as darktable's
/// reads it through the pipe's input profile's `matrix_in` (`exposure.c:875-883`,
/// `iop_profile.c:940-951`): for each profile Input colour profile lets the photo choose,
/// the exposure written toward Middle grey is darktable's rule on the area's mean, Y
/// through that profile's RGB to XYZ D50. The linear profiles' Y rows are restated here,
/// their primaries and darktable's D65 (`D65xyY`) adapted to lcms's D50 by Bradford; the
/// camera matrix's is colorin's, which its golden cases hold to darktable's.
#[test]
fn exposure_s_pick_reads_through_the_input_profile_the_edit_chose() {
    use apertrust_tools::processing::exposure::{self, Exposure};
    let camera = apertrust_color::to_f32(apertrust_color::camera_to_xyz_d50(&CAMERA_S_MATRIX))[1];
    let rows = [
        ("standard_matrix", camera),
        ("lin_rec709", [0.222_481_8, 0.716_912_8, 0.060_605_5]),
        ("lin_rec2020", [0.279_040_6, 0.675_347_3, 0.045_612_1]),
    ];
    for (profile, row) in rows {
        let path = scratch(&format!("picker-input-profile-{profile}"));
        let (driven, events) = picked_through(profile, &path);
        let image = &driven.engine.open.as_ref().unwrap().image;
        let reading = driven.engine.pickers.latest_reading("exposure").unwrap();
        let mean = reading.input.mean;
        // A coloured area, so the rows tell the profiles apart.
        assert!((mean[0] - mean[1]).abs() > 0.05 * mean[1], "{mean:?}");
        let y: f64 = (0..3).map(|c| f64::from(row[c]) * f64::from(mean[c])).sum();
        // darktable's correction toward L 50, the grey `((50 + 16) / 116)³`, plus what the
        // operation takes off at Exposure's defaults.
        let defaults = Exposure.defaults(image, &Base::new(OPERATIONS, image));
        let camera = defaults.flag("undo_exposure_compensation");
        let highlights = defaults.flag("undo_highlight_protection");
        let taken_off = exposure::taken_off(image, camera, highlights);
        let target = ((50.0_f64 + 16.0) / 116.0).powi(3);
        let expected = -(y / target).log2() + f64::from(taken_off);
        let written = f64::from(number(values(&events), "exposure", "exposure"));
        assert!(
            (written - expected).abs() < 1e-3,
            "{profile}: {written} EV for darktable's {expected}"
        );
        remove(&path);
    }
}

/// The reference row's picker measures the area and hands its L back as
/// `reference_lightness`; it writes nothing and makes no history step (E54).
#[test]
fn the_reference_picker_hands_its_lightness_back_and_makes_no_step() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("picker-reference");
    let mut driven = Driven::new(&[&Exposure]);
    let opened = driven.open(&path);
    let before = number(values(&opened), "exposure", "exposure");
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        open.history.log().steps().len()
    };
    let start = steps(&driven);
    let mut events = driven.run([on_exposure("reference", toward_reference(None))]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let shown = readings(&events)
        .into_iter()
        .rev()
        .find_map(|reading| reading.as_ref()?.tool.as_ref()?.picked.clone())
        .unwrap_or_else(|| panic!("a pick shown in {events:?}"));
    let [("reference_lightness", ControlValue::Number(l))] = shown.settings[..] else {
        panic!("{:?}", shown.settings)
    };
    assert!((0.0..=100.0).contains(&l), "{l}");
    for event in &events {
        if let Event::Values(values) = event {
            assert_eq!(number(values, "exposure", "exposure"), before);
        }
    }
    driven.run([picker(PhotoModeCommand::Off)]);
    assert_eq!(steps(&driven), start);
    remove(&path);
}

/// A pick that ends a person's slider gesture under way, on another tool, makes the
/// gesture a step of its own source first, You, never the pick's Auto.
#[test]
fn a_pick_ends_a_slider_s_gesture_as_a_step_of_its_own_source() {
    use crate::history::{Change, Entry, StepSource};
    let path = scratch("picker-ends-gesture");
    let mut driven = Driven::new(&[&Sample, &apertrust_tools::processing::soften::Soften]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    driven.run([Command::SetControl {
        tool: "soften".to_owned(),
        control: "mix".to_owned(),
        value: ControlValue::Number(70.0),
        done: false,
    }]);
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    driven.picked();
    let open = driven.engine.open.as_ref().unwrap();
    let of = |tool: &str| {
        let entry = |step: &&crate::history::Step| matches!(&step.change, Change::Entry(Entry::Tool { tool: m, .. }) if m == tool);
        (open.history.log().steps().iter())
            .rfind(entry)
            .map(|step| step.source)
    };
    assert_eq!(of("soften"), Some(StepSource::You));
    assert_eq!(of("sample"), Some(StepSource::Auto));
    remove(&path);
}

/// A drag's picks settling as their reading arrives, with no batch after it, send the
/// step they made as `History`, after their `Values`, so Undo is named at once.
#[test]
fn a_settled_pick_sends_its_history() {
    let path = scratch("picker-settled-history");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    driven.picked();
    driven.writes();
    driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    let picked = driven.picked();
    let at = |kind: fn(&Event) -> bool| picked.iter().rposition(kind);
    let history = at(|e| matches!(e, Event::History(_)));
    let values = at(|e| matches!(e, Event::Values(_)));
    assert!(
        history.is_some_and(|h| values.is_some_and(|v| v < h)),
        "{picked:?}"
    );
    remove(&path);
}

/// While `Hide` hides a tool, a tool's picker already on measures and
/// applies nothing (decision 78): what it read would be the view's, and what it wrote the
/// edit's. A `Hide` leaves it on; a move meanwhile writes nothing to the edit or its file,
/// its reading waiting; shown again, the next reading applies as usual. `On` for a
/// tool's picker is refused while a tool is hidden, `Hidden`; the Colour
/// picker's, which writes nothing, still turns on.
#[test]
fn a_tool_picker_applies_no_reading_while_a_tool_is_hidden() {
    let path = scratch("picker-hidden");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Orientation, &Sample]);
    driven.open(&path);
    driven.run([on_tool("brightness", true)]);
    let before = number(values(&driven.picked()), "sample", "brightness");
    driven.writes();
    let file = std::fs::read(&sidecar).unwrap();
    let edit = driven.engine.open.as_ref().unwrap().edit.clone();
    // Hidden: the picker stays on.
    let hidden = driven.run([hide("orientation", true)]);
    assert!(failures(&hidden).is_empty(), "{hidden:?}");
    assert_eq!(end(&hidden), None);
    // A move measures and applies nothing, writing nothing.
    let moved_events = driven.run([moved([0.1, 0.1], [0.4, 0.5], true)]);
    assert!(failures(&moved_events).is_empty(), "{moved_events:?}");
    let picked = driven.picked();
    assert!(
        !picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    assert_eq!(driven.engine.open.as_ref().unwrap().edit, edit);
    driven.writes();
    assert_eq!(std::fs::read(&sidecar).unwrap(), file);
    // `On` for a tool's picker is refused while hidden.
    let refused = driven.run([on_tool("spread", true)]);
    assert!(
        matches!(failures(&refused)[..], [SessionError::Hidden]),
        "{refused:?}"
    );
    // Shown again: the moved area's reading applies.
    let shown = driven.run([hide("orientation", false)]);
    assert!(failures(&shown).is_empty(), "{shown:?}");
    let picked = driven.picked();
    let after = number(values(&picked), "sample", "brightness");
    assert!((after - before).abs() > 1e-4, "{before} then {after}");
    assert_ne!(driven.engine.open.as_ref().unwrap().edit, edit);
    // The Colour picker's turns on while a tool is hidden.
    driven.run([hide("orientation", true)]);
    let reading = driven.reading([on(false)]);
    assert_eq!(reading.mode, PhotoModeRef::ColourPicker);
    remove(&path);
}

/// The tool of each step of the open photo's log, in order.
fn steps_of(driven: &Driven) -> Vec<String> {
    use crate::history::{Change, Entry};
    let open = driven.engine.open.as_ref().unwrap();
    (open.history.log().steps().iter())
        .map(|step| match &step.change {
            Change::Entry(Entry::Tool { tool, .. }) => tool.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// White balance's picker (`docs/tools/white-balance.md`, After a pick): Settings offers
/// from image area as soon as the photo can be edited; `On` through it applies its first
/// reading as one step of source Auto, the coefficients darktable's `color_picker_apply`
/// gives for the mosaic's means and `preset` from image area, and Settings reads from
/// image area. Shown again, as darktable's `gui_update` redraws the tool, it reads user
/// modified: after Undo then Redo, and reopened, never a step of its own and nothing
/// written for it, the file holding from image area through another tool's change until
/// White balance's own next step. A Settings option while the picker is on turns it off.
#[test]
fn white_balance_s_picker_reads_from_image_area_then_user_modified_when_shown_again() {
    use apertrust_tools::processing::exposure::Exposure;
    use apertrust_tools::processing::white_balance::{SETTINGS, WhiteBalance};

    use crate::history::StepSource;
    const TOOLS: &[&dyn ProcessingTool] = &[&WhiteBalance, &Exposure];
    let path = scratch("picker-white-balance");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(TOOLS);
    let row = |values: &Values| {
        let tool = (values.tools.iter())
            .find(|tool| tool.tool == "white_balance")
            .unwrap();
        (tool.presets.iter())
            .find(|row| row.preset == "light_presets")
            .unwrap()
            .clone()
    };
    let preset = |option| {
        let at = SETTINGS.iter().position(|o| *o == option).unwrap();
        ControlValue::Choice(at as u32)
    };
    let settings = |values: &Values| {
        let value = control(values, "white_balance", "light").value.clone();
        // White balance's matches are its own options, `SETTINGS`'.
        let matching = row(values).matching;
        let matching = matching.and_then(|m| SETTINGS.iter().copied().find(|o| *o == m));
        (matching, value)
    };
    // What the file holds of `preset`, once the writer is done.
    let saved = |driven: &Driven| {
        driven.writes();
        let read = sidecar::read(&sidecar, OPERATIONS, TOOLS, &[]).unwrap();
        let values = read.edit.tool("white_balance").cloned().unwrap_or_default();
        values.get("light").cloned()
    };
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        (open.history.log().steps().iter())
            .map(|step| step.source)
            .collect::<Vec<_>>()
    };
    let opened = driven.open(&path);
    assert!(row(values(&opened)).available.contains(&"picked_area"));
    let before = steps(&driven);

    // The pick: the coefficients that make the area neutral, from image area.
    let mut events = driven.run([on_picker("white_balance", "spot", true)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        settings(values(&events)),
        (Some("picked_area"), preset("picked_area"))
    );
    let m = latest(&events).input.expect("its input read").mean;
    let inverse = |mean: f32| if mean > 0.001 { 1.0 / mean } else { 1.0 };
    for (c, id) in ["red", "green", "blue"].into_iter().enumerate() {
        let expected = match c {
            1 => 1.0,
            _ => (inverse(m[c]) / inverse(m[1])).clamp(0.0, 8.0),
        };
        let picked = number(values(&events), "white_balance", id);
        assert!(
            (picked - expected).abs() <= 1e-6,
            "{id}: {picked} against {expected}"
        );
    }
    let after = steps(&driven);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert_eq!(after.last(), Some(&StepSource::Auto));
    assert_eq!(saved(&driven), Some(preset("picked_area")));
    driven.run([picker(PhotoModeCommand::Off)]);

    // Undo, then Redo: shown again, user modified, the file still holding from image area.
    let undone = driven.run([Command::Undo]);
    assert_eq!(settings(values(&undone)).0, Some("as_shot"));
    let redone = driven.run([Command::Redo]);
    assert!(failures(&redone).is_empty(), "{redone:?}");
    assert_eq!(
        settings(values(&redone)),
        (Some("custom"), preset("custom"))
    );
    assert_eq!(saved(&driven), Some(preset("picked_area")));
    assert_eq!(steps(&driven), after);

    // Another photo, closing this one, then this one again: user modified, nothing
    // written.
    driven.open(&scratch("picker-white-balance-other"));
    assert_eq!(saved(&driven), Some(preset("picked_area")));
    let file = std::fs::read(&sidecar).unwrap();
    let reopened = driven.open(&path);
    assert_eq!(
        settings(values(&reopened)),
        (Some("custom"), preset("custom"))
    );
    assert!(written(&driven.writes()).is_empty());
    assert_eq!(std::fs::read(&sidecar).unwrap(), file);
    // The next change, of another tool, is one step of its own, the file still holding
    // from image area.
    let before = steps_of(&driven);
    let events = driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(0.5),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let after = steps_of(&driven);
    assert_eq!(after[..before.len()], before[..]);
    assert_eq!(after[before.len()..], ["exposure".to_owned()]);
    assert_eq!(saved(&driven), Some(preset("picked_area")));
    // White balance's own next change, here a coefficient released, saves it.
    let events = driven.run([Command::Keep {
        tool: "white_balance".to_owned(),
        control: "blue".to_owned(),
        kept: false,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        steps_of(&driven).last().map(String::as_str),
        Some("white_balance")
    );
    assert_eq!(steps_of(&driven).len(), after.len() + 1);
    assert_eq!(saved(&driven), Some(preset("custom")));

    // A Settings option while the picker is on turns it off.
    let mut events = driven.run([on_picker("white_balance", "spot", true)]);
    events.extend(driven.picked());
    assert_eq!(settings(values(&events)).0, Some("picked_area"));
    assert!(driven.engine.pickers.on());
    let events = driven.run([Command::ApplyPreset {
        tool: "white_balance".to_owned(),
        preset: "light_presets".to_owned(),
        option: "as_shot".to_owned(),
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(end(&events).is_some(), "{events:?}");
    assert!(!driven.engine.pickers.on());
    assert_eq!(
        settings(values(&events)),
        (Some("as_shot"), preset("as_shot"))
    );
    // From image area is never applied.
    let refused = driven.run([Command::ApplyPreset {
        tool: "white_balance".to_owned(),
        preset: "light_presets".to_owned(),
        option: "picked_area".to_owned(),
    }]);
    assert_eq!(failures(&refused).len(), 1, "{refused:?}");
    driven.writes();
    remove(&path);
}

/// While White balance's picker is on, Colour calibration taking the light over, a light of
/// its own, turns the picker off, as White balance's page locks it then (darktable 5.8's
/// `_update_controls_lock`): a move after it writes no coefficient, and `On` is refused.
#[test]
fn white_balance_s_picker_turns_off_when_colour_calibration_takes_the_light() {
    use apertrust_tools::processing::colour_calibration::{ColourCalibration, ILLUMINANTS};
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let path = scratch("picker-light-handed-over");
    let mut driven = Driven::new(&[&WhiteBalance, &ColourCalibration]);
    driven.open(&path);
    let mut events = driven.run([on_picker("white_balance", "spot", true)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.pickers.on());
    // Colour calibration's light "daylight" is one of its own: it adapts from it.
    let daylight = ILLUMINANTS.iter().position(|l| *l == "daylight").unwrap();
    let daylight = ControlValue::Choice(daylight as u32);
    let events = driven.run([Command::SetControl {
        tool: "colour_calibration".to_owned(),
        control: "light".to_owned(),
        value: daylight,
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!driven.engine.pickers.on(), "the picker stays on");
    assert!(end(&events).is_some(), "{events:?}");
    // And it cannot be turned on again while the light is handed over.
    let refused = driven.run([on_picker("white_balance", "spot", true)]);
    assert_eq!(failures(&refused).len(), 1, "{refused:?}");
    assert!(!driven.engine.pickers.on());
    driven.writes();
    remove(&path);
}

/// White balance on at unit coefficients keeps `temperature` planned, its picker's
/// sampling point (decision 115): only White balance off leaves it out, so from image
/// area still reads the mosaic and writes the coefficients it gives.
#[test]
fn white_balance_s_picker_reads_the_mosaic_at_unit_coefficients() {
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let path = scratch("picker-white-balance-unit");
    let mut driven = Driven::new(&[&WhiteBalance]);
    driven.open(&path);
    let unit = |id: &str| Command::SetControl {
        tool: "white_balance".to_owned(),
        control: id.to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    let set = driven.run([unit("red"), unit("green"), unit("blue")]);
    assert!(failures(&set).is_empty(), "{set:?}");
    let open = driven.engine.open.as_ref().unwrap();
    let plan = (open.viewport.pipeline.as_ref())
        .expect("its pipeline")
        .plan();
    assert!(plan.operations.iter().any(|op| op.id == "temperature"));
    let mut events = driven.run([on_picker("white_balance", "spot", true)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let m = latest(&events).input.expect("its input read").mean;
    let inverse = |mean: f32| if mean > 0.001 { 1.0 / mean } else { 1.0 };
    for (c, id) in ["red", "green", "blue"].into_iter().enumerate() {
        let expected = match c {
            1 => 1.0,
            _ => (inverse(m[c]) / inverse(m[1])).clamp(0.0, 8.0),
        };
        let picked = number(values(&events), "white_balance", id);
        assert!(
            (picked - expected).abs() <= 1e-6,
            "{id}: {picked} against {expected}"
        );
    }
    assert_ne!(number(values(&events), "white_balance", "red"), 1.0);
    driven.run([picker(PhotoModeCommand::Off)]);
    remove(&path);
}

/// A redraw not yet saved is never laid over a newer file's White balance: picked, then
/// reopened, Settings reads user modified with the file holding from image area; another
/// program then writes White balance's red and as shot, and the session's next change, of
/// Exposure, takes that file in, its White balance standing as the other program wrote it.
#[test]
fn a_redraw_not_yet_saved_never_replaces_a_newer_file_s_white_balance() {
    a_newer_file_s_white_balance_stands("picker-white-balance-newer", true);
}

/// Nor is a pick saved this session, which the edit holds as from image area while its
/// fold as read is user modified: picked, then a newer file with White balance's red and
/// as shot taken in, the newer White balance stands.
#[test]
fn a_pick_saved_this_session_never_replaces_a_newer_file_s_white_balance() {
    a_newer_file_s_white_balance_stands("picker-white-balance-newer-pick", false);
}

/// A pick, then the photo reopened where `reopen`, then another program's White balance
/// taken in with the session's next change, of Exposure: the other program's stands.
fn a_newer_file_s_white_balance_stands(name: &str, reopen: bool) {
    use apertrust_tools::processing::exposure::Exposure;
    use apertrust_tools::processing::white_balance::WhiteBalance;

    use crate::history::{Change, StepSource};
    const TOOLS: &[&dyn ProcessingTool] = &[&WhiteBalance, &Exposure];
    let path = scratch(name);
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(TOOLS);
    driven.open(&path);
    let mut events = driven.run([on_picker("white_balance", "spot", true)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.run([picker(PhotoModeCommand::Off)]);
    driven.writes();
    if reopen {
        driven.open(&scratch(&format!("{name}-other")));
        driven.writes();
        let reopened = driven.open(&path);
        let user = ControlValue::Choice(2);
        assert_eq!(
            control(values(&reopened), "white_balance", "light").value,
            user
        );
    }

    // Another program's step a minute on: red at 2.5 and as shot.
    let open = driven.engine.open.as_ref().unwrap();
    let mut theirs = open.history.log().clone();
    let mut clocks = open.history.clocks().to_vec();
    let last = theirs.steps().last().unwrap().clock.when;
    let clock = Clock::at(last + 60_000, None, "00000000".parse().unwrap());
    let fold = theirs.fold();
    let mut newer = fold.clone();
    let image = testing::image();
    let red = ControlValue::Number(2.5);
    newer
        .set_control(
            &WhiteBalance,
            "red",
            red.clone(),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
    let as_shot = ControlValue::Choice(0);
    (newer.set_control(
        &WhiteBalance,
        "light",
        as_shot.clone(),
        &image,
        &Base::new(OPERATIONS, &image),
    ))
    .unwrap();
    theirs.add_change(
        Change::between(&fold, &newer, &[]),
        StepSource::You,
        None,
        None,
        clock,
    );
    clocks.push(clock);
    let file = sidecar::Edits::new("");
    sidecar::write_log(
        &sidecar,
        &file,
        &theirs,
        &clocks,
        (OPERATIONS, TOOLS),
        "cli",
    )
    .unwrap();

    // The session's next change, of Exposure, finds it and takes it in.
    let events = driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(0.5),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.writes();
    let taken = driven.engine.newer_file(false);
    assert!(failures(&taken).is_empty(), "{taken:?}");
    driven.writes();
    let shown = values(&taken);
    assert_eq!(control(shown, "white_balance", "red").value, red);
    assert_eq!(control(shown, "white_balance", "light").value, as_shot);
    assert_eq!(number(shown, "exposure", "exposure"), 0.5);
    let read = sidecar::read(&sidecar, OPERATIONS, TOOLS, &[]).unwrap();
    let saved = read.edit.tool("white_balance").unwrap();
    assert_eq!(
        (saved.get("red"), saved.get("light")),
        (Some(&red), Some(&as_shot))
    );
    remove(&path);
}

/// `Once` for the picker `id` of `tool`, reading `region`.
fn once(tool: &'static str, id: &'static str, region: Region) -> Command {
    picker(PhotoModeCommand::Once {
        mode: PhotoModeRef::Tool { tool, mode: id },
        region,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

/// The source and tool of each step of the open photo's log, in order.
fn sources(driven: &Driven) -> Vec<(crate::history::StepSource, String)> {
    let open = driven.engine.open.as_ref().unwrap();
    let steps = open.history.log().steps().iter().map(|step| step.source);
    steps.zip(steps_of(driven)).collect()
}

/// The newest command a `Saved` in `writes` is through.
fn saved_through(writes: &[Event]) -> Option<u64> {
    (writes.iter())
        .filter_map(|e| match e {
            Event::Saved { through, .. } => Some(*through),
            _ => None,
        })
        .max()
}

/// A one-shot pick (`docs/pickers.md`, A one-shot pick): one reading of the area a click
/// starts for an area picker, its pick's values those the tool's pick gives for it, one
/// step of its tool, of source Auto, saved through it; its events in order in the batch
/// its reading arrives in, with no frame part; then the picker off, its own area still the
/// default for its next `On`.
#[test]
fn a_one_shot_pick_is_one_step_of_auto_and_leaves_nothing_on() {
    use crate::history::StepSource;
    let path = scratch("picker-once");
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let [width, height] = values(&opened).extent;
    driven.writes();
    let before = sources(&driven);
    let events = driven.run([once("sample", "brightness", Region::Point([0.3, 0.4]))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let command = driven.engine.applied;
    let picked = driven.picked();
    let kinds: Vec<&str> = (picked.iter())
        .filter_map(|e| match e {
            Event::Picker {
                reading: Some(_), ..
            } => Some("reading"),
            Event::Values(_) => Some("values"),
            Event::History(_) => Some("history"),
            Event::Frame(_) => Some("frame"),
            Event::Picker { reading: None, .. } => Some("end"),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds,
        ["reading", "values", "history", "frame", "end"],
        "{picked:?}"
    );
    let Some(reading) = readings(&picked)[0] else {
        unreachable!()
    };
    let pressed = Region::Area(Region::pressed([0.3, 0.4], width as f32 / height as f32));
    assert!(same(reading.region, pressed), "{reading:?}");
    assert!(reading.frame.is_none(), "{reading:?}");
    let part = reading.tool.as_ref().expect("its tool part");
    assert!(part.picked.is_some());
    let output = part.output.expect("its output read");
    let brightness = number(values(&picked), "sample", "brightness");
    let expected = (0.18 / grey(&output)).log2();
    assert!(
        (brightness - expected).abs() < 1e-6,
        "{brightness} against {expected}"
    );
    assert!(!driven.engine.pickers.on());
    let after = sources(&driven);
    assert_eq!(after[..before.len()], before[..]);
    assert_eq!(
        after[before.len()..],
        [(StepSource::Auto, "sample".to_owned())]
    );
    let writes = driven.writes();
    assert_eq!(written(&writes).len(), 1, "{writes:?}");
    assert!(saved_through(&writes).is_some_and(|t| t >= command));
    assert!(driven.engine.pickers.owed.is_empty());
    // The picker's own area is untouched: `On` starts at the default.
    driven.run([on_tool("brightness", true)]);
    let picked = driven.picked();
    let first = readings(&picked)[0].as_ref().expect("a reading");
    assert!(same(first.region, DEFAULT_AREA), "{first:?}");
    remove(&path);
}

/// What a one-shot pick reads: a point as a plain click there reads in darktable, the
/// point for a picker that takes points and the area a press starts for an area picker,
/// clamped to the photo; an area as sent, its corners in any order. A picker on is turned
/// off first, and nothing is left on.
#[test]
fn a_one_shot_pick_reads_a_point_as_darktable_s_click_and_an_area_as_sent() {
    let path = scratch("picker-once-regions");
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let [width, height] = values(&opened).extent;
    let aspect = width as f32 / height as f32;
    let cases = [
        (
            "brightness",
            Region::Point([0.3, 0.4]),
            Region::Area(Region::pressed([0.3, 0.4], aspect)),
        ),
        (
            "brightness",
            Region::Point([-0.5, 2.0]),
            Region::Area(Region::pressed([0.0, 1.0], aspect)),
        ),
        (
            "brightness",
            Region::Area([0.6, 0.7, 0.2, 0.1]),
            Region::Area([0.2, 0.1, 0.6, 0.7]),
        ),
        ("show", Region::Point([0.3, 0.4]), Region::Point([0.3, 0.4])),
        (
            "show",
            Region::Area([0.2, 0.1, 0.6, 0.7]),
            Region::Area([0.2, 0.1, 0.6, 0.7]),
        ),
    ];
    for (id, sent, read) in cases {
        // The Colour picker's on: turned off first.
        driven.reading([on(true)]);
        let events = driven.run([once("sample", id, sent)]);
        assert!(failures(&events).is_empty(), "{id} {sent:?}: {events:?}");
        assert!(matches!(readings(&events)[..], [None]), "{events:?}");
        let picked = driven.picked();
        let reading = readings(&picked)[0].as_ref().expect("a reading");
        assert!(same(reading.region, read), "{id} {sent:?}: {reading:?}");
        assert!(!driven.engine.pickers.on(), "{id} {sent:?}");
    }
    remove(&path);
}

/// Two quick one-shot picks are two steps, never merged: one Undo takes back each.
#[test]
fn two_one_shot_picks_are_two_steps() {
    use crate::history::StepSource;
    let path = scratch("picker-once-twice");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let before = sources(&driven);
    driven.run([once("sample", "brightness", Region::Point([0.3, 0.4]))]);
    let first = number(values(&driven.picked()), "sample", "brightness");
    driven.run([once("sample", "brightness", Region::Point([0.7, 0.6]))]);
    let second = number(values(&driven.picked()), "sample", "brightness");
    assert_ne!(first, second);
    let after = sources(&driven);
    assert_eq!(
        after[before.len()..],
        [
            (StepSource::Auto, "sample".to_owned()),
            (StepSource::Auto, "sample".to_owned())
        ]
    );
    let undone = driven.run([Command::Undo]);
    assert_eq!(number(values(&undone), "sample", "brightness"), first);
    let undone = driven.run([Command::Undo]);
    assert_eq!(number(values(&undone), "sample", "brightness"), 0.0);
    remove(&path);
}

/// A one-shot pick that neither turns its tool on nor writes makes no step, writes no
/// file, and is answered with the edit reported held.
#[test]
fn a_one_shot_pick_that_changes_nothing_makes_no_step() {
    let path = scratch("picker-once-nothing");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.writes();
    let before = sources(&driven);
    driven.run([once("sample", "show", Region::Point([0.3, 0.4]))]);
    let command = driven.engine.applied;
    let picked = driven.picked();
    assert!(
        !picked.iter().any(|e| matches!(e, Event::History(_))),
        "{picked:?}"
    );
    assert!(end(&picked).is_some(), "{picked:?}");
    assert_eq!(sources(&driven), before);
    let writes = driven.writes();
    assert!(saved_through(&writes).is_some_and(|t| t >= command));
    assert!(!sidecar.exists());
    assert!(driven.engine.pickers.owed.is_empty());
    remove(&path);
}

/// A one-shot pick of a switched tool that is off turns it on in the same step as its
/// pick, held until then, never a step of its own, and where its pick writes nothing the
/// step holds the turning on alone: Colour balance's White point picker on an area
/// black at the operation's input, exposure's black set at 1, whose `log2` of 0 the
/// session leaves out, makes one step of the tool turned on, White point as it was, and
/// Undo turns it off.
#[test]
fn a_one_shot_pick_turns_its_tool_on_in_its_own_step() {
    use crate::history::StepSource;
    let path = scratch("picker-once-switched");
    let mut driven = Driven::new(&[&Sample, &ColourBalance]);
    driven.open(&path);
    // The black joins the next step, Sample's grain, after colour balance rgb.
    let ready = driven.run([
        Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(1.0),
            instance: 0,
        },
        set("grain", ControlValue::Number(20.0), true),
    ]);
    assert!(failures(&ready).is_empty(), "{ready:?}");
    driven.writes();
    let enabled = |values: &Values| {
        (values.tools.iter())
            .find(|m| m.tool == "colour_balance")
            .is_some_and(|m| m.enabled)
    };
    let before = sources(&driven);
    let events = driven.run([once(
        "colour_balance",
        "white_point",
        Region::Point([0.1, 0.1]),
    )]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(enabled(values(&events)));
    assert!(
        !events.iter().any(|e| matches!(e, Event::History(_))),
        "{events:?}"
    );
    let picked = driven.picked();
    let reading = (driven.engine.pickers)
        .latest_reading("colour_balance")
        .unwrap();
    assert_eq!(reading.input.max, [0.0; 4], "{reading:?}");
    let history = picked.iter().position(|e| matches!(e, Event::History(_)));
    let ended = picked
        .iter()
        .position(|e| matches!(e, Event::Picker { reading: None, .. }));
    assert!(
        history.is_some_and(|h| ended.is_some_and(|e| h < e)),
        "{picked:?}"
    );
    for event in events.iter().chain(&picked) {
        if let Event::Values(values) = event {
            assert_eq!(number(values, "colour_balance", "white_point"), 0.0);
        }
    }
    let after = sources(&driven);
    assert_eq!(
        after[before.len()..],
        [(StepSource::Auto, "colour_balance".to_owned())]
    );
    assert_eq!(written(&driven.writes()).len(), 1);
    let undone = driven.run([Command::Undo]);
    assert!(!enabled(values(&undone)));
    remove(&path);
}

/// A one-shot pick is refused with `On`'s reasons, writing nothing, making no step and
/// leaving nothing on: before the photo is live, for a picker no tool declares, one of a
/// tool the session lacks, the Colour picker's, a setting no picker of the tool reads,
/// while a tool is hidden, a picker not ready, and on a photo open for viewing only.
#[test]
fn a_one_shot_pick_is_refused_with_on_s_reasons() {
    use apertrust_tools::processing::exposure::Exposure;
    let refused = |events: &[Event]| match &failures(events)[..] {
        [error] => format!("{error:?}"),
        _ => panic!("{events:?}"),
    };
    let at = Region::Point([0.5, 0.5]);
    let path = scratch("picker-once-refused");
    let mut driven = Driven::new(&[&Orientation, &Sample]);
    assert_eq!(
        refused(&driven.run([once("sample", "brightness", at)])),
        "NotLive"
    );
    driven.open(&path);
    driven.writes();
    let before = sources(&driven);
    let colour = picker(PhotoModeCommand::Once {
        mode: PhotoModeRef::ColourPicker,
        region: at,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    });
    let mut unread = once("sample", "brightness", at);
    if let Command::PhotoMode(PhotoModeCommand::Once { settings, .. }) = &mut unread {
        *settings = vec![("target", ControlValue::Number(50.0))];
    }
    let cases = [
        (once("sample", "contrast", at), "UnknownPhotoMode"),
        (once("exposure", "exposure", at), "UnknownPhotoMode"),
        (colour, "UnknownPhotoMode"),
        (unread, "UnknownSetting(\"target\")"),
    ];
    for (command, reason) in cases {
        assert_eq!(refused(&driven.run([command])), reason);
        assert!(!driven.engine.pickers.on());
    }
    // While `Hide` hides a tool.
    driven.run([hide("orientation", true)]);
    assert_eq!(
        refused(&driven.run([once("sample", "brightness", at)])),
        "Hidden"
    );
    driven.run([hide("orientation", false)]);
    assert!(driven.picked().is_empty());
    assert_eq!(sources(&driven), before);
    assert!(written(&driven.writes()).is_empty());
    remove(&path);

    // Exposure's picker toward a reference with none set.
    let path = scratch("picker-once-not-ready");
    let mut driven = Driven::new(&[&Exposure]);
    driven.open(&path);
    let mut not_ready = once("exposure", "exposure", at);
    if let Command::PhotoMode(PhotoModeCommand::Once { settings, .. }) = &mut not_ready {
        *settings = toward_reference(None);
    }
    assert_eq!(refused(&driven.run([not_ready])), "NotReady");
    assert!(!driven.engine.pickers.on());
    remove(&path);

    // On a photo open for viewing only.
    let path = scratch("picker-once-view-only");
    let newer = brightened("0.9.0").replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    std::fs::write(sidecar::path_for(&path), newer).unwrap();
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([once("sample", "brightness", at)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::ViewOnly(_)]),
        "{events:?}"
    );
    assert!(!driven.engine.pickers.on());
    remove(&path);
}

/// A one-shot pick's region is mapped through the geometry as every picker's is: a point
/// on a photo turned clockwise reads the part of the scene it read upright, and what `On`
/// and a move there read, bit for bit, its region drawn where it was sent; an area
/// picker's click starts its area on the turned photo's shape.
#[test]
fn a_one_shot_pick_maps_its_region_through_the_geometry() {
    let path = scratch("picker-once-turned");
    let mut driven = Driven::new(&[&Orientation, &Sample]);
    driven.open(&path);
    // The scene's (0.3, 0.45), upright, then turned clockwise, where it shows at (1 − y, x).
    let input = |driven: &mut Driven, at: [f32; 2]| {
        driven.run([once("sample", "show", Region::Point(at))]);
        let picked = driven.picked();
        let reading = readings(&picked)[0].clone().expect("a reading");
        assert!(same(reading.region, Region::Point(at)), "{reading:?}");
        reading.tool.and_then(|part| part.input).expect("its input")
    };
    let upright = input(&mut driven, [0.3, 0.45]);
    let turned = driven.run([Command::SetControl {
        tool: "orientation".to_owned(),
        control: "transform".to_owned(),
        value: ControlValue::Choice(6),
        done: true,
    }]);
    let [width, height] = values(&turned).extent;
    assert_eq!(bits(&input(&mut driven, [0.55, 0.3])), bits(&upright));
    let at = [0.75, 0.25];
    driven.run([once("sample", "show", Region::Point(at))]);
    let picked = driven.picked();
    let once_read = readings(&picked)[0].clone().expect("a reading");
    assert!(same(once_read.region, Region::Point(at)), "{once_read:?}");
    driven.run([on_tool("show", false)]);
    driven.picked();
    driven.run([point(at)]);
    let picked = driven.picked();
    let want = latest(&picked);
    let read = once_read.tool.expect("its tool part");
    assert_eq!(bits(&read.input.unwrap()), bits(&want.input.unwrap()));
    driven.run([picker(PhotoModeCommand::Off)]);
    // An area picker's click: as tall in the turned photo's pixels as 2 % of its width.
    driven.run([once("sample", "brightness", Region::Point(at))]);
    let picked = driven.picked();
    let reading = readings(&picked)[0].as_ref().expect("a reading");
    let pressed = Region::Area(Region::pressed(at, width as f32 / height as f32));
    assert!(same(reading.region, pressed), "{reading:?}");
    remove(&path);
}

/// The first pass's picker cursors' tools: White balance's one-shot pick on the synthetic
/// raw writes the coefficients that make the area a click starts neutral, from image area,
/// and Exposure's sets its exposure; each one step of its tool, of source Auto, saved
/// through it.
#[test]
fn white_balance_s_and_exposure_s_one_shot_picks_are_one_step_each() {
    use apertrust_tools::processing::exposure::Exposure;
    use apertrust_tools::processing::white_balance::{SETTINGS, WhiteBalance};

    use crate::history::StepSource;
    let path = scratch("picker-once-tools");
    let mut driven = Driven::new(&[&WhiteBalance, &Exposure]);
    let opened = driven.open(&path);
    let exposure = number(values(&opened), "exposure", "exposure");
    driven.writes();
    let before = sources(&driven);
    let at = Region::Point([0.5, 0.5]);

    driven.run([once("white_balance", "spot", at)]);
    let command = driven.engine.applied;
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    let from_image_area = SETTINGS.iter().position(|o| *o == "picked_area").unwrap() as u32;
    assert_eq!(
        control(values(&picked), "white_balance", "light").value,
        ControlValue::Choice(from_image_area)
    );
    let m = latest(&picked).input.expect("its input read").mean;
    let inverse = |mean: f32| if mean > 0.001 { 1.0 / mean } else { 1.0 };
    for (c, id) in ["red", "green", "blue"].into_iter().enumerate() {
        let expected = match c {
            1 => 1.0,
            _ => (inverse(m[c]) / inverse(m[1])).clamp(0.0, 8.0),
        };
        let picked = number(values(&picked), "white_balance", id);
        assert!(
            (picked - expected).abs() <= 1e-6,
            "{id}: {picked} against {expected}"
        );
    }
    assert!(saved_through(&driven.writes()).is_some_and(|t| t >= command));

    driven.run([once("exposure", "exposure", at)]);
    let command = driven.engine.applied;
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    assert_ne!(number(values(&picked), "exposure", "exposure"), exposure);
    assert!(saved_through(&driven.writes()).is_some_and(|t| t >= command));

    let after = sources(&driven);
    assert_eq!(
        after[before.len()..],
        [
            (StepSource::Auto, "white_balance".to_owned()),
            (StepSource::Auto, "exposure".to_owned())
        ]
    );
    assert!(!driven.engine.pickers.on());
    remove(&path);
}

/// While only a one-shot pick's picker is on, a move, a switch or a reset is refused as
/// with none on: nothing of a one-shot is left to move.
#[test]
fn a_one_shot_pick_takes_no_moves() {
    let path = scratch("picker-once-no-moves");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([once("sample", "brightness", Region::Point([0.3, 0.4]))]);
    for command in [
        point([0.5, 0.5]),
        area([0.1, 0.1], [0.2, 0.2]),
        picker(PhotoModeCommand::Switch),
        picker(PhotoModeCommand::Reset),
    ] {
        let events = driven.run([command]);
        assert!(
            matches!(failures(&events)[..], [SessionError::NoPicker]),
            "{events:?}"
        );
        assert!(driven.engine.pickers.on());
    }
    driven.picked();
    assert!(!driven.engine.pickers.on());
    remove(&path);
}

/// The source and tool of each step `path`'s file holds, once the writer is done.
fn saved_steps(driven: &Driven, path: &Path) -> Vec<(crate::history::StepSource, String)> {
    use crate::history::{Change, Entry};
    driven.writes();
    let read = sidecar::read(
        &sidecar::path_for(path),
        OPERATIONS,
        &driven.engine.tools,
        &[],
    )
    .expect("the file");
    (read.log.steps().iter())
        .map(|step| match &step.change {
            Change::Entry(Entry::Tool { tool, .. }) => (step.source, tool.clone()),
            other => (step.source, format!("{other:?}")),
        })
        .collect()
}

/// A one-shot pick ended before its reading arrives saves what it turned on as a step of
/// its own, of source Auto: by `Off`, another photo, a close, a second one-shot, and a
/// command on the edit naming its tool, whose step follows it and never takes it in. A
/// command on another tool saves the turning on the same way but leaves the pick on, so
/// its pick is a step of its own once its reading arrives.
#[test]
fn a_one_shot_pick_ended_early_saves_its_turning_on_as_a_step_of_its_own() {
    use crate::history::StepSource;
    let mut driven = Driven::new(&[&Sample, &ColourBalance]);
    let hue = || once("colour_balance", "global_hue", Region::Point([0.5, 0.5]));
    let auto = (StepSource::Auto, "colour_balance".to_owned());
    let other = scratch("picker-once-early-other");
    // Each with the tool of the person's step that follows, if any, and whether the pick
    // still writes after it.
    let cases: [(&str, Command, Option<&str>, bool); 6] = [
        ("off", picker(PhotoModeCommand::Off), None, false),
        ("open", Command::Open(other.clone()), None, false),
        ("close", Command::Close, None, false),
        (
            "once",
            once("sample", "show", Region::Point([0.3, 0.4])),
            None,
            false,
        ),
        (
            "its tool",
            Command::SetControl {
                tool: "colour_balance".to_owned(),
                control: "white_point".to_owned(),
                value: ControlValue::Number(1.0),
                done: true,
            },
            Some("colour_balance"),
            false,
        ),
        (
            "another tool",
            set("brightness", ControlValue::Number(0.5), true),
            Some("sample"),
            true,
        ),
    ];
    for (name, ender, then, picks) in cases {
        let path = scratch(&format!("picker-once-early-{}", name.replace(' ', "-")));
        driven.open(&path);
        let events = driven.run([hue(), ender]);
        assert!(failures(&events).is_empty(), "{name}: {events:?}");
        // The step it made is sent, whatever ended it.
        assert!(
            events.iter().any(|e| matches!(e, Event::History(_))),
            "{name}: {events:?}"
        );
        driven.picked();
        assert!(!driven.engine.pickers.on(), "{name}");
        let steps = saved_steps(&driven, &path);
        let made: Vec<_> = (steps.into_iter())
            .filter(|(source, _)| *source != StepSource::Default)
            .collect();
        let then = then.map(|tool| (StepSource::You, tool.to_owned()));
        let after = picks.then(|| auto.clone());
        let want: Vec<_> = [auto.clone()]
            .into_iter()
            .chain(then)
            .chain(after)
            .collect();
        assert_eq!(made, want, "{name}");
        remove(&path);
    }
    remove(&other);
}

/// A switched tool, off by default, with a picker on grain's input that writes its level
/// as [`Configured`]'s does: it owns grain's strength, so grain runs while it is on, and
/// binds nothing.
struct Switched;

static SWITCHED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "switched",
        &[Tab {
            id: None,
            rows: &[Row::Slider(Slider::new("level").end(End::Picker("level")))],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &[Control {
        id: "level",
        kind: ControlKind::Number {
            min: 0.0,
            max: 10.0,
            step: 0.01,
            default: 0.0,
        },
        unit: None,
        unported: false,
    }],
    preset_rows: &[],
    views: &[],
    pickers: &[Picker {
        id: "level",
        operation: "grain",
        kind: PickerKind::Area,
        denoise: false,
        output: false,
        space: Space::Operation,
        keep: false,
        writes: &["level"],
        settings: &[],
        words_by: None,
        once: None,
        icon: None,
    }],
    facts: None,
};

static SWITCHED_OWNS: [Owned; 1] = [Owned::new("grain", "strength")];

impl ProcessingTool for Switched {
    fn definition(&self) -> &'static ProcessingDefinition {
        &SWITCHED
    }

    fn owns(&self) -> &'static [Owned] {
        &SWITCHED_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn pick(
        &self,
        picker: &str,
        reading: &apertrust_tools::pick::Reading,
        values: &Controls,
        image: &ImageContext,
        settings: &[(&str, ControlValue)],
        channel: Option<&str>,
        last: Option<&apertrust_tools::pick::Reading>,
        keys: PickKeys,
    ) -> Option<apertrust_tools::pick::Picked> {
        let mut picked = (Configured.pick(
            picker, reading, values, image, settings, channel, last, keys,
        ))?;
        picked.shown.settings.clear();
        Some(picked)
    }
}

/// A one-shot pick of a switched tool that is off, outside the default steps, whose pick
/// writes: the turning on and the pick's write one step of the tool, of source Auto.
#[test]
fn a_one_shot_pick_of_a_tool_that_is_off_is_one_step_with_its_write() {
    use crate::history::StepSource;
    let path = scratch("picker-once-off-writes");
    let mut driven = Driven::new(&[&Switched]);
    let opened = driven.open(&path);
    let enabled = |values: &Values| {
        (values.tools.iter())
            .find(|m| m.tool == "switched")
            .is_some_and(|m| m.enabled)
    };
    assert!(!enabled(values(&opened)));
    let before = sources(&driven);
    let events = driven.run([once("switched", "level", Region::Point([0.5, 0.5]))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    assert!(enabled(values(&picked)));
    assert_ne!(number(values(&picked), "switched", "level"), 0.0);
    let after = sources(&driven);
    assert_eq!(
        after[before.len()..],
        [(StepSource::Auto, "switched".to_owned())]
    );
    let undone = driven.run([Command::Undo]);
    assert!(!enabled(values(&undone)));
    remove(&path);
}

/// A move through the history before a one-shot pick's reading arrives, Undo, Redo or
/// `GoTo`, or a rewrite of it, Compress, Truncate or Discard History, ends it as `Off` would: its turning on a step of its own, which the move takes
/// back or puts back, and its reading, arriving after, writing nothing, so the steps the
/// move left after the end stay for Redo.
#[test]
fn a_move_through_the_history_ends_a_one_shot_pick_before_its_reading() {
    let path = scratch("picker-once-undo");
    let mut driven = Driven::new(&[&Switched]);
    driven.open(&path);
    driven.writes();
    let enabled = |values: &Values| {
        (values.tools.iter())
            .find(|m| m.tool == "switched")
            .is_some_and(|m| m.enabled)
    };
    let events = driven.run([
        once("switched", "level", Region::Point([0.5, 0.5])),
        Command::Undo,
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!enabled(values(&events)));
    assert!(!driven.engine.pickers.on());
    // Its step's `History` after the batch's values, and one write, the move's.
    let at = |f: fn(&Event) -> bool| events.iter().position(f);
    let values_at = at(|e| matches!(e, Event::Values(_)));
    assert!(
        at(|e| matches!(e, Event::History(_))) > values_at,
        "{events:?}"
    );
    assert_eq!(written(&driven.writes()).len(), 1);
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    assert!(
        !picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    let redone = driven.run([Command::Redo]);
    assert!(failures(&redone).is_empty(), "{redone:?}");
    assert!(enabled(values(&redone)));
    assert_eq!(number(values(&redone), "switched", "level"), 0.0);
    remove(&path);

    // A tool already on: the Undo takes back the step before, and Redo puts it back.
    let path = scratch("picker-once-undo-on");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(0.4), true)]);
    let events = driven.run([
        once("sample", "brightness", Region::Point([0.3, 0.4])),
        Command::Undo,
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!driven.engine.pickers.on());
    let picked = driven.picked();
    assert!(
        !picked.iter().any(|e| matches!(e, Event::Values(_))),
        "{picked:?}"
    );
    let redone = driven.run([Command::Redo]);
    assert!(failures(&redone).is_empty(), "{redone:?}");
    assert_eq!(number(values(&redone), "sample", "brightness"), 0.4);
    remove(&path);

    // Compress, Truncate and Discard History end it too: its reading writes nothing on
    // the log they leave.
    for rewrite in [
        Command::Compress { up_to: None },
        Command::Truncate { after: None },
        Command::DiscardHistory,
    ] {
        let path = scratch("picker-once-rewrite");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let events = driven.run([
            once("sample", "brightness", Region::Point([0.3, 0.4])),
            rewrite.clone(),
        ]);
        assert!(failures(&events).is_empty(), "{rewrite:?}: {events:?}");
        assert!(!driven.engine.pickers.on(), "{rewrite:?}");
        let picked = driven.picked();
        assert!(
            !picked.iter().any(|e| matches!(e, Event::Values(_))),
            "{rewrite:?}: {picked:?}"
        );
        remove(&path);
    }
}

/// The pickers failing while a one-shot pick's turning on is held save it as a step of
/// its own and send the `History` it made, as `Off` does.
#[test]
fn the_pickers_failing_send_the_step_a_held_one_shot_made() {
    use crate::history::StepSource;
    let path = scratch("picker-once-failed");
    let mut driven = Driven::new(&[&Switched]);
    driven.open(&path);
    let before = sources(&driven);
    let events = driven.run([once("switched", "level", Region::Point([0.5, 0.5]))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut events = Vec::new();
    driven
        .engine
        .pickers_fail("refused".to_owned(), &mut events);
    assert!(
        events.iter().any(|e| matches!(e, Event::History(_))),
        "{events:?}"
    );
    let after = sources(&driven);
    assert_eq!(
        after[before.len()..],
        [(StepSource::Auto, "switched".to_owned())]
    );
    remove(&path);
}

/// Colour calibration's `light` picker on the Adaptation tab, with the Picker group's settings.
fn on_illuminant(settings: Vec<(&'static str, ControlValue)>) -> Command {
    on_calibration("light", settings)
}

/// Colour calibration's `picker` ("light" or "reference") with the Picker group's settings.
fn on_calibration(picker_id: &'static str, settings: Vec<(&'static str, ControlValue)>) -> Command {
    picker(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "colour_calibration",
            mode: picker_id,
        },
        area: true,
        keys: PickKeys::default(),
        settings,
        channel: None,
    })
}

/// The Picker group toward Neutral, darktable's middle grey.
fn neutral_target() -> Vec<(&'static str, ControlValue)> {
    vec![("picker_target", ControlValue::Choice(0))]
}

/// The Picker group toward a colour of this chroma, at L 50 and a hue of 40°.
fn colour_target(chroma: f32) -> Vec<(&'static str, ControlValue)> {
    vec![
        ("picker_target", ControlValue::Choice(1)),
        ("target_chroma", ControlValue::Number(chroma)),
        ("target_hue", ControlValue::Number(40.0)),
    ]
}

/// The Picker group toward a reference of L 62, h 40 and c 20, or with none set.
fn reference_target(set: bool) -> Vec<(&'static str, ControlValue)> {
    let mut settings = vec![("picker_target", ControlValue::Choice(2))];
    if set {
        settings.extend([
            ("reference_lightness", ControlValue::Number(62.0)),
            ("reference_hue", ControlValue::Number(40.0)),
            ("reference_chroma", ControlValue::Number(20.0)),
        ]);
    }
    settings
}

/// Every control of Colour calibration as `values` report it.
fn colour_calibration(values: &Values) -> Controls {
    let tool = (values.tools.iter())
        .find(|tool| tool.tool == "colour_calibration")
        .unwrap();
    let mut controls = Controls::new();
    for control in &tool.controls {
        controls.set(control.control, control.value.clone());
    }
    controls
}

/// Colour calibration's `light` picker writes the custom illuminant, `x`, `y` and
/// `temperature`, as its pick gives them for the reading, in one step of source Auto;
/// `Settings` of a new target applies that reading again, one step more; toward a
/// reference with none set its `On` is refused, `NotReady`; its `reference` picker writes
/// nothing, handing the L, h and c of the area back with no step. The pick is handed the
/// photo as the session hands the tools, with what White balance applies: after a White
/// balance move, the reference measured at From White balance is the pick's through the
/// moved light.
#[test]
fn colour_calibration_s_picker_sets_the_illuminant_in_one_step() {
    use apertrust_tools::processing::colour_calibration::ColourCalibration;
    use apertrust_tools::processing::white_balance::WhiteBalance;

    use crate::history::StepSource;
    let path = scratch("picker-colour-calibration");
    let mut driven = Driven::new(&[&WhiteBalance, &ColourCalibration]);
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        (open.history.log().steps().iter())
            .map(|step| step.source)
            .collect::<Vec<_>>()
    };
    let opened = driven.open(&path);
    let untouched = colour_calibration(values(&opened));
    let before = steps(&driven);
    // What the tool's pick writes for the reading the session measured.
    let expected =
        |driven: &Driven, picker: &str, values: &Controls, settings: &[(&str, ControlValue)]| {
            let reading = driven
                .engine
                .pickers
                .latest_reading("colour_calibration")
                .unwrap();
            let open = driven.engine.open.as_ref().unwrap();
            let (tools, operations) = (&driven.engine.tools, driven.engine.operations);
            let image = crate::session::for_tool(
                &ColourCalibration,
                &open.edit,
                tools,
                operations,
                &open.image,
                &Base::new(OPERATIONS, &open.image),
            );
            ColourCalibration
                .pick(
                    picker,
                    reading,
                    values,
                    &image,
                    settings,
                    None,
                    None,
                    PickKeys::default(),
                )
                .unwrap()
        };
    let mut events = driven.run([on_illuminant(neutral_target())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = colour_calibration(values(&events));
    let wanted = expected(&driven, "light", &untouched, &neutral_target());
    let written: Vec<&str> = wanted.writes.iter().map(|(id, _)| id).collect();
    assert_eq!(written.len(), 4, "{written:?}");
    for (id, value) in wanted.writes.iter() {
        assert_eq!(picked.get(id), Some(value), "{id}");
    }
    assert_ne!(picked.get("x"), untouched.get("x"));
    let after = steps(&driven);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert_eq!(after.last(), Some(&StepSource::Auto));

    // A target of colour: the latest reading applied again toward it, one step more.
    let mut events = driven.run([picker(PhotoModeCommand::Settings {
        tool: "colour_calibration",
        settings: colour_target(20.0),
    })]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let again = colour_calibration(values(&events));
    let wanted = expected(&driven, "light", &picked, &colour_target(20.0));
    for (id, value) in wanted.writes.iter() {
        assert_eq!(again.get(id), Some(value), "{id}");
    }
    assert_ne!(again.get("x"), picked.get("x"));
    assert_eq!(steps(&driven).len(), after.len() + 1);

    // Toward a reference with none set it cannot start.
    driven.run([picker(PhotoModeCommand::Off)]);
    let counted = steps(&driven).len();
    let events = driven.run([on_illuminant(reference_target(false))]);
    assert_eq!(refused(&events), "NotReady");
    assert!(!driven.engine.pickers.on());
    // The reference picker writes nothing and hands the area's L, h and c back, no step.
    let mut events = driven.run([on_calibration("reference", Vec::new())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let shown = readings(&events)
        .into_iter()
        .rev()
        .find_map(|reading| reading.as_ref()?.tool.as_ref()?.picked.clone())
        .unwrap_or_else(|| panic!("a pick shown in {events:?}"));
    let ids: Vec<&str> = shown.settings.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids,
        ["reference_lightness", "reference_hue", "reference_chroma"]
    );
    assert_eq!(steps(&driven).len(), counted);
    for event in &events {
        if let Event::Values(values) = event {
            assert_eq!(colour_calibration(values), again);
        }
    }
    // With one set, the picker starts and corrects toward it, one step.
    driven.run([picker(PhotoModeCommand::Off)]);
    let mut events = driven.run([on_illuminant(reference_target(true))]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.pickers.on());
    let toward = colour_calibration(values(&events));
    let wanted = expected(&driven, "light", &again, &reference_target(true));
    for (id, value) in wanted.writes.iter() {
        assert_eq!(toward.get(id), Some(value), "{id}");
    }
    assert_eq!(steps(&driven).len(), counted + 1);

    // After a White balance move, at From White balance, the reference measured is the
    // pick's on the photo as the session hands it, through the light White balance now
    // applies.
    driven.run([picker(PhotoModeCommand::Off)]);
    let set = |tool: &str, control: &str, value| Command::SetControl {
        tool: tool.to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    let events = driven.run([
        set("white_balance", "red", ControlValue::Number(2.6)),
        set("colour_calibration", "light", ControlValue::Choice(9)),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let following = colour_calibration(values(&events));
    let mut events = driven.run([on_calibration("reference", Vec::new())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let shown = readings(&events)
        .into_iter()
        .rev()
        .find_map(|reading| reading.as_ref()?.tool.as_ref()?.picked.clone())
        .unwrap_or_else(|| panic!("a pick shown in {events:?}"));
    let wanted = expected(&driven, "reference", &following, &[]);
    assert_eq!(shown.settings, wanted.shown.settings);
    remove(&path);
}

/// Colour calibration's light picker sits in the readout row, which no adaptation hides
/// with the light, as darktable's `_update_illuminants` hides its picker: with it on,
/// Method set to None turns it off, writing no light after it; its `On` is refused while
/// None holds, the refusal `NotReady`, and accepted again with an adaptation. The
/// reference row's picker, in the Picker group, stays offered with none.
#[test]
fn colour_calibration_s_light_picker_is_refused_and_turned_off_with_no_adaptation() {
    use apertrust_tools::processing::colour_calibration::{ADAPTATIONS, ColourCalibration};
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let path = scratch("picker-no-adaptation");
    let mut driven = Driven::new(&[&WhiteBalance, &ColourCalibration]);
    driven.open(&path);
    let method = |option: &str| Command::SetControl {
        tool: "colour_calibration".to_owned(),
        control: "method".to_owned(),
        value: ControlValue::Choice(
            (ADAPTATIONS.iter())
                .position(|listed| *listed == option)
                .unwrap() as u32,
        ),
        done: true,
    };
    let mut events = driven.run([on_illuminant(neutral_target())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.pickers.on());
    // None: the picker goes off with the change, and cannot start again.
    let events = driven.run([method("none")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!driven.engine.pickers.on(), "the picker stays on");
    assert!(end(&events).is_some(), "{events:?}");
    let events = driven.run([on_illuminant(neutral_target())]);
    assert_eq!(refused(&events), "NotReady");
    assert!(!driven.engine.pickers.on());
    let mut events = driven.run([on_calibration("reference", Vec::new())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        driven.engine.pickers.on(),
        "the reference picker is refused"
    );
    driven.run([picker(PhotoModeCommand::Off)]);
    // An adaptation again: the light picker is offered.
    let events = driven.run([method("best")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut events = driven.run([on_illuminant(neutral_target())]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.pickers.on());
    driven.writes();
    remove(&path);
}

/// Colour calibration's readout is reported with its state, the tool's own for the values
/// and the photo as the session hands it the photo, with what White balance applies, and
/// follows the illuminant as a `SetControl` changes it.
#[test]
fn colour_calibration_s_readout_follows_the_illuminant() {
    use apertrust_tools::processing::colour_calibration::{ColourCalibration, ILLUMINANTS};
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let path = scratch("readout-colour-calibration");
    let mut driven = Driven::new(&[&WhiteBalance, &ColourCalibration]);
    let readout = |values: &Values| {
        let tool = (values.tools.iter())
            .find(|tool| tool.tool == "colour_calibration")
            .unwrap();
        match &tool.readouts[..] {
            [
                ReadoutState {
                    id: "cct",
                    readout: Some(readout),
                },
            ] => *readout,
            other => panic!("{other:?}"),
        }
    };
    let own = |driven: &Driven, values: &Values| {
        let open = driven.engine.open.as_ref().unwrap();
        let (tools, operations) = (&driven.engine.tools, driven.engine.operations);
        let image = crate::session::for_tool(
            &ColourCalibration,
            &open.edit,
            tools,
            operations,
            &open.image,
            &Base::new(OPERATIONS, &open.image),
        );
        ColourCalibration.readout("cct", &colour_calibration(values), &image, None)
    };
    let opened = driven.open(&path);
    let first = readout(values(&opened));
    assert_eq!(Some(first), own(&driven, values(&opened)));
    let at = (ILLUMINANTS.iter()).position(|option| *option == "black_body");
    let planckian = Command::SetControl {
        tool: "colour_calibration".to_owned(),
        control: "light".to_owned(),
        value: ControlValue::Choice(at.unwrap() as u32),
        done: true,
    };
    let events = driven.run([planckian]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let then = readout(values(&events));
    assert_eq!(Some(then), own(&driven, values(&events)));
    assert_ne!(then, first);
    remove(&path);
}

/// Colour balance's controls as `values` report them.
fn colour_balance(values: &Values) -> Controls {
    let tool = (values.tools.iter())
        .find(|tool| tool.tool == "colour_balance")
        .unwrap();
    let mut controls = Controls::new();
    for control in &tool.controls {
        controls.set(control.control, control.value.clone());
    }
    controls
}

/// `On` for Colour balance's picker `id`, an area, `command` held.
fn on_colour_balance(id: &'static str, command: bool) -> Command {
    picker(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "colour_balance",
            mode: id,
        },
        area: true,
        keys: PickKeys {
            command,
            shift: false,
        },
        settings: Vec::new(),
        channel: None,
    })
}

/// Colour balance's Global hue picker on the tool off: `On` with Ctrl held
/// turns it on and writes the area's own hue, darktable's below 0° here, wrapped onto 0°
/// to 360°, and its chroma, as the tool's pick gives them for the reading the session
/// measured, a step of source Auto after the turning on's; `On` again with no key held
/// writes the opposite hue, half a turn away.
#[test]
fn colour_balance_s_hue_picker_turns_it_on_and_writes_its_hue_wrapped() {
    use crate::history::StepSource;
    let path = scratch("picker-colour-balance-hue");
    let mut driven = Driven::new(&[&ColourBalance]);
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        (open.history.log().steps().iter())
            .map(|step| step.source)
            .collect::<Vec<_>>()
    };
    let enabled = |values: &Values| {
        (values.tools.iter())
            .find(|tool| tool.tool == "colour_balance")
            .is_some_and(|tool| tool.enabled)
    };
    let opened = driven.open(&path);
    assert!(!enabled(values(&opened)));
    let before = steps(&driven);
    // The tool's own pick of the reading the session measured, `command` held.
    let expected = |driven: &Driven, command: bool| {
        let reading = (driven.engine.pickers)
            .latest_reading("colour_balance")
            .unwrap();
        let image = &driven.engine.open.as_ref().unwrap().image;
        let keys = PickKeys {
            command,
            shift: false,
        };
        let picked = ColourBalance
            .pick(
                "global_hue",
                reading,
                &Controls::new(),
                image,
                &[],
                None,
                None,
                keys,
            )
            .unwrap();
        (
            picked.writes.number("global_hue"),
            picked.writes.number("global_chroma"),
        )
    };
    // Turned on by `On`, a change of its own, then its first reading's pick, another.
    let mut events = driven.run([on_colour_balance("global_hue", true)]);
    assert!(enabled(values(&events)));
    assert_eq!(steps(&driven)[before.len()..], [StepSource::Auto]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let own = colour_balance(values(&events));
    let (hue, chroma) = expected(&driven, true);
    assert!(hue < 0.0, "{hue}");
    assert_eq!(own.number("global_hue"), hue.rem_euclid(360.0));
    assert_eq!(own.number("global_chroma"), chroma);
    let after = steps(&driven);
    assert_eq!(after[..before.len()], before[..]);
    assert_eq!(after[before.len()..], [StepSource::Auto, StepSource::Auto]);

    // With no key held, the opposite.
    let mut events = driven.run([on_colour_balance("global_hue", false)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let opposite = colour_balance(values(&events));
    let (hue, _) = expected(&driven, false);
    assert!((0.0..360.0).contains(&hue), "{hue}");
    assert_eq!(opposite.number("global_hue"), hue);
    let apart = (opposite.number("global_hue") - own.number("global_hue")).rem_euclid(360.0);
    assert!((apart - 180.0).abs() < 1e-3, "{apart}");
    remove(&path);
}

/// A press that leaves a one-kind picker's area where it is with other keys held is read
/// again, its keys applied: Colour balance's hue picker, given the area with no key,
/// writes the area's own hue as Ctrl is held on the same area (decision 105).
#[test]
fn the_same_area_with_other_keys_is_applied_again() {
    let path = scratch("picker-same-area-keys");
    let mut driven = Driven::new(&[&ColourBalance]);
    driven.open(&path);
    driven.run([on_colour_balance("global_hue", false)]);
    driven.picked();
    let pressed = |command| {
        picker(PhotoModeCommand::Area {
            from: [0.2, 0.2],
            to: [0.5, 0.5],
            done: true,
            keys: PickKeys {
                command,
                shift: false,
            },
        })
    };
    let hue = |driven: &mut Driven, command| {
        let mut events = driven.run([pressed(command)]);
        events.extend(driven.picked());
        assert!(failures(&events).is_empty(), "{events:?}");
        let reading = (driven.engine.pickers)
            .latest_reading("colour_balance")
            .unwrap();
        let image = &driven.engine.open.as_ref().unwrap().image;
        let keys = PickKeys {
            command,
            shift: false,
        };
        let picked = (ColourBalance)
            .pick(
                "global_hue",
                reading,
                &Controls::new(),
                image,
                &[],
                None,
                None,
                keys,
            )
            .unwrap();
        let written = (events.iter().rev())
            .find_map(|event| match event {
                Event::Values(values) => Some(colour_balance(values).number("global_hue")),
                _ => None,
            })
            .expect("the hue written");
        (
            written,
            picked.writes.number("global_hue").rem_euclid(360.0),
        )
    };
    let (written, opposite) = hue(&mut driven, false);
    assert_eq!(written, opposite);
    let (written, own) = hue(&mut driven, true);
    assert_eq!(written, own);
    assert!(((own - opposite).rem_euclid(360.0) - 180.0).abs() < 1e-3);
    remove(&path);
}

/// Colour balance's White point picker on an area that is black at the operation's
/// input, exposure's black set at 1: `log2` of its luminance, 0, is not finite, so the
/// session writes nothing for it, and with the tool on already makes no step.
#[test]
fn colour_balance_s_white_point_of_a_black_area_writes_nothing() {
    let path = scratch("picker-colour-balance-black");
    let mut driven = Driven::new(&[&ColourBalance]);
    let steps = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        open.history.log().steps().len()
    };
    driven.open(&path);
    let events = driven.run([
        Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(1.0),
            instance: 0,
        },
        Command::SetControl {
            tool: "colour_balance".to_owned(),
            control: "contrast".to_owned(),
            value: ControlValue::Number(10.0),
            done: true,
        },
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = (steps(&driven), colour_balance(values(&events)));
    let mut events = driven.run([once(
        "colour_balance",
        "white_point",
        Region::Point([0.1, 0.1]),
    )]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let reading = (driven.engine.pickers)
        .latest_reading("colour_balance")
        .unwrap();
    assert_eq!(reading.input.max, [0.0; 4], "{reading:?}");
    let image = &driven.engine.open.as_ref().unwrap().image;
    let picked = (ColourBalance)
        .pick(
            "white_point",
            reading,
            &Controls::new(),
            image,
            &[],
            None,
            None,
            PickKeys::default(),
        )
        .unwrap();
    assert!(!picked.writes.number("white_point").is_finite());
    assert!(
        !events.iter().any(|e| matches!(e, Event::History(_))),
        "{events:?}"
    );
    for event in &events {
        if let Event::Values(values) = event {
            assert_eq!(colour_balance(values), before.1);
        }
    }
    assert_eq!(steps(&driven), before.0);
    remove(&path);
}

/// AgX's control `id` set to `value`, done.
fn set_agx(id: &str, value: f32) -> Command {
    Command::SetControl {
        tool: "dynamic_range".to_owned(),
        control: id.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    }
}

/// darktable's white and black relative exposure from `reading`, in f64, at Fit margin
/// scaling `scaling` in percent: `log2(max(ε, v) / 0.18) · (1 + s)` of the maximum's
/// largest channel and the minimum's smallest, each held to darktable's bounds
/// (`agx.c:1135-1160`).
fn auto_tuned(reading: &apertrust_tools::pick::Reading, scaling: f32) -> (f64, f64) {
    let s = 1.0 + f64::from(scaling) / 100.0;
    let ev = |v: f32| (f64::from(v).max(1e-6) / 0.18).log2() * s;
    let [r, g, b, _] = reading.input.max;
    let white = ev(r.max(g).max(b)).clamp(0.1, 20.0);
    let [r, g, b, _] = reading.input.min;
    let black = ev(r.min(g).min(b)).clamp(-20.0, -0.1);
    (white, black)
}

/// AgX's Fit to photo, `On` for its `agx_fit_to_photo` picker: one step of the tool, source Auto,
/// writing white and black relative exposure from the reading the session measured at
/// AgX's input, within 1e-5 EV of darktable's arithmetic, and the pivot, set at +6.4 EV,
/// clamped into the new range, kept. Fit margin set by `SetControl` scales
/// the next pick's range, and writes nothing into it itself.
#[test]
fn agx_s_auto_tune_levels_writes_both_exposures_and_the_clamped_pivot_as_one_step() {
    use crate::history::StepSource;
    use apertrust_tools::processing::dynamic_range::DynamicRange;
    let path = scratch("picker-agx-range");
    let mut driven = Driven::on_agx(&[&DynamicRange]);
    driven.open(&path);
    // Exposure at −1 EV, so the photo spans mid-grey at AgX's input and neither exposure
    // is held at darktable's bounds.
    let events = driven.run([
        Command::Set {
            operation: "exposure".to_owned(),
            param: "exposure".to_owned(),
            value: Value::Float(-1.0),
            instance: 0,
        },
        set_agx("agx_subject_exposure", 6.4),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = sources(&driven);
    let mut events = driven.run([on_picker("dynamic_range", "agx_fit_to_photo", true)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let after = sources(&driven);
    assert_eq!(after[..before.len()], before[..]);
    assert_eq!(
        after[before.len()..],
        [(StepSource::Auto, "dynamic_range".to_owned())]
    );
    let step = {
        use crate::history::{Change, Entry};
        let open = driven.engine.open.as_ref().unwrap();
        match &open.history.log().steps().last().unwrap().change {
            Change::Entry(Entry::Tool { values, .. }) => values.clone(),
            other => panic!("{other:?}"),
        }
    };
    let reading = *driven
        .engine
        .pickers
        .latest_reading("dynamic_range")
        .unwrap();
    let (white, black) = auto_tuned(&reading, 10.0);
    assert!(white > 0.1 && black < -0.1, "{white}, {black}: {reading:?}");
    let shown = values(&events);
    let (got_white, got_black) = (
        number(shown, "dynamic_range", "agx_white_point"),
        number(shown, "dynamic_range", "agx_black_point"),
    );
    assert!(
        (f64::from(got_white) - white).abs() <= 1e-5,
        "{got_white} for {white}"
    );
    assert!(
        (f64::from(got_black) - black).abs() <= 1e-5,
        "{got_black} for {black}"
    );
    // The synthetic photo's brightest reads below +6.4 EV: the pivot is held at white.
    assert!(white < 6.4, "{white}");
    assert_eq!(
        number(shown, "dynamic_range", "agx_subject_exposure"),
        got_white
    );
    for (control, value) in [
        ("agx_white_point", got_white),
        ("agx_black_point", got_black),
        ("agx_subject_exposure", got_white),
    ] {
        assert_eq!(step.number(control), Some(value), "{control}");
        assert_eq!(step.mark(control), Some(apertrust_tools::Mark::Kept));
    }

    // Fit margin at +50 %: no write into the range, then a range half as wide
    // again as unscaled at the next pick.
    let events = driven.run([set_agx("agx_fit_margin", 50.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let shown = values(&events);
    assert_eq!(number(shown, "dynamic_range", "agx_white_point"), got_white);
    assert_eq!(number(shown, "dynamic_range", "agx_black_point"), got_black);
    let mut events = driven.run([on_picker("dynamic_range", "agx_fit_to_photo", true)]);
    events.extend(driven.picked());
    assert!(failures(&events).is_empty(), "{events:?}");
    let reading = *driven
        .engine
        .pickers
        .latest_reading("dynamic_range")
        .unwrap();
    let (white, black) = auto_tuned(&reading, 50.0);
    let shown = values(&events);
    let (got_white, got_black) = (
        number(shown, "dynamic_range", "agx_white_point"),
        number(shown, "dynamic_range", "agx_black_point"),
    );
    assert!(
        (f64::from(got_white) - white).abs() <= 1e-5,
        "{got_white} for {white}"
    );
    assert!(
        (f64::from(got_black) - black).abs() <= 1e-5,
        "{got_black} for {black}"
    );
    let (unscaled_white, unscaled_black) = auto_tuned(&reading, 0.0);
    assert!((white - 1.5 * unscaled_white).abs() <= 1e-5, "{white}");
    assert!((black - 1.5 * unscaled_black).abs() <= 1e-5, "{black}");
    remove(&path);
}
