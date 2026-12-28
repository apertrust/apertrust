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

//! The lens list row and its searchable list (`docs/gui.md`, Lens list rows), driven by the
//! pointer and the keys and read through AccessKit and the shapes drawn: the row's value and
//! its hollow marker, the list opening with a notice until the lists arrive, the matches
//! under their heading over the makers, typing replacing them with one flat list, a choice
//! reported by the name to store, and a maker's list taller than the window scrolling.

use apertrust_ui::components::{Candidate, LensList, LensListAction, Lists, Mark};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme, install};
use egui::accesskit::Role;
use egui::{Event, Key, Shape, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const ROW: &str = "Lens model";

/// The row, applied as the app would, and everything it reported.
struct State {
    value: String,
    unmatched: bool,
    /// What the session answers with, given to the row once it has asked.
    answer: Lists,
    /// Whether the session answers; when not, the notice stays.
    answering: bool,
    lists: Option<Lists>,
    reported: Vec<LensListAction>,
    enabled: bool,
}

fn candidate(maker: &str, label: &str) -> Candidate {
    Candidate {
        value: label.to_owned(),
        maker: maker.to_owned(),
        label: label.to_owned(),
    }
}

/// Lenses of two makers, the photo's among them, and one maker listed first that
/// alphabetical order puts later.
fn lenses() -> Lists {
    Lists {
        matches: vec![candidate("Fujifilm", "XF16-55mmF2.8 R LM WR")],
        all: vec![
            candidate("Laowa", "10-18mm f/4.5-5.6"),
            candidate("Fujifilm", "XF16mmF1.4 R WR"),
            candidate("Fujifilm", "XF16-55mmF2.8 R LM WR"),
            candidate("Fujifilm", "XF18mmF2 R"),
            candidate("Canon", "EF 50mm f/1.8"),
        ],
    }
}

fn row(value: &str) -> Harness<'static, State> {
    row_in(Theme::default(), value)
}

fn row_in(theme: Theme, value: &str) -> Harness<'static, State> {
    let mut harness = harness()
        .with_size(vec2(420.0, 320.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| install(ctx, theme.clone()))
        .build_ui_state(
            |ui, state: &mut State| {
                let mut row = LensList::new("Lens model", ROW, &state.value)
                    .promise("The lens, as the Lensfun database lists it.")
                    .mark(Mark::None)
                    .enabled(state.enabled)
                    .lists(state.lists.as_ref());
                if state.unmatched {
                    row = row.unmatched("No matching lens in the Lensfun database.");
                }
                if let Some(action) = row.show(ui) {
                    // The app asks the session as the list opens and gives the answer
                    // to the frames after.
                    if action == LensListAction::Open && state.answering {
                        state.lists = Some(state.answer.clone());
                    }
                    state.reported.push(action);
                }
            },
            State {
                value: value.to_owned(),
                unmatched: false,
                answer: lenses(),
                answering: true,
                lists: None,
                reported: Vec::new(),
                enabled: true,
            },
        );
    harness.run();
    harness
}

fn is_open(harness: &Harness<'_, State>) -> bool {
    harness.query_by_role(Role::Menu).is_some()
}

/// Opens the list by a click on the row, and lets the answer arrive.
fn open(harness: &mut Harness<'_, State>) {
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    assert!(is_open(harness), "the list opens");
}

fn key(harness: &mut Harness<'_, State>, key: Key) {
    harness.key_press(key);
    harness.run();
}

fn type_text(harness: &mut Harness<'_, State>, text: &str) {
    harness.event(Event::Text(text.to_owned()));
    harness.run();
}

/// The names of the list's lines, in the order they are drawn: items and submenus.
fn lines(harness: &Harness<'_, State>) -> Vec<String> {
    let mut found: Vec<_> = harness
        .query_all_by_role(Role::MenuItem)
        .chain(harness.query_all_by_role(Role::MenuItemCheckBox))
        .filter_map(|node| {
            let label = node.accesskit_node().label()?;
            Some((node.rect().min.y, label))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

/// The words of the list's other text: its heading, its filter line and its notice.
fn texts(harness: &Harness<'_, State>) -> Vec<String> {
    harness
        .query_all_by_role(Role::Label)
        .filter_map(|node| node.accesskit_node().value())
        .collect()
}

/// How many hollow markers the row has drawn: circles stroked and not filled.
fn hollow_markers(harness: &Harness<'_, State>) -> usize {
    harness
        .output()
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(&clipped.shape, Shape::Circle(circle)
                if circle.fill == egui::Color32::TRANSPARENT && circle.stroke.width > 0.0)
        })
        .count()
}

#[test]
fn the_row_shows_the_name_it_holds_and_not_detected_where_it_holds_none() {
    for (held, shown) in [
        ("XF16-55mmF2.8 R LM WR", "XF16-55mmF2.8 R LM WR"),
        ("", "Not detected"),
    ] {
        let harness = row(held);
        let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
        assert_eq!(combo.accesskit_node().value().as_deref(), Some(shown));
    }
}

#[test]
fn a_name_the_database_does_not_hold_draws_its_marker_hollow_at_rest() {
    let mut harness = row("XF16-55mmF2.8 R LM WR");
    assert_eq!(hollow_markers(&harness), 0, "found");
    harness.state_mut().unmatched = true;
    harness.run();
    assert_eq!(hollow_markers(&harness), 1, "not found");
    let row = harness.get_by_role_and_label(Role::ComboBox, ROW);
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("No matching lens in the Lensfun database.")
    );
}

#[test]
fn the_list_opens_with_a_notice_and_asks_for_the_lists() {
    let mut harness = row("XF16-55mmF2.8 R LM WR");
    harness.state_mut().answering = false;
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    assert!(is_open(&harness));
    assert_eq!(harness.state().reported, [LensListAction::Open]);
    // No answer has come, so the notice stays.
    assert!(
        texts(&harness).contains(&"Reading lens profiles…".to_owned()),
        "{:?}",
        texts(&harness)
    );
}

#[test]
fn the_lists_that_arrive_replace_the_notice_with_the_matches_over_the_makers() {
    let mut harness = row("XF16-55mmF2.8 R LM WR");
    open(&mut harness);
    harness.run();
    let texts = texts(&harness);
    assert!(
        texts.contains(&"Matches for this photo".to_owned()),
        "{texts:?}"
    );
    assert!(texts.contains(&"Type to filter".to_owned()), "{texts:?}");
    assert!(
        !texts.contains(&"Reading lens profiles…".to_owned()),
        "{texts:?}"
    );
    // The matches first, then a separator, then the makers in alphabetical order.
    assert_eq!(
        lines(&harness),
        [
            "Fujifilm, XF16-55mmF2.8 R LM WR",
            "Canon",
            "Fujifilm",
            "Laowa"
        ]
    );
    assert!(harness.query_by_role(Role::Splitter).is_some());
    // The photo's own lens is the one checked.
    let chosen = harness.get_by_label("Fujifilm, XF16-55mmF2.8 R LM WR");
    assert_eq!(
        chosen.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}

#[test]
fn a_click_on_a_match_reports_its_name() {
    let mut harness = row("");
    open(&mut harness);
    harness
        .get_by_label("Fujifilm, XF16-55mmF2.8 R LM WR")
        .click();
    harness.run();
    assert_eq!(
        harness.state().reported,
        [
            LensListAction::Open,
            LensListAction::Pick("XF16-55mmF2.8 R LM WR".to_owned())
        ]
    );
    assert!(!is_open(&harness));
}

#[test]
fn a_maker_opens_its_models_to_the_side_and_a_click_on_one_reports_its_name() {
    let mut harness = row("");
    open(&mut harness);
    harness.get_by_label("Canon").click();
    harness.run();
    harness.run();
    harness.get_by_label("EF 50mm f/1.8").click();
    harness.run();
    assert_eq!(
        harness.state().reported.last(),
        Some(&LensListAction::Pick("EF 50mm f/1.8".to_owned()))
    );
    assert!(!is_open(&harness));
}

#[test]
fn space_enter_or_down_opens_a_focused_row() {
    for opening in [Key::Space, Key::Enter, Key::ArrowDown] {
        let mut harness = row("");
        harness.get_by_role_and_label(Role::ComboBox, ROW).focus();
        harness.run();
        key(&mut harness, opening);
        assert!(is_open(&harness), "{opening:?}");
        assert_eq!(
            harness.state().reported,
            [LensListAction::Open],
            "{opening:?}"
        );
        key(&mut harness, Key::Escape);
        assert!(!is_open(&harness), "{opening:?}");
        assert!(
            harness
                .get_by_role_and_label(Role::ComboBox, ROW)
                .is_focused(),
            "the focus is back on the row after {opening:?}"
        );
    }
}

#[test]
fn the_arrows_move_through_the_matches_and_makers_and_enter_opens_a_maker_then_chooses() {
    let mut harness = row("");
    harness.get_by_role_and_label(Role::ComboBox, ROW).focus();
    harness.run();
    key(&mut harness, Key::Enter);
    harness.run();
    // The list starts on the match for the photo: Enter chooses it.
    // Down to Canon, Enter opens its models, Enter chooses the first.
    key(&mut harness, Key::ArrowDown);
    key(&mut harness, Key::Enter);
    key(&mut harness, Key::Enter);
    assert_eq!(
        harness.state().reported.last(),
        Some(&LensListAction::Pick("EF 50mm f/1.8".to_owned()))
    );
    assert!(!is_open(&harness));
}

#[test]
fn typing_replaces_the_makers_with_one_flat_list_of_what_it_matches() {
    let mut harness = row("");
    open(&mut harness);
    type_text(&mut harness, "16");
    // Every lens whose maker and model hold "16", across makers, the match once.
    assert_eq!(
        lines(&harness),
        [
            "Fujifilm, XF16-55mmF2.8 R LM WR",
            "Fujifilm, XF16mmF1.4 R WR"
        ]
    );
    assert!(texts(&harness).contains(&"16".to_owned()));
    // Each character narrows it, the words found by their maker's too.
    type_text(&mut harness, "-");
    assert_eq!(lines(&harness), ["Fujifilm, XF16-55mmF2.8 R LM WR"]);
    assert!(texts(&harness).contains(&"16-".to_owned()));
}

#[test]
fn typed_text_that_matches_nothing_says_so_and_chooses_nothing() {
    let mut harness = row("");
    open(&mut harness);
    type_text(&mut harness, "zzz");
    assert!(lines(&harness).is_empty());
    assert!(texts(&harness).contains(&"Nothing matches".to_owned()));
    key(&mut harness, Key::Enter);
    assert!(is_open(&harness), "Enter chooses nothing");
    assert_eq!(harness.state().reported, [LensListAction::Open]);
}

#[test]
fn backspace_to_nothing_brings_the_makers_back() {
    let mut harness = row("");
    open(&mut harness);
    type_text(&mut harness, "la");
    assert_eq!(lines(&harness), ["Laowa, 10-18mm f/4.5-5.6"]);
    key(&mut harness, Key::Backspace);
    key(&mut harness, Key::Backspace);
    assert_eq!(
        lines(&harness),
        [
            "Fujifilm, XF16-55mmF2.8 R LM WR",
            "Canon",
            "Fujifilm",
            "Laowa"
        ]
    );
}

#[test]
fn enter_chooses_the_first_match_and_the_arrows_move_to_another() {
    let mut harness = row("");
    open(&mut harness);
    type_text(&mut harness, "xf16");
    key(&mut harness, Key::Enter);
    assert_eq!(
        harness.state().reported.last(),
        Some(&LensListAction::Pick("XF16-55mmF2.8 R LM WR".to_owned()))
    );

    let mut harness = row("");
    open(&mut harness);
    type_text(&mut harness, "xf16");
    key(&mut harness, Key::ArrowDown);
    key(&mut harness, Key::Enter);
    assert_eq!(
        harness.state().reported.last(),
        Some(&LensListAction::Pick("XF16mmF1.4 R WR".to_owned()))
    );
}

#[test]
fn escape_closes_the_list_with_nothing_chosen() {
    let mut harness = row("");
    open(&mut harness);
    type_text(&mut harness, "xf");
    key(&mut harness, Key::Escape);
    assert!(!is_open(&harness));
    assert_eq!(harness.state().reported, [LensListAction::Open]);
}

#[test]
fn a_maker_with_more_models_than_the_window_holds_scrolls_to_the_one_the_keys_reach() {
    let mut harness = row("");
    let many = |n: usize| {
        (0..n)
            .map(|i| candidate("Canon", &format!("EF lens {i:03}")))
            .collect()
    };
    harness.state_mut().answer = Lists {
        matches: Vec::new(),
        all: many(120),
    };
    harness.get_by_role_and_label(Role::ComboBox, ROW).focus();
    harness.run();
    key(&mut harness, Key::Enter);
    harness.run();
    // Into Canon's models, then up from the first to the last, wrapping.
    key(&mut harness, Key::Enter);
    key(&mut harness, Key::ArrowUp);
    harness.run();
    let last = harness.get_by_label("EF lens 119");
    let window = vec2(420.0, 320.0);
    let rect = last.rect();
    assert!(
        rect.min.y >= 0.0 && rect.max.y <= window.y,
        "the last model is scrolled into the window: {rect:?}"
    );
    key(&mut harness, Key::Enter);
    assert_eq!(
        harness.state().reported.last(),
        Some(&LensListAction::Pick("EF lens 119".to_owned()))
    );
}

#[test]
fn a_disabled_row_opens_nothing() {
    let mut harness = row("");
    harness.state_mut().enabled = false;
    harness.run();
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    assert!(!is_open(&harness));
    assert!(harness.state().reported.is_empty());
}

#[test]
fn the_open_list_is_photographed_as_the_other_lists_are() {
    let mut harness = row_in(Theme::builtin(Builtin::Dark), "XF16-55mmF2.8 R LM WR");
    open(&mut harness);
    harness.run();
    harness.snapshot("lens-list-open");
    type_text(&mut harness, "16");
    harness.snapshot("lens-list-filtered");
}
