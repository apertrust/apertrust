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

//! Linux's part of the base's platform module: what it shares with Android
//! (`linux_kernel.rs`), its name, the network mounts of its mount table, asked with
//! `statvfs`, and its machine id.

#[cfg(any(feature = "fs", test))]
use std::fs;
#[cfg(any(feature = "fs", test))]
use std::io;

pub(crate) use super::linux_kernel::*;
#[cfg(any(feature = "fs", test))]
use crate::fs::{MountFacts, Space};
use crate::settings::Platform;

/// Linux.
pub(crate) const PLATFORM: Platform = Platform::Linux;

/// The system's machine id, through `machine-uid`.
#[cfg(any(feature = "machine", test))]
pub(crate) fn machine_id() -> Result<String, Box<dyn std::error::Error>> {
    machine_uid::get()
}

/// `/proc/self/mountinfo`, read: the network mounts `sysinfo`'s list leaves out.
#[cfg(any(feature = "fs", test))]
pub(crate) fn mount_table() -> Option<io::Result<String>> {
    Some(fs::read_to_string("/proc/self/mountinfo"))
}

/// `statvfs` of `point`, its fragment size times its blocks and its blocks free to anyone,
/// and its device, each where it can be read.
#[cfg(any(feature = "fs", test))]
pub(crate) fn ask_mount(point: &std::path::Path) -> MountFacts {
    let space = rustix::fs::statvfs(point).ok().map(|stat| Space {
        total: stat.f_frsize.saturating_mul(stat.f_blocks),
        available: stat.f_frsize.saturating_mul(stat.f_bavail),
    });
    MountFacts {
        space,
        device: device(point),
    }
}
