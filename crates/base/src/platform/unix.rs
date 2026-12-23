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

//! What macOS, Linux and Android share of the base's platform module.

#[cfg(any(feature = "fs", test))]
use std::fs;
#[cfg(any(feature = "fs", test))]
use std::io;
#[cfg(any(feature = "fs", test))]
use std::path::Path;

#[cfg(any(feature = "fs", test))]
pub(crate) fn replacement_permissions(path: &Path) -> io::Result<Option<fs::Permissions>> {
    use std::os::unix::fs::PermissionsExt;

    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(fs::Permissions::from_mode(
            meta.permissions().mode() & 0o777,
        ))),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
