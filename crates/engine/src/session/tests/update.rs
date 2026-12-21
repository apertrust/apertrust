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

//! An update's package through the session (decision 149): downloaded by a job of the
//! user's with its progress, cancellable, into the folder the app names, made where it is
//! missing, and answered in its command's number; a file of another SHA-256 refused and
//! deleted. Never the Internet: the package comes from a server on 127.0.0.1.

use apertrust_library::testing::{Server, sha256};

use super::*;

/// Downloads `body`, served on 127.0.0.1, pinned at `size` and `sha256`, into
/// `destination`: the command's number, its job's events up to its end and every event
/// read.
fn download(
    body: &[u8],
    size: u64,
    sha256: &str,
    destination: &Path,
) -> (u64, Vec<JobEvent>, Vec<Event>) {
    let server = Server::start(vec![body.to_vec()]);
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let asked = session.send(Command::DownloadUpdate {
        url: format!(
            "{}/nightly/apertrust-nightly-macos-aarch64.app.tar.gz",
            server.url
        ),
        size,
        sha256: sha256.to_owned(),
        destination: destination.to_owned(),
    });
    let mut events = Vec::new();
    let (_, own) = follow(&session, &wakes, &mut events, asked, ended);
    server.done();
    (asked, own, events)
}

/// The answers to the command numbered `asked` among `events`.
fn answers(events: &[Event], asked: u64) -> Vec<&Result<PathBuf, String>> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::UpdateDownload { open, result } if *open == asked => Some(result),
            _ => None,
        })
        .collect()
}

#[test]
fn an_update_s_package_is_downloaded_by_a_job_of_the_user_s_into_the_folder_named() {
    let path = scratch("update-download");
    let destination = path.with_file_name(".Apertrust.app.update/update.tar.gz");
    let body = b"the package's bytes";
    let (asked, own, events) = download(body, body.len() as u64, &sha256(body), &destination);
    assert_eq!(answers(&events, asked), [&Ok(destination.clone())]);
    assert_eq!(std::fs::read(&destination).unwrap(), body);
    let added = own.iter().find_map(|event| match event {
        JobEvent::Added {
            kind,
            queue,
            cancellable,
            title,
            ..
        } => Some((kind.to_string(), *queue, *cancellable, title.id.clone())),
        _ => None,
    });
    let expected = (
        "update".to_owned(),
        Some(Queue::UserForeground),
        true,
        "job-update".to_owned(),
    );
    assert_eq!(added, Some(expected));
    assert!(
        own.iter()
            .any(|event| matches!(event, JobEvent::Progress { .. }))
    );
    remove(&path);
}

#[test]
fn a_package_of_another_sha256_is_refused_deleted_and_its_job_fails_damaged() {
    let path = scratch("update-damaged");
    let destination = path.with_file_name("update.tar.gz");
    let body = b"not the package the list names";
    let (asked, own, events) = download(body, body.len() as u64, &"ab".repeat(32), &destination);
    let [Err(reason)] = answers(&events, asked)[..] else {
        panic!("{events:?}");
    };
    assert!(reason.contains("SHA-256"), "{reason}");
    assert!(!destination.exists(), "nothing at the destination");
    let leftovers = std::fs::read_dir(destination.parent().unwrap())
        .unwrap()
        .count();
    assert_eq!(leftovers, 0, "the partial file deleted");
    let failure = own.iter().find_map(|event| match event {
        JobEvent::Ended { failure, .. } => failure.clone(),
        _ => None,
    });
    assert_eq!(
        failure.map(|failure| failure.cause),
        Some("damaged".to_owned())
    );
    remove(&path);
}
