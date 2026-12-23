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

//! Windows' channel for a second start (decision 89): a named pipe, open to the user's own
//! account alone, its server checked to run as the same user (`apertrust-display`).

use std::fs::File;
use std::io;
use std::path::Path;

use apertrust_display::instance::{PipeListener, connect_pipe, pipe_server_is_own};

pub type Stream = File;

/// The pipe's name for the folder `canonical`: `\\.\pipe\apertrust-<hash>`.
fn name(canonical: &Path) -> String {
    format!(
        r"\\.\pipe\apertrust-{}",
        crate::instance::channel::hash(canonical)
    )
}

/// Connects to the instance on `canonical` and checks that its server runs as this
/// process's user: None where it does not.
pub fn connect(canonical: &Path, _user: u32) -> io::Result<Option<Stream>> {
    let pipe = connect_pipe(&name(canonical))?;
    let (own, _) = pipe_server_is_own(&pipe)?;
    Ok(own.then_some(pipe))
}

/// Wakes the instance's thread waiting for a connection: whether it could be.
pub fn wake(canonical: &Path, _user: u32) -> bool {
    connect_pipe(&name(canonical)).is_ok()
}

/// The instance's end of the pipe.
pub struct Listener(PipeListener);

impl Listener {
    /// Creates the pipe as the first instance of its name.
    pub fn bind(canonical: &Path, _user: u32) -> io::Result<Listener> {
        PipeListener::bind(&name(canonical)).map(Listener)
    }

    /// Whether `error`, a bind's, says another process has the name: an instance of
    /// it there already (`ERROR_ACCESS_DENIED`), or all busy (`ERROR_PIPE_BUSY`).
    pub fn taken(error: &io::Error) -> bool {
        matches!(error.raw_os_error(), Some(5 | 231))
    }

    /// The next second start's end of the pipe.
    pub fn accept(&mut self) -> io::Result<Stream> {
        self.0.accept()
    }
}
