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

//! The Welcome assistant's Your photos in the app's frame (decision 155): Download and Open
//! gets the sample photos with no question and its folder opens when they are got, a failure
//! is told on the page with Try Again, the assistant staying, and a software renderer is
//! said above the foot. The session is the recorded one: nothing is downloaded.

use apertrust_engine::session::library::SamplesFailure;
use apertrust_library::samples::{self as library_samples, Release};
use egui::accesskit::Role;
use egui_kittest::Harness;

use super::benches::bench_welcoming;
use super::*;
use crate::hardware::InUse;
use crate::testing::settings::Folder;

const FAILED: &str = "Couldn’t download the sample photos. Check the internet connection.";
const SLOW: &str = "Editing will be slow: no graphics card was found.";

/// The assistant on Your photos, with a Pictures folder in `folder`, its host showing the
/// alerts Get Sample Photos… would ask its question in, so that no alert is a fact.
fn on_photos(folder: &Folder) -> (Harness<'static, Bench>, PathBuf) {
    std::fs::write(
        folder.0.join("state.toml"),
        "[welcome]\nstep = \"photos\"\n",
    )
    .expect("kept");
    let pictures = folder.0.join("Pictures");
    std::fs::create_dir(&pictures).expect("a Pictures folder");
    let mut harness = bench_welcoming(folder);
    let bench = harness.state_mut();
    bench.pictures = Some(pictures.clone());
    bench.places.pictures = Some(pictures.clone());
    bench.places.home = Some(folder.0.clone());
    {
        let mut host = bench.host.0.borrow_mut();
        host.native_alerts = true;
        host.drawn_alerts = true;
    }
    harness.run();
    harness.state_mut().forget_sent();
    (harness, pictures)
}

fn click(harness: &mut Harness<'_, Bench>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// Download and Open (or Try Again) pressed, and the frame that takes the folder's look.
fn download(harness: &mut Harness<'_, Bench>, label: &str) {
    click(harness, label);
    harness.state_mut().samples.wait();
    harness.run();
}

fn shows_welcome(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::Dialog, "Welcome to Apertrust")
        .is_some()
}

fn alerts(harness: &Harness<'_, Bench>) -> usize {
    harness.state().host.0.borrow().alerts.len()
}

/// The last library command `kind` accepts, with its number.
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

fn look_up(harness: &Harness<'_, Bench>) -> Option<(u64, LibraryCommand)> {
    sent(harness, |c| {
        matches!(c, LibraryCommand::LookUpSamples { .. })
    })
}

fn get_samples(harness: &Harness<'_, Bench>) -> Option<(u64, LibraryCommand)> {
    sent(harness, |c| matches!(c, LibraryCommand::GetSamples { .. }))
}

fn release() -> Release {
    Release {
        number: 1,
        size: 343_059_088,
        sha256: "ab".repeat(32),
    }
}

/// The session answers the last `LookUpSamples` with the release, and a frame takes it.
fn looked_up(harness: &mut Harness<'_, Bench>) {
    let (open, _) = look_up(harness).expect("looked up");
    let release = release();
    let answer = LibraryEvent::SamplesRelease { open, release };
    harness.state().queue(Event::Library(answer));
    harness.run();
}

/// The session says the command numbered `open` failed with `failure`.
fn failed(harness: &mut Harness<'_, Bench>, open: u64, failure: SamplesFailure) {
    let answer = LibraryEvent::SamplesFailed { open, failure };
    harness.state().queue(Event::Library(answer));
    harness.run();
}

fn state(harness: &mut Harness<'_, Bench>, folder: &Folder) -> String {
    harness.state_mut().shell.recents.flush();
    std::fs::read_to_string(folder.0.join("state.toml")).unwrap_or_default()
}

/// Download and Open looks the release up and gets it at once, asking nothing, however the
/// Get Sample Photos… item would have asked; the folder opens when the job answers, which
/// ends the assistant.
#[test]
fn download_and_open_gets_the_samples_asking_nothing_and_opens_the_folder() {
    let folder = Folder::new("welcome-samples-got");
    let (mut harness, pictures) = on_photos(&folder);
    download(&mut harness, "Download and Open");
    let (_, asked) = look_up(&harness).expect("looked up");
    assert_eq!(asked, LibraryCommand::LookUpSamples { release: None });
    looked_up(&mut harness);
    assert_eq!(alerts(&harness), 0, "no question");
    let (number, got) = get_samples(&harness).expect("got");
    let (release, parent, replace) = (release(), pictures.clone(), false);
    let expected = LibraryCommand::GetSamples {
        release,
        parent,
        replace,
    };
    assert_eq!(got, expected);
    assert!(shows_welcome(&harness), "until the folder opens");
    let samples = library_samples::destination(&pictures);
    let open = LibraryEvent::SamplesGot {
        open: number,
        folder: samples.clone(),
    };
    harness.state().queue(Event::Library(open));
    harness.run();
    let opens = Command::Library(LibraryCommand::Open(Source::Folder(samples.clone())));
    assert!(harness.state().commands().contains(&opens));
    assert!(!shows_welcome(&harness));
    // Done once the folder has opened.
    let (open, _) = sent(&harness, |c| matches!(c, LibraryCommand::Open(_))).expect("opened");
    let opened = crate::testing::opening::folder_opened(open, &samples);
    harness.state().queue(opened);
    harness.run();
    assert!(state(&mut harness, &folder).contains("done = true"));
}

/// The folder there already opens at once, nothing looked up or downloaded: it works with no
/// connection, and the click is the whole answer.
#[test]
fn download_and_open_opens_the_folder_there_downloading_nothing() {
    let folder = Folder::new("welcome-samples-there");
    let (mut harness, pictures) = on_photos(&folder);
    let samples = library_samples::destination(&pictures);
    std::fs::create_dir_all(&samples).expect("the sample photos' folder");
    download(&mut harness, "Download and Open");
    assert_eq!(look_up(&harness), None);
    assert_eq!(get_samples(&harness), None);
    assert_eq!(alerts(&harness), 0);
    let opens = Command::Library(LibraryCommand::Open(Source::Folder(samples)));
    assert!(harness.state().commands().contains(&opens));
    assert!(!shows_welcome(&harness));
}

/// A download that fails, at its lookup or at the job, says why on the page under Sample
/// photos, in place of the alert Get Sample Photos… shows; the assistant stays, nothing
/// opens, and Try Again starts it over, the line gone while it runs.
#[test]
fn a_failed_download_keeps_the_page_with_its_line_and_try_again_starts_it_over() {
    for at_the_job in [false, true] {
        let folder = Folder::new("welcome-samples-failed");
        let (mut harness, _) = on_photos(&folder);
        download(&mut harness, "Download and Open");
        let (open, _) = look_up(&harness).expect("looked up");
        let open = if at_the_job {
            looked_up(&mut harness);
            get_samples(&harness).expect("got").0
        } else {
            open
        };
        harness.state_mut().forget_sent();
        failed(&mut harness, open, SamplesFailure::Connection);
        assert!(shows_welcome(&harness), "{at_the_job}");
        harness.get_by_label(FAILED);
        harness.get_by_label("Try Again");
        assert!(harness.query_by_label("Download and Open").is_none());
        assert_eq!(alerts(&harness), 0, "{at_the_job}: the line, not the alert");
        assert!(harness.state().commands().is_empty(), "{at_the_job}");
        let text = state(&mut harness, &folder);
        assert!(!text.contains("done"), "{at_the_job}: {text}");
        download(&mut harness, "Try Again");
        assert!(harness.query_by_label(FAILED).is_none(), "{at_the_job}");
        let (again, _) = look_up(&harness).expect("looked up again");
        assert!(again > open, "{at_the_job}: asked again");
    }
}

/// A file that could not be written has its own line: the connection is not at fault.
#[test]
fn a_download_that_cannot_write_says_so_not_the_connection() {
    let folder = Folder::new("welcome-samples-save");
    let (mut harness, _) = on_photos(&folder);
    download(&mut harness, "Download and Open");
    looked_up(&mut harness);
    let (open, _) = get_samples(&harness).expect("got");
    let (path, reason) = (PathBuf::from("/Pictures/x"), "disk full".to_owned());
    failed(&mut harness, open, SamplesFailure::File { path, reason });
    harness.get_by_label("Couldn’t save the sample photos. Check the free space on this computer.");
    assert!(harness.query_by_label(FAILED).is_none());
    harness.get_by_label("Try Again");
}

/// A folder of the person's own still works after a failure: Choose Folder… asks the system
/// for a folder.
#[test]
fn a_folder_of_my_own_still_works_after_a_failure() {
    let folder = Folder::new("welcome-samples-own");
    let (mut harness, _) = on_photos(&folder);
    download(&mut harness, "Download and Open");
    let (open, _) = look_up(&harness).expect("looked up");
    failed(&mut harness, open, SamplesFailure::Connection);
    harness.get_by_label(FAILED);
    click(&mut harness, "Choose Folder…");
    let picks = harness.state().stand.person().picks.clone();
    assert_eq!(picks, [crate::dialogs::Pick::Folder]);
}

/// A failure after the assistant has ended, anything opened meanwhile, is the alert again:
/// the line has no page to be on.
#[test]
fn a_failure_after_the_assistant_ended_is_the_alert() {
    let folder = Folder::new("welcome-samples-ended");
    let (mut harness, _) = on_photos(&folder);
    download(&mut harness, "Download and Open");
    let (open, _) = look_up(&harness).expect("looked up");
    harness.state().open_photo();
    harness.run();
    failed(&mut harness, open, SamplesFailure::Connection);
    assert_eq!(alerts(&harness), 1);
}

fn on_a(software: bool) -> InUse {
    InUse {
        name: "Test GPU".to_owned(),
        backend: eframe::egui_wgpu::wgpu::Backend::Vulkan,
        software,
        chosen: false,
        description: "Test GPU (Vulkan, Cpu)".to_owned(),
    }
}

/// Where the engine opened a software renderer, Your photos says editing will be slow, and
/// says so on that page alone; a graphics card says nothing.
#[test]
fn a_software_renderer_is_said_above_the_foot_on_your_photos_only() {
    for software in [true, false] {
        let folder = Folder::new("welcome-samples-slow");
        let (mut harness, _) = on_photos(&folder);
        harness.state_mut().hardware.in_use = Some(on_a(software));
        harness.run();
        assert_eq!(harness.query_by_label(SLOW).is_some(), software);
        click(&mut harness, "Back");
        assert!(
            harness.query_by_label(SLOW).is_none(),
            "{software}: on the Import page"
        );
    }
}

/// Get Sample Photos… asked after Download and Open, whose job was cancelled and answered
/// nothing, asks its question as ever: the assistant's click does not stay behind.
#[test]
fn get_sample_photos_asks_its_question_after_a_download_and_open_that_ended_silently() {
    let folder = Folder::new("welcome-samples-menu");
    let (mut harness, _) = on_photos(&folder);
    download(&mut harness, "Download and Open");
    looked_up(&mut harness);
    assert!(get_samples(&harness).is_some());
    let ctx = harness.ctx.clone();
    let item = [crate::actions::ActionId::SAMPLE_PHOTOS];
    harness.state_mut().app.run_actions(item, &ctx, &[]);
    harness.run();
    harness.state_mut().samples.wait();
    harness.run();
    looked_up(&mut harness);
    assert_eq!(alerts(&harness), 1, "the question");
}

/// Get Sample Photos… chosen while Download and Open's download runs only shows the jobs
/// window: the download's failure is still the assistant's line, not the alert.
#[test]
fn get_sample_photos_while_the_download_runs_leaves_its_failure_on_the_page() {
    use apertrust_engine::jobs::{JobEvent, Message, Progress, Queue};
    let folder = Folder::new("welcome-samples-running");
    let (mut harness, _) = on_photos(&folder);
    download(&mut harness, "Download and Open");
    looked_up(&mut harness);
    let (open, _) = get_samples(&harness).expect("got");
    let job = crate::testing::jobs::ids(1)[0];
    let added = JobEvent::Added {
        job,
        kind: crate::samples::JOB,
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
    let ctx = harness.ctx.clone();
    let item = [crate::actions::ActionId::SAMPLE_PHOTOS];
    harness.state_mut().app.run_actions(item, &ctx, &[]);
    harness.run();
    failed(&mut harness, open, SamplesFailure::Connection);
    assert_eq!(alerts(&harness), 0, "the line, not the alert");
    harness.get_by_label(FAILED);
}

/// Get Sample Photos… chosen after Download and Open has sent its `GetSamples`, before the
/// job is told, starts the item's own lookup; the download's failure is still the
/// assistant's line, not the alert: each command keeps the mode it was sent in.
#[test]
fn a_download_keeps_the_assistant_s_mode_when_the_item_is_chosen_meanwhile() {
    let folder = Folder::new("welcome-samples-mode");
    let (mut harness, _) = on_photos(&folder);
    download(&mut harness, "Download and Open");
    looked_up(&mut harness);
    let (open, _) = get_samples(&harness).expect("got");
    let ctx = harness.ctx.clone();
    let item = [crate::actions::ActionId::SAMPLE_PHOTOS];
    harness.state_mut().app.run_actions(item, &ctx, &[]);
    harness.run();
    harness.state_mut().samples.wait();
    harness.run();
    let (lookup, _) = look_up(&harness).expect("the item's own lookup");
    assert!(lookup > open, "looked up after the download was sent");
    failed(&mut harness, open, SamplesFailure::Connection);
    assert_eq!(alerts(&harness), 0, "the line, not the alert");
    harness.get_by_label(FAILED);
}
