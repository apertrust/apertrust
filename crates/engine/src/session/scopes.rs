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

//! The scopes in the session (decision 19): what a client asks them to count of each frame,
//! the count on the GPU and its readback, and their failure, which turns them off for the
//! session, never the frame.

use super::{Event, SessionError};
use crate::scopes::{Graphs, Meter};

/// The scopes (decision 19): what they count of each frame, their count and readback, and
/// whether they failed, which turns them off for the session.
#[derive(Default)]
pub(super) struct Scopes {
    /// What the scopes count of each frame: nothing, or the totals and these graphs.
    pub(super) graphs: Option<Graphs>,
    /// The scopes' count and readback, made with the first frame counted.
    pub(super) meter: Option<Meter>,
    /// Whether the scopes failed, which turns them off for the session.
    pub(super) failed: bool,
}

impl Scopes {
    /// Whether a scopes reading is on its way, so the thread looks at the GPU between
    /// commands.
    pub(super) fn reading(&self) -> bool {
        self.meter.as_ref().is_some_and(Meter::pending)
    }

    /// Turns the scopes off for the rest of the session, reporting why once: the frames go
    /// on without them.
    pub(super) fn fail(&mut self, error: String, events: &mut Vec<Event>) {
        tracing::error!(target: "pipe", "scopes off: {error}");
        self.meter = None;
        self.failed = true;
        events.push(Event::Failed(SessionError::Scopes(error)));
    }
}
