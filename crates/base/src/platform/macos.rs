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

//! macOS's part of the base's platform module: `F_NOCACHE` and `F_FULLFSYNC`, the file
//! flags Finder reads, its packages, the platform folder's name, and Finder's command.

use std::fs;
#[cfg(any(feature = "fs", test))]
use std::fs::File;
#[cfg(any(feature = "fs", feature = "testing", test))]
use std::io;
use std::os::macos::fs::MetadataExt as _;
#[cfg(any(feature = "process", feature = "testing", test))]
use std::path::Path;

pub(crate) use super::unix::*;
#[cfg(any(feature = "fs", test))]
use crate::fs::MountFacts;
use crate::settings::Platform;

/// macOS.
pub(crate) const PLATFORM: Platform = Platform::Mac;

/// The system's machine id, through `machine-uid`.
#[cfg(any(feature = "machine", test))]
pub(crate) fn machine_id() -> Result<String, Box<dyn std::error::Error>> {
    machine_uid::get()
}

/// None: the system's list of disks holds every mount.
#[cfg(any(feature = "fs", test))]
pub(crate) fn mount_table() -> Option<io::Result<String>> {
    None
}

/// Nothing: the system's list of disks has asked every mount it gives.
#[cfg(any(feature = "fs", test))]
pub(crate) fn ask_mount(point: &std::path::Path) -> MountFacts {
    let _ = point;
    MountFacts::default()
}

/// APFS and HFS+ volumes fold a name's case unless made otherwise.
pub(crate) const CASE_INSENSITIVE: bool = true;

/// APFS and HFS+ volumes open a name under any Unicode form of it, composed or decomposed.
pub(crate) const FORM_INSENSITIVE: bool = true;

/// The extensions of the Mac's packages, folders Finder shows as one file.
pub(crate) const PACKAGE_EXTENSIONS: &[&str] =
    &["app", "bundle", "framework", "photoslibrary", "plugin"];

/// Whether Finder's hidden flag is set on the folder `entry` names, from one `lstat`; a
/// folder whose flags cannot be read is shown.
pub(crate) fn hidden_by_flag(entry: &fs::DirEntry) -> bool {
    /// `UF_HIDDEN` in `<sys/stat.h>`: Finder hides the item.
    const UF_HIDDEN: u32 = 0x8000;
    entry
        .metadata()
        .is_ok_and(|meta| meta.st_flags() & UF_HIDDEN != 0)
}

/// The file's flags, `st_flags`.
pub(crate) fn file_flags(metadata: &fs::Metadata) -> Option<u32> {
    Some(metadata.st_flags())
}

/// None: Windows' attributes are not the Mac's.
pub(crate) fn file_attributes(metadata: &fs::Metadata) -> Option<u32> {
    let _ = metadata;
    None
}

/// The platform folder is named as the app is, `Apertrust`.
#[cfg(any(feature = "folders", test))]
pub(crate) const FOLDER_IN_LOWER_CASE: bool = false;

/// The folder the package keeps its resources in for the executable `exe`, beside its
/// kind's file (`folders::package_resources`): `Contents/Resources/` of the app bundle
/// whose `Contents/MacOS` holds it.
#[cfg(any(feature = "folders", test))]
pub(crate) fn package_resources(exe: &std::path::Path) -> Result<std::path::PathBuf, &'static str> {
    let folder = exe.parent().ok_or("the program is in no folder")?;
    Ok(folder.join("../Resources"))
}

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

/// Finder, through `open`: the folder opened with the file at `path` selected (`-R`), or
/// the folder at `path` itself.
#[cfg(any(feature = "process", test))]
pub(crate) fn file_manager(path: &Path, select: bool) -> (&'static str, Vec<std::ffi::OsString>) {
    let mut args = Vec::new();
    if select {
        args.push("-R".into());
    }
    args.push(path.into());
    ("open", args)
}

/// Gives `path` the flag Finder hides by, with `chflags hidden`.
#[cfg(any(feature = "testing", test))]
pub(crate) fn hide(path: &Path) -> io::Result<bool> {
    let hidden = std::process::Command::new("chflags")
        .arg("hidden")
        .arg(path)
        .status()?;
    if hidden.success() {
        Ok(true)
    } else {
        Err(io::Error::other(format!("chflags hidden: {hidden}")))
    }
}

/// A development build's platform folder, as `directories` names it here.
#[cfg(test)]
pub(crate) const NIGHTLY_FOLDER: &str = "Apertrust Nightly";

/// The end of the stable build's cache folder, where `directories` puts it.
#[cfg(test)]
pub(crate) const CACHE_ENDS: &str = "Library/Caches/Apertrust";

#[cfg(test)]
mod tests;
