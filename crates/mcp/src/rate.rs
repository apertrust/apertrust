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

//! The rate limit on every MCP tool call, reads and renders as well as edits, as MCP's
//! tools page asks of a server (decision 108, section 2): a bucket of [`BURST`] calls,
//! refilled at [`PER_SECOND`], and at most [`MAX_IN_FLIGHT`] calls handed on to the adapter
//! at once, the one it runs and those waiting for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The calls a second the bucket refills by.
pub const PER_SECOND: f64 = 10.0;

/// The most calls in a burst, the bucket full.
pub const BURST: f64 = 20.0;

/// The most calls handed on to the adapter at once, one running and the rest waiting.
pub const MAX_IN_FLIGHT: usize = 4;

/// The error result's words for a call over either limit.
pub fn too_many_calls() -> String {
    format!(
        "Too many calls: apertrust-mcp takes at most {PER_SECOND} a second, {BURST} in a burst, \
         and {MAX_IN_FLIGHT} at once. Slow down and try again in a moment."
    )
}

/// The bucket.
#[derive(Debug)]
pub struct Limit {
    tokens: f64,
    last: Instant,
}

impl Limit {
    /// A full bucket at `now`.
    pub fn new(now: Instant) -> Limit {
        Limit {
            tokens: BURST,
            last: now,
        }
    }

    /// Whether a call at `now` is within the limit, taking its place in the bucket.
    pub fn take(&mut self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.last).as_secs_f64();
        self.tokens = (self.tokens + elapsed * PER_SECOND).min(BURST);
        self.last = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// The calls in flight: [`MAX_IN_FLIGHT`] permits, taken without waiting.
#[derive(Debug, Default)]
pub struct InFlight(Arc<AtomicUsize>);

impl InFlight {
    /// A permit for one more call, or none where [`MAX_IN_FLIGHT`] are in flight.
    pub fn take(&self) -> Option<Permit> {
        self.0
            .try_update(Ordering::AcqRel, Ordering::Acquire, |held| {
                (held < MAX_IN_FLIGHT).then_some(held + 1)
            })
            .ok()
            .map(|_| Permit(Arc::clone(&self.0)))
    }
}

/// A call's place among those in flight, given back when it drops.
#[derive(Debug)]
pub struct Permit(Arc<AtomicUsize>);

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The burst passes, the call after it is refused, and a tenth of a second later one
    /// more passes.
    #[test]
    fn a_call_past_the_burst_is_refused_until_the_bucket_refills() {
        let start = Instant::now();
        let mut limit = Limit::new(start);
        for call in 0..BURST as usize {
            assert!(limit.take(start), "call {call}");
        }
        assert!(!limit.take(start));
        let later = start + Duration::from_secs_f64(1.0 / PER_SECOND);
        assert!(limit.take(later));
        assert!(!limit.take(later));
    }

    /// The permits run out at [`MAX_IN_FLIGHT`] and one given back is taken again.
    #[test]
    fn a_call_past_the_permits_gets_none_until_one_is_given_back() {
        let in_flight = InFlight::default();
        let mut held: Vec<_> = (0..MAX_IN_FLIGHT)
            .map(|call| in_flight.take().unwrap_or_else(|| panic!("call {call}")))
            .collect();
        assert!(in_flight.take().is_none());
        held.pop();
        assert!(in_flight.take().is_some());
    }
}
