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
//! instance renders whose operation's manifest lists notes, the values report plans the
//! edit up to the last such operation, as for a computed value and sharing its plan
//! ([`UpTo`]), and takes the plan's notes. Each goes to the tool that owns its instance's
//! parameters, turns on that tool's warning of its id, and is warned of in the log once
//! for the photo.

use std::collections::BTreeSet;

use apertrust_plugin::Note;
use apertrust_tools::ProcessingTool;

use super::ToolState;
use super::values::UpTo;

/// The notes the log has warned of for the open photo, each by its tool, its id and its
/// text, so a values report warns only of one it has not.
#[derive(Default)]
pub(super) struct Logged(BTreeSet<(&'static str, &'static str, String)>);

/// Each note of `plans`' instances, with the tool among `tools` that owns its instance's
/// parameters, in pipeline order, from the plan up to the last of them whose operation's
/// manifest lists notes. None where no instance's does, as for most edits, which then plan
/// nothing for them; none where the plan fails, which the render reports.
pub(super) fn noted(plans: &mut UpTo, tools: &[&dyn ProcessingTool]) -> Vec<(&'static str, Note)> {
    let last = (plans.instances.iter())
        .rev()
        .find(|instance| !instance.operation.manifest().notes.is_empty());
    let Some(last) = last else {
        return Vec::new();
    };
    let Some(plan) = plans.plan(last.operation.manifest().id) else {
        return Vec::new();
    };
    (plan.notes().into_iter())
        .filter_map(|(operation, instance, note)| {
            Some((owner(tools, operation, instance)?, note.clone()))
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
pub(super) fn report(
    states: &mut [ToolState],
    noted: Vec<(&'static str, Note)>,
    logged: &mut Logged,
) {
    for (tool, note) in noted {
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
