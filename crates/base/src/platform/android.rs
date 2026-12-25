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

//! Android's part of the base's platform module: what it shares with Linux
//! (`linux_kernel.rs`), since Android's kernel is Linux's, its name, its mounts, whose
//! table is not read, and its machine id, which it gives none of.

#[cfg(any(feature = "fs", test))]
use std::io;

pub(crate) use super::linux_kernel::*;
#[cfg(any(feature = "fs", test))]
use crate::fs::MountFacts;
use crate::settings::Platform;

/// Android.
pub(crate) const PLATFORM: Platform = Platform::Android;

/// None: `machine-uid` does not cover Android, which gives a command-line program none it
/// can read; the app gives its own to the library.
#[cfg(any(feature = "machine", test))]
pub(crate) fn machine_id() -> Result<String, Box<dyn std::error::Error>> {
    Err("Android gives none".into())
}

/// None: the APK keeps its resources in its assets, which are no folder, and which nothing
/// reads yet (`folders::package_resources`).
#[cfg(any(feature = "folders", test))]
pub(crate) fn package_resources(exe: &std::path::Path) -> Result<std::path::PathBuf, &'static str> {
    let _ = exe;
    Err("the Android app's resources are its APK's assets, which nothing reads yet")
}

/// None: the volumes the system lists are taken as they are.
#[cfg(any(feature = "fs", test))]
pub(crate) fn mount_table() -> Option<io::Result<String>> {
    None
}

/// Nothing: no mount is read from a table to ask.
#[cfg(any(feature = "fs", test))]
pub(crate) fn ask_mount(point: &std::path::Path) -> MountFacts {
    let _ = point;
    MountFacts::default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_apk_s_resources_are_no_folder() {
        let exe = std::path::Path::new("/x/bin/apertrust");
        let error = crate::folders::package_resources(exe).unwrap_err();
        assert!(error.to_string().contains("APK's assets"), "{error}");
    }
}
