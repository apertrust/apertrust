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

//! Clipping Warnings, J, and each clipping overlay alone (`docs/gui.md`, View): the
//! actions turning the photo's clipping overlays on and off, kept with the scopes' view.

use super::*;
use crate::testing::actions::registry;

/// Whether the photo's highlight and shadow clipping overlays are on.
fn overlays(harness: &Harness<'_, Bench>) -> (bool, bool) {
    let view = harness.state().shell.scopes;
    (view.highlight_clipping, view.shadow_clipping)
}

/// Whether `id` is shown checked, as the menus and the Toolbar draw it.
fn checked(harness: &Harness<'_, Bench>, id: ActionId) -> Option<bool> {
    let state = harness.state().shell_state(&harness.ctx);
    registry()
        .action(id)
        .and_then(|action| action.checked(&state))
}

fn press_j(harness: &mut Harness<'_, Bench>) {
    harness.key_press(Key::J);
    harness.run();
}

/// J turns both overlays on, checking Clipping Warnings, and again both off; with one on
/// alone, as the Scopes' corner toggle turns it, it turns both on.
#[test]
fn j_turns_both_clipping_overlays_on_then_both_off() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    assert_eq!(overlays(&harness), (false, false));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(false));
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (true, true));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(true));
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (false, false));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(false));
    // One on alone is not both: unchecked, and J turns both on.
    harness.get_by_label("Show shadow clipping").click();
    harness.run();
    assert_eq!(overlays(&harness), (false, true));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(false));
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (true, true));
}

/// With no photo live, J does nothing and Clipping Warnings cannot run.
#[test]
fn j_leaves_the_overlays_with_no_photo() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state_mut().no_photo();
    harness.run();
    let state = harness.state().shell_state(&harness.ctx);
    let action = registry().action(ActionId::CLIPPING).expect("clipping");
    assert!(!action.enabled(&state));
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (false, false));
}

/// Clipping Warnings works whether the Scopes section is shown or not: from the Photos
/// tab, which does not hold it.
#[test]
fn j_turns_the_overlays_on_with_the_scopes_out_of_sight() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, PHOTOS);
    assert!(harness.query_by_label("Show shadow clipping").is_none());
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (true, true));
}

/// Each overlay's own action, here on a key a person gave it, flips its overlay alone,
/// checked by it, Clipping Warnings checked only once both are on.
#[test]
fn each_overlay_s_own_action_flips_only_its_overlay() {
    let settings = Settings {
        keys: BTreeMap::from([
            ("clipping-highlights".to_owned(), vec!["Shift+J".to_owned()]),
            ("clipping-shadows".to_owned(), vec!["Ctrl+J".to_owned()]),
        ]),
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Mac, &settings);
    harness.run();
    let highlights = |harness: &mut Harness<'_, Bench>| {
        harness.key_press_modifiers(Modifiers::SHIFT, Key::J);
        harness.run();
    };
    let shadows = |harness: &mut Harness<'_, Bench>| {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
        harness.run();
    };
    let checks = |harness: &Harness<'_, Bench>| {
        [
            ActionId::CLIPPING,
            ActionId::CLIPPING_HIGHLIGHTS,
            ActionId::CLIPPING_SHADOWS,
        ]
        .map(|id| checked(harness, id))
    };
    highlights(&mut harness);
    assert_eq!(overlays(&harness), (true, false));
    assert_eq!(checks(&harness), [Some(false), Some(true), Some(false)]);
    shadows(&mut harness);
    assert_eq!(overlays(&harness), (true, true));
    assert_eq!(checks(&harness), [Some(true), Some(true), Some(true)]);
    highlights(&mut harness);
    assert_eq!(overlays(&harness), (false, true));
    shadows(&mut harness);
    assert_eq!(overlays(&harness), (false, false));
}

/// A J typed in a text field is typing: Find Tool…'s field focused, the overlays stay off;
/// once it closes, J turns them on.
#[test]
fn j_typed_in_a_text_field_leaves_the_overlays() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run();
    let field = harness.get_by_role_and_label(Role::SearchInput, "Find a tool");
    assert!(field.accesskit_node().is_focused());
    let key = |pressed| egui::Event::Key {
        key: Key::J,
        physical_key: Some(Key::J),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let events = &mut harness.input_mut().events;
    events.extend([key(true), egui::Event::Text("j".to_owned()), key(false)]);
    harness.run();
    assert_eq!(overlays(&harness), (false, false));
    // Closed, the field lets J go.
    harness.key_press(Key::Escape);
    harness.run();
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (true, true));
}

/// What the actions turn on is kept under `[scopes]` as the corner toggles' changes are,
/// and the next run starts with it.
#[test]
fn the_overlays_j_turns_on_are_kept_under_scopes() {
    let folder = crate::testing::settings::Folder::new("clipping-warnings-kept");
    let mut harness = kept_bench(&folder);
    harness.run();
    press_j(&mut harness);
    harness.state_mut().keeper.flush();
    let text = folder.text();
    let scopes = text.split("[scopes]").nth(1).expect("[scopes]");
    assert!(scopes.contains("shadow_clipping = true"), "{text}");
    assert!(scopes.contains("highlight_clipping = true"), "{text}");
    drop(harness);
    let harness = kept_bench(&folder);
    assert_eq!(overlays(&harness), (true, true));
}
