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

use std::cell::Cell;
use std::time::SystemTime;

use super::*;

/// The names in `folder`, sorted.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .expect("the folder")
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn quickly(attempts: u32) -> Retry {
    Retry {
        attempts,
        pause: Duration::from_millis(1),
    }
}

fn plain(
    path: &Path,
    bytes: &[u8],
    retry: Retry,
    rename: impl FnMut(NamedTempFile, &Path) -> Result<File, PersistError>,
) -> io::Result<Written> {
    write_with(path, bytes, retry, |f, b| f.write_all(b), rename).map(|(written, _)| written)
}

fn refused(kind: io::ErrorKind) -> impl Fn(NamedTempFile, &Path) -> Result<File, PersistError> {
    move |file, _| {
        Err(PersistError {
            error: kind.into(),
            file,
        })
    }
}

/// Once the file is in place, metadata that cannot be read is no error: the write
/// stands, its metadata none, so a caller never writes it again as if it had failed.
#[test]
fn metadata_not_read_after_the_rename_is_no_error() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("default.toml");
    let failed = io::Error::other("the metadata could not be read");
    assert!(written_metadata(&path, Err(failed)).is_none());
    let (written, metadata) = write_if(&path, b"one", || Ok(true)).unwrap().unwrap();
    assert_eq!(written, Written::Replaced);
    assert_eq!(metadata.map(|m| m.len()), Some(3));
    assert_eq!(fs::read(&path).unwrap(), b"one");
}

#[test]
fn a_file_is_made_and_then_replaced() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW.apxmp");
    assert_eq!(write(&path, b"one").unwrap(), Written::Replaced);
    assert_eq!(fs::read(&path).unwrap(), b"one");
    assert_eq!(write(&path, b"another, longer").unwrap(), Written::Replaced);
    assert_eq!(fs::read(&path).unwrap(), b"another, longer");
    assert_eq!(write(&path, b"").unwrap(), Written::Replaced);
    assert_eq!(fs::read(&path).unwrap(), b"");
    // Only the file: no temporary stays.
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);
}

#[cfg(unix)]
#[test]
fn replacements_preserve_permissions_under_different_umasks() {
    for mask in ["022", "077"] {
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", "umask \"$1\"; exec \"$2\" --exact fs::write::tests::permission_cases_in_child --nocapture", "permission-test", mask])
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

#[cfg(unix)]
#[test]
fn permission_cases_in_child() {
    use std::os::unix::fs::{PermissionsExt, symlink};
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

#[cfg(unix)]
#[test]
fn a_link_is_replaced_even_when_its_target_holds_the_same_bytes() {
    let folder = tempfile::tempdir().unwrap();
    let target = folder.path().join("target");
    let link = folder.path().join("link");
    fs::write(&target, b"same").unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_eq!(write(&link, b"same").unwrap(), Written::Replaced);
    assert!(fs::symlink_metadata(&link).unwrap().is_file());
    assert_eq!(fs::read(target).unwrap(), b"same");
}

#[test]
fn the_same_bytes_are_not_written_and_the_modified_time_is_kept() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW.apxmp");
    fs::write(&path, b"same").unwrap();
    let then = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(then)
        .unwrap();

    assert_eq!(write(&path, b"same").unwrap(), Written::Unchanged);
    assert_eq!(modified(&path), then);
    assert_eq!(fs::read(&path).unwrap(), b"same");
    // One byte of difference writes.
    assert_eq!(write(&path, b"sama").unwrap(), Written::Replaced);
    assert_ne!(modified(&path), then);
    // The same bytes under another length: the old file is longer.
    assert_eq!(write(&path, b"sam").unwrap(), Written::Replaced);
    assert_eq!(fs::read(&path).unwrap(), b"sam");
}

#[test]
fn a_write_that_fails_leaves_the_old_file_and_no_temporary() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW.apxmp");
    fs::write(&path, b"the old edit").unwrap();

    // Half the bytes written, then the disk fills.
    let result = write_with(
        &path,
        b"the new edit",
        Retry::NONE,
        |file, bytes| {
            file.write_all(&bytes[..4])?;
            Err(io::ErrorKind::StorageFull.into())
        },
        |temp, path| temp.persist(path),
    );
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::StorageFull);
    assert_eq!(fs::read(&path).unwrap(), b"the old edit");
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);

    // The rename fails for good.
    let result = plain(
        &path,
        b"the new edit",
        Retry::NONE,
        refused(io::ErrorKind::ReadOnlyFilesystem),
    );
    assert_eq!(
        result.unwrap_err().kind(),
        io::ErrorKind::ReadOnlyFilesystem
    );
    assert_eq!(fs::read(&path).unwrap(), b"the old edit");
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);
}

/// The check runs once the temporary holds the bytes, just before the rename: a file
/// another program changed after a caller first looked, by the time of the check, is
/// left as that program wrote it, with no temporary; one still as read is replaced.
#[test]
fn a_file_changed_before_the_rename_is_not_replaced() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW.apxmp");
    fs::write(&path, b"as read").unwrap();
    let read = fs::read(&path).unwrap();
    let mut checked = 0;
    let written = write_if(&path, b"ours", || {
        checked += 1;
        // Another program's write, after the temporary is written.
        assert_eq!(names(folder.path()).len(), 2, "the temporary is there");
        fs::write(&path, b"theirs")?;
        Ok(fs::read(&path)? == read)
    });
    assert!(written.unwrap().is_none());
    assert_eq!(checked, 1);
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);

    // Still as read: replaced.
    let read = fs::read(&path).unwrap();
    let written = write_if(&path, b"ours", || Ok(fs::read(&path)? == read));
    let (written, metadata) = written.unwrap().expect("replaced");
    assert_eq!(written, Written::Replaced);
    assert_eq!(metadata.map(|metadata| metadata.len()), Some(4));
    assert_eq!(fs::read(&path).unwrap(), b"ours");
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);

    // A check that fails is the write's error, the file as it was.
    let written = write_if(&path, b"new", || Err(io::ErrorKind::NotFound.into()));
    assert_eq!(written.unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(fs::read(&path).unwrap(), b"ours");
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);
}

/// Where the exclusive rename is refused as a share refuses it, the look before a plain
/// rename still never replaces a file that is there.
#[test]
fn a_share_without_the_exclusive_rename_still_replaces_nothing() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW");
    #[cfg(unix)]
    let refusal = || io::Error::from_raw_os_error(rustix::io::Errno::NOTSUP.raw_os_error());
    #[cfg(not(unix))]
    let refusal = || io::Error::from(io::ErrorKind::Unsupported);
    let refused = |file, _: &Path| {
        Err(PersistError {
            error: refusal(),
            file,
        })
    };
    let temp = temporary::create(folder.path(), "IMG.ARW").unwrap();
    fs::write(temp.path(), b"ours").unwrap();
    noclobber_with(temp, &path, refused).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"ours");

    let temp = temporary::create(folder.path(), "IMG.ARW").unwrap();
    let failed = noclobber_with(temp, &path, refused).unwrap_err();
    assert_eq!(failed.error.kind(), io::ErrorKind::AlreadyExists);
    drop(failed);
    assert_eq!(fs::read(&path).unwrap(), b"ours");
    assert_eq!(names(folder.path()), ["IMG.ARW"]);

    // Where the exclusive rename works, a file there is refused by it.
    let temp = temporary::create(folder.path(), "IMG.ARW").unwrap();
    let failed = persist_noclobber(temp, &path).unwrap_err();
    assert_eq!(failed.error.kind(), io::ErrorKind::AlreadyExists);
    drop(failed);
    assert_eq!(names(folder.path()), ["IMG.ARW"]);
}

#[test]
fn a_write_into_a_missing_folder_is_an_error_and_makes_nothing() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("missing").join("IMG.ARW.apxmp");
    assert_eq!(
        write(&path, b"x").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert!(names(folder.path()).is_empty());
}

// These stand in for Windows with an injected refusal and no wait to speak of: the
// retry's logic is tested, not a virus scanner's timing.
#[test]
fn a_rename_refused_for_a_moment_is_tried_again() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW.apxmp");
    fs::write(&path, b"old").unwrap();
    let tries = Cell::new(0);
    let result = plain(&path, b"new", quickly(5), |temp, path| {
        tries.set(tries.get() + 1);
        if tries.get() <= 3 {
            // Access denied, then a sharing violation, then a lock violation.
            let error = match tries.get() {
                1 => io::Error::from(io::ErrorKind::PermissionDenied),
                2 => io::Error::from_raw_os_error(32),
                _ => io::Error::from_raw_os_error(33),
            };
            Err(PersistError { error, file: temp })
        } else {
            temp.persist(path)
        }
    });
    assert_eq!(result.unwrap(), Written::Replaced);
    assert_eq!(tries.get(), 4);
    assert_eq!(fs::read(&path).unwrap(), b"new");
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);
}

#[test]
fn a_rename_refused_for_good_gives_up_after_its_tries_and_changes_nothing() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW.apxmp");
    fs::write(&path, b"old").unwrap();
    let tries = Cell::new(0);
    let result = plain(&path, b"new", quickly(4), |temp, _| {
        tries.set(tries.get() + 1);
        Err(PersistError {
            error: io::ErrorKind::PermissionDenied.into(),
            file: temp,
        })
    });
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    // The first try and four more.
    assert_eq!(tries.get(), 5);
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(names(folder.path()), ["IMG.ARW.apxmp"]);
}

#[test]
fn a_refusal_that_cannot_pass_is_not_tried_again() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("IMG.ARW.apxmp");
    let tries = Cell::new(0);
    let result = plain(&path, b"new", quickly(5), |temp, _| {
        tries.set(tries.get() + 1);
        Err(PersistError {
            error: io::ErrorKind::StorageFull.into(),
            file: temp,
        })
    });
    assert!(result.is_err());
    assert_eq!(tries.get(), 1);
    assert!(names(folder.path()).is_empty());
}

#[test]
fn no_retry_without_attempts_and_a_second_where_windows_asks_for_it() {
    let tries = Cell::new(0);
    let folder = tempfile::tempdir().expect("a folder");
    let result = plain(&folder.path().join("a"), b"x", Retry::NONE, |temp, _| {
        tries.set(tries.get() + 1);
        Err(PersistError {
            error: io::ErrorKind::PermissionDenied.into(),
            file: temp,
        })
    });
    assert!(result.is_err());
    assert_eq!(tries.get(), 1);

    let platform = Retry::platform();
    if cfg!(windows) {
        assert_eq!(platform.pause * platform.attempts, Duration::from_secs(1));
    } else {
        assert_eq!(platform, Retry::NONE);
    }
}
