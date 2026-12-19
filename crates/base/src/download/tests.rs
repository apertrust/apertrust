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

//! The downloader against a server the test runs on 127.0.0.1, one scripted answer a
//! connection, never the Internet.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use super::*;

/// One connection's answer.
enum Answer {
    /// The file, from the range asked where `ranges`, else whole with 200.
    File { ranges: bool },
    /// These bytes, whole, with 200.
    Body(Vec<u8>),
    /// Only a status, with no body.
    Status(u16),
    /// 200 with this `Content-Length`, or none, and no body, as a `HEAD` is answered.
    Length(Option<&'static str>),
}

/// A server answering each connection with the next of its script, then stopping.
struct Server {
    url: String,
    /// Each request's lines, the request line first, headers in lower case.
    thread: JoinHandle<Vec<Vec<String>>>,
}

impl Server {
    fn start(content: &[u8], script: Vec<Answer>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port on 127.0.0.1");
        let url = format!("http://{}/file.bin", listener.local_addr().unwrap());
        let content = content.to_vec();
        let thread = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for answer in script {
                let (mut stream, _) = listener.accept().expect("a connection");
                let mut lines = Vec::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    let line = line.trim_end().to_owned();
                    if line.is_empty() {
                        break;
                    }
                    lines.push(if lines.is_empty() {
                        line
                    } else {
                        line.to_ascii_lowercase()
                    });
                }
                let range = lines
                    .iter()
                    .find_map(|line| line.strip_prefix("range: bytes="))
                    .and_then(|range| range.strip_suffix('-'))
                    .map(|start| start.parse::<usize>().unwrap());
                let (head, length, body) = match answer {
                    Answer::File { ranges: true } if range.is_some() => {
                        let start = range.unwrap();
                        let head = format!(
                            "206 Partial Content\r\nContent-Range: bytes {start}-{}/{}",
                            content.len() - 1,
                            content.len()
                        );
                        let body = content[start..].to_vec();
                        (head, Some(body.len().to_string()), body)
                    }
                    Answer::File { .. } => {
                        let length = Some(content.len().to_string());
                        ("200 OK".to_owned(), length, content.clone())
                    }
                    Answer::Body(body) => ("200 OK".to_owned(), Some(body.len().to_string()), body),
                    Answer::Status(status) => {
                        (format!("{status} Status"), Some("0".to_owned()), Vec::new())
                    }
                    Answer::Length(length) => {
                        ("200 OK".to_owned(), length.map(str::to_owned), Vec::new())
                    }
                };
                let length = length
                    .map(|length| format!("Content-Length: {length}\r\n"))
                    .unwrap_or_default();
                // The client may stop reading, as a cancel does: a failed write is fine.
                let _ = write!(
                    stream,
                    "HTTP/1.1 {head}\r\n{length}Connection: close\r\n\r\n"
                )
                .and_then(|()| stream.write_all(&body));
                requests.push(lines);
            }
            requests
        });
        Self { url, thread }
    }

    /// Every request the script answered.
    fn requests(self) -> Vec<Vec<String>> {
        self.thread.join().expect("the server's thread")
    }
}

/// Request lines' `Range` headers, `None` for a request without one.
fn ranges(requests: &[Vec<String>]) -> Vec<Option<String>> {
    requests
        .iter()
        .map(|lines| {
            lines
                .iter()
                .find_map(|line| line.strip_prefix("range: "))
                .map(str::to_owned)
        })
        .collect()
}

/// A file of `len` bytes that are not all alike.
fn bytes(len: usize) -> Vec<u8> {
    (0..len).map(|index| (index * 7 % 251) as u8).collect()
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn downloader() -> Downloader {
    Downloader::new("1.2.3")
}

/// Fetches `url` pinned to `content` into `folder`, with no progress and no cancel.
fn fetch(url: &str, content: &[u8], sha256: &str, destination: &Path) -> Result<(), Error> {
    let file = Pinned {
        url,
        size: content.len() as u64,
        sha256,
    };
    downloader().fetch(&file, destination, &mut |_, _| {}, &|| false)
}

#[test]
fn downloads_a_whole_file() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let content = bytes(200_000);
    let server = Server::start(&content, vec![Answer::File { ranges: true }]);
    let mut seen = Vec::new();
    let file = Pinned {
        url: &server.url,
        size: content.len() as u64,
        sha256: &sha256(&content),
    };
    downloader()
        .fetch(
            &file,
            &destination,
            &mut |done, total| seen.push((done, total)),
            &|| false,
        )
        .unwrap();
    assert_eq!(fs::read(&destination).unwrap(), content);
    assert_eq!(seen.first(), Some(&(0, 200_000)));
    assert_eq!(seen.last(), Some(&(200_000, 200_000)));
    let requests = server.requests();
    assert_eq!(ranges(&requests), [None]);
    assert!(
        requests[0].contains(&"user-agent: apertrust/1.2.3".to_owned()),
        "{requests:?}"
    );
    assert_eq!(
        fs::read_dir(folder.path()).unwrap().count(),
        1,
        "no partial file left"
    );
}

#[test]
fn resumes_a_partial_file() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let content = bytes(100_000);
    let sha256 = sha256(&content);
    let file = Pinned {
        url: "unused",
        size: content.len() as u64,
        sha256: &sha256,
    };
    let partial = partial(&file, &destination).unwrap();
    assert_eq!(
        partial.file_name().unwrap(),
        format!("file.bin.{}.part", &sha256[..12]).as_str()
    );
    fs::write(&partial, &content[..30_000]).unwrap();
    let server = Server::start(&content, vec![Answer::File { ranges: true }]);
    fetch(&server.url, &content, &sha256, &destination).unwrap();
    assert_eq!(fs::read(&destination).unwrap(), content);
    assert!(!partial.exists());
    assert_eq!(
        ranges(&server.requests()),
        [Some("bytes=30000-".to_owned())]
    );
}

/// A partial file the destination had under another SHA-256, a file published again since,
/// is removed as the new one is fetched; another file's, and files of other names, stay.
#[test]
fn removes_a_partial_file_of_an_earlier_publication() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let stale = folder.path().join("file.bin.0123456789ab.part");
    let others = [
        "other.bin.0123456789ab.part",
        "file.bin.notadigit000.part",
        "file.bin.0123456789ab.bak",
    ];
    fs::write(&stale, b"older").unwrap();
    for other in others {
        fs::write(folder.path().join(other), b"kept").unwrap();
    }
    let content = bytes(50_000);
    let server = Server::start(&content, vec![Answer::File { ranges: true }]);
    fetch(&server.url, &content, &sha256(&content), &destination).unwrap();
    assert_eq!(fs::read(&destination).unwrap(), content);
    assert!(!stale.exists());
    for other in others {
        assert!(folder.path().join(other).exists(), "{other}");
    }
}

#[test]
fn starts_again_where_the_server_ignores_the_range() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let content = bytes(100_000);
    let sha256 = sha256(&content);
    let file = Pinned {
        url: "unused",
        size: content.len() as u64,
        sha256: &sha256,
    };
    // Bytes that are not the file's: kept, they would fail the check.
    fs::write(partial(&file, &destination).unwrap(), vec![0xff; 30_000]).unwrap();
    let server = Server::start(&content, vec![Answer::File { ranges: false }]);
    fetch(&server.url, &content, &sha256, &destination).unwrap();
    assert_eq!(fs::read(&destination).unwrap(), content);
    assert_eq!(
        ranges(&server.requests()),
        [Some("bytes=30000-".to_owned())]
    );
}

#[test]
fn refuses_a_file_of_another_size() {
    let content = bytes(10_000);
    let sha256 = sha256(&content);
    for (served, received) in [(bytes(10_001), 10_001), (content[..9_000].to_vec(), 9_000)] {
        let folder = tempfile::tempdir().unwrap();
        let destination = folder.path().join("file.bin");
        let server = Server::start(&content, vec![Answer::Body(served)]);
        let error = fetch(&server.url, &content, &sha256, &destination).unwrap_err();
        assert!(
            matches!(error, Error::Size { expected: 10_000, received: got, .. } if got == received),
            "{error:?}"
        );
        server.requests();
        assert_eq!(
            fs::read_dir(folder.path()).unwrap().count(),
            0,
            "nothing left"
        );
    }
}

#[test]
fn refuses_a_file_of_another_checksum() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let content = bytes(10_000);
    let mut other = content.clone();
    other[5_000] ^= 1;
    let server = Server::start(&content, vec![Answer::Body(other.clone())]);
    let error = fetch(&server.url, &content, &sha256(&content), &destination).unwrap_err();
    match error {
        Error::Checksum {
            expected, received, ..
        } => {
            assert_eq!(expected, sha256(&content));
            assert_eq!(received, sha256(&other));
        }
        error => panic!("{error:?}"),
    }
    server.requests();
    assert_eq!(
        fs::read_dir(folder.path()).unwrap().count(),
        0,
        "nothing left"
    );
}

#[test]
fn tries_again_after_503() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let content = bytes(10_000);
    let server = Server::start(
        &content,
        vec![Answer::Status(503), Answer::File { ranges: true }],
    );
    fetch(&server.url, &content, &sha256(&content), &destination).unwrap();
    assert_eq!(fs::read(&destination).unwrap(), content);
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn never_tries_again_after_404() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let content = bytes(10_000);
    let server = Server::start(&content, vec![Answer::Status(404)]);
    let error = fetch(&server.url, &content, &sha256(&content), &destination).unwrap_err();
    assert!(
        matches!(error, Error::Status { status: 404, .. }),
        "{error:?}"
    );
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn a_cancel_stops_and_keeps_the_partial_file() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("file.bin");
    let content = bytes(4 << 20);
    let sha256 = sha256(&content);
    let file = Pinned {
        url: "unused",
        size: content.len() as u64,
        sha256: &sha256,
    };
    let partial = partial(&file, &destination).unwrap();
    let server = Server::start(&content, vec![Answer::File { ranges: true }]);
    let cancelled = AtomicBool::new(false);
    let file = Pinned {
        url: &server.url,
        ..file
    };
    let error = downloader()
        .fetch(
            &file,
            &destination,
            &mut |done, _| {
                if done > 0 {
                    cancelled.store(true, Ordering::Relaxed);
                }
            },
            &|| cancelled.load(Ordering::Relaxed),
        )
        .unwrap_err();
    assert!(matches!(error, Error::Cancelled), "{error:?}");
    assert!(!destination.exists());
    let kept = fs::metadata(&partial).unwrap().len();
    assert!(kept > 0 && kept < content.len() as u64, "{kept}");
    server.requests();
}

#[test]
fn reads_a_short_answer_up_to_its_limit() {
    let answer = b"{\"size\": 1}".to_vec();
    let server = Server::start(
        &[],
        vec![Answer::Body(answer.clone()), Answer::Body(answer.clone())],
    );
    assert_eq!(downloader().read(&server.url, 11).unwrap(), answer);
    let error = downloader().read(&server.url, 10).unwrap_err();
    assert!(
        matches!(error, Error::TooLong { limit: 10, .. }),
        "{error:?}"
    );
    let requests = server.requests();
    assert!(
        requests[0].contains(&"user-agent: apertrust/1.2.3".to_owned()),
        "{requests:?}"
    );
}

#[test]
fn refuses_a_pin_that_is_not_a_sha256() {
    let file = Pinned {
        url: "unused",
        size: 1,
        sha256: "../../../../etc/passwd",
    };
    let error = partial(&file, Path::new("file.bin")).unwrap_err();
    assert!(matches!(error, Error::Pin { .. }), "{error:?}");
}

#[test]
fn asks_a_file_s_size_with_a_head() {
    let server = Server::start(
        &[],
        vec![
            Answer::Status(503),
            Answer::Length(Some("343059088")),
            Answer::Length(None),
            Answer::Status(404),
        ],
    );
    assert_eq!(downloader().size(&server.url).unwrap(), 343_059_088);
    let error = downloader().size(&server.url).unwrap_err();
    assert!(matches!(error, Error::NoSize { .. }), "{error:?}");
    let error = downloader().size(&server.url).unwrap_err();
    assert!(
        matches!(error, Error::Status { status: 404, .. }),
        "{error:?}"
    );
    let requests = server.requests();
    assert!(
        requests
            .iter()
            .all(|lines| lines[0].starts_with("HEAD /file.bin ")),
        "{requests:?}"
    );
}
