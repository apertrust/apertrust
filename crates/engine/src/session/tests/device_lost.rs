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

//! A lost graphics device (decision 145): the edit saved, the photo closed and the loss told
//! once, every later command refused.

use super::*;

/// Destroys `gpu`'s device, which wgpu reports lost, as the driver's loss is, with the
/// reason Destroyed, at the first poll after: the callback sets what [`GpuContext::lost`]
/// reads.
fn destroyed(gpu: &GpuContext) {
    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::Poll);
}

/// The device lost with an edit unsaved, as a reset of the GPU would leave it: the first
/// turn after writes the edit, drops the photo and tells the loss once; the next, which
/// polls and draws nothing, refuses its command.
#[test]
fn a_lost_device_saves_the_edit_closes_the_photo_and_is_told_once() {
    let path = scratch("lost-device");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("grain", ControlValue::Number(20.0), false)]);
    assert!(driven.gpu.lost().is_none());
    // The driver's word of it reaches the context as the callback runs.
    destroyed(&driven.gpu);
    let reason = driven
        .gpu
        .lost()
        .expect("the destroyed device is lost")
        .to_owned();

    // A fitted frame a detail one went out without is owed when it happens.
    driven.engine.view.overview_behind = Some(std::time::Instant::now());
    assert!(driven.engine.overview_wait().is_some());

    // Its next turn is the one that tells it, with no command due.
    assert!(driven.engine.loss_untold());
    let taken = driven.engine.applied + 1;
    let events = driven.engine.device_lost(&reason, 1, taken);
    assert!(!driven.engine.loss_untold());
    let told: Vec<_> = (events.iter())
        .filter(|e| matches!(e, Event::Failed(SessionError::DeviceLost(_))))
        .collect();
    assert_eq!(told.len(), 1, "{events:?}");
    assert!(driven.engine.open.is_none());
    // Nothing is owed to the photo that went: the loop waits for commands again.
    assert!(driven.engine.overview_wait().is_none());
    // The edit the photo held is on disk.
    let xml = std::fs::read_to_string(&sidecar).expect("the edit was saved");
    assert!(xml.contains(r#"control:grain="20""#), "{xml}");
    // Its command is refused with the loss, as the later ones are, never told again.
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Failed(SessionError::Refused { command, error })
            if *command == taken && matches!(**error, SessionError::DeviceLost(_))
    )));
    let later = driven.engine.device_lost(&reason, 2, taken + 2);
    assert!(
        matches!(&later[..], [
            Event::Failed(SessionError::Refused { command: a, .. }),
            Event::Failed(SessionError::Refused { command: b, .. }),
        ] if (*a, *b) == (taken + 1, taken + 2)),
        "{later:?}"
    );
    assert_eq!(driven.engine.applied, taken + 2);
    remove(&path);
}

/// The edit's write as the loss is told answers the commands applied before it, never the
/// turn's own, which it refuses: a change the session never applied is not reported saved.
#[test]
fn the_save_at_the_loss_is_through_the_commands_before_the_refused_ones() {
    let path = scratch("lost-device-through");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("grain", ControlValue::Number(20.0), false)]);
    let applied = driven.engine.applied;
    destroyed(&driven.gpu);
    let reason = driven
        .gpu
        .lost()
        .expect("the destroyed device is lost")
        .to_owned();

    // One more change, which the turn that tells the loss refuses.
    let refused = applied + 1;
    driven.engine.device_lost(&reason, 1, refused);
    let writes = driven.writes();
    assert!(
        matches!(&writes[..], [Event::Saved { through, .. }] if *through == applied),
        "{writes:?} for the change {refused} refused"
    );
    remove(&path);
}

/// The session's word that it saved for the loss, which a client reads from any thread
/// without the events: never while the device is whole, and by the time the loss is told,
/// the edit it saved already on disk.
#[test]
fn the_session_says_it_saved_for_the_loss_once_the_edit_is_on_disk() {
    let gpu = gpu();
    let path = scratch("lost-device-saved");
    let sidecar = sidecar::path_for(&path);
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    let saved = session.loss_saved();
    open_live(&session, &wakes, &path);
    // A gesture's change, which only the save for the loss writes.
    session.send(set("grain", ControlValue::Number(20.0), false));
    until(&session, &wakes, |e| matches!(e, Event::Values(_)));
    assert!(!saved.saved(), "said with the device whole");

    destroyed(&gpu);
    // Woken as the app's end wakes it, by a command its turn refuses for the loss.
    session.send(Command::FreeMemory);
    until(&session, &wakes, |e| {
        matches!(e, Event::Failed(SessionError::DeviceLost(_)))
    });
    assert!(saved.saved(), "not said as the loss is told");
    let xml = std::fs::read_to_string(&sidecar).expect("the edit was saved");
    assert!(xml.contains(r#"control:grain="20""#), "{xml}");
    drop(session);
    remove(&path);
}
