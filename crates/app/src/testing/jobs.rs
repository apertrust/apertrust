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

//! Job numbers and the jobs' events, for the tests of every module that shows a job.

use std::path::PathBuf;
use std::time::SystemTime;

use apertrust_base::jobs::{Control, Job as ControlJob};
use apertrust_engine::jobs::{
    Destination, Failure, JobEvent, JobId, Message, Progress, Queue, State,
};
use apertrust_engine::session::Event;

/// `count` job numbers, real ones from a control, which gives the only way to make them.
pub(crate) fn ids(count: usize) -> Vec<JobId> {
    let control = Control::start(|_| {});
    (0..count)
        .map(|_| {
            let job = ControlJob::new("test", "a job to number", |_| Ok(()));
            control.add(Queue::SystemBackground, job)
        })
        .collect()
}

/// A job added to `queue`, by the command numbered `command` where it names one: an export
/// with nothing but its title.
pub(crate) fn added(job: JobId, queue: Queue, command: Option<u64>) -> Event {
    Event::Job {
        event: JobEvent::Added {
            job,
            kind: "export",
            queue: Some(queue),
            title: Message::new("job-export-photo"),
            cancellable: true,
            destination: None,
            detail: None,
            progress: Progress::default(),
            retries: None,
            quiet: false,
        },
        command,
    }
}

pub(crate) fn job(event: JobEvent) -> Event {
    Event::Job {
        event,
        command: None,
    }
}

pub(crate) fn ended(job_id: JobId, state: State, failure: Option<Failure>) -> Event {
    job(JobEvent::Ended {
        job: job_id,
        state,
        outcome: None,
        failure,
        at: SystemTime::UNIX_EPOCH,
        offers: Vec::new(),
    })
}

/// A job added to `queue` that `cancellable` says can or cannot be stopped.
pub(crate) fn added_stoppable(
    job: JobId,
    queue: Queue,
    command: Option<u64>,
    cancellable: bool,
) -> Event {
    Event::Job {
        event: JobEvent::Added {
            job,
            kind: "delete",
            queue: Some(queue),
            title: Message::new("job-delete"),
            cancellable,
            destination: None,
            detail: None,
            progress: Progress::default(),
            retries: None,
            quiet: false,
        },
        command,
    }
}

/// Where an import of the card copies its photos.
const WEDDING: &str = "/Users/anna/Pictures/Apertrust/20261115_Wedding";

/// An import of `total` photos as the session adds it, by this app's command `command`,
/// or a retry of `retries`.
pub(crate) fn import_added(
    job: JobId,
    total: usize,
    command: u64,
    retries: Option<JobId>,
) -> Event {
    Event::Job {
        event: JobEvent::Added {
            job,
            kind: "import",
            queue: Some(Queue::UserForeground),
            title: Message::new("job-import").with("count", total),
            cancellable: true,
            destination: Some(Destination::Folder(PathBuf::from(WEDDING))),
            detail: None,
            progress: Progress {
                done: 0,
                total: Some(total as u64),
            },
            retries,
            quiet: false,
        },
        command: Some(command),
    }
}
