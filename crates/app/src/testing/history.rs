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

//! A history and its steps as the session tells them.

use std::sync::Arc;

use apertrust_engine::history::{Clock, MachineId};
use apertrust_engine::session::{History, HistoryStep, Move, Note, StepId, StepSource, ToolChange};

/// A step of source You touching `tools`, one, or a reset's several, with `note`.
pub fn step(id: u64, tools: &[&'static str], note: Option<Note>) -> Arc<HistoryStep> {
    Arc::new(HistoryStep {
        id: StepId(id),
        clock: Clock::at(0, None, MachineId::UNKNOWN),
        source: StepSource::You,
        note,
        batch: None,
        changes: tools
            .iter()
            .map(|tool| ToolChange {
                tool: (*tool).into(),
                enabled: None,
                controls: Vec::new(),
            })
            .collect(),
    })
}

/// A history including `through` commands, its `steps` all applied, with `undo` and
/// `redo` as given.
pub fn history(
    through: u64,
    steps: Vec<Arc<HistoryStep>>,
    undo: Option<Move>,
    redo: Option<Move>,
) -> History {
    History {
        through,
        end: steps.len(),
        steps,
        undo,
        redo,
        held: Vec::new(),
    }
}
