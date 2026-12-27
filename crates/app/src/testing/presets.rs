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

//! A preset dialog drawn, and a tool's state, for the presets' and styles' tests.

use apertrust_engine::session::{ControlState, ToolState};
use apertrust_tools::ProcessingTool;
use egui_kittest::Harness;

use crate::dialog_host::{Dialog, Output};

/// `dialog` drawn as the dialog host draws it each frame, in the harness `builder` sizes
/// and sets up, what it asked kept beside it; run once.
pub(crate) fn drawn<D: Dialog + 'static>(
    builder: egui_kittest::HarnessBuilder<(D, Vec<Output>)>,
    dialog: D,
) -> Harness<'static, (D, Vec<Output>)> {
    let mut harness = builder.build_ui_state(
        |ui, (dialog, outputs): &mut (D, Vec<Output>)| {
            outputs.extend(crate::dialog_host::draw(ui, dialog).outputs);
        },
        (dialog, Vec::new()),
    );
    harness.run();
    harness
}

/// `tool` at its defaults, every control available, off where it is switched.
pub(crate) fn state_of(tool: &dyn ProcessingTool) -> ToolState {
    let definition = tool.definition();
    ToolState {
        tool: definition.tool.id,
        always_on: definition.always_on,
        off: definition.switched,
        enabled: !definition.switched,
        edited: false,
        hidden: false,
        view: None,
        controls: (definition.controls.iter())
            .map(|control| ControlState {
                control: control.id,
                value: control.default(),
                default: control.default(),
                mark: None,
                available: true,
                options: Vec::new(),
                range: None,
                visible: true,
                label_value: None,
            })
            .collect(),
        presets: Vec::new(),
        views: Vec::new(),
        computed: Vec::new(),
        readouts: Vec::new(),
        actions: Vec::new(),
        warnings: Vec::new(),
        turned: false,
        stage: None,
        worked: Vec::new(),
        unavailable: Vec::new(),
        notes: Vec::new(),
    }
}
