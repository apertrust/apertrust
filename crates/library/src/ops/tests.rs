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

//! The operations' tests: a folder opened, its subfolders listed, a photo's thumbnail
//! read, and a cancel or a file not on the disk ending each.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::*;
use crate::sidecar::COPIES_VERSION;
use crate::testing::{Volume, before_1970, folder};

/// The events an open sent, and how it ended.
fn run(dir: &Path, chunk: usize, cancel: &(dyn Fn() -> bool + Sync)) -> (Vec<LibraryEvent>, Ended) {
    let heard = Mutex::new(Vec::new());
    let ended = open_in_chunks(
        7,
        &Source::Folder(dir.to_owned()),
        chunk,
        &|event| heard.lock().unwrap().push(event),
        cancel,
    );
    (heard.into_inner().unwrap(), ended)
}

/// A folder's subfolders, listed alone: their names in the file browser's order, the
/// hidden one, the files and the raws left out; a folder that cannot be listed says so;
/// nothing once cancelled.
#[test]
fn a_folder_s_subfolders_are_listed_alone() {
    let dir = folder();
    let root = dir.path();
    fs::create_dir(root.join("Day 10").join("Morning")).unwrap();
    let heard = Mutex::new(Vec::new());
    let listen = |event| heard.lock().unwrap().push(event);
    assert_eq!(subfolders(7, root, root, &listen, &|| false), Ended::Listed);
    let gone = root.join("gone");
    assert_eq!(
        subfolders(7, root, &gone, &listen, &|| false),
        Ended::Listed
    );
    assert_eq!(
        subfolders(7, root, root, &listen, &|| true),
        Ended::Cancelled
    );
    let heard = heard.into_inner().unwrap();
    assert_eq!(
        heard[0],
        LibraryEvent::SubfoldersOf {
            open: 7,
            folder: root.to_owned(),
            names: vec!["Archive".into(), "day 2".into(), "Day 10".into()],
            unreadable: None,
        }
    );
    let LibraryEvent::SubfoldersOf {
        names, unreadable, ..
    } = &heard[1]
    else {
        panic!("{heard:?}");
    };
    assert!(names.is_empty() && unreadable.is_some(), "{heard:?}");
    assert_eq!(heard.len(), 2);
}

/// Only the open folder's tree is listed: a folder outside it, a relative one and one
/// with a `..` are refused, and nothing is sent.
#[test]
fn only_a_folder_inside_the_open_one_is_listed() {
    let dir = folder();
    let root = dir.path();
    let heard = Mutex::new(Vec::new());
    let listen = |event| heard.lock().unwrap().push(event);
    let outside = root.parent().unwrap().to_owned();
    for folder in [
        outside,
        root.join("Archive").join("..").join(".."),
        PathBuf::from("Archive"),
    ] {
        assert_eq!(
            subfolders(7, root, &folder, &listen, &|| false),
            Ended::Failed,
            "{folder:?}"
        );
    }
    assert!(heard.into_inner().unwrap().is_empty());
}

/// A place's subfolders are listed wherever it is; only a relative folder and one with
/// a `..` are refused, nothing sent.
#[test]
fn a_place_s_subfolders_are_listed_wherever_it_is() {
    let dir = folder();
    let place = dir.path();
    let heard = Mutex::new(Vec::new());
    let listen = |event| heard.lock().unwrap().push(event);
    for refused in [PathBuf::from("Archive"), place.join("Archive").join("..")] {
        let ended = source_subfolders(9, &refused, &listen, &|| false);
        assert_eq!(ended, Ended::Failed, "{refused:?}");
    }
    assert!(heard.lock().unwrap().is_empty());
    assert_eq!(
        source_subfolders(9, place, &listen, &|| false),
        Ended::Listed
    );
    let heard = heard.into_inner().unwrap();
    assert_eq!(
        heard,
        [LibraryEvent::SubfoldersOf {
            open: 9,
            folder: place.to_owned(),
            names: vec!["Archive".into(), "day 2".into(), "Day 10".into()],
            unreadable: None,
        }]
    );
}

/// Links count as what they point to: one to a folder is listed, one to a file or a
/// broken one is not; a name that is not text is not listed either.
#[test]
fn links_and_names_that_are_not_text_follow_the_listing_s_rules() {
    if !apertrust_base::testing::links_allowed() {
        return;
    }
    use apertrust_base::testing::symlink;
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("Real")).unwrap();
    fs::write(root.join("file.txt"), "").unwrap();
    symlink(root.join("Real"), root.join("To a folder")).unwrap();
    symlink(root.join("file.txt"), root.join("To a file")).unwrap();
    symlink(root.join("nowhere"), root.join("Broken")).unwrap();
    let not_text = apertrust_base::testing::not_text("bad", "");
    // Some file systems, as APFS, refuse such a name: then there is nothing to test.
    let made = fs::create_dir(root.join(not_text)).is_ok();
    let heard = Mutex::new(Vec::new());
    let listen = |event| heard.lock().unwrap().push(event);
    subfolders(7, root, root, &listen, &|| false);
    let heard = heard.into_inner().unwrap();
    let LibraryEvent::SubfoldersOf { names, .. } = &heard[0] else {
        panic!("{heard:?}");
    };
    assert_eq!(
        names,
        &["Real", "To a folder"],
        "made a non-text name: {made}"
    );
}

#[test]
fn an_open_reports_the_folder_its_subfolders_and_every_photo_with_its_edit() {
    let dir = folder();

    let (events, ended) = run(dir.path(), 4, &|| false);

    assert_eq!(ended, Ended::Listed);
    assert!(events.iter().all(|event| event.open() == 7));
    let name = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        events[0],
        LibraryEvent::Opened {
            open: 7,
            name,
            folder: dir.path().to_owned(),
            card: None,
        }
    );
    assert_eq!(
        events[1],
        LibraryEvent::Subfolders {
            open: 7,
            names: vec!["Archive".into(), "day 2".into(), "Day 10".into()],
        }
    );
    let (last, listed) = events[2..].split_last().unwrap();
    // Raws of four zero bytes hold no EXIF: each has no time.
    assert_eq!(
        *last,
        LibraryEvent::Taken {
            open: 7,
            times: vec![None; 6],
        }
    );
    let chunks: Vec<(&[Photo], bool)> = listed
        .iter()
        .map(|event| match event {
            LibraryEvent::Listed { photos, done, .. } => (photos.as_slice(), *done),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    let shape: Vec<(usize, bool)> = chunks.iter().map(|(p, done)| (p.len(), *done)).collect();
    assert_eq!(shape, [(4, false), (2, true)]);
    let photos: Vec<&Photo> = chunks.iter().flat_map(|(p, _)| p.iter()).collect();
    let names: Vec<&str> = photos.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        ["A.RAF", "B.CR3", "C.NEF", "D.ARW", "E.DNG", "F.ORF"]
    );
    assert!(photos.iter().all(|p| p.size == 4 && p.modified.is_some()));
    let edits: Vec<&EditState> = photos.iter().map(|p| &p.edit).collect();
    assert_eq!(edits[0], &EditState::None);
    assert_eq!(edits[1], &EditState::Edited);
    assert_eq!(
        edits[2],
        &EditState::ViewOnly(Newer::Version(COPIES_VERSION + 1))
    );
    assert!(matches!(edits[3], EditState::Unreadable(reason) if !reason.is_empty()));
    // A sidecar with nothing in it is no edit.
    assert_eq!(edits[4], &EditState::None);
    assert_eq!(edits[5], &EditState::None);
}

/// The card `Opened` names for the folder `folder` of `volume`.
fn opened_card(volume: &Volume, folder: &str) -> Option<String> {
    let (events, ended) = run(&volume.root.join(folder), 4, &|| false);
    assert_eq!(ended, Ended::Listed, "{events:?}");
    match &events[0] {
        LibraryEvent::Opened { card, .. } => card.clone(),
        other => panic!("{other:?}"),
    }
}

/// A folder on a volume with `DCIM` at its root is on a camera card, opened at the root, at
/// `DCIM` or below it (decision 85); one whose `DCIM` is not at the volume's root is not,
/// nor one with no `DCIM`.
#[test]
fn a_card_opens_view_only_at_its_root_its_dcim_and_below() {
    let card = Volume::new("EOS_DIGITAL", &["DCIM/100CANON", "MISC"]);
    for folder in ["", "DCIM", "DCIM/100CANON", "MISC"] {
        let named = opened_card(&card, folder);
        assert_eq!(named.as_deref(), Some("EOS_DIGITAL"), "{folder:?}");
    }

    let drive = Volume::new("Backup", &["Old card/DCIM/100CANON", "Photos"]);
    for folder in [
        "",
        "Old card",
        "Old card/DCIM",
        "Old card/DCIM/100CANON",
        "Photos",
    ] {
        assert_eq!(opened_card(&drive, folder), None, "{folder:?}");
    }
}

#[test]
fn an_empty_folder_sends_one_empty_chunk_done() {
    let dir = TempDir::new().unwrap();

    let (events, ended) = run(dir.path(), 4, &|| false);

    assert_eq!(ended, Ended::Listed);
    assert!(matches!(&events[1], LibraryEvent::Subfolders { names, .. } if names.is_empty()));
    assert_eq!(
        events[2..],
        [
            LibraryEvent::Listed {
                open: 7,
                photos: Vec::new(),
                done: true,
            },
            LibraryEvent::Taken {
                open: 7,
                times: Vec::new(),
            },
        ]
    );
}

#[test]
fn a_missing_folder_or_a_file_fails_without_opening() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("A.RAF");
    fs::write(&file, []).unwrap();

    for path in [dir.path().join("gone"), file] {
        let (events, ended) = run(&path, 4, &|| false);

        assert_eq!(ended, Ended::Failed);
        let [LibraryEvent::Failed { open: 7, reason }] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert!(reason.contains(&*path.to_string_lossy()), "{reason}");
    }
}

#[test]
fn a_cancel_after_the_last_chunk_sends_no_capture_times() {
    let dir = TempDir::new().unwrap();
    for i in 0..40 {
        fs::write(dir.path().join(format!("IMG_{i:02}.CR2")), []).unwrap();
    }
    let stop = AtomicBool::new(false);
    let heard = Mutex::new(Vec::new());

    let ended = open_in_chunks(
        7,
        &Source::Folder(dir.path().to_owned()),
        CHUNK,
        &|event| {
            if matches!(event, LibraryEvent::Listed { done: true, .. }) {
                stop.store(true, Ordering::SeqCst);
            }
            heard.lock().unwrap().push(event);
        },
        &|| stop.load(Ordering::SeqCst),
    );

    assert_eq!(ended, Ended::Cancelled);
    let events = heard.into_inner().unwrap();
    assert!(matches!(
        events.last(),
        Some(LibraryEvent::Listed { done: true, .. })
    ));
}

#[test]
fn a_cancel_between_chunks_ends_the_open_with_no_chunk_done() {
    let dir = TempDir::new().unwrap();
    for i in 0..10 {
        fs::write(dir.path().join(format!("IMG_{i:02}.CR2")), []).unwrap();
    }
    let stop = AtomicBool::new(false);
    let heard = Mutex::new(Vec::new());

    // The first chunk cancels the open, as a client's next Open would.
    let ended = open_in_chunks(
        7,
        &Source::Folder(dir.path().to_owned()),
        3,
        &|event| {
            if matches!(event, LibraryEvent::Listed { .. }) {
                stop.store(true, Ordering::SeqCst);
            }
            heard.lock().unwrap().push(event);
        },
        &|| stop.load(Ordering::SeqCst),
    );

    assert_eq!(ended, Ended::Cancelled);
    let events = heard.into_inner().unwrap();
    let listed: Vec<bool> = events
        .iter()
        .filter_map(|event| match event {
            LibraryEvent::Listed { done, .. } => Some(*done),
            _ => None,
        })
        .collect();
    assert_eq!(listed, [false]);
}

#[test]
fn a_cancel_while_the_folder_is_read_sends_nothing() {
    let dir = folder();
    let asked = std::sync::atomic::AtomicUsize::new(0);

    // Cancelled once the reading has begun.
    let (events, ended) = run(dir.path(), 4, &|| asked.fetch_add(1, Ordering::SeqCst) >= 1);

    assert_eq!(ended, Ended::Cancelled);
    assert!(events.is_empty(), "{events:?}");
}

/// The thumbnail events `thumbnail` sent for `photo` of `dir`.
fn thumbnails(dir: &Path, photo: &str, cancel: &(dyn Fn() -> bool + Sync)) -> Vec<LibraryEvent> {
    let heard = Mutex::new(Vec::new());
    thumbnail(
        7,
        dir,
        photo,
        256,
        &|event| heard.lock().unwrap().push(event),
        cancel,
    );
    heard.into_inner().unwrap()
}

#[test]
fn a_raw_with_no_picture_that_can_be_read_has_no_thumbnail_and_says_so() {
    let dir = folder();

    // A file that is no raw, one that is missing, and a name that is no file name.
    for photo in ["A.RAF", "gone.ARW", "../A.RAF"] {
        assert_eq!(
            thumbnails(dir.path(), photo, &|| false),
            [LibraryEvent::Thumbnail {
                open: 7,
                photo: photo.to_owned(),
                size: 256,
                image: None,
            }]
        );
    }
    // Cancelled, it tells nothing.
    assert!(thumbnails(dir.path(), "A.RAF", &|| true).is_empty());
}

/// A cloud file not on the disk, as the test hook marks it, is never read: its thumbnail
/// is told as none and its capture time is none, while the folder's other raws are read
/// as before.
#[test]
fn a_file_not_on_the_disk_gets_no_thumbnail_or_capture_time() {
    let dir = folder();
    let (cloud, local) = (dir.path().join("A.RAF"), dir.path().join("F.ORF"));
    // One dated before 1970 has no stamp, and is still not read.
    let old = dir.path().join("C.NEF");
    before_1970(&old);
    for raw in [&cloud, &old] {
        crate::testing::evict(raw);
    }
    for photo in ["A.RAF", "C.NEF"] {
        assert_eq!(
            thumbnails(dir.path(), photo, &|| false),
            [LibraryEvent::Thumbnail {
                open: 7,
                photo: photo.to_owned(),
                size: 256,
                image: None,
            }]
        );
    }
    let state = raw_state(&old).unwrap();
    assert_eq!((state.stamp, state.local), (None, false));
    assert_eq!(Fingerprints::default().get(&old, &state), None);
    assert_eq!(crate::testing::reads(&cloud), 0);
    assert_eq!(crate::testing::reads(&old), 0);
    thumbnails(dir.path(), "F.ORF", &|| false);
    assert_eq!(
        crate::testing::reads(&local),
        1,
        "a raw on the disk is read"
    );

    let (events, ended) = run(dir.path(), CHUNK, &|| false);
    assert_eq!(ended, Ended::Listed);
    let Some(LibraryEvent::Taken { times, .. }) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(times.len(), 6);
    assert_eq!((times[0], times[2]), (None, None), "A.RAF, C.NEF");
    assert_eq!(crate::testing::reads(&cloud), 0);
    assert_eq!(crate::testing::reads(&old), 0);
    assert_eq!(crate::testing::reads(&local), 2, "its capture time read");
    for raw in [&cloud, &old] {
        crate::testing::restore(raw);
    }
}

#[test]
fn a_cancel_returns_at_once_while_a_call_into_the_folder_is_stuck() {
    let dir = folder();
    crate::listing::stall::hold(dir.path());
    // Should the open wait for the listing after all, it ends once the folder is
    // released, and the test fails on the time rather than hanging.
    let (done, finished) = std::sync::mpsc::channel::<()>();
    let releaser = {
        let path = dir.path().to_owned();
        std::thread::spawn(move || {
            let _ = finished.recv_timeout(Duration::from_secs(5));
            crate::listing::stall::release(&path);
        })
    };
    let started = Instant::now();

    let (events, ended) = run(dir.path(), 4, &|| {
        started.elapsed() >= Duration::from_millis(100)
    });

    let took = started.elapsed();
    assert_eq!(ended, Ended::Cancelled);
    assert!(events.is_empty(), "{events:?}");
    assert!(took < Duration::from_secs(2), "returned after {took:?}");
    drop(done);
    releaser.join().unwrap();
}

/// What `get_samples` tells for the command numbered 7, into `parent`, a release nothing
/// serves.
fn got_samples(parent: &Path) -> Vec<LibraryEvent> {
    let events = Mutex::new(Vec::new());
    let downloader = Downloader::new("0.0.0");
    let tell = |event| events.lock().unwrap().push(event);
    let release = samples::Release {
        number: 1,
        size: 1,
        sha256: "0".repeat(64),
    };
    // Nothing listens there: a request would fail the get.
    let downloads = "http://127.0.0.1:9/never";
    get_samples(
        7,
        &downloader,
        downloads,
        &release,
        parent,
        false,
        &tell,
        &mut |_, _| {},
        &|| false,
    );
    events.into_inner().unwrap()
}

/// What `look_up_samples` tells for the command numbered 7 of the release `setting`
/// names, served by `server`.
fn looked_up_samples(server: crate::testing::Server, setting: Option<u32>) -> Vec<LibraryEvent> {
    let events = Mutex::new(Vec::new());
    let tell = |event| events.lock().unwrap().push(event);
    look_up_samples(7, &Downloader::new("0.0.0"), &server.url, setting, &tell);
    server.done();
    events.into_inner().unwrap()
}

#[test]
fn the_sample_photos_release_is_told_as_looked_up() {
    let sums = format!("{}  Apertrust-Sample-Photos-3.zip\n", "ab".repeat(32));
    let server = crate::testing::Server::start(vec![sums.into_bytes(), vec![0; 12]]);
    let release = samples::Release {
        number: 3,
        size: 12,
        sha256: "ab".repeat(32),
    };
    assert_eq!(
        looked_up_samples(server, Some(3)),
        [LibraryEvent::SamplesRelease { open: 7, release }]
    );
}

#[test]
fn the_sample_photos_release_not_found_is_told_failed_with_its_number() {
    for (setting, number) in [(Some(4), 4), (None, samples::number(None))] {
        let server = crate::testing::Server::answering("404 Not Found", vec![Vec::new()]);
        assert_eq!(
            looked_up_samples(server, setting),
            [LibraryEvent::SamplesFailed {
                open: 7,
                failure: SamplesFailure::Release { number }
            }],
            "{setting:?}"
        );
    }
}

#[test]
fn the_sample_photos_there_already_are_told_got_with_nothing_downloaded() {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join(samples::FOLDER);
    fs::create_dir(&folder).unwrap();
    assert_eq!(
        got_samples(parent.path()),
        [LibraryEvent::SamplesGot { open: 7, folder }]
    );
}

#[test]
fn the_sample_photos_that_cannot_be_written_are_told_failed_with_the_path() {
    let parent = tempfile::tempdir().unwrap();
    // A file where the Pictures folder would be: nothing can go in it, nothing downloaded.
    let file = parent.path().join("Pictures");
    fs::write(&file, b"no folder").unwrap();
    let events = got_samples(&file);
    let [LibraryEvent::SamplesFailed { open: 7, failure }] = &events[..] else {
        panic!("{events:?}");
    };
    assert!(
        matches!(failure, SamplesFailure::File { path, .. } if path.starts_with(&file)),
        "{failure:?}"
    );
}

#[test]
fn each_failure_of_the_sample_photos_is_told_as_a_client_words_it_and_a_cancel_not() {
    use apertrust_base::download::Error as Download;
    let url = || "https://example.org/photos.zip".to_owned();
    let gone = || std::io::Error::from(std::io::ErrorKind::StorageFull);
    let path = PathBuf::from("/Pictures/.Apertrust-Sample-Photos-1.zip");
    let file = || SamplesFailure::File {
        path: path.clone(),
        reason: gone().to_string(),
    };
    let download = samples::Error::Download;
    for (error, failure) in [
        (download(Download::Cancelled), None),
        (
            download(Download::Connection {
                url: url(),
                reason: "refused".to_owned(),
            }),
            Some(SamplesFailure::Connection),
        ),
        (
            download(Download::Status {
                url: url(),
                status: 404,
            }),
            Some(SamplesFailure::Status { status: 404 }),
        ),
        (
            download(Download::Size {
                url: url(),
                expected: 2,
                received: 1,
            }),
            Some(SamplesFailure::Damaged),
        ),
        (
            download(Download::Checksum {
                url: url(),
                expected: "a".to_owned(),
                received: "b".to_owned(),
            }),
            Some(SamplesFailure::Damaged),
        ),
        (samples::Error::Layout, Some(SamplesFailure::Damaged)),
        (
            samples::Error::Unsafe {
                name: "../outside.raf".to_owned(),
            },
            Some(SamplesFailure::Damaged),
        ),
        (
            samples::Error::Release {
                number: 2,
                reason: "no digest".to_owned(),
            },
            Some(SamplesFailure::Release { number: 2 }),
        ),
        (
            download(Download::TooLong {
                url: url(),
                limit: 1,
            }),
            Some(SamplesFailure::Release { number: 2 }),
        ),
        (
            download(Download::NoSize { url: url() }),
            Some(SamplesFailure::Release { number: 2 }),
        ),
        (
            download(Download::File {
                path: path.clone(),
                source: gone(),
            }),
            Some(file()),
        ),
        (
            samples::Error::File {
                path: path.clone(),
                source: gone(),
            },
            Some(file()),
        ),
    ] {
        assert_eq!(SamplesFailure::of(&error, 2), failure, "{error}");
    }
}
