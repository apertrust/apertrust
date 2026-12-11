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

//! What the Browser's gestures do to the selection and the active photo, both the
//! session's (decision 37; `docs/gui.md`, Selection and the active photo, The pointer):
//!
//! - **A click,** or Enter, makes the photo active, opening it: one of the selection keeps
//!   it, so a click moves through several selected; any other is selected alone. In Grid
//!   a click selects the photo alone and opens nothing, the photo open closing unless it
//!   is that one; a double-click or Enter opens it.
//! - **Ctrl-click** (Cmd on the Mac), or Ctrl+Space on the cell focused, adds the photo to
//!   the selection, the active photo staying as it is, or removes it. Removing the active
//!   photo closes it, as File › Close does, and
//!   makes the nearest selected photo in the Browser's order active, the later of two as
//!   near, or none.
//! - **Shift-click** selects the range from the active photo to it in the Browser's sort,
//!   the active photo staying.
//! - **A click on the Browser's empty space** selects nothing, as Select None does, closing
//!   the active photo and opening none; with the active photo alone selected too.
//! - **In Select mode,** Touch mode's (decision 94), a tap is Ctrl-click's toggle, and a
//!   slide across the thumbnails adds the run from the one it began on to the one under
//!   the finger, each photo of it not yet selected: shown at once, sent as the finger
//!   lifts as one change of the selection ([`slide_ended`]).
//!
//! Each command is shown at once in the mirror's selection, by the session's rules, until
//! the session tells one that includes it ([`Mirror::selecting`]), so a gesture before that
//! reads what the last one did. Among photos opened alone a click opens the photo, Grid's
//! selects it, and a click on empty space selects nothing, as in a folder; Ctrl and
//! Shift-click do nothing yet.
//!
//! The Select menu's items run here too ([`edit`]): Select All, Select None, Invert
//! Selection, Select Unedited and Previous Selection, each drawn disabled where it would
//! change nothing ([`selectable`]), over the folder's photos or the photos opened alone, the
//! session's collection either way. Previous Selection puts back the selection the session
//! keeps from before its last change, the active photo with it, which the session opens or
//! closes itself; the mirror follows once it tells the selection ([`Mirror::selecting`]). So do Next
//! Photo and Previous Photo ([`step`]): with several photos selected, the active photo
//! moves through them in the Browser's order, the selection staying; else through the
//! folder or the photos opened alone, the photo reached selected alone. And an export takes every selected photo ([`exported`]). Each
//! reads the collection as the Browser shows it ([`Collection`]), so a folder and photos
//! opened alone take one path.

use std::path::{Path, PathBuf};

use apertrust_engine::session::library::EditState;
use apertrust_engine::session::{Command, Photo, Rating, SelectionCommand};
use apertrust_engine::sidecar::Reason;
use apertrust_ui::components::BrowserAction;

use crate::SendCommand;
use crate::actions::Selectable;
use crate::folder::{self, Folder, Listing};
use crate::mirror::{Mirror, PhotoState};
use crate::opening::open_listed;
use crate::rating;

/// Does what `action` asks of the Browser's photos, `order` their paths in its sort, which
/// its indices count; `alone` when they are photos opened alone. A click on empty space
/// ends the wait for a new selection's first photo, `waiting` ([`edit`]).
pub(crate) fn browse(
    action: BrowserAction,
    order: &[PathBuf],
    alone: bool,
    waiting: &mut Option<Waiting>,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let i = match action {
        BrowserAction::Open(i)
        | BrowserAction::Select(i)
        | BrowserAction::SelectRange(i)
        | BrowserAction::ToggleSelected(i) => i,
        BrowserAction::ClearSelection => {
            clear(waiting, mirror, send);
            return;
        }
        BrowserAction::Slide { from, to } => {
            if !alone {
                let run = order.iter().take(from.max(to) + 1).skip(from.min(to));
                mirror.sliding(run);
            }
            return;
        }
    };
    let Some(path) = order.get(i).cloned() else {
        return;
    };
    let active = mirror.photo.asked().map(Path::to_owned);
    match action {
        BrowserAction::Open(_) => {
            // The photo open stays as it is when its own cell is pressed again. Its open
            // keeps a selection that holds it and selects any other alone, as the
            // session's does.
            if active.as_ref() != Some(&path) {
                let outside = !mirror.is_selected(&path);
                open_listed(path.clone(), mirror, send);
                // All, Invert or Unedited not yet told may select it before the open
                // comes: a photo shown outside the selection is selected alone all the same.
                if outside && mirror.selection_pending() {
                    select(SelectionCommand::Set(vec![path]), mirror, send);
                }
            }
        }
        // Grid's click: the photo alone, the one open closing unless it is that one, in a
        // folder and among photos opened alone.
        BrowserAction::Select(_) => {
            if mirror.selected_count() != 1 || !mirror.is_selected(&path) {
                let closes = active.is_some_and(|active| active != path);
                select(SelectionCommand::Set(vec![path]), mirror, send);
                // The session closes the photo it leaves out (`Mirror::closing`).
                if closes {
                    mirror.closing();
                }
            }
        }
        _ if alone => {}
        BrowserAction::SelectRange(_) => {
            let order = order.to_vec();
            select(SelectionCommand::Range { to: path, order }, mirror, send);
        }
        BrowserAction::ToggleSelected(_) if active.as_ref() == Some(&path) => {
            // The session closes the photo it takes out (`Mirror::closing`).
            select(SelectionCommand::Remove(path.clone()), mirror, send);
            mirror.closing();
            if let Some(next) = nearest(order, &path, |photo| mirror.is_selected(photo)) {
                open_listed(next, mirror, send);
            }
        }
        BrowserAction::ToggleSelected(_) if mirror.is_selected(&path) => {
            select(SelectionCommand::Remove(path), mirror, send);
        }
        BrowserAction::ToggleSelected(_) => {
            // Added to the selection; the active photo stays as it is.
            select(SelectionCommand::Add(path), mirror, send);
        }
        // Done above, with no photo of its own or with several.
        BrowserAction::ClearSelection | BrowserAction::Slide { .. } => {}
    }
}

/// A slide in Select mode ends, the finger lifted: the photos it added ([`Mirror::sliding`])
/// are sent as one change of the selection, a `Set` of the photos shown selected, the
/// active photo among them, so Select › Previous Selection puts back the selection from
/// before the slide; one that added none sends nothing.
pub(crate) fn slide_ended(mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    if !mirror.slide_under_way() {
        return;
    }
    let photos = in_order(mirror);
    mirror.slid();
    select(SelectionCommand::Set(photos), mirror, send);
}

/// A click on the Browser's empty space: selects nothing, closing the active photo as
/// Select None does and opening none, even where it is the only one selected, and ends a
/// wait for the first photo of a selection Invert or Unedited makes, so nothing opens
/// after it. With nothing selected, no photo open and no All, Invert or Unedited waiting
/// to be told, nothing. The same in a folder and among photos opened alone, the session's
/// collection either way.
fn clear(waiting: &mut Option<Waiting>, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    *waiting = None;
    let active = mirror.photo.asked().is_some();
    if !active && mirror.selected_count() == 0 && !mirror.selection_pending() {
        return;
    }
    select(SelectionCommand::Clear, mirror, send);
    // The session closes the photo it leaves out (`Mirror::closing`); with none shown, a
    // Previous Selection waiting shows nothing either.
    if active {
        mirror.closing();
    } else {
        mirror.clearing();
    }
}

/// Opens the photo at `i` of `order`, the Browser's, as its cell's menu opens (decision
/// 91), unless it is the active one: a photo in the selection keeps it, so the menu acts on
/// the selection; one outside it is selected alone, as a click does.
pub(crate) fn open_for_menu(
    i: usize,
    order: &[PathBuf],
    alone: bool,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let Some(path) = order.get(i) else {
        return;
    };
    if mirror.photo.asked() == Some(path.as_path()) {
        return;
    }
    if mirror.is_selected(path) {
        open_listed(path.clone(), mirror, send);
    } else {
        // An open waits for nothing.
        browse(
            BrowserAction::Open(i),
            order,
            alone,
            &mut None,
            mirror,
            send,
        );
    }
}

/// Runs one of the Select menu's items, `command` (`All`, `Clear`, `Invert`, `Unedited` or
/// `Previous`), as the session will (decision 37): Select All keeps the active photo; Select
/// None closes it, as File › Close does, and opens none; Invert Selection closes it, and
/// Select Unedited where it has an edit, as its cell's pencil says; among photos opened
/// alone, whose edits the app does not know, Select Unedited leaves it to the session, whose
/// selection closes it if it does. Where those two close it,
/// `waiting` takes the command's number: once the session tells the selection through it,
/// the first photo of the new selection in the Browser's order opens ([`open_first`]).
/// Previous Selection's active photo is the session's to open or close: once it tells the
/// selection, the mirror shows the photo it made active, or none, and no first photo waits.
/// A wait under way follows the
/// newest command, so the photo opened is in the selection the session ends with. A wait
/// ends with the folder it was sent in: another folder, or a close, opens nothing.
pub(crate) fn edit(
    command: SelectionCommand,
    waiting: &mut Option<Waiting>,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let previous = command == SelectionCommand::Previous;
    let active = mirror.photo.asked().map(Path::to_owned);
    let leaves = active.is_some_and(|active| match &command {
        SelectionCommand::Clear | SelectionCommand::Invert => true,
        SelectionCommand::Unedited => match alone(mirror) {
            Some(_) => edited(mirror),
            None => !listing(mirror).is_some_and(|l| unedited(l, &active)),
        },
        _ => false,
    });
    let clear = command == SelectionCommand::Clear;
    let number = select(command, mirror, send);
    // The session closes the photo it leaves out (`Mirror::closing`).
    if leaves {
        mirror.closing();
    }
    // The photo Previous Selection makes active is the session's: the mirror shows it
    // once the session tells the selection (`Mirror::selecting`), and no first photo opens.
    if previous {
        *waiting = None;
        return;
    }
    let folder = mirror.folder.latest();
    if (leaves && !clear) || waiting.is_some_and(|waiting| waiting.folder == folder) {
        *waiting = Some(Waiting {
            command: number,
            folder,
        });
    }
}

/// What [`edit`] waits for: the command whose new selection's first photo is to open, and
/// the folder's open or close it was sent after (`FolderState::latest`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Waiting {
    command: u64,
    folder: u64,
}

/// Opens the first selected photo in the Browser's order once the session has told the
/// selection through `waiting`, the number [`edit`] left there, and stops waiting; with
/// none selected, nothing. A photo asked for meanwhile, or another folder or a close,
/// ends the wait, opening nothing.
pub(crate) fn open_first(
    waiting: &mut Option<Waiting>,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let Some(Waiting { command, folder }) = *waiting else {
        return;
    };
    if mirror.photo.asked().is_some() || mirror.folder.latest() != folder {
        *waiting = None;
        return;
    }
    if mirror.selection.through < command {
        return;
    }
    *waiting = None;
    if let Some(first) = first_selected(mirror) {
        open_listed(first, mirror, send);
    }
}

/// Grid turned off with no photo open or opening (`docs/gui.md`, Grid): the selected photo,
/// the first in the Browser's order where several are, opened in the Viewer; with none
/// selected, nothing.
pub(crate) fn show_selected(mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    if mirror.photo.asked().is_some() {
        return;
    }
    if let Some(first) = first_selected(mirror) {
        open_listed(first, mirror, send);
    }
}

/// The first selected photo in the Browser's order; none with nothing selected or no
/// collection.
fn first_selected(mirror: &Mirror) -> Option<PathBuf> {
    let collection = collection(mirror)?;
    (mirror.folder.order().iter())
        .map(|&i| collection.path(i))
        .find(|photo| mirror.is_selected(photo))
}

/// What the Select menu's items would change, as the mirror shows the selection and the
/// folder's photos, or the photos opened alone: nothing to select, or to take out, with
/// neither. Worked out for each frame's actions, so the folder's photos are looked up one
/// by one only while as many are selected. The app knows no edit of the photos opened
/// alone, so Select Unedited is the session's to decide with any of them.
pub(crate) fn selectable(mirror: &Mirror) -> Selectable {
    let active = mirror.photo.asked();
    let alone_selected = active.is_some_and(|active| mirror.is_selected(active));
    let none = mirror.selected_count() > usize::from(alone_selected);
    // The earlier selection the session keeps, of the collection open, unless one sent has
    // not been told, as a second press before it would go back to what the first replaced.
    let previous = mirror.selection.previous && !mirror.previous_pending();
    if let Some(paths) = alone(mirror) {
        let all = mirror.selected_count() < paths.len()
            || paths.iter().any(|photo| !mirror.is_selected(photo));
        // Whether Unedited leaves the active photo out is read from its values
        // ([`edited`]), so it waits until the photo is live.
        let settled = active.is_none() || mirror.live();
        return Selectable {
            all,
            none,
            invert: !paths.is_empty(),
            unedited: !paths.is_empty() && settled,
            previous,
        };
    }
    let Some(listing) = listing(mirror) else {
        return Selectable {
            none,
            ..Selectable::default()
        };
    };
    let mut photos = (listing.photos.iter()).map(|photo| listing.path.join(&photo.name));
    // Fewer selected than the folder holds leaves one of its photos out.
    let all = mirror.selected_count() < listing.photos.len()
        || photos.any(|photo| !mirror.is_selected(&photo));
    Selectable {
        all,
        none,
        invert: !listing.photos.is_empty(),
        unedited: (listing.photos.iter()).any(|photo| photo.edit == EditState::None),
        previous,
    }
}

/// Next Photo, or Previous Photo where `next` is false: opens the photo [`stepped`] finds,
/// which a selected one keeps the selection with and any other is selected alone by, as
/// the session's `Open` does; at the end, nothing.
pub(crate) fn step(next: bool, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    if let Some(photo) = stepped(next, mirror) {
        open_listed(photo, mirror, send);
    }
}

/// The photo Next Photo (`next`) or Previous Photo reaches from the active one, in the
/// Browser's order: the next or previous selected photo while several are selected, else
/// the next or previous of the folder, or of the photos opened alone; with no active photo,
/// the first, or the last. None at the end, where the keys stop rather than wrap round,
/// with neither open, and while All, Invert or Unedited waits for the session to tell what
/// it selected, so a step never reads the selection before them
/// ([`Mirror::selection_pending`]). Worked out for each frame's actions, so only the
/// photos up to the one reached are looked up.
pub(crate) fn stepped(next: bool, mirror: &Mirror) -> Option<PathBuf> {
    if mirror.selection_pending() {
        return None;
    }
    let collection = collection(mirror)?;
    let order = mirror.folder.order();
    let several = mirror.selected_count() > 1;
    let reached = |i: &usize| !several || mirror.is_selected(&collection.path(*i));
    // From the photo asked for last, one that failed to open included, so the keys move on
    // past it rather than back to the start.
    let at = (mirror.photo.path())
        .and_then(|active| collection.position(active))
        .and_then(|active| order.iter().position(|&i| i == active));
    let found = if next {
        let from = at.map_or(0, |at| at + 1);
        order[from..].iter().copied().find(reached)
    } else {
        let to = at.unwrap_or(order.len());
        order[..to].iter().rev().copied().find(reached)
    };
    found.map(|i| collection.path(i))
}

/// The photos an export takes, and how many it leaves out ([`exported`]).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Exported {
    /// Their paths as the Browser names them, in its order.
    pub photos: Vec<PathBuf>,
    /// The selected photos open for viewing only, which the export leaves out.
    pub left_out: usize,
    /// Whether the photo open is one of `left_out`, which the Export tool counts itself.
    pub open_left_out: bool,
}

/// Whether an export takes the photo open: one open for viewing only is left out, a newer
/// Apertrust's edit or an unreadable one, but not one on a camera card, whose edit this
/// build reads as any other (decision 85).
pub(crate) fn exports(photo: &Photo) -> bool {
    (photo.view_only.as_ref()).is_none_or(|view_only| matches!(view_only.reason, Reason::Card(_)))
}

/// What Export and Export Again take (decision 90): with several selected, every selected
/// photo of the folder, or of the photos opened alone, in the Browser's order, the
/// selection staying as it is; else the photo open. Nothing while All, Invert or Unedited
/// is not yet told, as Next Photo waits for them ([`Mirror::selection_pending`]). A photo
/// open for viewing only is left out, as the Export tool leaves it out: the open one by its
/// own state ([`exports`]), the folder's others by their listed edit, a newer Apertrust's
/// or an unreadable one ([`Collection::view_only`]). The other photos alone have no edit
/// the app knows, so none is left out: the export job exports one for viewing only as this
/// build reads its edit, its result saying so, or fails it where the edit cannot be read.
pub(crate) fn exported(mirror: &Mirror) -> Exported {
    let mut exported = Exported::default();
    // All, Invert or Unedited not yet told: what is selected waits for the session.
    if mirror.selection_pending() {
        return exported;
    }
    match several(mirror) {
        Some(collection) => {
            let open = mirror.photo.asked().map(Path::to_owned);
            for (photo, takes) in selected(mirror, collection) {
                if takes {
                    exported.photos.push(photo);
                } else {
                    exported.open_left_out |= open.as_ref() == Some(&photo);
                    exported.left_out += 1;
                }
            }
        }
        None => match &mirror.photo {
            PhotoState::Open(photo) if exports(photo) => {
                exported.photos.push(photo.path.clone());
            }
            PhotoState::Open(_) => {
                exported.left_out = 1;
                exported.open_left_out = true;
            }
            _ => {}
        },
    }
    exported
}

/// Whether an export would take any photo ([`exported`]), stopping at the first: worked out
/// for each frame's actions.
pub(crate) fn exportable(mirror: &Mirror) -> bool {
    if mirror.selection_pending() {
        return false;
    }
    match several(mirror) {
        Some(collection) => selected(mirror, collection).any(|(_, takes)| takes),
        None => matches!(&mirror.photo, PhotoState::Open(photo) if exports(photo)),
    }
}

/// The collection, while an export or a batch ([`batched`]) takes its selection: several
/// photos selected, or one with no photo open or opening, as a Ctrl-click with none active
/// leaves it.
fn several(mirror: &Mirror) -> Option<Collection<'_>> {
    let selected = mirror.selected_count();
    let open = mirror.photo.asked().is_some();
    collection(mirror).filter(|_| selected > 1 || selected == 1 && !open)
}

/// How many photos an export takes ([`exported`]), for each frame's words: the photos
/// selected less those left out, only the folder's view-only photos and the one open
/// looked up; among photos opened alone, whose edits the app does not know, only the one
/// open. While the folder is listed, a photo selected may not be listed yet, which the
/// export passes over: the photos it takes are counted one by one then.
pub(crate) fn exported_count(mirror: &Mirror) -> usize {
    if mirror.selection_pending() {
        return 0;
    }
    let Some(collection) = several(mirror) else {
        return usize::from(exportable(mirror));
    };
    if !collection.done() {
        return exported(mirror).photos.len();
    }
    let open = match &mirror.photo {
        PhotoState::Open(photo) => Some(photo),
        _ => None,
    };
    // The folder's view-only photos selected, but the one open, which its own state says.
    let listed = (0..collection.len())
        .filter(|&i| collection.view_only(i))
        .map(|i| collection.path(i))
        .filter(|path| mirror.is_selected(path))
        .filter(|path| open.is_none_or(|open| open.path != *path))
        .count();
    // The active photo, which the selection keeps where the listing lacks it, is no photo
    // of the Browser's order, so the export passes it over.
    let active = mirror
        .photo
        .asked()
        .filter(|active| mirror.is_selected(active));
    let unlisted = active.is_some_and(|active| collection.position(active).is_none());
    let open =
        !unlisted && open.is_some_and(|open| !exports(open) && mirror.is_selected(&open.path));
    let left_out = listed + usize::from(unlisted) + usize::from(open);
    mirror.selected_count().saturating_sub(left_out)
}

/// The selected photos of `collection`, in the Browser's order, each with whether an
/// export takes it ([`exported`]).
fn selected<'a>(
    mirror: &'a Mirror,
    collection: Collection<'a>,
) -> impl Iterator<Item = (PathBuf, bool)> + 'a {
    let open = match &mirror.photo {
        PhotoState::Open(photo) => Some(photo),
        _ => None,
    };
    mirror.folder.order().iter().filter_map(move |&i| {
        let path = collection.path(i);
        if !mirror.is_selected(&path) {
            return None;
        }
        let takes = match open.filter(|open| open.path == path) {
            Some(open) => exports(open),
            None => !collection.view_only(i),
        };
        Some((path, takes))
    })
}

/// The photos a style applied, or a rating set, now names (decisions 109 and 110): every
/// selected photo, in the Browser's order, where several are selected, or one with no
/// photo open or opening ([`several`]), those open for viewing only among them, which the
/// batch skips and names; none otherwise, the change the active photo's alone.
pub(crate) fn batched(mirror: &Mirror) -> Vec<PathBuf> {
    if mirror.selection_pending() || several(mirror).is_none() {
        return Vec::new();
    }
    in_order(mirror)
}

/// The photos shown selected, in the Browser's order, the active photo first where the
/// listing lacks it; none with no collection.
fn in_order(mirror: &Mirror) -> Vec<PathBuf> {
    let Some(collection) = collection(mirror) else {
        return Vec::new();
    };
    let mut photos: Vec<PathBuf> = selected(mirror, collection)
        .map(|(photo, _)| photo)
        .collect();
    // The active photo, which the selection keeps where the listing lacks it, first.
    let active = (mirror.photo.asked()).filter(|active| mirror.is_selected(active));
    if let Some(active) = active
        && collection.position(active).is_none()
    {
        photos.insert(0, active.to_owned());
    }
    photos
}

/// The rating the rating's actions act from (decision 110): the open photo's
/// ([`Mirror::rateable`]); else, with no photo open or opening and the open folder's
/// photos selected, the rating they share as listed ([`rating::shared`]), which decides
/// which way a toggle goes on all of them ([`batched`]), those for viewing only and a
/// camera card's left out, as the batch skips them; none else, and the rating's actions
/// rest.
pub(crate) fn rateable(mirror: &Mirror) -> Option<Rating> {
    if mirror.photo.asked().is_some() || mirror.previous_pending() {
        return mirror.rateable();
    }
    let listing = listing(mirror).filter(|_| !mirror.selection_pending())?;
    let collection = Collection::Folder(listing);
    let ratings = (0..collection.len())
        .filter(|&i| collection.writable(i) && mirror.is_selected(&collection.path(i)))
        .map(|i| listing.photos[i].rating);
    rating::shared(ratings)
}

/// The session's collection as the Browser shows it (decision 37): the folder open's
/// photos, or the photos opened alone, each by its place there, which the Browser's order
/// (`FolderState::order`) sorts.
#[derive(Clone, Copy)]
enum Collection<'a> {
    Folder(&'a Listing),
    Alone(&'a [PathBuf]),
}

impl Collection<'_> {
    /// How many photos it holds so far.
    fn len(self) -> usize {
        match self {
            Collection::Folder(listing) => listing.photos.len(),
            Collection::Alone(paths) => paths.len(),
        }
    }

    /// The path of the photo at `i`, as the Browser names it.
    fn path(self, i: usize) -> PathBuf {
        match self {
            Collection::Folder(listing) => listing.path.join(&listing.photos[i].name),
            Collection::Alone(paths) => paths[i].clone(),
        }
    }

    /// The place of the photo at `path`, if it is one of the collection's.
    fn position(self, path: &Path) -> Option<usize> {
        match self {
            Collection::Folder(listing) => listing.position(path),
            Collection::Alone(paths) => paths.iter().position(|alone| folder::same(alone, path)),
        }
    }

    /// Whether the photo at `i` is known to be open for viewing only, which an export
    /// leaves out and the rating's toggles do not follow ([`rateable`]): a folder's by its
    /// listed edit, a newer Apertrust's or an unreadable one. None of the photos opened
    /// alone is, their edits unknown to the app.
    fn view_only(self, i: usize) -> bool {
        match self {
            Collection::Folder(listing) => matches!(
                listing.photos[i].edit,
                EditState::ViewOnly(_) | EditState::Unreadable(_)
            ),
            Collection::Alone(_) => false,
        }
    }

    /// Whether a write can reach the photo at `i`: not open for viewing only ([`view_only`]),
    /// and not on a camera card, whose photos the session never writes (decision 85), though
    /// an export takes them. A rating or a field skips the others.
    ///
    /// [`view_only`]: Collection::view_only
    fn writable(self, i: usize) -> bool {
        match self {
            Collection::Folder(listing) => listing.card.is_none() && !self.view_only(i),
            Collection::Alone(_) => true,
        }
    }

    /// Whether every photo has come: a folder's once listed, the photos alone at once.
    fn done(self) -> bool {
        match self {
            Collection::Folder(listing) => listing.done,
            Collection::Alone(_) => true,
        }
    }
}

/// The session's collection, the folder open or the photos opened alone; none with
/// neither.
fn collection(mirror: &Mirror) -> Option<Collection<'_>> {
    match &mirror.folder.folder {
        Folder::Open(listing) => Some(Collection::Folder(listing)),
        Folder::Alone { paths, .. } => Some(Collection::Alone(paths)),
        _ => None,
    }
}

/// The folder open, the session's collection; none with no folder or photos opened alone.
fn listing(mirror: &Mirror) -> Option<&Listing> {
    match &mirror.folder.folder {
        Folder::Open(listing) => Some(listing),
        _ => None,
    }
}

/// The photos opened alone, in the order opened, the session's collection; none with a
/// folder or nothing open.
fn alone(mirror: &Mirror) -> Option<&[PathBuf]> {
    match &mirror.folder.folder {
        Folder::Alone { paths, .. } => Some(paths),
        _ => None,
    }
}

/// Whether the open photo has an edit as the session's `Unedited` reads it among photos
/// opened alone, which have no pencils: its edit as it stands, a view-only photo counting
/// as edited. Select Unedited waits there until the photo is live ([`selectable`]), so the
/// values read are its own.
fn edited(mirror: &Mirror) -> bool {
    match &mirror.photo {
        PhotoState::Open(photo) => mirror.values.edited || photo.view_only.is_some(),
        _ => false,
    }
}

/// Whether the photo at `path` is one of `listing`'s with no edit, as its cell's pencil
/// says, which the session's `Unedited` reads.
fn unedited(listing: &Listing, path: &Path) -> bool {
    (listing.position(path)).is_some_and(|i| listing.photos[i].edit == EditState::None)
}

/// Sends `command`, shown in the mirror's selection until the session tells it, and
/// returns its number.
fn select(command: SelectionCommand, mirror: &mut Mirror, send: &mut SendCommand<'_>) -> u64 {
    let number = send(Command::Selection(command.clone()));
    mirror.selecting(&command, number);
    number
}

/// The selected photo of `order` nearest `from`, the later of two as near, `from` itself
/// passed over; the first selected where `order` lacks `from`.
fn nearest(order: &[PathBuf], from: &Path, selected: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let at = order.iter().position(|photo| photo == from).unwrap_or(0);
    order
        .iter()
        .enumerate()
        .filter(|(_, photo)| photo.as_path() != from && selected(photo))
        .min_by_key(|(j, _)| (j.abs_diff(at), *j < at))
        .map(|(_, photo)| photo.clone())
}

#[cfg(test)]
mod tests;
