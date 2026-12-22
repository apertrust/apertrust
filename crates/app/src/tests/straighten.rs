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

//! Straighten, the automatic straightening that comes later, in the cursors' well (decision
//! 161): its cursor is the Geometry group's list's second line, after Freehand rotation's,
//! drawn disabled with the reason, and nothing chooses it, turns a photo mode on or writes
//! a change.

use super::*;

/// Its cursor in the well.
const STRAIGHTEN: cursors::Cursor = cursors::Cursor {
    owner: cursors::Owner::Tool("rotate_and_perspective"),
    id: "straighten",
};

/// The bench with a photo open, Rotate and perspective's section open in the Geometry tab,
/// what the app sent so far looked at.
fn geometry() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().open(photo_at(OPEN_PHOTO));
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open("rotate_and_perspective", true);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// Geometry's list, opened from its chevron unless it is open already.
fn open_list(harness: &mut Harness<'static, Bench>) {
    if harness.query_by_role(Role::Menu).is_some() {
        return;
    }
    let name = {
        let chevrons = harness.query_all_by_role(Role::Button);
        let names = chevrons.filter_map(|node| node.accesskit_node().label());
        let mut lists = names.filter(|name| name.starts_with("Geometry "));
        let name = lists.next().expect("Geometry's chevron");
        assert!(lists.next().is_none(), "one chevron");
        name.to_owned()
    };
    harness.get_by_role_and_label(Role::Button, &name).click();
    harness.run();
}

/// The line of the cursor `name` in the open list, a checkable item.
fn line<'a>(harness: &'a Harness<'static, Bench>, name: &'a str) -> egui_kittest::Node<'a> {
    harness
        .get_by_role(Role::Menu)
        .get_by_role_and_label(Role::MenuItemCheckBox, name)
}

/// The list's cursor lines in order, by their names, and whether each is disabled.
fn cursor_lines(harness: &Harness<'static, Bench>) -> Vec<(String, bool)> {
    let list = harness.get_by_role(Role::Menu);
    (list.query_all_by_role(Role::MenuItemCheckBox))
        .map(|node| {
            let node = node.accesskit_node();
            (
                node.label().unwrap_or_default().to_owned(),
                node.is_disabled(),
            )
        })
        .collect()
}

/// Geometry's list holds Freehand rotation's cursor, enabled, then Straighten's, disabled,
/// and saying what it will do and why it cannot yet under the pointer.
#[test]
fn straighten_s_cursor_is_the_lists_second_line_drawn_disabled_with_its_reason() {
    let mut harness = geometry();
    open_list(&mut harness);
    assert_eq!(
        cursor_lines(&harness),
        [
            ("Freehand rotation".to_owned(), false),
            ("Straighten".to_owned(), true),
        ]
    );
    line(&harness, "Straighten").hover();
    harness.run();
    let tip = "Straightens the photo automatically. Coming in a later version.";
    assert!(harness.query_by_label_contains(tip).is_some());
    // The one beside it, built, says nothing of the kind.
    line(&harness, "Freehand rotation").hover();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Coming in a later version")
            .is_none()
    );
}

/// Pressing Straighten's line, or choosing its cursor as a key or the palette would, writes
/// nothing, turns no photo mode on and leaves Select chosen, Freehand rotation unlit.
#[test]
fn choosing_straighten_writes_nothing_and_turns_no_photo_mode_on() {
    let mut harness = geometry();
    open_list(&mut harness);
    line(&harness, "Straighten").click();
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.choose_cursor(STRAIGHTEN, &ctx);
    harness.run();
    let state = harness.state();
    assert_eq!(state.shell.cursors.mode.chosen(), cursors::Cursor::SELECT);
    assert_eq!(state.mirror.photo_modes.active(), None);
    assert_eq!(harness.state_mut().take_commands(), []);
    let button = harness.get_by_role_and_label(Role::Button, "Freehand rotation");
    assert_ne!(
        button.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}
