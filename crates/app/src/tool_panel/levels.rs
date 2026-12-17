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
//! press; a double-click puts the three levels back, one history step too. Behind it, the
//! tab's channel of the tool's one reading at its input, as the session last measured it,
//! on the Scopes' histogram's scale and peak ([`histogram`]).

use apertrust_engine::session::ControlValue;
use apertrust_tools::processing::levels;
use apertrust_tools::{ControlKind, Controls, ProcessingTool, messages};
use apertrust_ui::components::{HistogramInk, LevelsAction, LevelsGraph, peak};
use apertrust_ui::i18n::Args;
use eframe::egui;

use crate::mirror::pending::{self, control};
use crate::readouts::{self, Readouts};

use super::Change;
use super::curves::{INKS, one_step};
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
    let mut graph = LevelsGraph::new(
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
    let values = pending::values(state);
    let drawn = histogram(tool, &values, page.tab, page.readouts);
    if let Some((bins, ink, top)) = &drawn {
        graph = graph.histogram(bins, *ink, page.scale, *top);
    }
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

/// The histogram behind the graph of the tab `tab`, with its colour and the count that
/// reaches the plot's top: of the readout `tool` draws for `values`, as `readouts` last
/// measured it, the channel the tab's levels act on (`levels::histogram`), luminance in
/// grey on Luma, red, green or blue in its colour on its own. The peak is the Scopes'
/// (`peak`), the tallest of the four channels, so a channel keeps its height on every tab.
/// None until a reading has come, or for a tool that draws no readout.
fn histogram(
    tool: &dyn ProcessingTool,
    values: &Controls,
    tab: Option<&str>,
    readouts: &Readouts,
) -> Option<(Vec<f32>, HistogramInk, f32)> {
    let readout = tool.drawn_readout(values)?;
    let id = tool.definition().tool.id;
    let histogram = readouts.histogram(id, readout.id)?;
    let top = (histogram.channels.iter())
        .map(|channel| peak(&readouts::bins(channel)))
        .fold(0.0, f32::max);
    let channel = levels::histogram(tab?);
    let drawn = readouts::bins(histogram.channels.get(channel)?);
    Some((drawn, *INKS.get(channel)?, top))
}

#[cfg(test)]
mod tests;
