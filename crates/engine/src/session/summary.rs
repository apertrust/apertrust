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

//! The Metadata tool's summary of several photos (decision 110): [`super::Command::Summarise`]
//! answered by [`super::Event::Summary`]. The session takes what it knows of the photos,
//! their listing and the facts read before; a job with no progress, off the engine thread,
//! reads the facts it lacks, each photo's once (`Shot::read`) on a thread of its own, which
//! hands them to the engine thread to keep for the next summary, and answers as it goes,
//! at most every [`AGAIN`], the rows of photos not read yet `Waiting`, then once all are
//! read. A later `Summarise` cancels it at once, a read blocked on a share that does not
//! answer left to the thread; the facts it read by then are kept, and the thread's last
//! once its read returns. A folder's open reads none of them: its capture times come from
//! the EXIF alone.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use apertrust_library::fields::Fields;
use apertrust_library::ops::Shot;
use apertrust_library::summary::{self, Facts, Summed};

use super::jobs::{Job, Queue};
use super::{Engine, Event, Inbox, Outbox};
use crate::sidecar;

/// The least time between two answers to the same command while its facts are read.
pub(super) const AGAIN: Duration = Duration::from_millis(250);

/// A photo as the session knows it, owned so a job builds the summary off the engine
/// thread.
#[derive(Debug, Clone)]
pub(super) struct Known {
    pub path: PathBuf,
    pub name: String,
    pub folder: PathBuf,
    pub size: u64,
    pub edited: bool,
    /// `None` while its facts are not read yet; `Some(None)` where there are none.
    pub facts: Option<Option<Arc<Shot>>>,
    /// Its fields, its first copy's name and its count of copies.
    pub fields: Arc<Fields>,
}

impl Known {
    /// A photo the collection lacks: none of its facts, and none to read.
    pub fn outside(path: &Path) -> Known {
        Known {
            path: path.to_owned(),
            name: (path.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into()),
            folder: path.parent().map(Path::to_owned).unwrap_or_default(),
            size: 0,
            edited: false,
            facts: Some(None),
            fields: Arc::default(),
        }
    }

    fn summed(&self) -> Summed<'_> {
        let shot = self.facts.as_ref().and_then(Option::as_ref);
        Summed {
            name: &self.name,
            folder: &self.folder,
            // A photo opened alone has its size from its facts.
            size: match (self.size, shot) {
                (0, Some(shot)) => shot.file_size,
                (size, _) => size,
            },
            edited: self.edited,
            facts: match (&self.facts, shot) {
                (None, _) => Facts::Waiting,
                (_, Some(shot)) => Facts::Read(shot),
                (Some(_), None) => Facts::Missing,
            },
            fields: &self.fields,
        }
    }
}

/// What a summary's job answers with and to: the command's number, the collection's open,
/// which the facts read are kept for, and where the answers and the facts go.
pub(super) struct Run {
    pub through: u64,
    pub open: u64,
    pub outbox: Outbox,
    pub inbox: Sender<Inbox>,
    /// Holds the job before it reads the second photo's facts, for a test.
    #[cfg(test)]
    pub hold: Option<crate::testing::Hold>,
}

impl Run {
    fn answer(&self, known: &[Known]) {
        let photos: Vec<Summed<'_>> = known.iter().map(Known::summed).collect();
        self.outbox.send(Event::Summary {
            through: self.through,
            summary: Arc::new(summary::build(&photos)),
        });
    }
}

/// The job answering `run` over `known`: an answer at once, the facts not read yet then
/// read in turn, an answer again at most every [`AGAIN`] while they are, and once they all
/// are. The reads run on a thread of their own that nothing joins, as the photos opened
/// alone are read (`Engine::photos_alone`): a photo on a share that does not answer holds
/// neither the job's worker nor the session's end, and a cancel returns at once, with no
/// answer. Each photo's facts go to the engine thread as they are read, the cancelled
/// job's thread too once its read returns, so the next summary does not read them again.
pub(super) fn job(run: Run, mut known: Vec<Known>) -> Job {
    let description = format!("summary of {} photos", known.len());
    Job::new("summary", description, move |context| {
        let unread: Vec<(usize, PathBuf)> = (known.iter().enumerate())
            .filter(|(_, photo)| photo.facts.is_none())
            .map(|(at, photo)| (at, photo.path.clone()))
            .collect();
        if context.cancelled() {
            return Ok(());
        }
        run.answer(&known);
        if unread.is_empty() {
            return Ok(());
        }
        let count = unread.len();
        let (read, reading) = mpsc::channel();
        let reader = Reader {
            open: run.open,
            inbox: run.inbox.clone(),
            read,
            #[cfg(test)]
            hold: run.hold.clone(),
        };
        let spawned = std::thread::Builder::new()
            .name("summary".to_owned())
            .spawn(move || reader.read(unread));
        if let Err(error) = spawned {
            // The rows stay waiting.
            tracing::warn!(target: "control", "cannot read the photos' facts: {error}");
            return Ok(());
        }
        let mut answered = Instant::now();
        for taken in 1..=count {
            // Cancelled, or the reader gone: what it read is kept already.
            let Ok((at, shot)) = context.wait(&reading) else {
                return Ok(());
            };
            known[at].facts = Some(shot);
            if taken < count && answered.elapsed() >= AGAIN {
                run.answer(&known);
                answered = Instant::now();
            }
        }
        if !context.cancelled() {
            run.answer(&known);
        }
        Ok(())
    })
}

/// What the thread reading a summary's facts hands back: each photo's, by its place in
/// the job's list.
type Read = (usize, Option<Arc<Shot>>);

/// The thread of a summary's reads.
struct Reader {
    open: u64,
    inbox: Sender<Inbox>,
    read: Sender<Read>,
    /// Holds the thread before it reads the second photo's facts, for a test.
    #[cfg(test)]
    hold: Option<crate::testing::Hold>,
}

impl Reader {
    /// Reads each of `photos` in turn, each handed to the engine thread to keep for the
    /// next summary and to the job; ends where the job has gone, once its read returns.
    fn read(self, photos: Vec<(usize, PathBuf)>) {
        for (count, (at, path)) in photos.into_iter().enumerate() {
            // Only a test holds the thread.
            let _ = count;
            #[cfg(test)]
            if count == 1
                && let Some(hold) = &self.hold
            {
                hold.wait();
            }
            let shot = Shot::read(&path).map(Arc::new);
            let facts = vec![(path, shot.clone())];
            let kept = self.inbox.send(Inbox::Facts {
                open: self.open,
                facts,
            });
            if kept.is_err() || self.read.send((at, shot)).is_err() {
                return;
            }
        }
    }
}

impl Engine {
    /// [`Command::Summarise`], the command numbered `through`: what the collection knows of
    /// `photos` summarised by a job, which reads the facts it lacks ([`summary::job`]), the
    /// summary before it cancelled.
    ///
    /// [`Command::Summarise`]: super::Command::Summarise
    /// [`summary::job`]: super::summary::job
    pub(super) fn summarise(&mut self, through: u64, photos: Vec<PathBuf>) {
        if let Some(older) = self.summarising.take() {
            self.jobs.control.cancel(older);
        }
        // The open photo's edit as the batch has left it so far, as Unedited reads it.
        self.settle_edited();
        let (open, mut known) = self.selection.known(&photos);
        // The open photo's fields as the session holds them, a change not yet written among
        // them.
        if let Some(live) = &self.open {
            let fields = Arc::new(apertrust_library::fields::Fields::of(
                &live.sidecar.file.copies,
            ));
            for photo in known.iter_mut() {
                if sidecar::path_for(&photo.path) == live.sidecar.path {
                    photo.fields = Arc::clone(&fields);
                }
            }
        }
        let run = Run {
            through,
            open,
            outbox: self.jobs.outbox.clone(),
            inbox: self.jobs.inbox.clone(),
            #[cfg(test)]
            hold: self.seams.summary.take(),
        };
        let job = (self.jobs).add(through, Queue::UserForeground, |_| job(run, known));
        self.summarising = Some(job);
    }
}
