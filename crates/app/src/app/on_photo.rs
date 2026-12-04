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

//! Show on photo as the app answers it (decision 124; `docs/gui.md`, Show on photo): a
//! tool's header toggle, its action or ⋯'s item toggling its controls on the photo, one
//! tool's at a time. The state is the shell's.

use eframe::egui;

use crate::App;

impl App {
    /// Toggles `tool`'s Show on photo, any other tool's then off.
    pub(crate) fn show_on_photo(&mut self, tool: &'static str, ctx: &egui::Context) {
        self.shell.toggle_on_photo(tool);
        ctx.request_repaint();
    }
}
