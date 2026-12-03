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

//! A list under a finger in Touch mode (decision 94; `docs/gui.md`, Touch mode's gestures):
//! a finger sliding across the options highlights each as the pointer highlights it,
//! lifting on one chooses it, and lifting outside the list chooses nothing, the value kept;
//! a long press, or a lift on a disabled line, chooses nothing. Driven by a touch screen's events, a touch with the pointer's press and
//! moves egui-winit makes of it, on a choice row's list and on a menu, both the popup
//! service's drawn lists. Standard's pointer is the dropdown's and the menu's tests'.

use apertrust_ui::components::{Choice, ChoiceAction};
use apertrust_ui::popup::{self, Answer, Entry, Item, Request};
use apertrust_ui::testing::{harness, long_press, tap, touch};
use apertrust_ui::{Mode, Theme};
use egui::accesskit::Role;
use egui::{Pos2, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const OPTIONS: [&str; 4] = ["Daylight", "Black body", "Custom", "Camera"];
const ROW: &str = "Adaptation illuminant";

/// The row, applied as the app would, and everything it reported.
struct State {
    selected: usize,
    reported: Vec<ChoiceAction>,
}

/// The row at Daylight, in `mode`.
fn row(mode: Mode) -> Harness<'static, State> {
    let mut harness = harness()
        .with_size(vec2(400.0, 400.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, mode);
        })
        .build_ui_state(
            |ui, state: &mut State| {
                let action = Choice::new("Illuminant", &OPTIONS, state.selected)
                    .name(ROW)
                    .show(ui);
                if let Some(action) = action {
                    if let ChoiceAction::Set(i) = action {
                        state.selected = i;
                    }
                    state.reported.push(action);
                }
            },
            State {
                selected: 0,
                reported: Vec::new(),
            },
        );
    harness.run();
    harness
}

/// Opens the list by a tap on the row.
fn open(harness: &mut Harness<'_, State>) {
    let row = harness.get_by_role_and_label(Role::ComboBox, ROW).rect();
    tap(harness, row.center());
    assert!(is_open(harness), "the list opens");
}

fn is_open<S>(harness: &Harness<'_, S>) -> bool {
    harness.query_by_role(Role::Menu).is_some()
}

/// The middle of the list's line for `option`.
fn line<S>(harness: &Harness<'_, S>, option: &str) -> Pos2 {
    harness.get_by_label(option).rect().center()
}

/// The line highlighted, which has the focus, by its words.
fn highlighted<S>(harness: &Harness<'_, S>) -> String {
    harness
        .get_by(|node| node.is_focused())
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

/// A finger down on the list's first line, slid over the next two in a few moves each.
fn slide_over_three(harness: &mut Harness<'_, State>) -> Vec<String> {
    let lines = [OPTIONS[1], OPTIONS[2], OPTIONS[3]].map(|option| line(harness, option));
    touch(harness, TouchPhase::Start, lines[0]);
    let mut seen = vec![highlighted(harness)];
    for pair in lines.windows(2) {
        for i in 1..=4 {
            touch(
                harness,
                TouchPhase::Move,
                pair[0] + (pair[1] - pair[0]) * (i as f32 / 4.0),
            );
        }
        seen.push(highlighted(harness));
    }
    seen
}

#[test]
fn sliding_over_three_options_highlights_each_in_turn() {
    let mut harness = row(Mode::Touch);
    open(&mut harness);
    assert_eq!(
        highlighted(&harness),
        OPTIONS[0],
        "on the chosen as it opens"
    );
    let seen = slide_over_three(&mut harness);
    assert_eq!(seen, [OPTIONS[1], OPTIONS[2], OPTIONS[3]]);
    // A slide chooses nothing until it lifts: the list stays open on the row's value.
    assert!(is_open(&harness));
    assert!(harness.state().reported.is_empty());
    assert_eq!(harness.state().selected, 0);
}

#[test]
fn lifting_on_the_third_chooses_it() {
    let mut harness = row(Mode::Touch);
    open(&mut harness);
    slide_over_three(&mut harness);
    let third = line(&harness, OPTIONS[3]);
    touch(&mut harness, TouchPhase::End, third);
    harness.run();
    assert_eq!(harness.state().reported, [ChoiceAction::Set(3)]);
    assert_eq!(harness.state().selected, 3);
    assert!(!is_open(&harness));
}

#[test]
fn lifting_outside_the_list_chooses_nothing_and_keeps_the_value() {
    let mut harness = row(Mode::Touch);
    open(&mut harness);
    slide_over_three(&mut harness);
    let third = line(&harness, OPTIONS[3]);
    // Off the list's last line, under the list.
    let outside = third + vec2(0.0, 80.0);
    touch(&mut harness, TouchPhase::Move, outside);
    touch(&mut harness, TouchPhase::End, outside);
    harness.run();
    assert!(!is_open(&harness), "the list closes");
    assert!(harness.state().reported.is_empty());
    assert_eq!(harness.state().selected, 0);
    // Opened again, it is on the value it had.
    open(&mut harness);
    assert_eq!(highlighted(&harness), OPTIONS[0]);
}

/// A cancelled slide, as Android's back swipe makes, the pointer gone with no release,
/// chooses nothing and leaves the list open.
#[test]
fn a_cancelled_slide_chooses_nothing_and_leaves_the_list_open() {
    let mut harness = row(Mode::Touch);
    open(&mut harness);
    slide_over_three(&mut harness);
    let third = line(&harness, OPTIONS[3]);
    touch(&mut harness, TouchPhase::Cancel, third);
    harness.run();
    assert!(is_open(&harness));
    assert!(harness.state().reported.is_empty());
    assert_eq!(harness.state().selected, 0);
}

/// A tap is a press lifted where it went down: it chooses the option tapped.
#[test]
fn a_tap_on_an_option_chooses_it() {
    let mut harness = row(Mode::Touch);
    open(&mut harness);
    let custom = line(&harness, OPTIONS[2]);
    tap(&mut harness, custom);
    assert_eq!(harness.state().reported, [ChoiceAction::Set(2)]);
    assert!(!is_open(&harness));
}

/// Standard keeps egui's click: a press let go on another line than it went down on
/// chooses nothing, and the list stays open.
#[test]
fn in_standard_a_press_let_go_on_another_line_chooses_nothing() {
    let mut harness = row(Mode::Standard);
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    assert!(is_open(&harness));
    let (from, to) = (line(&harness, OPTIONS[1]), line(&harness, OPTIONS[3]));
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
    assert!(harness.state().reported.is_empty());
    assert!(is_open(&harness));
}

/// A menu of three items, opened at once in Touch mode, and its answers.
fn menu() -> Harness<'static, Vec<Answer>> {
    menu_of(|item| item)
}

/// [`menu`], each item made by `make` from its plain one.
fn menu_of(make: fn(Item) -> Item) -> Harness<'static, Vec<Answer>> {
    let mut harness = harness()
        .with_size(vec2(400.0, 400.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            move |ui, answers: &mut Vec<Answer>| {
                let ctx = ui.ctx().clone();
                let id = egui::Id::unique("menu");
                if answers.is_empty() && !popup::is_open(&ctx, id) {
                    let anchor = egui::Rect::from_min_size(pos2(10.0, 10.0), vec2(120.0, 24.0));
                    let items = ["Alpha", "Beta", "Gamma"]
                        .map(|words| Entry::from(make(Item::new(words.to_lowercase(), words))))
                        .to_vec();
                    popup::open(&ctx, id, Request::pull_down(anchor, "Menu", items));
                }
                popup::show(&ctx);
                answers.extend(popup::answer(&ctx, id));
            },
            Vec::new(),
        );
    harness.run();
    harness
}

/// A menu's items take the same slide: lifted on the third item after sliding from the
/// first, the menu answers with it.
#[test]
fn a_menu_s_item_lifted_on_after_a_slide_is_chosen() {
    let mut harness = menu();
    let (alpha, gamma) = (line(&harness, "Alpha"), line(&harness, "Gamma"));
    touch(&mut harness, TouchPhase::Start, alpha);
    assert_eq!(highlighted(&harness), "Alpha");
    for i in 1..=4 {
        touch(
            &mut harness,
            TouchPhase::Move,
            alpha + (gamma - alpha) * (i as f32 / 4.0),
        );
    }
    assert_eq!(highlighted(&harness), "Gamma");
    touch(&mut harness, TouchPhase::End, gamma);
    harness.run();
    assert_eq!(*harness.state(), [Answer::Chosen("gamma".to_owned())]);
}

/// A slide that rests on an item before lifting, having moved, is no long press: the lift
/// chooses the item.
#[test]
fn a_slide_resting_on_an_item_before_lifting_chooses_it() {
    let mut harness = menu();
    let (alpha, gamma) = (line(&harness, "Alpha"), line(&harness, "Gamma"));
    touch(&mut harness, TouchPhase::Start, alpha);
    touch(&mut harness, TouchPhase::Move, gamma);
    let duration = harness.ctx.options(|o| o.input_options.max_click_duration);
    let rest = (duration * 60.0).ceil() as usize + 2;
    for _ in 0..rest {
        harness.step();
    }
    touch(&mut harness, TouchPhase::End, gamma);
    harness.run();
    assert_eq!(*harness.state(), [Answer::Chosen("gamma".to_owned())]);
}

/// A long press on an item is the secondary press (decision 94), showing its tooltip:
/// lifted, it chooses nothing, and the menu stays open.
#[test]
fn a_long_press_on_an_item_chooses_nothing_as_it_lifts() {
    let mut harness = menu_of(|item| item.tip("What it does"));
    let beta = line(&harness, "Beta");
    long_press(&mut harness, beta);
    touch(&mut harness, TouchPhase::End, beta);
    harness.run();
    assert!(harness.state().is_empty());
    assert!(is_open(&harness));
}

/// A lift on a disabled item chooses nothing, and the menu stays open.
#[test]
fn a_lift_on_a_disabled_item_chooses_nothing() {
    let mut harness = menu_of(|item| {
        let enabled = item.id != "beta";
        item.enabled(enabled)
    });
    let beta = line(&harness, "Beta");
    tap(&mut harness, beta);
    assert!(harness.state().is_empty());
    assert!(is_open(&harness));
}
