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

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::*;

/// A relative folder whose name starts with a dash is made absolute before the file
/// manager is given it, never read as an option, whatever the platform.
#[test]
fn a_name_starting_with_a_dash_is_made_absolute() {
    let (_, args) = reveal_command(&Reveal::Folder(PathBuf::from("-p")));
    let path = args.last().expect("a path");
    assert!(Path::new(path).is_absolute(), "{args:?}");
}

/// What [`os_bytes`] gives comes back whole through [`os_string`].
#[test]
fn a_text_s_bytes_come_back_as_the_text() {
    for text in ["", "IMG_2041.ARW", "/photos/ä ö/ü.jpg"] {
        let text = OsString::from(text);
        assert_eq!(os_string(os_bytes(&text)).unwrap(), text);
    }
}
