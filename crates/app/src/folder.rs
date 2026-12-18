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

//! The open folder as the app last heard of it (`docs/events.md`, The library's events):
//! the part of the mirror (`mirror.rs`) that folds the session's `Event::Library`. It holds
//! no egui type.
//!
//! - **The number:** every `LibraryEvent` names the `Command::Library` it answers, and the app
//!   keeps the number of its latest open or close ([`FolderState::opening`],
//!   [`FolderState::choosing`], [`FolderState::closing`]); an event naming another is an
//!   earlier command's and dropped.
//! - **The root and the active folder:** a way in (Open Folder…, a dropped folder, a
//!   recent, Open This Folder, the command line) opens a folder that becomes Collections'
//!   root, at the top of its tree, and only it enters the recents ([`Outcome::Opened`]). A
//!   folder chosen in the tree is opened too, the library listing its photos, but the root,
//!   the subfolders listed and the recents stay as they were (`docs/gui.md`, Collections).
//! - **The photos** accumulate from the `Listed` chunks, in the listing's order, until one says
//!   `done`.
//! - **The tree's walk** comes in `Walked` batches after the root's own listing, in the
//!   number of the open that made the session's tree, which an open inside it keeps: each
//!   folder's raw count, and its subfolders where nothing has listed them yet, so the tree
//!   asks for none it has. A walk of an earlier tree is dropped ([`FolderState::counts`]).
//! - **A failure** is `Failed`, or the reading's job ending cancelled (the jobs window's
//!   Cancel): the open is then over, with its reason, or none for a cancel.
//! - **The thumbnails** come one `Thumbnail` at a time, kept by photo and size with the
//!   listing, so they go with the folder; each change raises [`FolderState::generation`],
//!   which the textures made of them compare (`thumbnails.rs`, `docs/gui.md`, Derived
//!   caches).
//! - **Photos alone,** one or several opened together by any route, are [`Folder::Alone`]:
//!   no folder is asked for, and the Browser holds just them ([`FolderState::alone`]).
//!   Each one's rating comes in a `PhotoRating` as the session reads its sidecar, unrated
//!   until then. Their thumbnails come one `PhotoThumbnail` at a time, each naming its
//!   path, kept with them by path and size; other photos opened alone keep those of the
//!   paths still among them, and a folder's opening drops them all; one of a path no
//!   longer among them is dropped.
//! - **A cell's key,** what its thumbnails are kept, asked for and drawn by, is a folder's
//!   photo's name, or a photo alone's path, whole ([`CellKey`], [`FolderState::key`]).
//! - **The order** the Browser shows the photos in is the browser bar's sort
//!   ([`FolderState::sort`], [`sorted`]), worked out again when the sort changes, a chunk
//!   comes or the capture times do (`Taken`, once the listing is done); until they come, a
//!   photo sorts by its file's modified time (`docs/gui.md`, The browser bar). The listing
//!   keeps the folder's own order; the panel draws [`FolderState::order`].

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use apertrust_engine::jobs::{JobEvent, JobId, State};
use apertrust_engine::session::library::{self, DateTime, Photo, Thumbnail};
use apertrust_engine::session::{Event, LibraryEvent, Rating};
use apertrust_ui::components::{Sort, SortKey};

/// What is open.
#[derive(Debug, Default, PartialEq)]
pub enum Folder {
    /// Nothing: no folder asked for, or it was closed.
    #[default]
    None,
    /// Asked for, and nothing heard of it yet.
    Opening { path: PathBuf },
    /// Listed, or being listed.
    Open(Listing),
    /// It could not be opened, or its reading was cancelled (`reason` none).
    Failed {
        path: PathBuf,
        reason: Option<String>,
    },
    /// One photo, opened by any route (`docs/library.md`, One photo), or several opened
    /// together, from any folders: no folder listed, the Browser holding just them.
    Alone {
        /// The photos' paths, absolute, in the order opened, each once.
        paths: Vec<PathBuf>,
        /// Their cells, in the same order: each one's name, its edit state as the session
        /// reports it, and its rating as the session reads it (`PhotoRating`). Nothing else
        /// is read of them, so their size is 0 and their modified time none.
        photos: Vec<Photo>,
        /// The active one among them, whose folder Open This Folder opens: the first, then
        /// the latest of them opened ([`FolderState::locate`]).
        active: usize,
        /// The thumbnails that have come, by path and size, as a listing keeps its own.
        thumbnails: HashMap<(PathBuf, u32), Kept>,
    },
}

/// What a cell's thumbnails are kept, asked for and drawn by: a folder's photo by its
/// name, a photo alone by its path, whole, so two paths never share one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CellKey {
    Name(String),
    Path(PathBuf),
}

/// An open folder.
#[derive(Debug, PartialEq)]
pub struct Listing {
    /// The folder's own name.
    pub name: String,
    /// Its path, as it was asked for.
    pub path: PathBuf,
    /// The camera card it is on, by its name, which opens it view-only (decision 85).
    pub card: Option<String>,
    /// Its subfolders, as the file browser sorts them.
    pub subfolders: Vec<String>,
    /// The photos so far, in the listing's order.
    pub photos: Vec<Photo>,
    /// Whether the last chunk has come.
    pub done: bool,
    /// When each photo was taken, in the listing's order, once the reading has read them.
    pub taken: Option<Vec<Option<DateTime>>>,
    /// The thumbnails that have come, by photo and size: each picture, or `None` where the
    /// photo has none, with the [`FolderState::generation`] it came at.
    pub thumbnails: HashMap<(String, u32), Kept>,
}

/// A thumbnail as the mirror keeps it.
#[derive(Debug, PartialEq)]
pub struct Kept {
    pub image: Option<Thumbnail>,
    /// The generation it came at, which a texture made of it remembers.
    pub generation: u64,
}

impl Listing {
    /// The position of the photo at `path` in the folder, if it is one of its photos.
    pub fn position(&self, path: &Path) -> Option<usize> {
        let name = path.file_name()?;
        let parent = std::path::absolute(path.parent()?).ok()?;
        let mine = std::path::absolute(&self.path).ok()?;
        if parent != mine {
            return None;
        }
        self.photos
            .iter()
            .position(|photo| std::ffi::OsStr::new(&photo.name) == name)
    }
}

/// What a library event turned out to say, for the app to act on once.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The folder at this path opened: it goes to the recent folders.
    Opened(PathBuf),
    /// The folder at this path could not be opened, for this reason.
    Failed { path: PathBuf, reason: String },
}

/// The folder, and what is needed to tell its events from an earlier open's.
#[derive(Debug, Default)]
pub struct FolderState {
    pub folder: Folder,
    /// The number of the latest `Command::Library` the app sent.
    latest: u64,
    /// The job reading that command's folder, once the session has said so.
    job: Option<JobId>,
    /// Where the photo open is in the listing, found when the photo or the listing changes
    /// ([`FolderState::locate`]) and not scanned for each frame.
    active: Option<usize>,
    /// Raised whenever the folder or its thumbnails change.
    generation: u64,
    /// The browser bar's sort, which [`FolderState::order`] follows.
    sort: Option<Sort>,
    /// The listing's photos in the sort's order, by their place in the listing.
    order: Vec<usize>,
    /// Each photo's place in [`FolderState::order`], by its place in the listing.
    place: Vec<usize>,
    /// The subfolders of the folders in the root's tree, by path, as the library listed them:
    /// the root's and each chosen folder's with their opens (`LibraryEvent::Subfolders`), the
    /// others' as Collections' tree asked (`LibraryEvent::SubfoldersOf`).
    inside: HashMap<PathBuf, Result<Vec<String>, String>>,
    /// The folders inside it whose subfolders were asked for, so each is asked once an open.
    asked: HashSet<PathBuf>,
    /// Collections' root: the folder a way in opened, at the top of the tree, which a
    /// folder chosen in the tree keeps; none with nothing open, and once a way in failed.
    root: Option<PathBuf>,
    /// The session's tree, whose walk the counts come from: the first folder opened, kept
    /// while each later open lies inside it, as the session keeps it; none once closed.
    tree: Option<PathBuf>,
    /// The number of the open that made [`FolderState::tree`] the session's, whose walk's
    /// batches are taken in.
    walk: u64,
    /// The raws in each folder of the tree, by path: a folder's from its own listing once
    /// every photo is listed, the others' as the tree's walk counted them.
    counts: HashMap<PathBuf, usize>,
    /// The folders listed since the walk began, their subfolders or their photos, which
    /// are fresher than what the walk says of them: it leaves them.
    listed: HashSet<PathBuf>,
    /// Photo listings completed since the walk began, fresher than its counts.
    counted: HashSet<PathBuf>,
    /// Whether the latest open is a way in, which set the root, rather than a folder chosen
    /// in the tree.
    way_in: bool,
}

impl FolderState {
    /// The folder at `path` is asked for by the command numbered `number`, a way in: it is
    /// the root from now on, and what was listed of the tree before is dropped.
    pub fn opening(&mut self, path: PathBuf, number: u64) {
        self.root = Some(path.clone());
        self.way_in = true;
        self.ask(path, number);
    }

    /// The folder at `path`, the root or one inside its tree, is chosen in Collections'
    /// tree and asked for by the command numbered `number`: the Browser shows its photos,
    /// and the root and the subfolders listed stay. Those asked for are asked again, since
    /// the open cancels their listing.
    pub fn choosing(&mut self, path: PathBuf, number: u64) {
        if self.root.is_none() {
            self.opening(path, number);
        } else {
            self.way_in = false;
            self.ask(path, number);
        }
    }

    /// The folder at `path` is asked for by the command numbered `number`. Outside the
    /// session's tree it becomes the tree, as the session makes it, whose walk comes in that
    /// number: what was listed and counted of the tree before is dropped. The tree's root
    /// opened again is walked again, in that number, what it says replacing what is known;
    /// a folder inside the tree keeps the tree and what is known of it.
    fn ask(&mut self, path: PathBuf, number: u64) {
        let kept = self
            .tree
            .as_deref()
            .is_some_and(|tree| library::inside(tree, &path));
        if !kept {
            self.tree = Some(path.clone());
            self.inside.clear();
            self.counts.clear();
        }
        if !kept || self.tree.as_deref() == Some(path.as_path()) {
            self.walk = number;
            self.listed.clear();
            self.counted.clear();
        }
        self.latest = number;
        self.job = None;
        self.folder = Folder::Opening { path };
        self.asked.clear();
        self.generation += 1;
        self.reorder();
    }

    /// The photos at `paths`, absolute, are opened alone, together, the first active
    /// (`docs/library.md`, One photo), by the library command numbered `number`, which
    /// closes what was open as [`FolderState::closing`] does: nothing is listed, and the
    /// Browser holds just them, each once, in the order given, until a folder opens. The
    /// thumbnails of photos alone before that are among them still are kept, as their
    /// thumbnails from now on come in `number`.
    pub fn alone(&mut self, number: u64, paths: Vec<PathBuf>) {
        let mut unique: Vec<PathBuf> = Vec::with_capacity(paths.len());
        for path in paths {
            if !unique.contains(&path) {
                unique.push(path);
            }
        }
        let cell = |path: &PathBuf| Photo {
            name: crate::format::file_name(path),
            size: 0,
            modified: None,
            edit: library::EditState::None,
            rating: Default::default(),
            fields: Default::default(),
        };
        let photos = unique.iter().map(cell).collect();
        let before = std::mem::take(&mut self.folder);
        self.closing(number);
        let mut thumbnails = match before {
            Folder::Alone { thumbnails, .. } => thumbnails,
            _ => HashMap::new(),
        };
        thumbnails.retain(|(path, _), _| unique.contains(path));
        self.job = None;
        self.active = None;
        self.folder = Folder::Alone {
            paths: unique,
            photos,
            active: 0,
            thumbnails,
        };
        self.generation += 1;
        self.reorder();
    }

    /// The active one of the photos alone, and its folder, which Open This Folder opens;
    /// none in any other mode.
    pub fn alone_active(&self) -> Option<(&Path, &Path)> {
        alone_active(&self.folder)
    }

    /// The paths of the photos alone, in the order opened; none in any other mode.
    pub fn alone_paths(&self) -> &[PathBuf] {
        match &self.folder {
            Folder::Alone { paths, .. } => paths,
            _ => &[],
        }
    }

    /// The folder is closed by the command numbered `number`: nothing is open at once, and
    /// the events of the reading it stops are dropped.
    pub fn closing(&mut self, number: u64) {
        self.latest = number;
        self.job = None;
        self.folder = Folder::None;
        self.root = None;
        self.tree = None;
        self.counts.clear();
        self.listed.clear();
        self.counted.clear();
        self.generation += 1;
        self.reorder();
    }

    /// The number of the latest open or close, which the folder's thumbnails belong to.
    pub fn latest(&self) -> u64 {
        self.latest
    }

    /// Raised whenever the folder or its thumbnails change: a cache made of them, the
    /// thumbnails' textures, is current while it holds the same.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The thumbnails that have come of the open folder's photos, or of the photos alone,
    /// each with its cell's key ([`FolderState::key`]) and size.
    pub fn thumbnails(&self) -> impl Iterator<Item = (CellKey, u32, &Kept)> {
        let (names, paths) = match &self.folder {
            Folder::Open(listing) => (Some(&listing.thumbnails), None),
            Folder::Alone { thumbnails, .. } => (None, Some(thumbnails)),
            _ => (None, None),
        };
        let names = (names.into_iter().flatten())
            .map(|((name, size), kept)| (CellKey::Name(name.clone()), *size, kept));
        let paths = (paths.into_iter().flatten())
            .map(|((path, size), kept)| (CellKey::Path(path.clone()), *size, kept));
        names.chain(paths)
    }

    /// The thumbnail at `size` of the photo whose cell's key is `key`, if it has come:
    /// `Some(None)` where it has none.
    pub fn thumbnail(&self, key: &CellKey, size: u32) -> Option<&Kept> {
        match (&self.folder, key) {
            (Folder::Open(listing), CellKey::Name(name)) => {
                listing.thumbnails.get(&(name.clone(), size))
            }
            (Folder::Alone { thumbnails, .. }, CellKey::Path(path)) => {
                thumbnails.get(&(path.clone(), size))
            }
            _ => None,
        }
    }

    /// The key of the photo at `i` in the listing, which its thumbnails are kept, asked for
    /// and drawn by: a folder's photo's name, a photo alone's path.
    pub fn key(&self, i: usize) -> CellKey {
        match &self.folder {
            Folder::Alone { paths, .. } => CellKey::Path(paths[i].clone()),
            _ => CellKey::Name(self.photos()[i].name.clone()),
        }
    }

    /// The largest thumbnail that has come of the raw at `path`, if it is one of the open
    /// folder's photos or of the photos alone: what the Viewer shows at once as it
    /// opens (decision 77).
    pub fn largest_thumbnail(&self, path: &Path) -> Option<&Thumbnail> {
        let key = match &self.folder {
            Folder::Open(listing) => {
                listing.position(path)?;
                CellKey::Name(path.file_name()?.to_str()?.to_owned())
            }
            Folder::Alone { paths, .. } => {
                CellKey::Path(paths.iter().find(|alone| same(alone, path))?.clone())
            }
            _ => return None,
        };
        (self.thumbnails())
            .filter(|(photo, _, _)| *photo == key)
            .filter_map(|(_, size, kept)| Some((size, kept.image.as_ref()?)))
            .max_by_key(|(size, _)| *size)
            .map(|(_, image)| image)
    }

    /// The photo open, where it is in the listing.
    pub fn active(&self) -> Option<usize> {
        // Only a folder that is open, or a photo alone, has cells.
        self.active
            .filter(|_| matches!(self.folder, Folder::Open(_) | Folder::Alone { .. }))
    }

    /// The camera card the open folder is on, by its name, which opens it and every photo
    /// of it view-only (decision 85); none for photos opened alone, each of which the
    /// session tells as it opens.
    pub fn card(&self) -> Option<&str> {
        match &self.folder {
            Folder::Open(listing) => listing.card.as_deref(),
            _ => None,
        }
    }

    /// The photos the Browser holds, in the listing's order: the open folder's, or the
    /// photo alone.
    pub fn photos(&self) -> &[Photo] {
        match &self.folder {
            Folder::Open(listing) => &listing.photos,
            Folder::Alone { photos, .. } => photos,
            _ => &[],
        }
    }

    /// The Browser's active cell: the photo open, where it is in the order.
    pub fn active_shown(&self) -> Option<usize> {
        self.active().and_then(|i| self.place.get(i).copied())
    }

    /// The listing's photos as the Browser shows them: each one's place in the listing,
    /// in the sort's order.
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Sorts the photos by `sort` from now on, at once where it changes.
    pub fn sort(&mut self, sort: Sort) {
        if self.sort != Some(sort) {
            self.sort = Some(sort);
            self.reorder();
        }
    }

    /// The photo at `path`, open, `editable` or for viewing only, has an edit or none now,
    /// as the session reports its values: its place in the listing says so, and the Edited
    /// sort moves it, without a new reading of the folder. An edit a newer Apertrust wrote
    /// stays as the reading found it, and so does a sidecar that could not be read while the
    /// photo is open for viewing only; once it opens editable, its history repaired as
    /// Discard History repairs it, its values say.
    pub fn edited(&mut self, path: &Path, edited: bool, editable: bool) {
        let Some(photo) = self.photo_mut(path) else {
            return;
        };
        let now = if edited {
            library::EditState::Edited
        } else {
            library::EditState::None
        };
        let follows = match photo.edit {
            library::EditState::None | library::EditState::Edited => true,
            library::EditState::Unreadable(_) => editable,
            library::EditState::ViewOnly(_) => false,
        };
        if follows && photo.edit != now {
            photo.edit = now;
            self.reorder();
        }
    }

    /// The photo at `path`, of the folder's listing or the photos alone.
    fn photo_mut(&mut self, path: &Path) -> Option<&mut Photo> {
        match &mut self.folder {
            Folder::Open(listing) => listing.position(path).map(|i| &mut listing.photos[i]),
            Folder::Alone { paths, photos, .. } => {
                let at = paths.iter().position(|alone| same(alone, path));
                at.map(|i| &mut photos[i])
            }
            _ => None,
        }
    }

    /// The photo at `path` is rated `rating` now, as the session's `Rated` says (decision
    /// 110), or a photo alone's `PhotoRating` as its sidecar was read: its cell shows it
    /// and, in a folder, the Rating sort moves it; photos alone keep the order opened.
    pub fn rated(&mut self, path: &Path, rating: Rating) {
        if let Some(photo) = self.photo_mut(path)
            && photo.rating != rating
        {
            photo.rating = rating;
            self.generation += 1;
            self.reorder();
        }
    }

    /// Works the order out again, from the listing as it stands.
    fn reorder(&mut self) {
        let sort = self.sort.unwrap_or(Sort {
            key: SortKey::CaptureTime,
            descending: false,
        });
        self.order = match &self.folder {
            Folder::Open(listing) => sorted(&listing.photos, listing.taken.as_deref(), sort),
            Folder::Alone { photos, .. } => (0..photos.len()).collect(),
            _ => Vec::new(),
        };
        self.place = vec![0; self.order.len()];
        for (at, &photo) in self.order.iter().enumerate() {
            self.place[photo] = at;
        }
    }

    /// Finds `photo`, the photo open, in the listing again, for [`FolderState::active`]: to
    /// be called when the photo or the listing changes, which is when its place can. One of
    /// the photos alone becomes their active one, which stays while none of them is open.
    pub fn locate(&mut self, photo: Option<&Path>) {
        self.active = match (&mut self.folder, photo) {
            (Folder::Open(listing), Some(photo)) => listing.position(photo),
            (Folder::Alone { paths, active, .. }, Some(photo)) => {
                let at = paths.iter().position(|alone| same(alone, photo));
                *active = at.unwrap_or(*active);
                at
            }
            _ => None,
        };
    }

    /// Whether the subfolders of `folder`, inside the root's tree, are to be asked for:
    /// neither listed nor asked yet, the active folder's coming with its own open. Marks
    /// them asked. Asked whenever there is a root, so the tree is still listed after a
    /// folder chosen in it failed, which the session serves as it does any.
    pub fn ask_inside(&mut self, folder: &Path) -> bool {
        if self.root.is_none() {
            return false;
        }
        let listed = self.shown() == Some(folder) || self.inside.contains_key(folder);
        !listed && self.asked.insert(folder.to_owned())
    }

    /// The subfolders of folders inside the open one as the library listed them, by path,
    /// or why it could not.
    pub fn inside(&self) -> &HashMap<PathBuf, Result<Vec<String>, String>> {
        &self.inside
    }

    /// Try Again: what the library said of `folder`'s subfolders is forgotten, so the tree
    /// asks for them again.
    pub fn forget_inside(&mut self, folder: &Path) {
        self.inside.remove(folder);
        self.asked.remove(folder);
    }

    /// Collections' root, at the top of its tree: the folder a way in opened, while it is
    /// being read, open, or a folder chosen in its tree is.
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// The root's photo count, once a listing of it has given every photo or the walk has
    /// counted it.
    #[cfg(test)]
    pub fn root_count(&self) -> Option<usize> {
        self.root
            .as_ref()
            .and_then(|root| self.counts.get(root).copied())
    }

    /// The raws in each folder of the tree as far as they are known, by path: the root's
    /// from its listing, the rest as the walk has reached them.
    pub fn counts(&self) -> &HashMap<PathBuf, usize> {
        &self.counts
    }

    /// The folder shown, the active folder, whose photos the Browser shows: the open one,
    /// or the one being opened; none for a photo alone, whose folder is not listed.
    pub fn shown(&self) -> Option<&Path> {
        match &self.folder {
            Folder::Open(listing) => Some(&listing.path),
            Folder::Opening { path } => Some(path),
            Folder::None | Folder::Failed { .. } | Folder::Alone { .. } => None,
        }
    }

    /// Takes in `event`, if it is the folder's: a `Library` event of the latest command, or
    /// the job that command started. Returns what the app is to do about it, if anything.
    pub fn apply(&mut self, event: &Event) -> Option<Outcome> {
        match event {
            Event::Library(LibraryEvent::Walked { open, folders, .. }) => {
                if self.tree.is_some() && *open == self.walk {
                    self.walked(folders);
                }
                None
            }
            Event::Library(event) if event.open() == self.latest => self.library(event),
            Event::Job { event, command } => {
                self.job_event(event, *command);
                None
            }
            Event::Rated { photo, rating } => {
                self.rated(photo, *rating);
                None
            }
            _ => None,
        }
    }

    fn library(&mut self, event: &LibraryEvent) -> Option<Outcome> {
        // What follows changes the folder, all but its subfolders and photos, a photo alone's
        // rating raising the generation itself where it changes.
        if !matches!(
            event,
            LibraryEvent::Subfolders { .. }
                | LibraryEvent::SubfoldersOf { .. }
                | LibraryEvent::Listed { .. }
                | LibraryEvent::PhotoRating { .. }
        ) {
            self.generation += 1;
        }
        match event {
            LibraryEvent::Opened {
                name, folder, card, ..
            } => {
                self.folder = Folder::Open(Listing {
                    name: name.clone(),
                    path: folder.clone(),
                    card: card.clone(),
                    subfolders: Vec::new(),
                    photos: Vec::new(),
                    done: false,
                    taken: None,
                    thumbnails: HashMap::new(),
                });
                self.reorder();
                self.way_in.then(|| Outcome::Opened(folder.clone()))
            }
            LibraryEvent::Subfolders { names, .. } => {
                if let Folder::Open(listing) = &mut self.folder {
                    listing.subfolders = names.clone();
                    let listed = Ok(names.clone());
                    self.inside.insert(listing.path.clone(), listed);
                    self.listed.insert(listing.path.clone());
                }
                None
            }
            LibraryEvent::SubfoldersOf {
                folder,
                names,
                unreadable,
                ..
            } => {
                let listed = match unreadable {
                    Some(why) => Err(why.clone()),
                    None => Ok(names.clone()),
                };
                self.inside.insert(folder.clone(), listed);
                self.listed.insert(folder.clone());
                None
            }
            LibraryEvent::Listed { photos, done, .. } => {
                if let Folder::Open(listing) = &mut self.folder {
                    listing.photos.extend(photos.iter().cloned());
                    listing.done |= *done;
                    // Every folder of the tree listed whole has its count, fresher than the
                    // walk's.
                    let in_tree = (self.tree.as_deref())
                        .is_some_and(|tree| library::inside(tree, &listing.path));
                    if *done && in_tree {
                        self.counts
                            .insert(listing.path.clone(), listing.photos.len());
                        self.listed.insert(listing.path.clone());
                        self.counted.insert(listing.path.clone());
                    }
                    self.reorder();
                }
                None
            }
            // The times come once, for every photo listed; the panel is sorted by them once.
            LibraryEvent::Taken { times, .. } => {
                if let Folder::Open(listing) = &mut self.folder
                    && times.len() == listing.photos.len()
                {
                    listing.taken = Some(times.clone());
                    self.reorder();
                }
                None
            }
            LibraryEvent::Failed { reason, .. } => {
                let Folder::Opening { path } = &self.folder else {
                    return None;
                };
                let path = path.clone();
                self.folder = Folder::Failed {
                    path: path.clone(),
                    reason: Some(reason.clone()),
                };
                self.unroot();
                self.reorder();
                // A folder chosen in the tree that failed is no recent's to mark.
                self.way_in.then(|| Outcome::Failed {
                    path,
                    reason: reason.clone(),
                })
            }
            // Photos opened alone once the folder was closed stay.
            LibraryEvent::Closed { .. } => {
                if !matches!(self.folder, Folder::Alone { .. }) {
                    self.folder = Folder::None;
                    self.reorder();
                }
                None
            }
            LibraryEvent::Thumbnail {
                photo, size, image, ..
            } => {
                if let Folder::Open(listing) = &mut self.folder {
                    let kept = Kept {
                        image: image.clone(),
                        generation: self.generation,
                    };
                    listing.thumbnails.insert((photo.clone(), *size), kept);
                }
                None
            }
            // One of a photo no longer among those alone is an earlier set's.
            LibraryEvent::PhotoThumbnail {
                path, size, image, ..
            } => {
                if let Folder::Alone {
                    paths, thumbnails, ..
                } = &mut self.folder
                    && paths.contains(path)
                {
                    let kept = Kept {
                        image: image.clone(),
                        generation: self.generation,
                    };
                    thumbnails.insert((path.clone(), *size), kept);
                }
                None
            }
            // A photo alone's rating as its sidecar was read, as a listing's chunk carries a
            // folder's photos'.
            LibraryEvent::PhotoRating { path, rating, .. } => {
                self.rated(path, *rating);
                None
            }
            // Taken in by `apply`, by the tree's number.
            LibraryEvent::Walked { .. } => None,
            // Import's, numbered by its own commands, never the folder's.
            LibraryEvent::SourceListed { .. }
            | LibraryEvent::SourceTaken { .. }
            | LibraryEvent::SourceFailed { .. }
            | LibraryEvent::SourceChecked { .. }
            | LibraryEvent::Volumes { .. }
            | LibraryEvent::ImportPreview { .. }
            | LibraryEvent::Imported { .. } => None,
            // The cards coming in, which the mirror keeps for Import…'s mark.
            LibraryEvent::CardIn { .. } | LibraryEvent::CardOut { .. } => None,
            // Get Sample Photos…'s, numbered by its own command.
            LibraryEvent::SamplesRelease { .. }
            | LibraryEvent::SamplesGot { .. }
            | LibraryEvent::SamplesFailed { .. } => None,
        }
    }

    /// Takes in a batch of the tree's walk: each folder's raw count and its subfolders, so
    /// the tree asks for none it has, but for a folder listed since the walk began, whose
    /// own listing is fresher; a folder the walk could not read keeps no count, and its
    /// tree row offers to try again.
    fn walked(&mut self, folders: &[library::WalkedFolder]) {
        for walked in folders {
            if walked.unreadable.is_none() && !self.counted.contains(&walked.folder) {
                self.counts.insert(walked.folder.clone(), walked.raws);
            }
            if self.listed.contains(&walked.folder) {
                continue;
            }
            let listed = match &walked.unreadable {
                Some(why) => Err(why.clone()),
                None => Ok(walked.subfolders.clone()),
            };
            self.inside.insert(walked.folder.clone(), listed);
        }
    }

    /// A way in that failed or was cancelled leaves no root: nothing is open. A folder chosen
    /// in the tree that failed leaves the tree as it was.
    fn unroot(&mut self) {
        if self.way_in {
            self.root = None;
        }
    }

    /// The reading's job: noted when it is added for the latest command, and, ending
    /// cancelled before the folder is all listed, as the jobs window's Cancel does, the open
    /// is over.
    fn job_event(&mut self, event: &JobEvent, command: Option<u64>) {
        match event {
            JobEvent::Added { job, kind, .. } if *kind == "folder" => {
                if command == Some(self.latest) {
                    self.job = Some(*job);
                }
            }
            JobEvent::Ended { job, state, .. }
                if self.job == Some(*job) && *state == State::Cancelled =>
            {
                self.job = None;
                let path = match &self.folder {
                    Folder::Opening { path } => path.clone(),
                    Folder::Open(listing) if !listing.done => listing.path.clone(),
                    _ => return,
                };
                self.folder = Folder::Failed { path, reason: None };
                self.unroot();
                self.generation += 1;
                self.reorder();
            }
            _ => {}
        }
    }
}

/// The active one of `folder`'s photos alone, and its folder; none in any other mode.
pub fn alone_active(folder: &Folder) -> Option<(&Path, &Path)> {
    let Folder::Alone { paths, active, .. } = folder else {
        return None;
    };
    let photo = paths.get(*active)?;
    Some((photo, photo.parent()?))
}

/// Whether `alone`, an absolute path, is the photo at `photo`, which may be relative.
pub(crate) fn same(alone: &Path, photo: &Path) -> bool {
    std::path::absolute(photo).is_ok_and(|photo| photo == alone)
}

/// The photos' order by `sort`, each by its place in `photos`; `taken`, the photos' capture
/// times once they are known, else their files' modified times stand in (`docs/gui.md`, The
/// browser bar). Descending reverses the key, never the ties: photos equal by it stay in
/// shooting order, then the file browser's order of their names, and photos with no time
/// come last whichever way. Rating puts rejected photos first, then those with no stars,
/// then one to five (decision 110).
pub fn sorted(photos: &[Photo], taken: Option<&[Option<DateTime>]>, sort: Sort) -> Vec<usize> {
    let when: Vec<Option<u128>> = match taken {
        Some(times) => times.iter().map(|time| time.map(clock)).collect(),
        None => photos
            .iter()
            .map(|photo| {
                let since = photo.modified?.duration_since(UNIX_EPOCH).ok()?;
                Some(since.as_nanos())
            })
            .collect(),
    };
    let edited = |photo: &Photo| {
        matches!(
            photo.edit,
            library::EditState::Edited | library::EditState::ViewOnly(_)
        )
    };
    // Earlier first, and no time after any.
    let by_time = |a: usize, b: usize| match (when[a], when[b]) {
        (Some(a), Some(b)) => a.cmp(&b),
        (a, b) => b.is_some().cmp(&a.is_some()),
    };
    let direction = |order: Ordering| {
        if sort.descending {
            order.reverse()
        } else {
            order
        }
    };
    // Rejected, then no stars, then one to five.
    let rank = |photo: &Photo| match photo.rating {
        Rating { rejected: true, .. } => 0,
        Rating { stars, .. } => 1 + stars,
    };
    let mut order: Vec<usize> = (0..photos.len()).collect();
    order.sort_by(|&a, &b| {
        let (pa, pb) = (&photos[a], &photos[b]);
        let key = match sort.key {
            SortKey::CaptureTime => match (when[a], when[b]) {
                (Some(ta), Some(tb)) => direction(ta.cmp(&tb)),
                _ => Ordering::Equal,
            },
            SortKey::FileName => direction(library::browser_order(&pa.name, &pb.name)),
            SortKey::Edited => direction(edited(pa).cmp(&edited(pb))),
            SortKey::Rating => direction(rank(pa).cmp(&rank(pb))),
        };
        key.then_with(|| by_time(a, b))
            .then_with(|| library::browser_order(&pa.name, &pb.name))
    });
    order
}

/// The camera's clock as one number that orders as the time does.
fn clock(time: DateTime) -> u128 {
    let parts = [
        u128::from(time.year),
        u128::from(time.month),
        u128::from(time.day),
        u128::from(time.hour),
        u128::from(time.minute),
        u128::from(time.second),
    ];
    let seconds = parts
        .iter()
        .zip([10_000, 100, 100, 100, 100, 100])
        .fold(0, |n, (part, base)| n * base + part);
    seconds * 1000 + u128::from(time.millisecond)
}

/// What a photo's edit says, for its cell's marks; any photo of a folder on a camera card,
/// `card`, is the card's (decision 85).
pub fn status(
    edit: &library::EditState,
    card: bool,
) -> Option<apertrust_ui::components::CellStatus<'_>> {
    use apertrust_ui::components::CellStatus;
    match edit {
        _ if card => Some(CellStatus::Card),
        library::EditState::ViewOnly(_) => Some(CellStatus::ViewOnly),
        library::EditState::Unreadable(reason) => Some(CellStatus::Unreadable(reason)),
        library::EditState::None | library::EditState::Edited => None,
    }
}

#[cfg(test)]
mod tests;
