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

//! What only the Unix platforms (macOS, Linux and Android) do with a file's mode: the safe
//! write's permissions kept under any umask, the settings file's mode kept and its write
//! bits read as read-only; and a folder's mount point, the last folder on its device.

use std::fs;
use std::io::{self, Write as _};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use tempfile::TempDir;

use crate::fs::mount_point;
use crate::fs::temporary;
use crate::fs::write::tests::{names, plain, refused};
use crate::fs::write::{Retry, Written, write, write_with};
use crate::settings::Unsaved;
use crate::settings::store::tests::{Folder, SCALE, THEME, Theme, everything};

#[test]
fn replacements_preserve_permissions_under_different_umasks() {
    for mask in ["022", "077"] {
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", "umask \"$1\"; exec \"$2\" --exact platform::unix::tests::permission_cases_in_child --nocapture", "permission-test", mask])
            .arg(std::env::current_exe().unwrap())
            .env("APERTRUST_PERMISSION_TEST_MASK", mask)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("running 1 test"), "{stdout}");
        assert!(
            output.status.success(),
            "umask {mask}: {stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn permission_cases_in_child() {
    let Ok(mask) = std::env::var("APERTRUST_PERMISSION_TEST_MASK") else {
        return;
    };
    let mask = u32::from_str_radix(&mask, 8).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("edit");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    write(&path, b"created").unwrap();
    assert_eq!(mode(&path), 0o666 & !mask);
    for permissions in [0o600, 0o640, 0o440] {
        let temp = temporary::create_with_permissions(
            folder.path(),
            "creation-check",
            Some(fs::Permissions::from_mode(permissions)),
        )
        .unwrap();
        assert_eq!(mode(temp.path()), permissions & !mask);
        drop(temp);
        fs::set_permissions(&path, fs::Permissions::from_mode(permissions)).unwrap();
        assert_eq!(write(&path, b"replaced").unwrap(), Written::Replaced);
        assert_eq!(mode(&path), permissions);
        assert_eq!(fs::read(&path).unwrap(), b"replaced");
        assert_eq!(write(&path, b"replaced").unwrap(), Written::Unchanged);
        assert_eq!(mode(&path), permissions);
        // Change the content on the next iteration even if the mode is read-only.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&path, b"before").unwrap();
    }
    let before = fs::read(&path).unwrap();
    let failed = write_with(
        &path,
        b"after",
        Retry::NONE,
        |file, _| {
            assert_eq!(file.metadata()?.permissions().mode() & 0o777, 0o600);
            file.write_all(b"partial")?;
            Err(io::ErrorKind::StorageFull.into())
        },
        |temp, path| temp.persist(path),
    );
    assert!(failed.is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(mode(&path), 0o600);
    assert!(
        plain(
            &path,
            b"after",
            Retry::NONE,
            refused(io::ErrorKind::PermissionDenied)
        )
        .is_err()
    );
    assert_eq!(mode(&path), 0o600);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(names(folder.path()), ["edit"]);
    let link = folder.path().join("link");
    symlink(&path, &link).unwrap();
    write(&link, b"new link contents").unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_file());
    assert_eq!(mode(&link), 0o666 & !mask);
    assert_eq!(mode(&path), 0o600);
    assert_eq!(fs::read(&path).unwrap(), before);
}

fn set_mode(folder: &Folder, mode: u32) {
    let permissions = std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(folder.settings(), permissions).expect("its mode");
}

#[test]
fn a_file_only_its_owner_may_read_stays_so() {
    let folder = Folder::holding("private", "version = 1\n");
    set_mode(&folder, 0o600);
    let mut store = folder.open();
    store.set(&THEME, Theme::Light);
    store.flush();
    let mode = std::fs::metadata(folder.settings())
        .expect("there")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    assert_eq!(folder.open().get(&THEME), Theme::Light);
}

#[test]
fn a_read_only_file_is_read_and_never_overwritten() {
    let text = "version = 1\ntheme = \"light\"\n";
    let folder = Folder::holding("read-only", text);
    set_mode(&folder, 0o444);
    let mut store = folder.open();
    assert_eq!(store.get(&THEME), Theme::Light);
    assert_eq!(store.warnings(), ["read-only: read, never overwritten"]);
    assert!(store.writer.is_none());
    everything(&mut store);
    store.flush();
    assert_eq!(
        (folder.text().as_str(), folder.files()),
        (text, vec!["settings.toml".to_owned()])
    );
    // Nor one made read-only since it was read.
    let folder = Folder::holding("read-only-since", text);
    let mut store = folder.open();
    set_mode(&folder, 0o444);
    store.set(&SCALE, 2.0);
    store.flush();
    assert_eq!(folder.text(), text);
    // A damaged one is neither set aside nor written.
    let folder = Folder::holding("read-only-damaged", "[window\n");
    set_mode(&folder, 0o444);
    let mut store = folder.open();
    assert_eq!(store.warnings().len(), 1);
    assert!(
        store.warnings()[0].contains("read-only"),
        "{:?}",
        store.warnings()
    );
    store.set(&SCALE, 2.0);
    store.flush();
    assert_eq!(folder.files(), ["settings.toml"]);
    assert_eq!(folder.text(), "[window\n");
}

#[test]
fn a_read_only_file_is_unsaved_as_unwritable_also_when_made_so_since_it_was_read() {
    let folder = Folder::holding("read-only-unsaved", "version = 1\n");
    set_mode(&folder, 0o444);
    assert_eq!(folder.open().unsaved(), Some(Unsaved::Unwritable));

    let folder = Folder::holding("read-only-since-unsaved", "version = 1\n");
    let mut store = folder.open();
    assert_eq!(store.unsaved(), None);
    set_mode(&folder, 0o444);
    store.set(&SCALE, 2.0);
    store.save();
    assert_eq!(store.unsaved(), Some(Unsaved::Unwritable));
}

/// A folder's mount point holds it, and is on its device.
#[test]
fn a_folder_s_mount_point_holds_it() {
    let dir = TempDir::new().unwrap();
    let mount = mount_point(dir.path()).expect("a mount point");
    assert!(dir.path().starts_with(&mount), "{mount:?}");
    assert_eq!(mount_point(&dir.path().join("gone")), None);
}
