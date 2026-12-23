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

//! macOS's part of the base's platform module: `F_NOCACHE` and `F_FULLFSYNC`, and the
//! platform folder's name.

#[cfg(any(feature = "fs", test))]
use std::fs::File;
#[cfg(any(feature = "fs", test))]
use std::io;

pub(crate) use super::unix::*;

/// The platform folder is named as the app is, `Apertrust`.
#[cfg(any(feature = "folders", test))]
pub(crate) const FOLDER_IN_LOWER_CASE: bool = false;

/// Asks the system not to keep the pages of what is written through `file`: `F_NOCACHE`.
#[cfg(any(feature = "fs", test))]
pub(crate) fn uncache_writes(file: &File) -> io::Result<()> {
    rustix::fs::fcntl_nocache(file, true)?;
    Ok(())
}

/// Asks the system to read `file` from the disk, not from the pages a write left:
/// `F_NOCACHE` on the reading handle too, since on the read alone it is answered from them.
#[cfg(any(feature = "fs", test))]
pub(crate) fn uncache_reads(file: &File) -> io::Result<()> {
    rustix::fs::fcntl_nocache(file, true)?;
    Ok(())
}

/// Puts what was written through `file` on the disk: `F_FULLFSYNC`, which std's `sync_all`
/// is, falling back to `fsync` where the file system refuses it, as a share over SMB does.
#[cfg(any(feature = "fs", test))]
pub(crate) fn sync(file: &File) -> io::Result<()> {
    match rustix::fs::fcntl_fullfsync(file) {
        Err(rustix::io::Errno::NOTSUP | rustix::io::Errno::INVAL) => rustix::fs::fsync(file)?,
        done => done?,
    }
    Ok(())
}
