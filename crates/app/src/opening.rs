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

//! Opening photos and folders (decisions 46 and 101; `docs/library.md`, One photo;
//! `docs/gui.md`, Collections and The start window): what each way in sends the session
//! and tells the mirror.
//!
//! - **Photos alone** ([`open_alone`]), a photo of the Browser ([`open_listed`]), a folder as
//!   a way in ([`open_folder`]) or chosen in Collections' tree ([`choose_folder`]), and File ›
//!   Close ([`close`]); a way in at Fit ([`fit_view`]).
//! - **The active folder's change** ([`change_folder`]), the one place the photo shown is
//!   kept one of the active folder's, the photo last active there this run reopening once
//!   listed ([`Remembered`]); an import's destination opened as it ends
//!   ([`open_destination`]).
//! - **What was open last** reopening at the start ([`reopen`], [`reopened`]) and kept as the
//!   app ends ([`keep_at_exit`]); the recents as Open Recent shows them ([`recent_states`],
//!   [`told_apart`], [`forget_last`]).
//! - **What an open dialog's answer or a drop opens** ([`Opens`], [`answered`],
//!   [`dropped_opens`]).

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Instant;

use apertrust_engine::session::library::Source;
use apertrust_engine::session::{Command, LibraryCommand};

use crate::mirror::{Mirror, PhotoState};
use crate::recents::{self, Recents};
use crate::{SendCommand, Shell, dialogs, dropped, folder, import, jobs, zoom};

/// What an open dialog's answer, or a drop, opens.
#[derive(Debug, PartialEq)]
pub(crate) enum Opens {
    /// Photos alone, together, the first active.
    Photos(Vec<PathBuf>),
    Folder(PathBuf),
}

/// Opens the photos at `paths` alone, together, the first active (`docs/library.md`, One
/// photo), by any route: File › Open…, a drop, Open With, a double-click, the command line.
/// No folder is listed, nothing enters the recents or what was open last, and the
/// Browser holds just them; nothing is written but their edits, once something in one
/// changes. The session is told them, `Source::Photos`, so they are its collection for the
/// selection; that closes a folder open, the one the photos came from among them, so
/// folder mode ends. The first photo opens in place of the photo open, the session saving
/// that one's edit as it saves any photo it leaves, at Fit, a way in ([`fit_view`]). No
/// path, nothing.
pub(crate) fn open_alone(
    paths: Vec<PathBuf>,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let Some(first) = paths.first().cloned() else {
        return;
    };
    let source = Source::Photos(paths.clone());
    let alone = send(Command::Library(LibraryCommand::Open(source)));
    mirror.folder.alone(alone, paths);
    fit_view(zoom, send);
    let open = send(Command::Open(first.clone()));
    mirror.opening(first, open, Instant::now());
}

/// Opens the raw at `path`, one of the Browser's, in place of the photo open, as a click
/// in the Browser does: the folder, or the photos alone, stay as they are, and so does the
/// zoom, which the session keeps for the new photo (decision 99). The session saves the
/// open photo's edit first, if anything in it is not on disk yet, and reads the new
/// photo's from beside it.
pub(crate) fn open_listed(path: PathBuf, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    let open = send(Command::Open(path.clone()));
    mirror.opening(path, open, Instant::now());
}

/// Opens the folder at `path` in the library, its photos going into the Browser, a way in:
/// it becomes Collections' root and, once open, the first of the recents. The photo open
/// stays open (`docs/events.md`, The library's events).
pub(crate) fn open_folder(path: PathBuf, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    // Absolute, from the folder the app started in, so the tree's folders are inside it for
    // the library, which lists no relative path; no disk is asked.
    let path = std::path::absolute(&path).unwrap_or(path);
    let source = Source::Folder(path.clone());
    let open = send(Command::Library(LibraryCommand::Open(source)));
    mirror.folder.opening(path, open);
}

/// Shows the folder at `path`, chosen in Collections' tree, in the Browser: the library
/// opens it, and the tree's root, what it has listed and the recents stay as they were
/// (`docs/gui.md`, Collections).
pub(crate) fn choose_folder(path: PathBuf, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    let source = Source::Folder(path.clone());
    let open = send(Command::Library(LibraryCommand::Open(source)));
    mirror.folder.choosing(path, open);
}

/// File › Close: the photo open closed, its edit saved as the session saves any photo it
/// leaves, and the folder open closed, so the Viewer shows where to start; the
/// photos `remembered` this run are forgotten, as what was open last is. Nothing that is
/// not open is closed. Whatever opens next is a way in, at Fit ([`fit_view`]).
pub(crate) fn close(remembered: &mut Remembered, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    *remembered = Remembered::default();
    close_photo(mirror, send);
    if !matches!(mirror.folder.folder, folder::Folder::None) {
        let close = send(Command::Library(LibraryCommand::Close));
        mirror.folder.closing(close);
    }
}

/// The zoom of a way in, Fit, the whole photo centred (`docs/gui.md`, When the room or the
/// photo changes), told to the session before the `Open` of any photo the way in opens,
/// so the session, which takes its commands in order, holds it before that photo can go
/// live and its first frame is fitted whenever its decode ends: the session keeps the view
/// across photos until it is sent another (decision 99), as darktable keeps its zoom from
/// one image to the next and fits as the darkroom is entered (`_dev_change_image`,
/// `enter`). The way in fits whether its photo opens or not: it leaves the collection the
/// zoom was carried in.
pub(crate) fn fit_view(zoom: &mut zoom::Zoomed, send: &mut SendCommand<'_>) {
    *zoom = zoom::Zoomed::FIT;
    send(Command::View(zoom.view()));
}

/// The photo open, or opening, closed with the folder left open: the session saves its
/// edit as it saves any photo it leaves and frees it, and the Tools panel shows no photo.
/// With none, nothing.
pub(crate) fn close_photo(mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    if !matches!(mirror.photo, PhotoState::None) {
        send(Command::Close);
        mirror.closing();
    }
}

/// A click on the Browser's empty space leaves no photo active, so the photo waited for
/// opens no more: what was open last, at the start ([`reopened`]), or the one last active
/// in a folder chosen again ([`Remembered::restore`]). A folder still to be chosen on the
/// way back is chosen all the same.
pub(crate) fn stay_closed(reopening: &mut Option<Reopening>, remembered: &mut Remembered) {
    if let Some(reopening) = reopening {
        reopening.photo = None;
    }
    remembered.waiting = None;
}

/// The photo last active in each folder this run, by the folder's path, kept in memory
/// alone, and the one the folder changed to waits to open once its listing holds it
/// ([`change_folder`]).
#[derive(Debug, Default)]
pub(crate) struct Remembered {
    photos: HashMap<PathBuf, PathBuf>,
    pub(crate) waiting: Option<Waiting>,
}

/// A remembered photo to open once the folder the library command numbered `open` lists
/// it, and how many of that folder's photos have been looked through for it.
#[derive(Debug, PartialEq)]
pub(crate) struct Waiting {
    open: u64,
    photo: PathBuf,
    looked: usize,
}

impl Remembered {
    /// Takes in the photo active now, opening or open, as the last active in the folder
    /// shown where it is one of that folder's.
    pub(crate) fn remember(&mut self, mirror: &Mirror) {
        let (Some(photo), Some(folder)) = (mirror.photo.asked(), mirror.folder.shown()) else {
            return;
        };
        if photo.parent() == Some(folder)
            && self.photos.get(folder).map(PathBuf::as_path) != Some(photo)
        {
            self.photos.insert(folder.to_owned(), photo.to_owned());
        }
    }

    /// Opens the photo waited for once the folder chosen lists it, as a click in the
    /// Browser opens one, unless a photo was asked for meanwhile or another folder is; a
    /// listing that ends without it, or a folder that could not be read, ends the wait.
    pub(crate) fn restore(&mut self, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        let asked = !matches!(mirror.photo, PhotoState::None);
        if mirror.folder.latest() != waiting.open || asked {
            self.waiting = None;
            return;
        }
        match &mirror.folder.folder {
            folder::Folder::Opening { .. } => {}
            folder::Folder::Open(listing) => {
                let name = waiting.photo.file_name();
                if listed_since(listing, &mut waiting.looked, name) {
                    let photo = waiting.photo.clone();
                    let open = send(Command::Open(photo.clone()));
                    mirror.opening(photo, open, Instant::now());
                    self.waiting = None;
                } else if listing.done {
                    self.waiting = None;
                }
            }
            _ => self.waiting = None,
        }
    }
}

/// Whether the photos `listing` has listed since the first `looked` hold the one named
/// `name`, `looked` moved past them: a photo waited for is looked for once in each chunk.
fn listed_since(listing: &folder::Listing, looked: &mut usize, name: Option<&OsStr>) -> bool {
    let new = listing.photos.get(*looked..).unwrap_or_default();
    *looked = listing.photos.len();
    new.iter()
        .any(|photo| Some(OsStr::new(&photo.name)) == name)
}

/// How the active folder changes ([`change_folder`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FolderChange {
    /// A way in ([`open_folder`]): the folder becomes Collections' root.
    WayIn,
    /// A folder chosen in Collections' tree ([`choose_folder`]): the root stays.
    Choose,
}

/// The active folder changes to `path` by `change`, as the person asked: the one place the
/// rule that the photo shown is always one of the active folder's is kept (`docs/gui.md`,
/// Collections). The photo open is closed unless it is one of that folder's; then the photo
/// last active there this run, `remembered`, or else the one what was open last, `last`,
/// records for that folder, opens once the folder lists it, at Fit, a way in
/// ([`fit_view`]). With none, or one gone from it, none is shown. A photo that stays keeps
/// its zoom. File › Open… of a raw and the start's reopening open a photo of their own,
/// and go round it.
pub(crate) fn change_folder(
    path: PathBuf,
    change: FolderChange,
    last: Option<&recents::Last>,
    remembered: &mut Remembered,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    // As the library is asked for it, so it compares with the photo's folder.
    let path = std::path::absolute(&path).unwrap_or(path);
    remembered.remember(mirror);
    let photo = mirror.photo.asked();
    let stays = photo.is_some_and(|photo| photo.parent() == Some(path.as_path()));
    if !stays {
        close_photo(mirror, send);
    }
    let kept = last
        .filter(|last| last.folder.as_deref().unwrap_or(&last.path) == path)
        .and_then(|last| last.photo.as_deref())
        .map(|name| path.join(name));
    let photo = remembered.photos.get(&path).cloned().or(kept);
    match change {
        FolderChange::WayIn => open_folder(path, mirror, send),
        FolderChange::Choose => choose_folder(path, mirror, send),
    }
    remembered.waiting = photo.filter(|_| !stays).map(|photo| Waiting {
        open: mirror.folder.latest(),
        photo,
        looked: 0,
    });
    if !stays {
        fit_view(zoom, send);
    }
}

/// Opens the destination of an import that ended having landed the copies `landed`,
/// whether it finished, stopped or was cancelled, as Collections opens a folder: a way in
/// and a recent, the photo open closed, which saves its edit, and none opened, whatever was
/// last active there. Returns the root and the subfolder to choose once it has opened,
/// over several subfolders, the folders of several days taken; nothing opens where none
/// landed.
pub(crate) fn open_destination(
    landed: &[PathBuf],
    last: Option<&recents::Last>,
    remembered: &mut Remembered,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) -> Option<(PathBuf, PathBuf)> {
    let (root, first) = destination(landed)?;
    close_photo(mirror, send);
    let way_in = FolderChange::WayIn;
    change_folder(root.clone(), way_in, last, remembered, zoom, mirror, send);
    // The new photos' folder: no photo opens there, even one active there this run.
    remembered.waiting = None;
    first.map(|first| (root, first))
}

/// Whether `command`, a job the jobs window starts, lands photos whose destination opens
/// as it ends: Try again on an import.
pub(crate) fn lands(command: &Command, jobs: &jobs::Mirror) -> bool {
    matches!(command, Command::RetryJob { job } if jobs.is_import(*job))
}

/// The subfolder to choose now that the destination `pending` waits for has opened, its
/// root a way in, with its `Opened` and recent of its own; none while it opens, and none
/// for good where something else is open or its opening failed.
pub(crate) fn destination_opened(
    pending: &mut Option<(PathBuf, PathBuf)>,
    mirror: &Mirror,
) -> Option<PathBuf> {
    let (root, _) = pending.as_ref()?;
    match &mirror.folder.folder {
        folder::Folder::Opening { path } if path == root => None,
        folder::Folder::Open(listing) if listing.path == *root => {
            pending.take().map(|(_, first)| first)
        }
        _ => {
            *pending = None;
            None
        }
    }
}

/// Chooses `first`, the first day of an import's destination now open
/// ([`destination_opened`]), as Collections' tree chooses a folder, where no photo opens
/// either, even one active there this run.
pub(crate) fn choose_first_day(
    first: PathBuf,
    last: Option<&recents::Last>,
    remembered: &mut Remembered,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let choose = FolderChange::Choose;
    change_folder(first, choose, last, remembered, zoom, mirror, send);
    remembered.waiting = None;
}

/// The folder an import opens as it ends having landed the copies `landed`, and the folder
/// its tree then chooses: their one folder, or over several, their deepest common folder
/// with the first of them chosen. None where none landed.
pub(crate) fn destination(landed: &[PathBuf]) -> Option<(PathBuf, Option<PathBuf>)> {
    let mut folders: Vec<&Path> = landed.iter().filter_map(|copy| copy.parent()).collect();
    folders.sort_unstable();
    folders.dedup();
    let common = import::common(folders.iter().copied())?;
    let chosen = match folders.as_slice() {
        [first, _, ..] if *first != common => Some(first.to_path_buf()),
        _ => None,
    };
    Some((common, chosen))
}

/// Whether each of `paths`, Open Recent's as a menu shows them, can be opened, by place:
/// all but one a check of `recents` found gone. One whose opening failed this run can,
/// which tries again.
pub(crate) fn recent_states(recents: &Recents, paths: &[PathBuf]) -> [Option<bool>; recents::MOST] {
    let mut states = [None; recents::MOST];
    for (state, path) in states.iter_mut().zip(paths) {
        *state = Some(!recents.missing(recents::OpenKind::Folder, path));
    }
    states
}

/// Forgets what was open last where `closed`, the root of the folder File › Close closed,
/// is it: nothing else, so closing a photo opened alone, which has no root, leaves it.
pub(crate) fn forget_last(recents: &mut Recents, closed: Option<&Path>) {
    if closed.is_some() && recents.last().map(|last| last.path.as_path()) == closed {
        recents.set_last(None);
        recents.save();
    }
}

/// The open folder's names, by recent, to tell each from the others: its own name, then
/// the folders it is in, nearest first, as many as it takes for no other recent to have
/// the same, or all it has. A path with no name, a root, is named whole.
pub(crate) fn told_apart(paths: &[&Path]) -> Vec<Vec<String>> {
    let names: Vec<Vec<String>> = paths
        .iter()
        .map(|path| {
            let names: Vec<String> = path
                .components()
                .rev()
                .filter_map(|part| match part {
                    std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect();
            if names.is_empty() {
                vec![path.display().to_string()]
            } else {
                names
            }
        })
        .collect();
    let first = |names: &[String], n: usize| names[..n.min(names.len())].to_vec();
    names
        .iter()
        .enumerate()
        .map(|(i, own)| {
            let shared = |n: usize| {
                names
                    .iter()
                    .enumerate()
                    .any(|(j, other)| j != i && first(other, n) == first(own, n))
            };
            let n = (1..=own.len()).find(|n| !shared(*n)).unwrap_or(own.len());
            first(own, n)
        })
        .collect()
}

/// What was open last, reopening at the start: the library command followed, its root, the
/// folder of its tree to choose once the root has opened, the photo to open once its folder
/// lists it, and how many of that folder's photos have been looked through for it.
#[derive(Debug, PartialEq)]
pub(crate) struct Reopening {
    open: u64,
    root: PathBuf,
    folder: Option<PathBuf>,
    photo: Option<PathBuf>,
    looked: usize,
}

/// What the start opens with no path on the command line and no file from the system:
/// where `on` (`library.reopen_last`), what was open last, `last`: its root at once in
/// folder mode, a way in, the folder of its tree once the root has opened, chosen there as
/// a click in the tree chooses it, and its photo once that folder lists it ([`reopened`]).
/// Nothing is asked of the disk here: a folder that is gone fails as its reading does,
/// and one on a slow share says it is being read.
pub(crate) fn reopen(
    last: Option<&recents::Last>,
    on: bool,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) -> Option<Reopening> {
    let last = last.filter(|_| on)?;
    match last.kind {
        recents::OpenKind::Folder => open_folder(last.path.clone(), mirror, send),
    }
    let folder = last.folder.clone().filter(|folder| *folder != last.path);
    let active = folder.as_deref().unwrap_or(&last.path);
    Some(Reopening {
        open: mirror.folder.latest(),
        root: last.path.clone(),
        photo: last.photo.as_ref().map(|name| active.join(name)),
        folder,
        looked: 0,
    })
}

/// Follows what was open last as it reopens, after the events of a frame. Once the root
/// has opened, the folder of its tree is chosen; once the folder followed lists the photo,
/// it opens, if no photo has been asked for meanwhile. A root that could not be read, or
/// whose reading was cancelled, is closed, so the Viewer says nothing is open, its
/// recent marked; a folder of its tree that could not be is left for the root, chosen
/// again. It ends there, and as another folder is asked for, or the listing ends without
/// the photo.
pub(crate) fn reopened(
    reopening: &mut Option<Reopening>,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let Some(asked) = reopening else {
        return;
    };
    if mirror.folder.latest() != asked.open {
        *reopening = None;
        return;
    }
    match &mirror.folder.folder {
        folder::Folder::Opening { .. } => {}
        folder::Folder::Open(_) if asked.folder.is_some() => {
            let folder = asked.folder.take().unwrap_or_default();
            choose_folder(folder, mirror, send);
            asked.open = mirror.folder.latest();
            asked.looked = 0;
        }
        folder::Folder::Open(listing) => {
            let none_asked = matches!(mirror.photo, PhotoState::None);
            let name = asked.photo.as_deref().and_then(Path::file_name);
            let listed = listed_since(listing, &mut asked.looked, name);
            let waits = name.is_some() && !listing.done;
            match asked.photo.take() {
                // Opened as it is, in the folder shown: no way in, so the tree keeps its root.
                Some(photo) if listed && none_asked => {
                    let open = send(Command::Open(photo.clone()));
                    mirror.opening(photo, open, Instant::now());
                    *reopening = None;
                }
                photo if none_asked && waits => asked.photo = photo,
                _ => *reopening = None,
            }
        }
        folder::Folder::Failed { path, .. } if *path != asked.root => {
            let root = asked.root.clone();
            choose_folder(root, mirror, send);
            *reopening = None;
        }
        folder::Folder::Failed { .. } => {
            let close = send(Command::Library(LibraryCommand::Close));
            mirror.folder.closing(close);
            *reopening = None;
        }
        folder::Folder::None | folder::Folder::Alone { .. } => *reopening = None,
    }
}

/// What was open last, as the app ends with `mirror` and the photo `waiting` for its
/// folder's listing ([`at_exit`]); while it still reopens, `reopening`, as it was, so
/// quitting early drops none of it.
pub(crate) fn keep_at_exit(
    recents: &mut Recents,
    reopening: Option<&Reopening>,
    waiting: Option<&Waiting>,
    mirror: &Mirror,
) {
    if reopening.is_none()
        && let Some(last) = recents.last().cloned()
    {
        recents.set_last(Some(at_exit(last, waiting, mirror)));
    }
}

/// What was open last, `last`, as the app ends with `mirror`: where its root is still the
/// tree's, the folder active in it where that is another, and the photo active there,
/// opening or open but never one whose open failed, or else the one `waiting` for that
/// folder's listing; else `last` as it was, so a photo opened alone, or another folder,
/// leaves it.
fn at_exit(last: recents::Last, waiting: Option<&Waiting>, mirror: &Mirror) -> recents::Last {
    if mirror.folder.root() != Some(last.path.as_path()) {
        return last;
    }
    let active = mirror.folder.shown().map(Path::to_owned);
    let waited = waiting
        .filter(|waiting| waiting.open == mirror.folder.latest())
        .map(|waiting| waiting.photo.as_path());
    let photo = mirror.photo.asked().or(waited);
    let photo = photo.filter(|photo| photo.parent() == active.as_deref());
    let name = photo.and_then(Path::file_name);
    recents::Last {
        folder: active.filter(|active| *active != last.path),
        photo: name.map(|name| name.to_string_lossy().into_owned()),
        ..last
    }
}

/// What an open dialog's answer or a drop opens, or the path it refuses and why.
pub(crate) type Opening = Result<Opens, (PathBuf, dropped::Refusal)>;

/// What `chosen`, an open dialog's answer, opens: for Open…, what a drop of the files
/// chosen would, told by their names (`dropped::chosen`), so a library's file or another
/// typed into the dialog is refused as a drop of it is; the folder chosen; for Locate…,
/// the folder chosen, which the missing recent now points to. None for an answer with no
/// path.
pub(crate) fn answered(shell: &mut Shell, chosen: dialogs::Chosen) -> Option<Opening> {
    let dialogs::Chosen { pick, paths } = chosen;
    match pick {
        // The Export tool's, which opens nothing ([`App::export_destination`]), and the
        // workspace files', which the app takes before they get here
        // ([`App::workspace_file_chosen`]).
        dialogs::Pick::Destination(_)
        | dialogs::Pick::ImportFolder { .. }
        | dialogs::Pick::ImportWorkspace(_)
        | dialogs::Pick::ExportWorkspace { .. } => None,
        dialogs::Pick::Files => dropped::chosen(&paths).map(dropped_opens),
        dialogs::Pick::Folder => paths.into_iter().next().map(|p| Ok(Opens::Folder(p))),
        dialogs::Pick::Locate(from) => {
            let to = paths.into_iter().next()?;
            Some(Ok(Opens::Folder(shell.located(&from, to))))
        }
    }
}

/// What a drop opens: the folder, or the raws alone, together, the first active; or the
/// first path, with why nothing opens.
pub(crate) fn dropped_opens(dropped: dropped::Dropped) -> Opening {
    match dropped {
        dropped::Dropped::Folder(path) => Ok(Opens::Folder(path)),
        dropped::Dropped::Raws { first, others } => Ok(Opens::Photos(
            std::iter::once(first).chain(others).collect(),
        )),
        dropped::Dropped::Refused { path, why } => Err((path, why)),
    }
}

#[cfg(test)]
mod tests;
