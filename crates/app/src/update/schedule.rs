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

//! When the automatic check is due (decision 149, "Decision 0129's rule"): only while
//! `updates.check` is on, once at each start and then no more than once a day while the app
//! runs. The app asks each frame ([`Schedule::due`]) with the time it is; the part knows no
//! clock of its own, so a test gives it instants.

use std::time::{Duration, Instant};

/// How long after one automatic check the next may be made: a day.
pub const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// When the next automatic check is due.
#[derive(Debug, Default)]
pub struct Schedule {
    /// The earliest instant the next check may start; none until the first has.
    next: Option<Instant>,
}

impl Schedule {
    /// Whether a check should start at `now`, `on` saying whether the setting is on and
    /// the install offers the check. True at the first ask with it on, then no more until a
    /// day after; the answer once true is the check's start, so the next ask waits for the
    /// day. With it off nothing is due and nothing is counted, so switching it on later
    /// checks at once if no check was made since the start.
    pub fn due(&mut self, now: Instant, on: bool) -> bool {
        if !on || self.next.is_some_and(|next| now < next) {
            return false;
        }
        self.next = Some(now + EVERY);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_due_at_the_start() {
        let start = Instant::now();
        assert!(Schedule::default().due(start, true));
    }

    #[test]
    fn none_is_due_with_the_setting_off() {
        let start = Instant::now();
        let mut schedule = Schedule::default();
        assert!(!schedule.due(start, false));
        assert!(!schedule.due(start + 3 * EVERY, false));
    }

    #[test]
    fn the_next_waits_for_a_day() {
        let start = Instant::now();
        let mut schedule = Schedule::default();
        assert!(schedule.due(start, true));
        assert!(!schedule.due(start, true), "asked again at once");
        assert!(!schedule.due(start + EVERY - Duration::from_secs(1), true));
        assert!(schedule.due(start + EVERY, true), "a day after");
        assert!(
            !schedule.due(start + EVERY + Duration::from_secs(60), true),
            "the day counts from the last"
        );
    }

    #[test]
    fn turning_it_on_later_checks_once_then_waits_a_day() {
        let start = Instant::now();
        let mut schedule = Schedule::default();
        assert!(!schedule.due(start, false));
        let later = start + Duration::from_secs(3600);
        assert!(schedule.due(later, true));
        assert!(!schedule.due(later + Duration::from_secs(60), true));
    }

    #[test]
    fn switching_it_off_and_on_again_within_the_day_checks_no_sooner() {
        let start = Instant::now();
        let mut schedule = Schedule::default();
        assert!(schedule.due(start, true));
        assert!(!schedule.due(start + Duration::from_secs(60), false));
        assert!(!schedule.due(start + Duration::from_secs(120), true));
    }
}
