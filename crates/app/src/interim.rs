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

//! The Viewer's wait for the exact frame an interim stands in for (decisions 99 and 179;
//! `docs/gui.md`, While the view renders).
//!
//! Zoomed past Fit, an edit upstream of a whole-image round first brings an interim frame:
//! the sharp view, pending, with its overview (`Frame::detail_pending` and
//! `Frame::overview`; a drag's pending frame has none). The Viewer draws it as any zoomed
//! frame, and the exact frame replaces it in one cut. Only if that has not come about a
//! second after the edit does the viewer bar say Rendering…, as for a zoom. A frame
//! rendered while an operation's setup work runs as a job (`Frame::setup_pending`) stands
//! in the same way, at Fit too, until the exact frame the job's end brings.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use apertrust_engine::session::Frame;

use crate::mirror::RENDERING_AFTER;

/// The edits sent that no frame has included yet, and when the edit a frame standing in
/// answers was sent.
#[derive(Debug, Default)]
pub struct Wait {
    /// Each edit's number and when it was sent, oldest first.
    sent: VecDeque<(u64, Instant)>,
    /// While a frame standing in shows, when the latest edit it includes was sent, or
    /// where it includes none of those recorded, when it was first seen.
    since: Option<Instant>,
}

impl Wait {
    /// The edit numbered `number` was sent at `now`.
    pub fn sent(&mut self, number: u64, now: Instant) {
        self.sent.push_back((number, now));
    }

    /// Follows `frame`, the frame shown, at `now`: whether Rendering… shows for an interim
    /// or a setup-pending frame still standing in, and how long until it does.
    pub fn rendering(&mut self, frame: Option<&Frame>, now: Instant) -> (bool, Option<Duration>) {
        let Some(frame) = frame else {
            self.since = None;
            return (false, None);
        };
        let mut latest = None;
        while let Some(&(number, at)) = self.sent.front()
            && number <= frame.through
        {
            latest = Some(at);
            self.sent.pop_front();
        }
        self.since = standing_in(frame).then(|| latest.or(self.since).unwrap_or(now));
        let Some(since) = self.since else {
            return (false, None);
        };
        let due = since + RENDERING_AFTER;
        (now >= due, (now < due).then(|| due - now))
    }
}

/// Whether `frame` is an interim: the detail, pending, with its overview.
pub fn interim(frame: &Frame) -> bool {
    frame.detail_pending && frame.overview.is_some()
}

/// Whether `frame` stands in for an exact frame to come with no command: an interim, or
/// a frame rendered while an operation's setup work runs.
fn standing_in(frame: &Frame) -> bool {
    interim(frame) || frame.setup_pending
}

#[cfg(test)]
mod tests;
