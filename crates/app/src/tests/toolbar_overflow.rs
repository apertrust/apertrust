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

//! The Toolbar's », through the app's frame (decision 92; `docs/gui.md`, The overflow): a
//! folded button's item says its action's menu words, title case in English, where the
//! button under its icon says the Toolbar's own sentence case; Ukrainian and Polish write
//! both alike.

use super::*;

/// The labels of the items » holds with the Toolbar `width` points wide in `locale`.
fn under_more(locale: Locale, width: f32) -> Vec<String> {
    let settings = Settings {
        locale: Some(locale),
        ..Settings::default()
    };
    let size = egui::vec2(width, 600.0);
    let mut harness = bench_in(OperatingSystem::Nix, &settings, size, 1.0);
    harness.run();
    let more = Translator::new(locale).text("toolbar-more");
    harness.get_by_label(&more).click();
    harness.run();
    [Role::MenuItem, Role::MenuItemCheckBox]
        .into_iter()
        .flat_map(|role| harness.query_all_by_role(role).collect::<Vec<_>>())
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

/// Apply edit folded under » says "Apply Edit" in both Englishes, as the Edit menu's item
/// does, and the sentence case of its own words in Ukrainian and Polish.
#[test]
fn a_folded_button_says_its_menu_words() {
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let words = Translator::new(locale);
        let held = under_more(locale, 560.0);
        let menu = words.menu_text("action-apply-edit");
        assert!(held.contains(&menu), "{locale:?}: {menu:?} in {held:?}");
        let english = matches!(locale, Locale::EnGb | Locale::EnUs);
        assert_eq!(menu == "Apply Edit", english, "{locale:?}");
        // The Toolbar's own words are what the button's name says, never what » does.
        let button = words.text("action-apply-edit");
        assert_eq!(
            held.contains(&button),
            button == menu,
            "{locale:?}: {held:?}"
        );
    }
}
