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

//! The band graph: what the tone equalizer's graph and the colour equalizer's share.

use egui::accesskit::{Action, ActionData};
use egui::{Id, Ui};

/// A screen reader's step of node `id`, moved as `nudge` moves a key's, or the value it
/// typed.
pub(super) fn asked(
    ui: &Ui,
    id: Id,
    value: f32,
    step: f32,
    nudge: impl Fn(f32) -> f32,
) -> Option<f32> {
    let (more, less, typed) = ui.input(|i| {
        (
            i.num_accesskit_action_requests(id, Action::Increment),
            i.num_accesskit_action_requests(id, Action::Decrement),
            i.accesskit_action_requests(id, Action::SetValue)
                .filter_map(|request| match request.data {
                    Some(ActionData::NumericValue(v)) => Some(v),
                    _ => None,
                })
                .last(),
        )
    });
    if let Some(typed) = typed {
        Some(typed as f32)
    } else if more != less {
        Some(value + nudge((more as f32 - less as f32) * step))
    } else {
        None
    }
}

pub(super) fn node_id(graph: Id, index: usize) -> Id {
    graph.with(("node", index))
}
