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

//! Windows' part of the base's platform module.

#[cfg(any(feature = "fs", test))]
use std::path::Path;

/// `path` made absolute and verbatim, `\\?\C:\…` or `\\?\UNC\server\share\…`; `None` for one
/// that is verbatim already or cannot be made absolute.
#[cfg(any(feature = "fs", test))]
pub(crate) fn verbatim(path: &Path) -> Option<std::path::PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Component, Prefix};
    // `absolute` resolves `.`, `..` and `/`, which a verbatim path would take literally.
    let full = std::path::absolute(path).ok()?;
    let Some(Component::Prefix(prefix)) = full.components().next() else {
        return None;
    };
    let wide = full.as_os_str().encode_wide();
    let long: Vec<u16> = match prefix.kind() {
        Prefix::Disk(_) => r"\\?\".encode_utf16().chain(wide).collect(),
        // `\\server\share\…` with its first backslash taken by `UNC`.
        Prefix::UNC(..) => r"\\?\UNC".encode_utf16().chain(wide.skip(1)).collect(),
        _ => return None,
    };
    Some(OsString::from_wide(&long).into())
}

#[cfg(test)]
mod tests;
