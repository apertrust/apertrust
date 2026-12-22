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

//! The app a test starts in place of its own.

use std::path::PathBuf;

use crate::restart::Launcher;

/// The app this test starts in place of its own.
pub(crate) fn launcher() -> std::io::Result<Launcher> {
    Ok(Launcher {
        program: PathBuf::from("apertrust"),
        first: Vec::new(),
        answers: false,
        environment: None,
    })
}
