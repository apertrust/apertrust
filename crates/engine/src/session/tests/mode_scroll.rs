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

//! A reading Adjust photo mode's scroll through the session (decision 139), the Tone
//! equalizer's on the photo: a run of scrolls one history step, whatever bands each
//! writes, that Undo takes back whole; a scroll before its place's reading applied as the
//! reading arrives, from that reading; a moved place dropping it; the first scroll while
//! the tool is off one `Enable` step writing no band; a scroll with no place refused; and
//! the mode turned on while the tool is off turning it on, one step, as a picker does.

use apertrust_color::tone_equalizer;
use apertrust_tools::processing::tone_equalizer::{BANDS, ToneEqualizer};

use super::*;

static EQUALIZING: &[&dyn ProcessingTool] = &[&ToneEqualizer];

/// The Tone equalizer's Adjust on the photo.
const ADJUST: PhotoModeRef = PhotoModeRef::Tool {
    tool: "tone_equalizer",
    mode: "adjust_on_the_photo",
};

fn on() -> Command {
    Command::PhotoMode(PhotoModeCommand::On {
        mode: ADJUST,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

fn pointer(at: [f32; 2]) -> Command {
    Command::PhotoMode(PhotoModeCommand::Pointer { at: Some(at) })
}

/// `steps` notches of `size` at `at`, or at the fixed place with `None`.
fn scroll(at: Option<[f32; 2]>, steps: i32, size: StepSize) -> Command {
    Command::PhotoMode(PhotoModeCommand::Gesture {
        gesture: PhotoGesture::Scroll { at, steps, size },
        done: true,
    })
}

/// A photo open with the Tone equalizer, `on` or off, its Adjust on the photo on: turned
/// on with the photo open, which turns the tool on, or before it opens, which leaves it off.
fn adjusting(name: &str, on_first: bool) -> (PathBuf, Driven) {
    let path = scratch(name);
    let mut driven = Driven::new(EQUALIZING);
    if !on_first {
        let events = driven.run([on()]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    driven.open(&path);
    if on_first {
        let events = driven.run([on()]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    assert_eq!(driven.equalizing(), on_first);
    (path, driven)
}

impl Driven {
    /// Turns with no command, as the thread's loop makes them as readings come, until
    /// none is on its way: the readings, and what a scroll waiting for one writes.
    fn turns(&mut self) -> Vec<Event> {
        let start = Instant::now();
        let mut events = Vec::new();
        loop {
            events.extend(self.engine.turn(Vec::new(), None, &mut || false));
            if !self.engine.readouts.reading() {
                return events;
            }
            assert!(start.elapsed() < TEST_WAIT, "no reading");
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// The nine bands as the edit holds them.
    fn bands(&self) -> [f32; 9] {
        let open = self.engine.open.as_ref().expect("open");
        let values = open.edit.every(
            &ToneEqualizer,
            &open.image,
            &Base::new(OPERATIONS, &open.image),
        );
        BANDS.map(|band| values.number(band))
    }

    /// The steps of the open photo's history.
    fn steps(&self) -> usize {
        let open = self.engine.open.as_ref().expect("open");
        open.history.log().steps().len()
    }

    /// Whether the Tone equalizer is on.
    fn equalizing(&self) -> bool {
        let open = self.engine.open.as_ref().expect("open");
        open.edit.is_on(&ToneEqualizer)
    }
}

/// The zone the last `PhotoMode` fact in `events` read at the pointer.
fn pointer_zone(events: &[Event]) -> f32 {
    let read = events.iter().rev().find_map(|e| match e {
        Event::PhotoMode { on: Some(on), .. } => on.reading.as_ref()?.pointer?.stats,
        _ => None,
    });
    read.expect("a reading at the pointer").mean
}

/// Scrolls in a row are one step, its bands each scroll's from the last, a pointer's move
/// between them and the reading it brings splitting nothing; Undo takes them back whole.
#[test]
fn a_run_of_scrolls_is_one_step_undo_takes_back_whole() {
    let (path, mut driven) = adjusting("mode-scroll-run", true);
    driven.run([pointer([0.5, 0.5])]);
    driven.turns();
    let (before, steps) = (driven.bands(), driven.steps());

    let events = driven.run([scroll(Some([0.5, 0.5]), 1, StepSize::Normal)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let once = driven.bands();
    assert_ne!(once, before, "the first scroll writes at once");
    assert_eq!(driven.steps(), steps + 1);

    driven.run([pointer([0.2, 0.7])]);
    driven.turns();
    let events = driven.run([scroll(Some([0.2, 0.7]), -2, StepSize::Coarse)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.turns();
    let twice = driven.bands();
    assert_ne!(twice, once, "the second scroll writes");
    assert_eq!(driven.steps(), steps + 1, "merged into the first's step");

    let events = driven.run([Command::Undo]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(driven.bands(), before);
    remove(&path);
}

/// A scroll at a place not yet read writes nothing until its reading arrives, then writes
/// what the tool makes of that reading, its notches added up and raised one at a time, as
/// one step.
#[test]
fn a_scroll_before_its_reading_applies_as_it_arrives() {
    let (path, mut driven) = adjusting("mode-scroll-waits", true);
    let (before, steps) = (driven.bands(), driven.steps());

    let events = driven.run([
        scroll(Some([0.3, 0.4]), 1, StepSize::Coarse),
        scroll(Some([0.3, 0.4]), 1, StepSize::Coarse),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(driven.bands(), before, "waiting for its reading");
    assert_eq!(driven.steps(), steps);

    let events = driven.turns();
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(framed(&events), "{events:?}");
    let zone = pointer_zone(&events);
    let sigma = std::f32::consts::SQRT_2;
    let once = tone_equalizer::raise(&before, zone, 1.0, sigma).expect("a curve fits");
    let expected = tone_equalizer::raise(&once, zone, 1.0, sigma).expect("a curve fits");
    assert_eq!(driven.bands(), expected);
    assert_eq!(driven.steps(), steps + 1);
    remove(&path);
}

/// A scroll waiting for its place's reading is dropped as the place moves, as darktable
/// drops a scroll it cannot read: the place's reading, the pointer back there before it
/// came, does not bring it back.
#[test]
fn a_moved_place_drops_a_waiting_scroll() {
    let (path, mut driven) = adjusting("mode-scroll-moved", true);
    let (before, steps) = (driven.bands(), driven.steps());
    driven.run([
        scroll(Some([0.3, 0.4]), 1, StepSize::Normal),
        pointer([0.7, 0.6]),
        pointer([0.3, 0.4]),
    ]);
    let events = driven.turns();
    assert!(pointer_zone(&events).is_finite(), "read where it waited");
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(driven.bands(), before);
    assert_eq!(driven.steps(), steps);
    remove(&path);
}

/// A scroll waiting for its place's reading is dropped as its tool is turned off: turned
/// on again at the same place, the reading that comes writes nothing.
#[test]
fn turning_the_tool_off_drops_a_waiting_scroll() {
    let (path, mut driven) = adjusting("mode-scroll-tool-off", true);
    let before = driven.bands();
    let enable = |on| Command::Enable {
        tool: "tone_equalizer".into(),
        on,
    };
    driven.run([scroll(Some([0.3, 0.4]), 1, StepSize::Normal), enable(false)]);
    driven.turns();
    let events = driven.run([enable(true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let events = driven.turns();
    assert!(pointer_zone(&events).is_finite(), "read where it waited");
    assert_eq!(driven.bands(), before);
    remove(&path);
}

/// While the tool is off the first scroll turns it on, one step as `Enable` makes, and
/// writes no band; its reading then follows, and the next scroll writes.
#[test]
fn the_first_scroll_while_off_turns_the_tool_on() {
    let (path, mut driven) = adjusting("mode-scroll-off", false);
    let steps = driven.steps();
    assert!(!driven.equalizing());

    let events = driven.run([scroll(Some([0.5, 0.5]), 1, StepSize::Normal)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.equalizing());
    assert_eq!(driven.steps(), steps + 1);
    assert_eq!(driven.bands(), [0.0; 9]);
    let step = history(&events).steps.last().expect("a step").clone();
    assert_eq!(step.changes[0].tool, "tone_equalizer");

    driven.turns();
    driven.run([scroll(Some([0.5, 0.5]), 1, StepSize::Normal)]);
    driven.turns();
    assert_ne!(driven.bands(), [0.0; 9]);
    remove(&path);
}

/// Turning the mode on while the tool is off turns the tool on, as a picker's `On` does:
/// one step of the tool, writing no band; turning the mode off leaves it on, and turning it
/// on again with the tool on makes no step.
#[test]
fn turning_the_mode_on_turns_the_tool_on() {
    let path = scratch("mode-on-tool-off");
    let mut driven = Driven::new(EQUALIZING);
    driven.open(&path);
    let steps = driven.steps();
    assert!(!driven.equalizing());

    let events = driven.run([on()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.equalizing());
    assert_eq!(driven.steps(), steps + 1);
    assert_eq!(driven.bands(), [0.0; 9]);
    let step = history(&events).steps.last().expect("a step").clone();
    assert_eq!(step.changes[0].tool, "tone_equalizer");
    assert_eq!(step.source, StepSource::Auto, "as a picker's turning on");

    let events = driven.run([Command::PhotoMode(PhotoModeCommand::Off)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.equalizing(), "the mode off leaves the tool on");
    let events = driven.run([on()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(driven.steps(), steps + 1);
    remove(&path);
}

/// A scroll at the fixed place with none fixed is refused, as is one with no photo mode
/// on that takes it.
#[test]
fn a_scroll_with_no_place_or_mode_is_refused() {
    let (path, mut driven) = adjusting("mode-scroll-refused", true);
    let events = driven.run([scroll(None, 1, StepSize::Normal)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NoGesture]),
        "{events:?}"
    );
    driven.run([Command::PhotoMode(PhotoModeCommand::Off)]);
    let events = driven.run([scroll(Some([0.5, 0.5]), 1, StepSize::Normal)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NoGesture]),
        "{events:?}"
    );
    remove(&path);
}
