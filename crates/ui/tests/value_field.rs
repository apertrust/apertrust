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

//! A value field's focus and typing: focus arriving by the keyboard selects the number, so
//! what is typed replaces it, in the frame the focus arrives in or later; a click places
//! the caret and a double-click selects the number.

use apertrust_ui::Theme;
use apertrust_ui::components::ValueField;
use apertrust_ui::testing::harness;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// The two fields' values and what they reported, applied as a caller would.
struct State {
    values: [f64; 2],
    reported: Vec<(usize, f64)>,
}

const NAMES: [&str; 2] = ["Width", "Height"];
const FIRST: &str = "Width: exact value";
const SECOND: &str = "Height: exact value";

/// Two fields side by side taking a number only, 1365 and 2048, as Export's size line.
fn fields() -> Harness<'static, State> {
    let state = State {
        values: [1365.0, 2048.0],
        reported: Vec::new(),
    };
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 60.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, state: &mut State| {
                ui.horizontal(|ui| {
                    for (at, name) in NAMES.iter().enumerate() {
                        let field = ValueField::new(
                            egui::Id::unique(("field", at)),
                            name,
                            state.values[at],
                            0.0..=100_000.0,
                        )
                        .number_only();
                        let (_, committed) = ui
                            .allocate_ui(egui::vec2(100.0, 20.0), |ui| field.show(ui))
                            .inner;
                        if let Some(value) = committed {
                            state.values[at] = value;
                            state.reported.push((at, value));
                        }
                    }
                });
            },
            state,
        );
    harness.run();
    harness
}

/// The first field focused, its number selected as focus arriving selects it.
fn first_focused() -> Harness<'static, State> {
    let mut harness = fields();
    harness
        .get_by_role_and_label(Role::TextInput, FIRST)
        .focus();
    harness.run();
    harness
}

/// Tab, then "2160" and Enter, a frame apart each: the number replaces the second field's,
/// never added to it.
#[test]
fn a_number_typed_after_tab_replaces_the_field_s_own() {
    let mut harness = first_focused();
    harness.key_press(Key::Tab);
    harness.run();
    harness.event(Event::Text("2160".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().reported, [(1, 2160.0)]);
}

fn press(harness: &Harness<'_, State>, pos: egui::Pos2, pressed: bool) {
    harness.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

/// Clicks, or double-clicks, the second field between its "20" and its "48".
fn click_in_the_middle(harness: &mut Harness<'_, State>, clicks: usize) {
    let rect = harness
        .get_by_role_and_label(Role::TextInput, SECOND)
        .rect();
    // The number is right-aligned 5 points from the field's end; its four digits are as
    // wide as each other.
    let digits = harness.ctx.fonts_mut(|f| {
        f.layout_no_wrap(
            "2048".to_owned(),
            egui::FontId::proportional(Theme::default().text.small),
            egui::Color32::WHITE,
        )
        .size()
        .x
    });
    let pos = egui::pos2(rect.right() - 5.0 - digits / 2.0, rect.center().y);
    harness.hover_at(pos);
    for _ in 0..clicks {
        press(harness, pos, true);
        press(harness, pos, false);
    }
    harness.run();
}

#[test]
fn a_click_places_the_caret_where_it_lands() {
    let mut harness = fields();
    click_in_the_middle(&mut harness, 1);
    harness.event(Event::Text("7".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().reported, [(1, 20748.0)]);
}

#[test]
fn a_double_click_selects_the_whole_number() {
    let mut harness = fields();
    click_in_the_middle(&mut harness, 2);
    harness.event(Event::Text("7".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().reported, [(1, 7.0)]);
}

fn key(key: Key) -> Event {
    key_with(key, Modifiers::NONE)
}

fn key_with(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Tab, "2160" and Enter in one frame, as a fast typist's keys reach a busy app: the
/// number replaces the second field's, never added to it.
#[test]
fn a_number_typed_in_the_frame_tab_focuses_a_field_replaces_its_own() {
    let mut harness = first_focused();
    // `Harness::event` would give each event a frame of its own.
    harness.input_mut().events.extend([
        key(Key::Tab),
        Event::Text("2160".to_owned()),
        key(Key::Enter),
    ]);
    harness.run();
    assert_eq!(harness.state().reported, [(1, 2160.0)]);
}

/// Shift+Tab, "720" and Enter in one frame from the second field: the number replaces the
/// first field's.
#[test]
fn a_number_typed_in_the_frame_shift_tab_focuses_a_field_replaces_its_own() {
    let mut harness = fields();
    harness
        .get_by_role_and_label(Role::TextInput, SECOND)
        .focus();
    harness.run();
    harness.input_mut().events.extend([
        key_with(Key::Tab, Modifiers::SHIFT),
        Event::Text("720".to_owned()),
        key(Key::Enter),
    ]);
    harness.run();
    assert_eq!(harness.state().reported, [(0, 720.0)]);
}
