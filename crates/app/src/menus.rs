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

//! The application menus (`docs/gui.md`, The menus and The menu bar; decision 39).
//!
//! One model, [`MENUS`](bar::MENUS): menus of groups that lines separate, each entry an
//! action of the registry by id, a submenu, one of the Mac's own items, Open Recent's list,
//! whose items are the recents the app hands in ([`Recent`]), or View › Workspace's, the
//! workspaces it hands in ([`WorkspaceItem`]; [`Lists`]), or View › Tools Panel Tab's, the
//! names of the workspace's tabs it hands in. It names actions as the Toolbar's
//! `TOOLBAR` does, so the registry still declares each action once: an item's words are its
//! action's message, Undo's and Redo's naming the step they would take back or put back and
//! the rating's and the labels' ending in the person's notes for them ([`words`]), its key
//! the keymap's first for the platform, and it is enabled exactly when its action can run
//! where it is ([`shown`](bar::shown)). Only actions the registry declares are placed,
//! drawn disabled until they are built; a later one joins the tree when the registry
//! declares it, and a menu with nothing to hold is left out, but for the Mac's Window and
//! Help menus, which AppKit fills (`docs/gui.md`, The menu bar).
//!
//! On the Mac the menus are the system's menu bar, built with muda once the window exists
//! ([`NativeMenus`]). Each frame the app hands it the keymap and the state, and it calls
//! muda only for what changed; a choice comes back through muda's event handler, down a
//! channel, and runs in `App::logic`, before the next frame or, while the window is
//! minimised or hidden, without one ([`runs`](bar::runs) says when). On Windows and Linux
//! the same model is the one menu of the Toolbar's menu button (decision 39), drawn by the
//! popup service ([`request`]); the id chosen in it runs as the Mac's choices do.

// Off the Mac the Mac's own parts are read only by the tests.
#![cfg_attr(
    not(target_os = "macos"),
    allow(
        dead_code,
        reason = "the Mac's own items and key repeats are the Mac's alone"
    )
)]

use crate::actions::{ActionId, Registry};
#[cfg(not(target_os = "macos"))]
use crate::actions::{Bound, State};

pub(crate) mod bar;
mod context;
mod help;
mod panel;
mod toolbar;

pub use bar::{Lists, Recent, Steps, WorkspaceItem, request, tip_words, words};
pub(crate) use context::{Opened, batch, chosen_on_thumbnail, context_popup};
pub use context::{Place, Target, context};
pub use help::add_help;
pub use panel::{
    AddTool, Every, TabItem, add_tool, all_tools, declared_action, header_buttons, layout_items,
    options, tab_all, tab_bar, tool_added, tools_panel,
};
pub use toolbar::{
    action_list, auto_adjust_checks, auto_adjust_folded, customise, guides_folded, guides_list,
    item_words, list_entries, overlays_list, toolbar_added,
};

/// What joins an Add Tool ▸ item's action and its tool in its id ([`add_tool`],
/// [`tool_added`]), and an Expand All Tools or Collapse All Tools item's action and its tab
/// ([`all_tools`], [`tab_all`]).
const ADDED: char = '/';

/// The action of the item chosen in the menu button's menu, by its id, if `registry` has
/// it.
pub fn chosen(registry: &Registry, id: &str) -> Option<ActionId> {
    registry.named(id).map(|a| a.id)
}

#[cfg(target_os = "macos")]
pub use mac::NativeMenus;

/// No native menus off the Mac: Windows and Linux will draw [`MENUS`](bar::MENUS) in the
/// Toolbar.
#[cfg(not(target_os = "macos"))]
pub enum NativeMenus {}

#[cfg(not(target_os = "macos"))]
impl NativeMenus {
    pub fn install(_: &eframe::egui::Context, _: &Registry) -> Option<NativeMenus> {
        None
    }

    pub fn chosen(&self, _: &Registry) -> Vec<ActionId> {
        match *self {}
    }

    pub fn update(
        &mut self,
        _: &eframe::egui::Context,
        _: Bound<'_>,
        _: &State,
        _: Lists<'_>,
        _: &Steps,
    ) {
        match *self {}
    }
}

#[cfg(target_os = "macos")]
mod mac;

#[cfg(test)]
mod tests;
