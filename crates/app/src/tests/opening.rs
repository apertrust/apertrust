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

//! Ways in: what was open last, Open Recent and an edit that cannot be read.

use super::*;

#[test]
fn a_newer_apertrust_s_edit_says_which_version_wrote_it() {
    use apertrust_engine::sidecar::Newer;
    let words = Translator::new(Locale::EnGb);
    let view_only = |build: Option<&str>| ViewOnly {
        build: build.map(str::to_owned),
        reason: Reason::Newer(Newer::Tool("lens".to_owned())),
    };
    assert_eq!(
        view_only_notice(&words, &view_only(Some("0.9.0+3~gabcdef0"))),
        "Edited in a newer Apertrust, 0.9.0+3~gabcdef0: open for viewing only"
    );
    assert_eq!(
        view_only_notice(&words, &view_only(None)),
        "Edited in a newer Apertrust: open for viewing only"
    );
}

/// An edit part of whose history cannot be read says so, not that a newer build wrote
/// it, whichever build did, in each language.
#[test]
fn an_edit_whose_history_cannot_be_read_says_so() {
    use apertrust_engine::sidecar::Problem;
    let view_only = ViewOnly {
        build: Some("0.9.0".to_owned()),
        reason: Reason::Unreadable(Problem::End {
            copy: "00000000".to_owned(),
            end: "00000000000000ff".to_owned(),
        }),
    };
    for (locale, words) in [
        (
            Locale::EnGb,
            "Some of this edit’s history can’t be read: open for viewing only",
        ),
        (
            Locale::Uk,
            "Частину історії цієї обробки неможливо прочитати: відкрито лише для перегляду",
        ),
        (
            Locale::Pl,
            "Części historii tej edycji nie można odczytać: otwarte tylko do podglądu",
        ),
    ] {
        let notice = view_only_notice(&Translator::new(locale), &view_only);
        assert_eq!(notice, words, "{locale:?}");
    }
    // A field this build would drop: history it can't keep.
    let unkept = ViewOnly {
        build: None,
        reason: Reason::Unreadable(Problem::UnknownField {
            place: "the file".to_owned(),
            field: "apertrust:groups".to_owned(),
        }),
    };
    assert_eq!(
        view_only_notice(&Translator::new(Locale::EnGb), &unkept),
        "Some of this edit’s history can’t be kept: open for viewing only"
    );
    // Why an edit was not saved over another program's file, in the person's words.
    let words = Translator::new(Locale::EnGb);
    let view_only = SessionError::ViewOnly(unkept);
    assert_eq!(
        not_saved_words(&words, &view_only),
        "another program changed its file, which opens for viewing only now"
    );
    assert_eq!(
        not_saved_words(&words, &SessionError::NotLive),
        "another program changed its file, and this Apertrust can’t read it"
    );
    assert_eq!(
        not_saved_words(&words, &SessionError::StillChanging),
        "another program kept changing its file as the photo closed"
    );
}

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

/// Leaving folder mode for photos alone, what was open last keeps the folder of the
/// root's tree and the photo active then, as `App::open_alone` keeps them before the
/// folder closes, and the end leaves them so.
#[test]
fn photos_alone_in_place_of_a_folder_keep_its_active_folder_and_photo_as_last() {
    let (mut m, mut sent, _, at) = at_with_its_photo();
    let day = at.join("Day 2");
    choose_folder(day.clone(), &mut m, &mut sender(&mut sent));
    let chosen = sent.len() as u64;
    m.apply(folder_opened(chosen, &day));
    m.apply(listed(chosen, &["x.ARW"], true));
    open_listed(day.join("x.ARW"), &mut m, &mut sender(&mut sent));
    let mut shell = opened_on("photos");
    let kept = recents::Last {
        kind: recents::OpenKind::Folder,
        path: at.clone(),
        folder: None,
        photo: Some("R0001176.DNG".to_owned()),
    };
    shell.recents.set_last(Some(kept.clone()));
    keep_at_exit(&mut shell.recents, None, None, &m);
    let elsewhere = vec![PathBuf::from("/trips/y.ARW")];
    open_alone(elsewhere, &mut any_zoom(), &mut m, &mut sender(&mut sent));
    let left = recents::Last {
        folder: Some(day),
        photo: Some("x.ARW".to_owned()),
        ..kept
    };
    assert_eq!(shell.recents.last(), Some(&left));
    keep_at_exit(&mut shell.recents, None, None, &m);
    assert_eq!(shell.recents.last(), Some(&left), "the end");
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

/// Quitting while what was open last still reopens keeps it whole: the root's opening
/// leaves its folder and photo, and the end writes nothing over them.
#[test]
fn a_quit_during_a_reopen_keeps_its_folder_and_photo() {
    let kept = kept_last(Some("Day 1"), Some("b.ARW"));
    let mut shell = opened_on("photos");
    shell.recents.set_last(Some(kept.clone()));
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    for reaction in m.apply(folder_opened(1, &kept.path)) {
        if let Reaction::FolderOpened(path) = reaction {
            shell.remember_folder(path);
        }
    }
    assert_eq!(shell.recents.last(), Some(&kept));
    keep_at_exit(&mut shell.recents, reopening.as_ref(), None, &m);
    assert_eq!(shell.recents.last(), Some(&kept));
    // Once it has ended, the end keeps what is open then.
    keep_at_exit(&mut shell.recents, None, None, &m);
    assert_eq!(shell.recents.last(), Some(&last(None)));
}

/// A photo opened alone never touches what was open last: not as it opens, not on
/// File › Close, which closes it, and not on Quit.
#[test]
fn a_photo_opened_alone_leaves_what_was_open_last_through_close_and_quit() {
    let kept = kept_last(Some("Day 1"), Some("b.ARW"));
    let mut shell = opened_on("photos");
    shell.recents.set_last(Some(kept.clone()));
    let mut m = crate::testing::mirror::mirror();
    let alone = PathBuf::from("/photos/Other/x.ARW");
    let mut sent = Vec::new();
    open_alone(vec![alone], &mut any_zoom(), &mut m, &mut sender(&mut sent));
    let open = m.photo.open().expect("the photo opening");
    for reaction in m.apply(Event::Opened(crate::testing::mirror::photo(open))) {
        if let Reaction::FolderOpened(path) = reaction {
            shell.remember_folder(path);
        }
    }
    assert_eq!(shell.recents.last(), Some(&kept));
    keep_at_exit(&mut shell.recents, None, None, &m);
    assert_eq!(shell.recents.last(), Some(&kept), "Quit");
    let root = m.folder.root().map(Path::to_owned);
    close(&mut Remembered::default(), &mut m, &mut sender(&mut sent));
    forget_last(&mut shell.recents, root.as_deref());
    assert_eq!(shell.recents.last(), Some(&kept), "Close");
    keep_at_exit(&mut shell.recents, None, None, &m);
    assert_eq!(shell.recents.last(), Some(&kept), "Quit after Close");
    // Close of another root leaves it too; of its own root forgets it.
    forget_last(&mut shell.recents, Some(Path::new("/photos/Other")));
    assert_eq!(shell.recents.last(), Some(&kept));
    forget_last(&mut shell.recents, Some(kept.path.as_path()));
    assert_eq!(shell.recents.last(), None);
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

/// Collections' Clear Menu runs Open Recent's, as `carry_out` runs it: the one list of
/// recents empties, Collections' and Open Recent's both, and Open Recent's Clear Menu
/// is disabled after it.
#[test]
fn collections_s_clear_menu_clears_the_recents_open_recent_shows() {
    let mut shell = opened_on("photos");
    shell.remember_folder(PathBuf::from("/photos/A"));
    shell.remember_folder(PathBuf::from("/photos/B"));
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    assert_eq!(shell.recent_folders().len(), 2);
    assert_eq!(shell.show_recents(&ctx).len(), 2);
    let clear = actions::action(ActionId::CLEAR_RECENT).expect("declared");
    assert!(clear.enabled(&shell.state(&ctx, false, false)));
    // `library::Action::ClearRecents`, carried out.
    shell.show_recents(&ctx);
    let state = shell.state(&ctx, false, false);
    assert_eq!(shell.run(ActionId::CLEAR_RECENT, &state, &ctx, &[]), None);
    assert!(shell.recent_folders().is_empty());
    assert!(shell.show_recents(&ctx).is_empty());
    assert!(!clear.enabled(&shell.state(&ctx, false, false)));
}

/// A kept folder that is gone fails as its reading does, never waited for at the start,
/// and is closed: the start window shows, its recent marked with why, and still enabled
/// in Open Recent, so choosing it tries again; one a check found gone is disabled.
#[test]
fn a_kept_folder_that_is_gone_shows_the_start_window_its_recent_marked() {
    let kept = last(Some("b.ARW"));
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut shell = opened_on("photos");
    shell.remember_folder(PathBuf::from("/photos/Gone"));
    shell.remember_folder(kept.path.clone());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    // The main window while it is read.
    assert!(!shows_start(opened(&m), false, false, false));
    let failed = Event::Library(LibraryEvent::Failed {
        open: 1,
        reason: "No such folder".to_owned(),
    });
    for reaction in m.apply(failed) {
        if let Reaction::FolderFailed { path, reason } = reaction {
            shell.missing.insert(path, reason);
        }
    }
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent[1..], [Command::Library(LibraryCommand::Close)]);
    assert_eq!(reopening, None);
    assert!(shows_start(opened(&m), false, false, false));
    let rows = shell.recent_folders();
    assert_eq!(
        rows[0].missing,
        Some(library::Missing::Failed("No such folder"))
    );
    let gone = Path::new("/photos/Gone");
    shell.recents.mark(recents::OpenKind::Folder, gone, false);
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let items = shell.show_recents(&ctx);
    let state = shell.state(&ctx, false, false);
    assert_eq!(state.recents[..3], [Some(true), Some(false), None]);
    assert_eq!(items[0].words, "Folder: Wedding");
    assert!(
        items[0].tip.ends_with("\n/photos/Wedding"),
        "{}",
        items[0].tip
    );
}

/// Open Recent's items label each folder, its name with as many of the folders it is in
/// as tell it from another of the same name, and their paths in the tips.
#[test]
fn open_recent_s_items_name_the_folders_and_tell_two_of_one_name_apart() {
    let mut shell = opened_on("photos");
    for path in [
        "/photos/a/Shoot/Selects",
        "/photos/b/Shoot/Selects",
        "/photos/Lisbon/Selects",
        "/photos/Wedding",
    ] {
        shell.remember_folder(PathBuf::from(path));
    }
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let items = shell.show_recents(&ctx);
    let words: Vec<&str> = items.iter().map(|item| item.words.as_str()).collect();
    assert_eq!(
        words,
        [
            "Folder: Wedding",
            "Folder: Selects — Lisbon",
            "Folder: Selects — Shoot — b",
            "Folder: Selects — Shoot — a"
        ]
    );
    assert_eq!(items[1].tip, "/photos/Lisbon/Selects");
    let state = shell.state(&ctx, false, false);
    let listed = [Some(true), Some(true), Some(true), Some(true), None];
    assert_eq!(state.recents[..5], listed);
    assert_eq!(told_apart(&[Path::new("/")]), [vec!["/".to_owned()]]);
}

/// On the Mac, the bar is filled from the recents each frame; a drain before the next
/// frame that reorders them, as a slow open landing, never changes what a choice of
/// an item it shows opens.
#[test]
fn a_choice_on_the_mac_s_bar_opens_what_it_showed_though_the_list_changed() {
    let mut shell = opened_on("photos");
    let (older, newer) = (PathBuf::from("/photos/a"), PathBuf::from("/photos/b"));
    shell.remember_folder(older.clone());
    shell.remember_folder(newer.clone());
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let items = shell.show_recents(&ctx);
    assert_eq!(items[0].path, newer);
    // The drain: the older one opens late and goes to the top.
    shell.remember_folder(older.clone());
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::OPEN_RECENT[0], &state, &ctx, &[]);
    assert_eq!(shell.open_recent.take(), Some(newer));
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
