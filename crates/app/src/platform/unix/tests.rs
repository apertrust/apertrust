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

//! What only the Unix platforms (macOS, Linux and Android) do: the macOS app's installer,
//! which needs `/usr/bin/tar` and a user id to own a file by, run on fake bundles in
//! temporary folders with packages made in the test (`testing::update`); a command line
//! whose bytes are not UTF-8; hand-offs that never wait to join, and the channel's name
//! through a link.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::Path;
use std::time::Duration;
use std::{fs, io};

use crate::instance::Join;
use crate::instance::channel::hash;
use crate::launch::arguments;
use crate::testing::instance::Fixture;
use crate::testing::update::{
    NIGHTLY, RELEASE, build, fake_app, nightly_package, package, running,
};
use crate::update::install::{Blocked, Bundle, Error, TAR, install_with, replaceable};

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

/// The running bundle as it was: build 392 in its place, nothing aside, no staging folder.
fn untouched(bundle: &Bundle) {
    assert_eq!(build(bundle.path()), "392");
    assert!(!bundle.aside().exists(), "nothing aside");
    assert!(!bundle.staging().exists(), "the staging folder deleted");
}

/// A package that is this app alone takes the running bundle's place, keeping the name the
/// person gave it; the running one goes aside for the helper to delete.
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

/// A folder this user cannot write falls back to the download page. Root writes any
/// folder, so as root the folder is writable and the case says nothing: it is skipped.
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

/// A setting's value that is not UTF-8 is refused in either form of the flag, the flag
/// named once.
#[test]
fn a_conf_value_that_is_not_utf8_is_refused_naming_the_flag() {
    let not_utf8 = |arg: &[u8]| OsString::from_vec(arg.to_vec());
    let error = Err("--conf edit.tab=\u{FFFD}: not UTF-8".to_owned());
    assert_eq!(arguments([not_utf8(b"--conf=edit.tab=\xff")]), error);
    let apart = ["--conf".into(), not_utf8(b"edit.tab=\xff")];
    assert_eq!(arguments(apart), error);
}

/// Hand-offs join none once the window shows: the file manager starts the app once with
/// all its files.
#[test]
fn hand_offs_join_off_windows() {
    assert_eq!(Join::platform(), Duration::ZERO);
}

/// The channel's name is the same for the user data folder reached through a link: the
/// hash is of the canonical path.
#[test]
fn the_hash_is_of_a_link_s_canonical_path() {
    let fixture = Fixture::new("hash-link");
    let link = fixture.root.join("link");
    std::os::unix::fs::symlink(&fixture.user_data, &link).unwrap();
    assert_eq!(
        hash(&std::fs::canonicalize(link).unwrap()),
        hash(&fixture.canonical())
    );
}
