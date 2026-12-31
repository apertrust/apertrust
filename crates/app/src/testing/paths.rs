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

//! The photos and folders the app's tests name, as the app names them.

use std::path::PathBuf;

/// `path`, written from the root with `/` as `/photos/a.ARW` is, as the app names it:
/// Windows gives it the drive the tests run on and `\`, without which the folder joined
/// with a name is another path. macOS and Linux keep it as written.
pub(crate) fn rooted(path: &str) -> PathBuf {
    std::path::absolute(path).expect("an absolute path")
}
