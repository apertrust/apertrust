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

//! A reading Adjust photo mode through the session (decision 139), the Tone equalizer's
//! Adjust on the photo: its places, the pointer's and the fixed one, the fixed one kept in
//! the original image's coordinates through a rotation, the pointer held still reading what
//! a change of the geometry, its undo and its redo put under it, both mapped into a cropped
//! photo's window; its
//! reading after a move with no frame, one sample-only render a turn; none while its
//! tool is off; a moved place unread until its own reading, a move within a pixel still
//! read; reading on as the viewport grows; the places cleared as the mode turns off; the
//! fixed place dropped with its photo; `Pointer` refused with no such mode on; the tool's
//! marks at the places read.

use apertrust_plugin::ReadoutPlace;
use apertrust_tools::photo_modes::{Mark, Shape, Style};
use apertrust_tools::processing::crop::Crop;
use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
use apertrust_tools::processing::tone_equalizer::ToneEqualizer;

use super::*;
use crate::picker::{PhotoModeOn, Place};

static EQUALIZING: &[&dyn ProcessingTool] = &[&ToneEqualizer];
static ROTATING: &[&dyn ProcessingTool] = &[&RotateAndPerspective, &ToneEqualizer];
static CROPPING: &[&dyn ProcessingTool] = &[&Crop, &ToneEqualizer];

/// The Tone equalizer's Adjust on the photo.
const ADJUST: PhotoModeRef = PhotoModeRef::Tool {
    tool: "tone_equalizer",
    mode: "adjust_on_the_photo",
};

fn photo_mode(command: PhotoModeCommand) -> Command {
    Command::PhotoMode(command)
}

fn on(mode: PhotoModeRef) -> Command {
    photo_mode(PhotoModeCommand::On {
        mode,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

fn pointer(at: Option<[f32; 2]>) -> Command {
    photo_mode(PhotoModeCommand::Pointer { at })
}

fn point(at: [f32; 2]) -> Command {
    photo_mode(PhotoModeCommand::Point {
        at,
        done: true,
        keys: PickKeys::default(),
    })
}

fn area(from: [f32; 2], to: [f32; 2]) -> Command {
    photo_mode(PhotoModeCommand::Area {
        from,
        to,
        done: true,
        keys: PickKeys::default(),
    })
}

/// The Tone equalizer turned on, a band raised.
fn equalize() -> Command {
    Command::SetControl {
        tool: "tone_equalizer".into(),
        control: "ev_minus_4".into(),
        value: ControlValue::Number(1.0),
        done: true,
    }
}

/// A photo open in a session with `tools`, the Tone equalizer on and its Adjust on the
/// photo on.
fn adjusting(name: &str, tools: &'static [&'static dyn ProcessingTool]) -> (PathBuf, Driven) {
    let path = scratch(name);
    let mut driven = Driven::new(tools);
    driven.open(&path);
    let events = driven.run([equalize(), on(ADJUST)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    (path, driven)
}

impl Driven {
    /// The readings on their way picked up as the thread picks them up, and the
    /// `PhotoMode` facts they bring.
    fn mode_readings(&mut self) -> Vec<Event> {
        let start = Instant::now();
        let mut events = Vec::new();
        loop {
            events.extend(self.engine.readout_readings());
            self.engine.tell_photo_mode(&mut events);
            if !self.engine.readouts.reading() {
                return events;
            }
            assert!(start.elapsed() < TEST_WAIT, "no reading");
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// The mode's places as boxes in the tone equalizer's input, as last asked.
    fn boxes(&self) -> [ReadoutPlace; 2] {
        self.engine.readouts.mode_boxes().expect("asked")
    }
}

/// The reading the last `PhotoMode` fact in `events` tells.
fn told(events: &[Event]) -> Option<&ModeReading> {
    events.iter().rev().find_map(|e| match e {
        Event::PhotoMode { on, .. } => Some(on.as_ref()?.reading.as_ref()),
        _ => None,
    })?
}

/// The photo mode the last `PhotoMode` fact in `events` tells.
fn told_on(events: &[Event]) -> Option<&PhotoModeOn> {
    events.iter().rev().find_map(|e| match e {
        Event::PhotoMode { on, .. } => Some(on.as_ref()),
        _ => None,
    })?
}

/// What the last fact in `events` read at `place`, the pointer's or the fixed one.
fn stats(place: Option<&PlaceReading>) -> Option<PlaceStats> {
    place?.stats
}

/// Whether `a` and `b` are the same point within a ten-thousandth.
fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-4)
}

/// A pointer's move renders no frame and makes one sample-only render: the fact first
/// tells its place unread, then its reading, a point's one value, counted through its
/// command, the place shown.
#[test]
fn a_pointer_s_move_is_read_with_no_frame_rendered() {
    let (path, mut driven) = adjusting("mode-reading-pointer", EQUALIZING);
    let samples = driven.engine.seams.readout_samples;
    let events = driven.run([pointer(Some([0.5, 0.5]))]);
    let through = driven.engine.applied;
    assert!(
        !framed(&events) && failures(&events).is_empty(),
        "{events:?}"
    );
    assert_eq!(driven.engine.seams.readout_samples, samples + 1);
    let unread = told(&events).expect("told").clone();
    let place = unread.pointer.expect("the pointer's place");
    assert!(near(place.at, [0.5, 0.5]), "{place:?}");
    assert_eq!((place.stats, unread.fixed), (None, None));

    let events = driven.mode_readings();
    let read = told(&events).expect("its reading");
    assert_eq!(read.through, through);
    let Some(zone) = stats(read.pointer.as_ref()) else {
        panic!("{read:?}");
    };
    assert!(
        zone.mean.is_finite() && (-14.0..=4.0).contains(&zone.mean),
        "{zone:?}"
    );
    assert_eq!(read.shown(), read.pointer.as_ref());

    // Off the photo: no place, nothing measured, the fact saying so.
    let events = driven.run([pointer(None)]);
    let left = told(&events).expect("told");
    assert_eq!((left.pointer, left.shown()), (None, None));
    assert_eq!(driven.engine.seams.readout_samples, samples + 1);
    remove(&path);
}

/// What the tool's readout `id` shows in `reading`, as the fact tells it.
fn shows(reading: &ModeReading, id: &str) -> Option<apertrust_tools::pick::Readout> {
    let state = reading.readouts.iter().find(|state| state.id == id);
    state.expect("each of the line's readouts").readout
}

/// The line's Zone and Change ride in the fact (decision 139): a dash before the place is
/// read, then Zone the zone read there and Change the tool's correction at it; a change of
/// the bands tells them again with the same zone, Change following the bands.
#[test]
fn zone_and_change_follow_the_reading_and_the_bands() {
    use apertrust_tools::ReadoutDef;
    use apertrust_tools::processing::tone_equalizer::{BANDS, CHANGE, ZONE};
    let (path, mut driven) = adjusting("mode-reading-line", EQUALIZING);
    let events = driven.run([pointer(Some([0.5, 0.5]))]);
    let unread = told(&events).expect("told");
    let ids: Vec<&str> = unread.readouts.iter().map(|state| state.id).collect();
    assert_eq!(ids, [ZONE, CHANGE]);
    for id in [ZONE, CHANGE] {
        let dash = shows(unread, id).expect("its dash");
        assert_eq!((dash.text, dash.value), (ReadoutDef::NONE, None));
    }
    let events = driven.mode_readings();
    let read = told(&events).expect("its reading").clone();
    let zone = stats(read.pointer.as_ref()).expect("read");
    let open = driven.engine.open.as_ref().expect("open");
    let image = open.image.clone();
    let expected = |id, values: &Controls| ToneEqualizer.readout(id, values, &image, Some(&zone));
    let values = open.edit.every(
        &ToneEqualizer,
        &open.image,
        &Base::new(OPERATIONS, &open.image),
    );
    assert_eq!(shows(&read, ZONE), expected(ZONE, &values));
    assert_eq!(shows(&read, ZONE).and_then(|r| r.value), Some(zone.mean));
    assert_eq!(shows(&read, CHANGE), expected(CHANGE, &values));

    // The band nearest the zone read, so Change must move with it.
    let nearest = BANDS[(zone.mean.round() + 8.0).clamp(0.0, 8.0) as usize];
    let events = driven.run([Command::SetControl {
        tool: "tone_equalizer".into(),
        control: nearest.into(),
        value: ControlValue::Number(1.5),
        done: true,
    }]);
    let open = driven.engine.open.as_ref().expect("open");
    let values = open.edit.every(
        &ToneEqualizer,
        &open.image,
        &Base::new(OPERATIONS, &open.image),
    );
    let changed = told(&events).expect("told again as the bands change");
    // Its zone as it was read, its place unmoved; Change from the bands now.
    assert_eq!(stats(changed.pointer.as_ref()), Some(zone));
    assert_eq!(shows(changed, ZONE), shows(&read, ZONE));
    assert_eq!(shows(changed, CHANGE), expected(CHANGE, &values));
    assert_ne!(shows(changed, CHANGE), shows(&read, CHANGE), "Change moved");
    remove(&path);
}

/// Moves within one turn coalesce: one sample-only render, of the last place; a move back
/// to where the last count was made counts nothing again, its reading still shown.
#[test]
fn pointer_moves_within_one_turn_make_one_sample() {
    let (path, mut driven) = adjusting("mode-reading-coalesced", EQUALIZING);
    let samples = driven.engine.seams.readout_samples;
    driven.run([0.2, 0.4, 0.6].map(|at| pointer(Some([at, 0.5]))));
    assert_eq!(driven.engine.seams.readout_samples, samples + 1);
    let events = driven.mode_readings();
    let read = told(&events).expect("its reading").clone();
    let place = read.pointer.expect("the pointer's place");
    assert!(near(place.at, [0.6, 0.5]), "{place:?}");
    assert!(place.stats.is_some(), "{read:?}");

    let events = driven.run([pointer(Some([0.6, 0.5]))]);
    assert_eq!(driven.engine.seams.readout_samples, samples + 1);
    assert!(!driven.engine.readouts.reading());
    assert!(told(&events).is_none_or(|told| *told == read), "{events:?}");
    remove(&path);
}

/// A click fixes a point, read and shown while the pointer is off the photo, which reads
/// what the pointer reads at the same place; an area is refused (`NotPick`), the point
/// fixed before kept.
#[test]
fn a_click_fixes_a_point_that_is_read_and_an_area_is_refused() {
    let (path, mut driven) = adjusting("mode-reading-fixed", EQUALIZING);
    driven.run([point([0.3, 0.6])]);
    let events = driven.mode_readings();
    let read = told(&events).expect("its reading").clone();
    let fixed = read.fixed.expect("the fixed place");
    assert!(near(fixed.at, [0.3, 0.6]), "{fixed:?}");
    assert_eq!(read.shown(), Some(&fixed));
    let Some(zone) = fixed.stats else {
        panic!("{read:?}");
    };

    driven.run([pointer(Some([0.3, 0.6]))]);
    let events = driven.mode_readings();
    let both = told(&events).expect("its reading");
    assert_eq!(stats(both.pointer.as_ref()), Some(zone));
    assert_eq!(both.shown(), both.pointer.as_ref());

    driven.run([pointer(None)]);
    let places = driven.engine.mode_places();
    let events = driven.run([area([0.75, 0.8], [0.1, 0.2])]);
    let refused = refusal(&events, driven.engine.applied);
    assert!(matches!(refused, Some(SessionError::NotPick)), "{events:?}");
    assert_eq!(driven.engine.mode_places(), places);
    remove(&path);
}

/// A fixed place stays on its part of the scene as the photo is rotated: its point in
/// the photo's coordinates moves as the rotation maps the original image's point, and it
/// is read there again.
#[test]
fn a_fixed_place_is_kept_through_a_rotation() {
    let (path, mut driven) = adjusting("mode-reading-rotated", ROTATING);
    let at = [0.3, 0.4];
    driven.run([point(at)]);
    driven.mode_readings();
    let before = driven.engine.geometries().expect("geometries");
    let boxes = driven.boxes();

    let events = driven.run([Command::SetControl {
        tool: "rotate_and_perspective".to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(5.0),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut events = driven.settle();
    events.extend(driven.mode_readings());
    let after = driven.engine.geometries().expect("geometries");
    let kept = after.forward(before.back(at));
    assert!(!near(kept, at), "the rotation moves it: {kept:?}");
    let read = told(&events).expect("its reading");
    let fixed = read.fixed.expect("the fixed place");
    assert!(near(fixed.at, kept), "{fixed:?}, {kept:?}");
    assert!(fixed.stats.is_some(), "{read:?}");
    assert_ne!(driven.boxes(), boxes);
    remove(&path);
}

/// The pointer held still reads what an edit of the geometry, its undo and its redo put
/// under it, with no new `Pointer`: a rotation with its automatic crop, and a crop at the
/// photo's ratio, each keeping the photo's frame. The pointer's place, kept in the photo's
/// coordinates, is mapped back through the geometries each makes, read there and drawn
/// where the pointer is, so a `Pointer` sent again there counts nothing; the fixed place
/// stays on its part of the original image.
#[test]
fn the_pointer_held_still_reads_what_a_geometry_change_puts_under_it() {
    let set = |tool: &str, control: &str, value| Command::SetControl {
        tool: tool.to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    let step = |commands| Command::Step {
        source: StepSource::You,
        note: None,
        commands,
    };
    // Rotate and perspective's crop at the original format, and Crop's margins alike.
    let rotate = step(vec![
        set(
            "rotate_and_perspective",
            "automatic_cropping",
            ControlValue::Choice(2),
        ),
        set(
            "rotate_and_perspective",
            "rotation",
            ControlValue::Number(5.0),
        ),
    ]);
    let margins = ["left", "top", "right", "bottom"]
        .map(|margin| set("crop", margin, ControlValue::Number(10.0)));
    let changes = [
        ("rotated", ROTATING, rotate),
        ("cropped", CROPPING, step(margins.into())),
    ];
    for (name, tools, change) in changes {
        let (path, mut driven) = adjusting(&format!("mode-reading-held-{name}"), tools);
        let (at, clicked) = ([0.3, 0.4], [0.7, 0.6]);
        driven.run([pointer(Some(at)), point(clicked)]);
        driven.mode_readings();
        let unchanged = driven.boxes();
        let fixed = driven
            .engine
            .geometries()
            .expect("geometries")
            .back(clicked);
        let mut changed = None;
        for (command, moved) in [
            (change, true),
            (Command::Undo, false),
            (Command::Redo, true),
        ] {
            let mut events = driven.run([command]);
            assert!(failures(&events).is_empty(), "{name}: {events:?}");
            events.extend(driven.settle());
            events.extend(driven.mode_readings());
            let read = told(&events).expect("its reading");
            assert_eq!(read.through, driven.engine.applied, "{name}: {read:?}");
            let pointed = read.pointer.expect("the pointer's place");
            assert!(near(pointed.at, at), "{name}: {pointed:?}");
            assert!(pointed.stats.is_some(), "{name}: {read:?}");
            let kept = (driven.engine.geometries().expect("geometries")).forward(fixed);
            assert_eq!(!near(kept, clicked), moved, "{name}: {kept:?}");
            let placed = read.fixed.expect("the fixed place");
            assert!(near(placed.at, kept), "{name}: {placed:?}, {kept:?}");
            assert!(placed.stats.is_some(), "{name}: {read:?}");
            // The pointer's box moves with the geometry, back on its undo and again on its
            // redo; the fixed place's only where the geometry is before the operation.
            let boxes = driven.boxes();
            if moved {
                assert_ne!(boxes[0], unchanged[0], "{name}");
                assert_eq!(*changed.get_or_insert(boxes), boxes, "{name}");
            } else {
                assert_eq!(boxes, unchanged, "{name}");
            }

            // Where the pointer is, a `Pointer` sent again moves nothing.
            let samples = driven.engine.seams.readout_samples;
            driven.run([pointer(Some(at))]);
            assert_eq!(driven.engine.seams.readout_samples, samples, "{name}");
            assert_eq!(driven.boxes(), boxes, "{name}");
        }
        remove(&path);
    }
}

/// On a cropped photo the tone equalizer's input is crop's window, at its corner (decision
/// 16): places near the photo's corners are read near the window's.
#[test]
fn a_cropped_photo_s_places_are_read_in_crop_s_window() {
    let (path, mut driven) = adjusting("mode-reading-cropped", CROPPING);
    for (control, value) in [("left", 20.0), ("top", 15.0)] {
        let events = driven.run([Command::SetControl {
            tool: "crop".to_owned(),
            control: control.to_owned(),
            value: ControlValue::Number(value),
            done: true,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    driven.run([pointer(Some([0.05, 0.05])), point([0.95, 0.95])]);
    let events = driven.mode_readings();
    let pipeline = (driven.engine.open.as_ref())
        .and_then(|open| open.viewport.pipeline.as_ref())
        .expect("a pipeline");
    let plan = pipeline.plan();
    let op = (plan.operations.iter())
        .position(|op| op.id == "toneequal")
        .expect("planned");
    let input = plan.operations[op - 1].output_desc;
    assert!(input.origin != [0, 0], "a window: {input:?}");
    let [ReadoutPlace::Point(corner), ReadoutPlace::Point(far)] = driven.boxes() else {
        panic!("{:?}", driven.boxes());
    };
    // Within two pixels of the window's own, crop's edges rounded at full resolution.
    let within = |at: [u32; 2], share: f32| {
        let want = [input.width, input.height].map(|side| share * side as f32);
        (0..2).all(|a| (at[a] as f32 - want[a]).abs() <= 2.0)
    };
    assert!(within(corner, 0.05), "{corner:?} in {input:?}");
    assert!(within(far, 0.95), "{far:?} in {input:?}");
    let read = told(&events).expect("its reading");
    assert!(
        stats(read.pointer.as_ref()).is_some() && stats(read.fixed.as_ref()).is_some(),
        "{read:?}"
    );
    remove(&path);
}

/// The fact's marks are the tool's at the places read, mapped through a crop after its
/// operation: the fixed point's pin where it was clicked and the pointer's cursor, each
/// with the zone read there as its tones.
#[test]
fn the_marks_are_the_tool_s_at_the_places_read() {
    let (path, mut driven) = adjusting("mode-reading-marks", CROPPING);
    for (control, value) in [("left", 20.0), ("top", 15.0)] {
        let events = driven.run([Command::SetControl {
            tool: "crop".to_owned(),
            control: control.to_owned(),
            value: ControlValue::Number(value),
            done: true,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    let close = |a: [f32; 2], b: [f32; 2]| (0..2).all(|i| (a[i] - b[i]).abs() < 1e-3);
    driven.run([pointer(Some([0.05, 0.05])), point([0.7, 0.4])]);
    let events = driven.mode_readings();
    let on = told_on(&events).expect("the photo mode");
    let read = on.reading.as_ref().expect("its reading");
    let zone = |place: Option<&PlaceReading>| stats(place).expect("read").mean;
    let [pin, cursor] = &on.marks[..] else {
        panic!("{:?}", on.marks);
    };
    let Shape::Point(at) = pin.shape else {
        panic!("{pin:?}");
    };
    assert!(close(at, [0.7, 0.4]), "{at:?}");
    assert_eq!(pin.style, Style::Pin);
    let before = |mark: &Mark| mark.tones.map(|tones| tones.before);
    assert_eq!(before(pin), Some(zone(read.fixed.as_ref())));
    assert_eq!(
        (&cursor.shape, cursor.style),
        (&Shape::Pointer, Style::Tone)
    );
    assert_eq!(before(cursor), Some(zone(read.pointer.as_ref())));

    remove(&path);
}

/// While the tool is off its operation is not planned: nothing is counted and the fact
/// reads nothing; turned on, the frame counts it at the place; reset, it reads nothing
/// again.
#[test]
fn nothing_is_read_while_the_tool_is_off() {
    let path = scratch("mode-reading-off");
    let mut driven = Driven::new(EQUALIZING);
    // On before the photo opens, the mode leaves the tool off.
    driven.run([on(ADJUST)]);
    driven.open(&path);
    let samples = driven.engine.seams.readout_samples;
    let events = driven.run([pointer(Some([0.5, 0.5]))]);
    assert_eq!(driven.engine.seams.readout_samples, samples);
    assert!(!driven.engine.readouts.reading());
    let read = told(&events).expect("told");
    assert!(
        read.pointer.is_some_and(|place| place.stats.is_none()),
        "{read:?}"
    );

    let events = driven.run([equalize()]);
    assert!(framed(&events), "{events:?}");
    let events = driven.mode_readings();
    let read = told(&events).expect("its reading");
    assert!(stats(read.pointer.as_ref()).is_some(), "{read:?}");

    let mut events = driven.run([Command::ResetTool {
        tool: "tone_equalizer".into(),
    }]);
    // Told as the turn ends, after its frame.
    driven.engine.tell_photo_mode(&mut events);
    let read = told(&events).expect("told");
    assert!(
        read.pointer.is_some_and(|place| place.stats.is_none()),
        "{read:?}"
    );
    remove(&path);
}

/// Another photo opening drops the fixed place, which names a tone of the one before; the
/// mode stays on.
#[test]
fn the_fixed_place_is_dropped_as_another_photo_opens() {
    let (path, mut driven) = adjusting("mode-reading-first", EQUALIZING);
    driven.run([point([0.3, 0.6])]);
    driven.mode_readings();
    let other = scratch("mode-reading-second");
    let events = driven.open(&other);
    let on = (events.iter().rev())
        .find_map(|e| match e {
            Event::PhotoMode { on, .. } => Some(on.clone()),
            _ => None,
        })
        .flatten()
        .expect("still on");
    assert_eq!(on.mode, ADJUST);
    let read = on.reading.expect("a reading mode's");
    assert_eq!((read.pointer, read.fixed), (None, None));
    remove(&path);
    remove(&other);
}

/// A moved place hides the reading of the place before it: the same turn's fact tells
/// the new place unread, never the old place's zone under the new place.
#[test]
fn a_moved_place_shows_no_reading_until_its_own() {
    let (path, mut driven) = adjusting("mode-reading-moved", EQUALIZING);
    driven.run([pointer(Some([0.2, 0.5]))]);
    let events = driven.mode_readings();
    assert!(
        stats(told(&events).expect("its reading").pointer.as_ref()).is_some(),
        "{events:?}"
    );

    let events = driven.run([pointer(Some([0.7, 0.5]))]);
    let moved = told(&events).expect("told");
    let place = moved.pointer.expect("the pointer's place");
    assert!(near(place.at, [0.7, 0.5]), "{place:?}");
    assert_eq!(place.stats, None);
    let events = driven.mode_readings();
    assert!(
        stats(told(&events).expect("its reading").pointer.as_ref()).is_some(),
        "{events:?}"
    );
    remove(&path);
}

/// A move within one pixel of the operation's input keeps the reading shown and counts
/// nothing again: the reading is of the box the place falls in.
#[test]
fn a_move_within_a_pixel_keeps_its_reading() {
    let (path, mut driven) = adjusting("mode-reading-subpixel", EQUALIZING);
    driven.run([pointer(Some([0.43, 0.47]))]);
    let events = driven.mode_readings();
    let zone = stats(told(&events).expect("its reading").pointer.as_ref()).expect("read");
    let samples = driven.engine.seams.readout_samples;

    // As the turn's end tells it, after the frame's readouts placed the move.
    let mut events = driven.run([pointer(Some([0.430_01, 0.47]))]);
    driven.engine.tell_photo_mode(&mut events);
    let place = told(&events)
        .expect("told")
        .pointer
        .expect("the pointer's place");
    assert!(near(place.at, [0.430_01, 0.47]), "{place:?}");
    assert_eq!(place.stats, Some(zone));
    assert_eq!(driven.engine.seams.readout_samples, samples);
    remove(&path);
}

/// The viewport growing while the mode reads grows its readout's count with the
/// operation's input: the readout reads on, its readings arriving with no failure.
#[test]
fn a_larger_viewport_reads_on() {
    let (path, mut driven) = adjusting("mode-reading-resized", EQUALIZING);
    driven.run([pointer(Some([0.5, 0.5]))]);
    driven.mode_readings();
    let events = driven.run([
        Command::Resize {
            width: 160,
            height: 160,
        },
        pointer(Some([0.3, 0.4])),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let events = driven.mode_readings();
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.run([pointer(Some([0.6, 0.4]))]);
    let events = driven.mode_readings();
    assert!(failures(&events).is_empty(), "{events:?}");
    let read = told(&events).expect("its reading");
    assert!(stats(read.pointer.as_ref()).is_some(), "{read:?}");
    remove(&path);
}

/// Turning the mode off clears its places: on again, it holds no fixed place and reads
/// nothing until it is given one.
#[test]
fn turning_the_mode_off_clears_its_places() {
    let (path, mut driven) = adjusting("mode-reading-turned-off", EQUALIZING);
    driven.run([point([0.3, 0.6])]);
    driven.mode_readings();
    let samples = driven.engine.seams.readout_samples;
    let events = driven.run([photo_mode(PhotoModeCommand::Off), on(ADJUST)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let read = told(&events).expect("a reading mode's");
    assert_eq!((read.pointer, read.fixed), (None, None));
    assert_eq!(driven.engine.seams.readout_samples, samples);
    remove(&path);
}

/// `Pointer` is refused with no photo mode on that reads: none on, or one that reads
/// nothing.
#[test]
fn a_pointer_is_refused_with_no_reading_mode_on() {
    let path = scratch("mode-reading-refused");
    let mut driven = Driven::new(ROTATING);
    driven.open(&path);
    let freehand_rotation = PhotoModeRef::Tool {
        tool: "rotate_and_perspective",
        mode: "freehand_rotation",
    };
    for before in [None, Some(on(freehand_rotation))] {
        driven.run(before);
        let events = driven.run([pointer(Some([0.5, 0.5]))]);
        let refused = refusal(&events, driven.engine.applied);
        assert!(
            matches!(refused, Some(SessionError::NoGesture)),
            "{events:?}"
        );
    }
    remove(&path);
}

/// Counts another sample-only render made of the mode's readout, as a tool picker's
/// without its output, are read back in the next turn though nothing is owed then.
#[test]
fn counts_another_sample_made_are_read_back() {
    let (path, mut driven) = adjusting("mode-reading-other-sample", EQUALIZING);
    let at = [0.7, 0.3];
    let geometries = driven.engine.geometries().expect("geometries");
    let moved = [Some(Place::Point(geometries.back(at))), None];
    let engine = &mut driven.engine;
    let open = engine.open.as_mut().expect("open");
    let live =
        crate::session::photo_mode::live(&open.image, open.photo_mode.as_ref(), open.view.as_ref());
    let bound = crate::edit::instances(&open.shown(), engine.operations, &engine.tools, &live);
    let pipeline = open.viewport.pipeline.as_mut().expect("a pipeline");
    (engine.readouts).place_mode(moved, pipeline.plan(), &bound.instances, &live);
    engine.readouts.ask_pipeline(&engine.gpu, pipeline, false);
    let op = pipeline.owed_readout().expect("owed");
    assert!(pipeline.sample(&engine.gpu, op, false, |_, _, _| {}));

    let samples = driven.engine.seams.readout_samples;
    driven.run([pointer(Some(at))]);
    assert_eq!(driven.engine.seams.readout_samples, samples, "nothing owed");
    let events = driven.mode_readings();
    let read = told(&events).expect("its reading");
    assert!(stats(read.pointer.as_ref()).is_some(), "{read:?}");
    remove(&path);
}

/// A pointer's reading through the session on the 7R V at 2400 × 1600, the tone equalizer
/// on with darktable's defaults (EIGF): the median wall clock from the `Pointer` command to
/// the fact with its reading, polling as the thread does, of 50 moves after 10 to warm up.
#[test]
#[ignore = "a measurement with the raw.pixls.us corpus: cargo test --release -p \
            apertrust-engine --lib -- pointer_s_reading_on --ignored --nocapture"]
fn a_pointer_s_reading_on_the_7r_v() {
    let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    );
    let raw = corpus.join("Sony/ILCE-7RM5/7RM5-LosslessCompressedLarge.ARW");
    let path = scratch("mode-reading-budget").with_extension("ARW");
    std::fs::hard_link(&raw, &path)
        .or_else(|_| std::fs::copy(&raw, &path).map(|_| ()))
        .expect("the corpus raw");
    let mut driven = Driven::new(EQUALIZING);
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
    driven.run([equalize(), on(ADJUST)]);
    driven.mode_readings();
    let mut latencies = Vec::new();
    for run in 0..60u32 {
        let at = [0.2 + 0.01 * run as f32, 0.3 + 0.005 * run as f32];
        let start = Instant::now();
        driven.run([pointer(Some(at))]);
        let read = loop {
            let mut events = driven.engine.readout_readings();
            driven.engine.tell_photo_mode(&mut events);
            if told(&events).is_some_and(|read| stats(read.pointer.as_ref()).is_some()) {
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
        "a pointer's reading {:.2} ms after its command (median of {}; min {:.2}, max {:.2})",
        latencies[latencies.len() / 2],
        latencies.len(),
        latencies[0],
        latencies[latencies.len() - 1],
    );
    remove(&path);
}
