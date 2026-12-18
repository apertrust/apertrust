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

//! The sample photos through the session (decision 129): their release looked up by a job
//! off the session's thread, then got by a job of the user's with its progress,
//! cancellable, each answer in its command's number. Never the Internet: the release is
//! looked up from a server on 127.0.0.1, the folder there already answers at once, a
//! Pictures folder that is a file fails before any download, and Get Again over a sample
//! photo the app has closed leaves the set's edit on disk.

use apertrust_library::ops::SamplesFailure;
use apertrust_library::samples::{self, Release};
use apertrust_library::testing::{Server, sha256, zip_of};

use super::*;

/// Looks up the release `release` names from `server`: the command's number and every
/// event read up to its answer. Its job has no progress, so it shows nowhere: no job event
/// names the command.
fn look_up(server: &Server, release: Option<u32>) -> (u64, Vec<Event>) {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let downloads = TestCommand::SamplesDownloads(server.url.clone());
    session.send(Command::Test(downloads));
    let asked = session.send(Command::Library(LibraryCommand::LookUpSamples { release }));
    let answered = |event: &Event| matches!(event, Event::Library(event) if event.open() == asked);
    let events = until(&session, &wakes, answered);
    assert!(of_job(&events, asked).is_none(), "shown: {events:?}");
    (asked, events)
}

#[test]
fn the_sample_photos_release_is_looked_up_off_the_session_s_thread_and_told_in_its_number() {
    let sums = format!("{}  Apertrust-Sample-Photos-2.zip\n", "ab".repeat(32));
    let server = Server::start(vec![sums.into_bytes(), vec![0; 1234]]);
    let (asked, events) = look_up(&server, Some(2));
    server.done();
    let release = Release {
        number: 2,
        size: 1234,
        sha256: "ab".repeat(32),
    };
    let told = LibraryEvent::SamplesRelease {
        open: asked,
        release,
    };
    assert_eq!(library_of(&events, asked), [&told]);
}

#[test]
fn the_sample_photos_release_not_found_is_told_failed_with_its_number() {
    let server = Server::answering("404 Not Found", vec![Vec::new()]);
    let (asked, events) = look_up(&server, Some(5));
    server.done();
    let failed = LibraryEvent::SamplesFailed {
        open: asked,
        failure: SamplesFailure::Release { number: 5 },
    };
    assert_eq!(library_of(&events, asked), [&failed]);
}

/// Gets release 1 of the sample photos into `parent`, sized `size` with no SHA-256 its
/// zip could have, from `downloads`: the command's number, its job's events up to its end
/// and every event read.
fn get_from(downloads: &str, size: u64, parent: &Path) -> (u64, Vec<JobEvent>, Vec<Event>) {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let downloads = TestCommand::SamplesDownloads(downloads.to_owned());
    session.send(Command::Test(downloads));
    let release = Release {
        number: 1,
        size,
        sha256: "0".repeat(64),
    };
    let asked = session.send(Command::Library(LibraryCommand::GetSamples {
        release,
        parent: parent.to_owned(),
        replace: false,
    }));
    let mut events = Vec::new();
    let (_, own) = follow(&session, &wakes, &mut events, asked, ended);
    (asked, own, events)
}

/// Gets the sample photos into `parent` from where nothing listens, so a request would fail
/// the get.
fn get(parent: &Path) -> (u64, Vec<JobEvent>, Vec<Event>) {
    get_from("http://127.0.0.1:9/never", 1, parent)
}

#[test]
fn the_sample_photos_zip_is_got_from_the_session_s_own_downloads_by_its_number() {
    let path = scratch("samples-own-downloads");
    let parent = path.parent().unwrap().to_owned();
    let server = Server::start(vec![b"not a zip".to_vec()]);
    let (asked, _, events) = get_from(&server.url, 9, &parent);
    let requests = server.done();
    assert_eq!(
        requests,
        ["GET /file/photos-1/Apertrust-Sample-Photos-1.zip HTTP/1.1"]
    );
    // Not the SHA-256 the release names: refused.
    let failed = LibraryEvent::SamplesFailed {
        open: asked,
        failure: SamplesFailure::Damaged,
    };
    assert_eq!(library_of(&events, asked), [&failed]);
    remove(&path);
}

/// The job as its `Added` and `Ended` say: its kind, queue, whether it can be cancelled
/// and its destination; its state and failure.
fn job(own: &[JobEvent]) -> (Added, State, Option<jobs::Failure>) {
    let added = own.iter().find_map(|event| match event {
        JobEvent::Added {
            kind,
            queue,
            cancellable,
            destination,
            ..
        } => Some((kind.to_string(), *queue, *cancellable, destination.clone())),
        _ => None,
    });
    let ended = own.iter().find_map(|event| match event {
        JobEvent::Ended { state, failure, .. } => Some((*state, failure.clone())),
        _ => None,
    });
    let (state, failure) = ended.expect("its end");
    (added.expect("its start"), state, failure)
}

type Added = (String, Option<Queue>, bool, Option<jobs::Destination>);

#[test]
fn the_sample_photos_there_already_are_got_by_a_job_of_the_user_s() {
    let path = scratch("samples-there");
    let parent = path.parent().unwrap().to_owned();
    let folder = samples::destination(&parent);
    std::fs::create_dir(&folder).unwrap();
    let (asked, own, events) = get(&parent);
    let got = LibraryEvent::SamplesGot {
        open: asked,
        folder: folder.clone(),
    };
    assert_eq!(library_of(&events, asked), [&got]);
    let added = (
        "samples".to_owned(),
        Some(Queue::UserForeground),
        true,
        Some(jobs::Destination::Folder(folder)),
    );
    assert_eq!(job(&own), (added, State::Finished, None));
    remove(&path);
}

#[test]
fn the_sample_photos_that_cannot_be_written_fail_their_job_and_say_why() {
    let path = scratch("samples-unwritable");
    // A file where the Pictures folder would be: nothing goes in it, nothing downloads.
    let parent = path.parent().unwrap().join("Pictures");
    std::fs::write(&parent, b"no folder").unwrap();
    let (asked, own, events) = get(&parent);
    let [LibraryEvent::SamplesFailed { failure, .. }] = library_of(&events, asked)[..] else {
        panic!("{events:?}");
    };
    let SamplesFailure::File { path: file, .. } = failure else {
        panic!("{failure:?}");
    };
    let (_, state, ended) = job(&own);
    assert_eq!(state, State::Finished);
    let ended = ended.expect("why");
    assert_eq!(
        (ended.cause.as_str(), ended.file.as_ref()),
        ("write", Some(file))
    );
    remove(&path);
}

/// Get Again over a sample photo open with a change under way, as the app sends it:
/// `Close`, which writes the edit before it returns, then `GetSamples` replacing the
/// folder. Once the job ends, the photo's sidecar is the set's, and the photo opened again
/// reads it: the session never writes its own edit over it.
#[test]
fn get_again_after_closing_a_sample_photo_leaves_the_set_s_edit_on_disk() {
    let path = scratch("samples-again-closed");
    let parent = path.parent().unwrap().to_owned();
    let folder = samples::destination(&parent);
    std::fs::create_dir(&folder).unwrap();
    let photo = folder.join("one.ARW");
    std::fs::write(&photo, [0u8; 4]).unwrap();
    let sidecar = sidecar::path_for(&photo);
    // The set's photo and its edit, Sample's brightness at 0.5.
    let theirs = brightened(BUILD);
    let entry = |path: &Path| {
        let name = path.file_name().unwrap().to_string_lossy();
        format!("{}/{name}", samples::FOLDER)
    };
    let (raw, edit) = (entry(&photo), entry(&sidecar));
    let zip = zip_of(&[(&raw, b"raw"), (&edit, theirs.as_bytes())]);
    let server = Server::start(vec![zip.clone()]);
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Test(TestCommand::SamplesDownloads(
        server.url.clone(),
    )));
    open_live(&session, &wakes, &photo);
    // A drag under way, which `Close` saves.
    session.send(set("grain", ControlValue::Number(30.0), false));
    session.send(Command::Close);
    let release = Release {
        number: 1,
        size: zip.len() as u64,
        sha256: sha256(&zip),
    };
    let asked = session.send(Command::Library(LibraryCommand::GetSamples {
        release,
        parent,
        replace: true,
    }));
    let (_, own) = follow(&session, &wakes, &mut Vec::new(), asked, ended);
    server.done();
    assert_eq!(job(&own).1, State::Finished);
    assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), theirs);
    // Opened again, as the app opens it once the folder lists it: the set's edit.
    let events = open_live(&session, &wakes, &photo);
    let values = values(&events);
    let shown = |name| control(values, "sample", name).value.clone();
    assert_eq!(shown("brightness"), ControlValue::Number(0.5));
    assert_ne!(shown("grain"), ControlValue::Number(30.0));
    remove(&path);
}
