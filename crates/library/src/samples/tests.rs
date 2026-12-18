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

//! The sample photos against a server the test runs on 127.0.0.1, one body a connection,
//! never the Internet, with zips `testing` makes.

use super::*;
use crate::testing::{Server, sha256, zip_of};

/// Release 7 of `zip`.
fn release_of(zip: &[u8]) -> Release {
    Release {
        number: 7,
        size: zip.len() as u64,
        sha256: sha256(zip),
    }
}

/// A `SHA256SUMS` giving release 7's zip `digest`, `marker` before its name, among others.
fn sums(digest: &str, marker: &str) -> Vec<u8> {
    format!(
        "{}  notes.txt\n{digest} {marker}Apertrust-Sample-Photos-7.zip\n",
        "cd".repeat(32)
    )
    .into_bytes()
}

fn downloader() -> Downloader {
    Downloader::new("1.2.3")
}

/// Gets `release` under `downloads` into `parent`, with no progress and no cancel.
fn get_into(downloads: &str, release: &Release, parent: &Path) -> Result<PathBuf, Error> {
    get(
        &downloader(),
        downloads,
        release,
        parent,
        false,
        &mut |_, _| {},
        &|| false,
    )
}

/// Replaces the folder in `parent` with `release` under `downloads`, with no progress and
/// the cancel `cancel`.
fn replace_into(
    downloads: &str,
    release: &Release,
    parent: &Path,
    cancel: &dyn Fn() -> bool,
) -> Result<PathBuf, Error> {
    get(
        &downloader(),
        downloads,
        release,
        parent,
        true,
        &mut |_, _| {},
        cancel,
    )
}

/// The names in `folder`.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn gets_the_photos_into_their_folder() {
    let parent = tempfile::tempdir().unwrap();
    let zip = zip_of(&[
        ("Apertrust Sample Photos/", b""),
        ("Apertrust Sample Photos/one.raf", b"one"),
        ("Apertrust Sample Photos/more/two.nef", b"two"),
    ]);
    let server = Server::start(vec![zip.clone()]);
    let release = release_of(&zip);
    let mut seen = Vec::new();
    let folder = get(
        &downloader(),
        &server.url,
        &release,
        parent.path(),
        false,
        &mut |done, total| seen.push((done, total)),
        &|| false,
    )
    .unwrap();
    server.done();
    assert_eq!(folder, parent.path().join("Apertrust Sample Photos"));
    assert_eq!(fs::read(folder.join("one.raf")).unwrap(), b"one");
    assert_eq!(fs::read(folder.join("more/two.nef")).unwrap(), b"two");
    assert_eq!(seen.last(), Some(&(zip.len() as u64, zip.len() as u64)));
    assert_eq!(
        names(parent.path()),
        ["Apertrust Sample Photos"],
        "no zip, partial file or unpacking folder left"
    );
}

#[test]
fn a_folder_there_already_is_returned_with_nothing_fetched() {
    let parent = tempfile::tempdir().unwrap();
    let there = parent.path().join("Apertrust Sample Photos");
    fs::create_dir(&there).unwrap();
    fs::write(there.join("mine.raf"), b"mine").unwrap();
    // Nothing listens there: a request would fail the get.
    let release = release_of(b"unused");
    assert_eq!(
        get_into("http://127.0.0.1:9/never", &release, parent.path()).unwrap(),
        there
    );
    assert_eq!(names(&there), ["mine.raf"]);
    assert_eq!(names(parent.path()), ["Apertrust Sample Photos"]);
}

#[test]
fn replacing_overwrites_the_set_s_files_and_keeps_the_others() {
    let parent = tempfile::tempdir().unwrap();
    let there = parent.path().join("Apertrust Sample Photos");
    fs::create_dir_all(there.join("more")).unwrap();
    fs::write(there.join("one.raf"), b"edited").unwrap();
    fs::write(there.join("more/two.nef"), b"edited").unwrap();
    fs::write(there.join("mine.raf"), b"mine").unwrap();
    fs::write(there.join("more/mine.nef"), b"mine").unwrap();
    let zip = zip_of(&[
        ("Apertrust Sample Photos/", b""),
        ("Apertrust Sample Photos/one.raf", b"one"),
        ("Apertrust Sample Photos/more/two.nef", b"two"),
        ("Apertrust Sample Photos/new/three.dng", b"three"),
    ]);
    let server = Server::start(vec![zip.clone()]);
    let folder = replace_into(&server.url, &release_of(&zip), parent.path(), &|| false).unwrap();
    server.done();
    assert_eq!(folder, there);
    assert_eq!(fs::read(there.join("one.raf")).unwrap(), b"one");
    assert_eq!(fs::read(there.join("more/two.nef")).unwrap(), b"two");
    assert_eq!(fs::read(there.join("new/three.dng")).unwrap(), b"three");
    assert_eq!(fs::read(there.join("mine.raf")).unwrap(), b"mine");
    assert_eq!(fs::read(there.join("more/mine.nef")).unwrap(), b"mine");
    assert_eq!(
        names(parent.path()),
        ["Apertrust Sample Photos"],
        "no zip or unpacking folder left"
    );
}

#[test]
fn a_cancel_before_the_moves_leaves_the_old_files_as_they_were() {
    let parent = tempfile::tempdir().unwrap();
    let there = parent.path().join("Apertrust Sample Photos");
    fs::create_dir(&there).unwrap();
    fs::write(there.join("one.raf"), b"edited").unwrap();
    fs::write(there.join("mine.raf"), b"mine").unwrap();
    let zip = zip_of(&[("Apertrust Sample Photos/one.raf", b"one")]);
    let server = Server::start(vec![zip.clone()]);
    let release = release_of(&zip);
    // Cancelled once the zip has arrived, as it starts unpacking.
    let arrived = parent.path().join(format!(".{}", zip_name(release.number)));
    let error =
        replace_into(&server.url, &release, parent.path(), &|| arrived.exists()).unwrap_err();
    server.done();
    assert!(
        matches!(error, Error::Download(download::Error::Cancelled)),
        "{error:?}"
    );
    assert_eq!(fs::read(there.join("one.raf")).unwrap(), b"edited");
    assert_eq!(names(&there), ["mine.raf", "one.raf"]);
    assert_eq!(names(parent.path()), ["Apertrust Sample Photos"]);
}

#[test]
fn a_cancel_during_the_last_entry_leaves_the_old_files_as_they_were() {
    let parent = tempfile::tempdir().unwrap();
    let there = parent.path().join("Apertrust Sample Photos");
    fs::create_dir(&there).unwrap();
    fs::write(there.join("one.raf"), b"edited").unwrap();
    let zip = zip_of(&[("Apertrust Sample Photos/one.raf", b"one")]);
    let server = Server::start(vec![zip.clone()]);
    let release = release_of(&zip);
    // Cancelled once the only entry is unpacked: the check before it passed.
    let unpacked = parent
        .path()
        .join(".Apertrust Sample Photos.unpacking/Apertrust Sample Photos/one.raf");
    let error =
        replace_into(&server.url, &release, parent.path(), &|| unpacked.exists()).unwrap_err();
    server.done();
    assert!(
        matches!(error, Error::Download(download::Error::Cancelled)),
        "{error:?}"
    );
    assert_eq!(fs::read(there.join("one.raf")).unwrap(), b"edited");
    assert_eq!(names(parent.path()), ["Apertrust Sample Photos"]);
}

#[test]
fn replacing_where_the_folder_is_not_there_gets_it_as_a_first_get() {
    let parent = tempfile::tempdir().unwrap();
    let zip = zip_of(&[("Apertrust Sample Photos/one.raf", b"one")]);
    let server = Server::start(vec![zip.clone()]);
    let folder = replace_into(&server.url, &release_of(&zip), parent.path(), &|| false).unwrap();
    server.done();
    assert_eq!(fs::read(folder.join("one.raf")).unwrap(), b"one");
}

#[test]
fn refuses_an_entry_that_leaves_its_folder() {
    for name in [
        "../outside.raf",
        "Apertrust Sample Photos/../../outside.raf",
        "Apertrust Sample Photos/../inside.raf",
        "/outside.raf",
        "C:/outside.raf",
        "Apertrust Sample Photos\\..\\..\\outside.raf",
    ] {
        let parent = tempfile::tempdir().unwrap();
        let zip = zip_of(&[
            ("Apertrust Sample Photos/one.raf", b"one"),
            (name, b"outside"),
        ]);
        let server = Server::start(vec![zip.clone()]);
        let error = get_into(&server.url, &release_of(&zip), parent.path()).unwrap_err();
        server.done();
        assert!(matches!(error, Error::Unsafe { .. }), "{name}: {error:?}");
        assert!(names(parent.path()).is_empty(), "{name}: nothing left");
    }
}

#[test]
fn refuses_a_zip_that_is_not_one_folder() {
    let parent = tempfile::tempdir().unwrap();
    let zip = zip_of(&[("one.raf", b"one"), ("two.raf", b"two")]);
    let server = Server::start(vec![zip.clone()]);
    let error = get_into(&server.url, &release_of(&zip), parent.path()).unwrap_err();
    server.done();
    assert!(matches!(error, Error::Layout), "{error:?}");
    assert!(names(parent.path()).is_empty(), "nothing left");
}

#[test]
fn a_wrong_sha256_leaves_no_folder() {
    let parent = tempfile::tempdir().unwrap();
    let zip = zip_of(&[("Apertrust Sample Photos/one.raf", b"one")]);
    let server = Server::start(vec![zip.clone()]);
    let release = Release {
        sha256: "0".repeat(64),
        ..release_of(&zip)
    };
    let error = get_into(&server.url, &release, parent.path()).unwrap_err();
    server.done();
    assert!(
        matches!(error, Error::Download(download::Error::Checksum { .. })),
        "{error:?}"
    );
    assert!(names(parent.path()).is_empty(), "nothing left");
}

#[test]
fn a_cancel_while_unpacking_leaves_no_folder() {
    let parent = tempfile::tempdir().unwrap();
    let zip = zip_of(&[("Apertrust Sample Photos/one.raf", b"one")]);
    let server = Server::start(vec![zip.clone()]);
    let release = release_of(&zip);
    // Cancelled once the zip has arrived, as it starts unpacking.
    let arrived = parent.path().join(format!(".{}", zip_name(release.number)));
    let cancel = || arrived.exists();
    let error = get(
        &downloader(),
        &server.url,
        &release,
        parent.path(),
        false,
        &mut |_, _| {},
        &cancel,
    )
    .unwrap_err();
    server.done();
    assert!(
        matches!(error, Error::Download(download::Error::Cancelled)),
        "{error:?}"
    );
    assert!(names(parent.path()).is_empty(), "nothing left");
}

#[test]
fn looks_a_release_up_and_gets_it_checked_against_its_sums_and_size() {
    for marker in [" ", "*"] {
        let parent = tempfile::tempdir().unwrap();
        let zip = zip_of(&[("Apertrust Sample Photos/one.raf", b"one")]);
        let digest = sha256(&zip).to_ascii_uppercase();
        // The sums, the zip's HEAD, then the zip.
        let server = Server::start(vec![sums(&digest, marker), zip.clone(), zip.clone()]);
        let release = Release::look_up(&downloader(), &server.url, 7).unwrap();
        assert_eq!(release, release_of(&zip), "{marker:?}");
        let folder = get_into(&server.url, &release, parent.path()).unwrap();
        assert_eq!(fs::read(folder.join("one.raf")).unwrap(), b"one");
        let requests = server.done();
        let path = |file: &str| format!("/file/photos-7/{file} HTTP/1.1");
        assert_eq!(
            requests,
            [
                format!("GET {}", path("SHA256SUMS")),
                format!("HEAD {}", path("Apertrust-Sample-Photos-7.zip")),
                format!("GET {}", path("Apertrust-Sample-Photos-7.zip")),
            ],
            "{marker:?}"
        );
    }
}

#[test]
fn a_release_whose_sums_give_its_zip_no_sha256_is_the_release_s_error() {
    for sums in [
        format!("{}  Apertrust-Sample-Photos-8.zip\n", "ab".repeat(32)).into_bytes(),
        Vec::new(),
        sums("not a digest", " "),
        sums(&"ab".repeat(31), " "),
        sums(&"xy".repeat(32), " "),
        sums(&"ab".repeat(32), ""),
    ] {
        let server = Server::start(vec![sums.clone()]);
        let error = Release::look_up(&downloader(), &server.url, 7).unwrap_err();
        server.done();
        let sums = String::from_utf8_lossy(&sums);
        assert!(
            matches!(error, Error::Release { number: 7, .. }),
            "{sums}: {error:?}"
        );
    }
}

#[test]
fn a_release_not_found_is_the_release_s_error() {
    let server = Server::answering("404 Not Found", vec![b"Not Found".to_vec()]);
    let error = Release::look_up(&downloader(), &server.url, 9).unwrap_err();
    assert_eq!(server.done().len(), 1, "no HEAD after its sums");
    assert!(
        matches!(error, Error::Release { number: 9, .. }),
        "{error:?}"
    );
}

#[test]
fn a_zip_of_another_size_or_sha256_than_looked_up_leaves_no_folder() {
    let zip = zip_of(&[("Apertrust Sample Photos/one.raf", b"one")]);
    let other = zip_of(&[("Apertrust Sample Photos/two.raf", b"two and more")]);
    // The size another zip's, or the SHA-256 another of a zip of the same size.
    let mut same_size = zip.clone();
    *same_size.last_mut().unwrap() ^= 1;
    for (head, digest, size) in [
        (&other, sha256(&zip), true),
        (&zip, sha256(&same_size), false),
    ] {
        let parent = tempfile::tempdir().unwrap();
        let server = Server::start(vec![sums(&digest, " "), head.clone(), zip.clone()]);
        let release = Release::look_up(&downloader(), &server.url, 7).unwrap();
        let error = get_into(&server.url, &release, parent.path()).unwrap_err();
        server.done();
        let refused = match error {
            Error::Download(download::Error::Size { .. }) => size,
            Error::Download(download::Error::Checksum { .. }) => !size,
            _ => false,
        };
        assert!(refused, "{error:?}");
        assert!(names(parent.path()).is_empty(), "nothing left");
    }
}

#[test]
fn the_setting_unset_or_0_names_the_builds_release() {
    for (setting, number) in [
        (None, PINNED),
        (Some(0), PINNED),
        (Some(PINNED + 1), PINNED + 1),
    ] {
        let server = Server::answering("404 Not Found", vec![Vec::new()]);
        let error = release(&downloader(), &server.url, setting).unwrap_err();
        let requests = server.done();
        assert!(
            matches!(error, Error::Release { number: n, .. } if n == number),
            "{setting:?}: {error:?}"
        );
        let asked = format!("GET /file/photos-{number}/SHA256SUMS HTTP/1.1");
        assert_eq!(requests, [asked], "{setting:?}");
    }
    assert_eq!(
        DOWNLOADS,
        "https://github.com/apertrust/apertrust-sample-photos/releases/download"
    );
}
