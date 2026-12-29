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

//! [`file_name`], a file's name or the whole path where it has none, [`home_dir`], the
//! person's home folder, [`writable`], whether anyone may write a folder,
//! [`CASE_INSENSITIVE`] and [`FORM_INSENSITIVE`], whether the system's volumes fold a
//! name's case and its Unicode form, and
//! [`CANONICAL_IS_VERBATIM`], whether a resolved path is a verbatim one, need no feature,
//! nor do what the system's own flags say of a file or a folder
//! ([`hidden_by_flag`], [`PACKAGE_EXTENSIONS`], [`file_flags`], [`file_attributes`]) and
//! what it tells of the volume a file is on ([`device`], [`entry_device`],
//! [`mount_point`]), and a file staged in a folder of a run's own ([`owner_only`],
//! [`link_or_copy`]); the safe write (decision 53), with no `unsafe`, comes with the `fs`
//! feature.
#![cfg_attr(
    any(feature = "fs", test),
    doc = r"

Every file Apertrust writes into a person's folder is written whole to a hidden
temporary file beside its name and renamed into place, so a NAS, a cloud folder or a
crash only ever shows a complete file under a photo's name:

- [`write()`] replaces a file with new bytes: written, flushed, synced and renamed, not
  at all when the file already holds them, with nothing left behind and the old file
  untouched on an error; [`write_if`] the same, replacing it only where the caller's
  check, asked just before the rename, still holds;
- [`create`] makes the hidden temporary (`.~NAME.XXXXXX.tmp`, `NAME` cut to fit a file
  system's 255 bytes), for a writer that fills the file itself, as the export's does;
  [`is_temporary_name`] tells such a name, and [`remove_if_stale`] removes those a
  crash left;
- [`persist_retrying`] is the rename, tried again for about a second where Windows
  refuses it because an indexer or a virus scanner holds the file, and
  [`persist_noclobber`] the rename that never replaces a file;
- [`uncache_writes`], [`sync`] and [`read_uncached`] write a file and read it back past
  the system's cache, for the library's checked copy (decision 101).
"
)]
//!
//! Bulk listing, which needs foreign calls, is planned.

use std::borrow::Cow;
use std::path::Path;

mod flags;
mod home;
mod staging;
#[cfg(any(feature = "fs", test))]
pub(crate) mod temporary;
#[cfg(any(feature = "fs", test))]
mod uncached;
mod volumes;
#[cfg(any(feature = "fs", test))]
pub(crate) mod write;

pub use flags::{PACKAGE_EXTENSIONS, file_attributes, file_flags, hidden_by_flag};
pub use home::home_dir;
pub use staging::{link_or_copy, owner_only};
#[cfg(any(feature = "fs", test))]
pub use temporary::{STALE_AFTER, create, is_temporary_name, remove_if_stale};
#[cfg(any(feature = "fs", test))]
pub use uncached::{read_uncached, sync, uncache_writes};
#[cfg(any(feature = "fs", test))]
pub use volumes::{MountFacts, Space, ask_mount, mount_table};
pub use volumes::{device, entry_device, mount_point};
#[cfg(any(feature = "fs", test))]
pub use write::{Retry, Written, persist_noclobber, persist_retrying, write, write_if};

/// A file's name, or the whole path where it has none.
pub fn file_name(path: &Path) -> Cow<'_, str> {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
}

/// Whether anyone may write the folder `metadata` describes: its write bits on Unix. On
/// Windows a folder's read-only attribute means something else, so it is not asked.
pub fn writable(metadata: &std::fs::Metadata) -> bool {
    crate::platform::writable(metadata)
}

/// Whether the system's volumes compare file names without their case by default: on
/// macOS and Windows, whose volumes are case-insensitive unless made otherwise; not
/// elsewhere. A volume may be the other kind (a case-sensitive APFS volume, a
/// case-insensitive ext4 folder), which only the volume can say.
pub const CASE_INSENSITIVE: bool = crate::platform::CASE_INSENSITIVE;

/// Whether the system's volumes open a name under any Unicode form of it, `é` composed or
/// decomposed: on macOS, whose APFS and HFS+ volumes do and hand names back decomposed
/// or as they were written; not elsewhere. As [`CASE_INSENSITIVE`], the platform's
/// default, which a volume may not follow.
pub const FORM_INSENSITIVE: bool = crate::platform::FORM_INSENSITIVE;

/// Whether a path the system resolves, `std::fs::canonicalize`'s, is a verbatim one,
/// `\\?\C:\…`, which the file manager and the dialogs show as it is: on Windows. There the
/// app keeps a path it is given only made absolute, which resolves its `.` and `..` too.
pub const CANONICAL_IS_VERBATIM: bool = crate::platform::CANONICAL_IS_VERBATIM;

/// `path` as `tempfile` must be given it to reach any length: on Windows absolute, with
/// `\\?\` before it, since `tempfile` hands its paths to Windows as they are, where a path
/// of 260 characters or more is not found (std's own calls add the prefix themselves);
/// elsewhere, or where it cannot be made absolute, `path` as it is.
#[cfg(any(feature = "fs", test))]
pub(crate) fn long_path(path: &Path) -> Cow<'_, Path> {
    crate::platform::verbatim(path).map_or(Cow::Borrowed(path), Cow::Owned)
}
