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

//! A person's own workspaces made, copied, imported, renamed and deleted from Customise
//! Workspace's ⋯ (decision 96; `docs/gui.md`, Customise Workspace), as the shell takes them
//! in: the files first, then, once a file is done, the list the app keeps, View ›
//! Workspace's action for each, and the workspace shown.

use eframe::egui;

use crate::Shell;
use crate::workspaces::{self, Op, Ticket};

impl Shell {
    /// Asks the workspaces' writer to do `op`, which the person asked, under `ticket`, and
    /// changes nothing else: the app takes it in once the file is done
    /// ([`Shell::workspace_done`]), or not at all where it failed, the writer's answer
    /// coming through [`Files::operated`](crate::workspaces::Files::operated).
    pub(crate) fn workspace_operated(&mut self, ticket: Ticket, op: Op, ctx: &egui::Context) {
        ctx.request_repaint();
        self.workspace.files.operate(ticket, &op);
    }

    /// Takes in `op`, whose file is done: the list the app keeps, at once, apart from the
    /// moves written as the layout stands still.
    ///
    /// - **Made or copied:** View › Workspace lists it, its action in the registry.
    /// - **Renamed:** its file has moved to the new id; where it is the workspace shown, the
    ///   `workspace` setting and the tab last shown in it follow the id, which is the rename
    ///   itself, no migration, and the old id's tab is no more kept. A key given to the old
    ///   `workspace-<id>` stays with that id.
    /// - **Deleted:** its file is gone, and its tab is no more kept; where it was the
    ///   workspace shown, the first built-in workspace is shown, as a choice of it would
    ///   show it.
    pub(crate) fn workspace_done(&mut self, op: Op, ctx: &egui::Context) {
        ctx.request_repaint();
        match &op {
            Op::Add { id, .. } => {
                self.workspace.workspaces.apply(&op);
                self.registry.add_workspace(id);
            }
            Op::Rename { from, to, name } => {
                if !self.workspace.workspaces.apply(&op) {
                    return;
                }
                self.registry.add_workspace(to);
                if from != to
                    && let Some(tab) = self.recents.tab(from).map(str::to_owned)
                {
                    self.recents.set_tab(to, &tab);
                    self.recents.forget_tab(from);
                    self.recents.save();
                }
                if self.workspace.kept == *from {
                    self.workspace.kept.clone_from(to);
                }
                if self.workspace.shown.id == *from {
                    self.workspace.shown.id.clone_from(to);
                    self.workspace.shown.layout.name = Some(name.clone());
                }
            }
            Op::Delete { id } => {
                if self.workspace.shown.id == *id {
                    self.switch_workspace(workspaces::COMPLETE);
                }
                self.workspace.workspaces.apply(&op);
                self.recents.forget_tab(id);
                self.recents.save();
            }
        }
    }
}
