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

//! The macOS app's installer on fake bundles in temporary folders, with packages made in
//! the test (`testing::update`).

use super::*;
use crate::testing::update::{NIGHTLY, build, fake_app, plist, running};

#[test]
fn the_bundle_is_found_from_its_executable_whatever_it_is_named() {
    let exe = Path::new("/Users/me/Applications/My Apertrust.app/Contents/MacOS/apertrust-nightly");
    let bundle = Bundle::of(exe).expect("a bundle");
    let folder = Path::new("/Users/me/Applications");
    assert_eq!(bundle.path(), folder.join("My Apertrust.app"));
    assert_eq!(bundle.staging(), folder.join(".My Apertrust.app.update"));
    assert_eq!(bundle.aside(), folder.join(".My Apertrust.app.old"));
    assert_eq!(
        bundle.package(),
        folder.join(".My Apertrust.app.update/update.tar.gz")
    );
    let alone = Path::new("/Users/me/apertrust/target/release/apertrust");
    assert_eq!(Bundle::of(alone), None);
}

/// The bundle is replaced only where this user can write its folder and owns it, and not
/// where macOS runs it translocated or from a read-only disk.
#[test]
fn the_bundle_can_be_replaced_only_where_this_user_can_write_its_folder_and_owns_it() {
    let facts = |translocated, probe, owner| Facts {
        translocated,
        probe,
        owner,
    };
    let cases = [
        (facts(false, Ok(Some(501)), Some(501)), Ok(())),
        (facts(false, Ok(None), None), Ok(())),
        (
            facts(false, Ok(Some(501)), Some(502)),
            Err(Blocked::NotOwner),
        ),
        (
            facts(false, Err(io::ErrorKind::PermissionDenied), Some(501)),
            Err(Blocked::NotWritable),
        ),
        (
            facts(false, Err(io::ErrorKind::NotFound), None),
            Err(Blocked::NotWritable),
        ),
        (
            facts(false, Err(io::ErrorKind::ReadOnlyFilesystem), Some(501)),
            Err(Blocked::ReadOnly),
        ),
        (
            facts(true, Ok(Some(501)), Some(501)),
            Err(Blocked::Translocated),
        ),
        (
            facts(true, Err(io::ErrorKind::ReadOnlyFilesystem), Some(501)),
            Err(Blocked::Translocated),
        ),
    ];
    for (facts, expected) in cases {
        assert_eq!(decide(&facts), expected, "{facts:?}");
    }
}

/// On the disk: a bundle of this user's, in a folder this user can write, can be replaced,
/// and the trial file goes; a translocated one cannot.
#[test]
fn a_bundle_of_this_user_s_can_be_replaced_and_a_translocated_one_cannot() {
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    assert_eq!(replaceable(&bundle), Ok(()));
    let left: Vec<_> = fs::read_dir(root.path().join("Applications"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["My Apertrust.app"], "the trial file removed");
    let moved = root
        .path()
        .join("AppTranslocation/5F1B/d/Apertrust Nightly.app");
    fake_app(&moved, NIGHTLY, "app", "392");
    assert_eq!(replaceable(&Bundle::at(moved)), Err(Blocked::Translocated));
}

/// What an interrupted update left beside the bundle goes at the next start; the bundle and
/// every other app's siblings stay.
#[test]
fn what_an_interrupted_update_left_is_removed_at_the_next_start() {
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    fake_app(&bundle.aside(), NIGHTLY, "app", "391");
    fs::create_dir_all(bundle.staging().join("unpacked/Apertrust Nightly.app")).unwrap();
    fs::write(bundle.package(), "partial").unwrap();
    let other = root.path().join("Applications/.Other.app.old");
    fs::create_dir_all(&other).unwrap();
    clean(&bundle);
    assert!(!bundle.aside().exists());
    assert!(!bundle.staging().exists());
    assert_eq!(build(bundle.path()), "392");
    assert!(other.exists(), "another app's left alone");
    // Nothing left is nothing to do.
    clean(&bundle);
    assert_eq!(build(bundle.path()), "392");
}

#[test]
fn the_bundle_identifier_is_read_from_an_xml_property_list_alone() {
    assert_eq!(
        plist_string(&plist(NIGHTLY), "CFBundleIdentifier").as_deref(),
        Some(NIGHTLY)
    );
    assert_eq!(
        plist_string(&plist(NIGHTLY), "CFBundleTypeName").as_deref(),
        Some("Raw photo")
    );
    assert_eq!(plist_string(&plist(NIGHTLY), "CFBundleVersion"), None);
    let empty = "<key>CFBundleIdentifier</key><string></string>";
    assert_eq!(plist_string(empty, "CFBundleIdentifier"), None);
    let binary = "bplist00\u{d1}\u{1}\u{2}_\u{10}\u{12}CFBundleIdentifier";
    assert_eq!(plist_string(binary, "CFBundleIdentifier"), None);
}
