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

//! The Tools panel's menus (decisions 93 and 96): a tool's ⋯ ([`options`]) with the
//! layout's items ([`layout_items`]), the Tools panel's ⋮ ([`tools_panel`]), and the tab
//! bar's menu with its Add Tool ▸ and its Expand All Tools and Collapse All Tools
//! ([`tab_bar`], [`add_tool`], [`all_tools`]).

use apertrust_ui::i18n::Args;
use apertrust_ui::{popup, translator};
use eframe::egui::{self, Rect};

use super::ADDED;
use super::bar::{
    Lists, Steps, TOOLS_PANEL_POSITION, WORKSPACE, WorkspaceItem, about, action_item, drawn,
};
use super::context::{Place, Target, context, name};
use crate::actions::{ALL_CLOSED, ALL_OPEN, ActionId, Bound, State};

/// The entries of `tool`'s ⋯, its header's options (decisions 91 and 93): the app's editing
/// items first, Reset where it has ↺, then Copy Settings and Paste Settings on a processing
/// tool ([`APP_ITEMS`](super::context::APP_ITEMS)), and the items it declares at
/// `Place::Options` after them, each its registry action's, built as [`context()`] builds
/// every menu, enabled from `state`, an item that cannot run drawn disabled with its tip,
/// each saying in its tip what it does where the registry words it
/// ([`crate::actions::options_tip`]). Reset is enabled as ↺ is by the header
/// (`tool_panel::header::header`). None for a utility with no ↺ that declares none; the
/// shell adds the layout's items after them ([`layout_items`]).
pub fn options(
    ctx: &egui::Context,
    tool: &'static str,
    bound: Bound<'_>,
    state: &State,
) -> Vec<popup::Entry> {
    let place = Place::Open(apertrust_tools::Place::Options);
    context(ctx, place, &Target::Tool(tool), bound, state, Rect::NOTHING).entries
}

/// The registry action of `tool`'s header button or toolbar item `item`: a utility's, the
/// action it names; a processing tool's own, `tool-<tool>-<action>` (decision 91).
pub fn declared_action(
    registry: &crate::actions::Registry,
    tool: &str,
    item: &apertrust_tools::ToolbarItem,
) -> Option<ActionId> {
    let own = crate::actions::tool_action(tool, item.action);
    let found = registry
        .named(item.action)
        .or_else(|| registry.named(own.0));
    found.map(|action| action.id)
}

/// The header buttons `definition` declares (`ToolDefinition::header`), one popup item
/// each, by the action's id: its words, enabled as the action's item in ⋯ is, from the same
/// `state`, and where it cannot run, the tip ⋯'s item gives
/// ([`crate::actions::options_tip`]). An item whose action the registry lacks is left out.
pub fn header_buttons(
    ctx: &egui::Context,
    definition: &apertrust_tools::ToolDefinition,
    bound: Bound<'_>,
    state: &State,
) -> Vec<popup::Item> {
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let button = |declared: &apertrust_tools::ToolbarItem| {
        let id = declared_action(bound.registry, definition.id, declared)?;
        let item = action_item(id, bound, state, &steps, os, &tr)?;
        let tip =
            crate::actions::options_tip(id, state).filter(|_| !item.enabled && item.tip.is_none());
        Some(match tip {
            Some(tip) => item.tip(crate::menus::tip_words(tip, &tr)),
            None => item,
        })
    };
    definition.header.iter().filter_map(button).collect()
}

/// A tab shown, as ⋯'s Move Tool to Tab ▸ and Show Tool in Tab ▸ list it: its name in the
/// interface's language, and whether it takes a tool, every tab but one still to come
/// (`workspaces::Workspace::receiving`).
pub struct TabItem {
    pub name: String,
    pub enabled: bool,
}

/// The layout's items in `tool`'s ⋯ (decisions 83 and 96), last, after its own: where
/// `state.section` says it is in a tab, Pin Tool, or Unpin Tool where it is pinned, Move
/// Tool Up and Move Tool Down, Move Tool to Tab ▸ with each of `tabs` by name and Remove
/// Tool; where it is hidden, Show Tool in Tab ▸ alone. Each item is its registry action's,
/// enabled as it can run: Move Tool Up is disabled first in its list, the pinned one or
/// the scrolling one, and Move Tool Down last, each saying so; a tab is disabled where it
/// holds the tool or takes none, the latter saying it comes in a later version; Remove
/// Tool says what it does, and for Export, which every workspace keeps, why it cannot.
/// None where the tool has no place in the workspace.
pub fn layout_items(
    ctx: &egui::Context,
    tool: &str,
    bound: Bound<'_>,
    state: &State,
    tabs: &[TabItem],
) -> Vec<popup::Entry> {
    let Some(placing) = state.section else {
        return Vec::new();
    };
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let item = |id: ActionId| action_item(id, bound, state, &steps, os, &tr);
    let to_tab = |(i, tab): (usize, &TabItem)| {
        let mut item = item(*ActionId::SECTION_MOVE_TO_TAB.get(i)?)?;
        item.text = tab.name.clone();
        if !tab.enabled {
            let mut args = Args::new();
            args.set("tab", tab.name.as_str());
            item = item.tip(tr.text_with("panel-tab-later", Some(&args)));
        }
        Some(popup::Entry::from(item))
    };
    let tabs: Vec<popup::Entry> = tabs.iter().enumerate().filter_map(to_tab).collect();
    let title = if placing.hidden {
        "menu-section-show-in-tab"
    } else {
        "menu-section-move-to-tab"
    };
    let submenu = popup::Submenu::new(title, tr.text(title), tabs).into();
    if placing.hidden {
        return vec![submenu];
    }
    let mut entries = Vec::new();
    if let Some(mut pin) = item(ActionId::SECTION_PIN) {
        pin.text = tr.menu_text(bound.registry.section_words(ActionId::SECTION_PIN, placing));
        entries.push(pin.into());
    }
    // Move Tool Up and Move Tool Down, each disabled at its end of the tool's list, saying so.
    let list = if placing.pinned { "pinned" } else { "other" };
    let ends = [
        (
            ActionId::SECTION_MOVE_UP,
            placing.up,
            "section-move-up-first",
        ),
        (
            ActionId::SECTION_MOVE_DOWN,
            placing.down,
            "section-move-down-last",
        ),
    ];
    for (id, can, why) in ends {
        let Some(mut moves) = item(id) else {
            continue;
        };
        if !can {
            let mut args = Args::new();
            args.set("tool", crate::tool_panel::tool_title(&tr, tool));
            args.set("list", list);
            moves = moves.tip(tr.text_with(why, Some(&args)));
        }
        entries.push(moves.into());
    }
    entries.push(submenu);
    if let Some(hide) = item(ActionId::SECTION_HIDE) {
        let tip = if placing.removable {
            let mut args = Args::new();
            args.set("tool", crate::tool_panel::tool_title(&tr, tool));
            tr.text_with("section-hide-tip", Some(&args))
        } else {
            tr.text("section-hide-export")
        };
        entries.push(hide.tip(tip).into());
    }
    entries
}

/// The app's items first in the Tools panel's ⋮ (decision 96), before the tab bar's own:
/// Find Tool…, with its keys, and Show Hidden Tools, as the menu button's menu draws an
/// item ([`shown`](super::bar::shown)), Show Hidden Tools' tip `tip` where the dot on ⋮ or
/// `--conf` says why ("Hidden tools change this photo: Exposure"); then Workspace ▸, View ›
/// Workspace's submenu with `workspaces`, the one shown checked, each item its
/// `workspace-<id>`, so a choice runs as the menu's does ([`chosen`](super::chosen)); then
/// `add`, the tab bar's menu's Add Tool ▸ for the tab shown where it takes a tool
/// ([`add_tool`]), then its Expand All Tools and Collapse All Tools ([`all_tools`]); then
/// Position ▸, View › Tools Panel Position's items, the one in use
/// checked. The tab bar's menu's other items join them with that menu.
pub fn tools_panel(
    ctx: &egui::Context,
    bound: Bound<'_>,
    state: &State,
    tip: Option<&str>,
    workspaces: &[WorkspaceItem],
    add: Option<popup::Entry>,
) -> Vec<popup::Entry> {
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let find = action_item(ActionId::FIND_TOOL, bound, state, &steps, os, &tr);
    let item = action_item(ActionId::SHOW_HIDDEN_TOOLS, bound, state, &steps, os, &tr);
    let item = item.map(|item| match tip {
        Some(tip) => item.tip(tip),
        None => item,
    });
    let lists = Lists {
        recents: &[],
        workspaces,
        tabs: &[],
    };
    let workspace = drawn(&WORKSPACE, os, bound, state, lists, &steps, &tr);
    let position = drawn(&TOOLS_PANEL_POSITION, os, bound, state, lists, &steps, &tr);
    let position = popup::Submenu::new(
        "tools-panel-position",
        tr.text("tools-panel-position"),
        position.entries,
    );
    let entries = find.into_iter().chain(item).map(Into::into);
    let entries = entries.chain([workspace.into()]).chain(add);
    let all = all_tools(ctx, bound, state, None, Every::default());
    entries.chain(all).chain([position.into()]).collect()
}

/// One tool Add Tool ▸ lists (decision 96): its id, its name in the interface's language,
/// and where it is, the name of the tab holding it, or Hidden.
pub struct AddTool {
    pub tool: &'static str,
    pub name: String,
    pub place: String,
}

/// Add Tool ▸, the tab bar's menu's, in the Tools panel's ⋮ too (decision 96), adding to
/// the tab shown at `tab`: `tools` as `workspaces::Workspace::addable` lists them, under a
/// heading, drawn in `text_secondary`, wherever their place changes, the tab holding them
/// or Hidden. Each item runs `section-move-to-tab-<tab + 1>` on its tool, as its ⋯'s Move
/// Tool to Tab ▸ or Show Tool in Tab ▸ does, its id saying both ([`tool_added`]). With
/// nothing to list, an item drawn disabled, saying why.
pub fn add_tool(ctx: &egui::Context, tab: usize, tools: &[AddTool]) -> popup::Entry {
    let tr = translator(ctx);
    let title = "tab-add-tool";
    let action = ActionId::SECTION_MOVE_TO_TAB.get(tab).map(|id| id.0);
    let (Some(action), false) = (action, tools.is_empty()) else {
        let item = popup::Item::new(title, tr.text(title)).enabled(false);
        return item.tip(tr.text("tab-add-tool-none")).into();
    };
    let mut entries = Vec::new();
    let mut place = None;
    for tool in tools {
        if place != Some(&tool.place) {
            entries.push(popup::Entry::Heading(tool.place.clone()));
            place = Some(&tool.place);
        }
        let id = format!("{action}{ADDED}{}", tool.tool);
        entries.push(popup::Item::new(id, tool.name.as_str()).into());
    }
    popup::Submenu::new(title, tr.text(title), entries).into()
}

/// The tab, by its place among the tabs shown, and the tool of the Add Tool ▸ item `id`
/// ([`add_tool`]); none for any other item.
pub fn tool_added(id: &str) -> Option<(usize, &'static str)> {
    let (action, tool) = id.split_once(ADDED)?;
    let tab = (ActionId::SECTION_MOVE_TO_TAB.iter()).position(|id| id.0 == action)?;
    let tool = crate::workspaces::known()
        .into_iter()
        .find(|known| *known == tool)?;
    Some((tab, tool))
}

/// Whether every tool of a tab has its section open, or closed: what Expand All Tools and
/// Collapse All Tools have nothing to do with ([`all_tools`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Every {
    pub open: bool,
    pub closed: bool,
}

/// Expand All Tools and Collapse All Tools (decision 96), the tab bar's menu's after Add Tool
/// ▸ and ⋮'s. For the tab shown, `tab` none, they are the registry's items, enabled as
/// `state` says; for the tab `tab` a menu opened on a tab's icon is for, by its place among
/// the tabs shown and a tab past them the Hidden tab, each item's id is its action's and the
/// tab's ([`tab_all`]), enabled and saying why not as `every` tells.
pub fn all_tools(
    ctx: &egui::Context,
    bound: Bound<'_>,
    state: &State,
    tab: Option<usize>,
    every: Every,
) -> Vec<popup::Entry> {
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let items = [
        (ActionId::EXPAND_ALL_TOOLS, every.open, ALL_OPEN),
        (ActionId::COLLAPSE_ALL_TOOLS, every.closed, ALL_CLOSED),
    ];
    let item = |(id, nothing, why): (ActionId, bool, &str)| {
        let mut item = action_item(id, bound, state, &steps, os, &tr)?;
        if let Some(tab) = tab {
            item.id = format!("{}{ADDED}{tab}", id.0);
            item.enabled = !nothing;
            item.tip = if nothing {
                Some(tr.text(why))
            } else {
                about(id).map(|about| tr.text(about))
            };
        }
        Some(popup::Entry::from(item))
    };
    items.into_iter().filter_map(item).collect()
}

/// Whether the item `id` of [`all_tools`] opens the sections, else closes them, and the tab
/// it was opened on, none for the tab shown; none for any other item.
pub fn tab_all(id: &str) -> Option<(bool, Option<usize>)> {
    let (action, tab) = match id.split_once(ADDED) {
        Some((action, tab)) => (action, Some(tab.parse().ok()?)),
        None => (id, None),
    };
    let open = match action {
        _ if action == ActionId::EXPAND_ALL_TOOLS.0 => true,
        _ if action == ActionId::COLLAPSE_ALL_TOOLS.0 => false,
        _ => return None,
    };
    Some((open, tab))
}

/// The tab bar's menu (decision 96; [`Place::TabBar`]), hung from `anchor`: `add`, its Add
/// Tool ▸ ([`add_tool`]) where the tab takes a tool, a line where it holds both, then `all`,
/// its Expand All Tools and Collapse All Tools ([`all_tools`]). Find Tool…, Show Hidden
/// Tools, Workspace ▸, Reset Tab and Processing Order join it later, as ⋮ holds the first
/// three already.
pub fn tab_bar(
    ctx: &egui::Context,
    add: Option<popup::Entry>,
    all: Vec<popup::Entry>,
    anchor: Rect,
) -> popup::Request {
    let tr = translator(ctx);
    let name = name(Place::TabBar, &Target::App, &tr);
    let line = add.is_some() && !all.is_empty();
    let entries = add
        .into_iter()
        .chain(line.then_some(popup::Entry::Separator));
    popup::Request::pull_down(anchor, name, entries.chain(all).collect())
}

#[cfg(test)]
mod tests;
