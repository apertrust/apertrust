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

//! A slow slider drag at Fit through the session (decision 132; `docs/engine.md`, The live
//! frame in bounded submissions): its steps render at the lower scale
//! [`Lowering`](crate::pipeline::Lowering) chose for the gesture, while its trial lasts and
//! where it paid, held until a batch that is not its step renders the fitted frame
//! ([`Engine::holds`]); a tool's picker measures nothing meanwhile.

use apertrust_tools::ProcessingTool;

use super::Engine;
use crate::pipeline::Plan;

impl Engine {
    /// [`Command::LowerSlowDrags`]: whether the next slow drag may be lowered. A drag
    /// already lowered keeps its scale until its release; nothing renders.
    ///
    /// [`Command::LowerSlowDrags`]: super::Command::LowerSlowDrags
    pub(super) fn set_lower_slow_drags(&mut self, on: bool) {
        self.lower_slow_drags = on;
        tracing::debug!(target: "settings", "engine.lower_slow_drags: {on}, from the client");
    }

    /// Whether the open photo's slider drag renders approximately, at a lower scale
    /// (decision 132) or frozen (decision 176): a tool's picker and the readouts then
    /// measure nothing, in a render or alone.
    pub(super) fn approximate(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| open.viewport.lowering.approximate())
    }
}

/// The first of `plan`'s operations `tool`, the drag's, binds, from which its step reruns
/// ([`Pipeline::drag_cost`](crate::pipeline::Pipeline::drag_cost)); `None` where it binds
/// none of them yet.
pub(super) fn from(plan: &Plan, tool: &dyn ProcessingTool) -> Option<usize> {
    let owned = tool.owns();
    (plan.operations.iter()).position(|op| owned.iter().any(|owned| owned.operation == op.id))
}
