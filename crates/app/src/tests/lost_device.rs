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

//! A lost graphics device through the app's own frame (decision 145; `crate::lost`): the
//! device destroyed, which wgpu reports lost as a driver's reset is, the frame says so in
//! the system's alert, once, saves what the quit saves and asks to end, and draws nothing.
//! The alert and the end are the recorded stand-ins `Standing::ends` hands. The session is
//! the recorded one, which answers only as a test says: not at all, or, as the engine's does
//! to a command it takes while the device is lost, with the edit's write and its word of
//! the loss ([`tells_the_loss_when_woken`]).

use std::time::Duration;

use super::*;
use crate::lost::{EXIT_STATUS, Ending};
use crate::testing::lost::{Recording, destroy, device};
use apertrust_engine::gpu::GpuContext;
use apertrust_engine::session::{Command, CopyState, MetadataState};

/// How long the end waits for a session that does not answer, in these tests.
const WAIT: Duration = Duration::from_millis(300);

/// The bench whose app watches a device of its own, which the test may destroy, with what
/// it asked of the world.
fn watching(
    mut harness: Harness<'static, Bench>,
) -> (Harness<'static, Bench>, GpuContext, Recording) {
    let gpu = device();
    let ends = harness.state().stand.ends();
    let ending = Ending::new(Some(gpu.clone()), Arc::new(ends.clone())).waiting(WAIT);
    harness.state_mut().lost = Arc::new(ending);
    (harness, gpu, ends)
}

/// The session answers a command it is woken with ([`Command::FreeMemory`], which the end
/// sends where the window found the loss first) as the engine's turn does while the device
/// is lost: the write of the edit it saves, `written` as its path and the command it is
/// through, then its word of the loss, then the commands it refuses for it, `refused`. The
/// alert must not have been asked yet: the end waits for this first.
fn tells_the_loss_when_woken(
    harness: &Harness<'_, Bench>,
    ends: &Recording,
    written: Option<(PathBuf, u64)>,
    refused: Option<u64>,
) {
    let ends = ends.clone();
    harness.state().record.answer(move |command, _| {
        if !matches!(command, Command::FreeMemory) {
            return Vec::new();
        }
        assert!(ends.alerts().is_empty(), "the alert came before the wake");
        let lost = || {
            Box::new(SessionError::DeviceLost(
                "Destroyed: Device is destroyed.".into(),
            ))
        };
        let mut events = Vec::new();
        if let Some((path, through)) = &written {
            events.push(Event::Saved {
                path: path.clone(),
                through: *through,
            });
        }
        events.push(Event::Failed(*lost()));
        if let Some(command) = refused {
            events.push(Event::Failed(SessionError::Refused {
                command,
                error: lost(),
            }));
        }
        events
    });
}

/// Whether the app woke the session, as the end does where the window found the loss.
fn woke(harness: &Harness<'_, Bench>) -> bool {
    let sent = harness.state().record.sent();
    sent.iter()
        .any(|command| matches!(command, Command::FreeMemory))
}

/// The photo open's edit file.
fn edit_file(harness: &Harness<'_, Bench>) -> PathBuf {
    let photo = harness.state().mirror.photo.path().expect("a photo open");
    apertrust_engine::sidecar::path_for(photo)
}

/// Whether the last frame drew anything at all.
fn drew(harness: &Harness<'_, Bench>) -> bool {
    !harness.output().shapes.is_empty()
}

/// The device lost between two frames: the next asks for the alert once, with the driver's
/// reason, and for the end; it and every frame after draw nothing, and the alert is never
/// asked again.
#[test]
fn a_lost_device_asks_for_the_message_and_the_end_and_the_frame_draws_nothing() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    tells_the_loss_when_woken(&harness, &ends, None, None);
    harness.step();
    harness.step();
    assert!(drew(&harness), "the frame draws while the device is whole");
    assert!(ends.alerts().is_empty() && ends.exits().is_empty());

    assert!(
        !woke(&harness),
        "the session is left alone while the device is whole"
    );

    destroy(&gpu);
    let reason = gpu.lost().expect("the destroyed device is lost").to_owned();
    harness.step();
    assert!(woke(&harness), "an idle session is woken to save the edit");
    assert!(!drew(&harness), "nothing is drawn on a lost device");
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0].title, "The graphics card stopped");
    assert!(
        alerts[0].body.contains("Your edits are saved"),
        "{:?}",
        alerts[0]
    );
    assert!(
        alerts[0].detail.contains(&reason),
        "{:?} for {reason}",
        alerts[0]
    );
    assert_eq!(ends.exits(), [EXIT_STATUS]);

    // Should the end not take the process at once, the frames after draw nothing and ask
    // for nothing more.
    harness.step();
    harness.step();
    assert!(!drew(&harness));
    assert_eq!(ends.alerts().len(), 1);
    assert_eq!(ends.exits(), [EXIT_STATUS]);
}

/// The same end, said in the app's language: the alert is the language's words, not
/// British English's.
#[test]
fn the_message_is_in_the_language_of_the_app() {
    let settings = Settings {
        locale: Some(Locale::Uk),
        ..Settings::default()
    };
    let (mut harness, gpu, ends) = watching(bench_with(OperatingSystem::Mac, &settings));
    tells_the_loss_when_woken(&harness, &ends, None, None);
    harness.step();
    destroy(&gpu);
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0].title, "Відеокарта зупинилася");
}

/// What the session reports first: its `DeviceLost`, drained in a frame whose device the
/// window has not found lost, is the same end, with the session's reason.
#[test]
fn the_sessions_word_of_the_loss_ends_the_app_the_same_way() {
    let mut harness = bench(OperatingSystem::Mac);
    let ends = harness.state().stand.ends();
    harness.step();
    harness
        .state()
        .queue(Event::Failed(SessionError::DeviceLost(
            "Unknown: ring gfx timeout".to_owned(),
        )));
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(
        alerts[0].detail,
        "The driver said: Unknown: ring gfx timeout"
    );
    assert_eq!(ends.exits(), [EXIT_STATUS]);
    // Its edit is saved, as it told: nothing is left to wake it for.
    assert!(
        alerts[0].body.contains("Your edits are saved"),
        "{:?}",
        alerts[0]
    );
    assert!(!woke(&harness));
    // And told once: the frame that found the device lost after it asks nothing more.
    harness.step();
    assert_eq!(ends.alerts().len(), 1);
}

/// A command the session refuses with the loss is not its word of it: the alert is for
/// the loss told once.
#[test]
fn a_command_refused_for_the_loss_asks_for_nothing() {
    let mut harness = bench(OperatingSystem::Mac);
    let ends = harness.state().stand.ends();
    harness.step();
    harness.state().queue(Event::Failed(SessionError::Refused {
        command: 1,
        error: Box::new(SessionError::DeviceLost("Destroyed".to_owned())),
    }));
    harness.step();
    assert!(ends.alerts().is_empty() && ends.exits().is_empty());
}

/// What the quit writes is written before the app ends: the settings Settings changed a
/// moment ago, and the session's last word of the edit's write, which it is woken for and
/// waited for: the alert is asked after it, and says the edits are saved.
#[test]
fn the_end_wakes_the_session_and_waits_for_the_edit_s_save_before_it_says_so() {
    let folder = crate::testing::settings::Folder::new("lost-device");
    let (mut harness, gpu, ends) = watching(bench_started_in(&folder, &[]));
    let ctx = harness.ctx.clone();
    let app = &mut harness.state_mut().app;
    set_in_settings(&mut app.shell, &mut app.keeper, "theme", "light", &ctx);
    // An edit sent and its write not yet told, which the session's word comes for.
    let through = harness.state_mut().change_edit();
    assert!(harness.state().mirror.saving.writing());
    let written = (edit_file(&harness), through);
    tells_the_loss_when_woken(&harness, &ends, Some(written), None);

    destroy(&gpu);
    harness.step();
    assert!(woke(&harness));
    assert_eq!(ends.exits(), [EXIT_STATUS]);
    assert!(
        !harness.state().mirror.saving.writing(),
        "the save was taken in"
    );
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("Your edits are saved"),
        "{:?}",
        alerts[0]
    );
    assert!(folder.text().contains("light"), "{}", folder.text());
}

/// The end waits with the window's submit gate free, as the window's callback holds it
/// (`launch::Gated`): a turn of the session's that must submit before the turn that saves
/// gets the gate, and the save is waited for and said.
#[test]
fn the_end_waits_with_the_submit_gate_free() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    let through = harness.state_mut().change_edit();
    let written = edit_file(&harness);
    let gate = gpu.gate.clone();
    harness.state().record.answer(move |command, _| {
        if !matches!(command, Command::FreeMemory) {
            return Vec::new();
        }
        // The session's turn takes the gate on its own thread before it saves.
        let gate = gate.clone();
        let (took, taken) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(gate.hold());
            let _ = took.send(());
        });
        if taken.recv_timeout(WAIT).is_err() {
            return Vec::new();
        }
        vec![
            Event::Saved {
                path: written.clone(),
                through,
            },
            Event::Failed(SessionError::DeviceLost(
                "Destroyed: Device is destroyed.".into(),
            )),
        ]
    });
    destroy(&gpu);
    let held = gpu.gate.hold();
    harness.step();
    drop(held);
    assert_eq!(ends.exits(), [EXIT_STATUS]);
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("Your edits are saved"),
        "the session's turn never got the gate: {:?}",
        alerts[0]
    );
}

/// A session that never answers: once the wait is over (`Ending::wait_for`'s own tests time
/// it), the end says the last change may not be saved, and ends all the same.
#[test]
fn a_session_that_never_answers_ends_with_the_other_wording() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    harness.state_mut().change_edit();
    destroy(&gpu);
    harness.step();
    assert!(woke(&harness));
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("may not be saved"),
        "{:?}",
        alerts[0]
    );
    assert!(!alerts[0].body.contains("Your edits are saved"));
    assert_eq!(ends.exits(), [EXIT_STATUS]);
}

/// A change the session refused for the loss, which it never applied, is not saved: the end
/// does not say it is, though the session told the loss.
#[test]
fn a_change_refused_for_the_loss_is_not_said_to_be_saved() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    let through = harness.state_mut().change_edit();
    tells_the_loss_when_woken(&harness, &ends, None, Some(through));
    destroy(&gpu);
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("may not be saved"),
        "{:?}",
        alerts[0]
    );
    assert_eq!(ends.exits(), [EXIT_STATUS]);
}

/// The session's write through an earlier change, then a later one it refused for the loss:
/// the write answers only the earlier, so the end does not say the edits are saved.
#[test]
fn a_change_refused_after_an_earlier_one_saved_is_not_said_to_be_saved() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    let earlier = harness.state_mut().change_edit();
    let later = harness.state_mut().change_edit();
    let written = (edit_file(&harness), earlier);
    tells_the_loss_when_woken(&harness, &ends, Some(written), Some(later));
    destroy(&gpu);
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("may not be saved"),
        "{:?}",
        alerts[0]
    );
    assert_eq!(ends.exits(), [EXIT_STATUS]);
}

/// A Metadata field typed in with no press to end it: Quit would send its draft, but the
/// session refuses every change once the device is lost, so the end does not say the edits
/// are saved.
#[test]
fn a_metadata_draft_left_unsent_is_not_said_to_be_saved() {
    // Tall enough for the tool's fields to show unscrolled.
    let size = egui::vec2(1200.0, 1200.0);
    let bench = bench_in(OperatingSystem::Nix, &Settings::default(), size, 1.0);
    let (mut harness, gpu, ends) = watching(bench);
    tells_the_loss_when_woken(&harness, &ends, None, None);
    harness.state().queue(Event::Metadata(MetadataState {
        through: 0,
        photo: PathBuf::from(OPEN_PHOTO),
        fields: Vec::new(),
        copy: CopyState {
            name: String::new(),
            number: 1,
            count: 1,
        },
        preserved_file_name: None,
        darktable: false,
    }));
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(metadata::ID, &ctx);
    harness.run();
    harness.get_by_label("Title").click();
    harness.run();
    harness.get_by_label("Title").type_text("Morning market");
    harness.run();
    assert!(
        !(harness.state_mut().take_commands())
            .iter()
            .any(|command| matches!(command, Command::SetMetadata { .. })),
        "the draft is not sent before the loss"
    );

    destroy(&gpu);
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("may not be saved"),
        "{:?}",
        alerts[0]
    );
    assert_eq!(ends.exits(), [EXIT_STATUS]);
}

/// The photo shown asks for `/photos/b.ARW`, as a click in the Browser does, the session not
/// answering, and returns the edit file of the photo left: the loss then comes while it
/// opens.
fn switch(harness: &mut Harness<'_, Bench>) -> PathBuf {
    let left = edit_file(harness);
    let app = &mut harness.state_mut().app;
    let session = &app.session;
    let next = PathBuf::from("/photos/b.ARW");
    crate::opening::open_listed(next, &mut app.mirror, &mut |command| session.send(command));
    harness.step();
    left
}

/// The write of the photo left, told after the next photo is asked for, failed: the loss
/// while that one opens, which ends its open, does not say the edits are saved.
#[test]
fn a_failed_write_of_the_photo_left_is_not_said_to_be_saved() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    let through = harness.state_mut().change_edit();
    let left = switch(&mut harness);
    let source = std::io::Error::other("disk full");
    harness.state().queue(Event::Failed(SessionError::Save {
        path: left,
        through,
        source,
    }));
    harness.step();
    tells_the_loss_when_woken(&harness, &ends, None, None);
    destroy(&gpu);
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("may not be saved"),
        "{:?}",
        alerts[0]
    );
}

/// A change of the photo left the session had not taken when the next photo was asked
/// for, refused for the loss: never applied, it is not said to be saved.
#[test]
fn a_change_of_the_photo_left_refused_for_the_loss_is_not_said_to_be_saved() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    let through = harness.state_mut().change_edit();
    switch(&mut harness);
    tells_the_loss_when_woken(&harness, &ends, None, Some(through));
    destroy(&gpu);
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("may not be saved"),
        "{:?}",
        alerts[0]
    );
}

/// The photo left's last change written after the next photo is asked for, as an ordinary
/// switch writes it: the loss then says the edits are saved.
#[test]
fn the_photo_left_s_write_told_after_the_switch_is_said_to_be_saved() {
    let (mut harness, gpu, ends) = watching(bench(OperatingSystem::Mac));
    let through = harness.state_mut().change_edit();
    let left = switch(&mut harness);
    harness.state().queue(Event::Saved {
        path: left,
        through,
    });
    harness.step();
    tells_the_loss_when_woken(&harness, &ends, None, None);
    destroy(&gpu);
    harness.step();
    let alerts = ends.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].body.contains("Your edits are saved"),
        "{:?}",
        alerts[0]
    );
}
