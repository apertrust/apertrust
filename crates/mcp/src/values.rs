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

//! A control's value as JSON, as the MCP tools read and write it: a number as a number, a
//! choice by its option's id, a switch as `true` or `false`, a curve as its `[x, y]`
//! points, a text as a string; and the JSON Schema of each control's value, which
//! `list_tools` gives. A value read is the control's own, through its `parse` and
//! `check`, so the agent's values take the rules `apertrust-cli edit --set` takes.

use apertrust_tools::{Control, ControlKind, ControlValue, MAX_POINTS, MIN_POINTS};
use serde_json::{Value, json};

/// `value` of `control` as JSON.
pub fn to_json(control: &Control, value: &ControlValue) -> Value {
    match (control.kind, value) {
        (ControlKind::Choice { options, .. }, ControlValue::Choice(index)) => options
            .get(*index as usize)
            .map_or(json!(index), |id| json!(id)),
        (_, ControlValue::Number(number)) => json!(number),
        (_, ControlValue::Choice(index)) => json!(index),
        (_, ControlValue::Bool(on)) => json!(on),
        (_, ControlValue::Points(points)) => json!(points),
        (_, ControlValue::Text(text)) => json!(text),
    }
}

/// The value of `control` that `value` gives, or why it gives none, in plain words: one
/// of another kind, an option the control lacks or a number outside its range, giving the
/// range.
pub fn from_json(control: &Control, value: &Value) -> Result<ControlValue, String> {
    // A text control takes a string as it is, never a number or a switch written out.
    if let ControlKind::Text { .. } = control.kind
        && !value.is_string()
    {
        return Err(format!("{}: {value} is no text", control.id));
    }
    let text = match value {
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Bool(on) => on.to_string(),
        Value::Array(points) => points
            .iter()
            .map(|point| match point.as_array().map(Vec::as_slice) {
                Some([x, y]) => Some(format!("{x},{y}")),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("{}: a curve's points are [x, y] pairs", control.id))?
            .join(" "),
        Value::Null | Value::Object(_) => {
            return Err(format!("{}: {value} is no value of it", control.id));
        }
    };
    let value = control.parse(&text).map_err(|error| error.to_string())?;
    control.check(&value).map_err(|error| error.to_string())?;
    Ok(value)
}

/// The JSON Schema of `control`'s value: a number with its range, a choice's ported
/// options, a switch, or a curve's points.
pub fn schema(control: &Control) -> Value {
    match control.kind {
        ControlKind::Number { min, max, .. } => {
            json!({ "type": "number", "minimum": min, "maximum": max })
        }
        ControlKind::Choice {
            options, unported, ..
        } => {
            let ported: Vec<&str> = (options.iter().copied())
                .filter(|option| !unported.contains(option))
                .collect();
            json!({ "type": "string", "enum": ported })
        }
        ControlKind::Bool { .. } => json!({ "type": "boolean" }),
        // JSON Schema's maxLength counts characters, not the bytes the control holds.
        ControlKind::Text { .. } => json!({ "type": "string" }),
        ControlKind::Points { .. } => json!({
            "type": "array",
            "minItems": MIN_POINTS,
            "maxItems": MAX_POINTS,
            "items": {
                "type": "array",
                "minItems": 2,
                "maxItems": 2,
                "items": { "type": "number", "minimum": 0, "maximum": 1 }
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(id: &str) -> &'static Control {
        apertrust_tools::TOOLS
            .iter()
            .find_map(|tool| tool.definition().control(id))
            .expect("a built tool has it")
    }

    /// A number, a choice by its id and a switch read back as written.
    #[test]
    fn a_value_reads_back_as_written() {
        for tool in apertrust_tools::TOOLS {
            for control in tool.definition().controls {
                let default = control.default();
                let json = to_json(control, &default);
                assert_eq!(from_json(control, &json), Ok(default), "{}", control.id);
            }
        }
    }

    /// A number outside its range is refused with the range; another kind is refused.
    #[test]
    fn a_number_outside_its_range_names_the_range() {
        let exposure = control("exposure");
        let ControlKind::Number { min, max, .. } = exposure.kind else {
            panic!("a number");
        };
        let error = from_json(exposure, &json!(max + 100.0)).unwrap_err();
        assert!(
            error.contains(&min.to_string()) && error.contains(&max.to_string()),
            "{error}"
        );
        assert!(from_json(exposure, &json!({ "a": 1 })).is_err());
    }
}
