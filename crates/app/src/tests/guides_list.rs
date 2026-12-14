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

//! The Toolbar's Guides and its list (decision 92; `docs/gui.md`, An action's own list): the
//! face turns the guides on and off, the chevron opens the ten guide types and Flip ▸, and
//! under » the button is a submenu of the action and the same items.

use super::*;
use apertrust_ui::guides::{Guide, GuideFlip};
use egui::accesskit::HasPopup;

/// The Toolbar button's face and its chevron, as screen readers name them.
const FACE: &str = "Guides";
const CHEVRON: &str = "Guides options";

/// darktable's ten guide types, in the order the list holds them.
const TYPES: [&str; 10] = [
    "Grid",
    "Rules of thirds",
    "Metering",
    "Perspective",
    "Diagonal method",
    "Harmonious triangles",
    "Golden sections",
    "Golden spiral",
    "Golden spiral sections",
    "Golden mean (all guides)",
];

fn list_open(harness: &Harness<'_, Bench>) -> bool {
    (harness.query_by_role_and_label(Role::Menu, CHEVRON)).is_some()
}

/// The menu's check items and whether each is checked, as screen readers meet them.
fn checks(harness: &Harness<'_, Bench>) -> Vec<(String, bool)> {
    (harness.query_all_by_role(Role::MenuItemCheckBox))
        .map(|node| {
            let node = node.accesskit_node();
            let on = node.toggled() == Some(egui::accesskit::Toggled::True);
            (node.label().unwrap_or_default(), on)
        })
        .collect()
}

/// The chevron stands beside the face, a second focus stop that opens a menu, and opens
/// the list with the ten types, Rules of thirds, darktable's default, the one checked, and
/// Flip ▸ after them; the face opens nothing.
#[test]
fn the_chevron_opens_the_ten_types_and_flip() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    let face = harness.get_by_role_and_label(Role::Button, FACE).rect();
    let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
    assert_eq!(chevron.accesskit_node().has_popup(), Some(HasPopup::Menu));
    assert!(face.contains_rect(chevron.rect()), "{face:?}");
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert!(!list_open(&harness), "the face opens no list");
    assert!(harness.state().shell.guides);
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    assert!(list_open(&harness));
    let expected: Vec<(String, bool)> = (TYPES.iter())
        .map(|name| ((*name).to_owned(), *name == "Rules of thirds"))
        .collect();
    assert_eq!(checks(&harness), expected);
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Flip")
            .is_some()
    );
}

/// A type chosen in the list is the guides' type, kept in the shell, turns the guides on
/// from off and closes the list; the list then checks it.
#[test]
fn a_type_chosen_in_the_list_turns_the_guides_on() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    assert!(!harness.state().shell.guides);
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Golden spiral")
        .click();
    harness.run();
    let shell = &harness.state().shell;
    assert!(shell.guides);
    assert_eq!(shell.guide.kind, Guide::GoldenSpiral);
    assert!(!list_open(&harness), "closed as it chose");
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    let on: Vec<String> = (checks(&harness).into_iter())
        .filter_map(|(name, on)| on.then_some(name))
        .collect();
    assert_eq!(on, ["Golden spiral"]);
}

/// Flip ▸, a submenu of the list, holds the four flips; with a type that takes one, a flip
/// chosen there is kept.
#[test]
fn a_flip_chosen_in_the_list_is_kept() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Golden spiral")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Flip")
        .click();
    harness.run();
    let names: Vec<String> = (checks(&harness).into_iter())
        .map(|(name, _)| name)
        .filter(|name| !TYPES.contains(&name.as_str()))
        .collect();
    assert_eq!(names, ["None", "Horizontally", "Vertically", "Both"]);
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Horizontally")
        .click();
    harness.run();
    assert_eq!(harness.state().shell.guide.flip, GuideFlip::Horizontally);
}

/// The Toolbar narrow, Guides goes under »: a submenu under its words holding the action,
/// checked while on, then the types and Flip ▸, an item chosen there acting as the list's.
#[test]
fn under_more_guides_is_a_submenu_of_the_action_and_its_items() {
    let size = egui::vec2(560.0, 600.0);
    let mut harness = bench_in(OperatingSystem::Nix, &Settings::default(), size, 1.0);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, FACE)
            .is_none(),
        "Guides is still on the bar at this width"
    );
    harness.get_by_label("More actions").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Guides")
        .click();
    harness.run();
    // Guides' own submenu's items, in a column of their own: not Grid, the button, which
    // is folded under » too.
    let thirds = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Rules of thirds");
    let column = thirds.rect().left();
    let held: Vec<String> = (harness.query_all_by_role(Role::MenuItemCheckBox))
        .filter(|node| (node.rect().left() - column).abs() < 1.0)
        .filter_map(|node| node.accesskit_node().label())
        .filter(|name| TYPES.contains(&name.as_str()))
        .collect();
    assert_eq!(held, TYPES);
    assert!(
        (harness.query_all_by_role(Role::MenuItemCheckBox)).any(|node| {
            node.accesskit_node().label().as_deref() == Some("Guides")
                && node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::False)
        }),
        "the action itself, unchecked while off"
    );
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Metering")
        .click();
    harness.run();
    let shell = &harness.state().shell;
    assert!(shell.guides);
    assert_eq!(shell.guide.kind, Guide::Metering);
}

/// In Touch mode a tap on the chevron opens the list, and a tap on a type chooses it and
/// turns the guides on.
#[test]
fn a_tap_opens_the_chevron_s_list_in_touch_mode() {
    use apertrust_ui::testing::tap;
    let settings = Settings {
        mode: apertrust_ui::Mode::Touch,
        ..Settings::default()
    };
    // Wide enough for Touch mode's chevron, which the Toolbar folds under » in a narrower
    // window.
    let size = egui::vec2(1400.0, 600.0);
    let mut harness = bench_in(OperatingSystem::Nix, &settings, size, 1.0);
    harness.run();
    assert!(!harness.state().shell.guides);
    let at = on_toolbar(&harness, CHEVRON)
        .expect("drawn")
        .rect()
        .center();
    tap(&mut harness, at);
    assert!(list_open(&harness));
    assert!(
        !harness.state().shell.guides,
        "opening the list runs nothing"
    );
    let at = (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Metering"))
        .rect()
        .center();
    tap(&mut harness, at);
    let shell = &harness.state().shell;
    assert!(shell.guides);
    assert_eq!(shell.guide.kind, Guide::Metering);
}

/// With no photo live the face and the chevron are drawn disabled, as View › Guides is,
/// and neither the chevron nor the face does anything.
#[test]
fn guides_is_disabled_with_no_photo() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    for name in [FACE, CHEVRON] {
        let node = on_toolbar(&harness, name).expect(name);
        assert!(!node.accesskit_node().is_disabled(), "{name} with a photo");
    }
    harness.state_mut().no_photo();
    harness.run();
    for name in [FACE, CHEVRON] {
        let node = on_toolbar(&harness, name).expect(name);
        assert!(node.accesskit_node().is_disabled(), "{name}");
    }
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    assert!(!list_open(&harness), "the chevron opens nothing");
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert!(!harness.state().shell.guides, "the face runs nothing");
}
