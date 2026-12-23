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

//! The system's machine id (decision 47), which the library's machine id hashes with the
//! user's folder: read through `machine-uid`, `/var/lib/dbus/machine-id`, else
//! `/etc/machine-id`, on Linux, the hardware UUID on macOS, the registry's `MachineGuid`
//! on Windows; none on Android, which `machine-uid` does not cover and which gives a
//! command-line program none it can read. The id is passed on as the system gives it;
//! what names a machine is the caller's to tell.

/// The system's machine id, as the system gives it, or why it cannot be read.
pub fn system_id() -> Result<String, Box<dyn std::error::Error>> {
    crate::platform::machine_id()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read twice, the id is the same, or fails both times.
    #[test]
    fn the_system_id_is_the_same_each_time() {
        let (first, second) = (system_id(), system_id());
        assert_eq!(first.ok(), second.ok());
    }
}
