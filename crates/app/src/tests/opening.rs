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
use crate::opening::keep_at_exit;
use crate::testing::actions::registry;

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

/// A photo on a camera card names the card and says to import it, in each language
/// (decision 85).
#[test]
fn a_photo_on_a_camera_card_names_the_card() {
    let view_only = ViewOnly {
        build: None,
        reason: Reason::Card("EOS_DIGITAL".to_owned()),
    };
    for (locale, words) in [
        (
            Locale::EnGb,
            "EOS_DIGITAL is a camera card: shown for viewing only. To work on these photos, \
             import them.",
        ),
        (
            Locale::Uk,
            "EOS_DIGITAL — карта пам’яті камери: лише для перегляду. Щоб працювати з цими \
             фото, імпортуйте їх.",
        ),
        (
            Locale::Pl,
            "EOS_DIGITAL to karta pamięci aparatu: tylko do podglądu. Aby pracować z tymi \
             zdjęciami, zaimportuj je.",
        ),
    ] {
        let notice = view_only_notice(&Translator::new(locale), &view_only);
        assert_eq!(notice, words, "{locale:?}");
    }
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

/// An edit the session could not write over another program's file, as the session tells
/// it to the app's frame, is the save state's failure in the app's own words, never the
/// session's, and Quit asks with them.
#[test]
fn an_edit_not_saved_over_another_program_s_file_is_told_in_the_app_s_words() {
    use apertrust_engine::sidecar::Problem;
    let unkept = ViewOnly {
        build: None,
        reason: Reason::Unreadable(Problem::UnknownField {
            place: "the file".to_owned(),
            field: "apertrust:groups".to_owned(),
        }),
    };
    for (error, why) in [
        (
            SessionError::ViewOnly(unkept),
            "another program changed its file, which opens for viewing only now",
        ),
        (
            SessionError::NotLive,
            "another program changed its file, and this Apertrust can’t read it",
        ),
        (
            SessionError::StillChanging,
            "another program kept changing its file as the photo closed",
        ),
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        let through = harness.state_mut().change_edit();
        assert!(harness.state().mirror.saving.writing());
        let photo = harness.state().mirror.photo.path().expect("a photo open");
        let path = apertrust_engine::sidecar::path_for(photo);
        let error = Box::new(error);
        let told = SessionError::NotSaved {
            path,
            through,
            error,
        };
        harness.state().queue(Event::Failed(told));
        harness.step();
        let saving = &harness.state().mirror.saving;
        assert_eq!(saving.failed(), Some(why));
        assert!(!saving.writing(), "{why}");
        // The failure is the save state's: the Viewer's own says nothing.
        assert_eq!(harness.state().mirror.failure, None, "{why}");
        press_action(&mut harness, ActionId::QUIT);
        assert_eq!(asked_alerts(&host), 1, "{why}");
        let asked = host.0.borrow().alerts[0].message.clone();
        assert_eq!(asked, format!("Your last changes couldn’t be saved: {why}"));
    }
}

/// Another program's change to the edit's history that kept none of the session's last
/// move, as the session tells it to the app's frame, is said over the photo in the app's
/// words, naming the photo, and stays through the frames after; it is no failure of the
/// Viewer's, which the next frame clears.
#[test]
fn a_move_the_session_did_not_keep_is_said_over_the_photo_in_the_app_s_words() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    let photo = harness.state().mirror.photo.path().expect("a photo open");
    let path = apertrust_engine::sidecar::path_for(photo);
    harness
        .state()
        .queue(Event::Failed(SessionError::MoveNotKept { path }));
    harness.run();
    let words = "Another program changed the history of a.ARW: your last Undo, Redo, Go to, \
                 Compress, Truncate or Discard History wasn’t kept";
    assert_eq!(harness.state().mirror.notice.as_deref(), Some(words));
    assert_eq!(harness.state().mirror.failure, None);
    harness.get_by_role_and_label(Role::Status, words);
    harness.run();
    harness.get_by_role_and_label(Role::Status, words);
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
    let clear = registry().action(ActionId::CLEAR_RECENT).expect("declared");
    assert!(clear.enabled(&shell.state(&ctx, false, false)));
    // `collections::Asked::ClearRecents`, carried out.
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
            shell.collections.missing.insert(path, reason);
        }
    }
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent[1..], [Command::Library(LibraryCommand::Close)]);
    assert_eq!(reopening, None);
    assert!(shows_start(opened(&m), false, false, false));
    let rows = shell.recent_folders();
    assert_eq!(
        rows[0].missing,
        Some(collections::Missing::Failed("No such folder"))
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
    let taken = shell.take_ask(|ask| matches!(ask, Ask::OpenRecent(_)));
    assert!(matches!(taken, Some(Ask::OpenRecent(path)) if path == newer));
}
