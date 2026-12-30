// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/imageio/storage/disk.c)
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

use apertrust_base::settings::Platform;
use apertrust_base::testing::{mode, set_mode, symlink};

use super::*;

#[test]
fn a_leading_tilde_is_the_home_folder() {
    let home = Some(Path::new("/home/ana"));
    let fixed = |text| home_for_tilde(text, home);
    assert_eq!(fixed("~"), "/home/ana");
    assert_eq!(fixed("~/out/$(FILE.NAME)"), "/home/ana/out/$(FILE.NAME)");
    // Another user's is left, and so is a tilde anywhere else.
    assert_eq!(fixed("~bob/out"), "~bob/out");
    assert_eq!(fixed("out/~/x"), "out/~/x");
    assert_eq!(home_for_tilde("~/out", None), "~/out");
    assert_eq!(
        home_for_tilde("~/out", Some(Path::new("/home/ana/"))),
        "/home/ana/out"
    );
}

/// A home as Windows gives it, a drive's letter and backslashes, as on every system: its
/// backslashes become the forward slashes a pattern reads as separators, never escapes, and
/// the folder the pattern names is in it.
#[test]
fn a_windows_home_is_written_with_forward_slashes() {
    for home in [r"C:\Users\ana", r"C:\Users\ana\"] {
        let fixed = home_for_tilde("~/out/$(FILE.NAME)", Some(Path::new(home)));
        assert_eq!(fixed, "C:/Users/ana/out/$(FILE.NAME)", "{home}");
        let pattern = Pattern::parse(&fixed).expect("a pattern");
        assert_eq!(
            pattern.expand(&Values::default()),
            "C:/Users/ana/out/",
            "{home}"
        );
    }
    let fixed = home_for_tilde("~", Some(Path::new(r"D:\ana")));
    assert_eq!(fixed, "D:/ana");
}

#[test]
fn the_mtime_in_whole_seconds_is_compared_with_the_change_time() {
    let at = |secs: u64, millis: u64| UNIX_EPOCH + Duration::from_millis(secs * 1000 + millis);
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("file");
    let file = File::create(&path).expect("a file");
    file.set_modified(at(1000, 900)).expect("a time");
    // 1000.9 s reads as 1000 s: not newer than a change at 1000.5 s.
    assert!(older_than(&path, Some(at(1000, 500))));
    assert!(older_than(&path, Some(at(1000, 0))));
    assert!(!older_than(&path, Some(at(999, 999))));
    // A photo never changed keeps its file.
    assert!(!older_than(&path, None));
    // A file with no time, or no file, is exported again.
    assert!(older_than(&dir.path().join("missing"), None));
}

/// A target for a photo in `folder` under `on_conflict`, with `bytes` written.
fn target(folder: &Path, on_conflict: OnConflict, bytes: &[u8]) -> Target {
    use std::io::Write;
    let pattern = format!(
        "{}/$(FILE.NAME)",
        folder.to_string_lossy().replace('\\', "/")
    );
    let disk = Disk::new(&pattern, on_conflict, 1, None).expect("a pattern");
    let values = Values {
        path: "/p/IMG.ARW".to_owned(),
        sequence: 1,
        ..Values::default()
    };
    let Prepared::Write(mut target) = disk.prepare(&values, "jpg", None).expect("prepared") else {
        panic!("a free name is written");
    };
    target.file().write_all(bytes).expect("written");
    target
}

/// A rename that never replaces, as FAT and some network mounts answer it: with an
/// error of `kind`, and the file handed back.
fn refused(kind: io::ErrorKind) -> impl Fn(NamedTempFile, &Path) -> Result<File, PersistError> {
    move |file, _| {
        Err(PersistError {
            error: kind.into(),
            file,
        })
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .expect("the folder")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

// These stand in for the file system with `finish_with`: the fallback's logic is
// tested, not a FAT volume's answers, which only such a volume gives.
#[test]
fn a_rename_the_file_system_refuses_falls_back_to_checking_then_renaming() {
    let folder = tempfile::tempdir().expect("a folder");
    for kind in [
        io::ErrorKind::Unsupported,
        io::ErrorKind::InvalidInput,
        io::ErrorKind::PermissionDenied,
    ] {
        let stored = target(folder.path(), OnConflict::CreateUniqueFilename, b"ours")
            .finish_with(refused(kind))
            .expect("stored");
        assert_eq!(
            stored,
            Stored::Written(folder.path().join("IMG.jpg")),
            "{kind}"
        );
        fs::remove_file(folder.path().join("IMG.jpg")).expect("removed");
    }
}

#[test]
fn a_unique_name_taken_when_no_rename_keeps_a_file_takes_the_next_free_one() {
    let folder = tempfile::tempdir().expect("a folder");
    let target = target(folder.path(), OnConflict::CreateUniqueFilename, b"ours");
    fs::write(folder.path().join("IMG.jpg"), b"theirs").expect("theirs");
    fs::write(folder.path().join("IMG_01.jpg"), b"theirs too").expect("theirs");
    let stored = target
        .finish_with(refused(io::ErrorKind::Unsupported))
        .expect("stored");
    assert_eq!(stored, Stored::Written(folder.path().join("IMG_02.jpg")));
    assert_eq!(
        fs::read(folder.path().join("IMG_02.jpg")).expect("ours"),
        b"ours"
    );
    assert_eq!(
        fs::read(folder.path().join("IMG.jpg")).expect("theirs"),
        b"theirs"
    );
    assert_eq!(
        names(folder.path()),
        ["IMG.jpg", "IMG_01.jpg", "IMG_02.jpg"]
    );
}

#[test]
fn skip_when_no_rename_keeps_a_file_skips_a_name_that_is_taken_and_writes_a_free_one() {
    let folder = tempfile::tempdir().expect("a folder");
    let free = target(folder.path(), OnConflict::Skip, b"ours");
    let taken = target(folder.path(), OnConflict::Skip, b"ours too");
    let stored = free
        .finish_with(refused(io::ErrorKind::Unsupported))
        .expect("stored");
    assert_eq!(stored, Stored::Written(folder.path().join("IMG.jpg")));
    let stored = taken
        .finish_with(refused(io::ErrorKind::Unsupported))
        .expect("stored");
    assert!(matches!(
        stored,
        Stored::Skipped(Skipped {
            why: Why::Exists,
            ..
        })
    ));
    // The first photo's file is as it was written, and no temporary file remains.
    assert_eq!(
        fs::read(folder.path().join("IMG.jpg")).expect("ours"),
        b"ours"
    );
    assert_eq!(names(folder.path()), ["IMG.jpg"]);
}

#[test]
fn overwrite_never_asks_for_the_rename_that_keeps_a_file() {
    let folder = tempfile::tempdir().expect("a folder");
    fs::write(folder.path().join("IMG.jpg"), b"old").expect("old");
    let target = target(folder.path(), OnConflict::Overwrite, b"new");
    let stored = target
        .finish_with(|_, _| panic!("Overwrite replaces"))
        .expect("stored");
    assert_eq!(stored, Stored::Written(folder.path().join("IMG.jpg")));
    assert_eq!(
        fs::read(folder.path().join("IMG.jpg")).expect("new"),
        b"new"
    );
}

/// A disk for `pattern` under `on_conflict`, one photo.
fn disk(pattern: &Path, on_conflict: OnConflict) -> Disk {
    let pattern = format!(
        "{}/$(FILE.NAME)",
        pattern.to_string_lossy().replace('\\', "/")
    );
    Disk::new(&pattern, on_conflict, 1, None).expect("a pattern")
}

fn photo() -> Values {
    Values {
        path: "/p/IMG.ARW".to_owned(),
        sequence: 1,
        ..Values::default()
    }
}

const MODES: [OnConflict; 4] = [
    OnConflict::CreateUniqueFilename,
    OnConflict::Overwrite,
    OnConflict::OverwriteIfChanged,
    OnConflict::Skip,
];

#[test]
fn foresee_says_what_prepare_does_for_each_on_conflict() {
    let folder = tempfile::tempdir().expect("a folder");
    let now = SystemTime::now();
    let hour = Duration::from_secs(3600);
    for (taken, changed) in [
        (&[][..], None),
        (&["IMG.jpg"][..], None),
        (&["IMG.jpg", "IMG_01.jpg"][..], None),
        // The file is newer than the edit, and older.
        (&["IMG.jpg"][..], Some(now - hour)),
        (&["IMG.jpg"][..], Some(now + hour)),
    ] {
        for mode in MODES {
            for name in ["IMG.jpg", "IMG_01.jpg"] {
                let _ = fs::remove_file(folder.path().join(name));
            }
            for name in taken {
                fs::write(folder.path().join(name), b"there").expect("a file");
            }
            let disk = disk(folder.path(), mode);
            let foreseen = disk
                .foresee(&photo(), "jpg", changed, &Claimed::default())
                .expect("foreseen");
            let prepared = disk.prepare(&photo(), "jpg", changed).expect("prepared");
            match prepared {
                Prepared::Skip(skipped) => {
                    assert_eq!(
                        foreseen.action,
                        Action::Skip(skipped.why),
                        "{mode:?} {taken:?}"
                    );
                    assert_eq!(foreseen.path, skipped.path);
                }
                Prepared::Write(target) => {
                    assert_eq!(foreseen.path, target.path(), "{mode:?} {taken:?}");
                    let expected = match (mode, taken.len()) {
                        (OnConflict::CreateUniqueFilename, 0) => Action::Write,
                        (OnConflict::CreateUniqueFilename, _) => Action::Number,
                        (_, 0) => Action::Write,
                        _ => Action::Overwrite,
                    };
                    assert_eq!(foreseen.action, expected, "{mode:?} {taken:?}");
                }
            }
            assert_eq!(foreseen.exists, !taken.is_empty(), "{mode:?} {taken:?}");
        }
    }
}

#[test]
fn foresee_makes_no_folder_and_no_file() {
    let folder = tempfile::tempdir().expect("a folder");
    let deeper = folder.path().join("not/yet/made");
    for mode in MODES {
        let foreseen = disk(&deeper, mode)
            .foresee(&photo(), "jpg", None, &Claimed::default())
            .expect("foreseen");
        assert_eq!(foreseen.path, deeper.join("IMG.jpg"));
        assert_eq!(foreseen.action, Action::Write);
    }
    assert!(names(folder.path()).is_empty(), "nothing was made");
}

#[test]
fn a_file_an_earlier_photo_takes_counts_as_there_for_the_next() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut claimed = Claimed::default();
    claimed.insert(&folder.path().join("IMG.jpg"));
    let changed = Some(SystemTime::now() + Duration::from_secs(3600));
    let action = |mode| {
        disk(folder.path(), mode)
            .foresee(&photo(), "jpg", changed, &claimed)
            .expect("foreseen")
    };
    let unique = action(OnConflict::CreateUniqueFilename);
    assert_eq!(unique.action, Action::Number);
    assert_eq!(unique.path, folder.path().join("IMG_01.jpg"));
    assert_eq!(action(OnConflict::Overwrite).action, Action::Overwrite);
    assert_eq!(action(OnConflict::Skip).action, Action::Skip(Why::Exists));
    // Written moments ago, so newer than the edit.
    assert_eq!(
        action(OnConflict::OverwriteIfChanged).action,
        Action::Skip(Why::NotChanged)
    );
}

#[test]
fn the_sequence_rule_is_told() {
    let said = |pattern, photos| {
        Disk::new(pattern, OnConflict::Skip, photos, None)
            .expect("a pattern")
            .sequence_added()
    };
    assert!(said("/out/IMG", 3));
    assert!(!said("/out/IMG", 1));
    assert!(!said("/out/$(FILE.NAME)", 3));
}

#[test]
fn a_folder_is_ready_or_made_or_blocked() {
    let folder = tempfile::tempdir().expect("a folder");
    assert_eq!(preflight(folder.path()), Preflight::Ready);
    // Missing folders are made, from the nearest that is there.
    assert_eq!(
        preflight(&folder.path().join("a/b")),
        Preflight::Creates {
            from: folder.path().to_owned()
        }
    );
    // A file where a folder is wanted, or on the way to it.
    let file = folder.path().join("file");
    fs::write(&file, b"x").expect("a file");
    let blocked = Preflight::Blocked {
        at: file.clone(),
        why: Blocked::NotAFolder,
    };
    assert_eq!(preflight(&file), blocked);
    assert_eq!(preflight(&file.join("sub")), blocked);
    assert!(names(folder.path()) == ["file"], "nothing was made");
}

#[test]
fn a_folder_nobody_may_write_is_blocked_and_one_below_it_too() {
    let folder = tempfile::tempdir().expect("a folder");
    let locked = folder.path().join("locked");
    fs::create_dir(&locked).expect("a folder");
    // The bits are what is read, so root's tests too; Windows keeps none.
    set_mode(&locked, 0o555);
    if mode(&locked).is_none() {
        return;
    }
    let blocked = Preflight::Blocked {
        at: locked.clone(),
        why: Blocked::ReadOnly,
    };
    assert_eq!(preflight(&locked), blocked);
    assert_eq!(preflight(&locked.join("new/deeper")), blocked);
    set_mode(&locked, 0o755);
    assert_eq!(preflight(&locked), Preflight::Ready);
}

#[test]
fn a_relative_folder_is_made_in_the_current_folder_if_that_is_there() {
    let here = tempfile::tempdir().expect("a folder");
    let missing = Path::new("zz-no-such-folder/deeper");
    assert_eq!(
        preflight_from(missing, here.path()),
        Preflight::Creates {
            from: here.path().to_owned()
        }
    );
}

#[test]
fn a_relative_folder_in_a_current_folder_nobody_may_write_is_blocked() {
    let folder = tempfile::tempdir().expect("a folder");
    let locked = folder.path().join("locked");
    fs::create_dir(&locked).expect("a folder");
    // The bits are what is read, so root's tests too; Windows keeps none.
    set_mode(&locked, 0o555);
    if mode(&locked).is_none() {
        return;
    }
    assert_eq!(
        preflight_from(Path::new("zz-no-such-folder"), &locked),
        Preflight::Blocked {
            at: locked.clone(),
            why: Blocked::ReadOnly
        }
    );
    set_mode(&locked, 0o755);
}

#[test]
fn a_link_that_leads_nowhere_is_blocked_on_the_way_and_as_the_folder() {
    if !apertrust_base::testing::links_allowed() {
        return;
    }
    let folder = tempfile::tempdir().expect("a folder");
    let link = folder.path().join("link");
    symlink(folder.path().join("nowhere"), &link).expect("a link");
    let blocked = Preflight::Blocked {
        at: link.clone(),
        why: Blocked::NotAFolder,
    };
    assert_eq!(preflight(&link), blocked);
    assert_eq!(preflight(&link.join("sub/deeper")), blocked);
    // A link to a folder is that folder.
    let real = folder.path().join("real");
    fs::create_dir(&real).expect("a folder");
    let good = folder.path().join("good");
    symlink(&real, &good).expect("a link");
    assert_eq!(preflight(&good), Preflight::Ready);
    assert_eq!(
        preflight(&good.join("new")),
        Preflight::Creates { from: good }
    );
}

#[test]
fn names_differing_in_case_are_one_file_where_the_system_folds_them() {
    let folder = tempfile::tempdir().expect("a folder");
    let upper = folder.path().join("IMG.jpg");
    let lower = folder.path().join("img.jpg");
    let mut folded = Claimed::new(true);
    folded.insert(&upper);
    assert!(folded.contains(&lower));
    assert!(folded.contains(&upper));
    let mut exact = Claimed::new(false);
    exact.insert(&upper);
    assert!(!exact.contains(&lower));
    assert!(exact.contains(&upper));
    // The next photo's name is numbered as the export would number it.
    let mut claimed = Claimed::new(true);
    claimed.insert(&folder.path().join("img.JPG"));
    let foreseen = disk(folder.path(), OnConflict::CreateUniqueFilename)
        .foresee(&photo(), "jpg", None, &claimed)
        .expect("foreseen");
    assert_eq!(foreseen.action, Action::Number);
    // The platform's own choice is the file systems' usual one there: macOS's and
    // Windows' default disks fold the case.
    let mut platform = Claimed::default();
    platform.insert(&upper);
    let folds = matches!(Platform::THIS, Platform::Mac | Platform::Windows);
    assert_eq!(platform.contains(&lower), folds);
}

#[test]
fn a_volume_that_is_not_connected_is_told() {
    for (path, volume) in [
        ("/Volumes/Card/out", "/Volumes/Card"),
        ("/media/ana/CARD/out", "/media/ana/CARD"),
        ("/run/media/ana/CARD/out/x", "/run/media/ana/CARD"),
    ] {
        // Names no disk has.
        let path = path
            .replace("Card", "apertrust-no-disk")
            .replace("CARD", "apertrust-no-disk");
        let volume = volume
            .replace("Card", "apertrust-no-disk")
            .replace("CARD", "apertrust-no-disk");
        assert_eq!(
            preflight(Path::new(&path)),
            Preflight::Blocked {
                at: PathBuf::from(volume),
                why: Blocked::NotConnected
            },
            "{path}"
        );
    }
}

#[test]
fn a_volume_is_found_by_where_systems_mount_them() {
    let volume = |path: &str| volume_of(Path::new(path));
    assert_eq!(
        volume("/Volumes/Photos/a/b"),
        Some("/Volumes/Photos".into())
    );
    assert_eq!(volume("/Volumes/Photos"), Some("/Volumes/Photos".into()));
    assert_eq!(volume("/media/ana/CARD/x"), Some("/media/ana/CARD".into()));
    assert_eq!(
        volume("/run/media/ana/CARD"),
        Some("/run/media/ana/CARD".into())
    );
    // Not a volume: the folder above them, or anywhere else.
    for path in [
        "/Volumes",
        "/media/ana",
        "/run/media/ana",
        "/run/user",
        "/home/ana",
        "out/x",
    ] {
        assert_eq!(volume(path), None, "{path}");
    }
}

/// A file an export names is in the system's separators, though its pattern writes `/`:
/// `C:\out\IMG.jpg` on Windows, where the photo's own folder comes with `\` too, never
/// `C:\photos/out\IMG.jpg`; elsewhere as the pattern writes it.
#[test]
fn a_named_file_is_in_the_system_s_separators() {
    let disk =
        Disk::new("$(FILE.FOLDER)/out/$(FILE.NAME)", OnConflict::Skip, 1, None).expect("a pattern");
    let values = Values {
        path: Path::new("photos")
            .join("IMG.ARW")
            .to_string_lossy()
            .into_owned(),
        ..Values::default()
    };
    let name = disk.name(&values, "jpg").expect("a name");
    let expected = match Platform::THIS {
        Platform::Windows => r"photos\out\IMG.jpg",
        Platform::Mac | Platform::Linux | Platform::Android => "photos/out/IMG.jpg",
    };
    assert_eq!(name.to_string_lossy(), expected);
    assert_eq!(
        system_separators("D:/a/b"),
        match Platform::THIS {
            Platform::Windows => r"D:\a\b",
            Platform::Mac | Platform::Linux | Platform::Android => "D:/a/b",
        }
    );
}
