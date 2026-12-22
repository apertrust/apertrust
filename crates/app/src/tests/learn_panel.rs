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

//! Learn (decision 97): the Toolbar's button opens its panel of the Apertrust Guide's main
//! places, a second press or Esc closes it, and a link chosen opens its page as Help does.

use apertrust_ui::Mode;

use super::*;
use crate::testing::help::{agreed, page, start_page};

/// Learn's button on the Toolbar, by its name.
const LEARN: &str = "Learn: the Apertrust Guide";

/// Whether Learn's panel is drawn.
fn panel_open(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::Dialog, LEARN)
        .is_some()
}

/// The app with Help agreed to, Learn's panel opened by a click on its button.
fn opened() -> Harness<'static, Bench> {
    let mut harness = helped(agreed());
    harness.run();
    assert!(!panel_open(&harness));
    harness.get_by_role_and_label(Role::Button, LEARN).click();
    harness.run();
    harness
}

#[test]
fn learn_opens_its_panel_and_a_second_press_closes_it() {
    let mut harness = opened();
    assert!(panel_open(&harness));
    harness.get_by_role_and_label(Role::Button, LEARN).click();
    harness.run();
    assert!(!panel_open(&harness));
    assert!(harness.state().stand.urls().is_empty());
}

#[test]
fn escape_closes_learn_s_panel() {
    let mut harness = opened();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!panel_open(&harness));
    assert!(harness.state().stand.urls().is_empty());
}

/// A link opens its topic's page, the footer's Apertrust Guide the start page, and the
/// panel closes.
#[test]
fn a_link_chosen_opens_its_page() {
    for (link, url) in [
        ("Tools panel", page("tools-panel")),
        ("Your first edit", page("getting-started/first-edit")),
        ("Apertrust Guide", start_page("https://guide.apertrust.org")),
    ] {
        let mut harness = opened();
        harness.get_by_role_and_label(Role::Link, link).click();
        harness.run();
        assert_eq!(harness.state().stand.urls(), [url], "{link}");
        assert!(!panel_open(&harness), "{link}");
    }
}

/// Learn's panel, opened from its focused button, closes as Settings opens inside the main
/// window in Touch mode, leaving the focus to Settings rather than giving it back to the
/// button under it, and the keys go to Settings: Tab moves the focus into it.
#[test]
fn a_dialog_opening_closes_learn_s_panel_and_leaves_it_the_keys() {
    let settings = Settings {
        help: agreed(),
        mode: Mode::Touch,
        ..Settings::default()
    };
    // Wide enough, in Touch mode's 44-point faces, for Learn to stay on the Toolbar beside
    // the well's two chevrons more.
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &settings,
        egui::vec2(1300.0, 600.0),
        1.0,
    );
    harness.run();
    harness.get_by_role_and_label(Role::Button, LEARN).focus();
    harness.run();
    harness.get_by_role_and_label(Role::Button, LEARN).click();
    harness.run();
    assert!(panel_open(&harness));
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run();
    assert!(harness.state().dialogs.inside_shown());
    assert!(!panel_open(&harness));
    let button = harness.get_by_role_and_label(Role::Button, LEARN);
    assert!(!button.is_focused());
    harness.key_press(Key::Tab);
    harness.run();
    assert!(focus_in_dialog(&harness, "Settings"));
}
