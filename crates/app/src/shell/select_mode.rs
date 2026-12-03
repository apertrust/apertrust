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

//! Select mode, Touch mode's (decision 94; `docs/gui.md`, Touch mode's layout): on, a tap
//! on a thumbnail selects it or takes it out, a slide selects several, and the batch bar
//! acts on them. Interface state for the run, which the session never sees: the selection
//! is the session's either way.

use apertrust_ui::Mode;

use crate::Shell;

impl Shell {
    /// Whether Select mode is on: turned on by its toggle on the browser bar, in Touch mode
    /// alone, and off by it, by the batch bar's Done or as Standard comes.
    pub(crate) fn selecting(&self) -> bool {
        self.select_mode && self.mode == Mode::Touch
    }

    /// Turns Select mode on or off, as its toggle or Done asks; the selection stays.
    pub(crate) fn set_select_mode(&mut self, on: bool) {
        self.select_mode = on;
    }
}
