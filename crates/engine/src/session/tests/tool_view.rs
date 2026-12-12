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

//! The View through the session (decision 107, rule 6): the tone equalizer's zones shown
//! and reported, view state with no step of history, refused while its tool is off, and
//! ended as its tool stops rendering and as another photo opens; Colour balance's ranges
//! the same (decision 138).

use apertrust_plugin::Checkerboard;
use apertrust_tools::processing::colour_balance::ColourBalance;
use apertrust_tools::processing::tone_equalizer::ToneEqualizer;

use super::*;

static TOOLS: [&dyn ProcessingTool; 3] = [&Sample, &ToneEqualizer, &ColourBalance];

const TOOL: &str = "tone_equalizer";

/// `ShowView` of the tone equalizer's view `view`, or of none.
fn show(view: Option<&str>) -> Command {
    Command::ShowView(view.map(|view| ViewRef {
        tool: TOOL.to_owned(),
        view: view.to_owned(),
        checkerboard: Checkerboard::default(),
    }))
}

/// The tone equalizer turned on, one of its bands moved.
fn equalize() -> Command {
    Command::SetControl {
        tool: TOOL.into(),
        control: "ev_minus_4".into(),
        value: ControlValue::Number(1.0),
        done: true,
    }
}

/// The view the last values in `events` report on for the tone equalizer.
fn shown(events: &[Event]) -> Option<&'static str> {
    let tools = &values(events).tools;
    (tools.iter().find(|state| state.tool == TOOL)).and_then(|state| state.view)
}

/// The photo open with the tone equalizer on.
fn equalized(name: &str) -> (PathBuf, Driven) {
    let path = scratch(name);
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    driven.run([equalize()]);
    (path, driven)
}

/// Turned on it is reported and framed with no step of history, as turned off again.
#[test]
fn shown_it_is_reported_and_framed_with_no_step_of_history() {
    let (path, mut driven) = equalized("tool-view-shown");
    for (view, said) in [(Some("zones"), Some("zones")), (None, None)] {
        let events = driven.run([show(view)]);
        assert!(
            failures(&events).is_empty() && framed(&events),
            "{events:?}"
        );
        assert_eq!(shown(&events), said);
        let stepped = (events.iter()).any(|e| matches!(e, Event::History(_) | Event::Batch(_)));
        assert!(!stepped, "{events:?}");
    }
    // Asked again for what is on, nothing changes.
    let events = driven.run([show(None)]);
    assert!(
        failures(&events).is_empty() && !framed(&events),
        "{events:?}"
    );
    remove(&path);
}

/// Refused while its tool is off, and for a view its tool does not declare.
#[test]
fn refused_while_its_tool_is_off_and_for_a_view_it_lacks() {
    let path = scratch("tool-view-refused");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let events = driven.run([show(Some("zones"))]);
    assert!(
        matches!(failures(&events)[..], [SessionError::ViewOff { .. }]) && !framed(&events),
        "{events:?}"
    );
    driven.run([equalize()]);
    let events = driven.run([show(Some("outlines"))]);
    assert!(
        matches!(failures(&events)[..], [SessionError::UnknownView { .. }]),
        "{events:?}"
    );
    remove(&path);
}

/// It ends as its tool is turned off, reset or hidden, and as another photo opens.
#[test]
fn it_ends_as_its_tool_stops_rendering_and_as_another_photo_opens() {
    let (path, mut driven) = equalized("tool-view-ended");
    let enders = [
        (
            Command::Enable {
                tool: TOOL.into(),
                on: false,
            },
            Command::Enable {
                tool: TOOL.into(),
                on: true,
            },
        ),
        (Command::ResetTool { tool: TOOL.into() }, equalize()),
        (
            Command::Hide {
                tool: TOOL.into(),
                hidden: true,
            },
            Command::Hide {
                tool: TOOL.into(),
                hidden: false,
            },
        ),
    ];
    for (ender, back) in enders {
        let events = driven.run([show(Some("zones"))]);
        assert_eq!(shown(&events), Some("zones"), "{ender:?}");
        let events = driven.run([ender.clone()]);
        assert_eq!(shown(&events), None, "{ender:?}");
        driven.run([back]);
    }
    driven.run([show(Some("zones"))]);
    let mut events = driven.run([Command::Open(path.clone())]);
    events.extend(driven.settle());
    assert_eq!(shown(&events), None);
    remove(&path);
}

/// Colour balance's three ranges are views of its own too (decision 138), refused while it
/// is off, each reported and framed once it is on.
#[test]
fn colour_balance_s_ranges_are_views_refused_while_it_is_off() {
    const BALANCE: &str = "colour_balance";
    let path = scratch("tool-view-ranges");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let show = |view: &str| {
        Command::ShowView(Some(ViewRef {
            tool: BALANCE.to_owned(),
            view: view.to_owned(),
            checkerboard: Checkerboard::default(),
        }))
    };
    let events = driven.run([show("shadows")]);
    assert!(
        matches!(failures(&events)[..], [SessionError::ViewOff { .. }]),
        "{events:?}"
    );
    driven.run([Command::SetControl {
        tool: BALANCE.into(),
        control: "vibrance".into(),
        value: ControlValue::Number(10.0),
        done: true,
    }]);
    for view in ["shadows", "mid_tones", "highlights"] {
        let events = driven.run([show(view)]);
        assert!(
            failures(&events).is_empty() && framed(&events),
            "{events:?}"
        );
        let tools = &values(&events).tools;
        let state = tools.iter().find(|state| state.tool == BALANCE);
        assert_eq!(state.and_then(|state| state.view), Some(view));
    }
    remove(&path);
}
