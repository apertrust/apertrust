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

//! Help › Get Sample Photos… (decision 129): the release looked up, then asked first,
//! naming its size and the folder, or why the lookup failed; Cancel gets nothing; Get
//! Photos sends `GetSamples` with the release looked up, whose answer opens the folder as
//! a drop of it does or says why not; the folder there already asks, after the lookup,
//! naming the size, Open Folder opening it with nothing downloaded, Get Again getting the
//! release over the folder, a photo of it open closed first and opened again after, Cancel
//! nothing; while they download, the item brings the jobs window forward; and where the
//! platform shows no alert, or names no Pictures folder, the item rests, saying why. The
//! session is the recorded one: nothing is downloaded.

use apertrust_engine::session::library::SamplesFailure;
use apertrust_library::samples::{self as library_samples, Release};
use apertrust_ui::alert;

use super::*;
use crate::testing::opening::{folder_opened, listed};

/// A home with a Pictures folder in it, and the sample photos' folder there, not made.
struct Home {
    folder: crate::testing::settings::Folder,
    pictures: PathBuf,
    samples: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let folder = crate::testing::settings::Folder::new(name);
        let pictures = folder.0.join("Pictures");
        std::fs::create_dir(&pictures).expect("a Pictures folder");
        let samples = library_samples::destination(&pictures);
        Home {
            folder,
            pictures,
            samples,
        }
    }
}

/// The app on `os`, its dialog host `host`, with `help`'s settings and `home`'s folders.
fn sampled_on(
    os: OperatingSystem,
    host: FakeHost,
    help: settings::Help,
    home: &Home,
) -> Harness<'static, Bench> {
    let mut harness = helped_on(os, host, help);
    let places = &mut harness.state_mut().places;
    places.home = Some(home.folder.0.clone());
    places.pictures = Some(home.pictures.clone());
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The app on Linux, whose host draws its alerts, with `home`'s folders.
fn sampled(home: &Home) -> Harness<'static, Bench> {
    sampled_on(
        OperatingSystem::Nix,
        with_drawn_alerts(),
        settings::Help::default(),
        home,
    )
}

/// Help › Get Sample Photos… chosen from the menu button's Help menu, and the frames that
/// take the folder's look once the disk has answered.
fn choose(harness: &mut Harness<'_, Bench>) {
    alt(harness, Key::H, Some("h"));
    let item = harness.get_by_role_and_label(Role::MenuItem, "Get Sample Photos…");
    item.click();
    harness.run();
    harness.state_mut().samples.wait();
    harness.run();
}

/// The last library command `kind` accepts sent, with its number, if one was.
fn sent(
    harness: &Harness<'_, Bench>,
    kind: fn(&LibraryCommand) -> bool,
) -> Option<(u64, LibraryCommand)> {
    let sent = harness.state().record.sent();
    sent.into_iter()
        .zip(1..)
        .filter_map(|(command, number)| match command {
            Command::Library(command) if kind(&command) => Some((number, command)),
            _ => None,
        })
        .last()
}

/// The `GetSamples` sent, with its number, if one was.
fn get_samples(harness: &Harness<'_, Bench>) -> Option<(u64, LibraryCommand)> {
    sent(harness, |command| {
        matches!(command, LibraryCommand::GetSamples { .. })
    })
}

/// The last `LookUpSamples` sent, with its number, if one was.
fn look_up(harness: &Harness<'_, Bench>) -> Option<(u64, LibraryCommand)> {
    sent(harness, |command| {
        matches!(command, LibraryCommand::LookUpSamples { .. })
    })
}

/// Release `number` as a lookup answers it, 343 MB.
fn release(number: u32) -> Release {
    Release {
        number,
        size: 343_059_088,
        sha256: "ab".repeat(32),
    }
}

/// The session's answer to the last `LookUpSamples`, `release`, and a frame to take it.
fn looked_up(harness: &mut Harness<'_, Bench>, release: Release) {
    let (open, _) = look_up(harness).expect("looked up");
    let answer = LibraryEvent::SamplesRelease { open, release };
    harness.state().queue(Event::Library(answer));
    harness.run();
}

/// Get Sample Photos… chosen, and its lookup answered with release 1: the question asked.
fn asked(harness: &mut Harness<'_, Bench>) {
    choose(harness);
    looked_up(harness, release(1));
}

/// What a drop of `folder` onto a fresh app sends: how the sample photos' folder opens.
fn dropped(folder: &Path) -> Vec<Command> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    harness.state_mut().forget_sent();
    let file = crate::testing::dropped::File(folder.to_path_buf());
    harness.input_mut().dropped_files.push(Arc::new(file));
    harness.step();
    harness.state_mut().drops.wait();
    harness.run();
    let commands = harness.state().commands();
    assert!(!commands.is_empty(), "a drop of the folder opens it");
    commands
}

/// The alerts asked so far.
fn alerts(harness: &Harness<'_, Bench>) -> Vec<alert::Request> {
    harness.state().host.0.borrow().alerts.clone()
}

#[test]
fn get_sample_photos_looks_the_release_up_then_asks_naming_its_size_and_folder() {
    let home = Home::new("samples-asks");
    let mut harness = sampled(&home);
    choose(&mut harness);
    assert!(
        alerts(&harness).is_empty(),
        "nothing asked before the lookup answers"
    );
    let (_, sent) = look_up(&harness).expect("looked up");
    assert_eq!(sent, LibraryCommand::LookUpSamples { release: None });
    looked_up(&mut harness, release(1));
    let [request] = &alerts(&harness)[..] else {
        panic!("one alert");
    };
    assert_eq!(request.title, "Get the sample photos?");
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let size = crate::format::size(343_059_088, &words);
    assert_eq!(size, "343 MB");
    // Under home, the folder's own separator is the system's.
    let folder = Path::new("~/Pictures").join("Apertrust Sample Photos");
    assert_eq!(
        request.message,
        format!(
            "Apertrust downloads its sample photos, {size}, into \
             {} and opens them.",
            folder.display()
        )
    );
    let buttons: Vec<_> = (request.buttons.iter())
        .map(|button| (button.label.as_str(), button.role))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Get Photos", alert::Role::Default),
            ("Cancel", alert::Role::Cancel)
        ]
    );
    assert_eq!(get_samples(&harness), None, "nothing until Get Photos");
}

/// The release looked up while another alert is up, a refused drop's, waits: the question is
/// asked once that alert has gone, not lost.
#[test]
fn the_question_waits_for_another_alert_to_go() {
    let home = Home::new("samples-question-waits");
    let mut harness = sampled(&home);
    choose(&mut harness);
    let ctx = harness.ctx.clone();
    let refused = Err((
        home.pictures.join("notes.txt"),
        crate::dropped::Refusal::Unknown,
    ));
    harness.state_mut().app.carry_out_opening(refused, &ctx);
    harness.run();
    looked_up(&mut harness, release(1));
    assert_eq!(alerts(&harness).len(), 1, "only the refusal while it is up");
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let asked = alerts(&harness);
    assert_eq!(asked.len(), 2, "the question, once the refusal has gone");
    assert_eq!(asked[1].title, "Get the sample photos?");
}

/// Asking while another alert is up, as an alert put up in the question's frame after that
/// frame looked at what is modal leaves it, finds the alert busy ([`App::samples_ask`]):
/// the question keeps waiting, rather than being lost, and is asked once that alert has gone.
#[test]
fn asking_while_another_alert_is_up_keeps_the_question_waiting() {
    let home = Home::new("samples-question-same-frame");
    let mut harness = sampled(&home);
    choose(&mut harness);
    let ctx = harness.ctx.clone();
    let refused = Err((
        home.pictures.join("notes.txt"),
        crate::dropped::Refusal::Unknown,
    ));
    harness.state_mut().app.carry_out_opening(refused, &ctx);
    harness.run();
    looked_up(&mut harness, release(1));
    assert!(
        harness.state().samples.question,
        "waiting under the refusal"
    );
    assert!(
        harness.state_mut().app.samples_ask(&ctx),
        "still waiting: the ask was busy"
    );
    assert_eq!(alerts(&harness).len(), 1, "only the refusal");
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let asked = alerts(&harness);
    assert_eq!(asked.len(), 2, "the question, once the refusal has gone");
    assert_eq!(asked[1].title, "Get the sample photos?");
}

#[test]
fn another_release_is_looked_up_by_its_number_and_got() {
    let home = Home::new("samples-release");
    let help = settings::Help {
        samples: Some(2),
        ..settings::Help::default()
    };
    let mut harness = sampled_on(OperatingSystem::Nix, with_drawn_alerts(), help, &home);
    choose(&mut harness);
    let (_, sent) = look_up(&harness).expect("looked up");
    assert_eq!(sent, LibraryCommand::LookUpSamples { release: Some(2) });
    looked_up(&mut harness, release(2));
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (_, sent) = get_samples(&harness).expect("sent");
    let parent = home.pictures.clone();
    let release = release(2);
    let replace = false;
    assert_eq!(
        sent,
        LibraryCommand::GetSamples {
            release,
            parent,
            replace
        }
    );
}

#[test]
fn an_answer_to_another_lookup_asks_nothing() {
    let home = Home::new("samples-other-lookup");
    let mut harness = sampled(&home);
    choose(&mut harness);
    let (open, _) = look_up(&harness).expect("looked up");
    let answer = LibraryEvent::SamplesRelease {
        open: open - 1,
        release: release(1),
    };
    harness.state().queue(Event::Library(answer));
    harness.run();
    assert!(alerts(&harness).is_empty(), "not its answer");
}

#[test]
fn a_lookup_that_fails_says_why_in_an_alert_with_nothing_asked() {
    let home = Home::new("samples-lookup-failed");
    let mut harness = sampled(&home);
    choose(&mut harness);
    let (open, _) = look_up(&harness).expect("looked up");
    harness.state_mut().forget_sent();
    let failure = SamplesFailure::Release { number: 1 };
    let failed = LibraryEvent::SamplesFailed { open, failure };
    harness.state().queue(Event::Library(failed));
    harness.run();
    let [told] = &alerts(&harness)[..] else {
        panic!("only why: {:?}", alerts(&harness));
    };
    assert_eq!(told.title, "Can’t get the sample photos");
    assert_eq!(
        told.message,
        "Release 1 of the sample photos can’t be found."
    );
    assert!(harness.state().commands().is_empty(), "nothing sent");
}

#[test]
fn cancel_gets_nothing_and_the_item_asks_again() {
    for answer in [
        dialog_host::Answer::Pressed(1),
        dialog_host::Answer::Dismissed,
    ] {
        let home = Home::new("samples-cancel");
        let mut harness = sampled(&home);
        asked(&mut harness);
        harness.state_mut().forget_sent();
        answer_alert(&harness.state().host.clone(), answer);
        harness.run();
        assert_eq!(get_samples(&harness), None, "{answer:?}");
        assert!(harness.state().commands().is_empty(), "{answer:?}");
        asked(&mut harness);
        assert_eq!(alerts(&harness).len(), 2, "{answer:?}: asked again");
    }
}

/// Get Sample Photos… chosen with the folder there: its lookup sent, not yet answered.
fn choose_with_folder_there(harness: &mut Harness<'_, Bench>, home: &Home) {
    std::fs::create_dir_all(&home.samples).expect("the sample photos' folder");
    choose(harness);
}

/// Get Sample Photos… chosen with the folder there, and its lookup answered with release 1:
/// the question about the folder asked.
fn asked_again(harness: &mut Harness<'_, Bench>, home: &Home) {
    choose_with_folder_there(harness, home);
    looked_up(harness, release(1));
}

#[test]
fn the_folder_there_already_asks_to_open_it_or_get_it_again() {
    let home = Home::new("samples-there");
    let mut harness = sampled(&home);
    choose_with_folder_there(&mut harness, &home);
    assert!(
        alerts(&harness).is_empty(),
        "nothing asked before the lookup answers"
    );
    let (_, sent) = look_up(&harness).expect("looked up");
    assert_eq!(sent, LibraryCommand::LookUpSamples { release: None });
    looked_up(&mut harness, release(1));
    let [request] = &alerts(&harness)[..] else {
        panic!("one alert");
    };
    assert_eq!(request.title, "Get the sample photos again?");
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let size = crate::format::size(343_059_088, &words);
    assert_eq!(size, "343 MB");
    let folder = Path::new("~/Pictures").join("Apertrust Sample Photos");
    assert_eq!(
        request.message,
        format!(
            "They are already in {}. Getting them again \
             downloads {size} and replaces the edits made to them.",
            folder.display()
        )
    );
    let buttons: Vec<_> = (request.buttons.iter())
        .map(|button| (button.label.as_str(), button.role))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Open Folder", alert::Role::Default),
            ("Get Again", alert::Role::Destructive),
            ("Cancel", alert::Role::Cancel)
        ]
    );
    assert_eq!(get_samples(&harness), None, "nothing downloaded");
    let sent = harness.state().commands();
    assert_eq!(
        sent.len(),
        1,
        "only the lookup, nothing opened yet: {sent:?}"
    );
}

#[test]
fn open_folder_opens_the_folder_there_as_a_drop_of_it_and_downloads_nothing() {
    let home = Home::new("samples-open-folder");
    let mut harness = sampled(&home);
    asked_again(&mut harness, &home);
    harness.state_mut().forget_sent();
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    assert_eq!(get_samples(&harness), None, "nothing downloaded");
    assert_eq!(harness.state().commands(), dropped(&home.samples));
}

#[test]
fn cancel_and_escape_on_the_question_about_the_folder_there_do_nothing() {
    for answer in [
        dialog_host::Answer::Pressed(2),
        dialog_host::Answer::Dismissed,
    ] {
        let home = Home::new("samples-there-cancel");
        let mut harness = sampled(&home);
        asked_again(&mut harness, &home);
        harness.state_mut().forget_sent();
        answer_alert(&harness.state().host.clone(), answer);
        harness.run();
        assert!(harness.state().commands().is_empty(), "{answer:?}");
        assert_eq!(alerts(&harness).len(), 1, "{answer:?}: nothing more asked");
    }
}

#[test]
fn get_again_gets_the_release_looked_up_over_the_folder_asking_nothing_more() {
    let home = Home::new("samples-again");
    let mut harness = sampled(&home);
    asked_again(&mut harness, &home);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(1),
    );
    harness.run();
    let (number, sent) = get_samples(&harness).expect("sent on Get Again");
    let parent = home.pictures.clone();
    let release = release(1);
    let replace = true;
    assert_eq!(
        sent,
        LibraryCommand::GetSamples {
            release,
            parent,
            replace
        }
    );
    assert_eq!(
        alerts(&harness).len(),
        1,
        "only the question about the folder"
    );
    harness.state_mut().forget_sent();
    let folder = home.samples.clone();
    let open = number;
    let got = LibraryEvent::SamplesGot { open, folder };
    harness.state().queue(Event::Library(got));
    harness.run();
    assert_eq!(harness.state().commands(), dropped(&home.samples));
}

/// Get Again chosen, its release looked up, with a photo of `folder` open, its path
/// returned: the commands sent since the question was answered are the test's to take.
fn got_again_with_open(harness: &mut Harness<'_, Bench>, home: &Home, folder: &Path) -> PathBuf {
    let photo = folder.join("one.ARW");
    std::fs::create_dir_all(folder).expect("the photo's folder");
    let bench = harness.state_mut();
    bench.open_folder_at(folder.to_str().unwrap(), &["one.ARW"]);
    harness.run();
    // A click on it in the Browser, and the session's answer.
    let app = &mut harness.state_mut().app;
    let session = &app.session;
    crate::opening::open_listed(photo.clone(), &mut app.mirror, &mut |command| {
        session.send(command)
    });
    harness.state().open_photo_at(photo.to_str().unwrap());
    harness.run();
    assert_eq!(harness.state().mirror.photo.asked(), Some(photo.as_path()));
    asked_again(harness, home);
    harness.state_mut().forget_sent();
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(1),
    );
    harness.run();
    photo
}

/// Get Again over a photo of the sample photos' folder open closes it first, which saves
/// its edit before the job's moves, so the session never writes it over the files they
/// bring; once the folder opens again, so does the photo.
#[test]
fn get_again_closes_a_sample_photo_open_before_getting_them_and_opens_it_after() {
    let home = Home::new("samples-again-open");
    let mut harness = sampled(&home);
    let photo = got_again_with_open(&mut harness, &home, &home.samples.clone());
    let commands = harness.state_mut().take_commands();
    let at = |kind: fn(&Command) -> bool| commands.iter().position(kind);
    let closed = at(|command| matches!(command, Command::Close));
    let got = at(|command| matches!(command, Command::Library(LibraryCommand::GetSamples { .. })));
    assert!(
        matches!((closed, got), (Some(closed), Some(got)) if closed < got),
        "Close, then GetSamples: {commands:?}"
    );
    // Its answer opens the folder; once it lists the photo, it opens again.
    let (number, _) = get_samples(&harness).expect("sent");
    let folder = home.samples.clone();
    let got = LibraryEvent::SamplesGot {
        open: number,
        folder,
    };
    harness.state().queue(Event::Library(got));
    harness.run();
    let opened = sent(&harness, |command| {
        matches!(command, LibraryCommand::Open(_))
    });
    let (open, _) = opened.expect("the folder opened");
    harness.state().queue(folder_opened(open, &home.samples));
    harness.state().queue(listed(open, &["one.ARW"], true));
    harness.run();
    assert!(
        harness.state().commands().contains(&Command::Open(photo)),
        "{:?}",
        harness.state().commands()
    );
}

/// A photo of another folder open stays open through Get Again: nothing of it is closed.
#[test]
fn get_again_leaves_a_photo_of_another_folder_open() {
    let home = Home::new("samples-again-elsewhere");
    let mut harness = sampled(&home);
    let elsewhere = home.pictures.join("Trip");
    got_again_with_open(&mut harness, &home, &elsewhere);
    let commands = harness.state().commands();
    assert!(get_samples(&harness).is_some(), "sent");
    assert!(!commands.contains(&Command::Close), "{commands:?}");
}

#[test]
fn a_lookup_that_fails_with_the_folder_there_says_why_and_asks_nothing_else() {
    let home = Home::new("samples-there-failed");
    let mut harness = sampled(&home);
    choose_with_folder_there(&mut harness, &home);
    let (open, _) = look_up(&harness).expect("looked up");
    let failure = SamplesFailure::Connection;
    let failed = LibraryEvent::SamplesFailed { open, failure };
    harness.state().queue(Event::Library(failed));
    harness.run();
    let [request] = &alerts(&harness)[..] else {
        panic!("one alert: why");
    };
    assert_eq!(request.title, "Can’t get the sample photos");
    assert_eq!(get_samples(&harness), None, "nothing downloaded");
}

#[test]
fn get_photos_gets_them_and_their_folder_opens_as_a_drop_of_it() {
    let home = Home::new("samples-got");
    let mut harness = sampled(&home);
    asked(&mut harness);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (number, sent) = get_samples(&harness).expect("sent on Get Photos");
    let parent = home.pictures.clone();
    let release = release(1);
    let replace = false;
    assert_eq!(
        sent,
        LibraryCommand::GetSamples {
            release,
            parent,
            replace
        }
    );
    harness.state_mut().forget_sent();
    // The folder made by the job, as the session would.
    std::fs::create_dir(&home.samples).expect("the sample photos' folder");
    // An answer to another command opens nothing.
    for open in [number - 1, number] {
        let folder = home.samples.clone();
        harness
            .state()
            .queue(Event::Library(LibraryEvent::SamplesGot { open, folder }));
        harness.run();
        if open != number {
            assert!(harness.state().commands().is_empty(), "not its answer");
        }
    }
    assert_eq!(harness.state().commands(), dropped(&home.samples));
    assert_eq!(alerts(&harness).len(), 1, "only the question");
}

/// A folder the person opens while the photos download stays open once they have come:
/// the sample photos' folder is not opened over it.
#[test]
fn a_folder_opened_while_they_download_stays_once_they_have_come() {
    let home = Home::new("samples-opened-since");
    let mut harness = sampled(&home);
    asked(&mut harness);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (open, _) = get_samples(&harness).expect("sent on Get Photos");
    let trip = home.pictures.join("Trip");
    std::fs::create_dir(&trip).expect("a folder of the person's own");
    harness
        .state_mut()
        .open_folder_at(trip.to_str().unwrap(), &["one.ARW"]);
    harness.run();
    harness.state_mut().forget_sent();
    std::fs::create_dir(&home.samples).expect("the sample photos' folder");
    let folder = home.samples.clone();
    let got = LibraryEvent::SamplesGot { open, folder };
    harness.state().queue(Event::Library(got));
    harness.run();
    assert_eq!(harness.state().commands(), [], "nothing opened");
    assert_eq!(harness.state().mirror.folder.root(), Some(trip.as_path()));
    assert_eq!(alerts(&harness).len(), 1, "only the question");
}

/// A folder the person chooses in Collections' tree while the photos download, the tree's
/// root staying, stays shown once they have come.
#[test]
fn a_folder_chosen_in_the_tree_while_they_download_stays_once_they_have_come() {
    let home = Home::new("samples-chosen-since");
    let mut harness = sampled(&home);
    let trip = home.pictures.join("Trip");
    let day = trip.join("Day 1");
    std::fs::create_dir_all(&day).expect("a folder of the person's own");
    harness
        .state_mut()
        .open_folder_at(trip.to_str().unwrap(), &["one.ARW"]);
    harness.run();
    asked(&mut harness);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (open, _) = get_samples(&harness).expect("sent on Get Photos");
    harness.state_mut().choose_folder_at(&day, &["two.ARW"]);
    harness.run();
    harness.state_mut().forget_sent();
    std::fs::create_dir(&home.samples).expect("the sample photos' folder");
    let folder = home.samples.clone();
    let got = LibraryEvent::SamplesGot { open, folder };
    harness.state().queue(Event::Library(got));
    harness.run();
    assert_eq!(harness.state().commands(), [], "nothing opened");
    assert_eq!(harness.state().mirror.folder.root(), Some(trip.as_path()));
    assert_eq!(harness.state().mirror.folder.shown(), Some(day.as_path()));
}

/// The folder shown opened as a way in while the photos download, from Collections' recents
/// say, becomes the root and stays once they have come, though the folder shown is the same.
#[test]
fn the_folder_shown_opened_as_the_root_while_they_download_stays_once_they_have_come() {
    let home = Home::new("samples-rooted-since");
    let mut harness = sampled(&home);
    let trip = home.pictures.join("Trip");
    let day = trip.join("Day 1");
    std::fs::create_dir_all(&day).expect("a folder of the person's own");
    harness
        .state_mut()
        .open_folder_at(trip.to_str().unwrap(), &["one.ARW"]);
    harness.run();
    harness.state_mut().choose_folder_at(&day, &["two.ARW"]);
    harness.run();
    asked(&mut harness);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (open, _) = get_samples(&harness).expect("sent on Get Photos");
    harness
        .state_mut()
        .open_folder_at(day.to_str().unwrap(), &["two.ARW"]);
    harness.run();
    harness.state_mut().forget_sent();
    std::fs::create_dir(&home.samples).expect("the sample photos' folder");
    let folder = home.samples.clone();
    let got = LibraryEvent::SamplesGot { open, folder };
    harness.state().queue(Event::Library(got));
    harness.run();
    assert_eq!(harness.state().commands(), [], "nothing opened");
    assert_eq!(harness.state().mirror.folder.root(), Some(day.as_path()));
}

#[test]
fn a_failure_says_why_in_an_alert_and_opens_nothing() {
    let home = Home::new("samples-failed");
    let mut harness = sampled(&home);
    asked(&mut harness);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (open, _) = get_samples(&harness).expect("sent on Get Photos");
    harness.state_mut().forget_sent();
    let failure = SamplesFailure::Connection;
    harness
        .state()
        .queue(Event::Library(LibraryEvent::SamplesFailed {
            open,
            failure,
        }));
    harness.run();
    let alerts = alerts(&harness);
    let [_, told] = &alerts[..] else {
        panic!("the question, then why: {alerts:?}");
    };
    assert_eq!(told.title, "Can’t get the sample photos");
    assert_eq!(
        told.message,
        "Apertrust can’t reach the server they come from. Check your internet connection \
         and try again."
    );
    let buttons: Vec<_> = (told.buttons.iter())
        .map(|button| (button.label.as_str(), button.role))
        .collect();
    assert_eq!(buttons, [("OK", alert::Role::Cancel)]);
    assert!(harness.state().commands().is_empty(), "nothing opens");
}

/// Where the platform shows no alert, Get Sample Photos… is drawn disabled, saying why, as
/// Help is where it would ask, and does nothing.
#[test]
fn without_alerts_get_sample_photos_rests_saying_why() {
    let home = Home::new("samples-no-alert");
    let os = OperatingSystem::Unknown;
    let mut harness = sampled_on(os, FakeHost::on(os), settings::Help::default(), &home);
    alt(&mut harness, Key::H, Some("h"));
    let (enabled, _, _) = menu_line(&harness, Role::MenuItem, "Get Sample Photos…");
    assert!(!enabled, "it would ask, and cannot here");
    assert_eq!(why(&harness), Some(samples::NO_ALERT));
    choose(&mut harness);
    assert!(harness.state().commands().is_empty(), "nothing sent");
    assert!(harness.state().stand.urls().is_empty());
}

/// Why Get Sample Photos… cannot run, as its item says.
fn why(harness: &Harness<'_, Bench>) -> Option<&'static str> {
    let state = harness.state().shell_state(&harness.ctx);
    actions::why_unavailable(ActionId::SAMPLE_PHOTOS, &state)
}

/// Where the system names no Pictures folder, Linux's without its user folders, Get
/// Sample Photos… has nowhere to put them: drawn disabled, saying why, and does nothing.
#[test]
fn without_a_pictures_folder_get_sample_photos_rests_saying_why() {
    let home = Home::new("samples-no-pictures");
    let mut harness = sampled(&home);
    harness.state_mut().places.pictures = None;
    harness.run();
    alt(&mut harness, Key::H, Some("h"));
    let (enabled, _, _) = menu_line(&harness, Role::MenuItem, "Get Sample Photos…");
    assert!(!enabled, "nowhere to put them");
    assert_eq!(why(&harness), Some(samples::NO_PICTURES));
    choose(&mut harness);
    assert!(alerts(&harness).is_empty(), "nothing asked");
    assert!(harness.state().commands().is_empty(), "nothing sent");
}

/// While the sample photos download, the item asks nothing and sends nothing, so a second
/// download never writes beside the first: it brings the jobs window, with their row, to
/// the front.
#[test]
fn while_they_download_the_item_shows_the_jobs_window_and_gets_nothing() {
    use apertrust_engine::jobs::{JobEvent, Message, Progress, Queue, State};
    let home = Home::new("samples-running");
    let mut harness = sampled(&home);
    let job = crate::testing::jobs::ids(1)[0];
    let added = JobEvent::Added {
        job,
        kind: samples::JOB,
        queue: Some(Queue::UserForeground),
        title: Message::new("job-samples"),
        cancellable: true,
        destination: None,
        detail: None,
        progress: Progress::default(),
        retries: None,
        quiet: false,
    };
    harness.state().queue(crate::testing::jobs::job(added));
    harness.run();
    // Its own start opened the window; closed since.
    let host = harness.state().host.clone();
    host.0.borrow_mut().jobs = None;
    let opened = host.0.borrow().jobs_opened.len();
    choose(&mut harness);
    assert!(alerts(&harness).is_empty(), "nothing asked");
    assert_eq!(get_samples(&harness), None, "nothing sent");
    assert_eq!(host.0.borrow().jobs_opened.len(), opened + 1);
    assert_eq!(host.0.borrow().jobs_opened.last(), Some(&(None, true)));
    assert_eq!(look_up(&harness), None, "nothing looked up");
    // Once it has ended, the item asks again, the jobs window closed.
    let ended = crate::testing::jobs::ended(job, State::Cancelled, None);
    harness.state().queue(ended);
    harness.run();
    host.0.borrow_mut().jobs = None;
    asked(&mut harness);
    assert_eq!(alerts(&harness).len(), 1, "asked");
}
