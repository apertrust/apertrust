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

//! The session as the app's frame reaches it (decision 120; `docs/session-protocol.md`):
//! [`SessionLink`], the four calls the frame makes, implemented for the engine's
//! [`Session`] and, in the tests, by a recorded session
//! (`testing::session::Recorded`). The engine knows nothing of it; a new call of the
//! frame on the session joins the trait.

use apertrust_engine::session::{Command, Event, Session};

use crate::task;

/// What the app's frame asks of its session.
pub(crate) trait SessionLink {
    /// Sends `command` and returns its number.
    fn send(&self, command: Command) -> u64;

    /// A sender numbering on the same counter, for a client that sends from where the
    /// frame cannot reach, a task's window (decision 113).
    fn sender(&self) -> task::Sender;

    /// The number of the last command sent, by any sender, that the session reports
    /// `Event::Values` after.
    fn values_due(&self) -> u64;

    /// The events that have arrived, oldest first; never waits.
    fn events(&self) -> Vec<Event>;
}

impl SessionLink for Session {
    fn send(&self, command: Command) -> u64 {
        Session::send(self, command)
    }

    fn sender(&self) -> task::Sender {
        let sender = Session::sender(self);
        Box::new(move |command| sender.send(command))
    }

    fn values_due(&self) -> u64 {
        Session::values_due(self)
    }

    fn events(&self) -> Vec<Event> {
        Session::events(self)
    }
}
