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

//! The session's notices (`Event::Notice`), through the app's frame: said over the photo,
//! as darktable logs them.

use super::*;

/// Rotate and perspective's failed fit's notice, in en-GB.
const FAILED: &str = "Automatic cropping failed.";

/// The notice the session tells as Rotate and perspective's failed fit sets Automatic
/// cropping off (decision 126).
fn fit_failed() -> Event {
    Event::Notice {
        message: apertrust_engine::jobs::Message::new(
            "tool-rotate_and_perspective-control-automatic_cropping-fallback",
        ),
    }
}

/// How many times the Viewer says the failed fit's notice, a status screen readers hear.
fn said(harness: &Harness<'_, Bench>) -> usize {
    harness
        .query_all_by_role_and_label(Role::Status, FAILED)
        .count()
}

/// A failed crop fit's notice is said over the photo once, for a status message's time;
/// once it is gone, the next change, which tells none, says nothing.
#[test]
fn a_failed_crop_fit_s_notice_is_said_over_the_photo_once() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state().open_photo();
    harness.run();
    assert_eq!(said(&harness), 0);
    harness.state().queue(fit_failed());
    harness.run();
    assert_eq!(said(&harness), 1);
    // Its time over.
    let now = harness.ctx.input(|i| i.time);
    harness.input_mut().time = Some(now + STATUS_FOR + 1.0);
    harness.run();
    harness.input_mut().time = None;
    assert_eq!(said(&harness), 0);
    // The next change, its values told with no notice.
    let through = harness.state_mut().change_edit();
    harness
        .state()
        .queue(Event::Values(photo_values(0.5, through)));
    harness.run();
    assert_eq!(said(&harness), 0);
}

/// The batch notice a style applied in Replace mode to 40 photos ends in, with `moved` of
/// them moved from AgX to the Default tone mapper's method, Sigmoid.
fn replace_ended(moved: usize) -> Event {
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched, MovedMethod};
    let photos: Vec<std::path::PathBuf> = (0..40)
        .map(|n| format!("/photos/IMG_{n:04}.ARW").into())
        .collect();
    Event::Batch(BatchEvent::Ended {
        command: 3,
        batch: BatchId(9),
        action: BatchAction::Applied,
        what: Batched::Style("Warm film".to_owned()),
        named: 40,
        changed: photos.clone(),
        skipped: Vec::new(),
        cancelled: false,
        moved: (photos.into_iter().take(moved))
            .map(|photo| MovedMethod {
                photo,
                from: "agx".to_owned(),
                to: "sigmoid".to_owned(),
            })
            .collect(),
    })
}

/// A style applied in Replace mode to several photos ends in a notice over the photo that
/// says how many moved to the Default tone mapper's method, only where some did, its Undo
/// the same (decision 142).
#[test]
fn a_replace_s_notice_over_the_photo_says_how_many_moved_to_the_default_tone_mapper() {
    let plain = "Warm film applied to 40 photos";
    let moved = format!("{plain}; 12 moved from AgX to Sigmoid, the default tone mapper");
    for (moves, said) in [(12, moved.as_str()), (0, plain)] {
        let mut harness = bench(OperatingSystem::Mac);
        harness.state().open_photo();
        harness.run();
        harness.state().queue(replace_ended(moves));
        harness.run();
        let notice = harness.get_by_role_and_label(Role::Status, said);
        assert_eq!(
            notice.accesskit_node().data().live(),
            Some(egui::accesskit::Live::Polite)
        );
        // The notice's Undo, beside the Toolbar's, which has nothing to undo.
        let undos = harness.query_all_by_role_and_label(Role::Button, "Undo");
        assert_eq!(
            undos
                .filter(|undo| !undo.accesskit_node().data().is_disabled())
                .count(),
            1
        );
    }
}
