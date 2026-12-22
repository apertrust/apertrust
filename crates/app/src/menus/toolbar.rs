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

//! The Toolbar's menus (decision 92): an action's list, which a chevron beside its button
//! opens, Clipping warnings' of independent toggles ([`ACTION_LISTS`]), Guides', its types
//! and Flip ▸, and what » holds for it ([`guides_list`], [`guides_folded`]), Auto adjust's,
//! whose items are tools, not actions ([`auto_adjust_checks`], [`auto_adjust_folded`]), and
//! the viewer bar's Overlays list built beside them ([`overlays_list`]); the toolbar menu a
//! right-click on any item or the empty areas opens ([`toolbar_items`]); and the customise
//! mode's menu with its Add ▸ ([`customise`]).

use apertrust_tools::ProcessingTool;
use apertrust_ui::{Translator, popup};
use eframe::egui::{Rect, os::OperatingSystem};

use super::ADDED;
use super::bar::{
    Entry, GUIDE_TYPES, GUIDES, GUIDES_FLIP, Lists, Menu, Role, Steps, action_item, drawn,
};
use crate::actions::{ActionId, Bound, Platforms, State};
use crate::auto_adjust;

/// What Guides' list holds (decision 92): darktable's types, a line, then Flip ▸: View ›
/// Guides' items but Guides itself, which the button's click is.
static GUIDES_LIST: Menu = Menu {
    title: "menu-guides",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[GUIDE_TYPES, &[Entry::Submenu(&GUIDES_FLIP)]],
};

/// Every registry action `menu` holds, its submenus' too, in order: the ids Guides'
/// list or its submenu under » may answer with.
pub fn held(menu: &'static Menu) -> Vec<ActionId> {
    let entries = menu.groups.iter().flat_map(|group| group.iter());
    entries
        .flat_map(|entry| match entry {
            Entry::Action(id, _) => vec![*id],
            Entry::Submenu(inner) => held(inner),
            Entry::System(_) | Entry::Recents | Entry::Workspaces | Entry::PanelTabs => Vec::new(),
        })
        .collect()
}

/// A Toolbar action's list (`docs/gui.md`, An action's own list), declared as data: the
/// registry actions a chevron beside its button lists, each an item with a check, and its
/// chevron's name, a message id.
pub struct ActionList {
    pub action: ActionId,
    pub items: &'static [ActionId],
    pub name: &'static str,
}

/// The Toolbar's actions with a list beside their button: Clipping warnings' alone, each
/// overlay on or off alone.
pub static ACTION_LISTS: [ActionList; 1] = [ActionList {
    action: ActionId::CLIPPING,
    items: &[
        ActionId::CLIPPING_HIGHLIGHTS,
        ActionId::CLIPPING_SHADOWS,
        ActionId::CLIPPING_GAMUT,
    ],
    name: "toolbar-clipping-options",
}];

/// The list beside the Toolbar's item `id`, if it has one.
pub fn action_list(id: &str) -> Option<&'static ActionList> {
    ACTION_LISTS.iter().find(|list| list.action.0 == id)
}

/// `list`'s entries, each its registry action's item with its check and its keys, as the
/// menus draw them ([`action_item`]).
pub fn list_entries(
    list: &ActionList,
    os: OperatingSystem,
    bound: Bound<'_>,
    state: &State,
    tr: &Translator,
) -> Vec<popup::Entry> {
    let steps = Steps::default();
    (list.items.iter())
        .filter_map(|id| action_item(*id, bound, state, &steps, os, tr))
        .map(Into::into)
        .collect()
}

/// Auto adjust's list (decision 143; `docs/gui.md`, Auto adjust): a check item for each of
/// `tools`, which the app hands in in the pipeline's order, named by its title, checked
/// unless `skipped` holds it, and the ids the items answer with, each its tool's. The
/// chevron's list holds them as they are; under » they follow the action itself
/// ([`auto_adjust_folded`]).
pub fn auto_adjust_checks(
    tools: &[&'static dyn ProcessingTool],
    skipped: &[String],
    tr: &Translator,
) -> (Vec<popup::Entry>, Vec<&'static str>) {
    let ids: Vec<&'static str> = tools.iter().map(|tool| tool.definition().tool.id).collect();
    let checks = ids.iter().map(|id| {
        let title = crate::tool_panel::tool_title(tr, id);
        popup::Item::new(*id, title).checked(auto_adjust::checked(skipped, id))
    });
    (checks.map(popup::Entry::from).collect(), ids)
}

/// What » holds for Auto adjust: the action itself, as the menus draw it, a line, then
/// its list's items, `checks` ([`auto_adjust_checks`]).
pub fn auto_adjust_folded(
    checks: &[popup::Entry],
    os: OperatingSystem,
    bound: Bound<'_>,
    state: &State,
    tr: &Translator,
) -> Vec<popup::Entry> {
    let steps = Steps::default();
    let face = action_item(ActionId::AUTO_ADJUST, bound, state, &steps, os, tr);
    let mut entries: Vec<popup::Entry> = face.into_iter().map(Into::into).collect();
    entries.push(popup::Entry::Separator);
    entries.extend(checks.iter().cloned());
    entries
}

/// A line of the viewer bar's Overlays list (decision 133; `docs/gui.md`, Overlays), declared
/// as data beside the Toolbar's lists: each overlay is its action's item, its parts and
/// settings under it indented.
pub enum OverlayLine {
    /// The registry action's item, with its check and its keys, its words indented
    /// `indent` levels.
    Item(ActionId, u8),
    /// A setting's choices, each a registry action of one of a set: a submenu indented
    /// `indent` levels, its words `message` naming the choice in use as `variable`.
    Choice {
        message: &'static str,
        variable: &'static str,
        items: &'static [ActionId],
        indent: u8,
    },
    /// A line between two overlays.
    Separator,
}

/// The Overlays list's lines: Guides first, used most, with its type and flip under it;
/// then Clipping warnings, all three overlays at once, with each alone under it.
pub static OVERLAYS_LIST: [OverlayLine; 8] = [
    OverlayLine::Item(ActionId::GUIDES, 0),
    OverlayLine::Choice {
        message: "overlays-type",
        variable: "type",
        items: &ActionId::GUIDE_TYPES,
        indent: 1,
    },
    OverlayLine::Choice {
        message: "overlays-flip",
        variable: "flip",
        items: &ActionId::GUIDE_FLIPS,
        indent: 1,
    },
    OverlayLine::Separator,
    OverlayLine::Item(ActionId::CLIPPING, 0),
    OverlayLine::Item(ActionId::CLIPPING_HIGHLIGHTS, 1),
    OverlayLine::Item(ActionId::CLIPPING_SHADOWS, 1),
    OverlayLine::Item(ActionId::CLIPPING_GAMUT, 1),
];

/// The viewer bar's Overlays list ([`OVERLAYS_LIST`]): its entries, each item its registry
/// action's as the menus draw it ([`action_item`]), a choice's words naming the one in
/// use; and the id of every item it holds, at any level, which the bar reports a choice by.
pub fn overlays_list(
    bound: Bound<'_>,
    state: &State,
    os: OperatingSystem,
    tr: &Translator,
) -> (Vec<popup::Entry>, Vec<&'static str>) {
    let steps = Steps::default();
    let item = |id: ActionId, indent: u8| -> Option<popup::Item> {
        action_item(id, bound, state, &steps, os, tr).map(|item| item.indented(indent))
    };
    let (mut entries, mut ids) = (Vec::new(), Vec::new());
    for line in &OVERLAYS_LIST {
        match line {
            OverlayLine::Item(id, indent) => {
                entries.extend(item(*id, *indent).map(popup::Entry::from));
                ids.push(id.0);
            }
            OverlayLine::Choice {
                message,
                variable,
                items,
                indent,
            } => {
                let chosen = items.iter().find_map(|id| {
                    let action = bound.registry.action(*id)?;
                    action.checked(state)?.then(|| tr.menu_text(action.message))
                });
                let mut args = apertrust_ui::i18n::Args::new();
                args.set(*variable, chosen.unwrap_or_default());
                let words = tr.text_with(message, Some(&args));
                let choices = items.iter().filter_map(|id| item(*id, 0));
                let choices = choices.map(popup::Entry::from).collect();
                let submenu = popup::Submenu::new(*message, words, choices);
                entries.push(submenu.indented(*indent).into());
                ids.extend(items.iter().map(|id| id.0));
            }
            OverlayLine::Separator => entries.push(popup::Entry::Separator),
        }
    }
    (entries, ids)
}

/// Guides' list (decision 92; `docs/gui.md`, An action's own list): its types, the one in
/// use checked, a line, then Flip ▸, as the menus draw them with their keys ([`drawn`]),
/// and the ids its items answer with, the flips' too.
pub fn guides_list(
    os: OperatingSystem,
    bound: Bound<'_>,
    state: &State,
    tr: &Translator,
) -> (Vec<popup::Entry>, Vec<&'static str>) {
    let (lists, steps) = (Lists::default(), Steps::default());
    let entries = drawn(&GUIDES_LIST, os, bound, state, lists, &steps, tr).entries;
    let ids = held(&GUIDES_LIST).into_iter().map(|id| id.0).collect();
    (entries, ids)
}

/// What » holds for Guides: View › Guides' items, the action itself first, a line, its types,
/// a line and Flip ▸, with their keys ([`drawn`]), and the ids they answer with.
pub fn guides_folded(
    os: OperatingSystem,
    bound: Bound<'_>,
    state: &State,
    tr: &Translator,
) -> (Vec<popup::Entry>, Vec<&'static str>) {
    let (lists, steps) = (Lists::default(), Steps::default());
    let entries = drawn(&GUIDES, os, bound, state, lists, &steps, tr).entries;
    let ids = held(&GUIDES).into_iter().map(|id| id.0).collect();
    (entries, ids)
}

/// The customise menu's Add ▸, its id, and what its items' ids start with before the item
/// they add ([`customise`], [`toolbar_added`]).
pub const TOOLBAR_ADD: &str = "toolbar-add";

/// The customise menu (decision 92; `docs/gui.md`, The customise mode), hung from `anchor`:
/// on an item, `state.toolbar_place`, Move Left, Move Right and Remove from Toolbar, a line;
/// then Add ▸, a line, Reset Toolbar, Toolbar Labels, checked while on, a line, and Done.
/// Every item is its registry action's, but Add ▸'s, each the mode's own id ([`add_entry`]);
/// none shows its keys, as context menus show none.
pub fn customise(
    bound: Bound<'_>,
    state: &State,
    os: OperatingSystem,
    tr: &Translator,
    placed: &[&str],
    anchor: Rect,
) -> popup::Request {
    let steps = Steps::default();
    let item = |id: ActionId| -> Option<popup::Entry> {
        let item = action_item(id, bound, state, &steps, os, tr)?;
        let item = popup::Item {
            shortcut: None,
            ..item
        };
        Some(item.into())
    };
    let mut entries: Vec<popup::Entry> = Vec::new();
    if state.toolbar_place.is_some() {
        let moves = [
            ActionId::TOOLBAR_MOVE_LEFT,
            ActionId::TOOLBAR_MOVE_RIGHT,
            ActionId::TOOLBAR_REMOVE,
        ];
        entries.extend(moves.into_iter().filter_map(item));
        entries.push(popup::Entry::Separator);
    }
    entries.push(add_entry(tr, placed));
    entries.push(popup::Entry::Separator);
    let rest = [ActionId::RESET_TOOLBAR, ActionId::TOOLBAR_LABELS];
    entries.extend(rest.into_iter().filter_map(item));
    entries.push(popup::Entry::Separator);
    entries.extend(item(ActionId::TOOLBAR_DONE));
    popup::Request::pull_down(anchor, tr.text("action-customise-toolbar"), entries)
}

/// Add ▸ (decision 92): what `placed`, the draft, does not hold of what can be placed, in
/// its order: the parts, a line, the app's own actions; a line, then a submenu for each tool
/// with an item not placed, titled by the tool's title; a line, then Space and Flexible
/// Space, always. A group left empty is left out with its line.
pub fn add_entry(tr: &Translator, placed: &[&str]) -> popup::Entry {
    use crate::toolbar::{self, Kind, Placeable};
    let open = |item: &&Placeable| item.kind == Kind::Spacing || !placed.contains(&item.id);
    let add = |item: &Placeable| -> popup::Entry {
        let id = format!("{TOOLBAR_ADD}{ADDED}{}", item.id);
        popup::Item::new(id, add_words(tr, item.id)).into()
    };
    let of = |kind: Kind| -> Vec<popup::Entry> {
        let items = toolbar::set().iter().filter(open);
        items.filter(|item| item.kind == kind).map(add).collect()
    };
    // A submenu per tool with an item left, in the set's order.
    let mut tools: Vec<&'static str> = Vec::new();
    for item in toolbar::set().iter().filter(open) {
        if let Kind::Tool(tool) = item.kind
            && !tools.contains(&tool)
        {
            tools.push(tool);
        }
    }
    let tools: Vec<popup::Entry> = (tools.into_iter())
        .map(|tool| {
            let id = format!("{TOOLBAR_ADD}{ADDED}tool-{tool}");
            let title = crate::tool_panel::tool_title(tr, tool);
            popup::Submenu::new(id, title, of(Kind::Tool(tool))).into()
        })
        .collect();
    let groups = [of(Kind::Part), of(Kind::App), tools, of(Kind::Spacing)];
    let mut entries: Vec<popup::Entry> = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !entries.is_empty() {
            entries.push(popup::Entry::Separator);
        }
        entries.extend(group);
    }
    popup::Submenu::new(TOOLBAR_ADD, tr.text("toolbar-add"), entries).into()
}

/// What Add ▸ calls the item `id`: a part or a spacing by its own words, Jobs Progress for
/// the jobs, since Jobs is View › Jobs's; an action by its message. Title case, as a menu's.
fn add_words(tr: &Translator, id: &str) -> String {
    words_with(tr, id, Translator::menu_text)
}

/// [`add_words`] in sentence case, as the screen readers hear it.
pub fn item_words(tr: &Translator, id: &str) -> String {
    words_with(tr, id, Translator::text)
}

fn words_with(tr: &Translator, id: &str, text: fn(&Translator, &str) -> String) -> String {
    match id {
        "jobs" => text(tr, "toolbar-jobs-progress"),
        "save-state" => text(tr, "toolbar-save-state"),
        "space" => text(tr, "toolbar-space"),
        "flexible-space" => text(tr, "toolbar-flexible-space"),
        id => crate::toolbar::words(id).map_or_else(|| id.to_owned(), |w| text(tr, w)),
    }
}

/// The item the Add ▸ item `id` adds ([`add_entry`]); none for any other item, or one
/// naming what cannot be placed.
pub fn toolbar_added(id: &str) -> Option<&'static str> {
    let (action, item) = id.split_once(ADDED)?;
    if action != TOOLBAR_ADD {
        return None;
    }
    let set = crate::toolbar::set().iter();
    set.map(|placed| placed.id).find(|placed| *placed == item)
}

/// The toolbar menu (decision 92), on a right-click anywhere on the Toolbar: Toolbar Labels,
/// checked while on, Customise Toolbar…, then Help, a line before it, opening the Guide's
/// page of the Toolbar (decision 97). Nothing in it changes the arrangement, which, Reset
/// Toolbar included, is the customise mode's alone. Each item is its registry action's;
/// none shows its keys, as context menus show none.
pub(super) fn toolbar_items(
    bound: Bound<'_>,
    state: &State,
    os: OperatingSystem,
    tr: &Translator,
) -> Vec<popup::Entry> {
    let steps = Steps::default();
    let item = |id: ActionId| {
        let item = action_item(id, bound, state, &steps, os, tr)?;
        Some(popup::Item {
            shortcut: None,
            ..item
        })
    };
    let items = [ActionId::TOOLBAR_LABELS, ActionId::CUSTOMISE_TOOLBAR];
    let mut entries = items.into_iter().filter_map(item).map(Into::into).collect();
    super::add_help(&mut entries, ActionId::HELP, bound, state, tr);
    entries
}

#[cfg(test)]
mod tests;
