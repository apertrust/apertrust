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

//! The tools' settings, `tools.<tool>.*` (decision 29), as the app keeps them.

use std::collections::{BTreeMap, BTreeSet};

use apertrust_base::settings::{Declared, Kind, Store};
use apertrust_engine::session::ControlValue;
use apertrust_tools::{ControlKind, Picker, Row, SettingRow, TOOLS};

/// The tools' settings (decision 29; `docs/pickers.md`, A tool's settings): each kept
/// setting of [`apertrust_tools::settings::registry`], by its tool and its id there,
/// as the value its row (`Row::Setting`) shows and the picker's commands carry, a
/// reference row's (`Row::Reference`, decision 88), its L, or its L, h and c, and its photo's
/// path, each optional, none until a pick measures one and none again once cleared, and a whole
/// number no row shows, which the app keeps for the tool, as Crop's last aspect. Kept by
/// the app as darktable keeps its darktablerc, never in an edit, and those the tool's
/// pickers read sent with `PhotoModeCommand::On` and `Settings`, a photo's path never.
/// One `--conf` gives keeps its value for the run, as the store keeps it (decision 43): a
/// set of it is refused, a measured value's too, and its row is drawn disabled.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSettings {
    pub(super) values: BTreeMap<(&'static str, &'static str), ControlValue>,
    /// A reference's photo's path, by its tool and its setting.
    pub(super) texts: BTreeMap<(&'static str, &'static str), String>,
    /// Those `--conf` gives for this run.
    pub(super) overridden: BTreeSet<(&'static str, &'static str)>,
}

/// Each kept setting at its default, darktable's; a reference none.
impl Default for ToolSettings {
    fn default() -> ToolSettings {
        ToolSettings {
            values: kept()
                .filter_map(|(tool, id, kind, declared)| match kind {
                    Kept::Row(row) => Some(((tool, id), row.default())),
                    Kept::Whole => Some(((tool, id), whole(&declared.default_value()?)?)),
                    Kept::Optional | Kept::Text => None,
                })
                .collect(),
            texts: BTreeMap::new(),
            overridden: BTreeSet::new(),
        }
    }
}

impl ToolSettings {
    /// None kept, nothing overridden.
    pub const fn new() -> ToolSettings {
        ToolSettings {
            values: BTreeMap::new(),
            texts: BTreeMap::new(),
            overridden: BTreeSet::new(),
        }
    }

    /// Every kept setting's value in `store`, read by its row's kind: a number, the
    /// option a choice's id names, or a boolean; one that cannot be read is its default,
    /// a reference's none. Those `--conf` gives are marked so.
    pub fn read(store: &Store) -> ToolSettings {
        let mut settings = ToolSettings::new();
        for (tool, id, kind, declared) in kept() {
            let value = store.value(declared);
            match kind {
                Kept::Row(row) => {
                    let value = value.as_ref().and_then(|value| control_value(row, value));
                    let value = value.unwrap_or_else(|| row.default());
                    settings.values.insert((tool, id), value);
                }
                Kept::Whole => {
                    let value = value.as_ref().and_then(whole);
                    let value = value.or_else(|| whole(&declared.default_value()?));
                    if let Some(value) = value {
                        settings.values.insert((tool, id), value);
                    }
                }
                Kept::Optional => {
                    let number = value.as_ref().and_then(toml::Value::as_float).or_else(|| {
                        value
                            .as_ref()
                            .and_then(toml::Value::as_integer)
                            .map(|n| n as f64)
                    });
                    if let Some(number) = number {
                        let number = ControlValue::Number(number as f32);
                        settings.values.insert((tool, id), number);
                    }
                }
                Kept::Text => {
                    if let Some(text) = value.as_ref().and_then(toml::Value::as_str) {
                        settings.texts.insert((tool, id), text.to_owned());
                    }
                }
            }
            if store.overridden(declared) {
                settings.overridden.insert((tool, id));
            }
        }
        // A reference's value `--conf` gives was measured on no photo the file names: the
        // photo left out for the run, the file keeping it (decision 88).
        for (tool, values, photo) in references() {
            if values.iter().any(|value| settings.overridden(tool, value)) {
                settings.texts.remove(&(tool, photo));
            }
        }
        settings
    }

    /// Whether `--conf` gives `tool`'s setting `setting` for this run.
    pub fn overridden(&self, tool: &str, setting: &str) -> bool {
        (self.overridden.iter()).any(|&(m, s)| m == tool && s == setting)
    }

    /// Sets in `store` each value that differs from `was`, and removes a reference's that
    /// was cleared. Each reference's settings are a group the store writes whole
    /// (`Store::group`), so another running Apertrust never leaves a reference of one's L
    /// and the other's photo.
    pub(super) fn write(&self, store: &mut Store, was: &ToolSettings) {
        for (tool, values, photo) in references() {
            let found: Vec<_> = values
                .iter()
                .chain([&photo])
                .filter_map(|id| apertrust_tools::settings::setting(tool, id))
                .collect();
            if found.len() == values.len() + 1 {
                store.group(&found);
            }
        }
        for (tool, id, kind, declared) in kept() {
            let value = match kind {
                Kept::Row(row) => {
                    let value = self.get(tool, id);
                    if value == was.get(tool, id) {
                        continue;
                    }
                    value.and_then(|value| toml_value(row, value))
                }
                Kept::Optional => {
                    let value = self.get(tool, id);
                    if value == was.get(tool, id) {
                        continue;
                    }
                    match value {
                        Some(ControlValue::Number(n)) => Some(toml::Value::Float(f64::from(*n))),
                        _ => None,
                    }
                }
                Kept::Whole => {
                    let value = self.get(tool, id);
                    if value == was.get(tool, id) {
                        continue;
                    }
                    match value {
                        Some(ControlValue::Number(n)) => Some(toml::Value::Integer(*n as i64)),
                        _ => continue,
                    }
                }
                Kept::Text => {
                    let text = self.text(tool, id);
                    if text == was.text(tool, id) {
                        continue;
                    }
                    text.map(|text| toml::Value::String(text.to_owned()))
                }
            };
            match value {
                Some(value) => {
                    store.set_value(declared, &value);
                }
                None if matches!(kind, Kept::Optional | Kept::Text) => store.reset_value(declared),
                None => {}
            }
        }
    }

    /// `tool`'s setting `setting`, if it is kept and has a value.
    pub fn get(&self, tool: &str, setting: &str) -> Option<&ControlValue> {
        self.values
            .iter()
            .find(|((m, s), _)| *m == tool && *s == setting)
            .map(|(_, value)| value)
    }

    /// `tool`'s text setting `setting`, a reference's photo's path, if it has one.
    pub fn text(&self, tool: &str, setting: &str) -> Option<&str> {
        self.texts
            .iter()
            .find(|((m, s), _)| *m == tool && *s == setting)
            .map(|(_, text)| text.as_str())
    }

    /// Sets `tool`'s setting `setting`, if it is kept, a number or a choice, and `--conf`
    /// does not give it.
    pub fn set(&mut self, tool: &str, setting: &str, value: ControlValue) {
        if self.overridden(tool, setting) {
            return;
        }
        let found = kept()
            .find(|(m, s, kind, _)| *m == tool && *s == setting && !matches!(kind, Kept::Text));
        if let Some((tool, setting, _, _)) = found {
            self.values.insert((tool, setting), value);
        }
    }

    /// Sets `tool`'s text setting `setting`, if it is kept and `--conf` does not give it.
    pub fn set_text(&mut self, tool: &str, setting: &str, text: String) {
        if self.overridden(tool, setting) {
            return;
        }
        let found = kept()
            .find(|(m, s, kind, _)| *m == tool && *s == setting && matches!(kind, Kept::Text));
        if let Some((tool, setting, _, _)) = found {
            self.texts.insert((tool, setting), text);
        }
    }

    /// Whether `--conf` gives any of `tool`'s reference's settings, its `values` or its
    /// `photo`: the reference then keeps what it was for the run, whole.
    pub fn reference_overridden(&self, tool: &str, (values, photo): (&[&str], &str)) -> bool {
        values.iter().any(|value| self.overridden(tool, value)) || self.overridden(tool, photo)
    }

    /// Sets `tool`'s reference whole (decision 88): the `measured` values, each one of its
    /// `values`, and the path of the photo it was measured on in `photo`, or no path where
    /// none is known, so a value never stays beside another photo's path. All or none:
    /// nothing where `--conf` gives any of its settings.
    pub fn set_reference(
        &mut self,
        tool: &str,
        reference: (&[&str], &str),
        measured: &[(&str, ControlValue)],
        path: Option<String>,
    ) {
        if self.reference_overridden(tool, reference) {
            return;
        }
        for (setting, value) in measured {
            self.set(tool, setting, value.clone());
        }
        match path {
            Some(path) => self.set_text(tool, reference.1, path),
            None => self.clear(tool, reference.1),
        }
    }

    /// Clears `tool`'s reference whole, its values and its photo's path: all or none,
    /// nothing where `--conf` gives any of them.
    pub fn clear_reference(&mut self, tool: &str, reference: (&[&str], &str)) {
        if self.reference_overridden(tool, reference) {
            return;
        }
        for value in reference.0 {
            self.clear(tool, value);
        }
        self.clear(tool, reference.1);
    }

    /// Clears `tool`'s optional setting `setting`, a reference's L or its photo, unless
    /// `--conf` gives it.
    pub fn clear(&mut self, tool: &str, setting: &str) {
        if self.overridden(tool, setting) {
            return;
        }
        let optional = kept().any(|(m, s, kind, _)| {
            m == tool && s == setting && matches!(kind, Kept::Optional | Kept::Text)
        });
        if optional {
            self.values
                .retain(|(m, s), _| !(*m == tool && *s == setting));
            self.texts
                .retain(|(m, s), _| !(*m == tool && *s == setting));
        }
    }

    /// Every text setting's value, the references' photos' paths.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.texts.values().map(String::as_str)
    }

    /// `tool`'s kept settings that have a value and that one of its pickers reads, as its
    /// picker's commands carry them: none of Crop's last aspect or Show guides, which the
    /// session refuses there, and no text, which no pick reads.
    pub fn of(&self, tool: &str) -> Vec<(&'static str, ControlValue)> {
        (self.values.iter())
            .filter(|((m, setting), _)| *m == tool && read_by_picker(tool, setting))
            .map(|((_, setting), value)| (*setting, value.clone()))
            .collect()
    }
}

/// Whether one of `tool`'s pickers reads its setting `setting` ([`Picker::reads`]), the
/// only settings the session takes with `PhotoModeCommand::On` and `Settings`.
fn read_by_picker(tool: &str, setting: &str) -> bool {
    let found = TOOLS.iter().find(|t| t.definition().tool.id == tool);
    found.is_some_and(|found| Picker::reads(found.definition().pickers, setting))
}

/// How a kept tool setting is kept: as its row's kind, as an optional number, a
/// reference's L, as an optional text, a reference's photo's path, or as a whole number
/// no row shows, at its declared default until set.
#[derive(Clone, Copy)]
enum Kept {
    Row(&'static SettingRow),
    Optional,
    Text,
    Whole,
}

/// A whole number as `settings.toml` keeps it, or a number written with a fraction.
fn whole(value: &toml::Value) -> Option<ControlValue> {
    let number = value
        .as_integer()
        .map(|n| n as f64)
        .or_else(|| value.as_float())?;
    Some(ControlValue::Number(number.round() as f32))
}

/// Each tool's reference (`Row::Reference`): its tool's id, its values' settings and its
/// photo's.
fn references() -> impl Iterator<Item = (&'static str, &'static [&'static str], &'static str)> {
    TOOLS.iter().flat_map(|tool| {
        let id = tool.definition().tool.id;
        tool.definition().rows().filter_map(move |row| match row {
            Row::Reference { values, photo, .. } => Some((id, *values, *photo)),
            _ => None,
        })
    })
}

/// Each kept tool setting: its tool's id, its id, how it is kept and its declaration.
fn kept() -> impl Iterator<Item = (&'static str, &'static str, Kept, &'static dyn Declared)> {
    TOOLS.iter().flat_map(|tool| {
        let id = tool.definition().tool.id;
        let declared = move |setting: &'static str, kind: Kept| {
            apertrust_tools::settings::setting(id, setting).map(|d| (id, setting, kind, d))
        };
        let shown: Vec<_> = tool
            .definition()
            .rows()
            .flat_map(move |row| match row {
                Row::Setting(setting) => vec![declared(setting.id, Kept::Row(setting))],
                Row::Reference { values, photo, .. } => values
                    .iter()
                    .map(|value| declared(value, Kept::Optional))
                    .chain([declared(photo, Kept::Text)])
                    .collect(),
                _ => Vec::new(),
            })
            .flatten()
            .collect();
        let unshown = unshown(id, &shown);
        shown.into_iter().chain(unshown)
    })
}

/// `tool`'s numbers the settings declare that no row of `shown` shows, each kept as a
/// whole number: Crop's last aspect, `tools.crop.aspect_first_term` and
/// `aspect_second_term`.
fn unshown(
    tool: &'static str,
    shown: &[(&'static str, &'static str, Kept, &'static dyn Declared)],
) -> Vec<(&'static str, &'static str, Kept, &'static dyn Declared)> {
    let prefix = apertrust_tools::settings::id(tool, "");
    (apertrust_tools::settings::registry::ALL.iter().copied())
        .filter(|declared| matches!(declared.kind(), Kind::Number(_)))
        .filter_map(|declared| {
            let setting = declared.id().strip_prefix(prefix.as_str())?;
            let row = shown.iter().any(|(_, id, ..)| *id == setting);
            (!row).then_some((tool, setting, Kept::Whole, declared))
        })
        .collect()
}

/// A tool setting's value as `settings.toml` keeps it, read as its row's kind.
fn control_value(row: &SettingRow, value: &toml::Value) -> Option<ControlValue> {
    match row.kind {
        ControlKind::Number { .. } => match value {
            toml::Value::Float(n) => Some(ControlValue::Number(*n as f32)),
            toml::Value::Integer(n) => Some(ControlValue::Number(*n as f32)),
            _ => None,
        },
        ControlKind::Choice { options, .. } => {
            let id = value.as_str()?;
            let index = options.iter().position(|option| *option == id)?;
            Some(ControlValue::Choice(index as u32))
        }
        ControlKind::Bool { .. } => value.as_bool().map(ControlValue::Bool),
        _ => None,
    }
}

/// A tool setting's value as `settings.toml` keeps it.
fn toml_value(row: &SettingRow, value: &ControlValue) -> Option<toml::Value> {
    match (row.kind, value) {
        (ControlKind::Number { .. }, ControlValue::Number(n)) => {
            Some(toml::Value::Float(f64::from(*n)))
        }
        (ControlKind::Choice { options, .. }, ControlValue::Choice(index)) => options
            .get(*index as usize)
            .map(|option| toml::Value::String((*option).to_owned())),
        (ControlKind::Bool { .. }, ControlValue::Bool(on)) => Some(toml::Value::Boolean(*on)),
        _ => None,
    }
}
