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

//! A compute end item that reads what an operation computes (decision 87): the session
//! works the value out for the edit as it stands and passes it to the tool's `apply`, as
//! [`LensNames`]' Scale reads lens's automatic scale for the camera and lens chosen.

use apertrust_tools::processing::lens_correction::Ungated;
use apertrust_tools::testing::{AUTO_SCALE, LensNames};

use super::*;

/// [`LensNames`]' `control` set to `value`, the change done.
fn set_lens(control: &str, value: ControlValue) -> Command {
    Command::SetControl {
        tool: "lens_names".to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    }
}

/// [`LensNames`]' Scale's number in `events`' values.
fn scale(events: &[Event]) -> f32 {
    match control(values(events), "lens_names", "scale").value {
        ControlValue::Number(scale) => scale,
        ref value => panic!("{value:?}"),
    }
}

/// Scale's automatic scale writes lens's `lensfun_autoscale` for the camera and the lens
/// the tool holds, the scale the lens's choice wrote at the same focal length, in one
/// step, and 1 for a lens lensfun lacks; with the tool off the edit plans no lens, so
/// nothing is worked out.
#[test]
fn a_compute_reads_what_its_operation_computes_for_the_edit_as_it_stands() {
    let path = scratch("computes-autoscale");
    let mut driven = Driven::new(&[&LensNames]);
    driven.open(&path);
    let text = |name: &str| ControlValue::Text(name.to_owned());
    let events = driven.run([
        set_lens("camera", text("X-T5")),
        set_lens("lens", text("XF18mmF2 R")),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let chosen = scale(&events);
    assert_ne!(chosen, 1.0);
    let events = driven.run([set_lens("scale", ControlValue::Number(1.5))]);
    let steps = history(&events).steps.len();
    let auto = Command::Compute {
        tool: "lens_names".to_owned(),
        compute: AUTO_SCALE.to_owned(),
    };
    let events = driven.run([auto.clone()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(scale(&events), chosen);
    assert_eq!(history(&events).steps.len(), steps + 1);

    // A lens lensfun lacks: its scale, 1, as darktable's `_get_autoscale_lf` gives.
    driven.run([set_lens("lens", text("Nonesuch 1mm f/99"))]);
    let events = driven.run([auto.clone()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(scale(&events), 1.0);
    // Off, the edit plans no lens, so nothing computes and nothing is worked out.
    let off = Command::Enable {
        tool: "lens_names".to_owned(),
        on: false,
    };
    driven.run([off]);
    let events = driven.run([auto]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NotComputed { .. }]),
        "{events:?}"
    );
    driven.writes();
    remove(&path);
}

/// Lens Correction's three fields' lists are cut to the lens the tool's names find, which
/// the session reports with the tool's state: the
/// lens's shortest and longest focal length and its widest aperture; none for a lens
/// lensfun lacks, on or off.
#[test]
fn the_values_carry_the_range_of_the_lens_the_fields_lists_are_cut_to() {
    fn range(events: &[Event]) -> Vec<(&'static str, Option<f32>)> {
        let state = (values(events).tools.iter())
            .find(|state| state.tool == "lens_correction")
            .expect("Lens correction in the values");
        state.computed.iter().map(|c| (c.id, c.value)).collect()
    }
    let set = |control: &str, value: ControlValue| Command::SetControl {
        tool: "lens_correction".to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    let text = |name: &str| ControlValue::Text(name.to_owned());
    let path = scratch("computes-lens-range");
    let mut driven = Driven::new(&[&Ungated]);
    let opened = driven.open(&path);
    let ids = [
        "lensfun_min_focal",
        "lensfun_max_focal",
        "lensfun_min_aperture",
    ];
    // Reported for every id, none as the photo names no lens.
    assert_eq!(range(&opened), ids.map(|id| (id, None)));
    let events = driven.run([
        set("camera_model", text("X-T5")),
        set("lens_model", text("XF18mmF2 R")),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        range(&events),
        [
            ("lensfun_min_focal", Some(18.0)),
            ("lensfun_max_focal", Some(18.0)),
            ("lensfun_min_aperture", Some(2.0)),
        ]
    );
    // A lens lensfun lacks finds none.
    let events = driven.run([set("lens_model", text("Nonesuch 1mm f/99"))]);
    assert_eq!(range(&events), ids.map(|id| (id, None)));
    // Off, still none.
    let events = driven.run([Command::Enable {
        tool: "lens_correction".to_owned(),
        on: false,
    }]);
    assert_eq!(range(&events), ids.map(|id| (id, None)));
    driven.writes();
    remove(&path);
}

/// With Lens Correction off, its fields' lists still follow the lens the photo names, as
/// darktable fills its comboboxes with the module off: the values report reads what they
/// are cut to as if the tool were on, the same range on and off. Nothing else of an off
/// tool is read so: Exposure's computed EC is none while it is off, and Scale's
/// automatic scale is refused.
#[test]
fn an_off_tool_s_lists_follow_the_photo_as_if_it_were_on() {
    use apertrust_tools::processing::exposure::Exposure;

    fn state<'e>(events: &'e [Event], tool: &str) -> &'e ToolState {
        (values(events).tools.iter())
            .find(|state| state.tool == tool)
            .unwrap_or_else(|| panic!("{tool} in the values"))
    }
    fn computed(events: &[Event], tool: &str) -> Vec<(&'static str, Option<f32>)> {
        let state = state(events, tool);
        state.computed.iter().map(|c| (c.id, c.value)).collect()
    }
    let enable = |tool: &str, on: bool| Command::Enable {
        tool: tool.to_owned(),
        on,
    };
    let path = scratch("computes-lens-range-off");
    let mut driven = Driven::new(&[&Ungated, &Exposure]);
    driven.engine.load = loading(synthetic_on_an_x_t5);
    let opened = driven.open(&path);
    let range = [
        ("lensfun_min_focal", Some(18.0)),
        ("lensfun_max_focal", Some(18.0)),
        ("lensfun_min_aperture", Some(2.0)),
    ];
    // Untouched, so off: the XF18mmF2 R's range.
    assert!(!state(&opened, "lens_correction").enabled);
    assert_eq!(computed(&opened, "lens_correction"), range);
    // On, the same; off again, the same.
    let events = driven.run([enable("lens_correction", true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(state(&events, "lens_correction").enabled);
    assert_eq!(computed(&events, "lens_correction"), range);
    let events = driven.run([enable("lens_correction", false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(computed(&events, "lens_correction"), range);
    // A compute of the tool off still works nothing out.
    let events = driven.run([Command::Compute {
        tool: "lens_correction".to_owned(),
        compute: "automatic_scale".to_owned(),
    }]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NotComputed { .. }]),
        "{events:?}"
    );
    // Exposure's computed EC, shown in automatic mode, is none while it is off.
    let events = driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "mode".to_owned(),
        value: ControlValue::Choice(1),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let [(_, on)] = computed(&events, "exposure")[..] else {
        panic!("one computed value");
    };
    assert!(on.is_some());
    let events = driven.run([enable("exposure", false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(computed(&events, "exposure"), [("computed_exposure", None)]);
    driven.writes();
    remove(&path);
}
