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

//! Tones, the tuning spike's bare tool (decision 131): the prototype operation's four
//! sliders and its probe, each bound as it is. On the spike's branch only.

use apertrust_plugin::{ImageContext, Value};

use crate::definition::{Control, ProcessingDefinition, Row, Slider, Tab, ToolDefinition, Unit};
use crate::{Base, Owned, ProcessingTool, Setting, ToolValues};

pub struct Tones;

const TONES: &str = "tones";

static CONTROLS: [Control; 5] = [
    Control::number("highlights", (-8.0, 8.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number("shadows", (-8.0, 8.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number("whites", (-8.0, 8.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number("blacks", (-8.0, 8.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number("probe", (0.0, 3.0), 1.0, 0.0, None),
];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "tones",
        &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("highlights")),
                Row::Slider(Slider::new("shadows")),
                Row::Slider(Slider::new("whites")),
                Row::Slider(Slider::new("blacks")),
                Row::Slider(Slider::new("probe")),
            ],
        }],
    ),
    version: 1,
    layers: true,
    auto: false,
    switched: true,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    adjust: &[],
    followed: &[],
    follows_actions: &[],
};

static OWNS: [Owned; 5] = [
    Owned::new(TONES, "highlights"),
    Owned::new(TONES, "shadows"),
    Owned::new(TONES, "whites"),
    Owned::new(TONES, "blacks"),
    Owned::new(TONES, "probe"),
];

impl ProcessingTool for Tones {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        CONTROLS
            .iter()
            .filter_map(|control| {
                let value = values.number(control.id)?;
                Some(Setting::new(TONES, control.id, Value::Float(value)))
            })
            .collect()
    }
}
