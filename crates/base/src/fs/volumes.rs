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
//! one cheaply, and the folder it is mounted at; and, behind the `fs` feature, the mounts
//! a system's list of disks leaves out and what is asked of one.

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
/// Windows the nearest folder walking up that a volume is mounted in, else its root, a
/// drive's (`E:\`) or a share's (`\\server\share\`), none for a path with no root.
pub fn mount_point(path: &Path) -> Option<PathBuf> {
    platform::mount_point(path)
}

/// The system's table of the mounts its list of disks leaves out: on Linux
/// `/proc/self/mountinfo`'s text, as read, where the list (`sysinfo`'s) leaves the network
/// mounts out, since it would ask each for its space as it lists them; none on macOS,
/// Windows and Android, where the list is taken as it is.
#[cfg(any(feature = "fs", test))]
pub fn mount_table() -> Option<std::io::Result<String>> {
    platform::mount_table()
}

/// A volume's whole and free space, in bytes.
#[cfg(any(feature = "fs", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub total: u64,
    pub available: u64,
}

/// What [`ask_mount`] tells of a mount, each part `None` where it is not asked or cannot be
/// read.
#[cfg(any(feature = "fs", test))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MountFacts {
    pub space: Option<Space>,
    /// Its file system's device number, as [`device`] gives it.
    pub device: Option<u64>,
}

/// The space and the device of the mount at `point`, asked of the system as its list of
/// disks asks a local mount's, for a mount of the [`mount_table`]: on Linux `statvfs`, its
/// fragment size times its blocks and its blocks free to anyone, and the folder's device;
/// nothing elsewhere, where the list has asked every mount it gives. A blocking call that
/// never returns where a share does not answer, so the caller bounds it.
#[cfg(any(feature = "fs", test))]
pub fn ask_mount(point: &Path) -> MountFacts {
    platform::ask_mount(point)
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

    /// What is asked of a mount, where the system asks it, is a folder's: some space, at
    /// most its whole, and the folder's device.
    #[test]
    fn a_mount_asked_tells_its_space_and_its_device() {
        let dir = tempfile::tempdir().unwrap();
        let facts = ask_mount(dir.path());
        if let Some(space) = facts.space {
            assert!(
                0 < space.total && space.available <= space.total,
                "{space:?}"
            );
        }
        if facts.device.is_some() {
            assert_eq!(facts.device, device(dir.path()));
        }
    }
}
