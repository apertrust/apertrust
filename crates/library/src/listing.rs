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

//! Lists one folder: its raws, by the decoder's extensions, and their `.apxmp` sidecars
//! (decisions 46 and 53).
//!
//! The listing runs on a worker thread of its own with `std::fs` alone and sends what it
//! finds in chunks over a channel, so the caller never waits on the folder: a slow share
//! costs the worker's time, not the interface's. The channel is bounded, so a caller that
//! reads slowly holds the worker back instead of letting results pile up. The caller can
//! cancel, and a deadline passed is reported as an event while the listing goes on. Hidden
//! entries (names starting with a dot, and folders the system's own flag hides) are not
//! listed, nor a Mac package as a folder (`kind`, the rule the tree's walk shares), and
//! subfolders only by their names,
//! sorted as the system's file browser sorts them ([`browser_order`]), without descending
//! into them; bulk listing is planned. The one hidden file it touches is a leftover
//! temporary of Apertrust's own safe write (`.~NAME.XXXXXX.tmp`, decision 53) more than a
//! day old, which it removes and counts in [`Summary::stale_removed`], but on a camera card,
//! where nothing is written outside Import (decision 85). A name that is not
//! text (not valid UTF-8) is not listed, whatever it is: it is counted apart in
//! [`Summary::not_text`] and warned of once per listing.
//!
//! A sidecar belongs to the raw whose name it carries plus [`SUFFIX`]
//! (`DSCF0001.RAF.apxmp`), the names matched as the system's volumes compare them: with
//! their case folded on macOS and Windows and their Unicode form on macOS ([`NameFolding`]),
//! so `IMG_1.CR3` has `img_1.cr3.apxmp`; one with no raw is an orphan.
//! A sidecar's contents are not read here. darktable's own sidecar beside a raw with no
//! `.apxmp` (`DSCF0001.RAF.xmp`) is noted too, counted among the other files.

use std::cmp;
use std::collections::HashSet;
use std::fs;
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::str::Chars;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use apertrust_base::fs::{PACKAGE_EXTENSIONS, file_attributes, file_flags, hidden_by_flag};

use crate::names::{Companions, NameFolding};
use crate::sidecar::SUFFIX;

/// How many events the channel holds before the worker waits for the caller.
const CHANNEL_CAPACITY: usize = 16;

/// A file as the folder lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStat {
    pub size: u64,
    /// `None` where the system gives no modified time.
    pub modified: Option<SystemTime>,
}

/// A raw with its sidecar, if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedPhoto {
    /// The raw's file name, as the system lists it.
    pub name: String,
    pub raw: FileStat,
    /// The sidecar, named `name` plus [`SUFFIX`], or as the disk takes that for the same
    /// name ([`NameFolding`]); the disk opens it under `name` plus [`SUFFIX`] either way.
    pub sidecar: Option<FileStat>,
    /// darktable's sidecar, named `name` plus `.xmp` ([`crate::darktable::SUFFIX`]), as the
    /// sidecar is,
    /// whose fields the photo shows while it has no `.apxmp` (decision 110); not measured,
    /// and so not looked for, where it has one.
    pub darktable: Option<FileStat>,
}

/// A sidecar whose raw is not in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orphan {
    /// The sidecar's file name.
    pub name: String,
    pub file: FileStat,
}

/// What a listing counted, sent when it ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    /// Raws listed.
    pub raws: usize,
    /// Of them, those with a sidecar.
    pub with_sidecar: usize,
    pub orphans: usize,
    /// Files that are neither raws nor sidecars.
    pub other: usize,
    /// Names that are not text (not valid UTF-8, possible on Linux), which are not
    /// listed, whatever they are.
    pub not_text: usize,
    /// Names starting with a dot, folders among them, but for the temporaries removed,
    /// and folders the system's own flag hides.
    pub hidden: usize,
    /// Temporaries of writes that never ended, found by their name alone
    /// (`apertrust_base::fs::is_temporary_name`), older than a day, and removed; none on a
    /// camera card, whose are counted in `hidden`.
    pub stale_removed: usize,
    /// Subfolders, whose names alone are listed ([`Event::Subfolders`]), hidden ones
    /// counted in `hidden`.
    pub folders: usize,
    /// Files that vanished or could not be read between the folder's listing and their
    /// size.
    pub unreadable: usize,
    /// Whether the listing was cancelled: the counts are then of what it had reached.
    pub cancelled: bool,
    pub elapsed: Duration,
}

/// What a listing sends, in order: [`Chunk`](Event::Chunk)s, then
/// [`Orphans`](Event::Orphans), then [`Subfolders`](Event::Subfolders), then
/// [`Done`](Event::Done), or [`Failed`](Event::Failed) instead;
/// [`DeadlinePassed`](Event::DeadlinePassed) may come anywhere before the end.
#[derive(Debug)]
pub enum Event {
    /// More photos, sorted by name across chunks.
    Chunk(Vec<ListedPhoto>),
    /// Every orphan sidecar, sorted by name; not sent when there is none.
    Orphans(Vec<Orphan>),
    /// The names of every subfolder but the hidden ones, in [`browser_order`]; not sent
    /// when there is none. A link to a folder counts as one.
    Subfolders(Vec<String>),
    /// The listing has taken longer than [`Options::deadline`], and goes on. Sent once,
    /// even while a call into the folder has not returned.
    DeadlinePassed { limit: Duration },
    /// The end.
    Done(Summary),
    /// The folder could not be listed; the end.
    Failed(Error),
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot list {}: {source}", path.display())]
    List {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The worker ended without an answer.
    #[error("the listing stopped without an answer")]
    Stopped,
}

/// How to list.
#[derive(Debug, Clone)]
pub struct Options {
    /// Photos a chunk holds at most; at least one.
    pub chunk: usize,
    /// When to report a listing that is still running; `None` never reports.
    pub deadline: Option<Duration>,
    /// Lists the subfolders alone: no raw or sidecar is listed or measured, and nothing is
    /// removed, as Collections' tree looks inside a folder ([`subfolders`]).
    pub folders_only: bool,
    /// What the names' comparison ignores when a sidecar is matched to its raw: the
    /// platform's default, as the disk compares them; a test sets another.
    pub folding: NameFolding,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            chunk: 256,
            deadline: None,
            folders_only: false,
            folding: NameFolding::default(),
        }
    }
}

/// How often a caller waiting on a listing asks its cancel.
const CANCEL_POLL: Duration = Duration::from_millis(20);

/// The subfolders of `folder`, by the listing's own rules (hidden names and names that are
/// not text left out, a link counting as what it points to), in [`browser_order`]: a
/// folders-only listing on its worker thread, waited for while `cancel` is asked every
/// 20 ms, so a folder on a share that hangs holds only the listing's own thread, and the
/// caller returns once cancelled. `None` when cancelled.
pub fn subfolders(
    folder: &Path,
    cancel: &(dyn Fn() -> bool + Sync),
) -> Result<Option<Vec<String>>, Error> {
    let options = Options {
        folders_only: true,
        ..Options::default()
    };
    let listing = Listing::start(folder, options);
    let mut names = Vec::new();
    loop {
        if cancel() {
            return Ok(None);
        }
        match listing.events().recv_timeout(CANCEL_POLL) {
            Ok(Event::Subfolders(mut more)) => names.append(&mut more),
            Ok(Event::Done(summary)) if summary.cancelled => return Ok(None),
            Ok(Event::Done(_)) => return Ok(Some(names)),
            Ok(Event::Failed(error)) => return Err(error),
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Error::Stopped),
        }
    }
}

/// A folder listed whole by [`Listing::collect`].
#[derive(Debug)]
pub struct Folder {
    pub photos: Vec<ListedPhoto>,
    pub orphans: Vec<Orphan>,
    /// The subfolders' names, in [`browser_order`].
    pub subfolders: Vec<String>,
    pub summary: Summary,
    /// Whether the deadline passed before the end.
    pub deadline_passed: bool,
}

/// A listing running on its worker thread. Dropping it cancels the listing.
#[derive(Debug)]
pub struct Listing {
    events: Receiver<Event>,
    cancel: Arc<AtomicBool>,
}

impl Listing {
    /// Starts listing `folder` (not its subfolders) on a worker thread.
    pub fn start(folder: impl Into<PathBuf>, options: Options) -> Self {
        let (tx, events) = mpsc::sync_channel(CHANNEL_CAPACITY);
        let cancel = Arc::new(AtomicBool::new(false));
        let job = Job {
            folder: folder.into(),
            chunk: options.chunk.max(1),
            folders_only: options.folders_only,
            folding: options.folding,
            cancel: cancel.clone(),
            tx,
            started: Instant::now(),
            deadline: options.deadline.map(|limit| Arc::new(Deadline::new(limit))),
        };
        // A thread that cannot start leaves the channel closed, which `collect` reports
        // as `Stopped`.
        let spawned = thread::Builder::new()
            .name("library-listing".into())
            .spawn(move || job.run());
        if let Err(error) = spawned {
            tracing::error!("cannot start the listing thread: {error}");
        }
        Self { events, cancel }
    }

    /// The events as they come: `recv`, `try_recv` or iterate. They end after `Done` or
    /// `Failed`.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    /// Asks the listing to stop. It ends with `Done` whose summary says `cancelled`,
    /// after the call it is in and the chunks already sent.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Waits for the whole listing.
    pub fn collect(self) -> Result<Folder, Error> {
        let mut folder = Folder {
            photos: Vec::new(),
            orphans: Vec::new(),
            subfolders: Vec::new(),
            summary: Summary::default(),
            deadline_passed: false,
        };
        for event in self.events.iter() {
            match event {
                Event::Chunk(mut photos) => folder.photos.append(&mut photos),
                Event::Orphans(mut orphans) => folder.orphans.append(&mut orphans),
                Event::Subfolders(mut names) => folder.subfolders.append(&mut names),
                Event::DeadlinePassed { .. } => folder.deadline_passed = true,
                Event::Done(summary) => {
                    folder.summary = summary;
                    return Ok(folder);
                }
                Event::Failed(error) => return Err(error),
            }
        }
        Err(Error::Stopped)
    }
}

impl Drop for Listing {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// The deadline, reported once by whichever of the worker and the timer gets there first.
#[derive(Debug)]
struct Deadline {
    limit: Duration,
    reported: AtomicBool,
}

impl Deadline {
    fn new(limit: Duration) -> Self {
        Self {
            limit,
            reported: AtomicBool::new(false),
        }
    }

    /// Sends the event, unless it has been sent. False when the caller has gone.
    fn report(&self, tx: &SyncSender<Event>) -> bool {
        if self.reported.swap(true, Ordering::Relaxed) {
            return true;
        }
        tx.send(Event::DeadlinePassed { limit: self.limit }).is_ok()
    }
}

/// A listing's worker.
struct Job {
    folder: PathBuf,
    chunk: usize,
    folders_only: bool,
    folding: NameFolding,
    cancel: Arc<AtomicBool>,
    tx: SyncSender<Event>,
    started: Instant,
    deadline: Option<Arc<Deadline>>,
}

/// What the folder's entries make, before any file is measured.
#[derive(Default)]
struct Names {
    raws: Vec<String>,
    sidecars: HashSet<String>,
    /// darktable's sidecars, counted among the other files.
    darktable: HashSet<String>,
    folders: Vec<String>,
}

impl Job {
    fn run(self) {
        // The timer reports a deadline while the worker is inside a call that does not
        // return, which is what a deadline is for; the worker dropping `finished` ends it.
        let (finished, wait) = mpsc::channel::<()>();
        let mut timer = None;
        if let Some(deadline) = self.deadline.clone() {
            let tx = self.tx.clone();
            let spawned = thread::Builder::new()
                .name("library-deadline".into())
                .spawn(move || {
                    if wait.recv_timeout(deadline.limit) == Err(RecvTimeoutError::Timeout) {
                        deadline.report(&tx);
                    }
                });
            match spawned {
                Ok(handle) => timer = Some(handle),
                Err(error) => tracing::warn!("cannot start the deadline's thread: {error}"),
            }
        }
        let end = match self.list() {
            Ok(Some(summary)) => {
                tracing::debug!(
                    target: "perf",
                    "listed {}: {} raws, {} with sidecars, {} orphans, {} old temporaries \
                     removed in {:.1} ms{}",
                    self.folder.display(),
                    summary.raws,
                    summary.with_sidecar,
                    summary.orphans,
                    summary.stale_removed,
                    summary.elapsed.as_secs_f64() * 1e3,
                    if summary.cancelled { " (cancelled)" } else { "" },
                );
                Some(Event::Done(summary))
            }
            // The caller has gone.
            Ok(None) => None,
            Err(error) => Some(Event::Failed(error)),
        };
        // The timer ends before the end is sent, so no deadline event comes after it.
        drop(finished);
        if let Some(timer) = timer {
            let _ = timer.join();
        }
        if let Some(end) = end {
            let _ = self.tx.send(end);
        }
    }

    /// The listing; `None` when the caller has gone.
    fn list(&self) -> Result<Option<Summary>, Error> {
        let mut summary = Summary::default();
        let Some(Names {
            mut raws,
            sidecars,
            darktable: darktables,
            mut folders,
        }) = self.names(&mut summary)?
        else {
            return Ok(None);
        };
        if self.folders_only {
            raws.clear();
        }
        raws.sort_unstable();
        let sidecar_of = Companions::new(self.folding, SUFFIX, &sidecars);
        let darktable_of = Companions::new(self.folding, crate::darktable::SUFFIX, &darktables);
        // The sidecars a raw has taken; the others are orphans.
        let mut taken: HashSet<&str> = HashSet::new();

        let mut chunk = Vec::with_capacity(self.chunk.min(raws.len()));
        for name in &raws {
            if self.stopped(&mut summary) {
                break;
            }
            if !self.check_deadline() {
                return Ok(None);
            }
            // A raw takes its sidecar before it is measured, so that one it cannot read
            // leaves no orphan.
            let sidecar_name = sidecar_of.of(name);
            if let Some(sidecar_name) = sidecar_name {
                taken.insert(sidecar_name);
            }
            let Some(raw) = stat(&self.folder.join(name)) else {
                summary.unreadable += 1;
                continue;
            };
            let sidecar = sidecar_name.and_then(|sidecar_name| {
                let sidecar = stat(&self.folder.join(sidecar_name));
                summary.unreadable += usize::from(sidecar.is_none());
                sidecar
            });
            let darktable = darktable_of
                .of(name)
                .filter(|_| sidecar.is_none())
                .and_then(|darktable_name| stat(&self.folder.join(darktable_name)));
            summary.raws += 1;
            summary.with_sidecar += usize::from(sidecar.is_some());
            chunk.push(ListedPhoto {
                name: name.clone(),
                raw,
                sidecar,
                darktable,
            });
            if chunk.len() >= self.chunk && !self.send(Event::Chunk(std::mem::take(&mut chunk))) {
                return Ok(None);
            }
        }
        if !chunk.is_empty() && !self.send(Event::Chunk(chunk)) {
            return Ok(None);
        }

        let mut orphans = Vec::new();
        let mut sidecars: Vec<&String> = sidecars.iter().filter(|_| !self.folders_only).collect();
        sidecars.sort_unstable();
        for name in sidecars {
            if self.stopped(&mut summary) {
                break;
            }
            if taken.contains(name.as_str()) {
                continue;
            }
            match stat(&self.folder.join(name)) {
                Some(file) => orphans.push(Orphan {
                    name: name.clone(),
                    file,
                }),
                None => summary.unreadable += 1,
            }
        }
        summary.orphans = orphans.len();
        if !orphans.is_empty() && !self.send(Event::Orphans(orphans)) {
            return Ok(None);
        }
        folders.sort_unstable_by(|a, b| browser_order(a, b));
        if !folders.is_empty() && !self.send(Event::Subfolders(folders)) {
            return Ok(None);
        }
        summary.elapsed = self.started.elapsed();
        Ok(Some(summary))
    }

    /// Reads the folder's entries into raws, sidecars and the counts of the rest in
    /// `summary`, without measuring any file; `None` when the caller has gone. A
    /// cancellation stops the reading and is noted in `summary`.
    fn names(&self, summary: &mut Summary) -> Result<Option<Names>, Error> {
        let fail = |source| Error::List {
            path: self.folder.clone(),
            source,
        };
        if !self.check_deadline() {
            return Ok(None);
        }
        let mut names = Names::default();
        let now = SystemTime::now();
        // A card is never written to outside Import, its leftovers included (decision 85).
        let tidy = crate::import::source::card(&self.folder).is_none();
        #[cfg(test)]
        stall::wait(&self.folder);
        for entry in fs::read_dir(&self.folder).map_err(fail)? {
            if self.stopped(summary) {
                break;
            }
            let entry = entry.map_err(fail)?;
            let Ok(name) = entry.file_name().into_string() else {
                summary.not_text += 1;
                continue;
            };
            if name.starts_with('.') && self.folders_only {
                summary.hidden += 1;
                continue;
            }
            if name.starts_with('.') && !tidy {
                summary.hidden += 1;
                continue;
            }
            if name.starts_with('.') {
                // The one thing Apertrust removes from a person's folder (decision 53):
                // its own writer's leftovers, by their name and age alone.
                match apertrust_base::fs::remove_if_stale(&self.folder, &name, now) {
                    Ok(true) => summary.stale_removed += 1,
                    Ok(false) => summary.hidden += 1,
                    Err(error) => {
                        tracing::warn!(
                            "{}: cannot remove the old temporary file {name}: {error}",
                            self.folder.display()
                        );
                        summary.hidden += 1;
                    }
                }
                continue;
            }
            let is_folder = match kind(&entry, &name) {
                Kind::Folder { .. } => true,
                Kind::File => false,
                Kind::Hidden => {
                    summary.hidden += 1;
                    continue;
                }
                Kind::Unreadable => {
                    summary.unreadable += 1;
                    continue;
                }
            };
            if is_folder {
                summary.folders += 1;
                names.folders.push(name);
            } else if name.ends_with(SUFFIX) {
                names.sidecars.insert(name);
            } else if is_raw(&name) {
                names.raws.push(name);
            } else {
                if name.ends_with(crate::darktable::SUFFIX) {
                    names.darktable.insert(name);
                }
                summary.other += 1;
            }
            if !self.check_deadline() {
                return Ok(None);
            }
        }
        if summary.not_text > 0 {
            tracing::warn!(
                "{}: {} names that are not text, not listed",
                self.folder.display(),
                summary.not_text
            );
        }
        Ok(Some(names))
    }

    /// Whether the listing was cancelled, noted in `summary`.
    fn stopped(&self, summary: &mut Summary) -> bool {
        summary.cancelled |= self.cancel.load(Ordering::Relaxed);
        summary.cancelled
    }

    /// Reports the deadline if it has passed; false when the caller has gone.
    fn check_deadline(&self) -> bool {
        match &self.deadline {
            Some(deadline) if self.started.elapsed() >= deadline.limit => deadline.report(&self.tx),
            _ => true,
        }
    }

    /// False when the caller has gone.
    fn send(&self, event: Event) -> bool {
        self.tx.send(event).is_ok()
    }
}

/// A file's size and modified time, following links; `None` for what is gone or is no
/// file.
fn stat(path: &Path) -> Option<FileStat> {
    let meta = fs::metadata(path).ok().filter(fs::Metadata::is_file)?;
    Some(FileStat {
        size: meta.len(),
        modified: meta.modified().ok(),
    })
}

/// What a folder's entry is, by the one rule the listing and the tree's walk share
/// (`docs/library.md`, The listing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Hidden: a name that starts with a dot, or a folder the system's own flag hides
    /// (Finder's `UF_HIDDEN` on the Mac, the hidden attribute on Windows).
    Hidden,
    /// A folder, or, `link`, a link to one, named as a subfolder but never walked into.
    Folder { link: bool },
    /// Anything else, a Mac package among them, a link to a file too: a raw where its
    /// name says so.
    File,
    /// Its type could not be read.
    Unreadable,
}

/// What `entry`, named `name`, is ([`Kind`]). A folder's flags are read where the system
/// keeps them, one `lstat` a folder on the Mac and the listing's own data on Windows; a
/// link is followed once to see whether it points to a folder.
pub(crate) fn kind(entry: &fs::DirEntry, name: &str) -> Kind {
    if name.starts_with('.') {
        return Kind::Hidden;
    }
    let Ok(file_type) = entry.file_type() else {
        return Kind::Unreadable;
    };
    if file_type.is_symlink() {
        // A link counts as what it points to; a junction on Windows is one too.
        let folder = fs::metadata(entry.path()).is_ok_and(|meta| meta.is_dir());
        return if folder {
            Kind::Folder { link: true }
        } else {
            Kind::File
        };
    }
    if !file_type.is_dir() || package(name) {
        Kind::File
    } else if hidden_by_flag(entry) {
        Kind::Hidden
    } else {
        Kind::Folder { link: false }
    }
}

/// Whether the folder `name` is a package, a folder the system's file manager shows as one
/// file, as the Mac's are, by its extension ([`PACKAGE_EXTENSIONS`]): never listed as a
/// subfolder or walked into.
fn package(name: &str) -> bool {
    PACKAGE_EXTENSIONS
        .iter()
        .any(|extension| has_extension(name, extension))
}

/// Whether the file whose metadata `meta` is has its data on the disk: false for a cloud
/// provider's placeholder whose contents are elsewhere, which a read would download and
/// which nothing reads in the background (decision 53). From the metadata already read,
/// with no call of its own: the Mac's file flags ([`local_by_flags`]), Windows' attributes
/// ([`local_by_attributes`]); elsewhere, which has neither, every file is on the disk.
pub fn is_local(meta: &fs::Metadata) -> bool {
    file_flags(meta).is_none_or(local_by_flags)
        && file_attributes(meta).is_none_or(local_by_attributes)
}

/// `SF_DATALESS` in `<sys/stat.h>`: the file's data is not on the disk, as iCloud Drive
/// leaves a file that Optimise Mac Storage has evicted.
const SF_DATALESS: u32 = 0x4000_0000;

/// `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` in `winnt.h`: the file's data is fetched when it
/// is read, as OneDrive leaves a file that Files On-Demand has freed.
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

/// `FILE_ATTRIBUTE_RECALL_ON_OPEN` in `winnt.h`: the file is fetched when it is opened.
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;

/// Whether a file of the Mac's file flags `flags` (`st_flags`) has its data on the disk:
/// not where they hold `SF_DATALESS`. Plain arithmetic, so it is tested on every system.
pub fn local_by_flags(flags: u32) -> bool {
    flags & SF_DATALESS == 0
}

/// Whether a file of Windows' attributes `attributes` has its data on the disk: not where
/// they hold `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` or `FILE_ATTRIBUTE_RECALL_ON_OPEN`.
/// Plain arithmetic, so it is tested on every system.
pub fn local_by_attributes(attributes: u32) -> bool {
    attributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN) == 0
}

/// Whether `name` ends in `.extension`, in any case.
fn has_extension(name: &str, extension: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, found)| found.eq_ignore_ascii_case(extension))
}

/// Whether the decoder reads files of this name, by its extension in any case.
pub(crate) fn is_raw(name: &str) -> bool {
    apertrust_raw::extensions()
        .iter()
        .any(|extension| has_extension(name, extension))
}

/// The order the system's file browser lists names in, as macOS's Finder
/// (`localizedStandardCompare:`) and Windows' Explorer (`StrCmpLogicalW`) do: spaces,
/// punctuation and symbols before digits and digits before letters, letters without
/// regard to case, and a run of digits by its number, so `Day 2` comes before `Day 10`;
/// names equal so are ordered as their text, so the order is total.
///
/// An approximation: Rust's standard library decomposes no character, so an accented
/// letter is not compared by its base letter, as the system's collation compares it, but
/// sorts after every unaccented one (`École` after `Zoo`), and no language's own order of
/// its letters is followed.
pub fn browser_order(a: &str, b: &str) -> cmp::Ordering {
    let (mut left, mut right) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let order = match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return cmp::Ordering::Less,
            (Some(_), None) => return cmp::Ordering::Greater,
            (Some(l), Some(r)) if l.is_ascii_digit() && r.is_ascii_digit() => {
                let (l, r) = (number(&mut left), number(&mut right));
                // Without its leading zeros, the longer run is the larger number.
                l.len().cmp(&r.len()).then_with(|| l.cmp(&r))
            }
            (Some(l), Some(r)) => {
                left.next();
                right.next();
                rank(l)
                    .cmp(&rank(r))
                    .then_with(|| l.to_lowercase().cmp(r.to_lowercase()))
            }
        };
        if order != cmp::Ordering::Equal {
            return order;
        }
    }
}

/// Where a character's kind sorts: spaces, punctuation and symbols first, then digits,
/// then letters.
fn rank(c: char) -> u8 {
    if c.is_numeric() {
        1
    } else if c.is_alphabetic() {
        2
    } else {
        0
    }
}

/// The run of digits `chars` starts with, taken, without its leading zeros.
fn number(chars: &mut Peekable<Chars<'_>>) -> String {
    let mut run = String::new();
    while let Some(c) = chars.next_if(char::is_ascii_digit) {
        if !(run.is_empty() && c == '0') {
            run.push(c);
        }
    }
    run
}

/// A test's hook: a listing of a folder held here stops before it reads the folder, as a
/// call into a share that does not return would, until the folder is released.
#[cfg(test)]
pub(crate) mod stall {
    use std::path::{Path, PathBuf};
    use std::sync::{Condvar, Mutex, PoisonError};

    static HELD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    static RELEASED: Condvar = Condvar::new();

    /// Holds every listing of `folder` until [`release`].
    pub(crate) fn hold(folder: &Path) {
        HELD.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(folder.to_owned());
    }

    pub(crate) fn release(folder: &Path) {
        HELD.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|held| held != folder);
        RELEASED.notify_all();
    }

    /// Waits while `folder` is held.
    pub(crate) fn wait(folder: &Path) {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        if held.iter().any(|held| held == folder) {
            WAITING
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(folder.to_owned());
        }
        while held.iter().any(|held| held == folder) {
            held = RELEASED.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The folders a listing has waited on while they were held, each once for each wait.
    static WAITING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    /// Whether a listing has come to `folder` while it was held, and waited.
    pub(crate) fn waited(folder: &Path) -> bool {
        (WAITING.lock().unwrap_or_else(PoisonError::into_inner))
            .iter()
            .any(|waited| waited == folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Mac's dataless flag and Windows' two recall attributes, each alone or among
    /// others, say a file is not on the disk; other flags, or none, say it is. A file just
    /// written is on the disk, wherever the test runs.
    #[test]
    fn a_dataless_or_recall_flag_is_not_local() {
        // `UF_HIDDEN`, `SF_ARCHIVED` and `UF_COMPRESSED`, which a file on the disk may hold.
        const OTHER_FLAGS: u32 = 0x8000 | 0x1_0000 | 0x20;
        assert!(local_by_flags(0));
        assert!(local_by_flags(OTHER_FLAGS));
        assert!(!local_by_flags(SF_DATALESS));
        assert!(!local_by_flags(SF_DATALESS | OTHER_FLAGS));

        // Read-only, hidden, archive, pinned and unpinned, which a cloud file on the disk
        // may hold too.
        const OTHER_ATTRIBUTES: u32 = 0x1 | 0x2 | 0x20 | 0x8_0000 | 0x10_0000;
        assert!(local_by_attributes(0));
        assert!(local_by_attributes(OTHER_ATTRIBUTES));
        for recall in [
            FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
            FILE_ATTRIBUTE_RECALL_ON_OPEN,
            FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN,
        ] {
            assert!(!local_by_attributes(recall), "{recall:#x}");
            assert!(
                !local_by_attributes(recall | OTHER_ATTRIBUTES),
                "{recall:#x}"
            );
        }

        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("A.ARW");
        fs::write(&path, b"a raw").unwrap();
        assert!(is_local(&fs::metadata(&path).unwrap()));
    }

    /// A stale temporary in a folder on a camera card survives its listing, counted as
    /// hidden; one in an ordinary folder is still removed (decision 85).
    #[test]
    fn a_stale_temporary_on_a_camera_card_is_kept() {
        let dir = tempfile::TempDir::new().unwrap();
        let (card, ordinary) = (dir.path().join("EOS_DIGITAL"), dir.path().join("photos"));
        let folder = card.join("DCIM/100CANON");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir(&ordinary).unwrap();
        let name = ".~IMG_0001.CR3.apxmp.AbC123.tmp";
        let week_old = SystemTime::now() - Duration::from_secs(7 * 24 * 60 * 60);
        for dir in [&folder, &ordinary] {
            let file = fs::File::create(dir.join(name)).unwrap();
            file.set_modified(week_old).unwrap();
        }
        crate::testing::mount(&card);
        let listed = Listing::start(&folder, Options::default()).collect();
        crate::testing::unmount(&card);
        let summary = listed.unwrap().summary;
        assert_eq!((summary.stale_removed, summary.hidden), (0, 1));
        assert!(folder.join(name).exists());
        let listed = Listing::start(&ordinary, Options::default()).collect();
        assert_eq!(listed.unwrap().summary.stale_removed, 1);
        assert!(!ordinary.join(name).exists());
    }

    /// A sidecar is matched to its raw as the disk compares names, whatever the host's
    /// disk does: the foldings are passed in. A name that differs in more than what the
    /// folding ignores stays an orphan, and a raw with no sidecar of its name has none.
    #[test]
    fn a_sidecar_is_matched_to_its_raw_by_the_names_the_disk_folds() {
        const EXACT: NameFolding = NameFolding::EXACT;
        const CASE: NameFolding = NameFolding {
            case: true,
            form: false,
        };
        const FORM: NameFolding = NameFolding {
            case: false,
            form: true,
        };
        // The raw, its sidecar's name, then whether each folding (exact, case, form, both)
        // pairs them.
        let cases = [
            ("IMG_1.CR3", "IMG_1.CR3.apxmp", [true, true, true, true]),
            ("IMG_1.CR3", "img_1.cr3.apxmp", [false, true, false, true]),
            (
                "Caf\u{e9}.RAF",
                "Cafe\u{301}.RAF.apxmp",
                [false, false, true, true],
            ),
            (
                "Cafe\u{301}.RAF",
                "Caf\u{e9}.RAF.apxmp",
                [false, false, true, true],
            ),
            (
                "Caf\u{e9}.RAF",
                "CAFE\u{301}.raf.apxmp",
                [false, false, false, true],
            ),
            ("IMG_1.CR3", "IMG_2.CR3.apxmp", [false; 4]),
            ("Caf\u{e9}.RAF", "Cafe.RAF.apxmp", [false; 4]),
        ];
        let both = NameFolding {
            case: true,
            form: true,
        };
        for (raw, sidecar, paired) in cases {
            for (folding, paired) in [EXACT, CASE, FORM, both].into_iter().zip(paired) {
                let dir = tempfile::TempDir::new().unwrap();
                fs::write(dir.path().join(raw), b"a raw").unwrap();
                fs::write(dir.path().join(sidecar), b"an edit").unwrap();
                // A disk that folds the names holds one file for both of two that differ
                // in what it folds; these never share a name, so each holds both.
                let options = Options {
                    folding,
                    ..Options::default()
                };
                let folder = Listing::start(dir.path(), options).collect().unwrap();
                let case = format!("{raw:?} and {sidecar:?} under {folding:?}");
                assert_eq!(folder.photos.len(), 1, "{case}");
                assert_eq!(folder.photos[0].sidecar.is_some(), paired, "{case}");
                assert_eq!(folder.summary.with_sidecar, usize::from(paired), "{case}");
                assert_eq!(folder.orphans.len(), usize::from(!paired), "{case}");
                assert_eq!(folder.summary.orphans, usize::from(!paired), "{case}");
            }
        }
    }

    /// A raw the listing cannot read, a link to nothing here, still takes its sidecar: the
    /// sidecar is no orphan, and the raw is counted unreadable.
    #[test]
    fn a_raw_that_cannot_be_read_leaves_its_sidecar_no_orphan() {
        if !apertrust_base::testing::links_allowed() {
            return;
        }
        let dir = tempfile::TempDir::new().unwrap();
        apertrust_base::testing::symlink(dir.path().join("nowhere"), dir.path().join("IMG_1.CR3"))
            .unwrap();
        fs::write(dir.path().join("IMG_1.CR3.apxmp"), b"an edit").unwrap();
        let folder = Listing::start(dir.path(), Options::default())
            .collect()
            .unwrap();
        assert!(folder.photos.is_empty());
        assert!(folder.orphans.is_empty());
        assert_eq!(folder.summary.orphans, 0);
        assert_eq!(folder.summary.unreadable, 1);
    }

    #[test]
    fn names_sort_as_a_file_browser_lists_them() {
        let mut names = vec![
            "day 10", "Day 2", "day 1", "Archive", "archive", "b", "Day 02", "_misc", "2024",
            "100", "(old)", "day-1", "zoo",
        ];
        names.sort_by(|a, b| browser_order(a, b));
        assert_eq!(
            names,
            [
                "(old)", "_misc", "100", "2024", "Archive", "archive", "b", "day 1", "Day 02",
                "Day 2", "day 10", "day-1", "zoo",
            ]
        );
    }
}
