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

//! What the trials of a photo's slow slider drags found (decision 132, A trial first;
//! `docs/engine.md`, The live frame in bounded submissions): [`DragMemory`], each tool's
//! lower choices tried and whether they paid, kept for its next drags while the edit's
//! operations and the viewport's bounds are those they were tried in. So a scale that did
//! not pay is not tried again, and one that paid needs no new trial, as the session and
//! `apertrust-cli preview --change` both take it.

use super::{Lowering, Plan, viewport_bounds};

/// What the trials of a photo's drags found: for each tool, the lower choices its drags
/// tried, lowered or frozen and lowered, and whether each paid; forgotten, every tool's,
/// once the edit's operations, the viewport's bounds or the stage fitted in them are not those they were tried in.
#[derive(Debug, Default)]
pub struct DragMemory {
    /// What the trials were made in.
    made_in: Option<MadeIn>,
    verdicts: Vec<Verdict>,
}

/// What a photo's drags' trials were made in: the operations of the fitted plan, in its
/// order, the bounds it fits the photo in, and the stage it fits there, which a crop or a
/// turn changes, and with it what a scale costs.
#[derive(Debug, PartialEq)]
struct MadeIn {
    operations: Vec<&'static str>,
    bounds: Option<(u32, u32)>,
    extent: [u32; 2],
}

/// One trial: the tool dragged, the lower choice it tried and whether it paid.
#[derive(Debug)]
struct Verdict {
    tool: String,
    choice: Lowering,
    paid: bool,
}

impl DragMemory {
    /// Forgets every trial unless `fitted`, the fitted plan of a render, has the operations
    /// and the bounds they were made in.
    pub fn within(&mut self, fitted: &Plan) {
        let made_in = MadeIn {
            operations: fitted.operations.iter().map(|op| op.id).collect(),
            bounds: viewport_bounds(fitted.pipe),
            extent: fitted.extent(),
        };
        if self.made_in.as_ref() == Some(&made_in) {
            return;
        }
        if !self.verdicts.is_empty() {
            tracing::debug!(target: "pipe", "drag: the trials forgotten, the operations, the bounds or the stage changed");
        }
        self.verdicts.clear();
        self.made_in = Some(made_in);
    }

    /// Whether `choice`, a lower one, paid where `tool`'s drags have tried it.
    pub fn recall(&self, tool: &str, choice: Lowering) -> Option<bool> {
        (self.verdicts.iter())
            .find(|verdict| verdict.tool == tool && verdict.choice == choice)
            .map(|verdict| verdict.paid)
    }

    /// The trials of `tool`'s drags, which a gesture of it recalls and adds to
    /// ([`Lowering::plan`]).
    pub fn of<'a>(&'a mut self, tool: &'a str) -> DragTrials<'a> {
        DragTrials { memory: self, tool }
    }
}

/// The trials of one tool's drags in a [`DragMemory`].
#[derive(Debug)]
pub struct DragTrials<'a> {
    memory: &'a mut DragMemory,
    tool: &'a str,
}

impl DragTrials<'_> {
    /// Whether `choice`, a lower one, paid where the tool's drags have tried it.
    pub fn recall(&self, choice: Lowering) -> Option<bool> {
        self.memory.recall(self.tool, choice)
    }

    /// That `choice`, a lower one, `paid` or not in the tool's drag.
    pub fn remember(&mut self, choice: Lowering, paid: bool) {
        let verdicts = &mut self.memory.verdicts;
        verdicts.retain(|verdict| !(verdict.tool == self.tool && verdict.choice == choice));
        verdicts.push(Verdict {
            tool: self.tool.to_owned(),
            choice,
            paid,
        });
    }
}
