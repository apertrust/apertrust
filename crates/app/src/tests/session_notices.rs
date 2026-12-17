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
