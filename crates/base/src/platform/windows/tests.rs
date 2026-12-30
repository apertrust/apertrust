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

/// A volume mounted in a folder has that folder as its mount point, the nearest walking
/// up; a junction, which links to another folder, does not, and a path with neither is on
/// its drive's or share's root.
#[test]
fn a_volume_mounted_in_a_folder_has_the_folder_as_its_mount_point() {
    let link = |folder: &Path| match folder.to_str()? {
        r"C:\Cards\Camera" | r"C:\Cards\Camera\Inner" => {
            Some(r"\\?\Volume{0d94ddf3-8d30-4b17-b890-5a0685d5e7eb}\".into())
        }
        r"C:\Elsewhere" => Some(r"\??\volume{381e1c86-90e6-4c9b-afe9-7aec1fad1ef4}\".into()),
        r"C:\Junction" => Some(r"\\?\C:\Photos".into()),
        _ => None,
    };
    let mount = |path: &str| super::mount_point_through(Path::new(path), link);
    let at = |path: &str| Some(Path::new(path).to_path_buf());
    assert_eq!(
        mount(r"C:\Cards\Camera\DCIM\100CANON"),
        at(r"C:\Cards\Camera")
    );
    assert_eq!(mount(r"C:\Cards\Camera"), at(r"C:\Cards\Camera"));
    assert_eq!(
        mount(r"C:\Cards\Camera\Inner\DCIM"),
        at(r"C:\Cards\Camera\Inner")
    );
    assert_eq!(mount(r"C:\Elsewhere\DCIM"), at(r"C:\Elsewhere"));
    assert_eq!(mount(r"C:\Junction\DCIM"), at(r"C:\"));
    assert_eq!(mount(r"E:\DCIM\100CANON"), at(r"E:\"));
    assert_eq!(mount(r"\\nas\photos\DCIM"), at(r"\\nas\photos\"));
    assert_eq!(mount(r"DCIM\100CANON"), None);
}

#[test]
fn the_package_s_resources_are_beside_the_executable() {
    let exe = std::path::Path::new(r"C:\x\bin\apertrust-nightly.exe");
    let folder = crate::folders::package_resources(exe).unwrap();
    assert_eq!(folder, std::path::Path::new(r"C:\x\bin"));
}

/// `attrib`, which `hide` runs, takes no verbatim path, so it is given a plain one.
#[test]
fn a_verbatim_path_is_written_plain_for_attrib() {
    let plain = |path: &str| super::without_verbatim_prefix(Path::new(path));
    assert_eq!(plain(r"\\?\C:\a\b"), Path::new(r"C:\a\b"));
    assert_eq!(plain(r"\\?\UNC\nas\photos\a"), Path::new(r"\\nas\photos\a"));
    assert_eq!(plain(r"C:\a\b"), Path::new(r"C:\a\b"));
    assert_eq!(plain(r"\\nas\photos\a"), Path::new(r"\\nas\photos\a"));
}

/// `hide` sets the attribute the walk reads, on a canonical, verbatim path too.
#[test]
fn a_folder_hidden_by_its_verbatim_path_has_the_hidden_attribute() {
    let dir = tempfile::TempDir::new().expect("a temporary folder");
    let folder = dir.path().canonicalize().expect("there").join("Flagged");
    std::fs::create_dir(&folder).expect("made");
    assert!(super::hide(&folder).expect("hidden"));
    let entry = std::fs::read_dir(folder.parent().expect("a parent"))
        .expect("listed")
        .map(|entry| entry.expect("read"))
        .find(|entry| entry.file_name() == "Flagged")
        .expect("listed there");
    assert!(super::hidden_by_flag(&entry));
}
