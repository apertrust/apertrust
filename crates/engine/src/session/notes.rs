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

//! The open photo's notes (decision 171): what the operations of the instances that render
//! tell of their render, reported with each tool's values ([`ToolState::notes`]). While an
//! instance renders whose operation can give a note with its parameters
//! (`Operation::can_note`), the values report plans the edit up to the last such
//! operation, as for a computed value and sharing its plan ([`UpTo`]), and takes the
//! plan's notes. Each goes to the tool that owns its instance's
//! parameters ([`tool_notes`], which an export's results and the CLI name them by too),
//! turns on that tool's warning of its id, and is warned of in the log once for the photo.

use std::collections::BTreeSet;

use apertrust_plugin::{ImageContext, Note};
use apertrust_tools::ProcessingTool;

use super::values::{self, UpTo};
use super::{ToolNote, ToolState};
use crate::pipeline;

/// The notes the log has warned of for the open photo, each by its tool, its id and its
/// text, so a values report warns only of one it has not.
#[derive(Default)]
pub(super) struct Logged(BTreeSet<(&'static str, &'static str, String)>);

/// Each note of `plans`' instances, with the tool among `tools` that owns its instance's
/// parameters, in pipeline order, from the plan up to the last of them that can give one
/// ([`noting`]). None where no instance can, as for most edits, which then plan nothing
/// for them; none where the plan fails, which the render reports.
pub(super) fn noted(plans: &mut UpTo, tools: &[&dyn ProcessingTool]) -> Vec<ToolNote> {
    let Some(last) = noting(plans.instances, plans.image) else {
        return Vec::new();
    };
    let Some(plan) = plans.plan(last.operation.manifest().id) else {
        return Vec::new();
    };
    tool_notes(tools, plan.notes())
}

/// The last of `instances` whose operation can give a note with its parameters over its
/// defaults on `image` (`Operation::can_note`), which the values report plans up to for
/// the notes; none where no instance can. An operation whose manifest lists no note is
/// not asked, so its parameters are not resolved.
pub(super) fn noting<'a, 'o>(
    instances: &'a [pipeline::Instance<'o>],
    image: &ImageContext,
) -> Option<&'a pipeline::Instance<'o>> {
    instances.iter().rev().find(|instance| {
        let operation = instance.operation;
        !operation.manifest().notes.is_empty()
            && values::resolved(instance, image).is_some_and(|params| operation.can_note(&params))
    })
}

/// Each of `notes`, a plan's ([`Plan::notes`]) with its operation and its instance's
/// number, named by the tool among `tools` that owns a parameter of that instance
/// (decision 29), the first one listed, in their order; one no tool among them owns is
/// left out, as no client can say whose it is.
///
/// [`Plan::notes`]: crate::pipeline::Plan::notes
pub fn tool_notes<'n>(
    tools: &[&dyn ProcessingTool],
    notes: impl IntoIterator<Item = (&'n str, u32, &'n Note)>,
) -> Vec<ToolNote> {
    (notes.into_iter())
        .filter_map(|(operation, instance, note)| {
            let tool = owner(tools, operation, instance)?;
            let note = note.clone();
            Some(ToolNote { tool, note })
        })
        .collect()
}

/// The tool among `tools` that owns a parameter of `operation`'s instance `instance`
/// (decision 29), the first one listed.
fn owner(tools: &[&dyn ProcessingTool], operation: &str, instance: u32) -> Option<&'static str> {
    let owns = |tool: &&&dyn ProcessingTool| {
        (tool.owns().iter()).any(|owned| owned.operation == operation && owned.instance == instance)
    };
    tools
        .iter()
        .find(owns)
        .map(|tool| tool.definition().tool.id)
}

/// Puts each of `noted` in its tool's state among `states`, turning on the tool's warning
/// of the note's id, and warns of it under `pipe` the first time for the photo. A tool off
/// or hidden reports none: its instances do not render (decision 32).
pub(super) fn report(states: &mut [ToolState], noted: Vec<ToolNote>, logged: &mut Logged) {
    for ToolNote { tool, note } in noted {
        let Some(state) = (states.iter_mut()).find(|state| state.tool == tool) else {
            continue;
        };
        if !state.enabled || state.hidden {
            continue;
        }
        let warnings = state.warnings.iter_mut();
        for warning in warnings.filter(|warning| warning.id == note.id) {
            warning.on = true;
        }
        if logged.0.insert((tool, note.id, note.text.clone())) {
            tracing::warn!(target: "pipe", "tool {tool}: {}", note.text);
        }
        state.notes.push(note);
    }
}
