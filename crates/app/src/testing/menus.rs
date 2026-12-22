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

//! The fixtures the tests of the menus' files share: the platforms, the actions the
//! menu bar holds, the actions' state in which everything built can run, and a drawn
//! menu's items and lines as the tests read them.

use apertrust_ui::popup;
use eframe::egui::os::OperatingSystem;

use crate::actions::{self, ActionId, State};
use crate::menus::bar::{Entry, Menu, groups, menus};

pub(crate) const PLATFORMS: [OperatingSystem; 3] = [
    OperatingSystem::Mac,
    OperatingSystem::Windows,
    OperatingSystem::Nix,
];

/// The actions `menu` holds on `os`, its submenus' included, in order.
pub(crate) fn placed_in(menu: &'static Menu, os: OperatingSystem, ids: &mut Vec<ActionId>) {
    for entry in groups(menu, os).into_iter().flatten() {
        match entry {
            Entry::Action(id, _) => ids.push(*id),
            Entry::Submenu(inner) => placed_in(inner, os, ids),
            Entry::System(_) => {}
            // Every place, whatever the recents hold.
            Entry::Recents => ids.extend(ActionId::OPEN_RECENT),
            // The built-in workspaces', there whatever files a person writes.
            Entry::Workspaces => {
                ids.extend(crate::workspaces::builtin_ids().map(actions::workspace));
            }
            // Every place a workspace may show, whatever the one shown has.
            Entry::PanelTabs => ids.extend(ActionId::PANEL_TABS),
        }
    }
}

pub(crate) fn placed(os: OperatingSystem) -> Vec<ActionId> {
    let mut ids = Vec::new();
    for menu in menus(os) {
        placed_in(menu, os, &mut ids);
    }
    ids
}

/// A state in which everything built can run, its first five tabs, with Reset Toolbar's
/// list to take out and the photo not zoomed past Fit.
pub(crate) fn everything() -> State {
    let mut state = State {
        tabs: actions::first_tabs(5),
        zoomed: false,
        ..crate::testing::actions::everything()
    };
    state.can.set(ActionId::RESET_TOOLBAR, true);
    state
}

/// Every item in `entries`, its submenus' included.
pub(crate) fn items(entries: &[popup::Entry]) -> Vec<&popup::Item> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            popup::Entry::Item(item) => vec![item],
            popup::Entry::Submenu(submenu) => items(&submenu.entries),
            popup::Entry::Separator | popup::Entry::Heading(_) | popup::Entry::Group(_) => {
                Vec::new()
            }
        })
        .collect()
}

/// Each entry of `menu` as (id, enabled, key shown), a line as `-`.
pub(crate) fn lines(menu: &popup::Request) -> Vec<(String, bool, bool)> {
    menu.entries
        .iter()
        .map(|entry| match entry {
            popup::Entry::Item(item) => (item.id.clone(), item.enabled, item.shortcut.is_some()),
            popup::Entry::Separator => ("-".into(), true, false),
            popup::Entry::Heading(text) | popup::Entry::Group(text) => (text.clone(), false, false),
            popup::Entry::Submenu(submenu) => (submenu.id.clone(), true, false),
        })
        .collect()
}

/// One line of a menu as a test reads it: its words, whether enabled, its check mark,
/// its key and its tip.
pub(crate) type Line = (String, bool, Option<bool>, Option<String>, Option<String>);

/// The lines of `entries`, a submenu by its words and a line as `—`.
pub(crate) fn guide_lines(entries: &[popup::Entry]) -> Vec<Line> {
    (entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => (
                item.text.clone(),
                item.enabled,
                item.checked,
                item.shortcut.clone(),
                item.tip.clone(),
            ),
            popup::Entry::Submenu(submenu) => (submenu.text.clone(), true, None, None, None),
            popup::Entry::Separator | popup::Entry::Heading(_) | popup::Entry::Group(_) => {
                ("—".to_owned(), false, None, None, None)
            }
        })
        .collect()
}
