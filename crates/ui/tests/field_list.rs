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

//! A field's list of values in a fields row (`docs/gui.md`, Line rows and end items): ⌄ at
//! the end of a field that offers one, opening it by a press, and Alt+↓ with the focus in
//! the field; the list a dropdown hung from the field with the value it holds checked; a
//! value chosen reported as a number typed is, once; Esc closing it with nothing chosen;
//! typing taken as ever; room for ⌄ kept whether or not the list has values; and no ⌄ for a
//! field that offers none or is disabled. Read through AccessKit.

use apertrust_ui::components::{FieldsRow, RowField};
use apertrust_ui::testing::harness;
use apertrust_ui::{Theme, install};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const FOCAL: &str = "Focal length, in mm";
const APERTURE: &str = "Aperture: exact value";
const FOCAL_LIST: &str = "Focal length: list of values";
const APERTURE_LIST: &str = "Aperture: list of values";
const DISTANCE_LIST: &str = "Distance: list of values";

/// The line's three fields, their values and lists, and what it reported.
struct Line {
    width: f32,
    values: [f64; 3],
    /// Each field's list, none for a field that offers none.
    focal: Option<Vec<(f64, String)>>,
    aperture: Option<Vec<(f64, String)>>,
    distance: Option<Vec<(f64, String)>>,
    given: bool,
    least: f32,
    reported: Vec<(usize, f64)>,
}

fn entries(values: &[f64], unit: &str) -> Vec<(f64, String)> {
    values
        .iter()
        .map(|value| (*value, format!("{value} {unit}")))
        .collect()
}

fn line() -> Harness<'static, Line> {
    line_of(line_state())
}

/// A line of three fields, each with a list.
fn line_state() -> Line {
    Line {
        width: 330.0,
        values: [50.0, 5.6, 1000.0],
        focal: Some(entries(&[18.0, 24.0, 35.0, 50.0, 70.0], "mm")),
        aperture: Some(entries(&[2.8, 4.0, 5.6, 8.0], "f")),
        distance: Some(entries(&[0.25, 0.5, 1000.0], "m")),
        given: false,
        least: 0.0,
        reported: Vec::new(),
    }
}

fn line_of(state: Line) -> Harness<'static, Line> {
    let mut harness = harness()
        .with_size(vec2(640.0, 400.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| install(ctx, Theme::default()))
        .build_ui_state(
            |ui, state: &mut Line| {
                let mut focal = RowField::new("Focal length", state.values[0], 0.0..=10_000.0)
                    .decimals(1)
                    .trimmed()
                    .unit("mm");
                if let Some(list) = &state.focal {
                    focal = focal.list(list);
                }
                let mut aperture = RowField::new("Aperture", state.values[1], 0.0..=1000.0)
                    .decimals(2)
                    .trimmed()
                    .before("f/");
                if let Some(list) = &state.aperture {
                    aperture = aperture.list(list);
                }
                let mut distance = RowField::new("Distance", state.values[2], 0.0..=1000.0)
                    .decimals(2)
                    .trimmed()
                    .unit("m");
                if let Some(list) = &state.distance {
                    distance = distance.list(list);
                }
                if state.given {
                    distance = distance.disabled("Set by --conf for this run");
                }
                let fields = [focal, aperture, distance];
                ui.allocate_ui(vec2(state.width, 200.0), |ui| {
                    ui.set_width(state.width);
                    let row = FieldsRow::new(egui::Id::unique("lens"), "Lens values", &fields);
                    state.least = row.least_width(ui);
                    if let Some((at, value)) = row.show(ui) {
                        state.values[at] = value;
                        state.reported.push((at, value));
                    }
                });
                let _ = ui.button("After");
            },
            state,
        );
    harness.run();
    harness
}

fn is_open(harness: &Harness<'_, Line>) -> bool {
    harness.query_by_role(Role::Menu).is_some()
}

/// The words of the open list's lines, in the order they are drawn.
fn lines(harness: &Harness<'_, Line>) -> Vec<String> {
    let mut found: Vec<_> = harness
        .query_all_by_role(Role::MenuItemRadio)
        .filter_map(|node| Some((node.rect().min.y, node.accesskit_node().label()?)))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

fn chevron(harness: &Harness<'_, Line>, name: &str) -> egui::Rect {
    harness.get_by_role_and_label(Role::Button, name).rect()
}

fn focus(harness: &mut Harness<'_, Line>, name: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.run();
}

fn alt_down(harness: &mut Harness<'_, Line>) {
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    harness.run();
}

/// ⌄ is a button named by its field at the field's end, for a field that has values to
/// offer; one that offers none, or has none yet, or is disabled, draws none.
#[test]
fn a_field_with_values_draws_a_chevron_named_by_it_at_its_end() {
    let harness = line_of(Line {
        focal: Some(entries(&[18.0, 50.0], "mm")),
        aperture: Some(Vec::new()),
        distance: None,
        ..line_state()
    });
    let focal = harness.get_by_role_and_label(Role::TextInput, FOCAL).rect();
    let at = chevron(&harness, FOCAL_LIST);
    assert!(focal.contains_rect(at), "inside the field, at its end");
    assert!(at.center().x > focal.center().x);
    // The aperture has a list with no values yet, the distance none, and neither draws one.
    assert!(harness.query_by_label(APERTURE_LIST).is_none());
    assert!(harness.query_by_label(DISTANCE_LIST).is_none());
    // A disabled field offers none, whatever its list holds.
    let mut given = line();
    given.state_mut().given = true;
    given.run();
    assert!(given.query_by_label(DISTANCE_LIST).is_none());
    given.get_by_label(FOCAL_LIST);
}

/// A press on ⌄ opens the list under the field: its values in order with the words given,
/// the value the field holds the one checked; a second press closes it; nothing is reported
/// until a value is chosen.
#[test]
fn a_press_on_the_chevron_opens_the_list_with_the_held_value_checked() {
    let mut harness = line();
    assert!(!is_open(&harness));
    harness.get_by_label(FOCAL_LIST).click();
    harness.run();
    assert!(is_open(&harness));
    assert_eq!(
        lines(&harness),
        ["18 mm", "24 mm", "35 mm", "50 mm", "70 mm"]
    );
    let checked: Vec<_> = harness
        .query_all_by_role(Role::MenuItemRadio)
        .filter(|node| node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(checked, ["50 mm"]);
    // Hung from the field.
    let first = harness.get_by_role_and_label(Role::MenuItemRadio, "18 mm");
    let field = harness.get_by_role_and_label(Role::TextInput, FOCAL).rect();
    assert!(
        first.rect().top() >= field.bottom() - 1.0,
        "under the field"
    );
    assert!(first.rect().left() <= field.right(), "from the field");
    assert!(harness.state().reported.is_empty());
    harness.get_by_label(FOCAL_LIST).click();
    harness.run();
    assert!(!is_open(&harness));
    assert!(harness.state().reported.is_empty());
}

/// The held value is checked where an entry is it to the decimals the field shows: 5.6 with
/// two decimals matches the list's 5.6, and a value that no entry is checks none.
#[test]
fn only_an_entry_equal_to_the_held_value_at_its_decimals_is_checked() {
    for (held, checked) in [(5.6, Some("5.6 f")), (5.601, Some("5.6 f")), (5.0, None)] {
        let mut harness = line();
        harness.state_mut().values[1] = held;
        harness.run();
        harness.get_by_label(APERTURE_LIST).click();
        harness.run();
        let on: Vec<_> = harness
            .query_all_by_role(Role::MenuItemRadio)
            .filter(|node| node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
            .filter_map(|node| node.accesskit_node().label())
            .collect();
        assert_eq!(
            on,
            checked.map(str::to_owned).into_iter().collect::<Vec<_>>(),
            "{held}"
        );
    }
}

/// Alt+↓ with the focus in the field opens its list; without the focus in it, or with a
/// list that has no values, it opens nothing; ↓ alone does not open it.
#[test]
fn alt_down_in_the_field_opens_its_list_and_only_there() {
    let mut harness = line();
    focus(&mut harness, FOCAL);
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert!(!is_open(&harness), "↓ alone");
    alt_down(&mut harness);
    assert!(is_open(&harness));
    assert_eq!(lines(&harness).len(), 5, "the focal length's list");

    let mut elsewhere = line();
    alt_down(&mut elsewhere);
    assert!(!is_open(&elsewhere), "no focus in a field");
    // The focus on the button after the row.
    elsewhere.get_by_label("After").focus();
    elsewhere.run();
    alt_down(&mut elsewhere);
    assert!(!is_open(&elsewhere));

    let mut none = line();
    none.state_mut().aperture = Some(Vec::new());
    none.run();
    focus(&mut none, APERTURE);
    alt_down(&mut none);
    assert!(!is_open(&none), "a list with no values");
    // The field's own list is the one it opens.
    let mut second = line();
    focus(&mut second, APERTURE);
    alt_down(&mut second);
    assert_eq!(lines(&second), ["2.8 f", "4 f", "5.6 f", "8 f"]);
}

/// A value chosen is reported once, by its field's place, as a number typed is, and closes
/// the list; Enter chooses the highlighted one, and the list opened from the keyboard is
/// answered by the keys alone.
#[test]
fn a_value_chosen_is_reported_once_by_its_field_and_closes_the_list() {
    let mut harness = line();
    harness.get_by_label(FOCAL_LIST).click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "35 mm")
        .click();
    harness.run();
    harness.run();
    assert!(!is_open(&harness));
    assert_eq!(harness.state().reported, [(0, 35.0)]);
    // The field shows the value the caller applied.
    let node = harness.get_by_role_and_label(Role::TextInput, FOCAL);
    assert_eq!(node.accesskit_node().value().as_deref(), Some("35"));

    // By the keys: Alt+↓, the arrows, Enter.
    let mut keys = line();
    focus(&mut keys, APERTURE);
    alt_down(&mut keys);
    keys.key_press(Key::ArrowDown);
    keys.run();
    keys.key_press(Key::Enter);
    keys.run();
    keys.run();
    assert!(!is_open(&keys));
    assert_eq!(keys.state().reported, [(1, 8.0)]);
}

/// Esc closes the list with nothing chosen and nothing reported, and the field keeps the
/// focus, so a value typed next is its own.
#[test]
fn escape_closes_the_list_with_nothing_chosen() {
    let mut harness = line();
    focus(&mut harness, FOCAL);
    alt_down(&mut harness);
    assert!(is_open(&harness));
    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert!(!is_open(&harness));
    assert!(harness.state().reported.is_empty());
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, FOCAL)
            .is_focused(),
        "the focus goes back to the field"
    );
}

/// A field with a list is typed in as any: a value typed is reported once by Enter, and the
/// list is not opened by typing.
#[test]
fn typing_in_a_field_with_a_list_is_taken_as_ever() {
    let mut harness = line();
    focus(&mut harness, FOCAL);
    harness.event(Event::Text("85".to_owned()));
    harness.run();
    assert!(!is_open(&harness));
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(harness.state().reported, [(0, 85.0)]);
    assert!(!is_open(&harness));
}

/// The room for ⌄ is kept whether or not the list has values, and the number ends before it:
/// the fields' widths and the fold's width are the same with a list and with none yet, so a
/// list that arrives later moves nothing; a field that offers none keeps none.
#[test]
fn the_room_for_the_chevron_is_kept_whatever_the_list_holds() {
    let listed = line();
    let mut empty = line();
    empty.state_mut().focal = Some(Vec::new());
    empty.state_mut().aperture = Some(Vec::new());
    empty.state_mut().distance = Some(Vec::new());
    empty.run();
    for name in [FOCAL, APERTURE, "Distance, in m"] {
        let (a, b) = (
            listed.get_by_role_and_label(Role::TextInput, name).rect(),
            empty.get_by_role_and_label(Role::TextInput, name).rect(),
        );
        assert_eq!(a, b, "{name}");
    }
    assert_eq!(listed.state().least, empty.state().least);
    // A line of fields that offer no list needs less: the room for ⌄ is the lists'.
    let bare = line_of(Line {
        focal: None,
        aperture: None,
        distance: None,
        ..line_state()
    });
    assert!(bare.state().least < listed.state().least);
    // The number ends before ⌄: the field's value is right-aligned short of the button.
    let (field, at) = (
        listed.get_by_role_and_label(Role::TextInput, FOCAL).rect(),
        chevron(&listed, FOCAL_LIST),
    );
    assert!(at.left() > field.center().x && at.right() <= field.right());
}
