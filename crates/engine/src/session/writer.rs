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

//! The session's edit writer, [`Writer`]: the thread that writes each photo's edit into
//! its sidecar off the engine thread, and reads sidecars for the jobs in order with the
//! writes.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{Event, Outbox, SessionError, history, library};
use crate::export_job::Snapshot;
use crate::sidecar::{self, Stamp};

/// Writes edits off the engine thread: only the latest of each file it has been handed,
/// each through a temporary file renamed into place, then tells the client. It keeps, per
/// file, how many edits are still to write and whether the last write failed, so the
/// engine can wait for one file and write a failed one again. It also reads sidecars for an
/// export's snapshot (D12), in order with the writes: every edit handed over before the
/// read is written first, and none after it is seen ([`Reading`]).
///
/// Before it writes the live photo's sidecar, it compares the file's size and modified
/// time with those the session last read or it last wrote (`docs/history.md`, Behaviour):
/// where they differ, another program wrote it, so it writes nothing, keeps the newer file
/// as it reads it for the engine ([`Writer::take_newer`]) and wakes it. A photo that is not
/// live is written over its sidecar as read, by size, modified time and hash, as
/// `apertrust-cli edit` writes ([`Writer::write_over`], decision 109). Each file keeps its own
/// generation, so a write is dropped only for its own file's sake.
///
/// It keeps two lanes. The live photo's edits are one, the latest of each file; the queue,
/// the reads, classifications and writes over a file as read, which a batch on many photos
/// (decision 109) hands over one after another, is the other, run one order at a time in the
/// order handed over, a read of many sidecars one sidecar a turn, its rest going back to the
/// queue's end. The thread writes edits, taking what was handed over meanwhile, until none
/// is waiting, and only then runs the queue's next order, so an edit waits behind the order
/// running alone, and a photo's close waits for its own writes alone. Every queued order
/// still runs after every edit handed over before it; an edit handed over after it may go
/// first, which is safe:
///
/// - edits of a file stay in their order, and the queue's orders in theirs, but for a read's
///   rest, which reads each file before any write of it handed over after the read began;
/// - a batch's write of a photo that opens since lands before the open reads the file, the
///   open's read queued after it, and from the open on the engine thread routes the batch
///   to the photo as opening, then live, never to the writer; as a backstop, a write of it
///   still waiting as it becomes live is dropped, its open raising the file's generation;
/// - a batch's read that finds a newer edit than it would have is answered by the write
///   over the file as read, made only over the file as that read found it;
/// - a read of the live photo's sidecar finding a newer edit changes nothing it keeps: an
///   export takes the live photo's edit from memory, and a rendered thumbnail renders
///   nothing for a file that no longer holds its edit.
pub(super) struct Writer {
    jobs: Option<mpsc::Sender<Order>>,
    state: Arc<(Mutex<Writes>, Condvar)>,
    /// The live photo's sidecar as last read or written, apart from `state`, which a write
    /// takes only once it is done.
    files: Arc<Mutex<Files>>,
    thread: Option<JoinHandle<()>>,
}

/// The sidecars' reading through the edit writer, after the writes handed over before, for
/// a job's worker ([`Writer::reads`]).
#[derive(Clone)]
pub(crate) struct Reads(Option<mpsc::Sender<Order>>);

impl Reads {
    /// Reads the sidecars at `paths`, once every edit handed over before is written, one a
    /// turn of the queue ([`Reading`]), none with a write handed over after the first was
    /// read; what this returns hears them in their order, or that the writer has gone.
    pub(crate) fn read(&self, paths: Vec<PathBuf>) -> mpsc::Receiver<Vec<Snapshot>> {
        let (answer, answered) = mpsc::channel();
        if let Some(jobs) = &self.0 {
            let reading = Reading {
                read: paths.iter().map(|_| None).collect(),
                paths,
                answer,
            };
            let _ = jobs.send(Order::Queued(Queued::Read(reading)));
        }
        answered
    }
}

/// What the writer is asked.
enum Order {
    /// An edit of the live photo, written before the queue's next order.
    Write(Job),
    /// An order of the queue, run in its turn.
    Queued(Queued),
    /// Write and run nothing more, from where the writer takes this, until the permit's
    /// sender drops, for a test.
    #[cfg(test)]
    Hold(mpsc::Receiver<()>),
}

/// An order of the writer's queue: run one at a time in the order handed over, each once
/// every edit handed over before it is written.
enum Queued {
    /// Write a photo that is not live over its sidecar as read.
    WriteOver(WriteOver),
    /// Read these sidecars, one a turn, and answer with them.
    Read(Reading),
    /// Classify the sidecar of `photo` as a listing does, for the selection, tagged with the
    /// folder's open `open` (decision 37).
    Classify { photo: PathBuf, open: u64 },
}

/// A read of sidecars, as an export's snapshot of every photo it exports (D12): one sidecar
/// a turn, the rest going back to the queue's end, so a close's classification and the next
/// photo's read, handed over after it, wait behind one sidecar's read, not every one. It
/// holds no write handed to the writer after its first was read: once begun, a sidecar it
/// has still to read is read before any write of it, an edit's or a write over the file as
/// read. Another program's change is read wherever that sidecar's turn finds it.
struct Reading {
    paths: Vec<PathBuf>,
    /// What was read of each of `paths`, `None` until it is.
    read: Vec<Option<Snapshot>>,
    answer: mpsc::Sender<Vec<Snapshot>>,
}

impl Reading {
    /// Reads its next sidecar not read yet; once every one is, answers with them in their
    /// order and is done, else is what is left.
    fn step(mut self) -> Option<Reading> {
        if let Some(next) = self.read.iter().position(Option::is_none) {
            self.read[next] = Some(Snapshot::read(&self.paths[next]));
        }
        if self.read.iter().any(Option::is_none) {
            return Some(self);
        }
        // A job that has gone hears nothing.
        let _ = self.answer.send(self.read.into_iter().flatten().collect());
        None
    }

    /// Reads the sidecar at `path` now, before a write of it, where this has begun and not
    /// read it yet. One not begun reads it in its turn: every write handed over before it
    /// runs before it begins.
    fn before_write(&mut self, path: &Path) {
        if self.read.iter().all(Option::is_none) {
            return;
        }
        for (at, read) in self.paths.iter().zip(&mut self.read) {
            if at == path && read.is_none() {
                *read = Some(Snapshot::read(path));
            }
        }
    }
}

/// What the writer's thread has taken and not yet done, in its two lanes.
#[derive(Default)]
struct Lanes {
    /// The latest edit of each file, and how many it stands for.
    edits: Vec<(Job, usize)>,
    /// The queue's orders, oldest first.
    queue: VecDeque<Queued>,
}

impl Lanes {
    fn is_empty(&self) -> bool {
        self.edits.is_empty() && self.queue.is_empty()
    }

    /// Takes `order` into its lane: an edit in place of its file's still to write, a queued
    /// order at the queue's end; a hold, for a test, holds the writer here.
    fn take(&mut self, order: Order) {
        match order {
            Order::Write(job) => {
                let queued = self.edits.iter_mut().find(|(q, _)| q.path == job.path);
                match queued {
                    Some((queued, count)) => {
                        // A held edit in place of one still to write is written.
                        let held = queued.held && job.held;
                        *queued = Job { held, ..job };
                        *count += 1;
                    }
                    None => self.edits.push((job, 1)),
                }
            }
            Order::Queued(queued) => self.queue.push_back(queued),
            #[cfg(test)]
            Order::Hold(permit) => {
                let _ = permit.recv();
            }
        }
    }

    /// Reads the sidecar at `path` for each read begun that has still to read it, before a
    /// write of it ([`Reading::before_write`]).
    fn before_write(&mut self, path: &Path) {
        for queued in &mut self.queue {
            if let Queued::Read(reading) = queued {
                reading.before_write(path);
            }
        }
    }
}

/// One edit to write: its file, its XMP, and how many commands it includes.
struct Job {
    path: PathBuf,
    xml: String,
    through: u64,
    /// Whether the file holds it already, as the edit a cancelled gesture puts back
    /// (decision 42): reported saved, and written only after a failed write.
    held: bool,
    /// Its file's generation as it was handed over ([`Files::generation`]): one handed
    /// before a newer file of it was taken in, or before its photo was watched or left, is
    /// dropped unwritten.
    generation: u64,
    /// What the file holds once it is written, which a newer file is then compared with.
    base: Arc<history::Base>,
}

#[derive(Default)]
pub(super) struct Writes {
    /// Edits handed over and not yet written, by file.
    pub(super) pending: BTreeMap<PathBuf, usize>,
    /// The hash of the live photo's sidecar's bytes as last saved, when, and the handover
    /// it answers, for its thumbnail: only `live`'s.
    pub(super) saved: BTreeMap<PathBuf, ([u8; 32], Instant, u64)>,
    /// The live photo's sidecar, whose saves `saved` keeps.
    live: Option<PathBuf>,
    /// Files whose last write failed.
    failed: BTreeSet<PathBuf>,
    /// Told after each successful write.
    on_saved: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Sidecars asked to be classified and not answered yet.
    classifying: usize,
    /// Each classified, with the folder's open it was asked in, the photo and its state,
    /// for the engine to take.
    classified: Vec<(u64, PathBuf, library::EditState)>,
    /// Told as each is classified.
    on_classified: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// What the writer knows of the live photo's sidecar, which it compares before it writes.
#[derive(Default)]
pub(super) struct Files {
    /// Its size and modified time as the session last read it or the writer last wrote it,
    /// `None` where there was no file: a write finding another first writes nothing. Held
    /// as it was until the session takes a newer file in, so a newer file it could not read
    /// is never written over.
    known: Option<(PathBuf, Option<Stamp>)>,
    /// What it holds as the session last read it or the writer last wrote it.
    base: Arc<history::Base>,
    /// Each file's generation, kept by file (decision 109), raised as its photo is watched
    /// or left and as a newer file of it is taken: a write of that file handed over before
    /// is dropped unwritten, and no other file's.
    generations: BTreeMap<PathBuf, u64>,
    /// The file as read where a write found it changed, for the engine.
    newer: Option<(PathBuf, Snapshot)>,
    /// Told when a write finds it changed.
    on_newer: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Files {
    /// The file at `path`'s generation, 0 for one never raised.
    fn generation(&self, path: &Path) -> u64 {
        self.generations.get(path).copied().unwrap_or_default()
    }

    /// Raises the file at `path`'s generation: its writes handed over before are dropped.
    pub(super) fn raise(&mut self, path: &Path) {
        *self.generations.entry(path.to_owned()).or_default() += 1;
    }
}

/// A write over a sidecar as it was read (decision 109), of a photo that is not live: made
/// only where the file still has the stamp `read`, `None` for no file, answered on `answer`.
struct WriteOver {
    path: PathBuf,
    xml: String,
    read: Option<sidecar::FileStamp>,
    /// Its file's generation as it was handed over: raised since, as its photo opened, the
    /// write is dropped.
    generation: u64,
    answer: mpsc::Sender<Over>,
}

/// How a write over a sidecar as it was read ended ([`Writer::write_over`]).
#[derive(Debug)]
pub(crate) enum Over {
    /// Written.
    Written,
    /// The file changed since it was read: nothing written, for the caller to read again.
    Changed,
    /// Its photo was watched, or a newer file of it taken, since it was handed over: nothing
    /// written.
    Dropped,
    /// The file could not be looked at or written.
    Failed(io::Error),
}

impl Writer {
    pub(super) fn start(outbox: Outbox) -> Writer {
        let (jobs, received) = mpsc::channel::<Order>();
        let state = Arc::new((Mutex::new(Writes::default()), Condvar::new()));
        let shared = Arc::clone(&state);
        let files = Arc::new(Mutex::new(Files::default()));
        let known = Arc::clone(&files);
        let thread = std::thread::Builder::new()
            .name("edit writer".to_owned())
            .spawn(move || run(&received, &shared, &known, &outbox))
            .expect("the edit writer starts");
        Writer {
            jobs: Some(jobs),
            state,
            files,
            thread: Some(thread),
        }
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Writes> {
        self.state.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands over the edit to write to `path`, which `xml` holds, as it stood after the
    /// first `through` commands; `held` where the file holds it already, as the edit a
    /// cancelled gesture puts back, reported saved and written only should the last write
    /// of `path` have failed by then. Written before the queue's orders still waiting,
    /// behind the one running alone.
    pub(super) fn write(
        &self,
        path: PathBuf,
        xml: String,
        through: u64,
        held: bool,
        base: history::Base,
    ) {
        let Some(jobs) = &self.jobs else {
            return;
        };
        let generation = self.files().generation(&path);
        *self.lock().pending.entry(path.clone()).or_default() += 1;
        let _ = jobs.send(Order::Write(Job {
            path,
            xml,
            through,
            held,
            generation,
            base: Arc::new(base),
        }));
    }

    /// Hands over the edit of a photo that is not live, `xml`, to write to `path` over the
    /// file as it was read, `read` its stamp, `None` for no file (decision 109): once the
    /// edits handed over before are written, it is written only where the file still has
    /// that stamp, its size, modified time and hash, through the safe write. Never coalesced
    /// with another write of the file, and dropped where the file's generation rises before
    /// it is written, as its photo opens. What this returns hears how it ended, or that the
    /// writer has gone.
    pub(super) fn write_over(
        &self,
        path: PathBuf,
        xml: String,
        read: Option<sidecar::FileStamp>,
    ) -> mpsc::Receiver<Over> {
        let (answer, answered) = mpsc::channel();
        let Some(jobs) = &self.jobs else {
            return answered;
        };
        let generation = self.files().generation(&path);
        *self.lock().pending.entry(path.clone()).or_default() += 1;
        let over = WriteOver {
            path,
            xml,
            read,
            generation,
            answer,
        };
        let _ = jobs.send(Order::Queued(Queued::WriteOver(over)));
        answered
    }

    /// What a job reads sidecars through, as [`Writer::read`] reads them: an apply-style
    /// job's photos (decision 109).
    pub(super) fn reads(&self) -> Reads {
        Reads(self.jobs.clone())
    }

    /// Reads the sidecars at `paths` for an export's snapshot, once every edit handed over
    /// before is written (D12), one a turn of the queue, none with a write handed over after
    /// the first was read ([`Reading`]); what this returns hears them in their order, or that
    /// the writer has gone.
    pub(super) fn read(&self, paths: Vec<PathBuf>) -> mpsc::Receiver<Vec<Snapshot>> {
        self.reads().read(paths)
    }

    /// Asks for the sidecar of `photo` to be classified as a listing classifies it, once
    /// every edit handed over before is written or has failed, off the engine thread, for
    /// the selection, tagged with the folder's open `open`: taken by
    /// [`Writer::take_classified`].
    pub(super) fn classify(&self, photo: PathBuf, open: u64) {
        let Some(jobs) = &self.jobs else {
            return;
        };
        self.lock().classifying += 1;
        if jobs
            .send(Order::Queued(Queued::Classify { photo, open }))
            .is_err()
        {
            self.lock().classifying -= 1;
        }
    }

    /// The sidecars classified since the last take, oldest first; with `wait`, once every
    /// one asked for is answered.
    pub(super) fn take_classified(&self, wait: bool) -> Vec<(u64, PathBuf, library::EditState)> {
        let mut state = self.lock();
        while wait && state.classifying > 0 {
            state = (self.state.1)
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        std::mem::take(&mut state.classified)
    }

    /// Calls `classified` as each sidecar asked for is classified.
    pub(super) fn on_classified(&self, classified: Arc<dyn Fn() + Send + Sync>) {
        self.lock().on_classified = Some(classified);
    }

    /// Holds the writer where it takes this, for a test: nothing handed over after it, nor
    /// taken with it and not yet done, is written or run until the permit it returns drops.
    #[cfg(test)]
    pub(super) fn hold(&self) -> mpsc::Sender<()> {
        let (permit, permits) = mpsc::channel();
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Order::Hold(permits));
        }
        permit
    }

    /// Waits until every edit of `path` handed over is written or has failed; or, with
    /// `None`, every edit of every file.
    pub(super) fn flush(&self, path: Option<&Path>) {
        let mut state = self.lock();
        let waiting = |state: &Writes| match path {
            Some(path) => state.pending.contains_key(path),
            None => !state.pending.is_empty(),
        };
        while waiting(&state) {
            // A writer that has ended writes nothing more.
            if self.thread.as_ref().is_none_or(JoinHandle::is_finished) {
                return;
            }
            state = self
                .state
                .1
                .wait_timeout(state, Duration::from_millis(50))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// The exact bytes acknowledged for this handover, after a real write or a held
    /// packet. Older acknowledgements cannot identify a newer pending edit.
    pub(super) fn saved_for(
        &self,
        path: &Path,
        through: Option<u64>,
    ) -> Option<([u8; 32], Instant)> {
        let through = through?;
        self.lock()
            .saved
            .get(path)
            .filter(|(_, _, saved)| *saved == through)
            .map(|(hash, at, _)| (*hash, *at))
    }

    /// Whether the last write of `path` failed.
    pub(super) fn failed(&self, path: &Path) -> bool {
        self.lock().failed.contains(path)
    }

    /// Calls `saved` after each successful write.
    pub(super) fn on_saved(&self, saved: Arc<dyn Fn() + Send + Sync>) {
        self.lock().on_saved = Some(saved);
    }

    /// What the writer knows of the live photo's sidecar.
    pub(super) fn files(&self) -> std::sync::MutexGuard<'_, Files> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a write found the live photo's sidecar at `path` changed and left it for the
    /// engine, not yet taken.
    pub(super) fn has_newer(&self, path: &Path) -> bool {
        (self.files().newer.as_ref()).is_some_and(|(at, _)| at == path)
    }

    /// Calls `newer` when a write finds the live photo's sidecar changed.
    pub(super) fn on_newer(&self, newer: Arc<dyn Fn() + Send + Sync>) {
        self.files().on_newer = Some(newer);
    }

    /// Keeps the saved hash of `live`'s writes alone from now on, the live photo's sidecar,
    /// or of none as a photo closes; `stamp` is its size and modified time as the session
    /// read it, which the next write compares, and `base` what it holds. The writes handed
    /// over before of the sidecar it leaves and of the one it watches are dropped, and no
    /// other file's (decision 109).
    pub(super) fn watch(&self, live: Option<(&Path, Option<Stamp>, history::Base)>) {
        let path = live.as_ref().map(|(path, ..)| path.to_path_buf());
        {
            let mut files = self.files();
            let left = files.known.as_ref().map(|(left, _)| left.clone());
            for raised in left.iter().chain(&path) {
                files.raise(raised);
            }
            files.newer = None;
            files.known = None;
            files.base = Arc::default();
            if let Some((path, stamp, base)) = live {
                files.known = Some((path.to_owned(), stamp));
                files.base = Arc::new(base);
            }
        }
        let mut writes = self.lock();
        writes.live = path;
        let Writes { saved, live, .. } = &mut *writes;
        saved.retain(|path, _| live.as_ref() == Some(path));
    }

    /// The live photo's sidecar, at `path`, as a write that found it changed read it, once.
    /// Every write of it handed over before is dropped unwritten, and no other file's; the
    /// stamp the writer compares stays as it was until the session takes the file in
    /// ([`Writer::adopt`]).
    pub(super) fn take_newer(&self, path: &Path) -> Option<Snapshot> {
        let mut files = self.files();
        if files.newer.as_ref().is_none_or(|(at, _)| at != path) {
            return None;
        }
        files.raise(path);
        files.newer.take().map(|(_, snapshot)| snapshot)
    }

    /// The live photo's sidecar at `path` as the session took it in: its `stamp`, which
    /// the next write compares, and `base`, what it holds.
    pub(super) fn adopt(&self, path: &Path, stamp: Option<Stamp>, base: history::Base) {
        let mut files = self.files();
        files.known = Some((path.to_owned(), stamp));
        files.base = Arc::new(base);
    }

    /// What the live photo's sidecar holds as the session last read it or the writer last
    /// wrote it.
    pub(super) fn base(&self) -> Arc<history::Base> {
        Arc::clone(&self.files().base)
    }
}

/// The writer's thread: takes what is handed over into its lanes, writes edits until none is
/// waiting, what came meanwhile taken first, then runs the queue's next order; until the
/// writer drops and both lanes are empty.
fn run(
    received: &mpsc::Receiver<Order>,
    shared: &(Mutex<Writes>, Condvar),
    files: &Mutex<Files>,
    outbox: &Outbox,
) {
    let mut lanes = Lanes::default();
    loop {
        // Waits only with nothing to do.
        if lanes.is_empty() {
            let Ok(order) = received.recv() else {
                return;
            };
            lanes.take(order);
        }
        for order in received.try_iter() {
            lanes.take(order);
        }
        if !lanes.edits.is_empty() {
            let edits = std::mem::take(&mut lanes.edits);
            for (job, _) in &edits {
                lanes.before_write(&job.path);
            }
            write_edits(edits, shared, files, outbox);
            // Edits handed over meanwhile go before the queue's next order too.
            continue;
        }
        if let Some(queued) = lanes.queue.pop_front() {
            if let Queued::WriteOver(over) = &queued {
                lanes.before_write(&over.path);
            }
            // A read's rest goes behind every order waiting, those handed over during its
            // step among them.
            if let Some(rest) = run_queued(queued, shared, files) {
                for order in received.try_iter() {
                    lanes.take(order);
                }
                lanes.queue.push_back(rest);
            }
        }
    }
}

/// Runs an order of the queue, every edit handed over before it written; a read reads one
/// sidecar, and is what is left of it until it has read every one.
fn run_queued(
    queued: Queued,
    shared: &(Mutex<Writes>, Condvar),
    files: &Mutex<Files>,
) -> Option<Queued> {
    match queued {
        Queued::WriteOver(over) => write_over(over, shared, files),
        Queued::Read(reading) => return reading.step().map(Queued::Read),
        Queued::Classify { photo, open } => {
            let state = library::sidecar_state(&sidecar::path_for(&photo));
            let told = {
                let (lock, changed) = shared;
                let mut writes = lock.lock().unwrap_or_else(PoisonError::into_inner);
                writes.classifying = writes.classifying.saturating_sub(1);
                writes.classified.push((open, photo, state));
                changed.notify_all();
                writes.on_classified.clone()
            };
            if let Some(told) = told {
                told();
            }
        }
    }
    None
}

/// Counts `count` edits of `path` as done, and tells the engine, which may wait for them.
fn done(shared: &(Mutex<Writes>, Condvar), path: &Path, count: usize) {
    let (lock, written) = shared;
    let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(left) = state.pending.get_mut(path) {
        *left = left.saturating_sub(count);
        if *left == 0 {
            state.pending.remove(path);
        }
    }
    written.notify_all();
}

/// Writes a photo that is not live over its sidecar as read (decision 109), and answers how
/// it ended: dropped where its file's generation rose since it was handed over, as its photo
/// opened; else written through the safe write only where the file still has the stamp
/// read, its size, modified time and hash, as `apertrust-cli edit` writes, the stamp read
/// again just before the rename ([`apertrust_base::fs::write_if`]), so another program's
/// write can slip in only between that and the rename. No file is read, looked at or
/// written while a lock is held.
fn write_over(over: WriteOver, shared: &(Mutex<Writes>, Condvar), files: &Mutex<Files>) {
    let WriteOver {
        path,
        xml,
        read,
        generation,
        answer,
    } = over;
    let name = apertrust_base::fs::file_name(&path);
    let current = (files.lock().unwrap_or_else(PoisonError::into_inner)).generation(&path);
    let still = || -> io::Result<bool> { Ok(sidecar::FileStamp::read(&path)? == read) };
    let changed = || {
        tracing::debug!(target: "pipe", "{name} changed since it was read: not written");
        Over::Changed
    };
    let over = if generation < current {
        tracing::debug!(target: "pipe", "{name}: a write handed over before its photo opened, dropped");
        Over::Dropped
    } else {
        #[cfg(test)]
        slow_stamp(&path);
        match still() {
            Err(error) => Over::Failed(error),
            Ok(false) => changed(),
            Ok(true) => match apertrust_base::fs::write_if(&path, xml.as_bytes(), still) {
                Ok(Some(_)) => Over::Written,
                Ok(None) => changed(),
                Err(error) => Over::Failed(error),
            },
        }
    };
    if let Over::Failed(error) = &over {
        tracing::warn!(target: "pipe", "cannot save {}: {error}", path.display());
    }
    // A caller that has gone hears nothing.
    let _ = answer.send(over);
    done(shared, &path, 1);
}

/// Writes the latest edit of each file in `writes`, with how many edits each stands for,
/// telling the client of each and the engine, which may wait for one, once it is done. A
/// job handed over before the live photo's sidecar was taken in, or before its photo was
/// watched or left, is dropped, and no other file's; one that finds the file changed since
/// the session read it or this wrote it, held or not, before the write or, for a write,
/// again just before its rename, writes nothing and leaves the file for the engine. No file
/// is read, looked at or written while a lock is held.
fn write_edits(
    writes: Vec<(Job, usize)>,
    shared: &(Mutex<Writes>, Condvar),
    files: &Mutex<Files>,
    outbox: &Outbox,
) {
    let lock_files = || files.lock().unwrap_or_else(PoisonError::into_inner);
    let done = |path: &Path, count: usize| done(shared, path, count);
    for (
        Job {
            path,
            xml,
            through,
            held,
            generation,
            base,
        },
        count,
    ) in writes
    {
        let start = Instant::now();
        let name = apertrust_base::fs::file_name(&path);
        let (current, known) = {
            let files = lock_files();
            let known =
                (files.known.as_ref()).and_then(|(at, stamp)| (*at == path).then_some(*stamp));
            (files.generation(&path), known)
        };
        if generation < current {
            tracing::debug!(target: "pipe", "{name}: a write handed over before the file was taken in, dropped");
            done(&path, count);
            continue;
        }
        // An edit the file holds already is written only after a failure.
        let write = !held
            || shared
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .failed
                .contains(&path);
        // A held acknowledgement preserves the original packet, including its build
        // and formatting. Its thumbnail identity must describe those actual bytes, or
        // `UNALTERED` where there is no file, as a cancelled gesture on a photo never
        // edited leaves it. They are read before the stamp is compared, so a file another
        // program puts in their place after it is never taken for them.
        let held_hash = (!write).then(|| match std::fs::read(&path) {
            Ok(bytes) => Some(library::edit_hash(&bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Some(library::UNALTERED),
            Err(_) => None,
        });
        // The live photo's sidecar changed since the session read it or this wrote it:
        // another program's write, which the engine takes in. Nothing is written or told.
        let take_newer = || {
            tracing::debug!(target: "pipe", "{name} changed since it was read: taken in first");
            let snapshot = Snapshot::read(&path);
            let told = {
                let mut files = lock_files();
                (files.generation(&path) == generation).then(|| {
                    files.newer = Some((path.clone(), snapshot));
                    files.on_newer.clone()
                })
            };
            done(&path, count);
            if let Some(newer) = told.flatten() {
                newer();
            }
        };
        if known.is_some_and(|known| Stamp::of(&path) != known) {
            take_newer();
            continue;
        }
        // Compared again just before the rename, so another program's write can slip in
        // only between that and the rename. The stamp of the file this wrote, from the file
        // itself after its rename, so no other program's write after it is taken for it;
        // `None` where nothing was written.
        let still = || Ok(known.is_none_or(|known| stamp_now(&path) == known));
        let result = if write {
            match apertrust_base::fs::write_if(&path, xml.as_bytes(), still) {
                Ok(None) => {
                    take_newer();
                    continue;
                }
                Ok(Some((_, metadata))) => Ok(metadata.as_ref().map(Stamp::from_metadata)),
                Err(error) => Err(error),
            }
        } else {
            Ok(None)
        };
        let failed = result.is_err();
        let saved_hash = if failed {
            None
        } else if write {
            Some(library::edit_hash(xml.as_bytes()))
        } else {
            held_hash.flatten()
        };
        let (event, stamp) = match result {
            Ok(stamp) => {
                if write {
                    let ms = start.elapsed().as_secs_f64() * 1e3;
                    tracing::debug!(target: "pipe", "saved {name} in {ms:.1} ms");
                } else {
                    tracing::debug!(target: "pipe", "{name} holds the edit");
                }
                let event = Event::Saved {
                    path: path.clone(),
                    through,
                };
                (event, stamp)
            }
            Err(source) => {
                tracing::warn!(target: "pipe", "cannot save {}: {source}", path.display());
                let event = Event::Failed(SessionError::Save {
                    path: path.clone(),
                    through,
                    source,
                });
                (event, None)
            }
        };
        // What this wrote is what the next write compares, and what a newer file is
        // compared with; a file that held the bytes or the edit already is as it was.
        if write && !failed {
            // Looked at before the lock, which the engine takes too: a slow mount must not
            // hold it up.
            let stamp = written_stamp(&path, stamp);
            let mut files = lock_files();
            if files.generation(&path) == generation
                && let Some((at, known)) = &mut files.known
                && *at == path
            {
                if let Some(stamp) = stamp {
                    *known = Some(stamp);
                }
                files.base = base;
            }
        }
        // Told before the engine stops waiting, so what it waited for has been reported.
        outbox.send(event);
        let (lock, written) = shared;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(left) = state.pending.get_mut(&path) {
            *left = left.saturating_sub(count);
            if *left == 0 {
                state.pending.remove(&path);
            }
        }
        let mut told = None;
        if failed {
            state.failed.insert(path);
        } else {
            state.failed.remove(&path);
            match saved_hash {
                Some(hash) if state.live.as_ref() == Some(&path) => {
                    let saved = (hash, Instant::now(), through);
                    state.saved.insert(path.clone(), saved);
                }
                _ => {
                    state.saved.remove(&path);
                }
            }
            told = state.on_saved.clone();
        }
        written.notify_all();
        drop(state);
        if let Some(saved) = told {
            saved();
        }
    }
}

/// The stamp of the file this wrote at `path`: `read`, from the file itself after its
/// rename, or where there is none, the file's as it is now, so the next save never takes
/// this one's write for another program's and skips itself. There is none where the file
/// held the bytes already and was not renamed (`Written::Unchanged`), or where its
/// metadata could not be read after the rename. Read again from the path, another
/// program's file put there in that instant would be taken for this one's: a window of
/// the same kind as the one around the rename (`docs/library.md`, Comparing two copies).
fn written_stamp(path: &Path, read: Option<Stamp>) -> Option<Stamp> {
    read.or_else(|| stamp_now(path))
}

/// The stamp of the file at `path` as it is now, the writer held first where a test asked
/// it to be, as on a slow mount.
fn stamp_now(path: &Path) -> Option<Stamp> {
    #[cfg(test)]
    slow_stamp(path);
    Stamp::of(path)
}

/// The sidecars a test makes slow to look at for a stamp, as on a slow mount: each with
/// whom to tell once the writer is looking, and what the writer waits for until then.
#[cfg(test)]
type SlowStamp = (PathBuf, mpsc::Sender<()>, mpsc::Receiver<()>);
#[cfg(test)]
static SLOW_STAMPS: Mutex<Vec<SlowStamp>> = Mutex::new(Vec::new());

/// Makes the writer slow to look at `path` for its stamp, once, for a test, as on a slow
/// mount: what hears it looking, and what lets it go on as it drops.
#[cfg(test)]
pub(super) fn slowed(path: &Path) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (looking, looks) = mpsc::channel();
    let (go, goes) = mpsc::channel();
    let slow = (path.to_owned(), looking, goes);
    let mut slowed = SLOW_STAMPS.lock().unwrap_or_else(PoisonError::into_inner);
    slowed.push(slow);
    (looks, go)
}

/// Holds the writer as it looks at `path` for its stamp, just before a live save's rename,
/// after a write that read none, or as a write over a file as read first looks at it, where a
/// test asked it to, until the test lets it go.
#[cfg(test)]
fn slow_stamp(path: &Path) {
    let mut slow = SLOW_STAMPS.lock().unwrap_or_else(PoisonError::into_inner);
    let at = slow.iter().position(|(slow, ..)| slow == path);
    if let Some((_, looking, go)) = at.map(|at| slow.remove(at)) {
        drop(slow);
        let _ = looking.send(());
        let _ = go.recv();
    }
}

impl Drop for Writer {
    /// Writes what it still has, then ends.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!(target: "pipe", "edit writer panicked");
        }
    }
}

#[cfg(test)]
mod tests;
