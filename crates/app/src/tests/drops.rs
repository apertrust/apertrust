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

//! Open, Open With and drops: what opens, and what is refused.

use super::*;

/// What the alerts the app asked said, each a refusal's.
fn refusals(harness: &Harness<'_, Bench>) -> Vec<String> {
    let host = harness.state().host.0.borrow();
    host.alerts
        .iter()
        .map(|alert| alert.message.clone())
        .collect()
}

/// What the refusal of `path`, for `why`, says.
fn refused(harness: &Harness<'_, Bench>, path: &Path, why: dropped::Refusal) -> String {
    alerts::refused_request(&harness.ctx, &file_name(path), why).message
}

/// Alerts as Windows has them: the host draws them, each a window of its own.
fn drawn_alerts(harness: &Harness<'_, Bench>) {
    let mut hosted = harness.state().host.0.borrow_mut();
    hosted.native_alerts = true;
    hosted.drawn_alerts = true;
}

/// The person presses OK on the alert up, which a frame takes.
fn ok(harness: &mut Harness<'_, Bench>) {
    answer_alert(&harness.state().host, dialog_host::Answer::Pressed(0));
    harness.run();
}

/// What Open With gave the app, and the command line's paths, open as a drop of them
/// would, once looked at: a raw as Open… opens it, a library's file refused as any file
/// that is no raw, with the alert in the window, a folder, resolved, as Open Folder…
/// opens it. Unlike a drop, they wait for a modal dialog to go, and then open.
#[test]
fn open_with_s_files_open_as_a_drop_and_wait_for_a_modal_dialog() {
    let folder = crate::testing::settings::Folder::new("open-with");
    let (raw, library) = (folder.0.join("IMG_1.CR3"), folder.0.join("Home.aplibrary"));
    for file in [&raw, &library] {
        std::fs::write(file, b"").expect("a file");
    }
    let mut harness = bench(OperatingSystem::Windows);
    drawn_alerts(&harness);
    harness.run();
    harness.state_mut().forget_sent();
    // As Finder hands them over: the next frame takes them, and once they have been
    // looked at they open.
    let opened = |harness: &mut Harness<'_, Bench>, paths: &[&PathBuf]| {
        let paths = paths.iter().map(|p| p.to_path_buf()).collect();
        harness.state().stand.open_files(paths);
        harness.step();
        harness.state_mut().opened.wait();
        harness.run();
    };
    opened(&mut harness, &[&library]);
    let why = dropped::Refusal::Unknown;
    assert_eq!(refusals(&harness), [refused(&harness, &library, why)]);
    ok(&mut harness);
    // About up: the raw waits, then opens once About has gone.
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    opened(&mut harness, &[&raw]);
    assert!(harness.state().commands().is_empty());
    harness.state_mut().shell.about = about::About::default();
    harness.run();
    let sent = [
        told_alone(std::slice::from_ref(&raw)),
        fitted(),
        Command::Open(raw.clone()),
    ];
    assert_eq!(harness.state().commands(), sent);
    // The command line's folder, `.` and all.
    harness.state_mut().forget_sent();
    let ctx = harness.ctx.clone();
    let given = vec![folder.0.join(".")];
    harness.state_mut().opened.look_given(vec![given], &ctx);
    harness.state_mut().opened.wait();
    harness.run();
    let resolved = if apertrust_base::fs::CANONICAL_IS_VERBATIM {
        folder.0.clone()
    } else {
        std::fs::canonicalize(&folder.0).expect("there")
    };
    let source = Source::Folder(resolved.clone());
    let open = Command::Library(LibraryCommand::Open(source));
    // The raw open stays where the folder is its own, as its path names it; else it
    // closes and the folder is a way in, at Fit.
    let expected = if raw.parent() == Some(resolved.as_path()) {
        vec![open]
    } else {
        vec![Command::Close, open, fitted()]
    };
    assert_eq!(harness.state().commands(), expected);
    // Raws from two folders, as Open With hands them over, Finder's and the command
    // line's: all of them alone, together, the first active, the folder open closed.
    let trip = folder.0.join("Trip");
    std::fs::create_dir(&trip).expect("a folder");
    let (two, three) = (trip.join("IMG_2.CR3"), folder.0.join("IMG_3.CR3"));
    for file in [&two, &three] {
        std::fs::write(file, b"").expect("a raw");
    }
    let given = [raw.clone(), two.clone(), three.clone()];
    let ctx = harness.ctx.clone();
    harness.state_mut().forget_sent();
    harness
        .state_mut()
        .opened
        .look_given(vec![given.to_vec()], &ctx);
    harness.state_mut().opened.wait();
    harness.run();
    let photos = [
        resolved.join("IMG_1.CR3"),
        resolved.join("Trip").join("IMG_2.CR3"),
        resolved.join("IMG_3.CR3"),
    ];
    let first = Command::Open(photos[0].clone());
    assert_eq!(
        harness.state().commands(),
        [told_alone(&photos), fitted(), first]
    );
    assert_eq!(harness.state().mirror.folder.alone_paths(), photos);
    harness.state_mut().forget_sent();
    opened(&mut harness, &[&three, &two]);
    let again = [three.clone(), two.clone()];
    let first = Command::Open(three.clone());
    assert_eq!(
        harness.state().commands(),
        [told_alone(&again), fitted(), first]
    );
    assert_eq!(harness.state().mirror.folder.alone_paths(), [three, two]);
}

/// One Finder selection may reach the app as several open-documents events: the files of
/// an event that comes while the look at an earlier one's is under way join it, each once,
/// and open together; an event after that look is done opens over it as a new open does.
/// About up holds the look, as a slow disk would.
#[test]
fn open_with_s_files_that_come_in_several_events_open_together() {
    let folder = crate::testing::settings::Folder::new("open-with-events");
    let [one, two, three] = ["IMG_1.CR3", "IMG_2.CR3", "IMG_3.CR3"].map(|name| {
        let raw = folder.0.join(name);
        std::fs::write(&raw, b"").expect("a raw");
        raw
    });
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    harness.state_mut().forget_sent();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    for event in [
        vec![one.clone()],
        vec![two.clone(), one.clone(), three.clone()],
    ] {
        harness.state().stand.open_files(event);
        harness.step();
    }
    assert!(harness.state().commands().is_empty());
    harness.state_mut().opened.wait();
    harness.state_mut().shell.about = about::About::default();
    harness.run();
    let together = [one.clone(), two.clone(), three.clone()];
    let first = Command::Open(one.clone());
    assert_eq!(
        harness.state().commands(),
        [told_alone(&together), fitted(), first]
    );
    // Once opened, the next event opens over them.
    harness.state_mut().forget_sent();
    harness.state().stand.open_files(vec![three.clone()]);
    harness.step();
    harness.state_mut().opened.wait();
    harness.run();
    let first = Command::Open(three.clone());
    assert_eq!(
        harness.state().commands(),
        [told_alone(std::slice::from_ref(&three)), fitted(), first]
    );
    assert_eq!(harness.state().mirror.folder.alone_paths(), [three]);
}

#[test]
fn open_opens_the_first_raw_chosen_and_cancelling_opens_nothing() {
    for (os, command) in [
        (
            OperatingSystem::Windows,
            Modifiers::CTRL.plus(Modifiers::COMMAND),
        ),
        (
            OperatingSystem::Mac,
            Modifiers::MAC_CMD.plus(Modifiers::COMMAND),
        ),
    ] {
        // Nothing open, the start window in the window.
        let mut harness = bench(os);
        harness.run();
        harness.state_mut().close();
        harness.run();
        harness.state_mut().forget_sent();
        // Cancelled: the dialog asked, and nothing opens.
        harness.state().stand.person().answer = Some(None);
        harness.key_press_modifiers(command, Key::O);
        harness.run();
        let bench = harness.state();
        let asked = bench.stand.person().asked.clone();
        assert_eq!(asked, vec![Some(PathBuf::from("Pictures"))], "{os:?}");
        assert!(bench.commands().is_empty(), "{os:?}");

        // While a dialog asks, Open… shows no second one.
        harness.key_press_modifiers(command, Key::O);
        harness.run();
        harness.key_press_modifiers(command, Key::O);
        harness.run();
        assert_eq!(harness.state().stand.person().asked.len(), 2, "{os:?}");
        assert!(harness.state().commands().is_empty(), "{os:?}");
        assert_eq!(
            harness.state().stand.person().picks[1],
            dialogs::Pick::Files
        );

        // The raw chosen opens through the session, a frame after the dialog asked, alone
        // (`open_alone`).
        let raw = PathBuf::from("raws/IMG_2041.CR3");
        harness.state().stand.person().answer = Some(Some(vec![raw.clone()]));
        harness.run();
        let told = told_alone(std::slice::from_ref(&raw));
        let opened = vec![told, fitted(), Command::Open(raw)];
        assert_eq!(harness.state().commands(), opened, "{os:?}");

        // Of several, the first opens, the others alone with it (`open_alone`).
        harness.state_mut().forget_sent();
        harness.key_press_modifiers(command, Key::O);
        harness.run();
        let raws = ["raws/IMG_2043.CR3", "other/IMG_2042.CR3"].map(PathBuf::from);
        harness.state().stand.person().answer = Some(Some(raws.to_vec()));
        harness.run();
        let first = Command::Open(raws[0].clone());
        assert_eq!(
            harness.state().commands(),
            vec![told_alone(&raws), fitted(), first],
            "{os:?}"
        );
        let alone = harness.state().mirror.folder.alone_paths();
        assert_eq!(alone, raws, "{os:?}");
    }
}

/// Open… asked while Open Folder…'s chooser is still open is kept rather than dropped, and
/// its chooser opens once the first has closed.
#[test]
fn open_asked_while_a_chooser_is_open_waits_for_it_to_close() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    harness.state_mut().shell.ask(Ask::OpenFolder);
    harness.step();
    harness.state_mut().shell.ask(Ask::Open);
    harness.step();
    let picks = harness.state().stand.person().picks.clone();
    assert_eq!(picks, [dialogs::Pick::Folder]);
    let asked = &harness.state().shell.asked;
    let waiting = asked.iter().any(|ask| matches!(ask, Ask::Open));
    assert!(waiting, "Open… waits");
    // Open Folder… cancelled: the chooser closes that frame, which asks for the next with
    // no input given, and Open…'s opens then: a run stops once no frame asks for another.
    harness.state().stand.person().answer = Some(None);
    harness.run();
    let picks = [dialogs::Pick::Folder, dialogs::Pick::Files];
    assert_eq!(harness.state().stand.person().picks, picks);
    assert!(harness.state().stand.person().asking);
}

/// `paths` dropped onto the bench's window, as winit drops them, then the frame that
/// takes them and, once they have been looked at, the frames that open what they open.
/// One frame takes them, never a run, whose frames would take the answer too as soon
/// as the drop's thread gave it, opening what it opens within the same run.
fn drop_onto(harness: &mut Harness<'_, Bench>, paths: &[&Path]) {
    for path in paths {
        let file = crate::testing::dropped::File(path.to_path_buf());
        harness.input_mut().dropped_files.push(Arc::new(file));
    }
    harness.step();
    harness.state_mut().drops.wait();
    harness.run();
}

#[test]
fn a_folder_or_raws_dropped_open_as_open_folder_and_open_do() {
    let folder = crate::testing::settings::Folder::new("drop-onto");
    let (wedding, portraits) = (folder.0.join("Wedding"), folder.0.join("Portraits"));
    for made in [&wedding, &portraits] {
        std::fs::create_dir(made).expect("a folder");
    }
    let raws = [
        wedding.join("B.CR3"),
        portraits.join("C.CR3"),
        wedding.join("A.CR3"),
    ];
    for raw in &raws {
        std::fs::write(raw, b"").expect("a raw");
    }
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    harness.state_mut().forget_sent();
    let open_folder =
        |path: &Path| Command::Library(LibraryCommand::Open(Source::Folder(path.to_owned())));
    // A folder; of two, the first.
    drop_onto(&mut harness, &[&wedding]);
    drop_onto(&mut harness, &[&portraits, &wedding]);
    // Raws from two folders: all of them alone, together, the first open and active,
    // the folder open closed.
    drop_onto(&mut harness, &[&raws[0], &raws[1], &raws[2]]);
    // The photo open closes as the first folder opens.
    assert_eq!(
        harness.state().commands(),
        vec![
            Command::Close,
            open_folder(&wedding),
            fitted(),
            open_folder(&portraits),
            fitted(),
            told_alone(&raws),
            fitted(),
            Command::Open(raws[0].clone())
        ]
    );
    let folder = &harness.state().mirror.folder;
    assert_eq!(folder.alone_paths(), raws);
    assert_eq!(folder.active_shown(), Some(0));
    assert!(refusals(&harness).is_empty());
}

#[test]
fn a_drop_that_opens_nothing_says_why_and_none_is_taken_under_a_modal_dialog() {
    let folder = crate::testing::settings::Folder::new("drop-refused");
    let (notes, library) = (folder.0.join("notes.txt"), folder.0.join("Home.aplibrary"));
    let raw = folder.0.join("IMG_1.CR3");
    for file in [&notes, &library, &raw] {
        std::fs::write(file, b"").expect("a file");
    }
    let mut harness = bench(OperatingSystem::Windows);
    drawn_alerts(&harness);
    harness.run();
    harness.state_mut().forget_sent();
    drop_onto(&mut harness, &[&notes]);
    ok(&mut harness);
    drop_onto(&mut harness, &[&library, &notes]);
    ok(&mut harness);
    // No file is a library (decision 101): the alert names the first, as for any file
    // that is no raw.
    let why = dropped::Refusal::Unknown;
    assert_eq!(
        refusals(&harness),
        vec![
            refused(&harness, &notes, why),
            refused(&harness, &library, why)
        ]
    );
    // A file that opens nothing beside a raw: the raw opens.
    drop_onto(&mut harness, &[&notes, &raw]);
    let opened = vec![
        told_alone(std::slice::from_ref(&raw)),
        fitted(),
        Command::Open(raw.clone()),
    ];
    assert_eq!(harness.state().commands(), opened);

    // Under Settings, a modal window on Windows, nothing is taken.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(harness.state().state(&harness.ctx).modal);
    dropped_untaken(&mut harness, &raw);
    assert_eq!(refusals(&harness).len(), 2);
}

/// `path` dropped onto the bench's window under a modal dialog: nothing is taken, and
/// nothing opens.
fn dropped_untaken(harness: &mut Harness<'_, Bench>, path: &Path) {
    let before = harness.state().commands().len();
    let file = crate::testing::dropped::File(path.to_path_buf());
    harness.input_mut().dropped_files.push(Arc::new(file));
    harness.run();
    assert!(!harness.state().drops.looking());
    assert_eq!(harness.state().commands().len(), before);
}

#[test]
fn no_drop_is_taken_under_about_the_open_dialog_or_an_alert() {
    let folder = crate::testing::settings::Folder::new("drop-modal");
    let (raw, notes) = (folder.0.join("IMG_1.CR3"), folder.0.join("notes.txt"));
    for file in [&raw, &notes] {
        std::fs::write(file, b"").expect("a file");
    }
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness.state_mut().forget_sent();
    // About, over the window.
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    dropped_untaken(&mut harness, &raw);
    harness.state_mut().shell.about = about::About::default();
    harness.run();
    // The open dialog asking, a sheet on the Mac.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::O);
    harness.run();
    assert!(harness.state().stand.person().asking);
    dropped_untaken(&mut harness, &raw);
    harness.state().stand.person().answer = Some(None);
    harness.run();
    // An alert, the refusal's own: the next drop waits for its answer.
    harness.state().host.0.borrow_mut().native_alerts = true;
    drop_onto(&mut harness, &[&notes]);
    assert_eq!(refusals(&harness).len(), 1);
    let pending = harness.state().alerts.pending();
    assert_eq!(pending, Some(alerts::Purpose::Refused));
    dropped_untaken(&mut harness, &raw);
    assert!(harness.state().commands().is_empty());
}

#[test]
fn a_drop_looked_at_while_a_modal_dialog_opens_opens_nothing() {
    let folder = crate::testing::settings::Folder::new("drop-meanwhile");
    let raw = folder.0.join("IMG_1.CR3");
    std::fs::write(&raw, b"").expect("a raw");
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    harness.state_mut().forget_sent();
    let file = crate::testing::dropped::File(raw.clone());
    harness.input_mut().dropped_files.push(Arc::new(file));
    // One frame, so none takes the answer before About opens.
    harness.step();
    assert!(harness.state().drops.looking());
    // About opens, modal over the window, before the frame the answer is looked for.
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.state_mut().drops.wait();
    harness.step();
    assert!(!harness.state().drops.looking());
    assert!(harness.state().commands().is_empty());
    // Nor once About has gone: the answer was taken and set aside.
    harness.state_mut().shell.about = about::About::default();
    harness.run();
    assert!(harness.state().commands().is_empty());
}

#[test]
fn open_refuses_a_library_s_file_or_another_typed_into_its_dialog() {
    let mut harness = bench(OperatingSystem::Windows);
    drawn_alerts(&harness);
    harness.run();
    harness.state_mut().forget_sent();
    for (typed, why) in [
        ("/photos/Home.aplibrary", dropped::Refusal::Unknown),
        ("/photos/notes.txt", dropped::Refusal::Unknown),
    ] {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::O);
        harness.run();
        let typed = PathBuf::from(typed);
        harness.state().stand.person().answer = Some(Some(vec![typed.clone()]));
        harness.run();
        let said = refused(&harness, &typed, why);
        assert_eq!(refusals(&harness).last(), Some(&said));
        ok(&mut harness);
    }
    assert!(harness.state().commands().is_empty());
}

#[test]
fn the_refused_alert_goes_through_alerts_and_another_that_frame_is_busy() {
    let host = FakeHost::default();
    host.0.borrow_mut().native_alerts = true;
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let mut alerts = alerts::Alerts::default();
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let refused = alerts::refused_request(&ctx, "notes.txt", dropped::Refusal::Unknown);
    let purpose = alerts::Purpose::Refused;
    let asked = alerts.ask(&mut dialogs, purpose, &refused, &ctx);
    assert_eq!(asked, dialog_host::Ask::Shown);
    // The save warning's, asked in the same frame, waits: one alert at a time.
    let save = alerts::save_request(&ctx, "IMG_1.CR3", "disk full");
    let later = alerts.ask(&mut dialogs, alerts::Purpose::Save, &save, &ctx);
    assert_eq!(later, dialog_host::Ask::Busy);
    assert_eq!(host.0.borrow().alerts, vec![refused]);
    // OK pressed: the refusal's answer, which does nothing.
    host.0.borrow_mut().answer = Some(dialog_host::Answer::Pressed(0));
    let answered = alerts.answered(&mut dialogs);
    assert_eq!(answered, Some((purpose, dialog_host::Answer::Pressed(0))));
    assert_eq!(alerts.pending(), None);
}
