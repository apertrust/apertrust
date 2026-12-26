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

use std::io;
use std::path::Path;

use crate::fs::long_path;

#[test]
fn a_windows_path_is_made_verbatim_and_resolved() {
    let long = |path: &str| long_path(Path::new(path)).into_owned();
    assert_eq!(long(r"C:\a\..\b/c.jpg"), Path::new(r"\\?\C:\b\c.jpg"));
    assert_eq!(
        long(r"\\nas\photos\out\a.jpg"),
        Path::new(r"\\?\UNC\nas\photos\out\a.jpg")
    );
    assert_eq!(long(r"\\?\C:\x\y"), Path::new(r"\\?\C:\x\y"));
    // A relative path starts in the current folder.
    let here = std::env::current_dir().expect("the current folder");
    let expected = format!(r"\\?\{}", here.join("a.jpg").display());
    assert_eq!(long("a.jpg"), Path::new(&expected));
}

/// Windows refuses a link made without the right to with `ERROR_PRIVILEGE_NOT_HELD`, which
/// std leaves uncategorized; it reads as `PermissionDenied`, so `testing::links_allowed`
/// says no rather than failing. Any other error is left as it came.
#[test]
fn a_link_refused_for_want_of_the_right_is_permission_denied() {
    let refused = super::refused_link(io::Error::from_raw_os_error(super::PRIVILEGE_NOT_HELD));
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
    let other = super::refused_link(io::Error::from_raw_os_error(2));
    assert_eq!(other.raw_os_error(), Some(2));
}

#[test]
fn the_package_s_resources_are_beside_the_executable() {
    let exe = std::path::Path::new(r"C:\x\bin\apertrust-nightly.exe");
    let folder = crate::folders::package_resources(exe).unwrap();
    assert_eq!(folder, std::path::Path::new(r"C:\x\bin"));
}
