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

//! The viewer bar's Overlays button (decision 133; `docs/gui.md`, Overlays), through the
//! app's frame: its face hiding every overlay showing and bringing back those it hid,
//! opening its list when there is nothing of either; the list's items setting Guides, its
//! type and flip, and each clipping warning; both disabled with no photo.

use super::*;
use apertrust_ui::guides::{Guide, GuideFlip};
use egui::accesskit::{HasPopup, Live};

const FACE: &str = "Overlays";
const CHEVRON: &str = "Overlays options";

/// Which of Guides and the highlight, shadow and out of gamut clipping warnings show.
fn shown(harness: &Harness<'_, Bench>) -> [bool; 4] {
    let shell = &harness.state().shell;
    [
        shell.guides,
        shell.scopes.highlight_clipping,
        shell.scopes.shadow_clipping,
        shell.scopes.gamut_clipping,
    ]
}

/// The bench on the Mac, a photo live, a frame drawn.
fn live() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness
}

/// Turns the overlays `on` on by the other doors: the Toolbar's Guides, the Scopes
/// section's corner toggles, and for out of gamut, which has none, the scopes' view the
/// toggles keep.
fn turn_on(harness: &mut Harness<'static, Bench>, on: [bool; 4]) {
    if on[0] {
        on_toolbar(harness, "Guides").expect("Guides").click();
    }
    if on[1] {
        harness.get_by_label("Show highlight clipping").click();
    }
    if on[2] {
        harness.get_by_label("Show shadow clipping").click();
    }
    if on[3] {
        harness.state_mut().shell.scopes.gamut_clipping = true;
    }
    harness.run();
    assert_eq!(shown(harness), on);
}

fn click_face(harness: &mut Harness<'_, Bench>) {
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
}

fn list_open(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::Menu, CHEVRON)
        .is_some()
}

/// What the polite live region says, if the viewer bar has one.
fn said(harness: &Harness<'_, Bench>) -> Vec<String> {
    let polite = Some(Live::Polite);
    (harness.query_all_by(|node| node.data().live() == polite))
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// While any overlay shows the face is on and a click hides every one, saying so politely;
/// the next click brings back those it hid, and again hides them.
#[test]
fn a_click_hides_what_shows_and_the_next_brings_it_back() {
    let mut harness = live();
    turn_on(&mut harness, [true, true, false, false]);
    let face = harness.get_by_role_and_label(Role::Button, FACE);
    assert_eq!(face.accesskit_node().toggled(), Some(Toggled::True));
    click_face(&mut harness);
    assert_eq!(shown(&harness), [false; 4]);
    harness.run();
    let face = harness.get_by_role_and_label(Role::Button, FACE);
    assert_eq!(face.accesskit_node().toggled(), Some(Toggled::False));
    assert!(said(&harness).contains(&"Guides and highlights hidden".to_owned()));
    assert!(!list_open(&harness), "a hide opens no list");
    click_face(&mut harness);
    assert_eq!(shown(&harness), [true, true, false, false]);
    harness.run();
    assert!(said(&harness).contains(&"Guides and highlights shown".to_owned()));
    let face = harness.get_by_role_and_label(Role::Button, FACE);
    assert_eq!(face.accesskit_node().toggled(), Some(Toggled::True));
    click_face(&mut harness);
    assert_eq!(shown(&harness), [false; 4]);
    click_face(&mut harness);
    assert_eq!(shown(&harness), [true, true, false, false]);
}

/// With all four overlays showing, a hide and a bring-back name every one.
#[test]
fn a_hide_names_all_four_overlays() {
    let mut harness = live();
    turn_on(&mut harness, [true; 4]);
    click_face(&mut harness);
    harness.run();
    let hidden = "Guides, highlights, shadows and out of gamut hidden".to_owned();
    assert!(said(&harness).contains(&hidden), "{:?}", said(&harness));
    click_face(&mut harness);
    harness.run();
    let shown = "Guides, highlights, shadows and out of gamut shown".to_owned();
    assert!(said(&harness).contains(&shown), "{:?}", said(&harness));
}

/// Every set of the three a hide can find: it hides exactly what showed, and brings back
/// exactly that, never more.
#[test]
fn a_hide_remembers_exactly_what_it_hid() {
    for on in [
        [true, false, false, false],
        [false, true, false, false],
        [false, false, true, false],
        [true, false, true, false],
        [false, true, true, false],
        [true, true, true, false],
        [false, false, false, true],
        [true, false, false, true],
        [true, true, true, true],
    ] {
        let mut harness = live();
        turn_on(&mut harness, on);
        click_face(&mut harness);
        assert_eq!(shown(&harness), [false; 4], "{on:?}");
        click_face(&mut harness);
        assert_eq!(shown(&harness), on, "{on:?}");
    }
}

/// With nothing showing and nothing hidden the click opens the list, as the chevron does,
/// and turns nothing on; a click on the chevron is the same list.
#[test]
fn with_none_shown_and_none_remembered_the_click_opens_the_list() {
    let mut harness = live();
    assert_eq!(shown(&harness), [false; 4]);
    click_face(&mut harness);
    assert!(list_open(&harness));
    assert_eq!(shown(&harness), [false; 4]);
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Guides")
        .click();
    harness.run();
    assert_eq!(shown(&harness), [true, false, false, false]);
    assert!(!list_open(&harness));
}

/// An overlay turned on by another door before the next hide changes nothing remembered:
/// the hide takes what shows then and replaces what was remembered; and with all turned
/// off by other doors again, the click brings back what the last hide hid.
#[test]
fn an_overlay_turned_on_elsewhere_changes_nothing_remembered_until_the_next_hide() {
    let mut harness = live();
    turn_on(&mut harness, [true, true, false, false]);
    click_face(&mut harness);
    // Shadows on and off again by the corner toggle: what was hid is still remembered.
    harness.get_by_label("Show shadow clipping").click();
    harness.run();
    harness.get_by_label("Show shadow clipping").click();
    harness.run();
    assert_eq!(shown(&harness), [false; 4]);
    click_face(&mut harness);
    assert_eq!(shown(&harness), [true, true, false, false]);
    // Shadows on besides: the hide takes all three and remembers them, replacing the two.
    harness.get_by_label("Show shadow clipping").click();
    harness.run();
    click_face(&mut harness);
    assert_eq!(shown(&harness), [false; 4]);
    click_face(&mut harness);
    assert_eq!(shown(&harness), [true, true, true, false]);
    // Hidden by the other doors, then one on alone by one: the click hides that one, and
    // brings back it alone, not the earlier three.
    harness.get_by_label("Show highlight clipping").click();
    harness.run();
    harness.get_by_label("Show shadow clipping").click();
    harness.run();
    on_toolbar(&harness, "Guides").expect("Guides").click();
    harness.run();
    assert_eq!(shown(&harness), [false; 4]);
    on_toolbar(&harness, "Guides").expect("Guides").click();
    harness.run();
    click_face(&mut harness);
    assert_eq!(shown(&harness), [false; 4]);
    click_face(&mut harness);
    assert_eq!(shown(&harness), [true, false, false, false]);
}

/// The list holds Guides with its type and flip under it, then Clipping warnings with each
/// of the three alone, each shown with its keys and its check, the type and flip named by the one in use.
#[test]
fn the_list_shows_each_overlay_with_its_keys_and_checks() {
    let mut harness = live();
    turn_on(&mut harness, [true, true, false, false]);
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    assert!(list_open(&harness));
    let list = harness.get_by_role_and_label(Role::Menu, CHEVRON);
    let lines: Vec<_> = list
        .query_all_by(|node| matches!(node.role(), Role::MenuItem | Role::MenuItemCheckBox))
        .map(|node| {
            let data = node.accesskit_node();
            (
                data.label().unwrap_or_default(),
                data.toggled(),
                data.data().keyboard_shortcut().map(str::to_owned),
            )
        })
        .collect();
    let check = |on| Some(if on { Toggled::True } else { Toggled::False });
    assert_eq!(
        lines,
        [
            ("Guides".to_owned(), check(true), Some("G".to_owned())),
            ("Type: Rules of thirds".to_owned(), None, None),
            ("Flip: None".to_owned(), None, None),
            (
                "Clipping warnings".to_owned(),
                check(false),
                Some("J".to_owned())
            ),
            ("Highlights".to_owned(), check(true), None),
            ("Shadows".to_owned(), check(false), None),
            ("Out of gamut".to_owned(), check(false), None),
        ]
    );
}

/// Type opens the ten types, the one in use checked, and choosing one sets it and turns
/// Guides on; Flip waits for a type that takes one, then sets it, and both name the value
/// in use as the list opens again.
#[test]
fn type_and_flip_set_the_guides_and_name_the_value_in_use() {
    let mut harness = live();
    let open = |harness: &mut Harness<'_, Bench>, line: &str| {
        harness.get_by_role_and_label(Role::Button, CHEVRON).click();
        harness.run();
        harness.get_by_role_and_label(Role::MenuItem, line).click();
        harness.run();
    };
    // Rules of thirds takes no flip: its choices are drawn disabled.
    open(&mut harness, "Flip: None");
    for name in ["None", "Horizontally", "Vertically", "Both"] {
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, name);
        assert!(item.accesskit_node().is_disabled(), "{name}");
    }
    while list_open(&harness) {
        harness.key_press(Key::Escape);
        harness.run();
    }
    open(&mut harness, "Type: Rules of thirds");
    let submenu = harness.get_by_role_and_label(Role::Menu, "Type: Rules of thirds");
    assert_eq!(
        submenu
            .query_all_by_role(Role::MenuItemCheckBox)
            .filter(|node| node.accesskit_node().toggled() == Some(Toggled::True))
            .map(|node| node.accesskit_node().label().unwrap_or_default())
            .collect::<Vec<_>>(),
        ["Rules of thirds"]
    );
    assert_eq!(
        submenu.query_all_by_role(Role::MenuItemCheckBox).count(),
        10
    );
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Golden mean (all guides)")
        .click();
    harness.run();
    assert_eq!(harness.state().shell.guide.kind, Guide::GoldenMean);
    assert!(
        harness.state().shell.guides,
        "a type chosen turns Guides on"
    );
    // The type in use named, and Flip's choices now enabled.
    open(&mut harness, "Flip: None");
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Both")
        .click();
    harness.run();
    assert_eq!(harness.state().shell.guide.flip, GuideFlip::Both);
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Type: Golden mean (all guides)")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Flip: Both")
            .is_some()
    );
}

/// Each item of the list runs its overlay's action: Guides on and off, Clipping warnings
/// all three, Highlights, Shadows and Out of gamut each alone, each checked by its state as it opens again.
#[test]
fn the_items_set_guides_and_each_clipping_warning() {
    let mut harness = live();
    let choose = |harness: &mut Harness<'_, Bench>, name: &str| {
        harness.get_by_role_and_label(Role::Button, CHEVRON).click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, name)
            .click();
        harness.run();
    };
    let checked = |harness: &Harness<'_, Bench>, name: &str| {
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, name);
        item.accesskit_node().toggled() == Some(Toggled::True)
    };
    for (name, after) in [
        ("Guides", [true, false, false, false]),
        ("Highlights", [true, true, false, false]),
        ("Shadows", [true, true, true, false]),
        ("Out of gamut", [true, true, true, true]),
        ("Highlights", [true, false, true, true]),
        ("Clipping warnings", [true, true, true, true]),
        ("Clipping warnings", [true, false, false, false]),
        ("Guides", [false, false, false, false]),
    ] {
        choose(&mut harness, name);
        assert_eq!(shown(&harness), after, "{name}");
        assert!(!list_open(&harness), "{name}: closed as it chose");
        // Its check as the list opens again.
        harness.get_by_role_and_label(Role::Button, CHEVRON).click();
        harness.run();
        assert_eq!(checked(&harness, "Guides"), after[0], "{name}");
        assert_eq!(checked(&harness, "Highlights"), after[1], "{name}");
        assert_eq!(checked(&harness, "Shadows"), after[2], "{name}");
        assert_eq!(checked(&harness, "Out of gamut"), after[3], "{name}");
        assert_eq!(
            checked(&harness, "Clipping warnings"),
            after[1] && after[2] && after[3],
            "{name}"
        );
        harness.key_press(Key::Escape);
        harness.run();
    }
}

/// With no photo live the face and the chevron are disabled, the click does nothing and the
/// chevron opens no list.
#[test]
fn both_are_disabled_with_no_photo() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state_mut().no_photo();
    harness.run();
    for name in [FACE, CHEVRON] {
        let node = harness.get_by_role_and_label(Role::Button, name);
        assert!(node.accesskit_node().is_disabled(), "{name}");
    }
    click_face(&mut harness);
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    assert!(!list_open(&harness));
    assert_eq!(shown(&harness), [false; 4]);
}

/// Two stops of the viewer bar, the face a toggle button and the chevron one that opens a
/// menu, named as screen readers hear them.
#[test]
fn the_face_and_the_chevron_are_named_for_screen_readers() {
    let harness = live();
    let face = harness.get_by_role_and_label(Role::Button, FACE);
    assert_eq!(face.accesskit_node().toggled(), Some(Toggled::False));
    let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
    assert_eq!(chevron.accesskit_node().has_popup(), Some(HasPopup::Menu));
}
