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

//! The sample photos through the session (decision 129): a job of the user's with its
//! progress, cancellable, its answer in its command's number. Never the Internet: the
//! folder there already answers at once, and a Pictures folder that is a file fails
//! before any download.

use apertrust_library::ops::SamplesFailure;
use apertrust_library::samples;

use super::*;

/// Gets the sample photos into `parent`, the build's release: the command's number, its
/// job's events up to its end and every event read.
fn get(parent: &Path) -> (u64, Vec<JobEvent>, Vec<Event>) {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let asked = session.send(Command::Library(LibraryCommand::GetSamples {
        release: None,
        parent: parent.to_owned(),
    }));
    let mut events = Vec::new();
    let (_, own) = follow(&session, &wakes, &mut events, asked, ended);
    (asked, own, events)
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
