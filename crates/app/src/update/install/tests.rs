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
#[cfg(unix)]
use crate::testing::update::{RELEASE, nightly_package, package};

#[cfg(unix)]
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

/// The running bundle as it was: build 392 in its place, nothing aside, no staging folder.
#[cfg(unix)]
fn untouched(bundle: &Bundle) {
    assert_eq!(build(bundle.path()), "392");
    assert!(!bundle.aside().exists(), "nothing aside");
    assert!(!bundle.staging().exists(), "the staging folder deleted");
}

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

/// A package that is this app alone takes the running bundle's place, keeping the name the
/// person gave it; the running one goes aside for the helper to delete.
#[cfg(unix)]
#[test]
fn a_good_package_takes_the_running_bundle_s_place_and_the_old_one_goes_aside() {
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    nightly_package(&bundle, root.path());
    install_with(&bundle, Path::new(TAR), &mut rename).expect("installed");
    assert_eq!(build(bundle.path()), "400", "the new app in place");
    assert_eq!(build(&bundle.aside()), "392", "the old app aside");
    assert!(!bundle.staging().exists(), "the staging folder deleted");
    assert!(
        !root
            .path()
            .join("Applications/Apertrust Nightly.app")
            .exists()
    );
}

/// A package that is not this app alone is refused before anything is moved, the staging
/// folder deleted and the running bundle as it was.
#[cfg(unix)]
#[test]
fn a_package_that_is_not_this_app_alone_is_refused_and_changes_nothing() {
    /// An app in the package: its name, its identifier and its package kind.
    type App = (&'static str, &'static str, &'static str);
    type Refused = fn(&Error) -> bool;
    let cases: [(&str, &[App], &[&str], Refused); 6] = [
        (
            "two apps",
            &[("A.app", NIGHTLY, "app"), ("B.app", NIGHTLY, "app")],
            &["A.app", "B.app"],
            |e| matches!(e, Error::NotOneApp { apps: 2, others: 0 }),
        ),
        (
            "no app",
            &[("Apertrust", NIGHTLY, "app")],
            &["Apertrust"],
            |e| matches!(e, Error::NotOneApp { apps: 0, others: 1 }),
        ),
        (
            "an app and a file beside it",
            &[("A.app", NIGHTLY, "app"), ("README", NIGHTLY, "app")],
            &["A.app", "README"],
            |e| matches!(e, Error::NotOneApp { apps: 1, others: 1 }),
        ),
        (
            "the release's app",
            &[("Apertrust.app", RELEASE, "app")],
            &["Apertrust.app"],
            |e| matches!(e, Error::OtherApp { found, .. } if found == RELEASE),
        ),
        (
            "another package kind",
            &[("Apertrust Nightly.app", NIGHTLY, "nsis")],
            &["Apertrust Nightly.app"],
            |e| matches!(e, Error::Kind { found } if found == "nsis"),
        ),
        ("not a tarball", &[], &[], |e| matches!(e, Error::Unpack(_))),
    ];
    for (case, apps, entries, refused) in cases {
        let root = tempfile::tempdir().unwrap();
        let bundle = running(root.path());
        let source = root.path().join("source");
        fs::create_dir_all(&source).unwrap();
        for (name, identifier, kind) in apps {
            fake_app(&source.join(name), identifier, kind, "400");
        }
        if entries.is_empty() {
            fs::create_dir_all(bundle.staging()).unwrap();
            fs::write(bundle.package(), "not a tarball").unwrap();
        } else {
            package(&bundle, &source, entries);
        }
        let error = install_with(&bundle, Path::new(TAR), &mut rename).expect_err(case);
        assert!(refused(&error), "{case}: {error}");
        untouched(&bundle);
    }
}

/// A rename that fails putting the new bundle in place puts the running one back, and one
/// that fails moving the running one aside moves nothing.
#[cfg(unix)]
#[test]
fn a_failed_swap_puts_the_running_bundle_back() {
    for failing in [1, 2] {
        let root = tempfile::tempdir().unwrap();
        let bundle = running(root.path());
        nightly_package(&bundle, root.path());
        let mut renames = 0;
        let mut failing_rename = |from: &Path, to: &Path| {
            renames += 1;
            if renames == failing {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            fs::rename(from, to)
        };
        let error =
            install_with(&bundle, Path::new(TAR), &mut failing_rename).expect_err("the swap fails");
        assert!(matches!(error, Error::Swap(_)), "{failing}: {error}");
        untouched(&bundle);
    }
}

/// A swap that can put neither app in place keeps the staging folder, the new bundle in
/// it, the running one aside: both are there for the person to put back.
#[cfg(unix)]
#[test]
fn a_swap_that_cannot_put_the_running_bundle_back_keeps_the_new_one() {
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    nightly_package(&bundle, root.path());
    let mut renames = 0;
    let mut failing_rename = |from: &Path, to: &Path| {
        renames += 1;
        if renames > 1 {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        fs::rename(from, to)
    };
    let error =
        install_with(&bundle, Path::new(TAR), &mut failing_rename).expect_err("the swap fails");
    let Error::Restore { aside, staged, .. } = &error else {
        panic!("not put back: {error}");
    };
    assert_eq!(aside, &bundle.aside());
    assert_eq!(build(aside), "392", "the running app aside");
    assert!(staged.starts_with(bundle.staging()), "{}", staged.display());
    assert_eq!(build(staged), "400", "the new app kept");
    assert!(!bundle.path().exists());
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

/// A folder this user cannot write falls back to the download page. Root writes any
/// folder, so as root the folder is writable and the case says nothing: it is skipped.
#[cfg(unix)]
#[test]
fn a_bundle_in_a_folder_this_user_cannot_write_cannot_be_replaced() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    let folder = root.path().join("Applications");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let writable = fs::write(folder.join("root?"), "").is_ok();
    let found = replaceable(&bundle);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        eprintln!("skipped: this user writes a folder of mode 555, as root does");
        return;
    }
    assert_eq!(found, Err(Blocked::NotWritable));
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
