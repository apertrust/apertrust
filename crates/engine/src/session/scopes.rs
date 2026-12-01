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

use super::{Engine, Event, SessionError};
use crate::compute::ComputeError;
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

impl Engine {
    /// The scopes' readings that have arrived, never waiting.
    pub(super) fn scopes(&mut self) -> Vec<Event> {
        if !self.scopes.reading() {
            return Vec::new();
        }
        let mut readings = Vec::new();
        let (polled, error) = self.caught(|engine| match &mut engine.scopes.meter {
            Some(meter) => meter.poll(&engine.gpu, &mut readings),
            None => Ok(()),
        });
        let mut events: Vec<Event> = readings.into_iter().map(Event::Scopes).collect();
        if let Some(error) = polled.err().map(|e| e.to_string()).or(error) {
            self.scopes.fail(error, &mut events);
        }
        events
    }

    /// Counts the frame in `buffer`, of `size` pixels, for the scopes, if a client asks
    /// for them, in a submission of its own after the frame's copy. A meter that cannot be
    /// made, or a count the GPU refuses, turns the scopes off, never the frame.
    pub(super) fn count(
        &mut self,
        buffer: &wgpu::Buffer,
        size: [u32; 2],
        through: u64,
        events: &mut Vec<Event>,
    ) {
        let (Some(graphs), false) = (self.scopes.graphs, self.scopes.failed) else {
            return;
        };
        let (counted, error) = self.caught(|engine| -> Result<(), ComputeError> {
            if engine.scopes.meter.is_none() {
                engine.scopes.meter = Some(pollster::block_on(Meter::new(&engine.gpu))?);
            }
            if let Some(meter) = &mut engine.scopes.meter {
                meter.measure_buffer(&engine.gpu, buffer, size, graphs, through);
            }
            Ok(())
        });
        if let Some(error) = counted.err().map(|e| e.to_string()).or(error) {
            self.scopes.fail(error, events);
        }
    }
}
