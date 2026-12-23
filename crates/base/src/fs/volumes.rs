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

//! What the system tells of the volume a file is on: its device, where the system gives
//! one cheaply, and the folder it is mounted at.

use std::fs;
use std::path::{Path, PathBuf};

use crate::platform;

/// The device the file or folder at `path` is on, links followed: its `st_dev` on Unix,
/// none where its metadata cannot be read; on Windows none, asked with no call.
pub fn device(path: &Path) -> Option<u64> {
    platform::device(path)
}

/// The device the item `entry` names is on, a link's own, as [`device`].
pub fn entry_device(entry: &fs::DirEntry) -> Option<u64> {
    platform::entry_device(entry)
}

/// The mount point of the volume `path` is on, as the system tells it: on Unix the last
/// folder on its device walking up from it, none where its metadata cannot be read; on
/// Windows its root, a drive's (`E:\`) or a share's (`\\server\share\`), none for a path
/// with no root.
pub fn mount_point(path: &Path) -> Option<PathBuf> {
    platform::mount_point(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder and a subfolder of it are on one device, and its mount point holds it,
    /// wherever the test runs.
    #[test]
    fn a_folder_is_on_its_parent_s_device_under_its_mount_point() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("Day")).unwrap();
        let entry = (fs::read_dir(dir.path()).unwrap()).next().unwrap().unwrap();
        assert_eq!(entry_device(&entry), device(dir.path()));
        let mount = mount_point(dir.path()).expect("a mount point");
        assert!(dir.path().starts_with(&mount), "{mount:?}");
    }
}
