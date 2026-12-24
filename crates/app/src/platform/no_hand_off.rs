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

//! What macOS and Android share of the second start (decision 89): it has no channel to
//! hand its files off through. On macOS LaunchServices sends Finder's opens to the running
//! app; Android gives the app one process. So `channel` is this, whose channel never opens.

use std::io;
use std::os::unix::net::UnixStream;

/// A second start hands nothing off: one that finds the lock held is refused.
pub(crate) const HANDS_OFF: bool = false;

/// What a channel would be read and written through.
pub(crate) type Stream = UnixStream;

/// No user: there is no channel to check one at.
pub(crate) fn own_user() -> u32 {
    0
}

/// Nothing: there is no channel.
pub(crate) fn hold_until_read(stream: &Stream) {
    let _ = stream;
}

/// No channel to connect to.
pub(crate) fn connect(id: &str, user: u32) -> io::Result<Option<Stream>> {
    let _ = (id, user);
    Err(io::ErrorKind::Unsupported.into())
}

/// No channel to wake.
pub(crate) fn wake(id: &str, user: u32) -> bool {
    let _ = (id, user);
    false
}

/// No channel to listen on: uninhabited, so [`Listener::bind`] always fails.
pub(crate) enum Listener {}

impl Listener {
    pub(crate) fn bind(id: &str, user: u32) -> io::Result<Listener> {
        let _ = (id, user);
        Err(io::ErrorKind::Unsupported.into())
    }

    pub(crate) fn taken(error: &io::Error) -> bool {
        let _ = error;
        false
    }

    pub(crate) fn accept(&mut self) -> io::Result<Stream> {
        match *self {}
    }
}

#[cfg(test)]
mod tests;
