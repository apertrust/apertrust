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

//! `Shell`'s methods, by concept (decision 119). The struct stays in `main.rs`, private to
//! the crate root, which these child modules see; each holds one concept's `impl Shell`,
//! its methods `pub(crate)` where another module calls them. A concept with many fields
//! keeps them in a part of its own, a field of `Shell`, beside its methods: the workspace's
//! in [`WorkspaceView`], Import's in [`ImportState`], the zoom's in [`ZoomView`], the
//! Toolbar's customise mode in [`CustomiseMode`], Collections' in [`CollectionsView`], the
//! cursors' in [`CursorsView`], Grid's in [`GridView`]. The modules are private: the crate names each part, and
//! what the shell asks of the app ([`Ask`]), from here, as `shell::ImportState`.

mod asks;
mod collections;
mod cursors;
mod grid;
mod help;
mod history;
mod intents;
mod menus;
mod own_workspaces;
mod panel_shown;
mod panels;
mod recents;
mod scopes;
mod select_mode;
mod settings;
mod sheet;
mod state;
mod tasks;
mod toolbar;
mod window;
mod workspace;
mod zoom;

pub(crate) use asks::Ask;
pub(crate) use cursors::CursorsView;
pub(crate) use grid::GridView;
pub(crate) use recents::CollectionsView;
pub(crate) use sheet::{PanelPlace, hidden_under};
pub(crate) use tasks::ImportState;
pub(crate) use toolbar::CustomiseMode;
pub(crate) use workspace::WorkspaceView;
#[cfg(test)]
pub(crate) use workspace::hidden_change;
pub(crate) use workspace::tab_name;
pub(crate) use zoom::ZoomView;
