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

//! Lens Correction's Focal length, Aperture and Distance, the line of three typed fields
//! (`docs/tools/lens-correction.md`, N11), through the app's frame (decision 120): the
//! line after Lens model, the values with their units, a value set by Enter, Tab or a click
//! elsewhere as one change and one history step, Esc putting it back, a value of 0 or below
//! refused with its reason, a value of 0 in the warning state with its words, and the fold
//! into labelled rows below the width. The session is recorded.

use super::lens_bench::{lens_bench_of, values as lens_values};
use super::*;

const FOCAL: &str = "Focal length, in mm";
const APERTURE: &str = "Aperture: exact value";
const DISTANCE: &str = "Distance, in m";

/// The bench with Lens correction on the Lensfun method and the photo's focal length,
/// aperture and distance as given: the Adjust tab's section open, the photo live.
fn fields_bench(focal: f32, aperture: f32, distance: f32) -> Harness<'static, Bench> {
    lens_bench_of(|through| {
        let mut values = lens_values(through, "X-T3", "XF16-55mmF2.8 R LM WR", &[]);
        for (id, held) in [
            ("focal_length", focal),
            ("aperture", aperture),
            ("distance", distance),
        ] {
            let state = &mut values.tools[0];
            let found = state.controls.iter_mut().find(|c| c.control == id);
            found.unwrap().value = ControlValue::Number(held);
        }
        values
    })
}

fn at_rest() -> Harness<'static, Bench> {
    fields_bench(50.0, 5.6, 1000.0)
}

fn field<'a>(harness: &'a Harness<'static, Bench>, name: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::TextInput, name)
}

fn value(harness: &Harness<'static, Bench>, name: &str) -> Option<String> {
    field(harness, name).accesskit_node().value()
}

fn type_in(harness: &mut Harness<'static, Bench>, name: &str, text: &str) {
    field(harness, name).focus();
    harness.run();
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
}

fn set(control: &str, value: f32) -> Command {
    Command::SetControl {
        tool: "lens_correction".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    }
}

/// The tool's fields after Lens model and before Target geometry: the values as the tool
/// holds them, their units after the numbers and "f/" before the aperture.
#[test]
fn the_line_follows_lens_model_with_the_values_and_their_units() {
    let harness = at_rest();
    assert_eq!(value(&harness, FOCAL).as_deref(), Some("50"));
    assert_eq!(value(&harness, APERTURE).as_deref(), Some("5.6"));
    assert_eq!(value(&harness, DISTANCE).as_deref(), Some("1000"));
    let lens = harness.get_by_role_and_label(Role::ComboBox, "Lens model");
    let target = harness.get_by_label("Target geometry");
    let (focal, aperture, distance) = (
        field(&harness, FOCAL).rect(),
        field(&harness, APERTURE).rect(),
        field(&harness, DISTANCE).rect(),
    );
    assert!(lens.rect().bottom() <= focal.top(), "under Lens model");
    assert!(
        focal.bottom() <= target.rect().top(),
        "over Target geometry"
    );
    assert!(focal.right() < aperture.left() && aperture.right() < distance.left());
    assert!(
        (focal.center().y - distance.center().y).abs() < 1.0,
        "one line"
    );
    for unit in ["mm", "f/", "m"] {
        assert_eq!(harness.query_all_by_label(unit).count(), 1, "{unit}");
    }
    // The labels at rest are the units; the full names are the fields' accessible names,
    // the group's words the line's.
    assert!(harness.query_by_label("Focal length").is_none());
    harness.get_by_role_and_label(Role::Group, "Focal length, aperture and distance");
}

/// Each value typed is one `SetControl`, done: one change and one history step, by Enter,
/// by Tab and by a click elsewhere.
#[test]
fn a_typed_value_is_one_change_by_enter_tab_or_a_click_elsewhere() {
    let mut enter = at_rest();
    type_in(&mut enter, FOCAL, "35");
    assert!(enter.state().commands().is_empty(), "nothing while typing");
    enter.key_press(Key::Enter);
    enter.run();
    enter.run();
    let sent = enter.state().commands();
    assert_eq!(sent, [set("focal_length", 35.0)]);
    assert!(completes(&sent[0]), "a step of its own");

    let mut tab = at_rest();
    type_in(&mut tab, APERTURE, "2.8");
    tab.key_press(Key::Tab);
    tab.run();
    tab.run();
    assert_eq!(tab.state().commands(), [set("aperture", 2.8)]);
    assert!(field(&tab, DISTANCE).is_focused(), "the focus moved on");

    let mut away = at_rest();
    type_in(&mut away, DISTANCE, "3");
    // A click on the photo's room, away from every field.
    away.get_by_label("Target geometry").click();
    away.run();
    away.run();
    assert_eq!(away.state().commands(), [set("distance", 3.0)]);
}

/// Esc puts the value back and sends nothing; a number typed past the control's range stays
/// within it; a value typed that is the one held sets nothing.
#[test]
fn escape_puts_the_value_back_and_a_value_past_the_range_is_kept_within_it() {
    let mut harness = at_rest();
    type_in(&mut harness, FOCAL, "35");
    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert!(harness.state().commands().is_empty());
    assert_eq!(value(&harness, FOCAL).as_deref(), Some("50"));

    let mut same = at_rest();
    type_in(&mut same, FOCAL, "50.0");
    same.key_press(Key::Enter);
    same.run();
    same.run();
    assert!(same.state().commands().is_empty(), "no change, no step");

    let mut past = at_rest();
    type_in(&mut past, FOCAL, "20000");
    past.key_press(Key::Enter);
    past.run();
    past.run();
    assert_eq!(past.state().commands(), [set("focal_length", 10000.0)]);
}

/// 0, a number at or below it and what rounds to it at the digits shown are refused, not
/// sent, with the reason in the field's description while it is typed and the value put back.
#[test]
fn a_value_of_0_or_below_is_refused_with_its_reason() {
    for (name, typed, reason, held) in [
        (FOCAL, "0", "Focal length must be above 0 mm.", "50"),
        (FOCAL, "-5", "Focal length must be above 0 mm.", "50"),
        (FOCAL, "0.04", "Focal length must be above 0 mm.", "50"),
        (APERTURE, "0", "Aperture must be above 0.", "5.6"),
        (APERTURE, "−1", "Aperture must be above 0.", "5.6"),
        (DISTANCE, "0", "Distance must be above 0 m.", "1000"),
    ] {
        let mut harness = at_rest();
        type_in(&mut harness, name, typed);
        let said = field(&harness, name).accesskit_node().description();
        assert_eq!(said.as_deref(), Some(reason), "{name} {typed}");
        harness.key_press(Key::Enter);
        harness.run();
        harness.run();
        assert!(harness.state().commands().is_empty(), "{name} {typed}");
        assert_eq!(
            value(&harness, name).as_deref(),
            Some(held),
            "{name} {typed}"
        );
    }
}

/// A photo that records no focal length or aperture holds 0: the field says "unknown: type
/// it", still takes typing, and a value typed is set as any other.
#[test]
fn a_field_holding_0_says_the_photo_records_none_and_takes_the_value() {
    let mut harness = fields_bench(0.0, 0.0, 1000.0);
    for (name, said) in [
        (FOCAL, "Focal length unknown: type it"),
        (APERTURE, "Aperture unknown: type it"),
    ] {
        assert_eq!(value(&harness, name).as_deref(), Some("0"), "{name}");
        let node = field(&harness, name);
        assert_eq!(node.accesskit_node().description().as_deref(), Some(said));
    }
    // The distance is never unknown, and the values above 0 say nothing of it: the
    // description is the field's own tooltip.
    for (held, name) in [(&harness, DISTANCE), (&at_rest(), FOCAL)] {
        let said = field(held, name).accesskit_node().description();
        assert!(said.is_some_and(|said| !said.contains("unknown")), "{name}");
    }
    type_in(&mut harness, FOCAL, "35");
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(harness.state().commands(), [set("focal_length", 35.0)]);
}
