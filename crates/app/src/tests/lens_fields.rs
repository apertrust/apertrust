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
//! into labelled rows below the width; and their lists of values, darktable's for the lens
//! the session reports, from a chevron or Alt+↓, a value chosen one change and one history
//! step as the same typed is. The session is recorded.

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

/// The values the bench reports: the three fields holding `held`, and, where a lens is found,
/// the range the operation computes for it, `[shortest, longest, widest]`: the lists' cut.
fn fields_values(through: u64, held: [f32; 3], range: Option<[f32; 3]>) -> Values {
    let mut values = lens_values(through, "X-T3", "XF16-55mmF2.8 R LM WR", &[]);
    let state = &mut values.tools[0];
    for (id, held) in ["focal_length", "aperture", "distance"]
        .into_iter()
        .zip(held)
    {
        let found = state.controls.iter_mut().find(|c| c.control == id);
        found.unwrap().value = ControlValue::Number(held);
    }
    state.computed = [
        "lensfun_min_focal",
        "lensfun_max_focal",
        "lensfun_min_aperture",
    ]
    .into_iter()
    .enumerate()
    .map(|(at, id)| apertrust_engine::session::ComputedState {
        id,
        value: range.map(|range| range[at]),
    })
    .collect();
    values
}

/// The bench with the fields holding 50 mm, f/5.6 and 1000 m and `range` computed for the
/// lens, none where no lens is found.
fn listed(range: Option<[f32; 3]>) -> Harness<'static, Bench> {
    lens_bench_of(move |through| fields_values(through, [50.0, 5.6, 1000.0], range))
}

/// The session reports the lens's `range` anew, the fields holding what they held.
fn report_range(harness: &mut Harness<'static, Bench>, range: Option<[f32; 3]>) {
    let through = harness.state().record.count();
    let values = fields_values(through, [50.0, 5.6, 1000.0], range);
    harness.state().queue(Event::Values(values));
    harness.run();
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

const FOCAL_LIST: &str = "Focal length: list of values";
const APERTURE_LIST: &str = "Aperture: list of values";
const DISTANCE_LIST: &str = "Distance: list of values";

/// A zoom of 18 to 55 mm, f/2.8 at the widest.
const ZOOM: [f32; 3] = [18.0, 55.0, 2.8];

/// The words of the open list's lines, in the order they are drawn.
fn open_list(harness: &Harness<'static, Bench>) -> Vec<String> {
    let mut found: Vec<_> = harness
        .query_all_by_role(Role::MenuItemRadio)
        .filter_map(|node| Some((node.rect().min.y, node.accesskit_node().label()?)))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

fn list_is_open(harness: &Harness<'static, Bench>) -> bool {
    harness.query_by_role(Role::Menu).is_some()
}

/// Each field's list is darktable's for the lens the session reports: the focal lengths
/// from the lens's shortest to its longest in the table, the apertures from its widest
/// to f/90, and the distances from 0.25 m by root 2 to 1000 m, each written at the field's
/// digits with its unit, and the held value is the one checked.
#[test]
fn each_field_lists_darktable_s_values_for_the_lens_found() {
    let mut harness = listed(Some(ZOOM));
    harness.get_by_label(FOCAL_LIST).click();
    harness.run();
    assert_eq!(
        open_list(&harness),
        [
            "18 mm", "20 mm", "24 mm", "28 mm", "30 mm", "31 mm", "35 mm", "38 mm", "40 mm",
            "43 mm", "45 mm", "50 mm", "55 mm"
        ]
    );
    let checked: Vec<_> = harness
        .query_all_by_role(Role::MenuItemRadio)
        .filter(|node| node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(checked, ["50 mm"]);
    harness.key_press(Key::Escape);
    harness.run();

    harness.get_by_label(APERTURE_LIST).click();
    harness.run();
    let apertures = open_list(&harness);
    assert_eq!(&apertures[..4], ["f/2.8", "f/3.2", "f/3.4", "f/4"]);
    assert_eq!(apertures.len(), 28);
    assert_eq!(apertures.last().map(String::as_str), Some("f/90"));
    assert!(apertures.contains(&"f/5.6".to_owned()));
    harness.key_press(Key::Escape);
    harness.run();

    harness.get_by_label(DISTANCE_LIST).click();
    harness.run();
    let distances = open_list(&harness);
    assert_eq!(
        &distances[..5],
        ["0.25 m", "0.35 m", "0.5 m", "0.71 m", "1 m"]
    );
    assert_eq!(distances.len(), 25);
    assert_eq!(distances.last().map(String::as_str), Some("1000 m"));
    // Nothing was chosen: nothing was sent.
    assert!(harness.state().commands().is_empty());
}

/// The lists follow the lens: a prime lists its one focal length, another zoom its own
/// range, and where no lens is found the fields offer no list, the chevrons gone and Alt+↓
/// opening nothing.
#[test]
fn the_lists_follow_the_range_the_values_report_and_none_where_no_lens_is_found() {
    let mut harness = listed(Some([85.0, 85.0, 1.4]));
    harness.get_by_label(FOCAL_LIST).click();
    harness.run();
    assert_eq!(open_list(&harness), ["85 mm"]);
    harness.key_press(Key::Escape);
    harness.run();
    harness.get_by_label(APERTURE_LIST).click();
    harness.run();
    assert_eq!(&open_list(&harness)[..3], ["f/1.4", "f/1.8", "f/2"]);
    harness.key_press(Key::Escape);
    harness.run();
    // A new lens: the same field, another list.
    report_range(&mut harness, Some([70.0, 200.0, 4.0]));
    harness.get_by_label(FOCAL_LIST).click();
    harness.run();
    let focal = open_list(&harness);
    assert_eq!(&focal[..3], ["70 mm", "75 mm", "77 mm"]);
    assert_eq!(focal.last().map(String::as_str), Some("200 mm"));
    harness.key_press(Key::Escape);
    harness.run();
    // None found: no list for any field, and Alt+↓ in a field opens nothing.
    report_range(&mut harness, None);
    for list in [FOCAL_LIST, APERTURE_LIST, DISTANCE_LIST] {
        assert!(harness.query_by_label(list).is_none(), "{list}");
    }
    field(&harness, FOCAL).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::ALT, Key::ArrowDown);
    harness.run();
    assert!(!list_is_open(&harness));
    // The fields still take typing.
    assert_eq!(value(&harness, FOCAL).as_deref(), Some("50"));
}

/// A value chosen from a list is one `SetControl`, done, as the same value typed is, one
/// change and one history step, and it is the number the list writes at the field's digits:
/// the distance's 0.35 m is 0.35, not the 0.3535… the series reaches.
#[test]
fn a_value_chosen_is_one_change_as_the_same_typed_is() {
    for (list, entry, control, wanted) in [
        (FOCAL_LIST, "35 mm", "focal_length", 35.0),
        (APERTURE_LIST, "f/8", "aperture", 8.0),
        (DISTANCE_LIST, "0.35 m", "distance", 0.35),
        (DISTANCE_LIST, "1 m", "distance", 1.0),
    ] {
        let mut harness = listed(Some(ZOOM));
        harness.get_by_label(list).click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItemRadio, entry)
            .click();
        harness.run();
        harness.run();
        let sent = harness.state().commands();
        assert_eq!(sent, [set(control, wanted)], "{entry}");
        assert!(completes(&sent[0]), "a step of its own: {entry}");
        assert!(!list_is_open(&harness), "{entry}");
    }
    // The same value typed sends the same command.
    let mut typed = listed(Some(ZOOM));
    type_in(&mut typed, FOCAL, "35");
    typed.key_press(Key::Enter);
    typed.run();
    typed.run();
    assert_eq!(typed.state().commands(), [set("focal_length", 35.0)]);
}

/// Alt+↓ with the focus in a field opens its list, the arrows and Enter choose from it, and
/// Esc closes it with nothing sent.
#[test]
fn alt_down_opens_the_list_the_keys_choose_from_it_and_escape_sends_nothing() {
    let mut harness = listed(Some(ZOOM));
    field(&harness, APERTURE).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::ALT, Key::ArrowDown);
    harness.run();
    assert!(list_is_open(&harness));
    assert_eq!(
        open_list(&harness).first().map(String::as_str),
        Some("f/2.8")
    );
    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert!(!list_is_open(&harness));
    assert!(harness.state().commands().is_empty());

    // Alt+↓ again, then ↓ twice from the held value, f/5.6, to f/6.3 and f/7.1, and Enter.
    field(&harness, APERTURE).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::ALT, Key::ArrowDown);
    harness.run();
    for _ in 0..2 {
        harness.key_press(Key::ArrowDown);
        harness.run();
    }
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(harness.state().commands(), [set("aperture", 7.1)]);
}

/// The fields' room for the chevron does not depend on whether the lens is found: the line
/// is where it was when the range arrives.
#[test]
fn the_line_does_not_move_when_the_lens_is_found() {
    let mut harness = listed(None);
    let rects = |harness: &Harness<'static, Bench>| {
        [FOCAL, APERTURE, DISTANCE].map(|name| field(harness, name).rect())
    };
    let before = rects(&harness);
    report_range(&mut harness, Some(ZOOM));
    assert_eq!(rects(&harness), before);
    harness.get_by_label(FOCAL_LIST);
}
