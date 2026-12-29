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

//! A tool's mapping table to darktable (decision 51; `docs/tools/README.md`, rule 15):
//! each control against the darktable `module.parameter` it binds, of one instance, and
//! its transfer, declared in the tool's own module as `ProcessingDefinition::mapping`.
//! [`bind`] gives the table's part of a tool's binding and [`unbind`] its reverse, which
//! the import of darktable's edits uses through [`crate::ProcessingTool::unbind`]; what a
//! binding does beyond the table, a tool writes by hand around them, and
//! [`crate::check::round_trip`] holds the two together.

use std::collections::BTreeMap;

use apertrust_plugin::{ParamValues, Value};

use crate::definition::{ControlKind, ProcessingDefinition};
use crate::values::{ControlValue, Controls, ToolValues};
use crate::{Owned, Setting};

/// One row of a tool's mapping table: a control, the parameter it binds and how.
#[derive(Debug, Clone, Copy)]
pub struct Mapping {
    pub control: &'static str,
    pub param: Owned,
    pub map: Map,
}

/// How a control's value becomes its parameter's, and back.
#[derive(Debug, Clone, Copy)]
pub enum Map {
    /// The value as it is: a number as a float, a flag as a flag, a text as a text of the
    /// same most bytes (decision 169).
    Same,
    /// A choice's options, by id, against darktable's stored values.
    Choice(&'static [(&'static str, u32)]),
    /// A number shown as darktable's slider shows it, its stored value times the factor
    /// (`dt_bauhaus_slider_set_factor`): 100 for a percentage of a fraction, darktable's
    /// `RAD_2_DEG` for radians in degrees. Darktable's value is the shown one over the
    /// factor, in f32 as its slider computes it ([`stored`]); back, the shown value is
    /// the one that gives it ([`shown`]).
    Factor(f32),
}

/// darktable's stored value for `shown`, a number shown `factor` times it: its slider's
/// `value / factor`, in f32.
pub fn stored(shown: f32, factor: f32) -> f32 {
    shown / factor
}

/// The number shown `factor` times darktable's `stored_value`: the f32 nearest
/// `stored_value × factor`, within a few steps, that [`stored`] takes back to it exactly,
/// so a value darktable stores survives the tool. Where none does, f32's quotients by the
/// factor skipping it (one fraction in six from 0 to 1, one rotation in eleven), the
/// product itself, which binds a value one f32 step off, as darktable's own slider would.
pub fn shown(stored_value: f32, factor: f32) -> f32 {
    let near = stored_value * factor;
    let (mut up, mut down) = (near, near);
    for _ in 0..=4 {
        for shown in [up, down] {
            if stored(shown, factor) == stored_value {
                return shown;
            }
        }
        (up, down) = (up.next_up(), down.next_down());
    }
    near
}

/// darktable's values of the operations a tool owns, each instance's apart, as the import
/// hands them to the tool, numbered as the tool numbers its instances
/// ([`crate::ProcessingTool::instance_of`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Params(BTreeMap<(&'static str, u32), ParamValues>);

impl Params {
    pub fn new() -> Self {
        Self::default()
    }

    /// `values` as instance `instance` of `operation`.
    pub fn set(&mut self, operation: &'static str, instance: u32, values: ParamValues) {
        self.0.insert((operation, instance), values);
    }

    pub fn get(&self, operation: &str, instance: u32) -> Option<&ParamValues> {
        self.0
            .iter()
            .find(|((op, number), _)| *op == operation && *number == instance)
            .map(|(_, values)| values)
    }

    /// Each instance, by operation and number, with its values.
    pub fn iter(&self) -> impl Iterator<Item = ((&'static str, u32), &ParamValues)> {
        self.0.iter().map(|(&key, values)| (key, values))
    }
}

/// Why darktable's values cannot become a tool's controls.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Unbound {
    /// A stored value no control holds: a choice's value no option maps, or one outside
    /// the control's range.
    #[error("{control} holds no control's value for darktable's {param}")]
    Value {
        control: &'static str,
        param: &'static str,
    },
}

/// The settings `values`, the controls off their defaults, give through `definition`'s
/// table: each row whose control `values` holds sets its parameter, of its instance.
pub fn bind(definition: &ProcessingDefinition, values: &ToolValues) -> Vec<Setting> {
    let rows = definition.mapping.iter();
    rows.filter_map(|row| {
        let value = to_darktable(definition, row, values.get(row.control)?)?;
        let Owned {
            operation,
            param,
            instance,
        } = row.param;
        Some(Setting::new(operation, param, value).at_instance(instance))
    })
    .collect()
}

/// The controls `params` give through `definition`'s table: each row whose parameter
/// `params` holds sets its control. A row whose instance or parameter `params` lacks sets
/// nothing, its control left at its default.
pub fn unbind(definition: &ProcessingDefinition, params: &Params) -> Result<Controls, Unbound> {
    let mut controls = Controls::new();
    for row in definition.mapping {
        let Owned {
            operation,
            param,
            instance,
        } = row.param;
        let Some(value) = params.get(operation, instance).and_then(|p| p.get(param)) else {
            continue;
        };
        let unbound = Unbound::Value {
            control: row.control,
            param,
        };
        let control = definition.control(row.control).ok_or(unbound.clone())?;
        let value = from_darktable(control.kind, row.map, value).ok_or(unbound.clone())?;
        control.check(&value).map_err(|_| unbound)?;
        controls.set(control.id, value);
    }
    Ok(controls)
}

/// `value` of `row`'s control as its parameter's value.
fn to_darktable(
    definition: &ProcessingDefinition,
    row: &Mapping,
    value: &ControlValue,
) -> Option<Value> {
    match (row.map, value) {
        (Map::Same, ControlValue::Number(number)) => Some(Value::Float(*number)),
        (Map::Same, ControlValue::Bool(flag)) => Some(Value::Bool(*flag)),
        (Map::Same, ControlValue::Text(text)) => Some(Value::Text(text.clone())),
        (Map::Factor(factor), ControlValue::Number(number)) => {
            Some(Value::Float(stored(*number, factor)))
        }
        (Map::Choice(choices), ControlValue::Choice(index)) => {
            let ControlKind::Choice { options, .. } = definition.control(row.control)?.kind else {
                return None;
            };
            let option = options.get(*index as usize)?;
            let (_, stored) = choices.iter().find(|(id, _)| id == option)?;
            Some(Value::Choice(*stored))
        }
        _ => None,
    }
}

/// darktable's `value` as a value of a control of `kind`, through `map`.
fn from_darktable(kind: ControlKind, map: Map, value: Value) -> Option<ControlValue> {
    match (map, kind, value) {
        (Map::Same, ControlKind::Number { .. }, Value::Float(number)) => {
            Some(ControlValue::Number(number))
        }
        (Map::Same, ControlKind::Bool { .. }, Value::Bool(flag)) => Some(ControlValue::Bool(flag)),
        (Map::Same, ControlKind::Text { .. }, Value::Text(text)) => Some(ControlValue::Text(text)),
        (Map::Factor(factor), ControlKind::Number { .. }, Value::Float(number)) => {
            Some(ControlValue::Number(shown(number, factor)))
        }
        (Map::Choice(choices), ControlKind::Choice { options, .. }, Value::Choice(stored)) => {
            let (id, _) = choices.iter().find(|(_, s)| *s == stored)?;
            let index = options.iter().position(|option| option == id)?;
            Some(ControlValue::Choice(index as u32))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
