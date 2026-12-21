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

//! The macOS app's installer (decision 149; `docs/packaging.md`, The macOS app's updates):
//! the running app bundle replaced by the package a verified version list names, a
//! `<package>-<version>-macos-<arch>.app.tar.gz` whose only top-level entry is the bundle.
//!
//! - **Whether the bundle can be replaced** is decided before anything is downloaded
//!   ([`here`], [`replaceable`]). The bundle is found from the executable, whatever the
//!   person renamed it to ([`Bundle::of`]). It cannot be replaced where macOS runs it
//!   translocated, where its disk is read-only (its disk image), where this user cannot
//!   write its folder, or where another user owns it ([`Blocked`]).
//! - **Everything happens beside the bundle,** on its volume, so each rename is atomic:
//!   the download and its unpacking in the hidden staging folder `.<name>.update`, the
//!   running bundle moved aside to `.<name>.old` ([`Bundle`]).
//! - **The package is checked** once unpacked by `/usr/bin/tar` ([`install`]): one `.app`
//!   alone, its `CFBundleIdentifier` the running bundle's (so a release never replaces
//!   Apertrust Nightly, nor the reverse), and its `package-kind` `app`. Any failure deletes
//!   the staging folder and leaves the running bundle as it was.
//! - **The swap** renames the running bundle aside and the new one into its place, and on
//!   an error renames the running one back ([`swap`]); where that fails too, the staging
//!   folder is kept, the new bundle in it, and its path logged. The old bundle is deleted once this
//!   process has ended, by the helper that then opens the new one (`update::helper`), and
//!   what an interrupted update left is removed at the next start ([`clean`]).
//!
//! Nothing here needs macOS to build or to be tested, so its tests run on every platform
//! that has `/usr/bin/tar`; only the `app` package kind, which macOS's package alone
//! writes, reaches it.

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::package::{self, PackageKind};

/// The `tar` that unpacks the package: the system's, never one found on `PATH`.
pub const TAR: &str = "/usr/bin/tar";

/// The download's name in the staging folder.
const PACKAGE: &str = "update.tar.gz";
/// The folder in the staging folder the package is unpacked into.
const UNPACKED: &str = "unpacked";

/// The running app bundle, `…/<name>.app`, and the hidden siblings an update uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    path: PathBuf,
}

impl Bundle {
    /// The bundle the executable `exe` runs in: `<name>.app` where `exe` is in its
    /// `Contents/MacOS`, whatever the name.
    pub fn of(exe: &Path) -> Option<Bundle> {
        crate::restart::bundle(exe).map(|path| Bundle { path })
    }

    /// The bundle at `path`, a test's.
    #[cfg(test)]
    pub fn at(path: PathBuf) -> Bundle {
        Bundle { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The folder the bundle is in.
    fn parent(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("/"))
    }

    /// The hidden sibling `.<name><suffix>`.
    fn sibling(&self, suffix: &str) -> PathBuf {
        let mut name = OsString::from(".");
        name.push(self.path.file_name().unwrap_or_default());
        name.push(suffix);
        self.parent().join(name)
    }

    /// The staging folder, `.<name>.update`: the download and its unpacking.
    pub fn staging(&self) -> PathBuf {
        self.sibling(".update")
    }

    /// Where the running bundle goes while the new one takes its place, `.<name>.old`.
    pub fn aside(&self) -> PathBuf {
        self.sibling(".old")
    }

    /// Where the package is downloaded to, in the staging folder.
    pub fn package(&self) -> PathBuf {
        self.staging().join(PACKAGE)
    }
}

/// Why the running bundle cannot be replaced, so the download page is offered instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// The executable is in no app bundle.
    NotInBundle,
    /// macOS runs the app from a temporary copy (App Translocation), as it does an app
    /// opened where it was downloaded until it is moved.
    Translocated,
    /// The bundle's disk cannot be written, as its disk image's.
    ReadOnly,
    /// This user cannot write the folder the bundle is in.
    NotWritable,
    /// Another user owns the bundle, as an app another user put in `/Applications`.
    NotOwner,
}

impl Blocked {
    /// The message that says why, in the alert about a newer version.
    pub fn message(self) -> &'static str {
        match self {
            Blocked::NotInBundle => "alert-update-way-blocked-bundle",
            Blocked::Translocated => "alert-update-way-blocked-translocated",
            Blocked::ReadOnly => "alert-update-way-blocked-read-only",
            Blocked::NotWritable => "alert-update-way-blocked-folder",
            Blocked::NotOwner => "alert-update-way-blocked-owner",
        }
    }
}

/// What decides whether a bundle can be replaced, as the disk answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Facts {
    /// Whether the bundle's path is one of App Translocation's.
    pub translocated: bool,
    /// The trial file made in the bundle's folder: the user id that owns it, this
    /// process's (none where the system has none), or why it could not be made.
    pub probe: Result<Option<u32>, io::ErrorKind>,
    /// The user id that owns the bundle, none where the system has none.
    pub owner: Option<u32>,
}

/// Whether a bundle with `facts` can be replaced, and why not.
pub(crate) fn decide(facts: &Facts) -> Result<(), Blocked> {
    if facts.translocated {
        return Err(Blocked::Translocated);
    }
    match facts.probe {
        Err(io::ErrorKind::ReadOnlyFilesystem) => Err(Blocked::ReadOnly),
        Err(_) => Err(Blocked::NotWritable),
        Ok(Some(me)) if facts.owner.is_some_and(|owner| owner != me) => Err(Blocked::NotOwner),
        Ok(_) => Ok(()),
    }
}

/// The running bundle, where it can be replaced. Blocking: the check's thread's.
pub fn here() -> Result<Bundle, Blocked> {
    let exe = std::env::current_exe().map_err(|_| Blocked::NotInBundle)?;
    let bundle = Bundle::of(&exe).ok_or(Blocked::NotInBundle)?;
    replaceable(&bundle)?;
    Ok(bundle)
}

/// Whether `bundle` can be replaced: a trial file made in its folder, and removed, says
/// whether this user can write there and who this user is.
pub fn replaceable(bundle: &Bundle) -> Result<(), Blocked> {
    let translocated = bundle
        .path
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation");
    let owner = fs::symlink_metadata(&bundle.path)
        .ok()
        .and_then(|meta| owner(&meta));
    let facts = Facts {
        translocated,
        probe: probe(bundle),
        owner,
    };
    let decided = decide(&facts);
    if let Err(blocked) = decided {
        tracing::info!(target: "control", "update: {} cannot be replaced: {blocked:?}", bundle.path.display());
    }
    decided
}

/// The trial file `.<name>.probe-<pid>` in the bundle's folder: made new, its owner read,
/// and removed.
fn probe(bundle: &Bundle) -> Result<Option<u32>, io::ErrorKind> {
    let path = bundle.sibling(&format!(".probe-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| error.kind())?;
    let me = file.metadata().ok().and_then(|meta| owner(&meta));
    drop(file);
    let _ = fs::remove_file(&path);
    Ok(me)
}

#[cfg(unix)]
fn owner(meta: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::MetadataExt as _;
    Some(meta.uid())
}

#[cfg(not(unix))]
fn owner(_: &fs::Metadata) -> Option<u32> {
    None
}

/// Why an update could not be installed, the running bundle as it was.
#[derive(Debug)]
pub enum Error {
    /// A file or folder of the update could not be read, made or removed.
    File { path: PathBuf, source: io::Error },
    /// `tar` could not unpack the package, in its words.
    Unpack(String),
    /// The package holds `apps` apps and `others` other entries at its top, not one app
    /// alone.
    NotOneApp { apps: usize, others: usize },
    /// The app's `Info.plist` names no `CFBundleIdentifier` this reader can read.
    Identifier { path: PathBuf },
    /// The package is another app: `found`, not the running `expected`.
    OtherApp { expected: String, found: String },
    /// The package is not the macOS app's: its `package-kind` says `found`.
    Kind { found: String },
    /// The running bundle could not be moved aside, or the new one into its place; the
    /// running one is back where it was.
    Swap(io::Error),
    /// The new bundle could not be moved into place, nor the running one back: it is at
    /// `aside`, and the new one, kept, at `staged`.
    Restore {
        aside: PathBuf,
        staged: PathBuf,
        source: io::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::File { path, source } => write!(f, "{}: {source}", path.display()),
            Error::Unpack(reason) => write!(f, "the package can't be unpacked: {reason}"),
            Error::NotOneApp { apps, others } => write!(
                f,
                "the package holds {apps} apps and {others} other files, not one app alone"
            ),
            Error::Identifier { path } => {
                write!(f, "{} names no bundle identifier", path.display())
            }
            Error::OtherApp { expected, found } => {
                write!(f, "the package is {found}, not {expected}")
            }
            Error::Kind { found } => {
                write!(f, "the package is for {found:?}, not the macOS app")
            }
            Error::Swap(source) => write!(f, "the app could not be replaced: {source}"),
            Error::Restore {
                aside,
                staged,
                source,
            } => write!(
                f,
                "the app could not be put back, it is at {} and the new one at {}: {source}",
                aside.display(),
                staged.display()
            ),
        }
    }
}

/// Installs the package downloaded to [`Bundle::package`] in place of `bundle`: unpacked,
/// checked and swapped in, the staging folder deleted either way but where neither app is
/// in place, the new one kept in it ([`Error::Restore`]). Blocking: a thread's.
pub fn install(bundle: &Bundle) -> Result<(), Error> {
    install_with(bundle, Path::new(TAR), &mut |from, to| fs::rename(from, to))
}

/// [`install`] with `tar` and `rename`, a test's.
pub(crate) fn install_with(
    bundle: &Bundle,
    tar: &Path,
    rename: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), Error> {
    let installed = unpack(bundle, tar).and_then(|staged| {
        check(&staged, &bundle.path)?;
        remove(&bundle.aside())?;
        swap(&bundle.path, &staged, &bundle.aside(), rename)
    });
    let staging = bundle.staging();
    if let Err(Error::Restore { staged, .. }) = &installed {
        tracing::error!(target: "control", "update: the new app kept at {}", staged.display());
        return installed;
    }
    if let Err(error) = remove(&staging) {
        tracing::warn!(target: "control", "update: staging not removed: {error}");
    }
    installed
}

/// Unpacks the package into the staging folder with `tar` and gives the one app in it.
fn unpack(bundle: &Bundle, tar: &Path) -> Result<PathBuf, Error> {
    let into = bundle.staging().join(UNPACKED);
    remove(&into)?;
    fs::create_dir(&into).map_err(|source| Error::File {
        path: into.clone(),
        source,
    })?;
    let package = bundle.package();
    let output = Command::new(tar)
        .arg("-xzf")
        .arg(&package)
        .arg("-C")
        .arg(&into)
        .stdin(Stdio::null())
        .output()
        .map_err(|source| Error::File {
            path: tar.to_owned(),
            source,
        })?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let reason = if said.is_empty() {
            output.status.to_string()
        } else {
            said
        };
        return Err(Error::Unpack(reason));
    }
    one_app(&into)
}

/// The one app in `folder`, a real folder named `*.app`, alone at its top.
fn one_app(folder: &Path) -> Result<PathBuf, Error> {
    let entries = fs::read_dir(folder).map_err(|source| Error::File {
        path: folder.to_owned(),
        source,
    })?;
    let (mut apps, mut others) = (Vec::new(), 0);
    for entry in entries {
        let entry = entry.map_err(|source| Error::File {
            path: folder.to_owned(),
            source,
        })?;
        let path = entry.path();
        let is_app = path.extension().is_some_and(|ext| ext == "app")
            && entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_app {
            apps.push(path);
        } else {
            others += 1;
        }
    }
    if apps.len() == 1 && others == 0 {
        Ok(apps.remove(0))
    } else {
        let apps = apps.len();
        Err(Error::NotOneApp { apps, others })
    }
}

/// Whether the app `staged` may replace the running `running`: the same bundle identifier,
/// and the macOS app's package kind.
fn check(staged: &Path, running: &Path) -> Result<(), Error> {
    let expected = identifier(running)?;
    let found = identifier(staged)?;
    if found != expected {
        return Err(Error::OtherApp { expected, found });
    }
    let kind = staged.join("Contents/Resources").join(package::FILE);
    let word = fs::read_to_string(&kind).map_err(|source| Error::File { path: kind, source })?;
    if PackageKind::parse(&word) != Some(PackageKind::App) {
        return Err(Error::Kind {
            found: word.trim().to_owned(),
        });
    }
    Ok(())
}

/// The `CFBundleIdentifier` of the app `bundle`, read from its `Contents/Info.plist`.
fn identifier(bundle: &Path) -> Result<String, Error> {
    let path = bundle.join("Contents/Info.plist");
    let text = fs::read_to_string(&path).map_err(|source| Error::File {
        path: path.clone(),
        source,
    })?;
    plist_string(&text, "CFBundleIdentifier").ok_or(Error::Identifier { path })
}

/// The string an XML property list's `text` holds under `key` at any depth, as
/// `<key>KEY</key>` followed by `<string>VALUE</string>`. A binary property list, which
/// the packages never hold, reads as none. Its entities are left as written, as both sides
/// of a comparison are read the same way.
fn plist_string(text: &str, key: &str) -> Option<String> {
    let named = format!("<key>{key}</key>");
    let after = &text[text.find(&named)? + named.len()..];
    let value = after.trim_start().strip_prefix("<string>")?;
    let end = value.find("</string>")?;
    Some(value[..end].trim().to_owned()).filter(|value| !value.is_empty())
}

/// Moves the running bundle `running` to `aside` and the new `staged` one into its place
/// with `rename`; on an error, `running` back where it was.
fn swap(
    running: &Path,
    staged: &Path,
    aside: &Path,
    rename: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), Error> {
    rename(running, aside).map_err(Error::Swap)?;
    let Err(error) = rename(staged, running) else {
        return Ok(());
    };
    match rename(aside, running) {
        Ok(()) => Err(Error::Swap(error)),
        Err(source) => {
            let (aside, staged) = (aside.to_owned(), staged.to_owned());
            tracing::error!(target: "control", "update: the app is at {}: {source}", aside.display());
            Err(Error::Restore {
                aside,
                staged,
                source,
            })
        }
    }
}

/// Removes what an update left beside `bundle`: the old bundle a helper did not delete and
/// a staging folder. Blocking: a thread's at the start. A failure is logged.
pub fn clean(bundle: &Bundle) {
    for left in [bundle.aside(), bundle.staging()] {
        match remove(&left) {
            Ok(()) => {}
            Err(error) => tracing::warn!(target: "control", "update: not removed: {error}"),
        }
    }
}

/// [`clean`] beside the running bundle, on a thread of its own, where this install is the
/// macOS app.
pub fn clean_at_start() {
    if package::kind() != Some(PackageKind::App) {
        return;
    }
    let Some(bundle) = std::env::current_exe().ok().as_deref().and_then(Bundle::of) else {
        return;
    };
    let started = std::thread::Builder::new()
        .name("update leftovers".into())
        .spawn(move || clean(&bundle));
    if let Err(error) = started {
        tracing::warn!(target: "control", "update: leftovers not looked for: no thread: {error}");
    }
}

/// Removes the folder at `path` and all it holds, already gone or not.
fn remove(path: &Path) -> Result<(), Error> {
    match fs::remove_dir_all(path) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(Error::File {
            path: path.to_owned(),
            source,
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
