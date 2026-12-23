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

//! What macOS, Linux and Android share of the base's platform module: Unix's mode bits,
//! its error codes, its paths, which reach any length as they are, its reads, which are
//! buffered and drop the cache's pages once the file is open, its devices, which tell a
//! volume's mount point, and what its processes hand each other: text as bytes, command
//! lines counted in characters, no console windows, and one start for all the files a
//! program is asked to open.

use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt as _, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[cfg(any(feature = "fs", test))]
use crate::fs::Retry;

/// Whether anyone may write the folder `metadata` describes: its write bits.
pub(crate) fn writable(metadata: &fs::Metadata) -> bool {
    metadata.permissions().mode() & 0o222 != 0
}

/// The device the file or folder at `path` is on, from its metadata, links followed; none
/// where it cannot be read.
pub(crate) fn device(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().map(|meta| meta.dev())
}

/// The device the item `entry` names is on, from its metadata, a link's own; none where it
/// cannot be read.
pub(crate) fn entry_device(entry: &fs::DirEntry) -> Option<u64> {
    entry.metadata().ok().map(|meta| meta.dev())
}

/// The mount point of the volume `path` is on: the last folder on its device, walking up
/// from it. None where its metadata cannot be read.
pub(crate) fn mount_point(path: &Path) -> Option<PathBuf> {
    let device = fs::metadata(path).ok()?.dev();
    let mut mount = path;
    for parent in path.ancestors().skip(1) {
        match fs::metadata(parent) {
            Ok(meta) if meta.dev() == device => mount = parent,
            _ => break,
        }
    }
    Some(mount.to_owned())
}

/// A resolved path is a plain one.
pub(crate) const CANONICAL_IS_VERBATIM: bool = false;

/// Has `builder` make its folder for its owner alone: mode 0700.
pub(crate) fn owner_only(builder: &mut DirBuilder) {
    builder.mode(0o700);
}

/// A symbolic link to `original` at `link`.
pub(crate) fn link_or_copy(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

/// Has `options` create its file with the mode of `permissions`.
pub(crate) fn create_mode(options: &mut OpenOptions, permissions: &Permissions) {
    options.mode(permissions.mode() & 0o7777);
}

/// The permissions a temporary file is made with before the umask: 0o666, as a file made
/// in the usual way, not `tempfile`'s 0600. The umask then takes its bits away, to 0o644
/// under the usual 022, so no file is made writable by others unless the person's umask
/// says so.
#[cfg(any(feature = "fs", test))]
pub(crate) fn new_file_permissions() -> Option<Permissions> {
    Some(Permissions::from_mode(0o666)) // NOSONAR: before the umask, as `File::create` does
}

/// The read, write and execute bits of the regular file at `path`, which the file that
/// replaces it keeps; none for a link, another kind of file or no file.
#[cfg(any(feature = "fs", test))]
pub(crate) fn replacement_permissions(path: &Path) -> io::Result<Option<Permissions>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(Permissions::from_mode(
            meta.permissions().mode() & 0o777,
        ))),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The refusal of a file system that has no exclusive rename and no hard links: `ENOTSUP`
/// or `EOPNOTSUPP`, which std gives no kind of its own.
#[cfg(any(feature = "fs", test))]
pub(crate) fn unsupported(error: &io::Error) -> bool {
    use rustix::io::Errno;
    let codes = [
        Errno::NOTSUP.raw_os_error(),
        Errno::OPNOTSUPP.raw_os_error(),
    ];
    error
        .raw_os_error()
        .is_some_and(|code| codes.contains(&code))
}

/// None: a Unix path reaches any length as it is.
#[cfg(any(feature = "fs", test))]
pub(crate) fn verbatim(path: &Path) -> Option<PathBuf> {
    let _ = path;
    None
}

/// A refused rename is final.
#[cfg(any(feature = "fs", test))]
pub(crate) const RENAME_RETRY: Retry = Retry::NONE;

/// Nothing: a Unix read past the cache opens the file as any read does, and drops the
/// cache's pages once it is open (`uncache_reads`).
#[cfg(any(feature = "fs", test))]
pub(crate) fn open_unbuffered(options: &mut OpenOptions) {
    let _ = options;
}

/// A read shorter than asked is not yet the file's end: the next read says.
#[cfg(any(feature = "fs", test))]
pub(crate) const SHORT_READ_ENDS: bool = false;

/// `text`'s bytes, as Unix keeps them.
#[cfg(any(feature = "process", test))]
pub(crate) fn os_bytes(text: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt as _;
    text.as_bytes().to_vec()
}

/// The text of `bytes`, whatever they are: Unix's text is bytes.
#[cfg(any(feature = "process", test))]
pub(crate) fn os_string(bytes: Vec<u8>) -> io::Result<std::ffi::OsString> {
    use std::os::unix::ffi::OsStringExt as _;
    Ok(std::ffi::OsString::from_vec(bytes))
}

/// `argument`'s characters, a name that is not UTF-8 counted as its lossy text: a bound
/// kept alike with Windows', where the system counts none.
#[cfg(any(feature = "process", test))]
pub(crate) fn argument_length(argument: &std::ffi::OsStr) -> usize {
    argument.to_string_lossy().chars().count()
}

/// Nothing: a program started here opens no window of its own.
#[cfg(any(feature = "process", test))]
pub(crate) fn no_window(command: &mut std::process::Command) {
    let _ = command;
}

/// The file manager starts a program once with every file it opens.
#[cfg(any(feature = "process", test))]
pub(crate) const ONE_START_PER_FILE: bool = false;

/// Gives `path` the permission bits `mode`.
#[cfg(any(feature = "testing", test))]
pub(crate) fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    fs::set_permissions(path, Permissions::from_mode(mode))
}

/// The read, write and execute bits of `path`, links followed.
#[cfg(any(feature = "testing", test))]
pub(crate) fn mode(path: &Path) -> io::Result<Option<u32>> {
    Ok(Some(fs::metadata(path)?.permissions().mode() & 0o777))
}

/// A symbolic link to `original` at `link`, which needs no rights a test lacks.
#[cfg(any(feature = "testing", test))]
pub(crate) fn symlink(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

/// `before`, the byte 0xFF, which no UTF-8 text holds, and `after`.
#[cfg(any(feature = "testing", test))]
pub(crate) fn not_text(before: &str, after: &str) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt as _;
    let bytes = [before.as_bytes(), &[0xff], after.as_bytes()].concat();
    std::ffi::OsString::from_vec(bytes)
}

/// The variable that names a program's home folder, which `std::env::home_dir` reads.
#[cfg(any(feature = "testing", test))]
pub(crate) const HOME_VARIABLE: &str = "HOME";

/// The person's folders, Pictures and the platform's folders for settings and caches, are
/// found from `HOME` and the XDG variables.
#[cfg(any(feature = "testing", test))]
pub(crate) const FOLDERS_FOLLOW_HOME: bool = true;

/// A file another thread has open or removes is renamed over and opened as ever.
#[cfg(test)]
pub(crate) const BUSY_FILES_REFUSED: bool = false;

/// The error a file system that has no exclusive rename gives: `ENOTSUP`.
#[cfg(test)]
pub(crate) fn unsupported_error() -> io::Error {
    io::Error::from_raw_os_error(rustix::io::Errno::NOTSUP.raw_os_error())
}

#[cfg(test)]
mod tests;
