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

//! A tool's `Compute` end item run by the session (decision 107): what the tool's pure
//! `ProcessingTool::apply` works out from the current reading of each of its readouts
//! (decision 19), applied as one `SetControls`, so it is one change and one step of the
//! tool, as a client's own writes are.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_plugin::ReadoutValue;
use apertrust_tools::{ControlValue, ProcessingTool};

use super::{Command, Engine, SessionError, values};
use crate::edit;

impl Engine {
    /// `command` as the session applies it: a `Compute` becomes the `SetControls` of what
    /// it works out, any other stays as it is. A compute is refused for a tool the session
    /// lacks, one its tool does not declare (`UnknownCompute`), and where no reading is
    /// current, as after a command on the edit earlier in its batch, `edited`, which the
    /// render at the batch's end has yet to count, or the tool works out nothing from it
    /// (`NotComputed`).
    pub(super) fn computed(&self, command: Command, edited: bool) -> Result<Command, SessionError> {
        let Command::Compute { tool, compute } = command else {
            return Ok(command);
        };
        let processing = edit::tool(&self.tools, &tool)?;
        let definition = processing.definition();
        if !definition.computes().any(|id| id == compute) {
            return Err(SessionError::UnknownCompute { tool, compute });
        }
        let not_computed = || SessionError::NotComputed {
            tool: tool.clone(),
            compute: compute.clone(),
        };
        // Each batch's render plans the values it leaves, so with none changed since, a
        // reading at the plan's key is of the values the compute starts from.
        let open = self
            .open
            .as_ref()
            .filter(|_| !edited)
            .ok_or_else(not_computed)?;
        let pipeline = open.viewport.pipeline.as_ref().ok_or_else(not_computed)?;
        let readings: Vec<(&str, &ReadoutValue)> = (definition.readouts.iter())
            .map(|readout| {
                let value = self.readouts.current(&tool, readout, pipeline)?;
                Some((readout.id, value))
            })
            .collect::<Option<_>>()
            .ok_or_else(not_computed)?;
        let values = self
            .apply_compute(processing, &compute, &readings)
            .ok_or_else(not_computed)?;
        Ok(Command::SetControls { tool, values })
    }

    /// What `processing`'s `compute` writes from `readings` over the open photo's edit, on
    /// the photo's context as the tool's pure functions take it, as the controls to set:
    /// none where the tool works out nothing, or its code panics.
    pub(super) fn apply_compute(
        &self,
        processing: &dyn ProcessingTool,
        compute: &str,
        readings: &[(&str, &ReadoutValue)],
    ) -> Option<Vec<(String, ControlValue)>> {
        let open = self.open.as_ref()?;
        let values = open.edit.every(processing, &open.image);
        let applied = catch_unwind(AssertUnwindSafe(|| {
            let image = values::for_tool(
                processing,
                &open.edit,
                &self.tools,
                self.operations,
                &open.image,
            );
            processing.apply(compute, readings, &values, &image)
        }));
        let writes = applied
            .inspect_err(|_| {
                let tool = processing.definition().tool.id;
                tracing::error!(target: "control", "{tool}'s {compute} panicked");
            })
            .ok()
            .flatten()?;
        Some(
            (writes.iter())
                .map(|(control, value)| (control.to_owned(), value.clone()))
                .collect(),
        )
    }
}
