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
//! Linux's: `posix_fadvise` for the read past the cache, the platform folder's name, no
//! flags of their own that hide a folder or keep a file's data elsewhere, and the desktop's
//! file manager.

use std::fs;
#[cfg(any(feature = "fs", test))]
use std::fs::File;
#[cfg(any(feature = "fs", feature = "testing", test))]
use std::io;
#[cfg(any(feature = "process", feature = "testing", test))]
use std::path::Path;

pub(crate) use super::unix::*;

/// ext4 and the others compare names exactly.
pub(crate) const CASE_INSENSITIVE: bool = false;

/// ext4 and the others keep a name's Unicode form as it was written.
pub(crate) const FORM_INSENSITIVE: bool = false;

/// The extensions of folders the system's file manager shows as one file: none.
pub(crate) const PACKAGE_EXTENSIONS: &[&str] = &[];

/// No flag hides a folder: a dot name alone does, which the caller tells.
pub(crate) fn hidden_by_flag(entry: &fs::DirEntry) -> bool {
    let _ = entry;
    false
}

/// None: Linux keeps no file flags in the metadata std reads.
pub(crate) fn file_flags(metadata: &fs::Metadata) -> Option<u32> {
    let _ = metadata;
    None
}

/// None: Windows' attributes are not Linux's.
pub(crate) fn file_attributes(metadata: &fs::Metadata) -> Option<u32> {
    let _ = metadata;
    None
}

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

/// The desktop's file manager, through `xdg-open`, which opens a folder: the folder at
/// `path`, or where a file is to be selected, the folder it is in.
#[cfg(any(feature = "process", test))]
pub(crate) fn file_manager(path: &Path, select: bool) -> (&'static str, Vec<std::ffi::OsString>) {
    let folder = if select {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    ("xdg-open", vec![folder.into()])
}

/// Nothing, and false: no flag hides a file, a dot name alone does.
#[cfg(any(feature = "testing", test))]
pub(crate) fn hide(path: &Path) -> io::Result<bool> {
    let _ = path;
    Ok(false)
}

/// A development build's platform folder, as `directories` names it here: lower case, a
/// hyphen for the space.
#[cfg(test)]
pub(crate) const NIGHTLY_FOLDER: &str = "apertrust-nightly";

/// The end of the stable build's cache folder, `$XDG_CACHE_HOME/apertrust`, by default
/// under `~/.cache`.
#[cfg(test)]
pub(crate) const CACHE_ENDS: &str = "apertrust";
