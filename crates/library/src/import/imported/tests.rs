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

//! The trees the check walks, worked out from the patterns, and the candidates it finds.

use tempfile::TempDir;

use super::*;
use crate::testing::preserved;

/// The person's folders, under a home at `home`, its folders joined with `/`.
fn places(home: &str) -> Places {
    Places {
        home: Some(PathBuf::from(home)),
        pictures: Some(PathBuf::from(format!("{home}/Pictures"))),
        desktop: Some(PathBuf::from(format!("{home}/Desktop"))),
        user_name: "ana".to_owned(),
        open_folder: None,
    }
}

/// `$(FOLDER.HOME)`, `$(FOLDER.PICTURES)` and a leading `~` come from the places; a pattern is cut
/// at its first other variable, back to the last whole folder; what is no absolute folder,
/// or the file system's root, `/`, is no tree, as on macOS and Linux, on every system.
#[test]
fn a_tree_is_its_pattern_up_to_its_first_other_variable() {
    let ana = places("/home/ana");
    let root = |pattern: &str| tree_root_as(pattern, &ana, false, "C:");
    let path = |text: &str| Some(PathBuf::from(text));
    assert_eq!(
        root("$(FOLDER.PICTURES)/Apertrust"),
        path("/home/ana/Pictures/Apertrust")
    );
    assert_eq!(
        root("$(FOLDER.HOME)/Photos/$(YEAR)"),
        path("/home/ana/Photos")
    );
    assert_eq!(
        root("$(FOLDER.HOME)/Photos/Shoot_$(IMPORT.NAME)"),
        path("/home/ana/Photos")
    );
    assert_eq!(root("~/Archive"), path("/home/ana/Archive"));
    assert_eq!(
        root("/Volumes/NAS/$(USERNAME)/in"),
        path("/Volumes/NAS/ana/in")
    );
    assert_eq!(root("$(EXIF.YEAR)/x"), None);
    assert_eq!(root("relative/folder"), None);
    assert_eq!(root("$(UNKNOWN_VARIABLE)/x"), None);
    assert_eq!(root("$(FOLDER.PICTURES)/x"), path("/home/ana/Pictures/x"));
    // The file system's root is refused; any other volume is a tree, its root too.
    assert_eq!(root("/$(YEAR)"), None);
    assert_eq!(root("/"), None);
    assert_eq!(root("/Volumes/Photos/$(YEAR)"), path("/Volumes/Photos"));
    assert_eq!(root("/Volumes/Photos"), path("/Volumes/Photos"));
    assert_eq!(root("/media/ana/Backup/$(YEAR)"), path("/media/ana/Backup"));
    assert_eq!(root("C:/Photos"), None, "no drive on macOS and Linux");
    // The root spelled with dot components is the root, and a folder so spelled a folder.
    for spelled in ["/./", "/.", "/./.", "//", "/..", "/a/..", "/./../$(YEAR)"] {
        assert_eq!(root(spelled), None, "{spelled}");
    }
    assert_eq!(root("/Volumes/./Photos/"), path("/Volumes/./Photos/"));
    assert_eq!(root("/Volumes/Photos/./"), path("/Volumes/Photos/./"));
    assert_eq!(root("/a/../Photos"), path("/a/../Photos"));
}

/// Where the system names no Pictures folder, as Linux without its user folders,
/// `$(FOLDER.PICTURES)` is the home's Pictures, as darktable's is; with no home either, no
/// tree.
#[test]
fn with_no_pictures_folder_the_home_s_pictures_stands_in() {
    let no_pictures = Places {
        pictures: None,
        ..places("/home/ana")
    };
    assert_eq!(
        tree_root_as("$(FOLDER.PICTURES)/Apertrust", &no_pictures, false, "C:"),
        Some(PathBuf::from("/home/ana/Pictures/Apertrust"))
    );
    let nobody = Places::default();
    assert_eq!(
        tree_root_as("$(FOLDER.PICTURES)/$(YEAR)", &nobody, false, "C:"),
        None
    );
}

/// On Windows, as on every system: the system drive's root is refused, in any case and
/// with or without its separator; any other drive's root is a tree, as a folder is, and so
/// is a folder on the system drive or a share's.
#[test]
fn on_windows_only_the_system_drive_s_root_is_refused() {
    let ana = places("C:/Users/ana");
    let root = |pattern: &str| tree_root_as(pattern, &ana, true, "C:");
    let path = |text: &str| Some(PathBuf::from(text));
    assert_eq!(root("C:/$(YEAR)"), None);
    assert_eq!(root("c:/"), None);
    assert_eq!(root("C:"), None);
    assert_eq!(
        root("$(FOLDER.PICTURES)/Apertrust"),
        path("C:/Users/ana/Pictures/Apertrust")
    );
    assert_eq!(root("C:/Photos/$(YEAR)"), path("C:/Photos"));
    assert_eq!(root("D:/$(YEAR)"), path("D:/"));
    assert_eq!(root("D:/"), path("D:/"));
    // The system drive spelled with dot components is still it; another drive's is a tree.
    for spelled in [
        "C:/./",
        "c:/.",
        "C:/./.",
        "C:/Photos/..",
        "C:/..",
        "C:/./$(YEAR)",
    ] {
        assert_eq!(root(spelled), None, "{spelled}");
    }
    assert_eq!(root("D:/./"), path("D:/./"));
    assert_eq!(root("D:/.."), path("D:/.."));
    assert_eq!(root("E:/Photos/$(EXIF.YEAR)"), path("E:/Photos"));
    assert_eq!(root("//nas/photos/$(YEAR)"), path("//nas/photos"));
    assert_eq!(root("/Photos"), None, "no drive");
    // Windows set on another drive.
    let on_d = |pattern: &str| tree_root_as(pattern, &ana, true, "D:");
    assert_eq!(on_d("C:/$(YEAR)"), path("C:/"));
    assert_eq!(on_d("D:/$(YEAR)"), None);
}

/// The person's folders as Windows gives them, a drive's letter and backslashes, as on every
/// system: a pattern's tree starts in them, a leading `~` is the home, and the system
/// drive's root reached through them is still refused.
#[test]
fn on_windows_folders_with_backslashes_are_trees() {
    let ana = Places {
        home: Some(PathBuf::from(r"C:\Users\ana")),
        pictures: Some(PathBuf::from(r"C:\Users\ana\Pictures")),
        desktop: Some(PathBuf::from(r"C:\Users\ana\Desktop")),
        user_name: "ana".to_owned(),
        open_folder: Some(PathBuf::from(r"D:\Shoots\Lisbon")),
    };
    let root = |pattern: &str| tree_root_as(pattern, &ana, true, "C:");
    let path = |text: &str| Some(PathBuf::from(text));
    assert_eq!(
        root("$(FOLDER.PICTURES)/$(YEAR)"),
        path(r"C:\Users\ana\Pictures")
    );
    assert_eq!(
        root("$(FOLDER.PICTURES)/Apertrust"),
        path(r"C:\Users\ana\Pictures/Apertrust")
    );
    assert_eq!(root("~/Archive"), path(r"C:\Users\ana/Archive"));
    assert_eq!(root("$(FOLDER.OPEN)/$(YEAR)"), path(r"D:\Shoots\Lisbon"));
    assert_eq!(root("$(FOLDER.HOME)/../../$(YEAR)"), None);
    assert_eq!(root("$(FOLDER.HOME)/../.."), None);
}

/// The default folder's tree is walked where Folder lies elsewhere, once where Folder lies
/// inside it or it inside Folder's.
#[test]
fn the_default_folder_s_tree_is_walked_unless_folder_s_holds_it() {
    let ana = places(&rooted("/home/ana"));
    let default = "$(FOLDER.PICTURES)/Apertrust";
    let trees = |base: &str| trees(base, default, &ana);
    let path = |text: &str| PathBuf::from(rooted(text));
    assert_eq!(
        trees(&rooted("/Volumes/Albums/Wedding")),
        [
            path("/Volumes/Albums/Wedding"),
            path("/home/ana/Pictures/Apertrust")
        ]
    );
    assert_eq!(
        trees("$(FOLDER.PICTURES)/Apertrust/2026"),
        [path("/home/ana/Pictures/Apertrust")]
    );
    assert_eq!(trees("$(FOLDER.PICTURES)"), [path("/home/ana/Pictures")]);
    assert_eq!(trees(default), [path("/home/ana/Pictures/Apertrust")]);
    assert_eq!(trees("$(YEAR)"), [path("/home/ana/Pictures/Apertrust")]);
}

/// `path`, written from the root as on macOS and Linux, as a folder from a root on this
/// system: on Windows on the drive `D:`, since a path with no drive is no tree there.
fn rooted(path: &str) -> String {
    match crate::volumes::System::THIS {
        crate::volumes::System::Windows => format!("D:{path}"),
        crate::volumes::System::MacOs | crate::volumes::System::Linux => path.to_owned(),
    }
}

/// `path` as a pattern names it, a Windows path's `\` written `/`, as a pattern reads `\`
/// as an escape.
fn pattern(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// A tree that lies inside another by its name, through a symlink to a folder, is walked
/// besides it, as the outer's walk does not follow the symlink; one through plain folders
/// is walked once, either way round.
#[test]
fn a_tree_nested_through_a_symlink_is_walked_besides_the_outer() {
    if !apertrust_base::testing::links_allowed() {
        return;
    }
    let dir = TempDir::new().unwrap();
    let (outer, elsewhere) = (dir.path().join("Photos"), dir.path().join("Elsewhere"));
    fs::create_dir_all(outer.join("2026")).unwrap();
    fs::create_dir_all(elsewhere.join("Apertrust")).unwrap();
    apertrust_base::testing::symlink(&elsewhere, outer.join("Linked")).unwrap();
    let ana = places(&pattern(dir.path()));
    let inside = |base: &Path, default: &Path| trees(&pattern(base), &pattern(default), &ana);
    let through = outer.join("Linked").join("Apertrust");
    assert_eq!(inside(&outer, &through), [outer.clone(), through.clone()]);
    assert_eq!(inside(&through, &outer), [through, outer.clone()]);
    // Plain folders: the inner is the outer's.
    let plain = outer.join("2026");
    assert_eq!(inside(&outer, &plain), std::slice::from_ref(&outer));
    assert_eq!(inside(&plain, &outer), std::slice::from_ref(&outer));
}

/// The roots and the trees by name are told from their text alone: a folder between them
/// that does not answer, as on a share that hangs, holds [`trees`], which reads it, never
/// [`roots`] or [`trees_by_name`].
#[test]
fn the_roots_are_told_without_reading_a_folder() {
    let dir = TempDir::new().unwrap();
    let (outer, inner) = (dir.path().join("Photos"), dir.path().join("Photos/2026"));
    fs::create_dir_all(&inner).unwrap();
    let ana = places(&pattern(dir.path()));
    let (base, default) = (pattern(&inner), pattern(&outer));
    crate::listing::stall::hold(&inner);
    let roots = roots(&base, &default, &ana);
    assert_eq!(roots, [Some(inner.clone()), Some(outer.clone())]);
    let by_name = trees_by_name(&base, &default, &ana);
    assert_eq!(by_name, std::slice::from_ref(&outer));
    let (sent, answer) = std::sync::mpsc::channel();
    let places = ana.clone();
    std::thread::spawn(move || sent.send(trees(&base, &default, &places)));
    assert!(answer.recv_timeout(Duration::from_millis(100)).is_err());
    crate::listing::stall::release(&inner);
    let trees = answer.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(trees, [outer]);
}

/// Folder at the folder open walks that folder's tree, the default folder's beside it; with
/// none open, Folder is the default folder, whose tree alone is walked (decision 85).
#[test]
fn the_folder_open_s_tree_is_walked_else_the_default_folder_s() {
    let default = "$(FOLDER.PICTURES)/Apertrust";
    let path = |text: &str| PathBuf::from(rooted(text));
    let mut ana = places(&rooted("/home/ana"));
    ana.open_folder = Some(path("/Volumes/Albums/Lisbon"));
    assert_eq!(
        trees("$(FOLDER.OPEN)", default, &ana),
        [
            path("/Volumes/Albums/Lisbon"),
            path("/home/ana/Pictures/Apertrust")
        ]
    );
    ana.open_folder = None;
    assert_eq!(
        trees("$(FOLDER.OPEN)", default, &ana),
        [path("/home/ana/Pictures/Apertrust")]
    );
}

/// The trees of the folders `base` and `default`, given whole as patterns ([`pattern`]).
fn chosen(base: &Path, default: &Path) -> crate::import::Trees {
    crate::import::Trees {
        base_folder: pattern(base),
        default_folder: pattern(default),
        places: Places::default(),
    }
}

/// Candidates by size and name, or by the name a sidecar keeps, read only for a raw of a
/// size sought; the source's own folder left out; a tree not there holds nothing.
#[test]
fn candidates_are_found_by_size_and_name() {
    let dir = TempDir::new().unwrap();
    let tree = dir.path().join("Apertrust");
    let day = tree.join("20261108_Studio");
    let source = tree.join("incoming");
    for folder in [&day, &source] {
        fs::create_dir_all(folder).unwrap();
    }
    fs::write(day.join("A.CR3"), b"aaaa").unwrap();
    fs::write(day.join("other.CR3"), b"bbbbbb").unwrap();
    // Of another size, its sidecar never read.
    fs::write(day.join("big.CR3"), b"a much larger raw").unwrap();
    fs::write(day.join("big.CR3.apxmp"), b"not read").unwrap();
    fs::write(source.join("A.CR3"), b"aaaa").unwrap();
    let mut edits = Edits::new("test");
    edits.other.push(preserved("B.CR3"));
    fs::write(day.join("other.CR3.apxmp"), edits.to_xml()).unwrap();
    let sought = Sought::new([("A.CR3", 4), ("B.CR3", 6), ("C.CR3", 4)]);
    let gone = dir.path().join("gone");
    let found = candidates(
        &chosen(&tree, &gone),
        &source,
        std::slice::from_ref(&source),
        sought,
        || None,
        &|| false,
    );
    let Walked::Found(_, found) = found else {
        panic!("{found:?}");
    };
    let paths: Vec<Vec<&Path>> = (found.iter())
        .map(|found| found.iter().map(|c| c.path.as_path()).collect())
        .collect();
    let (a, other) = (day.join("A.CR3"), day.join("other.CR3"));
    assert_eq!(paths, [vec![a.as_path()], vec![other.as_path()], vec![]]);
    assert!(found[0][0].local);
    assert_eq!(crate::testing::reads(&day.join("big.CR3.apxmp")), 0);
    assert_eq!(crate::testing::reads(&day.join("other.CR3.apxmp")), 1);
}

/// Within a folder a raw of the photo's own name is its candidate before one that keeps the
/// name in its sidecar, whichever the folder lists first (several photos, so the listing's
/// order is both ways at least once).
#[test]
fn a_raw_of_the_photo_s_name_is_a_candidate_before_a_renamed_copy() {
    let dir = TempDir::new().unwrap();
    let tree = dir.path().join("Apertrust");
    let source = dir.path().join("incoming");
    for folder in [&tree, &source] {
        fs::create_dir_all(folder).unwrap();
    }
    let names: Vec<String> = (0..12).map(|at| format!("P{at}.CR3")).collect();
    for (at, name) in names.iter().enumerate() {
        fs::write(tree.join(name), b"aaaa").unwrap();
        let renamed = format!("Q{at}.CR3");
        fs::write(tree.join(&renamed), b"aaaa").unwrap();
        let mut edits = Edits::new("test");
        edits.other.push(preserved(name));
        fs::write(tree.join(format!("{renamed}.apxmp")), edits.to_xml()).unwrap();
    }
    let sought = Sought::new(names.iter().map(|name| (name.as_str(), 4)));
    let found = candidates(
        &chosen(&tree, &tree),
        &source,
        &[],
        sought,
        || None,
        &|| false,
    );
    let Walked::Found(_, found) = found else {
        panic!("{found:?}");
    };
    for (at, found) in found.iter().enumerate() {
        let paths: Vec<_> = found
            .iter()
            .map(|candidate| candidate.path.clone())
            .collect();
        assert_eq!(
            paths,
            [
                tree.join(format!("P{at}.CR3")),
                tree.join(format!("Q{at}.CR3"))
            ]
        );
    }
}

fn failure<T>() -> io::Result<T> {
    Err(io::Error::other("failed"))
}

/// An entry that cannot be read is skipped and the folder's others are still found; a
/// listing that keeps failing still ends, after a bound.
#[test]
fn a_failed_entry_is_skipped_and_a_failing_listing_still_ends() {
    let entries = vec![Ok(1), failure(), Ok(2), failure(), Ok(3)];
    assert_eq!(readable(entries.into_iter()).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(readable(std::iter::repeat_with(failure::<u8>)).count(), 0);
    let kept = std::iter::once(Ok(7)).chain(std::iter::repeat_with(failure));
    assert_eq!(readable(kept).collect::<Vec<_>>(), [7]);
}
