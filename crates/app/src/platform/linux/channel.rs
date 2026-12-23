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

//! Linux's channel for a second start (decision 89): an abstract Unix socket, which has no
//! file, each end checking the other's user (`SO_PEERCRED`).

use std::io;
use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::Path;

use apertrust_display::instance::peer_user;

use crate::instance::channel::RETRY;

pub type Stream = UnixStream;

/// The socket's address for the folder `canonical` and `user`, in the abstract
/// namespace: `apertrust-<uid>-<hash>`, or inside a snap, which may bind only names
/// under its own prefix, `snap.<SNAP_INSTANCE_NAME>.apertrust-<uid>-<hash>`.
pub fn address(canonical: &Path, user: u32) -> io::Result<SocketAddr> {
    let snap = std::env::var("SNAP_INSTANCE_NAME").ok();
    SocketAddr::from_abstract_name(name(canonical, user, snap.as_deref()))
}

/// The abstract name for the folder `canonical` and `user`, in the snap `snap` names
/// when it is set and not empty.
pub fn name(canonical: &Path, user: u32, snap: Option<&str>) -> String {
    let name = format!(
        "apertrust-{user}-{}",
        crate::instance::channel::hash(canonical)
    );
    match snap.filter(|snap| !snap.is_empty()) {
        Some(snap) => format!("snap.{snap}.{name}"),
        None => name,
    }
}

/// Connects to the instance on `canonical` and checks that its server runs as
/// `user`, before anything is sent: None where it does not.
pub fn connect(canonical: &Path, user: u32) -> io::Result<Option<Stream>> {
    let stream = UnixStream::connect_addr(&address(canonical, user)?)?;
    Ok((peer_user(&stream)? == user).then_some(stream))
}

/// Wakes the instance's thread waiting for a connection: whether it could be.
pub fn wake(canonical: &Path, user: u32) -> bool {
    address(canonical, user)
        .and_then(|address| UnixStream::connect_addr(&address))
        .is_ok()
}

/// The instance's end of the socket.
pub struct Listener {
    listener: UnixListener,
    user: u32,
}

impl Listener {
    /// Binds the socket, failing where another process, of any user, has its name.
    pub fn bind(canonical: &Path, user: u32) -> io::Result<Listener> {
        let listener = UnixListener::bind_addr(&address(canonical, user)?)?;
        Ok(Listener { listener, user })
    }

    /// Whether `error`, a bind's, says another process has the name.
    pub fn taken(error: &io::Error) -> bool {
        error.kind() == io::ErrorKind::AddrInUse
    }

    /// The next connection, from the user's own account, each read and write limited
    /// to [`RETRY`]; another user's is dropped unanswered, an error.
    pub fn accept(&mut self) -> io::Result<Stream> {
        let (stream, _) = self.listener.accept()?;
        if !peer_user(&stream).is_ok_and(|peer| peer == self.user) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        stream.set_read_timeout(Some(RETRY))?;
        stream.set_write_timeout(Some(RETRY))?;
        Ok(stream)
    }
}

#[cfg(test)]
mod tests;
