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

//! The machine id on Android (decision 122, step 2): `ANDROID_ID` in place of the system's
//! machine id, which `machine-uid` cannot read there, hashed by the library with the files
//! folder in place of the home folder, never kept.

use std::path::Path;

use apertrust_library::clock::MachineId;

/// Gives the library `ANDROID_ID`, read through JNI, and the files folder `files`, before
/// the engine makes its first clock, then logs the machine id under `-d settings`; never
/// `ANDROID_ID` itself. Where either cannot be had, the library's random id for this run,
/// with a warning.
pub(crate) fn give_machine_id(files: Option<&Path>) {
    let Some(app) = super::start::activity() else {
        return;
    };
    let given = match (apertrust_display::android::android_id(app), files) {
        (Ok(Some(id)), Some(files)) => {
            MachineId::give_system(id, files.to_string_lossy().into_owned());
            true
        }
        (Ok(None), _) => {
            tracing::warn!(target: "settings", "Android gives no ANDROID_ID");
            false
        }
        (Err(e), _) => {
            tracing::warn!(target: "settings", "ANDROID_ID not read: {e}");
            false
        }
        // No files folder, which the folders' warning has said.
        (Ok(Some(_)), None) => false,
    };
    let id = MachineId::current();
    let from = if given {
        "from ANDROID_ID and the files folder"
    } else {
        "random for this run"
    };
    tracing::debug!(target: "settings", "machine id: {id}, {from}");
}
