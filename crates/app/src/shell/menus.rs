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

//! The menu button's menu and the popups as the shell runs them (decisions 39 and 40;
//! `docs/gui.md`, The menus): a top-level menu's access key, the open popups drawn once a
//! frame, and the menu opened or closed after the frame's actions. The menus' items are
//! [`crate::menus`]'s.

use std::path::PathBuf;

use apertrust_ui::components::Toolbar;
use apertrust_ui::popup;
use eframe::egui;

use crate::actions::{ActionId, State};
use crate::opening::recent_states;
use crate::{Shell, menus};

impl Shell {
    /// Alt pressed and released alone, on Windows, read from the frame's events before the
    /// access keys take theirs: asks for the menu button's menu, opened at its top after the
    /// frame or closed where it is open, as F10 does (decision 39), where the menus are
    /// drawn. Not while a dialog is open, whose keys the main window may never see, nor
    /// with a pointer button down or a close asked of the window, as Alt+F4 asks it.
    pub(crate) fn alt_alone(&mut self, ctx: &egui::Context, state: &State) {
        if ctx.os() != egui::os::OperatingSystem::Windows {
            return;
        }
        let alone = ctx.input(|i| {
            let blocked = state.dialog || i.pointer.any_down() || i.viewport().close_requested();
            self.alt_alone.read(&i.events, blocked)
        });
        if alone && self.drawn_menus {
            self.menu = true;
        }
    }

    /// Alt with a top-level menu's access key, pressed this frame where the menus are
    /// drawn: opens the menu button's menu with that menu expanded, before any widget sees
    /// the press (decision 39), unless a dialog is open.
    pub(crate) fn access_key(&mut self, ctx: &egui::Context, state: &State) {
        if !self.drawn_menus || state.dialog {
            return;
        }
        let Some(anchor) = Toolbar::menu_anchor(ctx) else {
            return;
        };
        let mut request = None;
        let mut shown = None;
        let opened = apertrust_ui::access_key::pressed(ctx, |letter| {
            let request = request.get_or_insert_with(|| {
                let recents = self.recent_items(ctx);
                let paths: Vec<PathBuf> = recents.iter().map(|item| item.path.clone()).collect();
                let state = State {
                    recents: recent_states(&self.recents, &paths),
                    ..*state
                };
                shown = Some(paths);
                let workspaces = self.workspace_items(ctx);
                let tabs = self.panel_tab_names(ctx);
                let lists = menus::Lists {
                    recents: &recents,
                    workspaces: &workspaces,
                    tabs: &tabs,
                };
                menus::request(ctx, self.bound(), &state, lists, &self.steps, anchor)
            });
            let menu = request.access_key(letter)?.to_owned();
            Some(request.clone().expanded(menu))
        });
        if let Some(request) = opened {
            self.menu_recents = shown.unwrap_or_default();
            popup::open(ctx, Toolbar::menu_popup(), request);
        }
    }

    /// Draws the open popups, once a frame on every platform, as the popup service needs,
    /// and returns the action chosen in the menu button's menu, if one was this frame.
    pub(crate) fn popups(&self, ctx: &egui::Context) -> Option<ActionId> {
        popup::show(ctx);
        match popup::answer(ctx, Toolbar::menu_popup())? {
            popup::Answer::Chosen(id) => menus::chosen(&self.registry, &id),
            // A menu takes no typed text.
            popup::Answer::Dismissed
            | popup::Answer::Typed(_)
            | popup::Answer::Live(_)
            | popup::Answer::Set(_)
            | popup::Answer::Cancelled => None,
        }
    }

    /// Asks for the menu button's menu to close after the frame ([`Shell::open_menu`]) when
    /// the frame's keys ran an action, `pressed`, but its own: the menu, built as it
    /// opened, would show what that action changed as it was before.
    pub(crate) fn close_menu(&mut self, pressed: &[ActionId]) {
        if pressed.iter().any(|id| *id != ActionId::MENU) {
            self.close_menu = true;
        }
    }

    /// After the frame's actions, with `state` as they left it: closes the menu button's
    /// menu where a key ran an action, giving the focus back to what had it, and whenever a
    /// dialog is open, leaving the dialog the focus. Then opens it at its top, as the menu
    /// button or F10 asked during the frame, under the menu button as last drawn and with
    /// what can run in `state`; F10 closes it where it is open.
    pub(crate) fn open_menu(&mut self, ctx: &egui::Context, state: &State) {
        let id = Toolbar::menu_popup();
        let close = std::mem::take(&mut self.close_menu);
        if state.dialog {
            self.menu = false;
            popup::dismiss(ctx, id);
            return;
        }
        if close {
            popup::close(ctx, id);
        }
        // Open Recent's choices go by the list it shows: the recents as they are while the
        // menu is closed, as it was built while open.
        if self.drawn_menus && !popup::is_open(ctx, id) {
            self.menu_recents = self
                .recent_folders()
                .iter()
                .map(|r| r.path.to_owned())
                .collect();
        }
        if !std::mem::take(&mut self.menu) || !self.drawn_menus {
            return;
        }
        if popup::is_open(ctx, id) {
            popup::close(ctx, id);
        } else if let Some(anchor) = Toolbar::menu_anchor(ctx) {
            let recents = self.show_recents(ctx);
            let state = State {
                recents: self.recent_states(),
                ..*state
            };
            let steps = &self.steps;
            let workspaces = self.workspace_items(ctx);
            let tabs = self.panel_tab_names(ctx);
            let lists = menus::Lists {
                recents: &recents,
                workspaces: &workspaces,
                tabs: &tabs,
            };
            let request = menus::request(ctx, self.bound(), &state, lists, steps, anchor);
            popup::open(ctx, id, request);
        }
    }
}
