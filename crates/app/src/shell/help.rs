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

//! Help asked of the shell (decision 97; `docs/gui.md`, Help and the Apertrust Guide): a
//! tool's topic for its ⋯'s Help, asked of the app as [`Ask::Help`], which opens the
//! Apertrust Guide's page ([`crate::help`]).

use crate::Shell;
use crate::shell::Ask;

impl Shell {
    /// Help for `tool`, a Tools panel tool: the Guide's page of its topic, from its kind and
    /// its id. Nothing for an id that is no tool's.
    pub(crate) fn help_on_tool(&mut self, tool: &str) {
        if let Some(topic) = apertrust_tools::help::tool(tool) {
            self.ask(Ask::Help(Some(topic)));
        }
    }
}
