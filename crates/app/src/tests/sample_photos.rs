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

//! Help › Get Sample Photos… (decision 129): asked first, naming the size and the folder;
//! Cancel gets nothing; Get Photos sends `GetSamples`, whose answer opens the folder as a
//! drop of it does or says why not; the folder there already opens with nothing asked;
//! while they download, the item brings the jobs window forward; and where the platform
//! shows no alert, or names no Pictures folder, the item rests, saying why. The session is
//! the recorded one: nothing is downloaded.

use apertrust_engine::session::library::SamplesFailure;
use apertrust_library::samples::{self as library_samples, Release};
use apertrust_ui::alert;

use super::*;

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

/// The `GetSamples` sent, with its number, if one was.
fn get_samples(harness: &Harness<'_, Bench>) -> Option<(u64, LibraryCommand)> {
    let sent = harness.state().record.sent();
    sent.into_iter()
        .zip(1..)
        .find_map(|(command, number)| match command {
            Command::Library(command @ LibraryCommand::GetSamples { .. }) => {
                Some((number, command))
            }
            _ => None,
        })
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
fn get_sample_photos_asks_first_naming_their_size_and_folder() {
    let home = Home::new("samples-asks");
    let mut harness = sampled(&home);
    choose(&mut harness);
    let [request] = &alerts(&harness)[..] else {
        panic!("one alert");
    };
    assert_eq!(request.title, "Get the sample photos?");
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let size = crate::format::size(Release::pinned().size, &words);
    assert_eq!(
        request.message,
        format!(
            "Apertrust downloads its sample photos, {size}, into \
             ~/Pictures/Apertrust Sample Photos and opens them."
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

#[test]
fn another_release_is_asked_by_its_number_and_sent() {
    let home = Home::new("samples-release");
    let release = Release::pinned().number + 1;
    let help = settings::Help {
        samples: Some(release),
        ..settings::Help::default()
    };
    let mut harness = sampled_on(OperatingSystem::Nix, with_drawn_alerts(), help, &home);
    choose(&mut harness);
    let message = alerts(&harness)[0].message.clone();
    assert_eq!(
        message,
        format!(
            "Apertrust downloads release {release} of its sample photos into \
             ~/Pictures/Apertrust Sample Photos and opens them."
        )
    );
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (_, sent) = get_samples(&harness).expect("sent");
    let parent = home.pictures.clone();
    let release = Some(release);
    assert_eq!(sent, LibraryCommand::GetSamples { release, parent });
}

#[test]
fn cancel_gets_nothing_and_the_item_asks_again() {
    for answer in [
        dialog_host::Answer::Pressed(1),
        dialog_host::Answer::Dismissed,
    ] {
        let home = Home::new("samples-cancel");
        let mut harness = sampled(&home);
        choose(&mut harness);
        answer_alert(&harness.state().host.clone(), answer);
        harness.run();
        assert_eq!(get_samples(&harness), None, "{answer:?}");
        assert!(harness.state().commands().is_empty(), "{answer:?}");
        choose(&mut harness);
        assert_eq!(alerts(&harness).len(), 2, "{answer:?}: asked again");
    }
}

#[test]
fn the_folder_there_already_opens_as_a_drop_of_it_with_nothing_asked() {
    let home = Home::new("samples-there");
    std::fs::create_dir(&home.samples).expect("the sample photos' folder");
    let mut harness = sampled(&home);
    choose(&mut harness);
    assert!(alerts(&harness).is_empty(), "nothing asked");
    assert_eq!(get_samples(&harness), None, "nothing downloaded");
    assert_eq!(harness.state().commands(), dropped(&home.samples));
}

#[test]
fn get_photos_gets_them_and_their_folder_opens_as_a_drop_of_it() {
    let home = Home::new("samples-got");
    let mut harness = sampled(&home);
    choose(&mut harness);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let (number, sent) = get_samples(&harness).expect("sent on Get Photos");
    let parent = home.pictures.clone();
    let release = None;
    assert_eq!(sent, LibraryCommand::GetSamples { release, parent });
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

#[test]
fn a_failure_says_why_in_an_alert_and_opens_nothing() {
    let home = Home::new("samples-failed");
    let mut harness = sampled(&home);
    choose(&mut harness);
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

/// Where the platform shows no alert, Windows' until its task dialog is built, Get Sample
/// Photos… is drawn disabled, saying why, as Help is where it would ask, and does nothing.
#[test]
fn without_alerts_get_sample_photos_rests_saying_why() {
    let home = Home::new("samples-no-alert");
    let os = OperatingSystem::Windows;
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
    // Once it has ended, the item asks again, the jobs window closed.
    let ended = crate::testing::jobs::ended(job, State::Cancelled, None);
    harness.state().queue(ended);
    harness.run();
    host.0.borrow_mut().jobs = None;
    choose(&mut harness);
    assert_eq!(alerts(&harness).len(), 1, "asked");
}
