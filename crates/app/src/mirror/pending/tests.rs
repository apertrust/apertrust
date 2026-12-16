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

use super::*;
use crate::testing::tool_panel::{set, twin_views, untouched};
use apertrust_engine::session::ToolState;
use apertrust_plugin::ImageContext;
use apertrust_tools::testing::{self, Twin};
use apertrust_tools::{ProcessingDefinition, ProcessingTool};

/// Twin's definition with an `unview` that panics, as a tool's code may, and a `view`
/// and an `available` that panic too or are Twin's; it counts the panics.
struct Panicking {
    view_panics: bool,
    available_panics: bool,
    panics: std::sync::atomic::AtomicUsize,
}

impl Panicking {
    fn new(view_panics: bool) -> Self {
        Self {
            view_panics,
            available_panics: false,
            panics: Default::default(),
        }
    }

    fn panics(&self) -> usize {
        self.panics.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn panic(&self, what: &str) -> ! {
        self.panics
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        panic!("{what} that panics")
    }
}

impl ProcessingTool for Panicking {
    fn definition(&self) -> &'static ProcessingDefinition {
        Twin.definition()
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        &[]
    }

    fn bind(
        &self,
        _: &apertrust_tools::ToolValues,
        _: &apertrust_plugin::ImageContext,
        _: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        Vec::new()
    }

    fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
        if self.view_panics {
            self.panic("a view")
        }
        Twin.view(view, values, image)
    }

    fn unview(&self, _: &str, _: &[f32], _: &ImageContext) -> Option<Controls> {
        self.panic("an unview")
    }

    fn available(&self, control: &str, values: &Controls, image: &ImageContext) -> bool {
        if self.available_panics {
            self.panic("an available")
        }
        Twin.available(control, values, image)
    }
}

/// Twin's `x` set to 30 and its pair's sum to 110, as the app sends them.
fn twin_changes() -> [Pending; 2] {
    [("x", 30.0), ("sum", 110.0)].map(|(control, value)| Pending::Control {
        tool: "twin",
        control,
        value: ControlValue::Number(value),
    })
}

#[test]
fn a_view_the_report_leaves_out_is_never_asked_for() {
    // The session leaves out a view whose tool panics: a change to its controls, or
    // to one of its coordinates, shows without calling it.
    let mut state = untouched(&Twin);
    state.views.clear();
    let (tool, image) = (Panicking::new(true), testing::image());
    for change in twin_changes() {
        change.show(&tool, &mut state, &image);
    }
    Pending::Reset {
        tool: "twin",
        control: "x",
    }
    .show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 0);
    assert_eq!(
        control(&state, "y").unwrap().value,
        ControlValue::Number(60.0)
    );
    assert!(state.views.is_empty());
}

#[test]
fn a_view_or_unview_that_panics_on_pending_values_shows_nothing() {
    // Reported, as a view that works on the session's values is: a coordinate set
    // through an `unview` that panics shows nothing, as the session refuses it ...
    let image = testing::image();
    let untouched = untouched(&Twin);
    let tool = Panicking::new(false);
    let mut state = untouched.clone();
    let [_, sum] = twin_changes();
    sum.show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 1);
    assert_eq!(state, untouched);
    // ... and a control set through its own row shows, its views as reported where
    // their `view` panics.
    let tool = Panicking::new(true);
    let [x, _] = twin_changes();
    x.show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 2, "one for each view");
    assert_eq!(
        control(&state, "x").unwrap().value,
        ControlValue::Number(30.0)
    );
    assert_eq!(state.views, untouched.views);
}

#[test]
fn an_availability_that_panics_on_pending_values_leaves_it_as_reported() {
    let image = testing::image();
    let mut state = untouched(&Twin);
    control_mut(&mut state, "y").unwrap().available = false;
    let tool = Panicking {
        available_panics: true,
        ..Panicking::new(false)
    };
    let [x, _] = twin_changes();
    x.show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 1);
    // The value shows, and each control's availability as the session reported it.
    let shown = |id| control(&state, id).unwrap();
    assert_eq!(shown("x").value, ControlValue::Number(30.0));
    assert!(shown("x").available);
    assert!(!shown("y").available);
}

/// Twin with x and y at their defaults, kept, as a write through a view can leave them,
/// and its views' coordinates `pair` and `mix`, kept: held where they are off the
/// tool's view of x and y.
fn twin_held(pair: [f32; 2], mix: [f32; 2]) -> ToolState {
    let mut state = untouched(&Twin);
    for (id, value) in [("x", 20.0), ("y", 60.0)] {
        set(
            &mut state,
            id,
            ControlValue::Number(value),
            Some(Mark::Kept),
        );
    }
    let shown = pair.into_iter().chain(mix);
    for (coordinate, value) in state.views.iter_mut().zip(shown) {
        coordinate.value = value;
        coordinate.mark = Some(Mark::Kept);
    }
    state
}

#[test]
fn a_reset_ends_every_hold_over_a_control_whose_value_shows_the_same() {
    // The mix held a rounding off its view of x and y at their defaults.
    let image = testing::image();
    let off = [140f32.next_up(), -20.0];
    // x reset: its value shows the same, but out of the edit it holds nothing, so the
    // mix is its view of x and y again, as the session reports.
    let mut state = twin_held([80.0, -40.0], off);
    Pending::Reset {
        tool: "twin",
        control: "x",
    }
    .show(&Twin, &mut state, &image);
    assert_eq!(twin_views(&state), [[80.0, -40.0], [140.0, -20.0]]);
    // The pair's difference reset, a rounding off its default: both of its
    // coordinates are back, so x and y are out of the edit, their values the same, and
    // the mix is its view of them again too.
    let mut state = twin_held([80.0, (-40f32).next_up()], off);
    Pending::Reset {
        tool: "twin",
        control: "difference",
    }
    .show(&Twin, &mut state, &image);
    assert_eq!(twin_views(&state), [[80.0, -40.0], [140.0, -20.0]]);
    assert!(state.controls.iter().all(|c| c.mark.is_none()));
}

/// A `Pending::Controls` shows a tool's controls one command sets together, as the session
/// applies them: a Freehand frame of left 10 and right 60 written as left 60 and right 10
/// shows those, never the left clamped to 39 by the right's old 60 (#1314).
#[test]
fn a_controls_pending_shows_its_values_together() {
    use apertrust_tools::processing::crop::{CROP, Crop};
    let image = crate::testing::tool_panel::crop_photo();
    let mut state = crate::testing::tool_panel::crop(&[
        ("aspect_first_term", 0.0),
        ("aspect_second_term", 0.0),
        ("left", 10.0),
        ("right", 60.0),
        ("top", 10.0),
        ("bottom", 10.0),
    ]);
    let margins = [("left", 60.0), ("right", 10.0)]
        .map(|(control, value)| (control, ControlValue::Number(value)));
    let written = Pending::Controls {
        tool: CROP,
        values: margins.to_vec(),
    };
    written.show(&Crop, &mut state, &image);
    let shown = values(&state);
    assert_eq!((shown.number("left"), shown.number("right")), (60.0, 10.0));
}

/// A pending change shows the preset rows as the session will report them (decision 27):
/// Sample's look on a photo of ISO 1600, its automatic entry relabelled with the ISO a
/// brightness of 1 EV makes, its ids as they were, and matched once the grain is the
/// entry's.
#[test]
fn a_pending_change_shows_a_preset_row_s_listed_options_and_match_for_the_values_shown() {
    use apertrust_engine::session::{Listed, ListedLabel};
    use apertrust_tools::testing::Sample;
    let mut image = testing::image();
    image.camera.as_mut().expect("a raw's").iso = 1600.0;
    let mut state = untouched(&Sample);
    state.presets[0].listed = Sample.listed("look", &values(&state), &image);
    let brighter = Pending::Control {
        tool: "sample",
        control: "brightness",
        value: ControlValue::Number(1.0),
    };
    brighter.show(&Sample, &mut state, &image);
    let look = &state.presets[0];
    let auto = Listed {
        id: "auto".to_owned(),
        label: ListedLabel::Message {
            id: "iso",
            args: vec![("iso", 3200)],
        },
    };
    assert_eq!(look.listed[0], auto);
    let ids: Vec<&str> = look.listed.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["auto", "profile-0", "profile-1"]);
    assert_eq!(look.matching, None);
    let grain = Pending::Control {
        tool: "sample",
        control: "grain",
        value: ControlValue::Number(16.0),
    };
    grain.show(&Sample, &mut state, &image);
    assert_eq!(state.presets[0].matching.as_deref(), Some("auto"));
}
