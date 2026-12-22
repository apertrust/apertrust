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

//! The cursors' well's lists as the app's tests open and read them (decision 104,
//! `docs/cursors.md`, The well): a group's list opened from its chevron, and its cursors'
//! lines.

use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, Node};

/// `group`'s list, by the group's name, opened from its chevron unless a list is open
/// already.
pub(crate) fn open_list<S>(harness: &mut Harness<'_, S>, group: &str) {
    if harness.query_by_role(Role::Menu).is_some() {
        return;
    }
    let name = {
        let chevrons = harness.query_all_by_role(Role::Button);
        let names = chevrons.filter_map(|node| node.accesskit_node().label());
        let prefix = format!("{group} ");
        let mut lists = names.filter(|name| name.starts_with(&prefix));
        let name = lists.next().unwrap_or_else(|| panic!("{group}'s chevron"));
        assert!(lists.next().is_none(), "one chevron");
        name.to_owned()
    };
    harness.get_by_role_and_label(Role::Button, &name).click();
    harness.run();
}

/// The line of the cursor `name` in the open list, a checkable item.
pub(crate) fn line<'a, S>(harness: &'a Harness<'_, S>, name: &'a str) -> Node<'a> {
    harness
        .get_by_role(Role::Menu)
        .get_by_role_and_label(Role::MenuItemCheckBox, name)
}

/// The open list's cursor lines in order, by their names, and whether each is disabled.
pub(crate) fn cursor_lines<S>(harness: &Harness<'_, S>) -> Vec<(String, bool)> {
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
