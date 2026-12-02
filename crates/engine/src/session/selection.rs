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

//! The selection in the session (decision 37; `docs/gui.md`, Selection and the active
//! photo): a set of the collection's photos which holds the active photo whenever there is
//! one, the session's rather than a client's, so a script or an assistant reads and sets it
//! with the same commands as the app.
//!
//! - **The collection** is the folder open, as its reading lists it: the session follows
//!   the reading's `Listed` chunks and its failure ([`super::Inbox::Listing`]). Or it is the
//!   photos opened alone, as a client names them (`Source::Photos`), in its order, their
//!   edit states read by a job of their own ([`super::Inbox::Classified`]). With neither,
//!   the collection is empty.
//! - **The active photo** is the photo open or opening. Opening one outside the selection
//!   selects it alone; opening a selected one keeps the selection. A command whose result
//!   leaves the active photo out closes it, as [`super::Command::Close`] does, so the
//!   selection holds it whenever there is one: a client that knows its sort makes the
//!   nearest selected photo active next, as the Browser's Ctrl-click does.
//! - **A folder listed again,** opened anew while it is open, keeps the selection by
//!   photo, the photos gone from it dropped once its listing is done; another folder, or
//!   none, keeps the active photo alone.
//! - **The sort** is a client's until the protocol carries it (`docs/gui.md`, The browser
//!   bar), so a range comes with the client's order of the collection
//!   ([`SelectionCommand::Range`]).
//! - **One earlier selection,** its photos and its active photo as they stood just before
//!   the last change of the photos selected, by a [`SelectionCommand`] or an open selecting
//!   a photo alone, which [`SelectionCommand::Previous`] puts back (decision 90): view state,
//!   never a history step nor saved, cleared as another folder or collection opens or it
//!   closes.
//! - **One fact,** [`super::Event::Selection`], once a turn where the selection, the
//!   active photo or whether there is an earlier selection changed (decision 59).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use serde::{Deserialize, Serialize};

use super::library::{EditState, Shot};
use super::summary::Known;
use super::{Engine, Event, LibraryEvent, SessionError};
use apertrust_library::fields::Fields;

/// A photo opened alone as its job read it: its path, its edit's state and its fields.
pub(crate) type Classified = (PathBuf, EditState, Arc<Fields>);

/// What a client asks of the selection (decision 37). Each names photos by their paths:
/// one named by `Set`, `Add` or `Range`'s `to` must be one of the collection's, the folder
/// open's as listed so far, or the active photo, else the command is refused, as
/// [`SessionError::NotInCollection`], and changes nothing; any other photo `Remove` or
/// `Range`'s `order` names is passed over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum SelectionCommand {
    /// These photos in place of the selection; the active photo closes unless it is among
    /// them.
    Set(Vec<PathBuf>),
    /// Adds a photo to the selection; one selected already, nothing.
    Add(PathBuf),
    /// Takes a photo out of the selection, the active photo closing should it be that one;
    /// one not selected, nothing.
    Remove(PathBuf),
    /// The photos from the active photo to `to`, as `order`, the client's sort of the
    /// collection, lists them, in place of the selection, as a Shift-click selects them:
    /// the active photo stays. With no active photo, or one `order` lacks, `to` alone with
    /// it; a photo of `order` not in the collection is passed over.
    Range { to: PathBuf, order: Vec<PathBuf> },
    /// Every photo of the collection, the active photo staying.
    All,
    /// None: the active photo closes (`docs/gui.md`, The pointer: Select None leaves no
    /// active photo).
    Clear,
    /// The photos of the collection not selected, in place of the selection: the active
    /// photo, selected before, closes.
    Invert,
    /// The photos of the collection with no edit, in place of the selection, by the edit
    /// state the Browser's pencil and its Edited sort read: the reading's, the open photo's
    /// as its edit stands, a change earlier in the batch included. One open for viewing
    /// only, one a newer Apertrust wrote, or one whose sidecar cannot be read, counts as
    /// edited. The active photo closes unless it is among them.
    Unedited,
    /// The selection as it stood just before its last change, its photos and its active
    /// photo, which opens as [`super::Command::Open`] opens one where it is not the photo
    /// open; the selection it replaces becomes the earlier one, so a second goes forward
    /// again. A photo no longer in the collection is left out, and where the active photo
    /// is, the nearest of those put back in the listing's order is active, the later of
    /// two as near, or none. With no earlier selection, refused, as
    /// [`SessionError::NoPreviousSelection`], changing nothing.
    Previous,
}

/// The selection and the active photo, the whole of [`super::Fact::Selection`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    /// The photos selected: the collection's in the listing's order, each its folder's
    /// path as opened joined with its name, then the active photo where it is not one of
    /// them.
    pub photos: Vec<PathBuf>,
    /// The photo open or opening, as [`super::Command::Open`] named it.
    pub active: Option<PathBuf>,
    /// Whether there is an earlier selection [`SelectionCommand::Previous`] goes back to.
    pub previous: bool,
    /// How many commands had been applied: every one [`super::Session::send`] numbered up
    /// to this.
    pub through: u64,
}

/// What a [`SelectionCommand`] does to the active photo.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Active {
    Stays,
    /// Left out of the selection, it closes.
    Closes,
    /// Another photo, the one named, opens: Previous's.
    Opens(PathBuf),
}

/// The selection as the engine thread keeps it.
#[derive(Debug, Default)]
pub(super) struct State {
    /// The folder open, none with no folder.
    folder: Option<Folder>,
    /// The photos selected, by their absolute paths ([`key`]): the collection's, and the
    /// active photo; any other is dropped as the selection is told.
    selected: HashSet<PathBuf>,
    /// The selection as it stood just before the last change of the photos selected, or
    /// none: before any, and once another folder or collection opens or it closes.
    earlier: Option<Earlier>,
    /// The photos, the active photo and whether there is an earlier selection, as the last
    /// fact told them, or none told yet.
    told: (Vec<PathBuf>, Option<PathBuf>, bool),
    /// The open photo, by its absolute path, and whether its values last said it is
    /// edited: what `Unedited` reads of it while it is open, over its listed state, which
    /// stays as its sidecar holds it; none once it closes or another opens.
    live: Option<(PathBuf, bool)>,
    /// Whether the photos selected or the folder's listing changed since the last fact, which
    /// is worked out again only then, or when the active photo changes.
    changed: bool,
    /// Whether a `Previous` was taken since the last fact, which is then told though it
    /// tells what the last did, so a client waiting for its answer gets one: the earlier
    /// selection put back may be the selection as it stands, its other photos gone since.
    owed: bool,
    /// How many times a fact was worked out, for a test.
    #[cfg(test)]
    built: usize,
}

/// A selection as it stood, which [`SelectionCommand::Previous`] puts back.
#[derive(Debug)]
struct Earlier {
    /// The photos selected, by their absolute paths, in the collection's order then, each
    /// with its place in the whole listing then, none for one outside it.
    photos: Vec<(Option<usize>, PathBuf)>,
    /// The active photo, as [`super::Command::Open`] named it, and its place in the whole
    /// listing then, none for a photo opened alone outside the collection.
    active: Option<(PathBuf, Option<usize>)>,
}

/// One of the folder's photos, as its listings and the edit writer last found it.
#[derive(Debug)]
struct Entry {
    /// Its file's name in the folder; a photo opened alone's absolute path.
    name: PathBuf,
    /// Its edit state: the latest listing's row, or the edit writer's classification
    /// where that is the later observation; none yet for a photo held as it opened.
    edit: Option<EditState>,
    /// The number of the latest listing that brought it ([`Folder::listing`]); 0 for one
    /// no listing has brought yet, as a photo opened while the folder is listed.
    seen: u64,
    /// Its place in that listing.
    rank: usize,
    /// The number of the listing under way, or last done, when the edit writer last
    /// classified its sidecar, 0 for none: that listing's row, which may have read the
    /// sidecar before the write, leaves `edit` as it is; a later listing's sets it.
    classified: u64,
    /// Its size on disk, as the listing read it; 0 for a photo no listing has brought.
    size: u64,
    /// Its facts (decision 110), once a summary has read them: `Some(None)` where there are
    /// none; kept for the next summary.
    facts: Option<Option<Arc<Shot>>>,
    /// Its fields (decision 110): the latest listing's, or what the session wrote since,
    /// which a summary of several photos compares.
    fields: Arc<Fields>,
    /// The number of the listing under way, or last done, when the session last wrote its
    /// fields, 0 for none: that listing's row, which may have read the sidecar before the
    /// write, leaves `fields` as they are, as `classified` leaves `edit`.
    fields_written: u64,
}

/// The folder open, with its photos: the collection, one list, so every command, the fact
/// and `Unedited` read the same photos. The photos opened alone are one too, with an empty
/// path, each named by its absolute path, listed once and done.
#[derive(Debug)]
struct Folder {
    /// The number of the library command that opened it, whose reading it follows.
    open: u64,
    /// Its path as last asked for, which the photos it reports are joined to.
    path: PathBuf,
    /// The same path, absolute ([`key`]).
    absolute: PathBuf,
    /// The number of its latest listing, from 1 as it opens, one more each time it is
    /// opened again.
    listing: u64,
    /// Whether that listing is under way.
    under_way: bool,
    /// How many photos the listing under way has brought.
    brought: usize,
    /// Its photos: those of the listing last done, in its order, then those the listing
    /// under way brought that it lacks and those opened while it is under way, as they
    /// came. A listing done keeps only the photos it brought, in its order.
    photos: Vec<Entry>,
    /// Each photo's place in `photos`, by its absolute path.
    places: HashMap<PathBuf, usize>,
}

impl Folder {
    fn new(open: u64, path: &Path) -> Folder {
        Folder {
            open,
            path: path.to_owned(),
            absolute: key(path),
            listing: 1,
            under_way: true,
            brought: 0,
            photos: Vec::new(),
            places: HashMap::new(),
        }
    }

    /// The photos at `paths`, opened alone by the library command numbered `open`, in their
    /// order, each once, their edit states not yet known.
    fn alone(open: u64, paths: &[PathBuf]) -> Folder {
        let mut folder = Folder {
            open,
            path: PathBuf::new(),
            absolute: PathBuf::new(),
            listing: 1,
            under_way: false,
            brought: 0,
            photos: Vec::new(),
            places: HashMap::new(),
        };
        for path in paths {
            let name = key(path);
            if !folder.holds(&name) {
                let rank = folder.photos.len();
                folder.push(Entry {
                    name,
                    edit: None,
                    seen: 1,
                    rank,
                    classified: 0,
                    size: 0,
                    facts: None,
                    fields: Arc::default(),
                    fields_written: 0,
                });
            }
        }
        folder
    }

    /// The folder opened again: a new listing under way, its photos staying until it is
    /// done.
    fn list_again(&mut self) {
        self.listing += 1;
        self.under_way = true;
        self.brought = 0;
    }

    /// `photos`, a chunk of the listing under way, each with its size and fields: each in
    /// the collection, as that listing found it but where the edit writer classified it, or
    /// the session wrote its fields, since that listing began.
    fn extend(&mut self, photos: impl IntoIterator<Item = (PathBuf, EditState, u64, Arc<Fields>)>) {
        let listing = self.listing;
        for (name, edit, size, fields) in photos {
            let rank = self.brought;
            self.brought += 1;
            match self.places.get(&self.absolute.join(&name)) {
                Some(&at) => {
                    let entry = &mut self.photos[at];
                    if entry.classified != listing {
                        entry.edit = Some(edit);
                    }
                    if entry.fields_written != listing {
                        entry.fields = fields;
                    }
                    entry.seen = listing;
                    entry.rank = rank;
                    entry.size = size;
                }
                None => self.push(Entry {
                    name,
                    edit: Some(edit),
                    seen: listing,
                    rank,
                    classified: 0,
                    size,
                    facts: None,
                    fields,
                    fields_written: 0,
                }),
            }
        }
    }

    fn push(&mut self, entry: Entry) {
        let photo = self.absolute.join(&entry.name);
        self.places.insert(photo, self.photos.len());
        self.photos.push(entry);
    }

    /// The listing under way done: the photos it brought, in its order, alone.
    fn done(&mut self) {
        let listing = self.listing;
        self.photos.retain(|entry| entry.seen == listing);
        self.photos.sort_by_key(|entry| entry.rank);
        self.places.clear();
        for (at, entry) in self.photos.iter().enumerate() {
            self.places.insert(self.absolute.join(&entry.name), at);
        }
        self.under_way = false;
    }

    /// The listing under way failed or was cancelled: the folder holds no photo, as the
    /// Browser shows it.
    fn fail(&mut self) {
        self.photos.clear();
        self.places.clear();
        self.under_way = false;
    }

    /// Whether the photo at `key`, an absolute path, is one of the collection's.
    fn holds(&self, key: &Path) -> bool {
        self.places.contains_key(key)
    }

    /// Whether the listing under way may bring the photo at `key` yet: one in the folder
    /// that it has not brought.
    fn may_bring(&self, key: &Path) -> bool {
        self.under_way && key.parent() == Some(self.absolute.as_path())
    }

    /// The photo at `key`, opened or selected while the listing under way may bring it
    /// yet, in the collection until that listing is done without it.
    fn hold_for_now(&mut self, key: &Path) {
        if self.holds(key) || !self.may_bring(key) {
            return;
        }
        // A listing names its photos in UTF-8: one whose name is not is never brought.
        if let Some(name) = key.file_name().and_then(|name| name.to_str()) {
            self.push(Entry {
                name: name.into(),
                edit: None,
                seen: 0,
                rank: 0,
                classified: 0,
                size: 0,
                facts: None,
                fields: Arc::default(),
                fields_written: 0,
            });
        }
    }

    /// The photo at `key`, held for now, whose open failed: out of the collection, unless a
    /// listing has brought it.
    fn release(&mut self, key: &Path) {
        let Some(&at) = self.places.get(key) else {
            return;
        };
        if self.photos[at].seen != 0 {
            return;
        }
        self.photos.remove(at);
        self.places.clear();
        for (at, entry) in self.photos.iter().enumerate() {
            self.places.insert(self.absolute.join(&entry.name), at);
        }
    }

    /// The photo at `key` as the edit writer classified its sidecar after its last write,
    /// `read`: the later observation than the listing under way's row.
    fn classify(&mut self, key: &Path, read: EditState) {
        self.hold_for_now(key);
        if let Some(&at) = self.places.get(key) {
            let entry = &mut self.photos[at];
            entry.edit = Some(read);
            entry.classified = self.listing;
        }
    }

    /// Each photo's absolute path, name and edit state, none yet for one held as it
    /// opened, in the collection's order.
    fn entries(&self) -> impl Iterator<Item = (PathBuf, &Path, Option<&EditState>)> + '_ {
        (self.photos.iter()).map(|entry| {
            (
                self.absolute.join(&entry.name),
                entry.name.as_path(),
                entry.edit.as_ref(),
            )
        })
    }
}

/// A photo's path made absolute, without asking the disk, so a path relative to the
/// folder the process started in names the same photo as its absolute one.
fn key(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

impl State {
    /// The folder at `path` opened by the library command numbered `open`. The folder open
    /// again is listed anew, the selection and the earlier one kept until its listing is
    /// done; another keeps the active photo alone ([`State::fact`]), with no earlier
    /// selection.
    pub(super) fn folder_opened(&mut self, open: u64, path: &Path) {
        self.changed = true;
        match &mut self.folder {
            Some(folder) if folder.absolute == key(path) => {
                // Its photos as now spelled, the same photos; one selected that no listing
                // has brought, as one opened alone in it, held until this listing is done.
                folder.open = open;
                folder.path = path.to_owned();
                folder.list_again();
                for photo in &self.selected {
                    folder.hold_for_now(photo);
                }
            }
            _ => {
                self.folder = Some(Folder::new(open, path));
                self.selected.clear();
                self.earlier = None;
            }
        }
    }

    /// The photos at `paths` opened alone by the library command numbered `open`: the
    /// collection in their order, in place of the folder or the photos before, the active
    /// photo staying selected alone, with no earlier selection. Each one's edit state is
    /// unknown until their job reads it ([`State::found`]).
    pub(super) fn photos_alone(&mut self, open: u64, paths: &[PathBuf]) {
        self.changed = true;
        self.folder = Some(Folder::alone(open, paths));
        self.selected.clear();
        self.earlier = None;
    }

    /// The folder closed: the active photo stays selected alone, with no earlier selection.
    pub(super) fn folder_closed(&mut self) {
        self.changed = true;
        self.folder = None;
        self.selected.clear();
        self.earlier = None;
    }

    /// What the reading of the folder open found: a chunk of its photos, the last done, or
    /// its failure, which leaves it no photo. A listing of the folder opened again replaces
    /// the photos listed before once it is done, the photos selected that it lacks dropped;
    /// the photos it brings count among the folder's as they come. What an earlier open's
    /// reading sends is dropped.
    pub(super) fn listing(&mut self, event: &LibraryEvent) {
        let Some(folder) = (self.folder.as_mut()).filter(|folder| folder.open == event.open())
        else {
            return;
        };
        self.changed = true;
        match event {
            LibraryEvent::Listed { photos, done, .. } => {
                let listed = (photos.iter()).map(|photo| {
                    let name = PathBuf::from(&photo.name);
                    (
                        name,
                        photo.edit.clone(),
                        photo.size,
                        Arc::clone(&photo.fields),
                    )
                });
                folder.extend(listed);
                if *done {
                    folder.done();
                }
            }
            LibraryEvent::Failed { .. } => folder.fail(),
            _ => return,
        }
        // A photo of another folder, as the active one opened alone, is the next fact's to
        // keep or drop, which knows the active photo.
        let elsewhere = |photo: &PathBuf| photo.parent() != Some(folder.absolute.as_path());
        (self.selected).retain(|photo| folder.holds(photo) || elsewhere(photo));
    }

    /// The fields of the photo at `path` as the session wrote them, a batch's job or the open
    /// photo as it closes, kept for the next summary, over the listing under way's row.
    pub(super) fn set_fields(&mut self, path: &Path, fields: Arc<Fields>) {
        let Some(folder) = self.folder.as_mut() else {
            return;
        };
        if let Some(&at) = folder.places.get(&key(path)) {
            let entry = &mut folder.photos[at];
            entry.fields = fields;
            entry.fields_written = folder.listing;
        }
    }

    /// The facts a summary of the collection opened by the library command numbered `open`
    /// read, each by its path, kept for the next; dropped where another folder or photos
    /// have been opened since.
    pub(super) fn facts(&mut self, open: u64, facts: Vec<(PathBuf, Option<Arc<Shot>>)>) {
        let Some(folder) = (self.folder.as_mut()).filter(|folder| folder.open == open) else {
            return;
        };
        for (path, shot) in facts {
            if let Some(&at) = folder.places.get(&key(&path)) {
                folder.photos[at].facts = Some(shot);
            }
        }
    }

    /// What the collection knows of `photos`, as a client names them, and the number of the
    /// library command that opened it: each one's listing and its facts as far as read, its
    /// edit as the open photo's values say where it is open; a photo it lacks has no facts
    /// and none to read.
    pub(super) fn known(&self, photos: &[PathBuf]) -> (u64, Vec<Known>) {
        let folder = self.folder.as_ref();
        let known = (photos.iter())
            .map(|path| {
                let absolute = key(path);
                let entry = folder.and_then(|folder| {
                    let at = *folder.places.get(&absolute)?;
                    Some(&folder.photos[at])
                });
                let Some(entry) = entry else {
                    return Known::outside(&absolute);
                };
                let listed = matches!(entry.edit, Some(EditState::Edited | EditState::ViewOnly(_)));
                let live = (self.live.as_ref()).filter(|(open, _)| *open == absolute);
                Known {
                    size: entry.size,
                    edited: live.map_or(listed, |(_, edited)| *edited),
                    facts: entry.facts.clone(),
                    fields: Arc::clone(&entry.fields),
                    ..Known::outside(&absolute)
                }
            })
            .collect();
        (folder.map_or(0, |folder| folder.open), known)
    }

    /// The edit states of the photos opened alone by the library command numbered `open`, as
    /// their job read them, each by its path: each its state, as a listing's row is, but
    /// where the edit writer classified it since, the later observation; dropped where
    /// another folder or photos have been opened since.
    pub(super) fn found(&mut self, open: u64, photos: &[Classified]) {
        let Some(folder) = (self.folder.as_mut()).filter(|folder| folder.open == open) else {
            return;
        };
        self.changed = true;
        for (path, edit, fields) in photos {
            if let Some(&at) = folder.places.get(&key(path)) {
                let entry = &mut folder.photos[at];
                if entry.classified != folder.listing {
                    entry.edit = Some(edit.clone());
                }
                if entry.fields_written != folder.listing {
                    entry.fields = Arc::clone(fields);
                }
            }
        }
    }

    /// The photo at `path`, open, has an edit or none now, as its values say, so Unedited
    /// reads it so while it is open, as the Browser's pencil does, over its listed state,
    /// which stays as its sidecar holds it.
    pub(super) fn edited(&mut self, path: &Path, edited: bool) {
        self.live = Some((key(path), edited));
    }

    /// The photo at `path`, closed, as the edit writer classified its sidecar after its last
    /// write, `read`, asked while the folder's open was `open`: its listed state from now
    /// on, and that of a listing under way; dropped where the folder has been opened again
    /// or another opened since, whose listing reads the sidecar itself.
    pub(super) fn classified(&mut self, open: u64, path: &Path, read: EditState) {
        if let Some(folder) = (self.folder.as_mut()).filter(|folder| folder.open == open) {
            folder.classify(&key(path), read);
        }
    }

    /// The number of the open of the folder whose listing the selection follows, none with
    /// no folder.
    pub(super) fn folder_open(&self) -> Option<u64> {
        self.folder.as_ref().map(|folder| folder.open)
    }

    /// Whether the selection reads the edit of the photo at `path`: one of the collection's,
    /// or one the listing under way may bring yet.
    pub(super) fn reads(&self, path: &Path) -> bool {
        let photo = key(path);
        (self.folder.as_ref())
            .is_some_and(|folder| folder.holds(&photo) || folder.may_bring(&photo))
    }

    /// The open of the photo at `path` failed: held for now as it opened, it leaves the
    /// collection unless a listing has brought it.
    pub(super) fn open_failed(&mut self, path: &Path) {
        if let Some(folder) = &mut self.folder {
            self.changed = true;
            folder.release(&key(path));
        }
    }

    /// The open photo closed: what its values said no longer counts, its listed state,
    /// as its sidecar holds it, read in its place, as after a panic or a failed write.
    pub(super) fn closed(&mut self) {
        self.live = None;
    }

    /// The reading of the folder opened by the command numbered `open` cancelled, queued or
    /// running: the folder holds no photo, as one whose listing failed, and what the reading
    /// still sends is dropped. A listing done stays, as the Browser keeps it, and a reading
    /// an open has replaced changes nothing.
    pub(super) fn cancelled(&mut self, open: u64) {
        let under_way =
            (self.folder.as_ref()).is_some_and(|folder| folder.open == open && folder.under_way);
        if !under_way {
            return;
        }
        self.listing(&LibraryEvent::Failed {
            open,
            reason: "cancelled".to_owned(),
        });
        if let Some(folder) = &mut self.folder {
            // No command is numbered 0.
            folder.open = 0;
        }
    }

    /// `path` opens, the active photo from now on in place of `active`: selected alone
    /// unless it is selected already, as a click on it does, the selection before it then
    /// the earlier one. A photo outside the folder is selected only while active, so one
    /// `active` leaves goes first, as the next fact would drop it.
    pub(super) fn opening(&mut self, path: &Path, active: Option<&Path>) {
        self.changed = true;
        self.live = None;
        let before = self.selection(active);
        let named = active;
        let active = active.map(key);
        let photo = key(path);
        if let Some(folder) = &mut self.folder {
            folder.hold_for_now(&photo);
        }
        let folder = self.folder.as_ref();
        let held = |photo: &PathBuf| folder.is_some_and(|folder| folder.holds(photo));
        (self.selected).retain(|photo| held(photo) || active.as_ref() == Some(photo));
        // The active photo is selected whatever came before, as the fact tells it.
        if !self.selected.contains(&photo) && active.as_ref() != Some(&photo) {
            self.selected.clear();
        }
        self.selected.insert(photo);
        self.record(before, named, Some(path));
    }

    /// [`super::Command::Selection`], with `active` the photo open or opening: what becomes
    /// of the active photo, which closes where the selection now leaves it out. A photo
    /// named by `Set`, `Add` or `Range`'s `to` that is neither the collection's nor the
    /// active one refuses the command, which changes nothing, as `Previous` with no earlier
    /// selection is. A command that changes the photos selected leaves the selection before
    /// it as the earlier one; `Previous` swaps the two.
    pub(super) fn command(
        &mut self,
        command: SelectionCommand,
        active: Option<&Path>,
    ) -> Result<Active, SessionError> {
        self.changed = true;
        let before = self.selection(active);
        if command == SelectionCommand::Previous {
            return self.previous(before, active);
        }
        let closes = self.change(command, active)?;
        self.record(before, active, active.filter(|_| !closes));
        Ok(if closes {
            Active::Closes
        } else {
            Active::Stays
        })
    }

    /// What [`State::command`] does for any command but `Previous`: whether the selection
    /// now leaves the active photo out.
    fn change(
        &mut self,
        command: SelectionCommand,
        active: Option<&Path>,
    ) -> Result<bool, SessionError> {
        let active = active.map(key);
        // Selected whatever came before, as a folder opened or closed may have cleared it
        // since the last fact.
        self.selected.extend(active.clone());
        let collection =
            || (self.folder.iter()).flat_map(|folder| folder.entries().map(|(photo, ..)| photo));
        let selected = match command {
            SelectionCommand::Set(photos) => {
                let photos = (photos.iter()).map(|photo| self.named(photo, active.as_deref()));
                photos.collect::<Result<_, _>>()?
            }
            SelectionCommand::Add(photo) => {
                let photo = self.named(&photo, active.as_deref())?;
                self.selected.insert(photo);
                return Ok(false);
            }
            SelectionCommand::Remove(photo) => {
                self.selected.remove(&key(&photo));
                return Ok(active.is_some_and(|active| !self.selected.contains(&active)));
            }
            SelectionCommand::Range { to, order } => {
                let to = self.named(&to, active.as_deref())?;
                let order: Vec<PathBuf> = (order.iter()).map(|photo| key(photo)).collect();
                let at = |photo: &Path| order.iter().position(|listed| listed == photo);
                let mut range: HashSet<PathBuf> = match active.as_deref().and_then(at).zip(at(&to))
                {
                    Some((from, to)) => {
                        let (first, last) = (from.min(to), from.max(to));
                        let held = |photo: &&PathBuf| self.holds(photo, active.as_deref());
                        order[first..=last].iter().filter(held).cloned().collect()
                    }
                    None => HashSet::new(),
                };
                range.insert(to);
                range.extend(active.clone());
                range
            }
            SelectionCommand::All => collection().chain(active.clone()).collect(),
            SelectionCommand::Clear => HashSet::new(),
            SelectionCommand::Invert => {
                let unselected = |photo: &PathBuf| !self.selected.contains(photo);
                collection().filter(unselected).collect()
            }
            SelectionCommand::Unedited => {
                // The open photo as its values say, over its listed state; one whose edit
                // state is not known yet, held as it opened, is not taken as unedited.
                let live = self.live.as_ref();
                let unedited = |(photo, _, edit): &(PathBuf, &Path, Option<&EditState>)| match live
                {
                    Some((open, edited)) if open == photo => !edited,
                    _ => *edit == Some(&EditState::None),
                };
                (self.folder.iter())
                    .flat_map(Folder::entries)
                    .filter(unedited)
                    .map(|(photo, ..)| photo)
                    .collect()
            }
            // Taken by `command`.
            SelectionCommand::Previous => return Ok(false),
        };
        self.selected = selected;
        Ok(active.is_some_and(|active| !self.selected.contains(&active)))
    }

    /// The photos selected as the next fact would tell them, with `active` the photo open
    /// or opening, by their absolute paths: those of the collection, and the active photo.
    fn selection(&self, active: Option<&Path>) -> HashSet<PathBuf> {
        let active = active.map(key);
        let folder = self.folder.as_ref();
        let held = |photo: &&PathBuf| folder.is_some_and(|folder| folder.holds(photo));
        let mut photos: HashSet<PathBuf> = self.selected.iter().filter(held).cloned().collect();
        photos.extend(active);
        photos
    }

    /// The selection `before`, with `active` its active photo, as the earlier one, where the
    /// photos selected now, with `now` the active photo, differ from it: a change of the
    /// active photo alone, within the same photos, or nothing changed, keeps the earlier one,
    /// as does a change from no photo, as the first photo's open, so there is nothing to go
    /// back to until a selection is left.
    fn record(&mut self, before: HashSet<PathBuf>, active: Option<&Path>, now: Option<&Path>) {
        if !before.is_empty() && self.selection(now) != before {
            self.earlier = Some(self.earlier_of(before, active));
        }
    }

    /// `photos`, with `active` the active photo, as an earlier selection: the collection's in
    /// its order, for the nearest to be found among them.
    fn earlier_of(&self, photos: HashSet<PathBuf>, active: Option<&Path>) -> Earlier {
        let places = self.folder.as_ref().map(|folder| &folder.places);
        let place = |photo: &PathBuf| places.and_then(|places| places.get(photo).copied());
        let mut photos: Vec<(Option<usize>, PathBuf)> = (photos.into_iter())
            .map(|photo| (place(&photo), photo))
            .collect();
        // An active photo outside the collection, which has no place, last.
        photos.sort_by_key(|(at, _)| at.unwrap_or(usize::MAX));
        let active = active.map(|named| (named.to_owned(), place(&key(named))));
        Earlier { photos, active }
    }

    /// [`SelectionCommand::Previous`], with `before` the photos selected now and `active` the
    /// active photo: the earlier selection put back, the photos gone from the collection
    /// since left out, and this one the earlier one in its place.
    fn previous(
        &mut self,
        before: HashSet<PathBuf>,
        active: Option<&Path>,
    ) -> Result<Active, SessionError> {
        let Some(earlier) = self.earlier.take() else {
            return Err(SessionError::NoPreviousSelection);
        };
        self.owed = true;
        self.earlier = Some(self.earlier_of(before, active));
        let folder = self.folder.as_ref();
        let held = |photo: &PathBuf| folder.is_some_and(|folder| folder.holds(photo));
        // An active photo of the collection's then is put back while it still is one; one
        // outside it then, opened alone, as `Open` would open it.
        let restored = match &earlier.active {
            Some((named, None)) => Some(named.clone()),
            Some((named, Some(_))) if held(&key(named)) => Some(named.clone()),
            // Gone: the nearest of the photos put back in the whole listing then, the later
            // of two as near.
            Some((_, Some(at))) => (earlier.photos.iter())
                .filter_map(|(j, photo)| Some((j.as_ref().copied()?, photo)))
                .filter(|(_, photo)| held(photo))
                .min_by_key(|(j, _)| (j.abs_diff(*at), *j < *at))
                .map(|(_, photo)| self.named_in_folder(photo)),
            None => None,
        };
        let photos = (earlier.photos.into_iter())
            .map(|(_, photo)| photo)
            .filter(held);
        let photos: HashSet<PathBuf> = photos.chain(restored.as_deref().map(key)).collect();
        self.selected = photos;
        let active = active.map(key);
        Ok(match restored {
            Some(photo) if active.as_ref() != Some(&key(&photo)) => {
                // Another photo opens: what the open one's values said no longer counts.
                self.live = None;
                Active::Opens(photo)
            }
            Some(_) => Active::Stays,
            None if active.is_some() => Active::Closes,
            None => Active::Stays,
        })
    }

    /// The photo at `photo`, an absolute path, as the folder open names its photos: its
    /// path as last asked for, joined with its name.
    fn named_in_folder(&self, photo: &Path) -> PathBuf {
        let folder = self.folder.as_ref();
        let entry = folder.and_then(|folder| Some((folder, *folder.places.get(photo)?)));
        match entry {
            Some((folder, at)) => folder.path.join(&folder.photos[at].name),
            None => photo.to_owned(),
        }
    }

    /// The absolute path of `photo`, one of the collection's or the active photo; else
    /// [`SessionError::NotInCollection`].
    fn named(&self, photo: &Path, active: Option<&Path>) -> Result<PathBuf, SessionError> {
        let key = key(photo);
        if self.holds(&key, active) {
            Ok(key)
        } else {
            Err(SessionError::NotInCollection {
                photo: photo.to_owned(),
            })
        }
    }

    /// Whether the photo at `key`, an absolute path, is one of the collection's or the
    /// active photo.
    fn holds(&self, key: &Path, active: Option<&Path>) -> bool {
        active == Some(key) || self.folder.as_ref().is_some_and(|folder| folder.holds(key))
    }

    /// The selection, with `active` the photo open or opening, after `through` commands,
    /// where it, the active photo or whether there is an earlier selection changed since the
    /// last told, or a `Previous` was taken since. The active photo is selected whatever came
    /// before, as no command leaves it out but closes it; a photo selected that is neither the collection's nor the active
    /// one is dropped, as one opened alone once another opens or it closes.
    pub(super) fn fact(&mut self, active: Option<&Path>, through: u64) -> Option<Selection> {
        if !self.changed && self.told.1.as_deref() == active {
            return None;
        }
        self.changed = false;
        #[cfg(test)]
        {
            self.built += 1;
        }
        let active_key = active.map(key);
        let folder = self.folder.as_ref();
        let held = |photo: &PathBuf| folder.is_some_and(|folder| folder.holds(photo));
        self.selected
            .retain(|photo| held(photo) || active_key.as_ref() == Some(photo));
        self.selected.extend(active_key.clone());
        // The photos selected by their places, in the collection's order: as many as are
        // selected, however many are listed.
        let mut photos = Vec::new();
        if let Some(folder) = folder {
            let mut places: Vec<usize> = (self.selected.iter())
                .filter_map(|photo| folder.places.get(photo).copied())
                .collect();
            places.sort_unstable();
            photos.extend(
                places
                    .into_iter()
                    .map(|at| folder.path.join(&folder.photos[at].name)),
            );
        }
        if let (Some(active), Some(active_key)) = (active, &active_key)
            && !held(active_key)
        {
            photos.push(active.to_owned());
        }
        let now = (photos, active.map(Path::to_owned), self.earlier.is_some());
        if now == self.told && !self.owed {
            return None;
        }
        self.owed = false;
        self.told = now.clone();
        let (photos, active, previous) = now;
        Some(Selection {
            photos,
            active,
            previous,
            through,
        })
    }
}

impl Engine {
    /// Tells the selection whether the open photo is edited as its edit stands now, ahead
    /// of the batch's `Values`: before `Unedited` reads it, and as the photo closes, when a
    /// batch sends none of its values. Only for a photo the selection reads the edit of
    /// ([`State::reads`]).
    pub(super) fn settle_edited(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        if !self.selection.reads(&open.photo.path) {
            return;
        }
        let edited = (open.values(self.operations, &self.tools, self.applied)).edited;
        // Open for viewing only, a newer Apertrust's or a problem's, or with a newer
        // sidecar that cannot be read, it counts as edited.
        let edited = edited || open.view_only.is_some() || open.sidecar.unreadable.is_some();
        self.selection.edited(&open.photo.path, edited);
    }

    /// The photos at `paths` opened alone by the library command numbered `open`: the
    /// selection's collection, their sidecars read as a listing reads them, by a job on
    /// darktable's `SystemBackground` queue with no progress, never by the edit writer, so
    /// an open or a save never waits for them; each state goes to the engine thread as it
    /// is read ([`super::Inbox::Classified`]), and `Unedited` reads them as a listing's
    /// once they have come, a photo whose state has not come being no unedited one. Each
    /// one's rating goes to the client as it is read, in `open`'s number
    /// ([`LibraryEvent::PhotoRating`]), as a listing's chunk carries a folder's photos'.
    /// The reads run on a thread of their own that nothing joins, as a listing's calls
    /// into its folder do: a sidecar on a share that does not answer holds neither the
    /// job's worker nor the session's end, and a cancel returns at once, the thread ending
    /// once its read returns.
    pub(super) fn photos_alone(&mut self, open: u64, paths: &[PathBuf]) {
        self.selection.photos_alone(open, paths);
        let paths = paths.to_vec();
        let inbox = self.jobs.inbox.clone();
        let outbox = self.jobs.outbox.clone();
        let description = format!("reading the edits of {} photos alone", paths.len());
        #[cfg(test)]
        let hold = self.seams.folder.take();
        let job = self.jobs.add(open, super::Queue::SystemBackground, |_| {
            super::jobs::Job::new("alone", description, move |context| {
                let count = paths.len();
                let (read, reading) = mpsc::channel();
                // Each state goes to the engine thread as it is read, so one sidecar that
                // does not answer leaves only the photos after it unknown; the reader stops
                // once the job has gone, or the engine thread.
                let reader = std::thread::Builder::new()
                    .name("photos alone".to_owned())
                    .spawn(move || {
                        for path in paths {
                            #[cfg(test)]
                            stall::wait(&path);
                            let (edit, rating, fields) = super::library::photo_state(&path);
                            let told = LibraryEvent::PhotoRating {
                                open,
                                path: path.clone(),
                                rating,
                            };
                            let photos = vec![(path, edit, fields)];
                            let sent = inbox.send(super::Inbox::Classified { open, photos });
                            if sent.is_err() || read.send(()).is_err() {
                                return;
                            }
                            outbox.send(super::Event::Library(told));
                        }
                    });
                if let Err(error) = reader {
                    // Their edit states stay unknown, so `Unedited` takes none of them.
                    tracing::warn!(target: "control", "cannot read the photos' edits: {error}");
                    return Ok(());
                }
                for _ in 0..count {
                    if context.wait(&reading).is_err() {
                        return Ok(());
                    }
                }
                // Held for a test once every state is sent.
                #[cfg(test)]
                if let Some(hold) = &hold {
                    hold.wait();
                }
                Ok(())
            })
        });
        self.folders.alone = Some(job);
    }

    /// [`Command::CancelJob`](super::Command::CancelJob): the job cancelled where it can
    /// be; the folder's reading, queued or running, cancelled then, not one that had ended,
    /// leaves the folder with no photo, as one that failed, and the selection takes it so.
    /// One that had sent its last chunk or its failure already, which the client has or
    /// will have, changes nothing: that word reaches the selection after the cancel.
    pub(super) fn cancel_job(&mut self, job: super::JobId) -> Result<(), SessionError> {
        let accepted = self.jobs.cancel(job)?;
        // A batch on several photos it runs reaches no more photos (decision 109).
        if accepted {
            self.batch_cancelled(job);
        }
        if accepted
            && let Some((reading, ended)) = &self.folders.reading
            && *reading == job
            && let Some((open, _)) = &self.folders.shown
            && !ended.swap(true, std::sync::atomic::Ordering::AcqRel)
        {
            self.selection.cancelled(*open);
        }
        Ok(())
    }

    /// The open photo closing, by any path, a close, a failed write or a panic: its sidecar
    /// classified as a listing classifies it by the edit writer, after its last write, off
    /// the engine thread ([`Self::take_classified`]), its listed state from then on; what its
    /// values said no longer counts. Its fields are kept as it leaves them.
    pub(super) fn settle_closed(&mut self) {
        if let Some(open) = &self.open
            && self.selection.reads(&open.photo.path)
            && let Some(number) = self.selection.folder_open()
        {
            self.writer.classify(open.photo.path.clone(), number);
        }
        // Its fields as it leaves them, for the next summary of several photos.
        if let Some(open) = &self.open {
            let fields = Arc::new(Fields::of(&open.sidecar.file.copies));
            self.selection.set_fields(&open.photo.path, fields);
        }
        self.selection.closed();
    }

    /// What the edit writer has classified since, applied to the selection; with `wait`,
    /// once every sidecar asked for is classified, as before `Unedited` reads them.
    pub(super) fn take_classified(&mut self, wait: bool) {
        for (open, photo, read) in self.writer.take_classified(wait) {
            self.selection.classified(open, &photo, read);
        }
    }

    /// The photo open or opening: the newest open's while one is under way.
    pub(super) fn active(&self) -> Option<&Path> {
        match (&self.opening, &self.open) {
            (Some(opening), _) => Some(&opening.path),
            (None, Some(open)) => Some(&open.photo.path),
            (None, None) => None,
        }
    }

    /// The turn's `Selection`, where the selection or the active photo changed in it,
    /// after its other `events`, the latest `Values` among which says whether the open
    /// photo is edited.
    pub(super) fn selection_event(&mut self, events: &[Event]) -> Option<Event> {
        let values = events.iter().rev().find_map(|event| match event {
            Event::Values(values) => Some(values),
            _ => None,
        });
        match (values, &self.open) {
            (Some(values), Some(open)) => {
                let edited =
                    values.edited || open.view_only.is_some() || open.sidecar.unreadable.is_some();
                self.selection.edited(&open.photo.path, edited);
            }
            (_, None) => self.selection.closed(),
            (None, Some(_)) => {}
        }
        let active = self.active().map(Path::to_owned);
        let fact = self.selection.fact(active.as_deref(), self.applied);
        fact.map(Event::Selection)
    }
}

/// A test's hook: a read of the sidecar of a photo held here stops before it reads, as a
/// call into a share that does not answer would, until the photo is released.
#[cfg(test)]
pub(super) mod stall {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Condvar, Mutex, PoisonError};

    /// Each photo held, and what hears a read reach it.
    static HELD: Mutex<Vec<(PathBuf, Sender<()>)>> = Mutex::new(Vec::new());
    static RELEASED: Condvar = Condvar::new();

    /// Holds every read of `photo`'s sidecar until [`release`]; what this returns hears
    /// each read that reaches it.
    pub(in super::super) fn hold(photo: &Path) -> Receiver<()> {
        let (reached, reaches) = channel();
        HELD.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((photo.to_owned(), reached));
        reaches
    }

    pub(in super::super) fn release(photo: &Path) {
        HELD.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(held, _)| held != photo);
        RELEASED.notify_all();
    }

    /// Waits while `photo` is held.
    pub(super) fn wait(photo: &Path) {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, reached)) = held.iter().find(|(held, _)| held == photo) {
            let _ = reached.send(());
        }
        while held.iter().any(|(held, _)| held == photo) {
            held = RELEASED.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
mod tests;
