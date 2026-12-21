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

//! The check for updates (decision 149), behind the `update` feature: the channel's
//! version list, `update.toml`, and its signature, `update.toml.minisig`, fetched whole
//! from the channel's fixed URL through the [`Downloader`], never GitHub's API.
//!
//! - [`check`] fetches the two files and hands their bytes to [`offered`], which does the
//!   rest with no network: the list is used only where minisign's signature over its exact
//!   bytes verifies against a key its caller trusts, each channel's app trusting its own
//!   keys alone, and only where its version is newer than the running one by decision
//!   44's order; then this install's package is picked by its kind and architecture.
//! - [`Channel::keys`] holds the public keys each channel trusts, read from
//!   `data/update-keys.toml`.
//! - An [`Update`] with no [`Package`] is a newer version the list has no package of
//!   this install for: the person is sent to its download page.
//!
//! The list, written and signed by the channel's workflow; a field it does not know is
//! ignored, so a later list still reads:
//!
//! ```toml
//! version = "0.2.0"
//! notes = "https://github.com/apertrust/apertrust/releases/tag/release-0.2.0"
//! download_page = "https://apertrust.org/download/"
//!
//! # One table for each package kind and architecture, as the package records them.
//! [packages.nsis.x86_64]
//! url = "https://github.com/apertrust/apertrust/releases/download/release-0.2.0/…"
//! size = 98765432
//! sha256 = "a1b2c3d4…"
//! ```

use std::collections::BTreeMap;

use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

use crate::download::{self, Downloader, Pinned};

mod keys;
mod version;

use version::Version;

/// The longest version list read, far more than one holds.
const LIST_LIMIT: u64 = 64 * 1024;
/// The longest signature read: a post-quantum SLH-DSA one, the channels', is under 11 KiB.
const SIGNATURE_LIMIT: u64 = 16 * 1024;

/// Where a build's updates come from, each with keys of its own (decision 149).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Apertrust Nightly's: the `nightly` release.
    Nightly,
    /// Apertrust's: its latest release, which GitHub redirects to with no API call.
    Release,
}

impl Channel {
    /// The channel's version list and its signature, each a fixed URL.
    pub const fn urls(self) -> (&'static str, &'static str) {
        match self {
            Channel::Nightly => (
                "https://github.com/apertrust/apertrust/releases/download/nightly/update.toml",
                "https://github.com/apertrust/apertrust/releases/download/nightly/update.toml.minisig",
            ),
            Channel::Release => (
                "https://github.com/apertrust/apertrust/releases/latest/download/update.toml",
                "https://github.com/apertrust/apertrust/releases/latest/download/update.toml.minisig",
            ),
        }
    }
}

/// The running build, as the check compares and picks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Install<'a> {
    /// Its version (`Program::version`), decision 44's.
    pub version: &'a str,
    /// Its package's kind, as the package records it at build time: a key of the list's
    /// `packages`, the word `tools/package.sh` writes (`app`, `nsis`, `appimage`, …; docs/packaging.md).
    pub kind: &'a str,
    /// Its architecture as Rust names it (`std::env::consts::ARCH`): `x86_64`, `aarch64`.
    pub arch: &'a str,
}

/// A newer version than the running one, as its verified list names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: String,
    /// The link to the release's notes.
    pub notes: String,
    /// The page that picks the package for the person's system, `https://apertrust.org/download/`.
    pub download_page: String,
    /// This install's package, or none where the list names none for its kind and
    /// architecture.
    pub package: Option<Package>,
}

/// A package the list names, checked as a pinned file when it is downloaded.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Package {
    pub url: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256, 64 hex digits.
    pub sha256: String,
}

impl Package {
    /// The package as the downloader fetches it, its pin taken from the verified list.
    pub fn pinned(&self) -> Pinned<'_> {
        Pinned {
            url: &self.url,
            size: self.size,
            sha256: &self.sha256,
        }
    }
}

/// Why a check found nothing to offer, as a person needs to be told.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The list or its signature could not be fetched.
    #[error(transparent)]
    Download(#[from] download::Error),
    /// A trusted key is not a minisign public key: a mistake in the build.
    #[error("{key:?} is not a minisign public key")]
    Key { key: String },
    /// The signature is not minisign's, or verifies with none of the trusted keys, so the
    /// list is not used.
    #[error("the version list's signature does not verify: {reason}")]
    Signature { reason: String },
    /// The list, its signature verified, is not the format: not TOML, a field missing, or
    /// a version that is not decision 44's.
    #[error("the version list cannot be read: {reason}")]
    List { reason: String },
    /// The running version is not decision 44's, as a packager's own may be, so there is
    /// nothing to compare it with.
    #[error("the running version {version:?} cannot be compared")]
    Version { version: String },
}

/// The version list as `update.toml` holds it.
#[derive(Debug, Deserialize)]
struct List {
    version: String,
    notes: String,
    download_page: String,
    /// Each package kind's packages, by architecture.
    #[serde(default)]
    packages: BTreeMap<String, BTreeMap<String, Package>>,
}

/// Fetches `channel`'s version list and its signature with `downloader` and offers what
/// [`offered`] offers. Blocking: run it on a job's thread.
pub fn check(
    downloader: &Downloader,
    channel: Channel,
    keys: &[&str],
    install: &Install,
) -> Result<Option<Update>, Error> {
    let (list_url, signature_url) = channel.urls();
    let list = downloader.read(list_url, LIST_LIMIT)?;
    let signature = downloader.read(signature_url, SIGNATURE_LIMIT)?;
    offered(&list, &signature, keys, install)
}

/// The update a version list offers `install`: none where its version is the running one
/// or older. `list` is `update.toml`'s bytes, `signature` `update.toml.minisig`'s, and
/// `keys` the channel's trusted public keys, each minisign's in base64, SLH-DSA's
/// (`U0…`) as the channels' are; a key verifies only signatures of its own algorithm, and
/// a legacy Ed25519 signature, not pre-hashed, is refused.
pub fn offered(
    list: &[u8],
    signature: &[u8],
    keys: &[&str],
    install: &Install,
) -> Result<Option<Update>, Error> {
    verify(list, signature, keys)?;
    let (list, newest) = List::read(list)?;
    let running = Version::parse(install.version).ok_or_else(|| Error::Version {
        version: install.version.to_owned(),
    })?;
    if newest <= running {
        return Ok(None);
    }
    let package = list
        .packages
        .get(install.kind)
        .and_then(|arches| arches.get(install.arch))
        .cloned();
    Ok(Some(Update {
        version: list.version,
        notes: list.notes,
        download_page: list.download_page,
        package,
    }))
}

/// Whether `signature` is one of `keys`' over `list`'s exact bytes.
fn verify(list: &[u8], signature: &[u8], keys: &[&str]) -> Result<(), Error> {
    let refused = |reason: String| Error::Signature { reason };
    let signature = std::str::from_utf8(signature)
        .map_err(|_| refused("it is not text".into()))
        .and_then(|text| Signature::decode(text).map_err(|error| refused(error.to_string())))?;
    let mut reason = "it is signed by none of the keys this build trusts".to_owned();
    for key in keys {
        let trusted = PublicKey::from_base64(key).map_err(|_| Error::Key {
            key: (*key).to_owned(),
        })?;
        match trusted.verify(list, &signature, false) {
            Ok(()) => return Ok(()),
            // Another key's signature: the next key may be the one.
            Err(minisign_verify::Error::UnexpectedKeyId) => {}
            Err(error) => reason = error.to_string(),
        }
    }
    Err(refused(reason))
}

impl List {
    /// The list in `bytes`, with its version in decision 44's order.
    fn read(bytes: &[u8]) -> Result<(List, Version), Error> {
        let malformed = |reason: String| Error::List { reason };
        let text = std::str::from_utf8(bytes).map_err(|error| malformed(error.to_string()))?;
        let list: List = toml::from_str(text).map_err(|error| malformed(error.to_string()))?;
        let version = Version::parse(&list.version).ok_or_else(|| {
            malformed(format!(
                "its version {:?} is not decision 44's",
                list.version
            ))
        })?;
        Ok((list, version))
    }
}

#[cfg(test)]
mod tests;
