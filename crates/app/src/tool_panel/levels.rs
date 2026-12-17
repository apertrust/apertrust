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

//! Levels' graph (`Widget::Levels`, decision 150): a tab's black, grey and white from the
//! values shown, a change pending included, as darktable's graph with a handle for each;
//! a handle moved sets the levels the tool's rule gives
//! ([`apertrust_tools::processing::levels::moved`]), black or white taking grey with them;
//! a drag is `SetControl` gestures whose release is one history step, and so is a key
//! press; a double-click puts the three levels back, one history step too.

use apertrust_engine::session::ControlValue;
use apertrust_tools::processing::levels;
use apertrust_tools::{ControlKind, messages};
use apertrust_ui::components::{LevelsAction, LevelsGraph};
use apertrust_ui::i18n::Args;
use eframe::egui;

use crate::mirror::pending::control;

use super::Change;
use super::curves::one_step;
use super::processing::Page;

/// The graph over `controls`, a tab's black, grey and white.
pub(super) fn row(
    ui: &mut egui::Ui,
    page: &Page<'_>,
    controls: &'static [&'static str],
    changes: &mut Vec<Change>,
) {
    let (words, tool, state) = (page.words, page.tool, page.state);
    let definition = tool.definition();
    let id = definition.tool.id;
    let &[black, grey, white] = controls else {
        return;
    };
    let controls = [black, grey, white];
    let shown = controls.map(|control_id| control(state, control_id));
    let value = |at: usize| match shown[at]?.value {
        ControlValue::Number(value) => Some(value),
        _ => None,
    };
    let (Some(black_at), Some(grey_at), Some(white_at)) = (value(0), value(1), value(2)) else {
        return;
    };
    let before = [black_at, grey_at, white_at];
    let labels = controls.map(|control_id| words.text(&messages::label(id, control_id)));
    let names = controls.map(|control_id| words.text(&messages::full(id, control_id)));
    let mut args = Args::new();
    args.set("tool", words.text(&messages::title(id)));
    args.set(
        "tab",
        words.text(&messages::tab(id, page.tab.unwrap_or_default())),
    );
    let name = words.text_with("levels-graph-name", Some(&args));
    let step = match definition.control(black).map(|control| control.kind) {
        Some(ControlKind::Number { step, .. }) => step,
        _ => 0.02,
    };
    let graph = LevelsGraph::new(
        &name,
        before,
        [&labels[0], &labels[1], &labels[2]],
        [&names[0], &names[1], &names[2]],
    )
    .step(step)
    .enabled(
        shown
            .iter()
            .all(|shown| shown.is_some_and(|shown| shown.available)),
    );
    let set = |control: &'static str, value: f32, done: bool| Change::Set {
        tool: id,
        control,
        value: ControlValue::Number(value),
        done,
    };
    match graph.show(ui) {
        Some(LevelsAction::Move {
            handle,
            to,
            share,
            done,
        }) => {
            let after = levels::moved(before, handle, to, share);
            // Grey goes with black or white, set after it: the tool holds a level written
            // within the others as they stand, so black or white first and grey to where
            // the drag keeps it. A gesture's release or a key sets what it moved whether or
            // not this step changed it, as one history step.
            let order: &[usize] = if handle == 1 { &[1] } else { &[handle, 1] };
            let moved: Vec<Change> = order
                .iter()
                .filter(|&&at| done || after[at] != before[at])
                .map(|&at| set(controls[at], after[at], done))
                .collect();
            if done {
                changes.extend(one_step(moved));
            } else {
                changes.extend(moved);
            }
        }
        Some(LevelsAction::Reset) => {
            let resets = controls
                .iter()
                .map(|&control| Change::Reset { tool: id, control });
            changes.extend(one_step(resets.collect()));
        }
        None => {}
    }
}

#[cfg(test)]
mod tests;
