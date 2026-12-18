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

//! What `list_tools` answers: every processing tool a photo can use, each with its id,
//! its label and its controls, each control with its id, label, the JSON Schema of its
//! value and its default, from the tools' definitions (`apertrust-tools`), never written
//! by hand. A label is its id's words: ids follow the interface's English words, British
//! spelling, in snake_case (decision 136). A control not ported takes only its default, so
//! it is left out, as a choice's options not ported are.

use apertrust_tools::{Control, ProcessingDefinition, ProcessingTool};
use serde_json::{Value, json};

use crate::values;

/// Every tool of `tools`, in their order.
pub fn tools(tools: &[&dyn ProcessingTool]) -> Value {
    let tools: Vec<Value> = tools
        .iter()
        .map(|tool| tool_json(tool.definition()))
        .collect();
    json!({ "tools": tools })
}

fn tool_json(definition: &ProcessingDefinition) -> Value {
    let id = definition.tool.id;
    // What turning it on or off does, as decision 115's three kinds have it.
    let kind = if definition.always_on {
        "always on"
    } else if definition.switched {
        "off by default"
    } else {
        "on by default"
    };
    let controls: Vec<Value> = (definition.controls.iter())
        .filter(|control| !control.unported)
        .map(control_json)
        .collect();
    json!({ "id": id, "label": label(id), "kind": kind, "controls": controls })
}

fn control_json(control: &Control) -> Value {
    let mut json = json!({
        "id": control.id,
        "label": label(control.id),
        "schema": values::schema(control),
        "default": values::to_json(control, &control.default()),
    });
    if let Some(unit) = control.unit {
        json["unit"] = json!(unit.id());
    }
    json
}

/// The words an id stands for (decision 136): `undo_exposure_compensation`, "Undo
/// exposure compensation".
pub fn label(id: &str) -> String {
    let words = id.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every built processing tool is there, each ported control with its schema and
    /// default.
    #[test]
    fn every_built_tool_is_listed_with_each_control_and_its_schema() {
        let listed = tools(apertrust_tools::TOOLS);
        let listed = listed["tools"].as_array().unwrap();
        assert_eq!(listed.len(), apertrust_tools::TOOLS.len());
        for (json, tool) in listed.iter().zip(apertrust_tools::TOOLS) {
            let definition = tool.definition();
            assert_eq!(json["id"], definition.tool.id);
            let ported = definition.controls.iter().filter(|c| !c.unported);
            let controls = json["controls"].as_array().unwrap();
            assert_eq!(
                controls.len(),
                ported.clone().count(),
                "{}",
                definition.tool.id
            );
            for (json, control) in controls.iter().zip(ported) {
                assert_eq!(json["id"], control.id);
                assert!(json["schema"]["type"].is_string(), "{}", control.id);
                assert!(!json["default"].is_null(), "{}", control.id);
            }
        }
    }

    #[test]
    fn a_label_is_its_ids_words() {
        assert_eq!(
            label("undo_exposure_compensation"),
            "Undo exposure compensation"
        );
        assert_eq!(label("exposure"), "Exposure");
    }
}
