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

//! The icon choice and its grid popup (`docs/gui.md`, Popups): a box showing the icon, a
//! grid of every icon opened under it, chosen by the pointer or the keys, read through
//! AccessKit.

use apertrust_ui::Icon;
use apertrust_ui::components::settings::IconChoice;
use apertrust_ui::install;
use apertrust_ui::testing::harness;
use egui::accesskit::Role;
use egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const ICONS: [(Icon, &str); 10] = [
    (Icon::Photos, "Photos"),
    (Icon::Sliders, "Sliders"),
    (Icon::Detail, "Detail"),
    (Icon::Compass, "Geometry"),
    (Icon::Sparkles, "Effects"),
    (Icon::Raw, "Raw"),
    (Icon::History, "History"),
    (Icon::Palette, "Palette"),
    (Icon::Contrast, "Contrast"),
    (Icon::Heart, "Heart"),
];
const ROW: &str = "Icon";

struct State {
    selected: usize,
    chosen: Vec<usize>,
}

fn row() -> Harness<'static, State> {
    let mut harness = harness()
        .with_size(vec2(400.0, 300.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| install(ctx, apertrust_ui::Theme::default()))
        .build_ui_state(
            |ui, state: &mut State| {
                let shown = ICONS[state.selected].0;
                let choice = IconChoice::new(ROW, &ICONS, 4, shown, Some(state.selected));
                if let Some(chosen) = choice.show(ui) {
                    state.selected = chosen;
                    state.chosen.push(chosen);
                }
            },
            State {
                selected: 0,
                chosen: Vec::new(),
            },
        );
    harness.run();
    harness
}

fn open(harness: &mut Harness<'_, State>) {
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    assert!(
        harness.query_by_role(Role::Menu).is_some(),
        "the grid opens"
    );
}

/// Whether the box has the keyboard focus.
fn box_focused(harness: &Harness<'_, State>) -> bool {
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    combo.accesskit_node().is_focused()
}

fn cells(harness: &Harness<'_, State>) -> Vec<String> {
    let cells = harness.get_all_by_role(Role::MenuItemRadio);
    cells
        .filter_map(|cell| cell.accesskit_node().label())
        .collect()
}

/// The grid has a cell for every icon, named by its words, the chosen one selected; the box
/// reads as a combo box whose value is the icon's words.
#[test]
fn the_grid_lists_every_icon_by_name_with_the_chosen_one_selected() {
    let mut harness = row();
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    assert_eq!(
        combo.accesskit_node().value().as_deref(),
        Some("Photos"),
        "the box says the icon it shows"
    );
    open(&mut harness);
    let words: Vec<&str> = ICONS.iter().map(|(_, words)| *words).collect();
    assert_eq!(cells(&harness), words);
    let chosen = harness.get_by_role_and_label(Role::MenuItemRadio, "Photos");
    assert_eq!(
        chosen.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    let other = harness.get_by_role_and_label(Role::MenuItemRadio, "Heart");
    assert_eq!(
        other.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
}

/// A click on a cell chooses its icon and closes the grid.
#[test]
fn a_click_on_a_cell_chooses_it_and_closes_the_grid() {
    let mut harness = row();
    open(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "Palette")
        .click();
    harness.run();
    assert_eq!(harness.state().chosen, [7]);
    assert!(harness.query_by_role(Role::Menu).is_none(), "closed");
    assert!(box_focused(&harness), "the focus is back on the box");
}

/// The arrows move among the cells, a row a time with ↑ and ↓, and Enter chooses where
/// they stopped.
#[test]
fn the_arrows_move_among_the_cells_and_enter_chooses() {
    let mut harness = row();
    open(&mut harness);
    // Four to a row: 0 → 1 → 5 (down) → 4 (left).
    for key in [Key::ArrowRight, Key::ArrowDown, Key::ArrowLeft] {
        harness.key_press(key);
        harness.run();
    }
    assert!(harness.state().chosen.is_empty(), "nothing before Enter");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().chosen, [4]);
    assert!(harness.query_by_role(Role::Menu).is_none(), "closed");
    assert!(box_focused(&harness), "the focus is back on the box");
}

/// Escape closes the grid and leaves the icon as it was.
#[test]
fn escape_closes_the_grid_with_nothing_chosen() {
    let mut harness = row();
    open(&mut harness);
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_role(Role::Menu).is_none(), "closed");
    assert!(harness.state().chosen.is_empty());
    assert_eq!(harness.state().selected, 0);
    assert!(box_focused(&harness), "the focus is back on the box");
}

/// A click on the box while the grid is open closes it.
#[test]
fn a_click_on_the_box_closes_the_grid_again() {
    let mut harness = row();
    open(&mut harness);
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    assert!(harness.query_by_role(Role::Menu).is_none(), "closed");
    assert!(harness.state().chosen.is_empty());
}
