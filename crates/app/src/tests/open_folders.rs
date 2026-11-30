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

//! Folders opened: the Browser's cells, the tree, the recents and the photo shown.

use super::*;

/// The Browser's cells as the app builds them (`cell_thumb`), at 256 pixels, of the
/// folder its state holds, the textures brought in line with it each frame.
fn cells() -> Harness<'static, (folder::FolderState, thumbnails::Textures)> {
    Harness::builder()
        .with_size(egui::vec2(700.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (folder, textures): &mut (folder::FolderState, thumbnails::Textures)| {
                textures.sync(ui.ctx(), folder);
                let (folder, textures) = (&*folder, &*textures);
                let count = folder.order().len();
                let thumb = |i: usize| cell_thumb(folder, textures, i, 256);
                Browser::new(count, None, thumb).show(ui);
            },
            (
                folder::FolderState::default(),
                thumbnails::Textures::default(),
            ),
        )
}

/// The folder `/photos` open, listing `names`.
fn folder_of(names: &[&str]) -> folder::FolderState {
    let mut folder = folder::FolderState::default();
    folder.opening(PathBuf::from("/photos"), 1);
    folder.apply(&folder_opened(1, Path::new("/photos")));
    folder.apply(&listed(1, names, true));
    folder
}

/// The thumbnail of the folder's `photo` at 256 pixels: a picture, or none.
fn came(photo: &str, picture: bool) -> Event {
    Event::Library(LibraryEvent::Thumbnail {
        open: 1,
        photo: photo.to_owned(),
        size: 256,
        image: picture.then(|| apertrust_engine::session::library::Thumbnail {
            width: 3,
            height: 2,
            pixels: vec![128; 24].into(),
        }),
    })
}

/// What the cell of the file `name` says to screen readers.
fn cell_says<T>(harness: &Harness<'_, T>, name: &str) -> String {
    let cell = harness.get_by_role_and_label(Role::ListItem, name);
    cell.accesskit_node().description().unwrap_or_default()
}

/// A photo whose thumbnail came with no picture shows No preview yet, one with a
/// picture shows it, for a folder's photos and photos opened alone alike.
#[test]
fn a_photo_answered_without_a_picture_shows_no_preview() {
    let mut harness = cells();
    let mut folder = folder_of(&["a.ORF", "b.ORF"]);
    folder.apply(&came("a.ORF", true));
    folder.apply(&came("b.ORF", false));
    harness.state_mut().0 = folder;
    harness.run();
    assert!(!cell_says(&harness, "a.ORF").contains("No preview yet"));
    assert!(cell_says(&harness, "b.ORF").starts_with("No preview yet"));

    // Photos opened alone, by path.
    let paths = [PathBuf::from("/a/c.ORF"), PathBuf::from("/b/d.ORF")];
    let mut alone = folder::FolderState::default();
    alone.alone(2, paths.to_vec());
    alone.apply(&Event::Library(LibraryEvent::PhotoThumbnail {
        open: 2,
        path: paths[1].clone(),
        size: 256,
        image: None,
    }));
    harness.state_mut().0 = alone;
    harness.run();
    assert!(!cell_says(&harness, "c.ORF").contains("No preview yet"));
    assert!(cell_says(&harness, "d.ORF").starts_with("No preview yet"));
}

/// A photo whose thumbnail has not come keeps the name's box: nothing says No preview
/// yet, nor does a thumbnail come at another size than the cell's.
#[test]
fn a_photo_not_answered_yet_keeps_the_name_box() {
    let mut harness = cells();
    let mut folder = folder_of(&["a.ORF", "b.ORF"]);
    folder.apply(&Event::Library(LibraryEvent::Thumbnail {
        open: 1,
        photo: "b.ORF".to_owned(),
        size: 128,
        image: None,
    }));
    harness.state_mut().0 = folder;
    harness.run();
    for name in ["a.ORF", "b.ORF"] {
        assert!(
            !cell_says(&harness, name).contains("No preview yet"),
            "{name}"
        );
    }
}

/// A picture that comes after No preview yet, as the live photo's render does once it
/// is opened, replaces it.
#[test]
fn a_picture_after_no_preview_replaces_it() {
    let mut harness = cells();
    let mut folder = folder_of(&["a.ORF"]);
    folder.apply(&came("a.ORF", false));
    harness.state_mut().0 = folder;
    harness.run();
    assert!(cell_says(&harness, "a.ORF").starts_with("No preview yet"));
    harness.state_mut().0.apply(&came("a.ORF", true));
    harness.run();
    assert!(!cell_says(&harness, "a.ORF").contains("No preview yet"));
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
    assert_eq!(library::Empty::of(&m.folder.folder), library::Empty::Start);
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

/// The browser bar counts the photos selected, as the cells mark them, over the photos
/// the Browser shows: the folder's as its listing comes, then the photos opened alone.
#[test]
fn the_browser_bar_counts_the_selection_over_the_photos_shown() {
    use apertrust_engine::session::Selection;

    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    assert_eq!(browser_count(&m), (0, 0));
    let at = PathBuf::from("/photos/AT");
    open_folder(at.clone(), &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &at));
    m.apply(listed(1, &["a.ARW", "b.ARW"], false));
    assert_eq!(browser_count(&m), (0, 2));
    m.apply(listed(1, &["c.ARW"], true));
    assert_eq!(browser_count(&m), (0, 3));
    // A photo opening is selected at once, before the session says so.
    open_listed(at.join("a.ARW"), &mut m, &mut sender(&mut sent));
    assert_eq!(browser_count(&m), (1, 3));
    m.apply(Event::Selection(Selection {
        photos: vec![at.join("a.ARW"), at.join("c.ARW")],
        active: Some(at.join("a.ARW")),
        previous: false,
        through: sent.len() as u64,
    }));
    assert_eq!(browser_count(&m), (2, 3));
    // Photos opened alone: just them, the first opening.
    let alone = ["/trips/x.ARW", "/trips/y.ARW"].map(PathBuf::from).to_vec();
    open_alone(alone, &mut any_zoom(), &mut m, &mut sender(&mut sent));
    assert_eq!(browser_count(&m), (1, 2));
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
        library::Empty::of(&m.folder.folder),
        library::Empty::NoRaws { subfolders: false }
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
        library::Empty::of(&m.folder.folder),
        library::Empty::NoneChosen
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

/// A folder opened joins the recents at the top, once; Collections' rows say why one
/// cannot be opened, its failure this run before the check's finding it gone.
#[test]
fn a_folder_opened_joins_the_recents_and_a_missing_one_says_why() {
    let mut shell = opened_on("photos");
    let (a, b) = (PathBuf::from("/photos/a"), PathBuf::from("/photos/b"));
    for path in [&a, &b, &a] {
        shell.remember_folder(path.clone());
    }
    let shown = |shell: &Shell| -> Vec<(PathBuf, Option<String>)> {
        let rows = shell.recent_folders();
        rows.iter()
            .map(|r| (r.path.to_owned(), r.missing.map(|m| format!("{m:?}"))))
            .collect()
    };
    assert_eq!(shown(&shell), [(a.clone(), None), (b.clone(), None)]);
    shell.recents.mark(recents::OpenKind::Folder, &b, false);
    shell.missing.insert(a.clone(), "refused".to_owned());
    shell.recents.mark(recents::OpenKind::Folder, &a, false);
    let failed = Some(format!("{:?}", library::Missing::Failed("refused")));
    let gone = Some(format!("{:?}", library::Missing::Gone));
    assert_eq!(shown(&shell), [(a.clone(), failed), (b, gone)]);
    // Opened again, it is neither.
    shell.remember_folder(a.clone());
    assert_eq!(shown(&shell)[0], (a, None));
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

/// The tree keeps what was opened for the run: the root starts open and the others
/// closed, and each toggle flips it.
#[test]
fn the_tree_keeps_what_was_opened_for_the_run() {
    let mut shell = opened_on("photos");
    let (open, sub) = (
        Path::new("/photos/Wedding"),
        Path::new("/photos/Wedding/Edits"),
    );
    assert!(!shell.toggle_tree(open, true));
    assert!(shell.toggle_tree(sub, false));
    assert!(shell.toggle_tree(open, true));
    assert_eq!(shell.tree.get(sub), Some(&true));
}

/// Remove from the List takes a recent out, and Locate…'s answer points it elsewhere in
/// its place, no longer failed.
#[test]
fn a_missing_recent_is_removed_or_located() {
    let mut shell = opened_on("photos");
    let (a, b, c) = (
        PathBuf::from("/photos/a"),
        PathBuf::from("/photos/b"),
        PathBuf::from("/photos/c"),
    );
    for path in [&a, &b] {
        shell.remember_folder(path.clone());
    }
    shell.missing.insert(b.clone(), "refused".to_owned());
    shell.forget_recent(&b);
    let paths = |shell: &Shell| -> Vec<PathBuf> {
        shell
            .recent_folders()
            .iter()
            .map(|r| r.path.to_owned())
            .collect()
    };
    assert_eq!(paths(&shell), std::slice::from_ref(&a));
    assert!(!shell.missing.contains_key(&b));
    shell.missing.insert(a.clone(), "refused".to_owned());
    shell.located(&a, c.clone());
    assert_eq!(paths(&shell), [c]);
    assert!(shell.missing.is_empty());
}

/// Locate…'s answer, the platform's folder dialog's, points the missing recent to the
/// folder chosen, which opens.
#[test]
fn locate_s_answer_points_the_recent_elsewhere_and_opens_it() {
    let mut harness = bench(OperatingSystem::Nix);
    let (gone, found) = (
        PathBuf::from("/photos/Gone"),
        PathBuf::from("/photos/Found"),
    );
    harness.state_mut().shell.remember_folder(gone.clone());
    harness.state_mut().shell.locate = Some(gone.clone());
    harness.run();
    let asked = harness.state().dialog.picks.last().cloned();
    assert_eq!(asked, Some(dialogs::Pick::Locate(gone.clone())));
    // It starts in the folder's parent, unchecked.
    assert_eq!(
        harness.state().dialog.asked.last(),
        Some(&Some(PathBuf::from("/photos")))
    );
    harness.state_mut().dialog.answer = Some(Some(vec![found.clone()]));
    harness.run();
    assert_eq!(
        harness.state().commands,
        vec![
            Command::Library(LibraryCommand::Open(Source::Folder(found.clone()))),
            fitted()
        ]
    );
    let recents: Vec<PathBuf> = harness
        .state()
        .shell
        .recent_folders()
        .iter()
        .map(|r| r.path.to_owned())
        .collect();
    assert_eq!(recents, [found]);
}

/// Collections' Folders starts open, unlike a tool's groups. A click on its row closes
/// it, hiding its rows, and it is kept closed as `collections.folders` in `edit.groups`; a
/// click on Collections' header closes Collections, kept as `collections` in
/// `edit.sections`.
#[test]
fn a_click_on_folders_closes_it_and_keeps_it_closed() {
    let shell = opened_on("photos");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(320.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, shell: &mut Shell| {
                let keys = library::Keys::default();
                let mut collections = library::Collections {
                    folder: &folder::Folder::None,
                    root: None,
                    counts: &HashMap::new(),
                    recent: &[],
                    open: shell.collections_open(),
                    tree: &BTreeMap::new(),
                    inside: &std::collections::HashMap::new(),
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                // As the Photos tab draws it ([`photos_tool`]).
                let (mirror, settings) = (crate::testing::mirror::mirror(), Settings::default());
                let (words, mut commands) = (translator(ui.ctx()), Vec::new());
                let mut cx = utility::Context {
                    mirror: Some(&mirror),
                    settings: &settings,
                    words: &words,
                    commands: &mut commands,
                };
                let mut actions = Vec::new();
                PanelBody::new().show(ui, |ui| {
                    let head = library::head(ui, &collections);
                    let drawn = utility::section(ui, &mut collections, &mut cx, head, false);
                    let pressed = drawn.pressed.iter();
                    actions.extend(pressed.filter_map(|p| library::pressed(&collections, p)));
                    actions.extend(drawn.actions);
                });
                for action in actions {
                    match action {
                        library::Action::Toggle => shell.toggle_collections(false),
                        library::Action::ToggleFolders => shell.toggle_collections(true),
                        other => panic!("{other:?}"),
                    }
                }
            },
            shell,
        );
    harness.run();
    assert!(harness.state().collections_open().folders);
    harness
        .get_by_role_and_label(Role::Button, "Folders")
        .click();
    harness.run();
    assert!(!harness.state().collections_open().folders);
    let ctx = egui::Context::default();
    let kept = harness.state().to_settings(&ctx).edit;
    let folders = kept
        .groups
        .get("collections")
        .and_then(|g| g.get("folders"));
    assert_eq!(folders, Some(&false));
    harness
        .get_by_role_and_label(Role::Button, "Collections")
        .click();
    harness.run();
    let kept = harness.state().to_settings(&ctx).edit;
    assert_eq!(kept.sections.get("collections"), Some(&false));
}
