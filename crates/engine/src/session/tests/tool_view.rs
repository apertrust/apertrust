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
//! the same (decision 138); and the scopes and the Colour picker on the edit while one is
//! on, read from the edit's own frame beside it.

use apertrust_plugin::Checkerboard;
use apertrust_tools::processing::colour_balance::ColourBalance;
use apertrust_tools::processing::tone_equalizer::ToneEqualizer;

use crate::view::{View, ViewScale};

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

const BALANCE: &str = "colour_balance";

/// `ShowView` of `tool`'s view `view`.
fn show_of(tool: &str, view: &str) -> Command {
    Command::ShowView(Some(ViewRef {
        tool: tool.to_owned(),
        view: view.to_owned(),
        checkerboard: Checkerboard::default(),
    }))
}

/// `tool`'s number control `control` set to `value`, done.
fn number(tool: &str, control: &str, value: f32) -> Command {
    Command::SetControl {
        tool: tool.into(),
        control: control.into(),
        value: ControlValue::Number(value),
        done: true,
    }
}

/// Each view with the edit that turns its tool on and a second change of that tool.
fn views() -> [(&'static str, &'static str, Command, Command); 4] {
    let balance = |view| {
        (
            BALANCE,
            view,
            number(BALANCE, "vibrance", 10.0),
            number(BALANCE, "vibrance", 30.0),
        )
    };
    [
        (TOOL, "zones", equalize(), number(TOOL, "ev_minus_2", -1.0)),
        balance("shadows"),
        balance("mid_tones"),
        balance("highlights"),
    ]
}

/// Every graph the scopes count.
fn every_graph() -> Command {
    Command::Scopes(Some(Graphs {
        histogram: true,
        waveform: true,
        vectorscope: true,
    }))
}

/// What a scopes reading counted, its frame's number and times apart.
fn counted(reading: &Reading) -> Reading {
    Reading {
        through: 0,
        gpu_ms: 0.0,
        latency_ms: 0.0,
        ..reading.clone()
    }
}

/// The one scopes reading on its way, as counted.
fn the_reading(driven: &mut Driven) -> Reading {
    let readings = driven.readings();
    let [reading] = &readings[..] else {
        panic!("{readings:?}");
    };
    counted(reading)
}

/// While a view is on, the scopes count the edit's frame, not the view's: as the same edit
/// with no view, after the view turns on, after a change under it and counted again with no
/// render; the view's own frame counts otherwise. The edit's frame renders once a change, and
/// not as the view turns off. Zoomed, with the fitted pipeline tiled beside the detail, it
/// still counts the edit.
#[test]
fn the_scopes_count_the_edit_while_a_view_shows() {
    for (tool, view, edit, change) in views() {
        let path = scratch(&format!("tool-view-scopes-{view}"));
        let mut driven = Driven::new(&TOOLS);
        driven.run([every_graph()]);
        driven.open(&path);
        driven.readings();
        driven.run([edit]);
        let edited = the_reading(&mut driven);

        let events = driven.run([show_of(tool, view)]);
        assert!(
            failures(&events).is_empty() && framed(&events),
            "{view}: {events:?}"
        );
        assert_eq!(the_reading(&mut driven), edited, "{view}");
        assert_eq!(driven.engine.seams.edit_frames, 1, "{view}");
        // The view's own frame counts otherwise.
        let shown = last_frame(&events);
        let mut counting = Vec::new();
        let size = [shown.width, shown.height];
        driven
            .engine
            .count(&shown.buffer, size, shown.through, &mut counting);
        assert_ne!(the_reading(&mut driven), edited, "{view}");

        // A change under the view, counted as the same edit with no view.
        driven.run([change]);
        let changed = the_reading(&mut driven);
        assert_ne!(changed, edited, "{view}");
        assert_eq!(driven.engine.seams.edit_frames, 2, "{view}");
        // Asked again, the frame shown is counted again from the edit's kept beside it.
        driven.run([Command::Scopes(None)]);
        driven.run([every_graph()]);
        assert_eq!(the_reading(&mut driven), changed, "{view}");
        assert_eq!(driven.engine.seams.edit_frames, 2, "{view}");

        let events = driven.run([Command::ShowView(None)]);
        assert!(framed(&events), "{view}: {events:?}");
        assert_eq!(the_reading(&mut driven), changed, "{view}");
        assert_eq!(driven.engine.seams.edit_frames, 2, "{view}");
        remove(&path);
    }
    zoomed_and_tiled();
}

/// The zones on at 100% with a budget just under both pipelines' untiled buffers, so the
/// fitted pipeline tiles beside the detail (decision 99), and the GPU's free memory leaving
/// the still little beside them: a change under the view counts as the same edit at Fit
/// with no view, the edit planned within the fitted plan's own limits, reading its cache
/// points in place rather than rendering demosaic's full-resolution image of its own.
fn zoomed_and_tiled() {
    let zoomed = Command::View(View {
        scale: ViewScale::Factor(1.0),
        centre: [0.4, 0.6],
    });
    let change = number(TOOL, "ev_minus_2", -1.0);
    let paths = ["measured", "reference", "tight"]
        .map(|name| scratch(&format!("tool-view-scopes-zoomed-{name}")));
    let mut measured = Driven::new(&TOOLS);
    measured.open(&paths[0]);
    measured.run([equalize(), show(Some("zones")), zoomed.clone()]);
    let (fitted, Some(detail), reserved) = taken(&measured) else {
        panic!("a detail");
    };

    let mut reference = Driven::new(&TOOLS);
    reference.run([every_graph()]);
    reference.open(&paths[1]);
    reference.run([equalize()]);
    reference.readings();
    reference.run([change.clone()]);
    let want = the_reading(&mut reference);

    let mut tight = Driven::within(&TOOLS, reserved + fitted + detail - 1);
    tight.run([every_graph()]);
    tight.open(&paths[2]);
    tight.run([equalize(), show(Some("zones")), zoomed]);
    let open = tight.engine.open.as_ref().expect("a photo open");
    let plan = (open.viewport.pipeline.as_ref())
        .expect("its pipeline")
        .plan();
    assert!(plan.tiled.is_some() && open.viewport.detail.is_some());
    // A GPU near full (decision 117): its free memory leaves the still beside the live
    // pipelines half the untiled fitted pipeline's buffers, more than the edit takes planned
    // as the fitted plan is, less than it takes untiled from the mosaic.
    let ceiling = 2 * tight.engine.limits.budget;
    tight.engine.view.ceiling = Some(ceiling);
    let open = tight.engine.open.as_ref().expect("a photo open");
    let held = ceiling - tight.engine.still_budget(open);
    tight.engine.view.ceiling = Some(held + fitted / 2);
    tight.readings();
    let events = tight.run([change]);
    assert!(failures(&events).is_empty(), "{events:?}");
    if last_frame(&events).overview.is_none() {
        // The fitted frame follows the detail in a turn of its own.
        tight.engine.turn(Vec::new(), None, &mut || false);
    }
    assert_eq!(the_reading(&mut tight), want);
    paths.iter().for_each(|path| remove(path));
}

/// The Colour picker's `On` over an area.
fn colour_picker() -> Command {
    Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::ColourPicker,
        area: true,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

/// The Colour picker's area moved to `[left, top, right, bottom]`.
fn area(at: [f32; 4]) -> Command {
    Command::PhotoMode(PhotoModeCommand::Area {
        from: [at[0], at[1]],
        to: [at[2], at[3]],
        done: true,
        keys: PickKeys::default(),
    })
}

/// The frame part of the one picker reading `commands` bring.
fn sampled(driven: &mut Driven, commands: impl IntoIterator<Item = Command>) -> FrameReading {
    let events = driven.run(commands);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut picked = driven.picked();
    picked.extend(events);
    let frames: Vec<_> = (picked.iter())
        .filter_map(|event| match event {
            Event::Picker {
                reading: Some(reading),
                ..
            } => reading.frame,
            _ => None,
        })
        .collect();
    let [frame] = frames[..] else {
        panic!("{picked:?}");
    };
    frame
}

/// While a view is on, the Colour picker measures the edit's frame, not the view's: an area
/// moved under it, and a change of the edit under it, read as with no view.
#[test]
fn the_colour_picker_measures_the_edit_while_a_view_shows() {
    let (whole, part) = ([0.0, 0.0, 1.0, 1.0], [0.1, 0.1, 0.6, 0.9]);
    for (tool, view, edit, change) in views() {
        let path = scratch(&format!("tool-view-picker-{view}"));
        let mut driven = Driven::new(&TOOLS);
        driven.open(&path);
        driven.run([edit]);
        sampled(&mut driven, [colour_picker(), area(part)]);
        let edited = sampled(&mut driven, [area(whole)]);

        // Moved under the view, measured with no render.
        driven.run([show_of(tool, view)]);
        driven.picked();
        sampled(&mut driven, [area(part)]);
        assert_eq!(sampled(&mut driven, [area(whole)]), edited, "{view}");

        // A change under the view, measured as the frame renders, as with no view.
        let changed = sampled(&mut driven, [change]);
        assert_ne!(changed, edited, "{view}");
        driven.run([Command::ShowView(None)]);
        driven.picked();
        sampled(&mut driven, [area(part)]);
        assert_eq!(sampled(&mut driven, [area(whole)]), changed, "{view}");
        remove(&path);
    }
}

/// A change the view plans out, Colour balance's under Tone equalizer's zones, keeps the
/// frame shown, at Fit and zoomed, and the scopes and the Colour picker still read it on the
/// edit, as with no view.
#[test]
fn a_change_the_view_plans_out_is_read_on_the_edit() {
    let change = number(BALANCE, "vibrance", 30.0);
    let path = scratch("tool-view-planned-out-reference");
    let mut reference = Driven::new(&TOOLS);
    reference.run([every_graph()]);
    reference.open(&path);
    reference.run([equalize(), colour_picker()]);
    reference.readings();
    reference.picked();
    let measured = sampled(&mut reference, [change.clone()]);
    let counted = the_reading(&mut reference);
    remove(&path);

    let zoomed = Command::View(View {
        scale: ViewScale::Factor(1.0),
        centre: [0.4, 0.6],
    });
    for (name, zoom) in [("fit", None), ("zoomed", Some(zoomed))] {
        let path = scratch(&format!("tool-view-planned-out-{name}"));
        let mut viewed = Driven::new(&TOOLS);
        viewed.run([every_graph()]);
        viewed.open(&path);
        viewed.run([equalize(), colour_picker(), show(Some("zones"))]);
        if let Some(zoom) = zoom {
            viewed.run([zoom]);
            // The fitted frame follows the detail in a turn of its own.
            viewed.engine.turn(Vec::new(), None, &mut || false);
        }
        viewed.readings();
        viewed.picked();
        let events = viewed.run([change.clone()]);
        assert!(
            failures(&events).is_empty() && !framed(&events),
            "{name}: {events:?}"
        );
        assert_eq!(the_reading(&mut viewed), counted, "{name}");
        let mut picked = viewed.picked();
        picked.extend(events);
        let frames: Vec<_> = (picked.iter())
            .filter_map(|event| match event {
                Event::Picker {
                    reading: Some(reading),
                    ..
                } => reading.frame,
                _ => None,
            })
            .collect();
        assert_eq!(frames, [measured], "{name}");
        remove(&path);
    }
}
