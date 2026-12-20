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

//! A tool's context menu items and toolbar items, each one of its actions, as data, and
//! the menus' places and sections they go in.

use serde::{Deserialize, Serialize};

use super::DefinitionError;
#[cfg(doc)]
use super::End;

/// A context menu tools add items to (decision 91; `docs/gui.md`, Context menus). The
/// list is closed: the app's other places, as the surround's, hold the app's items alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Place {
    /// The photo in the Viewer.
    Photo,
    /// A thumbnail: a cell of the Browser, or a thumbnail in the Viewer's Photo layout while it
    /// shows several photos.
    Thumbnail,
    /// The tool's own options, ⋯, in its own section only.
    Options,
}

impl Place {
    /// The most items one tool or utility adds here: two in the photo's and a thumbnail's
    /// menus, four in ⋯.
    pub const fn most(self) -> usize {
        match self {
            Place::Photo | Place::Thumbnail => 2,
            Place::Options => 4,
        }
    }
}

/// Where an item stands in a context menu (decision 91): the menu lists its items by
/// section, lowest first, then by [`MenuItem::order`] within one, a line wherever the
/// section changes. The app's items and the tools' take the same sections, so a tool's
/// Reset sits in Edit's whoever adds the rest of it.
///
/// The named sections are 1000 apart, and a tool may take one of its own value: a new
/// section goes between two existing ones, the gaps leaving room to insert without
/// renumbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Section(pub u32);

impl Section {
    /// What changes the edit: Reset, and Copy Edit and Apply Edit once built.
    pub const EDIT: Section = Section(1000);
    /// What writes the photo out: Export….
    pub const EXPORT: Section = Section(2000);
    /// How the photo is shown: Background ▸.
    pub const VIEW: Section = Section(3000);
    /// The edit's history.
    pub const HISTORY: Section = Section(4000);
    /// Items about the panel's layout, which always come last; nothing is in it yet.
    pub const LAYOUT: Section = Section(9000);
}

/// One item of a context menu, a tool's, a utility's or the app's: an action or a
/// submenu of actions, at a place, where its section and order put it. Every action is
/// one of the app's registry, which builds the menu and runs it; the tool runs no code
/// there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItem {
    pub place: Place,
    /// A tool's or a utility's from [`Section::EDIT`] up to, not including,
    /// [`Section::LAYOUT`] ([`check_section`]); the app's anywhere.
    pub section: Section,
    /// Its place within its section, lowest first, every item's in a place's section its
    /// own, the app's included. Orders go 100 apart (100, 200, 300…): a new item goes
    /// between two existing ones, the gaps leaving room to insert without renumbering. In
    /// `EDIT`, 100 is Reset's, so a tool's there take 200 or more.
    pub order: u32,
    pub entry: MenuEntry,
}

/// What a context menu item holds: an action, or a submenu of actions, one level deep.
///
/// An action is a tool's own, an [`End::Action`]'s id, which
/// the app's registry holds as `tool-<tool>-<action>`; a utility's or the app's, the
/// registry action's id, as History's Reset is `reset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEntry {
    Action(&'static str),
    /// Its title, a message id, and its actions, from one up to [`MOST_IN_SUBMENU`], each
    /// once, in order. It counts as one item towards its place's limit.
    Submenu {
        title: &'static str,
        actions: &'static [&'static str],
    },
}

impl MenuEntry {
    /// The actions it names: its own, or the submenu's, in order.
    pub fn actions(&self) -> &[&'static str] {
        match self {
            MenuEntry::Action(action) => std::slice::from_ref(action),
            MenuEntry::Submenu { actions, .. } => actions,
        }
    }

    /// What names it in an error: its action, or the submenu's title.
    pub fn name(&self) -> &'static str {
        match self {
            MenuEntry::Action(action) => action,
            MenuEntry::Submenu { title, .. } => title,
        }
    }
}

/// The most actions a context menu's submenu holds.
pub const MOST_IN_SUBMENU: usize = 8;

/// Whether `items`, one tool's or one utility's, hold together: no action listed twice in
/// a place, a submenu's included, each submenu holding one to [`MOST_IN_SUBMENU`] actions,
/// and no place holding more items than it takes ([`Place::most`]), a submenu one.
pub fn check_menus(items: &[MenuItem]) -> Result<(), DefinitionError> {
    for (i, item) in items.iter().enumerate() {
        let actions = item.entry.actions();
        if let MenuEntry::Submenu { title, .. } = item.entry
            && !(1..=MOST_IN_SUBMENU).contains(&actions.len())
        {
            return Err(DefinitionError::SubmenuItems(title));
        }
        // Its actions at its place, whatever its section and order.
        let earlier = items[..i].iter().filter(|other| other.place == item.place);
        let earlier: Vec<&str> = earlier
            .flat_map(|other| other.entry.actions())
            .copied()
            .collect();
        for (j, action) in actions.iter().enumerate() {
            if earlier.contains(action) || actions[..j].contains(action) {
                return Err(DefinitionError::DuplicateMenuItem(action));
            }
        }
    }
    for place in [Place::Photo, Place::Thumbnail, Place::Options] {
        let held = items.iter().filter(|item| item.place == place).count();
        if held > place.most() {
            return Err(DefinitionError::MenuItems(place));
        }
    }
    Ok(())
}

/// Whether a tool's or a utility's item stands where they may (decision 91): in a section
/// from [`Section::EDIT`] up to, not including, [`Section::LAYOUT`], the rest being the
/// app's, and in `EDIT` at order 200 or more, after Reset. The app's own items are exempt,
/// and so is History's Reset, at `EDIT`, 100.
pub fn check_section(item: &MenuItem) -> Result<(), DefinitionError> {
    if !(Section::EDIT..Section::LAYOUT).contains(&item.section) {
        return Err(DefinitionError::MenuSection(item.entry.name()));
    }
    if item.section == Section::EDIT && item.order < 200 {
        return Err(DefinitionError::MenuOrder(item.entry.name()));
    }
    Ok(())
}

/// An action a tool offers for the Toolbar (decision 92; `docs/gui.md`, Customising the
/// Toolbar): a candidate the app lists, on the toolbar only where a person places it. The
/// app runs it as it runs the action from a menu; the tool runs no code there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolbarItem {
    /// A processing tool's own action as its menu items name it, an [`End::Action`]'s id,
    /// as Orientation's `rotate_90_anticlockwise`, which the app's registry
    /// holds as `tool-<tool>-<action>`; a utility's, the registry action it names, as
    /// History's `undo`.
    pub action: &'static str,
    /// One of `apertrust-ui`'s icons by its name, as `export`; none for an icon-faced
    /// [`End::Action`]'s action, which takes its button's icon.
    pub icon: Option<&'static str>,
}

/// The most items a processing tool offers for the Toolbar (decision 92). A utility's have
/// no limit, as History offers the edit's six.
pub const MOST_ON_TOOLBAR: usize = 2;

/// Whether `items`, one tool's toolbar items, hold together: no action empty or offered
/// twice, none with no icon but the actions of `buttons`, its icon-faced [`End::Action`]s',
/// which take their buttons' (none for a utility), and no more items than `most`, a
/// processing tool's [`MOST_ON_TOOLBAR`], where there is a limit.
pub fn check_toolbar(
    items: &[ToolbarItem],
    most: Option<usize>,
    buttons: &[&str],
) -> Result<(), DefinitionError> {
    for (i, item) in items.iter().enumerate() {
        if item.action.is_empty() {
            return Err(DefinitionError::UnknownToolbarAction(item.action));
        }
        if items[..i].iter().any(|other| other.action == item.action) {
            return Err(DefinitionError::DuplicateToolbarItem(item.action));
        }
        if item.icon.is_none() && !buttons.contains(&item.action) {
            return Err(DefinitionError::ToolbarIcon(item.action));
        }
    }
    if most.is_some_and(|most| items.len() > most) {
        return Err(DefinitionError::ToolbarItems);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
