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

use apertrust_display::instance::{PipeListener, connect_pipe, pipe_server_is_own};

pub(crate) use crate::platform::hand_off::HANDS_OFF;

pub type Stream = File;

/// No user id: the pipe is the user's own account's alone, and its server is checked by
/// its account ([`connect`]), not by a number.
pub(crate) fn own_user() -> u32 {
    0
}

/// Waits until the second start has read the answer written to `stream`:
/// `FlushFileBuffers`, std's `sync_all`.
pub(crate) fn hold_until_read(stream: &Stream) {
    let _ = stream.sync_all();
}

/// The pipe's name for the folder whose channel is `id`: `\\.\pipe\apertrust-<hash>`.
fn name(id: &str) -> String {
    format!(r"\\.\pipe\apertrust-{id}")
}

/// Connects to the instance whose channel is `id` and checks that its server runs as this
/// process's user: None where it does not.
pub fn connect(id: &str, _user: u32) -> io::Result<Option<Stream>> {
    let pipe = connect_pipe(&name(id))?;
    let (own, _) = pipe_server_is_own(&pipe)?;
    Ok(own.then_some(pipe))
}

/// Wakes the instance's thread waiting for a connection: whether it could be.
pub fn wake(id: &str, _user: u32) -> bool {
    connect_pipe(&name(id)).is_ok()
}

/// The instance's end of the pipe.
pub struct Listener(PipeListener);

impl Listener {
    /// Creates the pipe as the first instance of its name.
    pub fn bind(id: &str, _user: u32) -> io::Result<Listener> {
        PipeListener::bind(&name(id)).map(Listener)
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
