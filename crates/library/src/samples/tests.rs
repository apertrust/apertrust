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
//! never the Internet, with zips made here.

use std::io::{BufRead, Cursor, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

use super::*;

/// A server answering each connection with the next body, 200, then stopping.
struct Server {
    url: String,
    thread: JoinHandle<()>,
}

impl Server {
    fn start(bodies: Vec<Vec<u8>>) -> Self {
        Self::answering("200 OK", bodies)
    }

    /// A server answering each connection with `status` and the next body.
    fn answering(status: &'static str, bodies: Vec<Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port on 127.0.0.1");
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            for body in bodies {
                let (mut stream, _) = listener.accept().expect("a connection");
                let mut reader = io::BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .and_then(|()| stream.write_all(&body));
            }
        });
        Self { url, thread }
    }

    /// Waits until every body was asked for.
    fn done(self) {
        self.thread.join().expect("the server's thread");
    }
}

/// A zip of these entries, a name ending `/` a folder, deflated.
fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        if let Some(folder) = name.strip_suffix('/') {
            zip.add_directory(folder, options).unwrap();
        } else {
            zip.start_file(*name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

/// A release of `zip`, served at `url`.
fn release_of(zip: &[u8], url: &str) -> Release {
    Release {
        number: 7,
        url: url.to_owned(),
        size: zip.len() as u64,
        sha256: Sha256::digest(zip)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    }
}

fn downloader() -> Downloader {
    Downloader::new("1.2.3")
}

/// Gets `release` into `parent`, with no progress and no cancel.
fn get_into(release: &Release, parent: &Path) -> Result<PathBuf, Error> {
    get(&downloader(), release, parent, &mut |_, _| {}, &|| false)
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
    let release = release_of(&zip, &server.url);
    let mut seen = Vec::new();
    let folder = get(
        &downloader(),
        &release,
        parent.path(),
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
    let release = release_of(b"unused", "http://127.0.0.1:9/never");
    assert_eq!(get_into(&release, parent.path()).unwrap(), there);
    assert_eq!(names(&there), ["mine.raf"]);
    assert_eq!(names(parent.path()), ["Apertrust Sample Photos"]);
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
        let error = get_into(&release_of(&zip, &server.url), parent.path()).unwrap_err();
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
    let error = get_into(&release_of(&zip, &server.url), parent.path()).unwrap_err();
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
        ..release_of(&zip, &server.url)
    };
    let error = get_into(&release, parent.path()).unwrap_err();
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
    let release = release_of(&zip, &server.url);
    // Cancelled once the zip has arrived, as it starts unpacking.
    let arrived = parent.path().join(format!(".{}", zip_name(release.number)));
    let cancel = || arrived.exists();
    let error = get(
        &downloader(),
        &release,
        parent.path(),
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
fn reads_another_release_from_the_api() {
    let digest = "ab".repeat(32);
    let answer = format!(
        r#"{{"tag_name": "photos-2", "assets": [
            {{"name": "notes.txt", "size": 5, "digest": "sha256:{}"}},
            {{"name": "Apertrust-Sample-Photos-2.zip", "size": 1234, "digest": "sha256:{digest}"}}
        ]}}"#,
        "cd".repeat(32)
    );
    let server = Server::start(vec![answer.into_bytes()]);
    let release = Release::from_api(&downloader(), &server.url, 2).unwrap();
    server.done();
    assert_eq!(
        release,
        Release {
            number: 2,
            url: "https://github.com/apertrust/apertrust-sample-photos/releases/download/\
                  photos-2/Apertrust-Sample-Photos-2.zip"
                .to_owned(),
            size: 1234,
            sha256: digest,
        }
    );
}

#[test]
fn a_release_without_its_zip_or_digest_is_an_error() {
    for answer in [
        r#"{"assets": [{"name": "Apertrust-Sample-Photos-3.zip", "size": 1}]}"#,
        r#"{"assets": []}"#,
        r#"{"message": "Not Found"}"#,
    ] {
        let server = Server::start(vec![answer.as_bytes().to_vec()]);
        let error = Release::from_api(&downloader(), &server.url, 3).unwrap_err();
        server.done();
        assert!(
            matches!(error, Error::Release { number: 3, .. }),
            "{answer}: {error:?}"
        );
    }
}

#[test]
fn a_release_the_api_does_not_know_is_the_release_s_error() {
    let server = Server::answering(
        "404 Not Found",
        vec![br#"{"message": "Not Found"}"#.to_vec()],
    );
    let error = Release::from_api(&downloader(), &server.url, 9).unwrap_err();
    server.done();
    assert!(
        matches!(error, Error::Release { number: 9, .. }),
        "{error:?}"
    );
}

#[test]
fn the_setting_unset_or_the_builds_names_the_pinned_release() {
    let pinned = Release::pinned();
    assert_eq!(
        pinned.url,
        "https://github.com/apertrust/apertrust-sample-photos/releases/download/\
         photos-1/Apertrust-Sample-Photos-1.zip"
    );
    // No request: another release would be read from GitHub.
    for setting in [None, Some(0), Some(PINNED)] {
        assert_eq!(other_release(setting), None, "{setting:?}");
        assert_eq!(
            release(&downloader(), setting).unwrap(),
            pinned,
            "{setting:?}"
        );
    }
    assert_eq!(other_release(Some(PINNED + 1)), Some(PINNED + 1));
}
