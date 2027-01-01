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

//! Setup work a live plan left out, run as a job (decision 179): the frame rendered without
//! it goes out pending, and the exact frame follows the job's end with no command; a job
//! equal to one under way is left to that one.

use super::*;
use crate::session::testing::{Deferring, Holding};

/// A session whose every edit runs `deferring`, its setup held, with the synthetic photo
/// `name` open: the events of the open, and the hold, last, so it drops first.
fn opened_with(
    deferring: &'static Deferring,
    name: &str,
) -> (Driven, PathBuf, Vec<Event>, Holding) {
    let holding = deferring.hold();
    let operations = deferring.among(OPERATIONS);
    let mut driven = Driven::among(gpu(), operations, &[&Sample], ViewOptions::default());
    let path = scratch(name);
    let events = driven.open(&path);
    (driven, path, events, holding)
}

/// Whether `event` is a frame not pending.
fn exact(event: &Event) -> bool {
    matches!(event, Event::Frame(frame) if !frame.setup_pending)
}

/// The photo's first frame goes out pending while its setup job is held, nothing follows it
/// while it is, and once the job ends the exact frame comes, with no command, of the same
/// commands.
#[test]
fn a_pending_frame_is_followed_by_the_exact_one_with_no_command() {
    let deferring = Deferring::new();
    let (mut driven, path, events, holding) = opened_with(deferring, "setup-pending");
    assert!(failures(&events).is_empty(), "{events:?}");
    let pending = last_frame(&events).clone();
    assert!(pending.setup_pending);
    assert!(deferring.deferred() > 0);
    assert_eq!(deferring.runs(), 0);
    // Held: no frame follows.
    let meanwhile = driven.pump_for(Duration::from_millis(200));
    assert!(!meanwhile.iter().any(|e| matches!(e, Event::Frame(_))));
    holding.release();
    let events = driven.pump(|_, events| events.iter().any(exact));
    assert_eq!(deferring.runs(), 1);
    let frame = last_frame(&events);
    assert!(!frame.setup_pending);
    assert_eq!(frame.through, pending.through);
    // Planned again at another size, the work kept: exact at once.
    let events = driven.run([Command::Resize {
        width: 50,
        height: 40,
    }]);
    assert!(!last_frame(&events).setup_pending);
    drop(driven);
    remove(&path);
}

/// Two plans that leave out the same work while its job runs add one job: after a resize
/// plans it again, the work runs once.
#[test]
fn a_job_equal_to_one_under_way_is_left_to_it() {
    let deferring = Deferring::new();
    let (mut driven, path, events, holding) = opened_with(deferring, "setup-once");
    assert!(last_frame(&events).setup_pending);
    let deferred = deferring.deferred();
    let events = driven.run([Command::Resize {
        width: 50,
        height: 40,
    }]);
    assert!(last_frame(&events).setup_pending);
    assert!(deferring.deferred() > deferred, "planned again");
    holding.release();
    driven.pump(|_, events| events.iter().any(exact));
    // A second job, had it been added, would have run by now.
    driven.pump_for(Duration::from_millis(300));
    assert!(driven.engine.jobs.control.pending() == 0);
    assert_eq!(deferring.runs(), 1);
    drop(driven);
    remove(&path);
}
