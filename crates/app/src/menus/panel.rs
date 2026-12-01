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
//! bar's menu with its Add Tool ▸ ([`tab_bar`], [`add_tool`]).

use apertrust_ui::i18n::Args;
use apertrust_ui::{popup, translator};
use eframe::egui::{self, Rect};

use super::ADDED;
use super::bar::{
    Lists, Steps, TOOLS_PANEL_POSITION, WORKSPACE, WorkspaceItem, action_item, drawn,
};
use super::context::{Place, Target, context, name};
use crate::actions::{ActionId, Keymap, Registry, State};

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
    registry: &Registry,
    keymap: &Keymap,
    state: &State,
) -> Vec<popup::Entry> {
    let place = Place::Open(apertrust_tools::Place::Options);
    context(
        ctx,
        place,
        &Target::Tool(tool),
        registry,
        keymap,
        state,
        Rect::NOTHING,
    )
    .entries
}

/// A tab shown, as ⋯'s Move Tool to Tab ▸ and Show Tool in Tab ▸ list it: its name in the
/// interface's language, and whether it takes a tool, every tab but one still to come
/// (`layout::Workspace::receiving`).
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
    registry: &Registry,
    keymap: &Keymap,
    state: &State,
    tabs: &[TabItem],
) -> Vec<popup::Entry> {
    let Some(placing) = state.section else {
        return Vec::new();
    };
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let item = |id: ActionId| action_item(id, registry, keymap, state, &steps, os, &tr);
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
        pin.text = tr.text(registry.section_words(ActionId::SECTION_PIN, placing));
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
/// ([`add_tool`]); then Position ▸, View › Tools Panel Position's items, the one in use
/// checked. The tab bar's menu's other items join them with that menu.
pub fn tools_panel(
    ctx: &egui::Context,
    registry: &Registry,
    keymap: &Keymap,
    state: &State,
    tip: Option<&str>,
    workspaces: &[WorkspaceItem],
    add: Option<popup::Entry>,
) -> Vec<popup::Entry> {
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let find = action_item(
        ActionId::FIND_TOOL,
        registry,
        keymap,
        state,
        &steps,
        os,
        &tr,
    );
    let item = action_item(
        ActionId::SHOW_HIDDEN_TOOLS,
        registry,
        keymap,
        state,
        &steps,
        os,
        &tr,
    );
    let item = item.map(|item| match tip {
        Some(tip) => item.tip(tip),
        None => item,
    });
    let lists = Lists {
        recents: &[],
        workspaces,
    };
    let workspace = drawn(&WORKSPACE, os, registry, keymap, state, lists, &steps, &tr);
    let position = drawn(
        &TOOLS_PANEL_POSITION,
        os,
        registry,
        keymap,
        state,
        lists,
        &steps,
        &tr,
    );
    let position = popup::Submenu::new(
        "tools-panel-position",
        tr.text("tools-panel-position"),
        position.entries,
    );
    let entries = find.into_iter().chain(item).map(Into::into);
    let entries = entries.chain([workspace.into()]).chain(add);
    entries.chain([position.into()]).collect()
}

/// One tool Add Tool ▸ lists (decision 96): its id, its name in the interface's language,
/// and where it is, the name of the tab holding it, or Hidden.
pub struct AddTool {
    pub tool: &'static str,
    pub name: String,
    pub place: String,
}

/// Add Tool ▸, the tab bar's menu's, in the Tools panel's ⋮ too (decision 96), adding to
/// the tab shown at `tab`: `tools` as `layout::Workspace::addable` lists them, under a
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
    let tool = crate::layout::known()
        .into_iter()
        .find(|known| *known == tool)?;
    Some((tab, tool))
}

/// The tab bar's menu (decision 96; [`Place::TabBar`]), hung from `anchor`: `add`, its Add
/// Tool ▸ ([`add_tool`]). Find Tool…, Show Hidden Tools, Workspace ▸, Reset Tab and
/// Processing Order join it later, as ⋮ holds the first three already.
pub fn tab_bar(ctx: &egui::Context, add: popup::Entry, anchor: Rect) -> popup::Request {
    let tr = translator(ctx);
    let name = name(Place::TabBar, &Target::App, &tr);
    popup::Request::pull_down(anchor, name, vec![add])
}
