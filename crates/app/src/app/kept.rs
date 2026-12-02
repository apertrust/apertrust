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

//! What the app keeps between runs, written on exit and, on Android, when winit reports
//! `Suspended` (decision 122).

use crate::App;
use crate::opening::keep_at_exit;

impl App {
    /// Writes what the app keeps between runs: its settings, the moves made since the
    /// workspace's file was last written (decision 96), and what was open last, with the
    /// folder and photo active in it, for the next start, as it was while it still reopens.
    /// On exit (`ending`) each writer finishes and the settings' and the workspace's end;
    /// when winit reports `Suspended` on Android, as the app leaves the screen, each is handed
    /// what changed and waited for, and goes on, since Android may end a process in the
    /// background with no exit (decision 122).
    pub(crate) fn write_kept(&mut self, ending: bool) {
        if ending {
            self.keeper.flush();
            self.shell.workspace.files.flush();
        } else {
            self.keeper.save();
            self.shell.workspace.files.save();
        }
        keep_at_exit(
            &mut self.shell.recents,
            self.reopening.as_ref(),
            self.remembered.waiting.as_ref(),
            &self.mirror,
        );
        self.shell.recents.flush();
    }
}
