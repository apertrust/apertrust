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

//! Grid, the Browser covering the Viewer and its viewer bar (`docs/gui.md`, Grid): the
//! `browser-grid` action, `browser.grid` in `state.toml`, and the ways out of it. Never
//! neither: Grid shows a hidden Browser, and hiding the Browser ends Grid. Off, the Viewer
//! and the Browser come back as they were; the Browser's place, lines and scroll are never
//! Grid's to change.

use apertrust_ui::popup;
use eframe::egui;

use crate::Shell;
use crate::actions::State;
use crate::shell::Ask;

/// Grid's state for the run.
#[derive(Debug, Default)]
pub(crate) struct GridView {
    /// Whether it is on: the Browser covers the Viewer.
    pub(crate) on: bool,
    /// Whether a cell of the Browser covering the Viewer has the focus as it is drawn, set
    /// by [`App::browser`](crate::App::browser).
    pub(crate) focused: bool,
    /// Whether a cell of the Browser had the focus as the last frame ended, with no popup
    /// or text field open: Esc then turns Grid off ([`Shell::grid_escape`]).
    escape: bool,
}

impl Shell {
    /// Turns Grid on or off, from its button, View › Grid or its key, written to
    /// `state.toml` for the next start. On, it shows a hidden Browser, as the Browser's own
    /// toggle does; off, it leaves Select mode, the selection kept (decision 94), and asks
    /// the app to open the selected photo where none is open ([`Ask::GridOff`]).
    pub(crate) fn set_grid(&mut self, on: bool) {
        if on == self.grid.on {
            return;
        }
        self.grid.on = on;
        if on {
            self.browser.shown = true;
        } else {
            self.grid.escape = false;
            self.set_select_mode(false);
            self.ask(Ask::GridOff);
        }
        self.recents.set_grid(on);
        self.recents.save();
    }

    /// Hides the Browser, or shows it again as it was; hidden, it ends Grid and leaves
    /// Select mode, whose toggle is on the browser bar, the selection kept (decision 94).
    pub(crate) fn flip_browser(&mut self) {
        self.browser.shown = !self.browser.shown;
        if !self.browser.shown {
            self.set_grid(false);
            self.set_select_mode(false);
        }
    }

    /// Esc, at the frame's start, while a cell of the Browser covering the Viewer had the
    /// focus as the last frame ended, with no popup or text field open, which egui has
    /// taken from it already, and no dialog open, which Esc closes alone: Grid turns off,
    /// the photo shown again.
    pub(crate) fn grid_escape(&mut self, ctx: &egui::Context, state: &State) {
        let escape = ctx.input(|i| i.modifiers.is_none() && i.key_pressed(egui::Key::Escape));
        let dialog = state.dialog || state.modal;
        if self.grid.on && self.grid.escape && escape && !dialog {
            self.set_grid(false);
            ctx.request_repaint();
        }
    }

    /// Notes, as the frame's last step, whether a cell of the Browser covering the Viewer
    /// has the focus, with no popup or text field open, for the next frame's Esc
    /// ([`Shell::grid_escape`]).
    pub(crate) fn grid_keys(&mut self, ctx: &egui::Context) {
        let open = popup::any_open(ctx) || ctx.text_edit_focused();
        self.grid.escape = self.grid.on && self.grid.focused && !open;
        self.grid.focused = false;
    }
}
