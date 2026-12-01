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

use apertrust_engine::gpu::GpuContext;
use apertrust_engine::session::{Event, LibraryEvent};

use super::*;
use crate::mirror::{Reaction, Shown};
use crate::testing::opening::{
    any_zoom, at_with_its_photo, fitted, folder_opened, kept_last, last, listed, sender, told_alone,
};
use crate::{collections, opened, shows_start};

/// A photo opened by File › Open…, a drop or Open With from the folder already open, or
/// from inside its tree, or elsewhere, opens alone all the same (decision 46): the
/// folder is closed through the library, by the photos told the session, Collections
/// loses its root and tree, the Browser holds the photo by itself, and nothing reaches
/// the recents, what was open last staying as it was; what the folder's reading still
/// sends changes nothing.
#[test]
fn a_photo_opened_from_the_folder_open_opens_alone() {
    let joins = |reactions: Vec<Reaction>| {
        reactions
            .into_iter()
            .filter_map(|reaction| match reaction {
                Reaction::FolderOpened(path) => Some(path),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let kept = recents::Last {
        kind: recents::OpenKind::Folder,
        path: PathBuf::from("/photos/AT"),
        folder: None,
        photo: Some("R0001176.DNG".to_owned()),
    };
    for chosen in ["R0001175.DNG", "Other/x.dng", "../Else/y.dng"] {
        let (mut m, mut sent, _, at) = at_with_its_photo();
        let before = sent.len();
        let raw = at.join(chosen);
        open_alone(
            vec![raw.clone()],
            &mut any_zoom(),
            &mut m,
            &mut sender(&mut sent),
        );
        let told = told_alone(std::slice::from_ref(&raw));
        assert_eq!(
            sent[before..],
            [told, fitted(), Command::Open(raw.clone())],
            "{chosen}"
        );
        assert_eq!((m.folder.root(), m.folder.shown()), (None, None));
        assert_eq!(m.folder.alone_paths(), std::slice::from_ref(&raw));
        assert_eq!(photo_shown(&m), Some(raw.as_path()));
        let mut reactions = m.apply(listed(1, &["R0001177.DNG"], true));
        reactions.extend(m.apply(folder_opened(1, &at)));
        // The thumbnails asked for from now on are the photos' command's.
        assert_eq!(m.folder.latest(), before as u64 + 1);
        assert!(joins(reactions).is_empty(), "{chosen}");
        assert!(matches!(m.folder.folder, folder::Folder::Alone { .. }));
        assert_eq!(m.folder.photos().len(), 1);
        assert_eq!(m.folder.active_shown(), Some(0));
        assert_eq!(at_exit(kept.clone(), None, &m), kept, "{chosen}");
    }
}

/// At the start with nothing named, what was open last reopens while the setting is
/// on: its folder at once, its photo once the folder lists it. Off, or with nothing
/// kept, nothing opens.
#[test]
fn what_was_open_last_reopens_with_its_photo_once_listed() {
    let kept = last(Some("b.ARW"));
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    assert_eq!(
        reopen(Some(&kept), false, &mut m, &mut sender(&mut sent)),
        None
    );
    assert_eq!(reopen(None, true, &mut m, &mut sender(&mut sent)), None);
    assert!(sent.is_empty());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    let source = Source::Folder(kept.path.clone());
    assert_eq!(sent, [Command::Library(LibraryCommand::Open(source))]);
    // A way in: the tree's root.
    assert_eq!(m.folder.root(), Some(kept.path.as_path()));
    // Reading: nothing more yet; listed in chunks, the photo opens once it comes.
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    m.apply(listed(1, &["a.ARW"], false));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 1);
    assert!(reopening.is_some());
    m.apply(listed(1, &["b.ARW", "c.ARW"], false));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent[1..], [Command::Open(kept.path.join("b.ARW"))]);
    assert_eq!(reopening, None);
}

/// The round trip: a subfolder chosen in the tree and a photo active in it, kept as the
/// app ends, reopen as they were, the root opened as a way in, the subfolder chosen as
/// a click in the tree chooses it, and the photo opened once listed; ending then keeps
/// the same. A subfolder that is gone leaves the root, chosen again.
#[test]
fn a_subfolder_chosen_and_its_photo_come_back_with_the_root() {
    let kept = kept_last(Some("Day 1"), Some("b.ARW"));
    let day = kept.path.join("Day 1");
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    let chosen = Command::Library(LibraryCommand::Open(Source::Folder(day.clone())));
    assert_eq!(sent[1..], [chosen]);
    assert_eq!(m.folder.root(), Some(kept.path.as_path()));
    m.apply(folder_opened(2, &day));
    m.apply(listed(2, &["a.ARW", "b.ARW"], true));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent[2..], [Command::Open(day.join("b.ARW"))]);
    assert_eq!(reopening, None);
    assert_eq!(m.folder.root(), Some(kept.path.as_path()));
    assert_eq!(at_exit(last(None), None, &m), kept);
    // The subfolder gone: the root is chosen again, and no photo opens.
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    m.apply(Event::Library(LibraryEvent::Failed {
        open: 2,
        reason: "No such folder".to_owned(),
    }));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    let root = Command::Library(LibraryCommand::Open(Source::Folder(kept.path.clone())));
    assert_eq!(sent[2..], [root]);
    assert_eq!(reopening, None);
}

/// A click on the Browser's empty space while a photo waits to reopen leaves it closed:
/// what was open last, its folder still read, and the photo last active in a folder
/// chosen again.
#[test]
fn a_click_on_empty_space_leaves_the_photo_waited_for_closed() {
    let kept = last(Some("b.ARW"));
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    m.apply(listed(1, &["a.ARW"], false));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    stay_closed(&mut reopening, &mut Remembered::default());
    m.apply(listed(1, &["b.ARW"], true));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 1);
    assert_eq!(reopening, None);

    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    let new = at.join("New 1");
    for folder in [new, at.clone()] {
        let change = FolderChange::Choose;
        let send = &mut sender(&mut sent);
        change_folder(
            folder,
            change,
            None,
            &mut remembered,
            &mut any_zoom(),
            &mut m,
            send,
        );
    }
    assert!(remembered.waiting.is_some());
    let (before, listing) = (sent.len(), m.folder.latest());
    stay_closed(&mut None, &mut remembered);
    m.apply(folder_opened(listing, &at));
    m.apply(listed(listing, &["R0001176.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), before);
    assert_eq!(photo_shown(&m), None);
}

/// What the end keeps: the root's folder and photo while the root is the tree's, the
/// photo opening or open but never one whose open failed, and nothing of another root.
#[test]
fn the_end_keeps_the_active_folder_and_photo_never_a_failed_one() {
    let root = PathBuf::from("/photos/Wedding");
    let mut m = crate::testing::mirror::mirror();
    let mut sent = Vec::new();
    open_folder(root.clone(), &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &root));
    assert_eq!(at_exit(last(Some("a.ARW")), None, &m), last(None));
    m.opening(root.join("b.ARW"), 2, Instant::now());
    assert_eq!(at_exit(last(None), None, &m), last(Some("b.ARW")));
    m.apply(Event::Failed(
        apertrust_engine::session::SessionError::Open {
            open: 2,
            error: Box::new(apertrust_engine::session::SessionError::Stopped),
        },
    ));
    assert!(matches!(m.photo, PhotoState::Failed { .. }));
    assert_eq!(at_exit(last(Some("b.ARW")), None, &m), last(None));
    // Another root: what was kept stays.
    let other = recents::Last {
        path: PathBuf::from("/photos/Other"),
        ..last(Some("c.ARW"))
    };
    assert_eq!(at_exit(other.clone(), None, &m), other);
}

/// The reopened folder's photo waits for nothing: a photo asked for meanwhile wins, a
/// listing that ends without it ends the wait, and a folder with no photo kept opens
/// none.
#[test]
fn a_photo_asked_for_meanwhile_or_gone_from_the_folder_is_not_reopened() {
    let kept = last(Some("b.ARW"));
    // Finder's file, or a click, before the listing reaches the photo.
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    open_listed(kept.path.join("a.ARW"), &mut m, &mut sender(&mut sent));
    m.apply(listed(1, &["a.ARW", "b.ARW"], true));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(reopening, None);
    // Gone from the folder.
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    m.apply(listed(1, &["a.ARW"], true));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 1);
    assert_eq!(reopening, None);
    // No photo kept.
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&last(None)), true, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!((sent.len(), reopening), (1, None));
    // Another folder opened over it, as Finder's file's.
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    open_folder(
        PathBuf::from("/photos/Other"),
        &mut m,
        &mut sender(&mut sent),
    );
    m.apply(folder_opened(2, Path::new("/photos/Other")));
    m.apply(listed(2, &["b.ARW"], true));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!((sent.len(), reopening), (2, None));
}

/// Open… from photos alone opens the photos chosen alone in their place, another of
/// the folder's or the one alone again, no folder listed behind them.
#[test]
fn open_from_a_photo_alone_opens_the_photos_chosen_alone() {
    for chosen in ["/photos/b.ARW", "/photos/a.ARW"] {
        let mut m = crate::testing::mirror::mirror();
        let mut sent = Vec::new();
        let alone = vec![PathBuf::from("/photos/a.ARW")];
        open_alone(alone, &mut any_zoom(), &mut m, &mut sender(&mut sent));
        let chosen = PathBuf::from(chosen);
        let others = PathBuf::from("/trips/c.ARW");
        let paths = vec![chosen.clone(), others.clone()];
        open_alone(
            paths.clone(),
            &mut any_zoom(),
            &mut m,
            &mut sender(&mut sent),
        );
        assert_eq!(
            sent[3..],
            [told_alone(&paths), fitted(), Command::Open(chosen.clone())]
        );
        assert_eq!(m.folder.alone_paths(), [chosen, others]);
        assert_eq!(m.folder.shown(), None);
    }
}

/// Photos opened alone again keep the thumbnails that came for those still among them,
/// and take the new set's in its command's number.
#[test]
fn photos_alone_opened_again_keep_the_thumbnails_of_those_still_among_them() {
    let mut m = crate::testing::mirror::mirror();
    let mut sent = Vec::new();
    let [a, b, c] = ["/photos/a.ARW", "/photos/b.ARW", "/trips/c.ARW"].map(PathBuf::from);
    open_alone(
        vec![a, b.clone()],
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    let thumbnail = |open, path: &PathBuf| {
        Event::Library(LibraryEvent::PhotoThumbnail {
            open,
            path: path.clone(),
            size: 256,
            image: None,
        })
    };
    m.apply(thumbnail(m.folder.latest(), &b));
    let key = folder::CellKey::Path(b.clone());
    assert!(m.folder.thumbnail(&key, 256).is_some());
    open_alone(
        vec![b, c.clone()],
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert!(m.folder.thumbnail(&key, 256).is_some(), "b's stays");
    // Before the photo's open and the view.
    assert_eq!(m.folder.latest(), sent.len() as u64 - 2);
    m.apply(thumbnail(m.folder.latest(), &c));
    assert!(m.folder.thumbnail(&folder::CellKey::Path(c), 256).is_some());
}

/// Photos opened alone, by any route, from two folders: the session is told them, as its
/// collection, then the first opens; nothing is listed, and nothing of the photo's
/// own events reaches the recents, which a folder's opening alone adds to
/// (`Reaction::FolderOpened`); the recents' file stays as it was. The Browser holds
/// just them, and a click on another opens it, the photos staying. With none, nothing.
#[test]
fn photos_alone_are_told_the_session_and_leave_the_recents_untouched() {
    let scratch = crate::testing::settings::Folder::new("alone-recents");
    let file = scratch.0.join("state.toml");
    let (mut recents, _) = Recents::open(file.clone(), Vec::new);
    recents.flush();
    let before = std::fs::read(&file).ok();
    let mut m = crate::testing::mirror::mirror();
    let (a, b) = (
        PathBuf::from("/photos/a.ARW"),
        PathBuf::from("/trips/b.ARW"),
    );
    let mut sent = Vec::new();
    open_alone(
        vec![a.clone(), b.clone()],
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(
        sent,
        [
            told_alone(&[a.clone(), b.clone()]),
            fitted(),
            Command::Open(a.clone())
        ]
    );
    // The open after the library's and the view.
    let open = m.photo.open().expect("the photo opening");
    assert_eq!(open, 3);
    let mut reactions = m.apply(Event::Opened(crate::testing::mirror::photo(open)));
    reactions.extend(m.apply(Event::Values(crate::testing::mirror::report(1.0, open))));
    for reaction in reactions {
        if let Reaction::FolderOpened(path) = reaction {
            recents.opened(recents::OpenKind::Folder, path);
            recents.save();
        }
    }
    recents.flush();
    assert_eq!(recents.entries().count(), 0);
    assert_eq!(std::fs::read(&file).ok(), before);
    assert_eq!(m.folder.photos().len(), 2);
    assert_eq!((m.folder.root(), m.folder.shown()), (None, None));
    assert_eq!(m.folder.active_shown(), Some(0));
    open_listed(b.clone(), &mut m, &mut sender(&mut sent));
    assert_eq!(sent[3..], [Command::Open(b.clone())]);
    assert_eq!(m.folder.alone_paths(), [a, b]);
    assert_eq!(m.folder.active_shown(), Some(1));
    let mut none = Vec::new();
    open_alone(Vec::new(), &mut any_zoom(), &mut m, &mut sender(&mut none));
    assert!(none.is_empty());
}

/// File › Close: the photo closed through the session, which saves its edit, and the
/// folder closed, so nothing is open and the start window shows in place of the main
/// window; what the photo closed still sends is dropped. With nothing open, nothing is
/// sent.
#[test]
fn close_closes_the_photo_and_the_folder_and_shows_the_start_window() {
    let mut m = crate::testing::mirror::mirror();
    let mut sent = Vec::new();
    let folder = PathBuf::from("/photos");
    open_folder(folder.clone(), &mut m, &mut sender(&mut sent));
    open_listed(folder.join("a.ARW"), &mut m, &mut sender(&mut sent));
    m.apply(Event::Opened(crate::testing::mirror::photo(2)));
    assert!(!shows_start(opened(&m), false, false, false));
    sent.clear();
    close(&mut Remembered::default(), &mut m, &mut sender(&mut sent));
    assert_eq!(
        sent,
        [Command::Close, Command::Library(LibraryCommand::Close)]
    );
    assert!(shows_start(opened(&m), false, false, false));
    assert!(matches!(m.photo, PhotoState::None));
    assert_eq!(m.folder.folder, folder::Folder::None);
    // Collections' tree has no root after it.
    assert_eq!(m.folder.root(), None);
    assert_eq!(
        collections::Empty::of(&m.folder.folder),
        collections::Empty::Start
    );
    m.apply(Event::Values(crate::testing::mirror::report(1.0, 3)));
    assert_eq!(m.shown(), Shown::Nothing);
    assert!(matches!(m.photo, PhotoState::None));
    // Another photo opened takes its events again.
    let mut more = Vec::new();
    open_listed(folder.join("a.ARW"), &mut m, &mut sender(&mut more));
    m.apply(Event::Opened(crate::testing::mirror::photo(1)));
    assert!(matches!(m.photo, PhotoState::Open(_)));
    // Nothing open: nothing to close.
    let mut nothing = crate::testing::mirror::mirror();
    let mut none = Vec::new();
    close(
        &mut Remembered::default(),
        &mut nothing,
        &mut sender(&mut none),
    );
    assert!(none.is_empty());
}

/// Choosing another folder in Collections' tree closes the photo of the folder left,
/// through the session's `Close` alone, the folder staying: an empty subfolder, or one
/// with photos and none remembered, shows no photo, the editing tabs as with none
/// active, and what was open last keeps the folder with no photo.
#[test]
fn a_folder_chosen_in_the_tree_shows_no_photo_of_the_folder_left() {
    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    let new = at.join("New 1");
    change_folder(
        new.clone(),
        FolderChange::Choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    let chosen = Command::Library(LibraryCommand::Open(Source::Folder(new.clone())));
    assert_eq!(sent[2..], [Command::Close, chosen, fitted()]);
    assert_eq!(photo_shown(&m), None);
    assert_eq!(m.shown(), Shown::Nothing);
    m.apply(folder_opened(4, &new));
    m.apply(listed(4, &[], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 5);
    assert_eq!(
        collections::Empty::of(&m.folder.folder),
        collections::Empty::NoRaws { subfolders: false }
    );
    assert_eq!(m.folder.root(), Some(at.as_path()));
    let kept = recents::Last {
        kind: recents::OpenKind::Folder,
        path: at.clone(),
        folder: None,
        photo: Some("R0001176.DNG".to_owned()),
    };
    let left = at_exit(kept.clone(), None, &m);
    assert_eq!((left.folder, left.photo), (Some(new.clone()), None));

    // One with photos and none remembered: none shown, and none opened once listed.
    let day = at.join("Day 2");
    change_folder(
        day.clone(),
        FolderChange::Choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(sent.len(), 7, "nothing to close: {sent:?}");
    m.apply(folder_opened(6, &day));
    m.apply(listed(6, &["a.DNG", "b.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 7);
    assert_eq!(photo_shown(&m), None);
    assert_eq!(
        collections::Empty::of(&m.folder.folder),
        collections::Empty::NoneChosen
    );
}

/// Going back to a folder opens the photo last active in it this run, as a click in the
/// Browser does, once its listing holds it and not before; one gone from it shows
/// none. What was open last then agrees.
#[test]
fn a_folder_chosen_again_reopens_its_photo_once_listed() {
    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    let new = at.join("New 1");
    change_folder(
        new.clone(),
        FolderChange::Choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    m.apply(folder_opened(4, &new));
    m.apply(listed(4, &[], true));
    remembered.restore(&mut m, &mut sender(&mut sent));

    // Back to AT: nothing opens while it is read, nor before its listing holds the
    // photo; then it opens.
    change_folder(
        at.clone(),
        FolderChange::Choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(sent.len(), 7);
    // Quitting meanwhile keeps the photo waited for, not the folder without it.
    let new_kept = recents::Last {
        kind: recents::OpenKind::Folder,
        path: at.clone(),
        folder: Some(new.clone()),
        photo: None,
    };
    let waits = at_exit(new_kept, remembered.waiting.as_ref(), &m);
    assert_eq!(
        (waits.folder, waits.photo.as_deref()),
        (None, Some("R0001176.DNG"))
    );
    remembered.restore(&mut m, &mut sender(&mut sent));
    m.apply(folder_opened(6, &at));
    m.apply(listed(6, &["R0001175.DNG"], false));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 7);
    assert_eq!(photo_shown(&m), None);
    m.apply(listed(6, &["R0001176.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    let photo = at.join("R0001176.DNG");
    assert_eq!(sent[7..], [Command::Open(photo.clone())]);
    assert_eq!(photo_shown(&m), Some(photo.as_path()));
    let kept = recents::Last {
        kind: recents::OpenKind::Folder,
        path: at.clone(),
        folder: Some(new.clone()),
        photo: None,
    };
    let back = at_exit(kept, None, &m);
    assert_eq!(
        (back.folder, back.photo.as_deref()),
        (None, Some("R0001176.DNG"))
    );

    // The photo gone from AT by the next time: none shown.
    change_folder(
        new.clone(),
        FolderChange::Choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    m.apply(folder_opened(10, &new));
    m.apply(listed(10, &[], true));
    change_folder(
        at.clone(),
        FolderChange::Choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    m.apply(folder_opened(12, &at));
    m.apply(listed(12, &["R0001175.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 13, "{sent:?}");
    assert_eq!(photo_shown(&m), None);
    assert_eq!(remembered.waiting, None);
}

/// [`at_with_its_photo`], then `New 1` chosen and listed, then AT chosen again, its
/// photo waited for, AT's open numbered 6, its view 7.
fn waiting_for_at() -> (Mirror, Vec<Command>, Remembered, PathBuf) {
    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    for folder in [at.join("New 1"), at.clone()] {
        change_folder(
            folder,
            FolderChange::Choose,
            None,
            &mut remembered,
            &mut any_zoom(),
            &mut m,
            &mut sender(&mut sent),
        );
        if sent.len() == 5 {
            m.apply(folder_opened(4, &at.join("New 1")));
            m.apply(listed(4, &[], true));
            remembered.restore(&mut m, &mut sender(&mut sent));
        }
    }
    assert_eq!(sent.len(), 7);
    assert!(remembered.waiting.is_some());
    (m, sent, remembered, at)
}

/// The photo waited for gives way: to a photo asked for meanwhile, to another folder
/// chosen before its listing, whose stale listing then opens nothing, and to a folder
/// that could not be read.
#[test]
fn a_photo_waited_for_gives_way_to_what_the_person_asks_and_to_a_failure() {
    // A cell clicked before the listing holds it.
    let (mut m, mut sent, mut remembered, at) = waiting_for_at();
    let clicked = at.join("R0001175.DNG");
    open_listed(clicked.clone(), &mut m, &mut sender(&mut sent));
    assert_eq!(sent[7..], [Command::Open(clicked.clone())]);
    m.apply(folder_opened(6, &at));
    m.apply(listed(6, &["R0001175.DNG", "R0001176.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 8, "{sent:?}");
    assert_eq!(photo_shown(&m), Some(clicked.as_path()));

    // Another folder chosen before AT's listing comes: its listing then is stale.
    let (mut m, mut sent, mut remembered, at) = waiting_for_at();
    let new = at.join("New 1");
    let choose = FolderChange::Choose;
    change_folder(
        new.clone(),
        choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(remembered.waiting, None);
    m.apply(folder_opened(6, &at));
    m.apply(listed(6, &["R0001176.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    m.apply(folder_opened(8, &new));
    m.apply(listed(8, &[], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent.len(), 9, "{sent:?}");
    assert_eq!(photo_shown(&m), None);

    // AT could not be read.
    let (mut m, mut sent, mut remembered, _) = waiting_for_at();
    m.apply(Event::Library(LibraryEvent::Failed {
        open: 6,
        reason: "No such folder".to_owned(),
    }));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!((sent.len(), remembered.waiting), (7, None));
}

/// What the session still sends of the photo closed as the folder changed is dropped:
/// the photo stays closed, and the wait for the next still opens its photo.
#[test]
fn the_closed_photo_s_late_events_change_nothing() {
    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    let new = at.join("New 1");
    let choose = FolderChange::Choose;
    change_folder(
        new.clone(),
        choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    // The photo was opened by command 2.
    m.apply(Event::Opened(crate::testing::mirror::photo(2)));
    m.apply(Event::Values(crate::testing::mirror::report(1.0, 2)));
    assert_eq!(photo_shown(&m), None);
    assert_eq!(m.shown(), Shown::Nothing);
    m.apply(folder_opened(4, &new));
    m.apply(listed(4, &[], true));
    change_folder(
        at.clone(),
        choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    m.apply(folder_opened(6, &at));
    m.apply(listed(6, &["R0001176.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    let photo = at.join("R0001176.DNG");
    assert_eq!(sent[7..], [Command::Open(photo.clone())]);
    assert_eq!(photo_shown(&m), Some(photo.as_path()));
}

/// Open This Folder from a photo alone keeps the photo, which is that folder's; and a
/// folder named by a relative path is the photo's absolute folder.
#[test]
fn the_photo_s_own_folder_keeps_it_whatever_its_path_is_written_as() {
    let mut m = crate::testing::mirror::mirror();
    let alone = vec![PathBuf::from("/photos/a.ARW")];
    open_alone(alone, &mut any_zoom(), &mut m, &mut sender(&mut Vec::new()));
    let (mut sent, mut remembered) = (Vec::new(), Remembered::default());
    let folder = PathBuf::from("/photos");
    let way_in = FolderChange::WayIn;
    change_folder(
        folder.clone(),
        way_in,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(
        sent,
        [Command::Library(LibraryCommand::Open(Source::Folder(
            folder
        )))]
    );
    assert_eq!(photo_shown(&m), Some(Path::new("/photos/a.ARW")));
    assert_eq!(remembered.waiting, None);

    let relative = PathBuf::from("relative-photos");
    let absolute = std::path::absolute(&relative).unwrap();
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    open_folder(relative.clone(), &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &absolute));
    m.apply(listed(1, &["x.ARW"], true));
    let photo = absolute.join("x.ARW");
    open_listed(photo.clone(), &mut m, &mut sender(&mut sent));
    let choose = FolderChange::Choose;
    change_folder(
        relative,
        choose,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert!(!sent.contains(&Command::Close), "{sent:?}");
    assert_eq!(photo_shown(&m), Some(photo.as_path()));
}

/// File › Close forgets the photos remembered this run, as it forgets what was open
/// last: the folder opened again waits for none.
#[test]
fn close_forgets_the_photos_remembered_this_run() {
    let (mut m, mut sent, mut remembered, at) = waiting_for_at();
    close(&mut remembered, &mut m, &mut sender(&mut sent));
    assert!(remembered.photos.is_empty());
    assert_eq!(remembered.waiting, None);
    let way_in = FolderChange::WayIn;
    change_folder(
        at,
        way_in,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(remembered.waiting, None);
}

/// The folder's reading cancelled from the jobs window while its photo waits ends the
/// wait: nothing opens.
#[test]
fn a_reading_cancelled_while_its_photo_waits_ends_the_wait() {
    use apertrust_engine::jobs::{Message, Progress, Queue, State};
    let (mut m, mut sent, mut remembered, _) = waiting_for_at();
    let job = crate::testing::jobs::ids(1)[0];
    let added = apertrust_engine::session::JobEvent::Added {
        job,
        kind: "folder",
        queue: Some(Queue::UserBackground),
        title: Message::new("job-folder"),
        cancellable: true,
        destination: None,
        detail: None,
        progress: Progress::default(),
        retries: None,
        quiet: false,
    };
    let cancelled = apertrust_engine::session::JobEvent::Ended {
        job,
        state: State::Cancelled,
        outcome: None,
        failure: None,
        at: std::time::SystemTime::UNIX_EPOCH,
        offers: Vec::new(),
    };
    m.apply(Event::Job {
        event: added,
        command: Some(6),
    });
    m.apply(Event::Job {
        event: cancelled,
        command: None,
    });
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!((sent.len(), remembered.waiting), (7, None));
    assert_eq!(photo_shown(&m), None);
}

/// A way in, as Open Folder…, Open Recent, Collections' recents or a dropped folder
/// open one, follows the same rule as the tree: the photo of the folder left closes,
/// and the photo last active in the folder opened this run opens once it is listed.
#[test]
fn a_folder_opened_as_a_way_in_shows_its_own_photo_or_none() {
    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    // Open Folder… of another folder.
    let other = PathBuf::from("/photos/Other");
    let way_in = FolderChange::WayIn;
    change_folder(
        other.clone(),
        way_in,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    let opened = Command::Library(LibraryCommand::Open(Source::Folder(other.clone())));
    assert_eq!(sent[2..], [Command::Close, opened, fitted()]);
    assert_eq!(photo_shown(&m), None);
    assert_eq!(m.folder.root(), Some(other.as_path()));
    m.apply(folder_opened(4, &other));
    m.apply(listed(4, &["x.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!((sent.len(), photo_shown(&m)), (5, None));
    // AT again from a recent: its photo opens once listed, the folder a way in.
    change_folder(
        at.clone(),
        way_in,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(sent.len(), 7, "nothing to close: {sent:?}");
    m.apply(folder_opened(6, &at));
    m.apply(listed(6, &["R0001175.DNG", "R0001176.DNG"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    let photo = at.join("R0001176.DNG");
    assert_eq!(sent[7..], [Command::Open(photo.clone())]);
    assert_eq!(photo_shown(&m), Some(photo.as_path()));
    assert_eq!(m.folder.root(), Some(at.as_path()));
    // Open This Folder, or the folder opened again: its own photo stays as it is.
    change_folder(
        at.clone(),
        way_in,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(sent.len(), 9, "nothing closed: {sent:?}");
    assert_eq!(photo_shown(&m), Some(photo.as_path()));
    assert_eq!(remembered.waiting, None);
}

/// A recent not opened this run waits for the photo what was open last records for it,
/// where that is the folder opened; a photo it records in a subfolder is not that
/// folder's, and none is shown.
#[test]
fn a_recent_not_opened_this_run_shows_the_photo_kept_for_it() {
    let (mut m, mut sent, mut remembered, _) = at_with_its_photo();
    let kept = last(Some("b.ARW"));
    let way_in = FolderChange::WayIn;
    change_folder(
        kept.path.clone(),
        way_in,
        Some(&kept),
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(sent[2], Command::Close);
    m.apply(folder_opened(4, &kept.path));
    m.apply(listed(4, &["a.ARW", "b.ARW"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert_eq!(sent[5..], [Command::Open(kept.path.join("b.ARW"))]);

    let (mut m, mut sent, mut remembered, _) = at_with_its_photo();
    let in_day = kept_last(Some("Day 1"), Some("b.ARW"));
    let path = in_day.path.clone();
    change_folder(
        path,
        way_in,
        Some(&in_day),
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(remembered.waiting, None);
    assert_eq!(photo_shown(&m), None);
}

/// Through a real session: a way in opens the folder as the root and enters the
/// recents; a folder chosen in its tree is opened by the library, the Browser showing
/// it, but the root stays and its `Opened` asks nothing of the recents.
#[test]
fn a_folder_chosen_in_the_tree_is_opened_but_keeps_the_root_and_the_recents() {
    use apertrust_engine::gpu::GpuOptions;
    use apertrust_engine::session::LibraryEvent;
    let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
        eprintln!("no GPU adapter: a session needs one");
        return;
    };
    let (woken, wakes) = std::sync::mpsc::channel();
    let session = apertrust_engine::session::testing::start(
        gpu,
        apertrust_operations::OPERATIONS,
        apertrust_tools::TOOLS,
        "0.4.0+12~g1a2b3c4",
        move || {
            let _ = woken.send(());
        },
    );
    let mut mirror = Mirror::new(apertrust_tools::TOOLS, jobs::Mirror::new(None));
    let root = std::env::temp_dir().join(format!("apertrust-app-choose-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let day = root.join("Day 1");
    std::fs::create_dir_all(&day).unwrap();
    // The reactions to the session's events, but the jobs', until the open numbered `open`
    // says it has opened.
    let until_opened = |mirror: &mut Mirror, open: u64| {
        let deadline = Instant::now() + std::time::Duration::from_secs(60);
        let mut reactions = Vec::new();
        loop {
            assert!(Instant::now() < deadline, "opened in time");
            let _ = wakes.recv_timeout(std::time::Duration::from_millis(50));
            let mut done = false;
            for event in session.events() {
                done |= matches!(&event, Event::Library(LibraryEvent::Opened { open: o, .. }) if *o == open);
                let folders = mirror.apply(event).into_iter();
                reactions.extend(folders.filter(|r| !matches!(r, Reaction::Jobs(_))));
            }
            if done {
                return reactions;
            }
        }
    };

    open_folder(root.clone(), &mut mirror, &mut |c| session.send(c));
    let way_in = mirror.folder.latest();
    let opened = until_opened(&mut mirror, way_in);
    assert_eq!(opened, [Reaction::FolderOpened(root.clone())]);

    choose_folder(day.clone(), &mut mirror, &mut |c| session.send(c));
    let chosen = mirror.folder.latest();
    assert_eq!(mirror.folder.root(), Some(root.as_path()));
    let reactions = until_opened(&mut mirror, chosen);
    assert!(reactions.is_empty(), "{reactions:?}");
    // The library opened the chosen folder for the Browser.
    let folder::Folder::Open(listing) = &mirror.folder.folder else {
        panic!("{:?}", mirror.folder.folder);
    };
    assert_eq!(listing.path, day);
    assert_eq!(mirror.folder.root(), Some(root.as_path()));
    drop(session);
    let _ = std::fs::remove_dir_all(&root);
}

/// Decision 85: an import's destination opens as a way in: the photo open closed first,
/// which saves its edit, the root opened, a recent once its `Opened` comes, and over two
/// days taken the first chosen only then, so the root's open is neither cancelled nor
/// filtered; no photo last active there reopens. A cancel that landed one photo opens
/// its folder; an import that landed none opens nothing and sends nothing.
#[test]
fn an_import_s_destination_opens_as_a_way_in_with_the_first_day_chosen_once_open() {
    let (mut m, mut sent, mut remembered, _) = at_with_its_photo();
    let base = PathBuf::from("/photos/Apertrust");
    let landed = [
        base.join("20261116_Trip/B.RAF"),
        base.join("20261115_Trip/A.RAF"),
    ];
    let before = sent.len();
    let mut pending = open_destination(
        &landed,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    let open_root = Command::Library(LibraryCommand::Open(Source::Folder(base.clone())));
    assert_eq!(sent[before..before + 2], [Command::Close, open_root]);
    let first = base.join("20261115_Trip");
    assert_eq!(pending, Some((base.clone(), first.clone())));
    assert!(remembered.waiting.is_none());
    // Nothing is chosen while the root opens.
    assert_eq!(destination_opened(&mut pending, &m), None);
    let opened = m.apply(folder_opened(before as u64 + 2, &base));
    assert!(
        opened.contains(&Reaction::FolderOpened(base.clone())),
        "{opened:?}"
    );
    assert_eq!(destination_opened(&mut pending, &m), Some(first.clone()));
    assert_eq!(pending, None);
    // The first day chosen opens no photo once listed, even one active there this run.
    let photo = first.join("A.RAF");
    remembered.photos.insert(first.clone(), photo.clone());
    let chosen = sent.len() as u64 + 1;
    choose_first_day(
        first.clone(),
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    let choose = Command::Library(LibraryCommand::Open(Source::Folder(first.clone())));
    assert_eq!(sent[chosen as usize - 1], choose);
    m.apply(folder_opened(chosen, &first));
    m.apply(listed(chosen, &["A.RAF"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert!(!sent.contains(&Command::Open(photo)), "{sent:?}");

    // A cancel after one photo: its folder opens, nothing to choose after.
    let (mut m, mut sent, mut remembered, _) = at_with_its_photo();
    let wedding = base.join("20261115_Wedding");
    let pending = open_destination(
        &[wedding.join("A.RAF")],
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(pending, None);
    let open = Command::Library(LibraryCommand::Open(Source::Folder(wedding)));
    assert!(sent.contains(&open));

    // Nothing landed: the folder open stays, nothing sent.
    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    let before = sent.len();
    let none = open_destination(
        &[],
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!((none, sent.len()), (None, before));
    assert_eq!(m.folder.root(), Some(at.as_path()));
}

/// Decision 85: Try again on an import lands photos whose destination opens, its copies
/// kept by its own number; Try again on an export does not.
#[test]
fn try_again_on_an_import_keeps_its_copies() {
    let ids = crate::testing::jobs::ids(2);
    let mut jobs = jobs::Mirror::new(None);
    jobs.apply(&crate::testing::jobs::import_added(ids[0], 3, 7, None));
    let export = apertrust_base::jobs::Queue::UserExport;
    jobs.apply(&crate::testing::jobs::added(ids[1], export, Some(8)));
    assert!(lands(&Command::RetryJob { job: ids[0] }, &jobs));
    assert!(!lands(&Command::RetryJob { job: ids[1] }, &jobs));
    assert!(!lands(&Command::Close, &jobs));
}

/// Decision 85: an import that ended having landed photos opens their folder; over two
/// days taken, their deepest common folder with the first day's chosen; one that
/// landed nothing opens nothing.
#[test]
fn an_import_opens_its_destination_where_a_photo_landed() {
    let wedding = Path::new("/Users/anna/Pictures/Apertrust/20261115_Wedding");
    let landed = [wedding.join("DSCF1011.RAF"), wedding.join("DSCF1012.RAF")];
    assert_eq!(destination(&landed), Some((wedding.to_owned(), None)));
    // A cancel after one photo landed opens it too.
    assert_eq!(destination(&landed[..1]), Some((wedding.to_owned(), None)));
    let base = Path::new("/Users/anna/Pictures/Apertrust");
    let days = [
        base.join("20261116_Trip/B.RAF"),
        base.join("20261115_Trip/A.RAF"),
    ];
    assert_eq!(
        destination(&days),
        Some((base.to_owned(), Some(base.join("20261115_Trip"))))
    );
    assert_eq!(destination(&[]), None);
}

/// The photo the Viewer shows, open or opening.
fn photo_shown(m: &Mirror) -> Option<&Path> {
    m.photo.asked()
}
