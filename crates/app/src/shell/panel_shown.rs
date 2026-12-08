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

//! The Tools panel hidden and shown again (`docs/gui.md`, Hiding the Tools panel): the
//! `tools-panel` action, `tools_panel.shown`, and an action that reveals a tool showing the
//! panel first. Hidden, the panel keeps its tab, its sections, its width and its side, so
//! it comes back as it was; in Touch mode's portrait, a bottom sheet, it is always drawn.

use eframe::egui;

use crate::Shell;

impl Shell {
    /// Whether the Tools panel is drawn in `ctx`'s window: while it is shown, and always as
    /// a bottom sheet ([`Shell::sheet_shown`]), which hiding leaves as it is.
    pub(crate) fn panel_drawn(&self, ctx: &egui::Context) -> bool {
        self.panel_shown || self.sheet_shown(ctx)
    }

    /// Hides the Tools panel, or shows it again as it was. Hidden, it closes Find Tool…'s
    /// search at the frame's end ([`Shell::find_keys`]).
    pub(crate) fn flip_panel(&mut self) {
        self.panel_shown = !self.panel_shown;
    }

    /// Shows the Tools panel for an action that reveals a tool in it: View › Collections,
    /// File › Export…, Find Tool… and History's Shift-click. Not as a bottom sheet in
    /// `ctx`'s window, which is drawn anyway: the panel hidden in landscape stays hidden
    /// there.
    pub(crate) fn show_panel(&mut self, ctx: &egui::Context) {
        if !self.sheet_shown(ctx) {
            self.panel_shown = true;
        }
    }
}
