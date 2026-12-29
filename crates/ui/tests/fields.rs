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

//! The fields row (decision 107; `docs/gui.md`, Line rows and end items): its fields
//! sharing the line's width, its fold below its least width and only there, its labels
//! folded, its own words at its start where it is labelled, a field sized for a value, a
//! disabled field, a refused one, the group screen readers hear, the Tab order and a
//! typed value reported once; Lens Correction's line of three typed numbers above 0, their
//! units for labels, a value of 0 in the warning state, one at or below 0 refused while it
//! is typed; and the gallery's Fields rows, photographed at twice the size.
//! Accepted with `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui --test fields`, reviewed
//! like a golden image.

mod common;

use apertrust_ui::components::{FieldsRow, RowField};
use apertrust_ui::gallery::Gallery;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::accesskit::Role;
use egui::{Event, Key};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// The row's width, the width and height it shows, whether the height is given, and what
/// it reported.
struct State {
    width: f32,
    values: [f64; 2],
    given: bool,
    least: f32,
    reported: Vec<(usize, f64)>,
    /// Why the width's value last typed was refused, if it was.
    refused: Option<&'static str>,
    /// Whether its words are drawn at its start.
    labelled: bool,
    /// The value both fields are sized for, if not their range's ends.
    fits: Option<f64>,
}

/// Export's size in pixels as a fields row `width` points wide.
fn row(width: f32, given: bool) -> Harness<'static, State> {
    row_of(width, given, false, None)
}

/// The same row with its words at its start, as Crop's Size.
fn labelled(width: f32) -> Harness<'static, State> {
    row_of(width, false, true, None)
}

fn row_of(width: f32, given: bool, labelled: bool, fits: Option<f64>) -> Harness<'static, State> {
    let state = State {
        width,
        values: [2048.0, 1365.0],
        given,
        least: 0.0,
        reported: Vec::new(),
        refused: None,
        labelled,
        fits,
    };
    let mut harness = harness()
        .with_size(egui::vec2(640.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, state: &mut State| {
                let mut height = RowField::new("Height", state.values[1], 0.0..=100_000.0)
                    .before("×")
                    .unit("px");
                if state.given {
                    height = height.disabled("Set by --conf for this run");
                }
                let mut width = RowField::new("Width", state.values[0], 0.0..=100_000.0).unit("px");
                if let Some(why) = state.refused {
                    width = width.refused(why);
                }
                if let Some(value) = state.fits {
                    (width, height) = (width.fits(value), height.fits(value));
                }
                let fields = [width, height];
                ui.allocate_ui(egui::vec2(state.width, 100.0), |ui| {
                    ui.set_width(state.width);
                    let mut row =
                        FieldsRow::new(egui::Id::unique("size"), "Size in pixels", &fields);
                    if state.labelled {
                        row = row.labelled();
                    }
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

const WIDTH: &str = "Width, in px";
const HEIGHT: &str = "Height, in px";

fn field(harness: &Harness<'_, State>, name: &str) -> egui::Rect {
    harness.get_by_role_and_label(Role::TextInput, name).rect()
}

/// Whether the fields are on one line.
fn one_line(harness: &Harness<'_, State>) -> bool {
    (field(harness, WIDTH).center().y - field(harness, HEIGHT).center().y).abs() < 0.5
}

fn least() -> f32 {
    row(296.0, false).state().least
}

#[test]
fn on_one_line_the_fields_share_the_width_equally() {
    let harness = row(296.0, false);
    assert!(one_line(&harness));
    let (w, h) = (field(&harness, WIDTH), field(&harness, HEIGHT));
    assert_eq!(w.width(), h.width());
    assert!(w.right() < h.left());
    // No label of its own, nor the fields' names.
    assert!(harness.query_by_label("Width").is_none());
    assert!(harness.query_by_label("Size in pixels").is_some());
    // Wider, they grow alike.
    let wide = row(400.0, false);
    assert_eq!(field(&wide, WIDTH).width(), field(&wide, HEIGHT).width());
    assert!(field(&wide, WIDTH).width() > w.width());
}

#[test]
fn it_folds_exactly_below_its_least_width() {
    let least = least();
    // Two fields as wide as "100000" needs, the separator, the unit, the gaps and the inset.
    assert!(least > 100.0 && least < 200.0, "{least}");
    assert!(one_line(&row(least.ceil(), false)), "at {least}");
    assert!(one_line(&row(least.ceil() + 1.0, false)));
    let folded = row(least.ceil() - 1.0, false);
    assert!(!one_line(&folded), "under {least}");
    // Width above Height, each its own row.
    let (w, h) = (field(&folded, WIDTH), field(&folded, HEIGHT));
    assert!(w.bottom() <= h.top(), "{w:?} {h:?}");
    // Typing never folds it: the fold follows the width, never the values.
    let mut harness = row(least.ceil(), false);
    harness.state_mut().values = [99_999.0, 99_999.0];
    harness.run();
    assert!(one_line(&harness));
}

#[test]
fn folded_each_row_carries_its_label() {
    let harness = row(140.0, false);
    assert!(!one_line(&harness));
    for (label, name) in [("Width", WIDTH), ("Height", HEIGHT)] {
        let label = harness.get_by_label(label).rect();
        let field = field(&harness, name);
        assert!((label.center().y - field.center().y).abs() < 1.0, "{name}");
        assert!(label.right() < field.left(), "{name}");
    }
    // No separator folded.
    assert!(harness.query_by_label("×").is_none());
}

/// Its words as drawn text, not the group screen readers hear.
fn words(harness: &Harness<'_, State>) -> Option<egui::Rect> {
    (harness.query_by_role_and_label(Role::Label, "Size in pixels")).map(|node| node.rect())
}

#[test]
fn labelled_its_words_start_the_line_and_its_fields_end_it_as_wide_as_they_need() {
    let (plain, harness) = (row(296.0, false), labelled(296.0));
    assert!(words(&plain).is_none());
    assert!(one_line(&harness));
    let words = words(&harness).expect("its words drawn");
    let (w, h) = (field(&harness, WIDTH), field(&harness, HEIGHT));
    assert!((words.center().y - w.center().y).abs() < 1.0);
    assert!(words.right() < w.left(), "{words:?} {w:?}");
    // Each field as wide as "100000" needs, the row's end where the plain row's is.
    assert_eq!(w.width(), h.width());
    assert!(w.width() < field(&plain, WIDTH).width());
    let end = field(&plain, HEIGHT).right();
    assert!((h.right() - end).abs() < 2.0, "{h:?} {end}");
    // Wider, the fields keep their width and the row's end.
    let wide = labelled(400.0);
    let (wide_w, wide_h) = (field(&wide, WIDTH), field(&wide, HEIGHT));
    assert_eq!(wide_w.width(), w.width());
    assert!((wide_h.right() - field(&row(400.0, false), HEIGHT).right()).abs() < 2.0);
    // Its least width counts its words: wider than the plain row's by them and their gap.
    let (least, plain_least) = (harness.state().least, plain.state().least);
    let gap = least - plain_least - words.width();
    assert!((gap - 6.0).abs() < 1.0, "{least} {plain_least} {words:?}");
}

#[test]
fn a_field_sized_for_a_value_is_as_wide_as_it_needs() {
    // Sized for more digits than its range's ends, it is wider, and the fold follows;
    // sized for five, it keeps the least width a value field has.
    let wider = row_of(296.0, false, true, Some(16_777_216.0));
    let (five, ends) = (row_of(296.0, false, true, Some(99_999.0)), labelled(296.0));
    let (wide, narrow) = (field(&wider, WIDTH).width(), field(&five, WIDTH).width());
    assert!(narrow < wide, "{narrow} {wide}");
    assert!(five.state().least < wider.state().least);
    assert_eq!(narrow, field(&ends, WIDTH).width());
}

#[test]
fn labelled_it_folds_below_its_least_width_and_draws_only_the_fields_names() {
    let least = labelled(296.0).state().least;
    assert!(one_line(&labelled(least.ceil())), "at {least}");
    let folded = labelled(least.ceil() - 1.0);
    assert!(!one_line(&folded), "under {least}");
    assert!(words(&folded).is_none());
    assert!(folded.query_by_label("Width").is_some());
    let group = folded.get_by_role_and_label(Role::Group, "Size in pixels");
    assert!(group.rect().width() > 0.0);
}

#[test]
fn a_disabled_field_takes_no_typing_and_says_why() {
    let mut harness = row(296.0, true);
    let height = harness.get_by_role_and_label(Role::TextInput, HEIGHT);
    assert!(height.accesskit_node().is_disabled());
    assert_eq!(
        height.accesskit_node().description().as_deref(),
        Some("Set by --conf for this run")
    );
    height.focus();
    harness.run();
    harness.event(Event::Text("4".to_owned()));
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state().reported.is_empty());
    assert_eq!(harness.state().values[1], 1365.0);
}

/// A field whose value last typed the caller refused says why in its tooltip, and still
/// takes typing.
#[test]
fn a_refused_field_says_why_and_still_takes_typing() {
    const WHY: &str = "Not a whole number above 0";
    let mut harness = row(296.0, false);
    harness.state_mut().refused = Some(WHY);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, WIDTH)
        .hover();
    harness.run();
    assert!(harness.query_by_label_contains(WHY).is_some());
    harness
        .get_by_role_and_label(Role::TextInput, WIDTH)
        .focus();
    harness.run();
    harness.event(Event::Text("4096".to_owned()));
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(harness.state().reported, [(0, 4096.0)]);
    // Not refused, it says nothing of it.
    let mut plain = row(296.0, false);
    plain.get_by_role_and_label(Role::TextInput, WIDTH).hover();
    plain.run();
    assert!(plain.query_by_label_contains(WHY).is_none());
}

#[test]
fn screen_readers_hear_one_group_of_its_fields_folded_or_not() {
    for width in [296.0, 140.0] {
        let harness = row(width, false);
        let group = harness.get_by_role_and_label(Role::Group, "Size in pixels");
        let inside: Vec<String> = group
            .children_recursive()
            .filter(|node| node.accesskit_node().role() == Role::TextInput)
            .filter_map(|node| node.accesskit_node().label())
            .collect();
        assert_eq!(inside, [WIDTH, HEIGHT], "{width}");
        assert_eq!(harness.query_all_by_role(Role::Group).count(), 1, "{width}");
    }
}

fn focused<T>(harness: &Harness<'_, T>) -> String {
    harness
        .get_by(|node| node.is_focused())
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

#[test]
fn tab_goes_left_to_right_then_top_to_bottom() {
    for width in [296.0, 140.0] {
        let mut harness = row(width, false);
        harness
            .get_by_role_and_label(Role::TextInput, WIDTH)
            .focus();
        harness.run();
        assert_eq!(focused(&harness), WIDTH);
        harness.key_press(Key::Tab);
        harness.run();
        assert_eq!(focused(&harness), HEIGHT, "{width}");
        harness.key_press(Key::Tab);
        harness.run();
        assert_eq!(focused(&harness), "After", "{width}");
    }
}

#[test]
fn a_value_typed_is_reported_once_on_enter() {
    let mut harness = row(296.0, false);
    harness
        .get_by_role_and_label(Role::TextInput, WIDTH)
        .focus();
    harness.run();
    harness.event(Event::Text("4096".to_owned()));
    harness.run();
    assert!(harness.state().reported.is_empty(), "nothing while typing");
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(harness.state().reported, [(0, 4096.0)]);
}

fn photograph(which: Builtin, name: &str, show: fn(&mut Gallery, &mut egui::Ui)) {
    let size = egui::vec2(330.0, 90.0);
    common::photograph_section(which, size, name, show).unwrap();
}

#[test]
fn the_fields_row_in_the_dark_theme() {
    photograph(Builtin::Dark, "fields-row-dark", Gallery::show_fields_row);
}

#[test]
fn the_fields_row_in_the_light_theme() {
    photograph(Builtin::Light, "fields-row-light", Gallery::show_fields_row);
}

#[test]
fn the_fields_row_folded_in_the_dark_theme() {
    let show = Gallery::show_fields_row_folded;
    photograph(Builtin::Dark, "fields-row-folded-dark", show);
}

#[test]
fn the_fields_row_folded_in_the_light_theme() {
    let show = Gallery::show_fields_row_folded;
    photograph(Builtin::Light, "fields-row-folded-light", show);
}

#[test]
fn the_fields_row_with_a_field_given() {
    photograph(
        Builtin::Dark,
        "fields-row-given",
        Gallery::show_fields_row_given,
    );
}

// Lens Correction's line, `[50] mm  f/ [5.6]  [1000] m`: typed controls above 0, their
// units for labels, a value of 0 a warning.

const REFUSED: &str = "A value above 0, please";
const UNKNOWN: &str = "Focal length unknown: type it";
const FOCAL: &str = "Focal length, in mm";
const APERTURE: &str = "Aperture: exact value";
const DISTANCE: &str = "Distance, in m";

/// The lens line's width, its three values, whether the photo records no focal length, and
/// what it reported.
struct Lens {
    width: f32,
    values: [f64; 3],
    unknown: bool,
    least: f32,
    reported: Vec<(usize, f64)>,
}

fn lens(width: f32, values: [f64; 3], unknown: bool) -> Harness<'static, Lens> {
    let state = Lens {
        width,
        values,
        unknown,
        least: 0.0,
        reported: Vec::new(),
    };
    let mut harness = harness()
        .with_size(egui::vec2(640.0, 160.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, state: &mut Lens| {
                let focal = RowField::new("Focal length", state.values[0], 0.0..=10_000.0)
                    .decimals(1)
                    .trimmed()
                    .unit("mm")
                    .above(0.0, REFUSED);
                let focal = match state.unknown {
                    true => focal.warning(UNKNOWN),
                    false => focal,
                };
                let aperture = RowField::new("Aperture", state.values[1], 0.0..=1000.0)
                    .decimals(2)
                    .trimmed()
                    .before("f/")
                    .above(0.0, REFUSED);
                let distance = RowField::new("Distance", state.values[2], 0.0..=1000.0)
                    .decimals(2)
                    .trimmed()
                    .unit("m")
                    .above(0.0, REFUSED);
                let fields = [focal, aperture, distance];
                ui.allocate_ui(egui::vec2(state.width, 100.0), |ui| {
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

fn at_rest(width: f32) -> Harness<'static, Lens> {
    lens(width, [50.0, 5.6, 1000.0], false)
}

fn lens_field(harness: &Harness<'_, Lens>, name: &str) -> egui::Rect {
    harness.get_by_role_and_label(Role::TextInput, name).rect()
}

/// The texts drawn, with the colour each is drawn in.
fn drawn(harness: &Harness<'_, Lens>) -> Vec<(String, egui::Color32)> {
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            for section in &text.galley.job.sections {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                let shown = &text.galley.job.text[range];
                out.push((shown.to_owned(), section.format.color));
            }
        }
    }
    out
}

fn colour_of(harness: &Harness<'_, Lens>, text: &str) -> Option<egui::Color32> {
    drawn(harness)
        .into_iter()
        .find(|(shown, _)| shown == text)
        .map(|(_, colour)| colour)
}

fn type_in(harness: &mut Harness<'_, Lens>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.run();
    harness.event(Event::Text(text.to_owned()));
    harness.run();
}

#[test]
fn the_lens_line_has_the_units_for_labels_and_the_full_names_to_screen_readers() {
    let harness = at_rest(296.0);
    // One line: the number, "mm"; "f/", the number; the number, "m".
    let (focal, aperture, distance) = (
        lens_field(&harness, FOCAL),
        lens_field(&harness, APERTURE),
        lens_field(&harness, DISTANCE),
    );
    assert!(focal.right() < aperture.left() && aperture.right() < distance.left());
    assert!((focal.center().y - distance.center().y).abs() < 0.5);
    let text = |label: &str| harness.query_all_by_label(label).count();
    assert_eq!(text("mm"), 1);
    assert_eq!(text("f/"), 1);
    assert_eq!(text("m"), 1);
    // The units come where they are read: mm after the focal length, f/ before the
    // aperture, m after the distance.
    let at = |label: &str| harness.get_by_label(label).rect();
    assert!(focal.right() <= at("mm").left() && at("mm").right() <= at("f/").left());
    assert!(at("f/").right() <= aperture.left());
    assert!(distance.right() <= at("m").left());
    // The names, the values trimmed to the digits they need.
    for (name, value) in [(FOCAL, "50"), (APERTURE, "5.6"), (DISTANCE, "1000")] {
        let field = harness.get_by_role_and_label(Role::TextInput, name);
        assert_eq!(field.accesskit_node().value().as_deref(), Some(value));
    }
    // Nothing of the three is in its error or warning state.
    let theme = Theme::default();
    for text in ["50", "5.6", "1000"] {
        assert_eq!(colour_of(&harness, text), Some(theme.colors.text), "{text}");
    }
}

#[test]
fn the_lens_line_writes_a_number_with_the_decimals_it_needs() {
    // The focal length shows one decimal at most, the aperture and the distance two.
    for (field, at, value, written) in [
        (FOCAL, 0, 50.0, "50"),
        (FOCAL, 0, 17.5, "17.5"),
        (APERTURE, 1, 8.0, "8"),
        (APERTURE, 1, 1.4, "1.4"),
        (APERTURE, 1, 1.25, "1.25"),
        (DISTANCE, 2, 0.25, "0.25"),
        (DISTANCE, 2, 1000.0, "1000"),
    ] {
        let mut values = [50.0, 5.6, 1000.0];
        values[at] = value;
        let harness = lens(296.0, values, false);
        let node = harness.get_by_role_and_label(Role::TextInput, field);
        assert_eq!(
            node.accesskit_node().value().as_deref(),
            Some(written),
            "{field} {value}"
        );
    }
}

/// Each value typed is reported once, by Enter, by Tab and by a click elsewhere, and Esc
/// puts the value back and reports nothing.
#[test]
fn a_typed_value_is_set_by_enter_tab_or_a_click_elsewhere_and_esc_puts_it_back() {
    let mut enter = at_rest(296.0);
    type_in(&mut enter, FOCAL, "35");
    assert!(enter.state().reported.is_empty(), "nothing while typing");
    enter.key_press(Key::Enter);
    enter.run();
    enter.run();
    assert_eq!(enter.state().reported, [(0, 35.0)]);

    let mut tab = at_rest(296.0);
    type_in(&mut tab, APERTURE, "2.8");
    tab.key_press(Key::Tab);
    tab.run();
    tab.run();
    assert_eq!(tab.state().reported, [(1, 2.8)]);
    assert_eq!(focused(&tab), DISTANCE);

    let mut away = at_rest(296.0);
    type_in(&mut away, DISTANCE, "3");
    away.get_by_label("After").click();
    away.run();
    away.run();
    assert_eq!(away.state().reported, [(2, 3.0)]);

    let mut esc = at_rest(296.0);
    type_in(&mut esc, FOCAL, "35");
    esc.key_press(Key::Escape);
    esc.run();
    esc.run();
    assert!(esc.state().reported.is_empty());
    let field = esc.get_by_role_and_label(Role::TextInput, FOCAL);
    assert_eq!(field.accesskit_node().value().as_deref(), Some("50"));
}

/// A value of 0 or below is refused, not set: the field is drawn in its error state while
/// it is typed, says why in its tooltip and its description, and the value it held is put
/// back when the focus leaves.
#[test]
fn a_value_of_0_or_below_is_refused_with_its_reason_while_it_is_typed() {
    let theme = Theme::default();
    for typed in ["0", "-5", "−5", "0.0"] {
        let mut harness = at_rest(296.0);
        type_in(&mut harness, FOCAL, typed);
        harness.run();
        let drawn_as = colour_of(&harness, typed);
        assert_eq!(drawn_as, Some(theme.colors.error), "{typed}: in error");
        let field = harness.get_by_role_and_label(Role::TextInput, FOCAL);
        assert_eq!(
            field.accesskit_node().description().as_deref(),
            Some(REFUSED),
            "{typed}"
        );
        harness
            .get_by_role_and_label(Role::TextInput, FOCAL)
            .hover();
        harness.run();
        assert!(
            harness.query_by_label_contains(REFUSED).is_some(),
            "{typed}"
        );
        harness.key_press(Key::Enter);
        harness.run();
        harness.run();
        assert!(harness.state().reported.is_empty(), "{typed}: nothing set");
        let field = harness.get_by_role_and_label(Role::TextInput, FOCAL);
        assert_eq!(
            field.accesskit_node().value().as_deref(),
            Some("50"),
            "{typed}: put back"
        );
        assert_eq!(
            colour_of(&harness, "50"),
            Some(theme.colors.text),
            "{typed}"
        );
    }
    // A value above 0 is not refused while it is typed.
    let mut harness = at_rest(296.0);
    type_in(&mut harness, FOCAL, "0.5");
    assert_eq!(colour_of(&harness, "0.5"), Some(theme.colors.text));
    // The tab leaving a refused value sets nothing either.
    let mut tab = at_rest(296.0);
    type_in(&mut tab, APERTURE, "0");
    tab.key_press(Key::Tab);
    tab.run();
    tab.run();
    assert!(tab.state().reported.is_empty());
}

/// A field holding 0 is in its warning state, which says what to do in its tooltip and its
/// description, and is not in its error state until something at or below 0 is typed.
#[test]
fn a_field_holding_0_is_in_its_warning_state_and_still_takes_typing() {
    let theme = Theme::default();
    let mut harness = lens(296.0, [0.0, 5.6, 1000.0], true);
    assert_eq!(colour_of(&harness, "0"), Some(theme.colors.warning));
    assert_eq!(colour_of(&harness, "5.6"), Some(theme.colors.text));
    let field = harness.get_by_role_and_label(Role::TextInput, FOCAL);
    assert_eq!(
        field.accesskit_node().description().as_deref(),
        Some(UNKNOWN)
    );
    harness
        .get_by_role_and_label(Role::TextInput, FOCAL)
        .hover();
    harness.run();
    assert!(harness.query_by_label_contains(UNKNOWN).is_some());
    // Focused with nothing typed it is not refused: the 0 shown is the held value.
    harness
        .get_by_role_and_label(Role::TextInput, FOCAL)
        .focus();
    harness.run();
    assert_eq!(colour_of(&harness, "0"), Some(theme.colors.warning));
    harness.event(Event::Text("35".to_owned()));
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(harness.state().reported, [(0, 35.0)]);
    // Typing 0 over 0 is refused with the reason; the warning and the refusal differ.
    let mut zero = lens(296.0, [0.0, 5.6, 1000.0], true);
    type_in(&mut zero, FOCAL, "0");
    zero.key_press(Key::Enter);
    zero.run();
    zero.run();
    assert!(zero.state().reported.is_empty());
}

/// Below its least width the line folds into three labelled rows with their full names, as
/// every fields row does, the units after the numbers and no "f/" before the aperture.
#[test]
fn the_lens_line_folds_into_three_labelled_rows_below_its_least_width() {
    let least = at_rest(296.0).state().least;
    let line = |harness: &Harness<'_, Lens>| {
        let rects = [FOCAL, APERTURE, DISTANCE].map(|name| lens_field(harness, name));
        (rects[0].center().y - rects[2].center().y).abs() < 0.5
    };
    assert!(line(&at_rest(least.ceil())), "at {least}");
    let folded = at_rest(least.ceil() - 1.0);
    assert!(!line(&folded), "under {least}");
    for (label, name) in [
        ("Focal length", FOCAL),
        ("Aperture", APERTURE),
        ("Distance", DISTANCE),
    ] {
        let words = folded.get_by_label(label).rect();
        let field = lens_field(&folded, name);
        assert!((words.center().y - field.center().y).abs() < 1.0, "{name}");
        assert!(words.right() < field.left(), "{name}");
    }
    assert!(folded.query_by_label("f/").is_none());
    assert!(folded.query_by_label("mm").is_some());
    assert!(folded.query_by_label("m").is_some());
    // Typing in a folded row is reported all the same.
    let mut folded = at_rest(least.ceil() - 1.0);
    type_in(&mut folded, DISTANCE, "5");
    folded.key_press(Key::Enter);
    folded.run();
    folded.run();
    assert_eq!(folded.state().reported, [(2, 5.0)]);
}

#[test]
fn the_lens_line_in_the_dark_theme() {
    photograph(Builtin::Dark, "lens-row-dark", Gallery::show_lens_row);
}

#[test]
fn the_lens_line_in_the_light_theme() {
    photograph(Builtin::Light, "lens-row-light", Gallery::show_lens_row);
}

#[test]
fn the_lens_line_with_a_value_unknown() {
    photograph(
        Builtin::Dark,
        "lens-row-unknown",
        Gallery::show_lens_row_unknown,
    );
}

#[test]
fn the_lens_line_folded_in_the_dark_theme() {
    let size = egui::vec2(330.0, 130.0);
    let show = Gallery::show_lens_row_folded;
    common::photograph_section(Builtin::Dark, size, "lens-row-folded-dark", show).unwrap();
}
