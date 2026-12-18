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

//! The instance lock (decision 89): `instance.lock` in the user data folder, which the
//! program that holds it keeps for its whole run.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// The lock's file in the user data folder.
pub const LOCK: &str = "instance.lock";

/// What a try at the lock found.
pub enum Lock {
    Taken(File),
    /// Another start holds it.
    Held,
    Unusable(String),
}

/// Tries the lock at `path` once.
pub fn try_lock(path: &Path) -> Lock {
    let opened = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path);
    let lock = match opened {
        Ok(lock) => lock,
        Err(e) => return Lock::Unusable(format!("{}: {e}", path.display())),
    };
    match lock.try_lock() {
        Ok(()) => Lock::Taken(lock),
        Err(TryLockError::WouldBlock) => Lock::Held,
        Err(TryLockError::Error(e)) => {
            Lock::Unusable(format!("{}: not locked: {e}", path.display()))
        }
    }
}
