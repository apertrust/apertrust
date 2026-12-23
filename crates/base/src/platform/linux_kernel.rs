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

//! What Linux and Android share of the base's platform module, since Android's kernel is
//! Linux's: `posix_fadvise` for the read past the cache, and the platform folder's name.

#[cfg(any(feature = "fs", test))]
use std::fs::File;
#[cfg(any(feature = "fs", test))]
use std::io;

pub(crate) use super::unix::*;

/// The platform folder's name is in lower case, with a hyphen for a space: `apertrust`.
#[cfg(any(feature = "folders", test))]
pub(crate) const FOLDER_IN_LOWER_CASE: bool = true;

/// Nothing: the pages are dropped as the read-back opens the file (`uncache_reads`).
#[cfg(any(feature = "fs", test))]
pub(crate) fn uncache_writes(file: &File) -> io::Result<()> {
    let _ = file;
    Ok(())
}

/// Drops `file`'s pages, clean once `sync` has put them on the disk, for every handle on
/// it, so the reads that follow come from the disk: `posix_fadvise(POSIX_FADV_DONTNEED)`,
/// advice, so best effort.
#[cfg(any(feature = "fs", test))]
pub(crate) fn uncache_reads(file: &File) -> io::Result<()> {
    let _ = rustix::fs::fadvise(file, 0, None, rustix::fs::Advice::DontNeed);
    Ok(())
}

/// Puts what was written through `file` on the disk: `fsync`, std's `sync_all`.
#[cfg(any(feature = "fs", test))]
pub(crate) fn sync(file: &File) -> io::Result<()> {
    file.sync_all()
}
