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

//! The safe write (decision 53): a file replaced whole through a hidden temporary beside
//! it, and the rename that Windows sometimes refuses, tried again.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use tempfile::{NamedTempFile, PersistError};

use super::temporary;

/// How often a rename Windows refuses is tried again, and how long to wait between: an
/// indexer or a virus scanner often holds a file just written for a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    /// Tries after the first.
    pub attempts: u32,
    pub pause: Duration,
}

impl Retry {
    /// A refused rename is final.
    pub const NONE: Self = Self {
        attempts: 0,
        pause: Duration::ZERO,
    };

    /// The platform's: on Windows ten more tries 100 ms apart, about a second; elsewhere a
    /// refused rename is final.
    pub const fn platform() -> Self {
        if cfg!(windows) {
            Self {
                attempts: 10,
                pause: Duration::from_millis(100),
            }
        } else {
            Self::NONE
        }
    }
}

/// A refusal Windows gives while something else holds the file for a moment: access
/// denied, a sharing violation and a lock violation.
fn transient(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied
        || matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

/// Renames `temp` to `path` with `rename` (`NamedTempFile::persist` or
/// `persist_noclobber`), trying again after `retry.pause` while it fails with a refusal
/// that passes, up to `retry.attempts` times. The error of the last try comes back with the
/// temporary file, which the caller may use again or drop. `rename` is given `path` in the
/// form that reaches any length on Windows.
pub fn persist_retrying(
    mut temp: NamedTempFile,
    path: &Path,
    retry: Retry,
    mut rename: impl FnMut(NamedTempFile, &Path) -> Result<File, PersistError>,
) -> Result<File, PersistError> {
    let path = super::long_path(path);
    let mut attempt = 0;
    loop {
        match rename(temp, &path) {
            Err(failed) if attempt < retry.attempts && transient(&failed.error) => {
                attempt += 1;
                temp = failed.file;
                std::thread::sleep(retry.pause);
            }
            done => return done,
        }
    }
}

/// The rename that never replaces a file, for [`persist_retrying`]: tempfile's
/// `persist_noclobber`, failing with [`io::ErrorKind::AlreadyExists`] where a file is at
/// `path`. That is, on Linux `renameat2`'s exclusive rename, else, where the file system
/// does not take it, a hard link; on Apple's systems `renamex_np`'s exclusive rename alone;
/// on Windows `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING`.
///
/// Where that is refused as unsupported (`ENOTSUP` or `EOPNOTSUPP`): on Apple's systems the
/// exclusive rename, as macOS's SMB client refuses it, no hard link tried; on Linux the hard
/// link after it, it looks for a file at `path` just before a plain rename instead. No
/// portable call does better there, so another program's file made between the look and
/// the rename is replaced all the same, the window narrowed to that, never closed, as
/// [`write_if`]'s is.
pub fn persist_noclobber(temp: NamedTempFile, path: &Path) -> Result<File, PersistError> {
    noclobber_with(temp, path, |temp, path| temp.persist_noclobber(path))
}

/// [`persist_noclobber`] with its first rename given, so that a test can refuse it as a share
/// does.
fn noclobber_with(
    temp: NamedTempFile,
    path: &Path,
    exclusive: impl FnOnce(NamedTempFile, &Path) -> Result<File, PersistError>,
) -> Result<File, PersistError> {
    match exclusive(temp, path) {
        Err(failed) if unsupported(&failed.error) => match fs::symlink_metadata(path) {
            Ok(_) => Err(PersistError {
                error: io::ErrorKind::AlreadyExists.into(),
                file: failed.file,
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => failed.file.persist(path),
            Err(error) => Err(PersistError {
                error,
                file: failed.file,
            }),
        },
        done => done,
    }
}

/// The refusal of a file system that has no exclusive rename and no hard links: `ENOTSUP`
/// or `EOPNOTSUPP`, which std gives no kind of its own.
fn unsupported(error: &io::Error) -> bool {
    #[cfg(unix)]
    {
        use rustix::io::Errno;
        let codes = [
            Errno::NOTSUP.raw_os_error(),
            Errno::OPNOTSUPP.raw_os_error(),
        ];
        error
            .raw_os_error()
            .is_some_and(|code| codes.contains(&code))
    }
    #[cfg(not(unix))]
    {
        error.kind() == io::ErrorKind::Unsupported
    }
}

/// What [`write()`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    /// The file now holds the bytes.
    Replaced,
    /// It held them already, and was not touched: its modified time is as it was.
    Unchanged,
}

/// Replaces the file at `path` with `bytes`, or makes it:
///
/// - nothing is written, and the file not touched, when it already holds `bytes`
///   ([`Written::Unchanged`]);
/// - otherwise they are written to a hidden temporary in its folder
///   ([`temporary::create`]), flushed, synced and renamed over `path`, the rename tried
///   again for about a second where Windows refuses it ([`Retry::platform`]);
/// - on an error the temporary file is removed, and the old file is as it was.
///
/// A link at `path` is replaced by the file, not written through. The folder must exist.
/// On Unix, replacing a regular file preserves its observed read, write and execute bits
/// from temporary creation onwards. Special mode bits, ownership and ACLs are not copied.
/// New files and replacements of links use the ordinary umask-filtered creation mode.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<Written> {
    let (written, _) = write_file(path, bytes)?;
    Ok(written)
}

/// [`write`](fn@write), with the metadata of the file it wrote, read from the file itself
/// once it is renamed into place, so another program's file at `path` after it is never
/// taken for it; `None` where the file held the bytes already ([`Written::Unchanged`]), or
/// where it is written but its metadata could not be read, with a warning: once the file
/// is in place nothing turns into an error, which would say the old file is as it was.
pub fn write_metadata(path: &Path, bytes: &[u8]) -> io::Result<(Written, Option<fs::Metadata>)> {
    let (written, file) = write_file(path, bytes)?;
    let metadata = file.and_then(|file| written_metadata(path, file.metadata()));
    Ok((written, metadata))
}

/// [`write`](fn@write), the file replaced only where `still` says it may be, asked just
/// before each try of the rename, once the bytes are in the temporary, flushed and synced:
/// so a caller's check that the file is as it read it, made before the write, is made again
/// as late as it can be. `Ok(None)` where it says no, nothing replaced and the temporary
/// removed; its error likewise. No portable rename replaces a file only where it is still as
/// it was, so another program's write between the last check and the rename is replaced
/// all the same: the window is narrowed to that, never closed. A file that holds `bytes`
/// already is left as it is, [`Written::Unchanged`], with no check.
pub fn write_if(
    path: &Path,
    bytes: &[u8],
    mut still: impl FnMut() -> io::Result<bool>,
) -> io::Result<Option<Written>> {
    let written = write_with(
        path,
        bytes,
        Retry::platform(),
        |file, bytes| file.write_all(bytes),
        |temp, path| match still() {
            Ok(true) => temp.persist(path),
            Ok(false) => Err(PersistError {
                error: io::Error::other(Refused),
                file: temp,
            }),
            Err(error) => Err(PersistError { error, file: temp }),
        },
    );
    match written {
        Ok((written, _)) => Ok(Some(written)),
        Err(error) if error.get_ref().is_some_and(|inner| inner.is::<Refused>()) => Ok(None),
        Err(error) => Err(error),
    }
}

/// What [`write_if`]'s rename fails with where its check says no, never a refusal that passes,
/// so it is not tried again.
#[derive(Debug)]
struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the file changed before it was replaced")
    }
}

impl std::error::Error for Refused {}

/// [`write_with`] as [`write`](fn@write) does it: the bytes written whole, the rename
/// tried again as the platform needs.
fn write_file(path: &Path, bytes: &[u8]) -> io::Result<(Written, Option<File>)> {
    write_with(
        path,
        bytes,
        Retry::platform(),
        |file, bytes| file.write_all(bytes),
        |temp, path| temp.persist(path),
    )
}

/// The metadata `read` of the file just renamed into place at `path`, or none, with a
/// warning, where it could not be read: the file is written all the same.
fn written_metadata(path: &Path, read: io::Result<fs::Metadata>) -> Option<fs::Metadata> {
    read.inspect_err(|e| {
        let path = path.display();
        tracing::warn!("{path}: written, its metadata not read: {e}");
    })
    .ok()
}

/// [`write()`] with its two steps given, so that a test can fail the one and refuse the
/// other: `put` writes the bytes into the temporary, `rename` moves it over `path`.
fn write_with(
    path: &Path,
    bytes: &[u8],
    retry: Retry,
    put: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    rename: impl FnMut(NamedTempFile, &Path) -> Result<File, PersistError>,
) -> io::Result<(Written, Option<File>)> {
    if holds(path, bytes) {
        return Ok((Written::Unchanged, None));
    }
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the path has no file name"))?;
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    #[cfg(unix)]
    let permissions = replacement_permissions(path)?;
    #[cfg(not(unix))]
    let permissions = None;
    // Dropped on any error below, which removes it. Restrict creation itself: a reader
    // must not be able to open a permissive temporary before it receives private bytes.
    let mut temp =
        temporary::create_with_permissions(folder, &name.to_string_lossy(), permissions.clone())?;
    if let Some(permissions) = permissions {
        // Creation applies umask; restore the destination's exact access bits before
        // writing, including when the current umask is more restrictive than before.
        temp.as_file().set_permissions(permissions)?;
    }
    put(temp.as_file_mut(), bytes)?;
    temp.as_file_mut().flush()?;
    temp.as_file().sync_all()?;
    let file = persist_retrying(temp, path, retry, rename).map_err(|failed| failed.error)?;
    Ok((Written::Replaced, Some(file)))
}

#[cfg(unix)]
fn replacement_permissions(path: &Path) -> io::Result<Option<fs::Permissions>> {
    use std::os::unix::fs::PermissionsExt;

    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(fs::Permissions::from_mode(
            meta.permissions().mode() & 0o777,
        ))),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether the file at `path` is there and holds exactly `bytes`.
fn holds(path: &Path, bytes: &[u8]) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == bytes.len() as u64)
        && fs::read(path).is_ok_and(|found| found == bytes)
}

#[cfg(test)]
mod tests;
