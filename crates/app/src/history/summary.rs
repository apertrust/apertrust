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

//! A tool's own summary of a step in the History tab (`ProcessingTool::summary`): the
//! tool's values after the step, worked from the steps around it and the values now, on
//! the photo's context with the tool's stage.

use std::sync::Arc;

use apertrust_engine::session::{ControlChange, HistoryStep, ToolState};
use apertrust_plugin::ImageContext;
use apertrust_tools::{Controls, ProcessingTool};
use apertrust_ui::Translator;
use apertrust_ui::i18n::Args;

/// What the History tab's lines read beyond the steps for a tool's own summary of one
/// ([`ProcessingTool::summary`]): the tools' states as the mirror has them now, each
/// control's value and the tool's stage, and the photo's context.
pub struct Now<'a> {
    pub tools: &'a [ToolState],
    pub image: ImageContext,
}

impl Now<'_> {
    /// What tells one `Now` from another for the lines kept ([`kept`](super::kept)): the
    /// photo's size and each tool's stage. A tool's values change only by a step, which the
    /// history's own key tells.
    pub(super) fn key(&self) -> (u32, u32, Vec<Option<[u32; 2]>>) {
        let stages = self.tools.iter().map(|state| state.stage).collect();
        (self.image.width, self.image.height, stages)
    }
}

/// Each step's values after it of the tool its first change names, worked from the steps
/// and the values `now` in one pass over the steps for each tool, rather than one for each
/// step; none for a step that changes no control, or of a tool the mirror has no state
/// for. A control's value after a step is its after in the last step up to it that changed
/// it, else its before in the first step after it that did, else its value `now`.
pub(super) struct Afters<'n, 'a> {
    now: &'n Now<'a>,
    by_step: Vec<Option<Controls>>,
}

impl<'n, 'a> Afters<'n, 'a> {
    pub(super) fn of(steps: &[Arc<HistoryStep>], now: &'n Now<'a>) -> Self {
        let mut by_step = vec![None; steps.len()];
        let mut tools: Vec<&str> = (steps.iter())
            .filter_map(|step| step.changes.first())
            .filter(|change| !change.controls.is_empty())
            .map(|change| &*change.tool)
            .collect();
        tools.sort_unstable();
        tools.dedup();
        for tool in tools {
            let Some(state) = now.tools.iter().find(|state| state.tool == tool) else {
                continue;
            };
            // Before the first step: each control's before in the first step that changed
            // it, else its value now.
            let mut values = crate::mirror::pending::values(state);
            for control in changes_of(steps, tool).rev() {
                values.set(control.control, control.before.clone());
            }
            for (step, after) in steps.iter().zip(&mut by_step) {
                for control in changes_of(std::slice::from_ref(step), tool) {
                    values.set(control.control, control.after.clone());
                }
                if step
                    .changes
                    .first()
                    .is_some_and(|change| change.tool == tool)
                {
                    *after = Some(values.clone());
                }
            }
        }
        Afters { now, by_step }
    }
}

/// The summary `tool` gives of the step at `index` in `tr`'s words, worked from its values
/// after it ([`Afters`]) on the photo's context with its stage; none where it gives none,
/// or the mirror has no state for it.
pub(super) fn own_summary(
    afters: &Afters<'_, '_>,
    index: usize,
    tool: &str,
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
) -> Option<String> {
    let code = tools
        .iter()
        .find(|code| code.definition().tool.id == tool)?;
    let state = afters.now.tools.iter().find(|state| state.tool == tool)?;
    let image = afters.now.image.with_stage(state.stage);
    let after = afters.by_step.get(index)?.as_ref()?;
    let (id, numbers) = code.summary(after, &image)?;
    let mut args = Args::new();
    for (name, value) in numbers {
        args.set(name, f64::from(value));
    }
    Some(tr.text_with(id, Some(&args)))
}

/// Each change of `tool`'s controls in `steps`, in their order.
fn changes_of<'s>(
    steps: &'s [Arc<HistoryStep>],
    tool: &'s str,
) -> impl DoubleEndedIterator<Item = &'s ControlChange> {
    (steps.iter())
        .flat_map(|step| step.changes.iter())
        .filter(move |change| change.tool == tool)
        .flat_map(|change| change.controls.iter())
}
