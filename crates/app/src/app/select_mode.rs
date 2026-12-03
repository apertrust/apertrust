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

//! Select mode's batch bar as the app draws it (decision 94; `docs/gui.md`, Touch mode's
//! layout): across the Viewer's bottom while Select mode is on, how many photos are
//! selected, the actions a thumbnail's menu offers for several photos ([`menus::batch`]),
//! each run as its menu item is, and Done, which leaves Select mode keeping the selection.

use apertrust_ui::components::BatchBar;
use eframe::egui;

use crate::actions::ActionId;
use crate::{App, folder, menus};

impl App {
    /// Whether Select mode is on where it is offered: in Touch mode, for an open folder's
    /// photos, which the session selects among; photos opened alone are no collection it
    /// selects in, so their browser bar has no toggle and the batch bar is not drawn.
    pub(crate) fn selecting(&self) -> bool {
        self.shell.selecting() && matches!(self.mirror.folder.folder, folder::Folder::Open(_))
    }

    /// The batch bar as a panel across the Viewer's bottom, over the Browser there, while
    /// Select mode is on, hidden from screen readers where `covered` (decision 114): its
    /// room and the action chosen on it ([`App::batch_bar`]).
    pub(crate) fn batch_panel(
        &mut self,
        ui: &mut egui::Ui,
        covered: bool,
    ) -> Option<(egui::Rect, Option<ActionId>)> {
        if !self.selecting() {
            return None;
        }
        let shown = egui::Panel::bottom("batch bar")
            .exact_size(BatchBar::height(ui.ctx()))
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                crate::hide_from_readers(ui, covered);
                self.batch_bar(ui)
            });
        Some((shown.response.rect, shown.inner))
    }

    /// The batch bar in `ui`'s room, for the selection the mirror shows; returns the action
    /// chosen on it, run as the thumbnail's menu's item would be.
    pub(crate) fn batch_bar(&mut self, ui: &mut egui::Ui) -> Option<ActionId> {
        let state = self.state(ui.ctx());
        let entries = menus::batch(ui.ctx(), self.shell.bound(), &state);
        let output = BatchBar::new(self.mirror.selected_count(), &entries).show(ui);
        if output.done {
            self.shell.set_select_mode(false);
        }
        let chosen = output.chosen?;
        menus::chosen(self.shell.bound().registry, &chosen)
    }
}
