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
//! - [`Release::pinned`], the release this build downloads, its number, size and SHA-256
//!   written here alone; [`other_release`], whether `samples.release` names another;
//!   [`release`], the one it names, another read from GitHub's API
//!   ([`Release::from_github`]).
//! - [`get`]: the folder there already returned at once; else the zip fetched beside it,
//!   unpacked into a hidden folder beside it, an entry whose path would leave that folder
//!   refused, its one top folder renamed into place, the zip and the hidden folder deleted.
//!   A failure or a cancel leaves no folder at the destination; a cancelled download keeps
//!   its partial file, which the next [`get`] resumes, while a zip that has arrived is
//!   removed, whether it unpacked, failed to or was cancelled unpacking.
//!
//! Blocking, on its caller's thread, a job's (decision 57).

use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Component, Path, PathBuf};

use apertrust_base::download::{self, Downloader, Pinned};
use serde::Deserialize;

/// The release this build downloads: raised, with its zip's size and SHA-256, when the
/// sample repository publishes a new one (decision 129).
const PINNED: u32 = 1;
const PINNED_SIZE: u64 = 326_178_772;
const PINNED_SHA256: &str = "65b25a3aeef753ce5534f514fffefcf7a7008849efa2bd97fc47485f46ed9047";

/// Where each release's zip is, before its number.
const DOWNLOADS: &str = "https://github.com/apertrust/apertrust-sample-photos/releases/download";
/// Where GitHub's API describes a release, before its number.
const API: &str = "https://api.github.com/repos/apertrust/apertrust-sample-photos/releases/tags";
/// The most of GitHub API's answer for a release that is read.
const API_LIMIT: u64 = 1 << 20;

/// The folder the photos are unpacked as, in the Pictures folder.
pub const FOLDER: &str = "Apertrust Sample Photos";

/// A release of the sample photos: its number and its zip's address, size and SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub number: u32,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Why the sample photos could not be got, as a person needs to be told.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The zip or GitHub's answer could not be downloaded, or was cancelled.
    #[error("cannot download the sample photos: {0}")]
    Download(#[from] download::Error),
    /// GitHub's answer for a release gave no zip with its size and SHA-256.
    #[error("release {number} of the sample photos has no zip with a SHA-256: {reason}")]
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
    /// The release this build downloads.
    pub fn pinned() -> Self {
        Self {
            number: PINNED,
            url: zip_url(PINNED),
            size: PINNED_SIZE,
            sha256: PINNED_SHA256.to_owned(),
        }
    }

    /// Release `number`, its zip's size and SHA-256 as GitHub's API gives them, to try a
    /// set before a build pins it.
    pub fn from_github(downloader: &Downloader, number: u32) -> Result<Self, Error> {
        Self::from_api(downloader, &format!("{API}/photos-{number}"), number)
    }

    /// Release `number` from the API's answer at `url`: its asset of the zip's name, with
    /// its `size` and its `digest`, `sha256:` and the hex digits.
    fn from_api(downloader: &Downloader, url: &str, number: u32) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Answer {
            assets: Vec<Asset>,
        }
        #[derive(Deserialize)]
        struct Asset {
            name: String,
            size: u64,
            digest: Option<String>,
        }

        let failed = |reason: String| Error::Release { number, reason };
        // Not found: no such release, the release's fault rather than the connection's.
        let answer = downloader
            .read(url, API_LIMIT)
            .map_err(|error| match error {
                download::Error::Status { status: 404, .. } => failed("not found".to_owned()),
                error => error.into(),
            })?;
        let answer: Answer =
            serde_json::from_slice(&answer).map_err(|error| failed(error.to_string()))?;
        let name = zip_name(number);
        let asset = answer
            .assets
            .into_iter()
            .find(|asset| asset.name == name)
            .ok_or_else(|| failed(format!("no {name}")))?;
        let sha256 = asset
            .digest
            .as_deref()
            .and_then(|digest| digest.strip_prefix("sha256:"))
            .ok_or_else(|| failed(format!("{name} has no SHA-256")))?;
        Ok(Self {
            number,
            url: zip_url(number),
            size: asset.size,
            sha256: sha256.to_owned(),
        })
    }
}

/// The release `setting`, `samples.release`, names where it is not the build's: none where
/// it is unset, 0 or the build's number, so the build's pinned release is the one.
pub fn other_release(setting: Option<u32>) -> Option<u32> {
    // The setting is a whole number above 0, or unset (data/settings.schema.toml).
    setting.filter(|&number| number != 0 && number != PINNED)
}

/// The release `samples.release` names ([`other_release`]): the build's, else that release
/// as GitHub's API describes it, read through `downloader`.
pub fn release(downloader: &Downloader, setting: Option<u32>) -> Result<Release, Error> {
    match other_release(setting) {
        None => Ok(Release::pinned()),
        Some(number) => Release::from_github(downloader, number),
    }
}

/// The sample photos' folder in `parent`, the Pictures folder.
pub fn destination(parent: &Path) -> PathBuf {
    parent.join(FOLDER)
}

/// Gets `release`'s photos into Apertrust Sample Photos in `parent`, the Pictures folder,
/// and returns that folder: at once, downloading nothing, where it is there already.
/// `progress` is given the zip's bytes done and its size, `cancel` asked as it downloads
/// and between the zip's entries as it unpacks.
pub fn get(
    downloader: &Downloader,
    release: &Release,
    parent: &Path,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &dyn Fn() -> bool,
) -> Result<PathBuf, Error> {
    let destination = destination(parent);
    if destination.try_exists().map_err(file_error(&destination))? {
        return Ok(destination);
    }
    fs::create_dir_all(parent).map_err(file_error(parent))?;

    // Hidden beside the destination, its partial file resumed by the next get.
    let zip = parent.join(format!(".{}", zip_name(release.number)));
    let pinned = Pinned {
        url: &release.url,
        size: release.size,
        sha256: &release.sha256,
    };
    downloader.fetch(&pinned, &zip, progress, cancel)?;
    let unpacked = unpack(&zip, parent, &destination, cancel);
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
/// folder to `destination`, `cancel` asked before each entry. The hidden folder is removed,
/// whatever happens.
fn unpack(
    zip: &Path,
    parent: &Path,
    destination: &Path,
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

    let mut tops = fs::read_dir(&temp.0)
        .and_then(Iterator::collect::<io::Result<Vec<_>>>)
        .map_err(file_error(&temp.0))?;
    let top = match tops.pop() {
        Some(top) if tops.is_empty() && top.path().is_dir() => top.path(),
        _ => return Err(Error::Layout),
    };
    fs::rename(&top, destination).map_err(file_error(destination))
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

/// Release `number`'s zip's address, fixed to its tag.
fn zip_url(number: u32) -> String {
    format!("{DOWNLOADS}/photos-{number}/{}", zip_name(number))
}

#[cfg(test)]
mod tests;
