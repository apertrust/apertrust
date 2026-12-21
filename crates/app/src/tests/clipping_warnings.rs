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
//! actions turning the photo's clipping overlays on and off, kept with the scopes' view;
//! and its Toolbar button, a toggle with a chevron opening the list of each overlay alone
//! (`docs/gui.md`, The Toolbar).

use super::*;
use crate::testing::actions::registry;
use egui::accesskit::HasPopup;

/// Whether the photo's highlight, shadow and out of gamut clipping overlays are on.
fn overlays(harness: &Harness<'_, Bench>) -> (bool, bool, bool) {
    let view = harness.state().shell.scopes;
    (
        view.highlight_clipping,
        view.shadow_clipping,
        view.gamut_clipping,
    )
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

/// J turns all three overlays on, checking Clipping Warnings, and again all three off.
#[test]
fn j_turns_all_three_clipping_overlays_on_then_all_three_off() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    assert_eq!(overlays(&harness), (false, false, false));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(false));
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (true, true, true));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(true));
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (false, false, false));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(false));
}

/// With any one overlay off, Clipping Warnings is unchecked and J turns all three on: the
/// shadows on alone, as the Scopes' corner toggle turns them, and each of the three off with
/// the other two on.
#[test]
fn with_one_overlay_off_clipping_warnings_is_unchecked_and_j_turns_all_three_on() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness.get_by_label("Show shadow clipping").click();
    harness.run();
    assert_eq!(overlays(&harness), (false, true, false));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(false));
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (true, true, true));
    assert_eq!(checked(&harness, ActionId::CLIPPING), Some(true));
    for off in 0..3 {
        let scopes = &mut harness.state_mut().shell.scopes;
        let mut on = [true; 3];
        on[off] = false;
        scopes.highlight_clipping = on[0];
        scopes.shadow_clipping = on[1];
        scopes.gamut_clipping = on[2];
        harness.run();
        assert_eq!(checked(&harness, ActionId::CLIPPING), Some(false), "{on:?}");
        press_j(&mut harness);
        assert_eq!(overlays(&harness), (true, true, true), "{on:?}");
        assert_eq!(checked(&harness, ActionId::CLIPPING), Some(true), "{on:?}");
    }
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
    assert_eq!(overlays(&harness), (false, false, false));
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
    assert_eq!(overlays(&harness), (true, true, true));
}

/// Each overlay's own action, here on a key a person gave it, flips its overlay alone,
/// checked by it, Clipping Warnings checked only once all three are on.
#[test]
fn each_overlay_s_own_action_flips_only_its_overlay() {
    let settings = Settings {
        keys: BTreeMap::from([
            ("clipping-highlights".to_owned(), vec!["Shift+J".to_owned()]),
            ("clipping-shadows".to_owned(), vec!["Ctrl+J".to_owned()]),
            ("clipping-gamut".to_owned(), vec!["Ctrl+Shift+Y".to_owned()]),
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
    let gamut = |harness: &mut Harness<'_, Bench>| {
        harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Y);
        harness.run();
    };
    let checks = |harness: &Harness<'_, Bench>| {
        [
            ActionId::CLIPPING,
            ActionId::CLIPPING_HIGHLIGHTS,
            ActionId::CLIPPING_SHADOWS,
            ActionId::CLIPPING_GAMUT,
        ]
        .map(|id| checked(harness, id))
    };
    highlights(&mut harness);
    assert_eq!(overlays(&harness), (true, false, false));
    assert_eq!(
        checks(&harness),
        [Some(false), Some(true), Some(false), Some(false)]
    );
    shadows(&mut harness);
    assert_eq!(overlays(&harness), (true, true, false));
    assert_eq!(
        checks(&harness),
        [Some(false), Some(true), Some(true), Some(false)]
    );
    gamut(&mut harness);
    assert_eq!(overlays(&harness), (true, true, true));
    assert_eq!(checks(&harness), [Some(true); 4]);
    highlights(&mut harness);
    assert_eq!(overlays(&harness), (false, true, true));
    shadows(&mut harness);
    assert_eq!(overlays(&harness), (false, false, true));
    gamut(&mut harness);
    assert_eq!(overlays(&harness), (false, false, false));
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
    assert_eq!(overlays(&harness), (false, false, false));
    // Closed, the field lets J go.
    harness.key_press(Key::Escape);
    harness.run();
    press_j(&mut harness);
    assert_eq!(overlays(&harness), (true, true, true));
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
    assert!(scopes.contains("gamut_clipping = true"), "{text}");
    drop(harness);
    let harness = kept_bench(&folder);
    assert_eq!(overlays(&harness), (true, true, true));
}

/// Clipping warnings placed after Guides in the Toolbar, as a person may: it is out of the
/// default list (decision 133), the viewer bar's Overlays list holding it. A frame drawn.
fn placed(harness: &mut Harness<'_, Bench>) {
    let toolbar = &mut harness.state_mut().shell.workspace.shown.shown.toolbar;
    let guides = toolbar
        .iter()
        .position(|id| id == "guides")
        .expect("guides");
    toolbar.insert(guides + 1, "clipping".to_owned());
    harness.run();
}

/// The Toolbar button's face and its chevron, as screen readers name them.
const FACE: &str = "Clipping warnings";
const CHEVRON: &str = "Clipping warnings options";

/// Whether the face is drawn disabled and whether it is pressed.
fn face(harness: &Harness<'_, Bench>) -> (bool, Option<Toggled>) {
    let node = harness.get_by_role_and_label(Role::Button, FACE);
    let node = node.accesskit_node();
    (node.is_disabled(), node.toggled())
}

fn list_open(harness: &Harness<'_, Bench>) -> bool {
    (harness.query_by_role_and_label(Role::Menu, CHEVRON)).is_some()
}

/// The chevron's list's items and whether each is checked, as screen readers meet them.
fn items(harness: &Harness<'_, Bench>) -> Vec<(String, Option<Toggled>)> {
    (harness.query_all_by_role(Role::MenuItemCheckBox))
        .map(|node| {
            let node = node.accesskit_node();
            (node.label().unwrap_or_default(), node.toggled())
        })
        .collect()
}

/// The default Toolbar leaves Clipping warnings out (decision 133); placed after Guides, with
/// labels its chevron stands at its icon's right inside its face, and Copy edit after it.
#[test]
fn the_default_toolbar_leaves_clipping_warnings_out_but_it_can_be_placed() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let toolbar = harness.state().shell.workspace.shown.toolbar();
    assert!(!toolbar.iter().any(|id| id == "clipping"), "{toolbar:?}");
    assert!(on_toolbar(&harness, FACE).is_none());
    placed(&mut harness);
    let toolbar = harness.state().shell.workspace.shown.toolbar();
    let at = |id: &str| toolbar.iter().position(|item| item == id);
    assert_eq!(at("clipping"), at("guides").map(|guides| guides + 1));
    let rect = |name: &str| on_toolbar(&harness, name).expect(name).rect();
    let (guides, face, chevron) = (rect("Guides"), rect(FACE), rect(CHEVRON));
    assert!(guides.right() < face.left(), "{guides:?}, {face:?}");
    assert_eq!(
        chevron.left(),
        face.center().x + 11.0,
        "{chevron:?}, {face:?}"
    );
    assert!(face.contains_rect(chevron), "{chevron:?}, {face:?}");
    assert!(face.right() < rect("Copy edit").left());
}

/// The face is a toggle pressed only while all three overlays are on, one alone leaving it
/// unpressed; its press turns all three on, and off again.
#[test]
fn the_toolbar_s_clipping_warnings_is_pressed_only_with_all_three_overlays_on() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    placed(&mut harness);
    assert_eq!(face(&harness), (false, Some(Toggled::False)));
    harness.get_by_label("Show shadow clipping").click();
    harness.run();
    assert_eq!(overlays(&harness), (false, true, false));
    assert_eq!(face(&harness), (false, Some(Toggled::False)));
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert_eq!(overlays(&harness), (true, true, true));
    harness.run();
    assert_eq!(face(&harness), (false, Some(Toggled::True)));
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert_eq!(overlays(&harness), (false, false, false));
    assert!(!list_open(&harness), "the face opens no list");
}

/// The chevron's list holds Highlights, Shadows and Out of gamut, each checked while its
/// overlay is on, and a choice flips that overlay alone.
#[test]
fn the_chevron_s_list_checks_each_overlay_and_sets_it() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    placed(&mut harness);
    let check = |on: bool| Some(if on { Toggled::True } else { Toggled::False });
    for (chosen, after) in [
        ("Highlights", (true, false, false)),
        ("Shadows", (true, true, false)),
        ("Out of Gamut", (true, true, true)),
    ] {
        let before = overlays(&harness);
        let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
        assert_eq!(chevron.accesskit_node().has_popup(), Some(HasPopup::Menu));
        chevron.click();
        harness.run();
        assert!(list_open(&harness), "{chosen}");
        let expected = [
            ("Highlights".to_owned(), check(before.0)),
            ("Shadows".to_owned(), check(before.1)),
            ("Out of Gamut".to_owned(), check(before.2)),
        ];
        assert_eq!(items(&harness), expected, "{chosen}");
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, chosen)
            .click();
        harness.run();
        assert_eq!(overlays(&harness), after, "{chosen}");
        assert!(!list_open(&harness), "{chosen}: closed as it chose");
    }
    harness.run();
    assert_eq!(face(&harness), (false, Some(Toggled::True)));
}

/// With no photo live the face and the chevron are drawn disabled, and the chevron opens
/// nothing.
#[test]
fn the_toolbar_s_clipping_warnings_is_disabled_with_no_photo() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state_mut().no_photo();
    harness.run();
    placed(&mut harness);
    for name in [FACE, CHEVRON] {
        let node = on_toolbar(&harness, name).expect(name);
        assert!(node.accesskit_node().is_disabled(), "{name}");
    }
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    assert!(!list_open(&harness));
}

/// The face and the chevron are two focus stops: Tab goes from one to the next, and Enter
/// on the chevron opens the list, whose Shadows the keys choose.
#[test]
fn the_keys_open_the_chevron_s_list() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    placed(&mut harness);
    harness.get_by_role_and_label(Role::Button, FACE).focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
    assert!(chevron.accesskit_node().is_focused());
    harness.key_press(Key::Enter);
    harness.run();
    assert!(list_open(&harness));
    assert_eq!(
        overlays(&harness),
        (false, false, false),
        "nothing chosen yet"
    );
}

/// In Touch mode a tap on the chevron opens the list, and a tap on Highlights turns that
/// overlay on.
#[test]
fn a_tap_opens_the_chevron_s_list_in_touch_mode() {
    use apertrust_ui::testing::tap;
    let settings = Settings {
        mode: apertrust_ui::Mode::Touch,
        ..Settings::default()
    };
    // Wide enough for Touch mode's two chevrons, Guides' and Clipping warnings', which the
    // Toolbar folds under » in a narrower window.
    let size = egui::vec2(1400.0, 600.0);
    let mut harness = bench_in(OperatingSystem::Nix, &settings, size, 1.0);
    harness.run();
    placed(&mut harness);
    let at = on_toolbar(&harness, CHEVRON)
        .expect("drawn")
        .rect()
        .center();
    tap(&mut harness, at);
    assert!(list_open(&harness));
    let at = (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Highlights"))
        .rect()
        .center();
    tap(&mut harness, at);
    assert_eq!(overlays(&harness), (true, false, false));
}
