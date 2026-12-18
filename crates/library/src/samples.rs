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

//! The sample photos (decision 129): a release of `apertrust/apertrust-sample-photos`,
//! its zip downloaded through base's downloader and unpacked into Apertrust Sample Photos
//! in a folder its caller names, the Pictures folder.
//!
//! - [`release`]: the release `samples.release` names, the build's where it is unset or 0,
//!   looked up from its own downloads, never GitHub's API ([`Release::look_up`]): its zip's
//!   SHA-256 from the release's `SHA256SUMS`, its size from a `HEAD` on the zip.
//! - [`get`]: the folder there already returned at once, unless it is to be replaced; else
//!   the zip fetched beside it, checked against the release looked up, unpacked into a
//!   hidden folder beside it, an entry whose path would leave that folder refused, its one
//!   top folder renamed into place, or, replacing, each of its files moved over the file of
//!   the same path in the folder there, which keeps every other file; the zip and the
//!   hidden folder deleted. A failure or a cancel of a first get leaves no folder at the
//!   destination; of a replace, it leaves the folder there as it was where it comes before
//!   the moves, and a move that fails leaves the files moved before it replaced, each
//!   whole. A cancelled download keeps its partial file, which the next
//!   [`get`] of the same release resumes, while a zip that has arrived is removed, whether
//!   it unpacked, failed to or was cancelled unpacking.
//!
//! Blocking, on its caller's thread, a job's (decision 57).

use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Component, Path, PathBuf};

use apertrust_base::download::{self, Downloader, Pinned};
use serde::{Deserialize, Serialize};

/// The release this build downloads, by its number alone: raised when the sample
/// repository publishes a set the build needs (decision 129).
const PINNED: u32 = 1;

/// Where each release's files are, its zip and its `SHA256SUMS`, before its tag.
pub const DOWNLOADS: &str =
    "https://github.com/apertrust/apertrust-sample-photos/releases/download";
/// The most of a release's `SHA256SUMS` that is read.
const SUMS_LIMIT: u64 = 64 * 1024;

/// The folder the photos are unpacked as, in the Pictures folder.
pub const FOLDER: &str = "Apertrust Sample Photos";

/// A release of the sample photos, as it was looked up: its number and its zip's size and
/// SHA-256. Its zip's address is no part of it: whoever gets it builds that from the number
/// and its own downloads ([`get`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub number: u32,
    pub size: u64,
    pub sha256: String,
}

/// Why the sample photos could not be got, as a person needs to be told.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The zip or the release's `SHA256SUMS` could not be downloaded, or was cancelled.
    #[error("cannot download the sample photos: {0}")]
    Download(#[from] download::Error),
    /// Release `number` could not be looked up: no `SHA256SUMS` or no zip, or no line of
    /// its `SHA256SUMS` giving the zip a SHA-256.
    #[error("release {number} of the sample photos cannot be looked up: {reason}")]
    Release { number: u32, reason: String },
    /// The zip could not be read.
    #[error("cannot read the sample photos' zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// An entry of the zip would leave the folder it is unpacked into, or is a link.
    #[error("the sample photos' zip holds {name:?}, which would leave its folder")]
    Unsafe { name: String },
    /// The zip is not one folder.
    #[error("the sample photos' zip is not one folder")]
    Layout,
    /// A file or folder could not be read, written, renamed or removed.
    #[error("{}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
}

impl Release {
    /// Release `number` as its own downloads under `downloads`, [`DOWNLOADS`] but in a
    /// test, describe it: its zip's SHA-256 from the release's `SHA256SUMS`, its size from a
    /// `HEAD` on the zip's address, through `downloader`.
    pub fn look_up(downloader: &Downloader, downloads: &str, number: u32) -> Result<Self, Error> {
        let failed = |reason: String| Error::Release { number, reason };
        // Not found: no such release or file, the release's fault rather than the
        // connection's.
        let not_found = |error| match error {
            download::Error::Status { status: 404, url } => failed(format!("{url} not found")),
            error => error.into(),
        };
        let sums = downloader
            .read(
                &format!("{downloads}/photos-{number}/SHA256SUMS"),
                SUMS_LIMIT,
            )
            .map_err(not_found)?;
        let name = zip_name(number);
        let sha256 = sha256_of(&String::from_utf8_lossy(&sums), &name)
            .ok_or_else(|| failed(format!("its SHA256SUMS gives {name} no SHA-256")))?;
        let size = downloader
            .size(&zip_url(downloads, number))
            .map_err(not_found)?;
        Ok(Self {
            number,
            size,
            sha256,
        })
    }
}

/// The release `setting`, `samples.release`, names ([`number`]), looked up under
/// `downloads`, [`DOWNLOADS`] but in a test ([`Release::look_up`]).
pub fn release(
    downloader: &Downloader,
    downloads: &str,
    setting: Option<u32>,
) -> Result<Release, Error> {
    Release::look_up(downloader, downloads, number(setting))
}

/// The number of the release `setting`, `samples.release`, names: the build's where it is
/// unset or 0.
pub fn number(setting: Option<u32>) -> u32 {
    // The setting is a whole number above 0, or unset (data/settings.schema.toml).
    setting.filter(|&number| number != 0).unwrap_or(PINNED)
}

/// The SHA-256 `sums`, in `sha256sum`'s format, gives the file `name`, in lowercase: the
/// 64 hex digits of the line naming it, before two spaces, or a space and `*` for a file
/// read as binary; none where no line names it, or its digest is no SHA-256.
fn sha256_of(sums: &str, name: &str) -> Option<String> {
    let digest = sums.lines().find_map(|line| {
        let (digest, file) = line.split_once(' ')?;
        (file.strip_prefix([' ', '*'])? == name).then_some(digest)
    })?;
    let sha256 = digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
    sha256.then(|| digest.to_ascii_lowercase())
}

/// The sample photos' folder in `parent`, the Pictures folder.
pub fn destination(parent: &Path) -> PathBuf {
    parent.join(FOLDER)
}

/// Gets `release`'s photos into Apertrust Sample Photos in `parent`, the Pictures folder,
/// and returns that folder: at once, downloading nothing, where it is there already and
/// `replace` is false. Its zip is the one under `downloads`, [`DOWNLOADS`] but in a test,
/// checked against the release's size and SHA-256. `progress` is given the zip's bytes
/// done and its size, `cancel` asked as it downloads and between the zip's entries as it
/// unpacks. With `replace`, the folder there is kept and each file of the release moved
/// over the one of the same path in it, so a file the person added stays; a failure or a
/// cancel before the moves leaves it as it was, and a move that fails leaves the files
/// moved before it replaced, each whole.
pub fn get(
    downloader: &Downloader,
    downloads: &str,
    release: &Release,
    parent: &Path,
    replace: bool,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &dyn Fn() -> bool,
) -> Result<PathBuf, Error> {
    let destination = destination(parent);
    let there = destination.try_exists().map_err(file_error(&destination))?;
    if there && !replace {
        return Ok(destination);
    }
    fs::create_dir_all(parent).map_err(file_error(parent))?;

    // Hidden beside the destination, its partial file resumed by the next get.
    let zip = parent.join(format!(".{}", zip_name(release.number)));
    let url = zip_url(downloads, release.number);
    let pinned = Pinned {
        url: &url,
        size: release.size,
        sha256: &release.sha256,
    };
    downloader.fetch(&pinned, &zip, progress, cancel)?;
    let unpacked = unpack(&zip, parent, &destination, there, cancel);
    // Removed whether it unpacked or not, so the next get fetches it again whole.
    match fs::remove_file(&zip) {
        Ok(()) => {}
        Err(error) if unpacked.is_ok() => {
            tracing::warn!("samples: cannot remove {}: {error}", zip.display());
        }
        Err(error) => return Err(file_error(&zip)(error)),
    }
    unpacked.map(|()| destination)
}

/// Unpacks the zip at `zip` into a hidden folder in `parent`, then renames its one top
/// folder to `destination`, or, where `there` is the folder already, moves its files over
/// that folder's, `cancel` asked before each entry and once more before the moves. The
/// hidden folder is removed, whatever happens.
fn unpack(
    zip: &Path,
    parent: &Path,
    destination: &Path,
    there: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<(), Error> {
    let temp = Unpacking::make(parent.join(format!(".{FOLDER}.unpacking")))?;
    let mut archive =
        zip::ZipArchive::new(BufReader::new(File::open(zip).map_err(file_error(zip))?))?;
    for index in 0..archive.len() {
        if cancel() {
            return Err(download::Error::Cancelled.into());
        }
        let mut entry = archive.by_index(index)?;
        let Some(inside) = inside(&entry) else {
            return Err(Error::Unsafe {
                name: String::from_utf8_lossy(entry.name_raw()).into_owned(),
            });
        };
        let path = temp.0.join(inside);
        if entry.is_dir() {
            fs::create_dir_all(&path).map_err(file_error(&path))?;
            continue;
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(file_error(folder))?;
        }
        let mut out = File::create(&path).map_err(file_error(&path))?;
        io::copy(&mut entry, &mut out)
            .and_then(|_| out.sync_all())
            .map_err(file_error(&path))?;
    }
    // A cancel during the last entry still stops before anything is moved.
    if cancel() {
        return Err(download::Error::Cancelled.into());
    }

    let mut tops = fs::read_dir(&temp.0)
        .and_then(Iterator::collect::<io::Result<Vec<_>>>)
        .map_err(file_error(&temp.0))?;
    let top = match tops.pop() {
        Some(top) if tops.is_empty() && top.path().is_dir() => top.path(),
        _ => return Err(Error::Layout),
    };
    if there {
        move_over(&top, destination)
    } else {
        fs::rename(&top, destination).map_err(file_error(destination))
    }
}

/// Moves each file under `from` over the file of the same path under `to`, making the
/// subfolders it needs; every other file under `to` stays.
fn move_over(from: &Path, to: &Path) -> Result<(), Error> {
    fs::create_dir_all(to).map_err(file_error(to))?;
    let entries = fs::read_dir(from).map_err(file_error(from))?;
    for entry in entries {
        let entry = entry.map_err(file_error(from))?;
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            move_over(&path, &target)?;
        } else {
            fs::rename(&path, &target).map_err(file_error(&target))?;
        }
    }
    Ok(())
}

/// Where `entry` goes in the folder it is unpacked into, none for an entry that could leave
/// it: a link, or a name that is absolute, from a separator or a drive, or has a `..`, even
/// one that comes back in, which zip's own check would take in.
fn inside<R: io::Read + ?Sized>(entry: &zip::read::ZipFile<'_, R>) -> Option<PathBuf> {
    let name = String::from_utf8_lossy(entry.name_raw());
    let absolute = name.starts_with(['/', '\\']) || name.get(1..2) == Some(":");
    if entry.is_symlink() || absolute || name.split(['/', '\\']).any(|part| part == "..") {
        return None;
    }
    entry.enclosed_name().filter(|path| {
        path.components()
            .all(|part| matches!(part, Component::Normal(_)))
    })
}

/// An error of the file or folder at `path`, for `map_err`.
fn file_error(path: &Path) -> impl FnOnce(io::Error) -> Error {
    let path = path.to_path_buf();
    move |source| Error::File { path, source }
}

/// The hidden folder a zip is unpacked into, removed as it is dropped.
struct Unpacking(PathBuf);

impl Unpacking {
    /// Makes the folder at `path`, empty: one a stopped unpacking left removed first.
    fn make(path: PathBuf) -> Result<Self, Error> {
        match fs::remove_dir_all(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(file_error(&path)(error));
            }
            _ => {}
        }
        fs::create_dir(&path).map_err(file_error(&path))?;
        Ok(Self(path))
    }
}

impl Drop for Unpacking {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            tracing::warn!("samples: cannot remove {}: {error}", self.0.display());
        }
    }
}

/// Release `number`'s zip's name.
fn zip_name(number: u32) -> String {
    format!("Apertrust-Sample-Photos-{number}.zip")
}

/// Release `number`'s zip's address under `downloads`, fixed to its tag.
fn zip_url(downloads: &str, number: u32) -> String {
    format!("{downloads}/photos-{number}/{}", zip_name(number))
}

#[cfg(test)]
mod tests;
