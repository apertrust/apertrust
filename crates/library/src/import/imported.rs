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

//! Where a source's photos may have been imported before, told by the destination alone
//! (decision 85; `docs/library.md`, Import in folder mode): no record is kept, and nothing
//! is written anywhere.
//!
//! - **The trees** ([`trees`]): Folder's pattern, `import.base_folder`, or the default
//!   folder's where it needs the folder open and none is
//!   ([`crate::import::destination::folder_pattern`]), expanded up to its first variable that is not
//!   the person's own folder or name or the folder open ([`tree_root`]), and the default
//!   folder's, `import.default_folder`, wherever Folder's tree does not already hold it; a
//!   tree inside the other is walked once, as the outer one.
//! - **Candidates** ([`candidates`]): each tree walked for its raws' names and sizes, as
//!   the tree's walk reads entries ([`crate::walk`]), with a size added; a raw of a source
//!   photo's size whose name is the photo's own, or whose `.apxmp` keeps the photo's name in
//!   `xmpMM:PreservedFileName`, read only for a raw whose size matches. The source's own
//!   folders are left out, so a source inside a tree never matches itself. A tree that is
//!   not there holds nothing.
//!
//! The fingerprint that confirms a candidate is the operations' (`ops::check_source`).
//! The trees are chosen and walked on a thread of their own, so a share that hangs holds
//! that thread alone, never the caller, which returns once cancelled: choosing them
//! ([`trees`]) reads the file system where one tree lies inside the other, one
//! `symlink_metadata` for each folder between the two. Their roots ([`roots`]) read none.
//! Each tree chosen is asked first (`answers`), within the bound a destination is asked
//! in unless it lies on a mount known to be local: one that does not answer, as on a share
//! that hangs, is not walked and is told so ([`Chosen::not_answering`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use apertrust_base::variables::{Pattern, Places, Values};

use crate::listing::{Kind, is_raw, kind};
use crate::sidecar::{Edits, SUFFIX};
use crate::volumes::Mount;

/// How often the caller asks its cancel while it waits on the walking thread.
const CANCEL_POLL: Duration = Duration::from_millis(20);

/// How many entries of one folder may fail to be read before its walk ends there: an
/// iterator that keeps failing still ends.
const FAILED_ENTRIES: usize = 16;

/// The folder a folder pattern's tree starts at: `pattern` expanded from `places` up to
/// its first variable that is not the person's own folder or name or the folder open in the
/// app, cut back to the last whole folder before it, a leading `~` the home folder. `None`
/// where that is no absolute folder, where the pattern cannot be read, and where it is the
/// file system's root, which would walk the whole system: `/` on macOS and Linux, the system
/// drive on Windows, the drive that holds Windows (`%SystemDrive%`, `C:` where it is not
/// set), however it is spelled, with `.` or `..` parts among them. Any other drive's root
/// or volume, a card's or a backup disk's, is a tree as any folder is.
pub fn tree_root(pattern: &str, places: &Places) -> Option<PathBuf> {
    let system_drive = crate::volumes::system_drive();
    let windows = crate::volumes::System::THIS == crate::volumes::System::Windows;
    tree_root_as(pattern, places, windows, &system_drive)
}

/// [`tree_root`] as on Windows where `windows`, its system drive `system_drive`, else as on
/// macOS and Linux, its folders told by their text alone, so each system's are tested on
/// every system.
fn tree_root_as(
    pattern: &str,
    places: &Places,
    windows: bool,
    system_drive: &str,
) -> Option<PathBuf> {
    let separator = |c: char| c == '/' || (windows && c == '\\');
    let lossy =
        |path: &Option<PathBuf>| (path.as_ref()).map(|path| path.to_string_lossy().into_owned());
    // darktable's own fallback (`_init_expansion`): the home's Pictures where the system
    // names no Pictures folder, as Import's destination takes it.
    let pictures = crate::import::destination::pictures(places);
    let values = Values {
        home: lossy(&places.home).unwrap_or_default(),
        pictures: lossy(&pictures).unwrap_or_default(),
        desktop: lossy(&places.desktop),
        open_folder: lossy(&places.open_folder),
        user_name: places.user_name.clone(),
        ..Values::default()
    };
    let (mut text, whole) = Pattern::parse(pattern).ok()?.expand_fixed(&values);
    if let (Some(rest), Some(home)) = (text.strip_prefix('~'), &places.home)
        && rest.chars().next().is_none_or(separator)
    {
        text = format!("{}{rest}", home.to_string_lossy());
    }
    // A drive's letter, `D:`, and nothing else.
    let drive = |text: &str| {
        let bytes = text.as_bytes();
        windows && bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
    };
    if !whole {
        let end = text.rfind(separator)?;
        // Cut back to a root, `/` or `D:\`, its separator is kept.
        let kept = &text[..end];
        let end = if kept.is_empty() || drive(kept) {
            end + 1
        } else {
            end
        };
        text.truncate(end);
    }
    let absolute = if windows {
        let bytes = text.as_bytes();
        let on_drive = text.get(..2).is_some_and(drive)
            && bytes
                .get(2)
                .is_some_and(|&byte| separator(char::from(byte)));
        let share = text.starts_with("//") || text.starts_with("\\\\");
        on_drive || share
    } else {
        text.starts_with('/')
    };
    // Spelled with `.` and `..` it is the same folder, so the check reads the folders it
    // names: `/./` is the root, `C:/./` the system drive's.
    let bare = folders(&text, separator, drive);
    let system_root = if windows {
        bare.eq_ignore_ascii_case(system_drive.trim_end_matches(separator))
    } else {
        bare.is_empty()
    };
    (absolute && !system_root).then(|| PathBuf::from(text))
}

/// The folders `text` names, lexically, joined with `/`: its empty and `.` parts left out,
/// each `..` taking the folder before it, none before a root's own, a drive's letter on
/// Windows.
fn folders(text: &str, separator: impl Fn(char) -> bool, drive: impl Fn(&str) -> bool) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for part in text.split(separator) {
        match part {
            "" | "." => {}
            ".." if matches!(kept.as_slice(), [first] if drive(first)) => {}
            ".." => {
                kept.pop();
            }
            part => kept.push(part),
        }
    }
    kept.join("/")
}

/// The trees the check walks, Folder's first: the trees of Folder's pattern, `base_folder`
/// or `default_folder` as [`crate::import::destination::folder_pattern`] chooses it, and of
/// `default_folder` ([`tree_root`]), the default folder's left out where Folder's holds it,
/// and Folder's where it lies inside the default folder's. A tree inside another by its
/// name alone, through a symlink to a folder, is kept: the walk of the outer does not
/// follow the symlink, so it never reaches it.
pub fn trees(base_folder: &str, default_folder: &str, places: &Places) -> Vec<PathBuf> {
    match roots(base_folder, default_folder, places) {
        [Some(base), Some(default)] if reaches(&base, &default) => vec![base],
        [Some(base), Some(default)] if reaches(&default, &base) => vec![default],
        [base, default] => base.into_iter().chain(default).collect(),
    }
}

/// The roots [`trees`] chooses among, Folder's and the default folder's ([`tree_root`]),
/// each `None` where it gives no tree, told from their text alone.
pub fn roots(base_folder: &str, default_folder: &str, places: &Places) -> [Option<PathBuf>; 2] {
    let folder = crate::import::destination::folder_pattern(base_folder, default_folder, places);
    [tree_root(folder, places), tree_root(default_folder, places)]
}

/// The trees [`trees`] gives, told from their names alone: one that lies inside the other by
/// name is the outer's, even through a symlink, where [`trees`] keeps both. It reads no
/// folder, so a caller that must not wait on the file system, the card watch on the
/// interface's thread, compares these.
pub fn trees_by_name(base_folder: &str, default_folder: &str, places: &Places) -> Vec<PathBuf> {
    match roots(base_folder, default_folder, places) {
        [Some(base), Some(default)] if default.starts_with(&base) => vec![base],
        [Some(base), Some(default)] if base.starts_with(&default) => vec![default],
        [base, default] => base.into_iter().chain(default).collect(),
    }
}

/// Whether the walk of `outer` reaches `inner`: it lies inside it by name and no folder on
/// the way is a symlink, which the walk does not follow. A folder that is not there is no
/// symlink.
fn reaches(outer: &Path, inner: &Path) -> bool {
    let Ok(rest) = inner.strip_prefix(outer) else {
        return false;
    };
    let mut at = outer.to_owned();
    rest.components().all(|part| {
        at.push(part);
        #[cfg(test)]
        crate::listing::stall::wait(&at);
        !fs::symlink_metadata(&at).is_ok_and(|found| found.file_type().is_symlink())
    })
}

/// A file of the trees that may be a source photo's copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    /// Whether its data is on the disk: a cloud file not on the disk is never
    /// fingerprinted (decision 53).
    pub local: bool,
}

/// What the walk looks for: each source photo's file name and size, by its place in the
/// listing.
#[derive(Debug, Clone, Default)]
pub struct Sought {
    count: usize,
    sizes: HashSet<u64>,
    /// The names alone, so a raw of no name sought, with no sidecar to keep one, is not
    /// measured.
    named: HashSet<String>,
    names: HashMap<(String, u64), Vec<usize>>,
}

impl Sought {
    /// The photos named and measured `photos`, in the listing's order.
    pub fn new<'a>(photos: impl IntoIterator<Item = (&'a str, u64)>) -> Self {
        let mut sought = Sought::default();
        for (at, (name, size)) in photos.into_iter().enumerate() {
            sought.count = at + 1;
            sought.sizes.insert(size);
            sought.named.insert(name.to_owned());
            let key = (name.to_owned(), size);
            sought.names.entry(key).or_default().push(at);
        }
        sought
    }
}

/// The trees `chosen`'s patterns give ([`trees`]) and each sought photo's candidates in
/// them, in the listing's order, in the order the walk found them, the raws of its own name
/// first in each folder: the trees chosen, each asked among the system's mounts, `mounts`
/// ([`crate::volumes::mounts`], a test's own in its place), whether it answers
/// (`answers`), then those that do walked breadth first, on a thread of their own, hidden
/// folders and links left out, on Unix no folder on another device walked into, as the
/// tree's walk; `source` the folder listed and `listed` the folders whose files the
/// source's listing took, whose files are left out. [`Walked::Cancelled`] once `cancel`
/// answers true, returning without waiting for a call into a tree that has not returned,
/// the choice's included; [`Walked::Failed`] where the walk could not start or ended
/// without an answer, a panic. With no photo sought, the trees are chosen and none asked
/// or walked.
pub fn candidates(
    chosen: &crate::import::Trees,
    source: &Path,
    listed: &[PathBuf],
    sought: Sought,
    mounts: fn() -> Option<Vec<Mount>>,
    cancel: &(dyn Fn() -> bool + Sync),
) -> Walked {
    if cancel() {
        return Walked::Cancelled;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (sent, answer) = mpsc::sync_channel(2);
    let reading = {
        let (chosen, stop) = (chosen.clone(), Arc::clone(&stop));
        let (source, listed) = (source.to_owned(), listed.to_vec());
        thread::Builder::new()
            .name("import check".to_owned())
            .spawn(move || {
                let trees = trees(&chosen.base_folder, &chosen.default_folder, &chosen.places);
                let stopped = || stop.load(Ordering::Relaxed);
                // No photo sought, nothing to look for: no tree is asked or walked.
                if sought.count == 0 {
                    let chosen = Chosen {
                        walked: trees,
                        not_answering: Vec::new(),
                    };
                    let _ = sent.send(Answer::Chosen(chosen));
                    let _ = sent.send(Answer::Found(Vec::new()));
                    return;
                }
                let mounts = mounts();
                let mut chosen = Chosen::default();
                for tree in trees {
                    if stopped() {
                        return;
                    }
                    if answers(&tree, mounts.as_deref()) {
                        chosen.walked.push(tree);
                    } else {
                        tracing::warn!("{}: not answering, not checked", tree.display());
                        chosen.not_answering.push(tree);
                    }
                }
                let trees = chosen.walked.clone();
                if sent.send(Answer::Chosen(chosen)).is_err() {
                    return;
                }
                // Compared as the system resolves them, so a source named through a link to
                // a tree still never matches itself: resolved here, so a source on a share
                // that hangs holds this thread alone.
                let canonical =
                    |root: &Path| fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
                let source_root = canonical(&source);
                let skipped: HashSet<PathBuf> = (listed.iter())
                    .map(|folder| source_root.join(folder.strip_prefix(&source).unwrap_or(folder)))
                    .collect();
                let mut found = vec![Vec::new(); sought.count];
                for tree in &trees {
                    let canonical_tree = canonical(tree);
                    let walked = Tree {
                        root: tree,
                        canonical: &canonical_tree,
                        skipped: &skipped,
                        sought: &sought,
                    }
                    .walk(&mut found, &stopped);
                    if !walked {
                        return;
                    }
                }
                let _ = sent.send(Answer::Found(found));
            })
    };
    if let Err(error) = reading {
        tracing::warn!("the check against the destination cannot start: {error}");
        return Walked::Failed(Chosen::default());
    }
    // Dropped, as the call returns whichever way, it tells the thread to stop.
    let _stop = Stop(stop);
    let mut trees = Chosen::default();
    loop {
        if cancel() {
            return Walked::Cancelled;
        }
        match answer.recv_timeout(CANCEL_POLL) {
            Ok(Answer::Chosen(chosen)) => trees = chosen,
            Ok(Answer::Found(found)) => return Walked::Found(trees, found),
            Err(RecvTimeoutError::Timeout) => {}
            // The thread ended without an answer, though it was not told to stop: it
            // panicked.
            Err(RecvTimeoutError::Disconnected) => return Walked::Failed(trees),
        }
    }
}

/// The trees a check chose ([`trees`]), Folder's first, as their asks (`answers`) left
/// them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    /// The trees walked; where no photo was sought, every tree chosen, none of them walked.
    pub walked: Vec<PathBuf>,
    /// The trees that did not answer within the bound, as on a share that hangs: not
    /// walked, so a photo's copy there is not found.
    pub not_answering: Vec<PathBuf>,
}

/// How [`candidates`] ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Walked {
    /// The trees chosen, and each sought photo's candidates, in the listing's order.
    Found(Chosen, Vec<Vec<Candidate>>),
    /// Cancelled: nothing more is to be sent.
    Cancelled,
    /// The walk could not start, or ended without an answer: the trees chosen, none where
    /// they were not.
    Failed(Chosen),
}

/// What the walking thread sends: the trees once chosen and asked, then the candidates.
enum Answer {
    Chosen(Chosen),
    Found(Vec<Vec<Candidate>>),
}

/// Whether the root of `tree` answers as its walk first reads it ([`read`]), asked among
/// `mounts` as a destination is ([`crate::volumes::ask_folder`]): here and now on a mount
/// known to be local, however long it takes; else within the bound, on a thread of its own
/// that a share that hangs holds alone, and false at once where an earlier ask has hung
/// past it. A root that is not there answers, and holds nothing.
fn answers(tree: &Path, mounts: Option<&[Mount]>) -> bool {
    let root = tree.to_owned();
    let read_root = move || {
        let _ = read(&root);
    };
    crate::volumes::ask_folder(tree, mounts, read_root).is_some()
}

/// The entries of `folder`, as the walk reads them. A blocking call that does not return
/// where `folder` is on a share that does not answer.
fn read(folder: &Path) -> io::Result<fs::ReadDir> {
    #[cfg(test)]
    crate::listing::stall::wait(folder);
    fs::read_dir(folder)
}

/// Tells the walking thread to stop as it is dropped.
struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// One tree to walk for candidates.
struct Tree<'a> {
    root: &'a Path,
    /// Its root as the system resolves it, which the folders `skipped` are compared under.
    canonical: &'a Path,
    skipped: &'a HashSet<PathBuf>,
    sought: &'a Sought,
}

impl Tree<'_> {
    /// Walks the tree breadth first, adding each candidate to its photo's in `found`;
    /// false once `stopped` answers true.
    fn walk(&self, found: &mut [Vec<Candidate>], stopped: &dyn Fn() -> bool) -> bool {
        let device = crate::walk::device(self.root);
        let mut queue = VecDeque::from([self.root.to_owned()]);
        while let Some(folder) = queue.pop_front() {
            if stopped() {
                return false;
            }
            #[cfg(test)]
            crash::at(&folder);
            let relative = folder.strip_prefix(self.root).unwrap_or(&folder);
            let own = self.skipped.contains(&self.canonical.join(relative));
            let entries = match read(&folder) {
                Ok(entries) => entries,
                // A tree not there yet holds nothing; a folder that cannot be read, nothing
                // known.
                Err(error) => {
                    tracing::debug!("{}: not checked: {error}", folder.display());
                    continue;
                }
            };
            let mut raws = Vec::new();
            let mut sidecars = HashSet::new();
            for entry in readable(entries) {
                if stopped() {
                    return false;
                }
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                match kind(&entry, &name) {
                    Kind::Folder { link: false } if crate::walk::same_device(&entry, device) => {
                        queue.push_back(folder.join(&name));
                    }
                    // The source's own files are never its copies.
                    Kind::File if own => {}
                    Kind::File if is_raw(&name) => raws.push((name, entry)),
                    Kind::File if name.ends_with(SUFFIX) => {
                        sidecars.insert(name);
                    }
                    Kind::Folder { .. } | Kind::File | Kind::Hidden | Kind::Unreadable => {}
                }
            }
            // A raw's own name is told before any raw's preserved one, so where both copies
            // are identical the one named the same is the candidate first.
            let mut preserved = HashMap::new();
            for (name, entry) in raws {
                self.raw(&folder, &name, &entry, &sidecars, found, &mut preserved);
            }
            for (photo, candidates) in preserved {
                for candidate in candidates {
                    if !found[photo]
                        .iter()
                        .any(|known| known.path == candidate.path)
                    {
                        found[photo].push(candidate);
                    }
                }
            }
        }
        true
    }

    /// Adds the raw `name` of `folder` to the candidates of each sought photo it may be a
    /// copy of: of its size, under the photo's name or the one its `.apxmp`, among
    /// `sidecars`, keeps; those by the name the sidecar keeps go to `preserved`, by photo, for
    /// the caller to add after the folder's own. A raw of no name sought with no sidecar is not
    /// measured, and its sidecar is read only where its size is sought.
    fn raw(
        &self,
        folder: &Path,
        name: &str,
        entry: &fs::DirEntry,
        sidecars: &HashSet<String>,
        found: &mut [Vec<Candidate>],
        preserved: &mut HashMap<usize, Vec<Candidate>>,
    ) {
        let sidecar = format!("{name}{SUFFIX}");
        let with_sidecar = sidecars.contains(&sidecar);
        if !with_sidecar && !self.sought.named.contains(name) {
            return;
        }
        let path = folder.join(name);
        let meta = match entry.metadata() {
            Ok(meta) if meta.file_type().is_symlink() => fs::metadata(&path),
            meta => meta,
        };
        let Ok(meta) = meta else {
            return;
        };
        let size = meta.len();
        if !meta.is_file() || !self.sought.sizes.contains(&size) {
            return;
        }
        let local = crate::listing::is_local(&meta);
        #[cfg(any(test, feature = "testing"))]
        let local = local && !crate::testing::evicted(&path);
        let mut names = vec![name.to_owned()];
        if with_sidecar
            && let Some(preserved) = preserved_name(&folder.join(sidecar))
            && preserved != name
        {
            names.push(preserved);
        }
        for (at, name) in names.into_iter().enumerate() {
            let photos = self.sought.names.get(&(name, size));
            for &photo in photos.into_iter().flatten() {
                let into = if at == 0 {
                    &mut found[photo]
                } else {
                    preserved.entry(photo).or_default()
                };
                if !into.iter().any(|candidate| candidate.path == path) {
                    into.push(Candidate {
                        path: path.clone(),
                        local,
                    });
                }
            }
        }
    }
}

/// The entries of a folder that could be read: one that fails is skipped, so a raw after it
/// is still found, up to [`FAILED_ENTRIES`] failures, where the folder is left as read.
fn readable<T>(entries: impl Iterator<Item = io::Result<T>>) -> impl Iterator<Item = T> {
    let mut failed = 0;
    (entries.inspect(|entry| {
        if let Err(error) = entry {
            tracing::debug!("an entry is not checked: {error}");
        }
    }))
    .take_while(move |entry| {
        failed += usize::from(entry.is_err());
        failed <= FAILED_ENTRIES
    })
    .flatten()
}

/// The camera name the `.apxmp` at `path` keeps, its `xmpMM:PreservedFileName`; none where
/// it holds none or cannot be read.
fn preserved_name(path: &Path) -> Option<String> {
    #[cfg(any(test, feature = "testing"))]
    crate::testing::read(path);
    let xml = fs::read_to_string(path).ok()?;
    // The modified time dates a version 1 file's steps alone, which the name never reads.
    Edits::parse(&xml, 0).ok()?.preserved_file_name()
}

/// A test's hook: the walk panics as it comes to a folder marked here, as a bug would.
#[cfg(test)]
pub(crate) mod crash {
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, PoisonError};

    static MARKED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    /// Makes the walk panic at `folder`.
    pub(crate) fn mark(folder: &Path) {
        (MARKED.lock().unwrap_or_else(PoisonError::into_inner)).push(folder.to_owned());
    }

    /// Panics where `folder` is marked.
    pub(crate) fn at(folder: &Path) {
        let marked = MARKED.lock().unwrap_or_else(PoisonError::into_inner);
        let hit = marked.iter().any(|marked| marked == folder);
        drop(marked);
        assert!(!hit, "a test's crash at {}", folder.display());
    }
}

#[cfg(test)]
mod tests;
