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

//! A tool's own settings, which no edit stores, as rows of its page.

use super::{Control, ControlKind, DefinitionError, End, Track, Unit, is_id};
#[cfg(doc)]
use super::{Row, Slider};
use crate::values::ControlValue;

/// One of darktable's own settings for a tool, as a row ([`Row::Setting`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingRow {
    /// snake_case, unique among the tool's settings: its words follow from it
    /// ([`crate::messages::setting`]) unless it declares its own.
    pub id: &'static str,
    /// A number, a choice or a boolean, with darktable's range, options and default.
    pub kind: ControlKind,
    /// Decimals a number shows.
    pub decimals: u8,
    /// A number's track, as a slider's ([`Slider::track`]).
    pub track: Track,
    /// Its key in the settings in full, where a utility keeps it under a key of its own
    /// rather than a tool's `tools.<tool>.<id>`, as Export's `export.jpeg.quality`
    /// (decision 93). A test holds every key to the settings schema. `None` for a
    /// processing tool's, and for a utility's setting not kept yet, drawn disabled at its
    /// default.
    pub key: Option<&'static str>,
    /// Its words, where it declares its own rather than those its id implies, as Export's
    /// `export-*` (decision 93): a utility's, whose key in full implies no message.
    pub words: Option<&'static SettingWords>,
    /// Its end items, before its value (decision 107); none until a setting's are drawn
    /// ([`DefinitionError::EndNotDrawn`]).
    pub end: &'static [End],
}

/// A line of fields ([`Row::Fields`], decision 107): two or three of a utility's number
/// settings, or values a processing tool works out, a separator before each but the first
/// and a unit after it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fields {
    /// snake_case, unique among the tool's fields rows.
    pub id: &'static str,
    /// Its words, the group's name to screen readers, a message id in full, as Export's
    /// `export-size-pixels`.
    pub words: &'static str,
    /// Whether its words are drawn at its start, as a row's label, as Crop's Size; Export's
    /// are not, its Set size row above naming the line.
    pub labelled: bool,
    pub fields: &'static [Field],
}

/// One field of a line of fields ([`Fields`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    /// What it shows and edits: a utility's setting or a value the tool works out.
    pub of: FieldOf,
    /// Drawn before it, after the field before; none on the first.
    pub before: Option<Separator>,
    /// Its unit, in its name to screen readers, and drawn after it, once after the last of
    /// fields side by side that share it, as `[w] × [h] px`.
    pub unit: Option<Unit>,
}

/// What a field of a line of fields shows and edits ([`Field::of`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldOf {
    /// A utility's number setting, by its key in full, with its kind, decimals and words,
    /// as a setting row has them; its label is the field's name and its folded row's
    /// label.
    Setting(SettingRow),
    /// A value a processing tool works out from its values and the photo, a whole number
    /// from 0: its value [`crate::ProcessingTool::worked`], reported as the session's
    /// `ToolState::worked`, and a value typed in it written through
    /// [`crate::ProcessingTool::field`] as the controls it sets, one change, or refused
    /// with one of its `refusals`. Its words follow from its id
    /// ([`crate::messages::worked`]). Crop's Size is the first.
    Worked {
        /// snake_case and unique among the tool's worked fields.
        id: &'static str,
        /// Why the tool may refuse a value typed in it, as a preset row's refusals
        /// ([`crate::PresetRow::typed`]), each the id of its words
        /// ([`crate::messages::worked_refusal`]).
        refusals: &'static [&'static str],
    },
}

impl FieldOf {
    /// The setting it edits, for a setting's field.
    pub fn setting(&self) -> Option<&SettingRow> {
        match self {
            FieldOf::Setting(setting) => Some(setting),
            FieldOf::Worked { .. } => None,
        }
    }

    /// Its id, for a value the tool works out.
    pub fn worked(&self) -> Option<&'static str> {
        match *self {
            FieldOf::Worked { id, .. } => Some(id),
            FieldOf::Setting(_) => None,
        }
    }
}

/// What stands between two fields of a line ([`Field::before`]), written alike in every
/// language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Separator {
    /// "×", between a width and a height.
    Times,
    /// "@", before a resolution.
    At,
}

impl Separator {
    /// How it is written.
    pub fn text(self) -> &'static str {
        match self {
            Separator::Times => "×",
            Separator::At => "@",
        }
    }
}

impl Fields {
    /// Whether it holds together (decision 107): a snake_case id and words, two or three
    /// fields, each a number setting kept under a key, holding together as a setting row
    /// does, or a worked value with a snake_case id, with a separator before each but the
    /// first. Which kind a tool may hold is its kind's check.
    pub(crate) fn check(&self) -> Result<(), DefinitionError> {
        let fails = DefinitionError::Fields(self.id);
        if !is_id(self.id) {
            return Err(DefinitionError::Id(self.id));
        }
        if self.words.is_empty() || !(2..=3).contains(&self.fields.len()) {
            return Err(fails);
        }
        for (at, field) in self.fields.iter().enumerate() {
            if field.before.is_some() != (at > 0) {
                return Err(fails);
            }
            match &field.of {
                FieldOf::Setting(setting) => {
                    let number = matches!(setting.kind, ControlKind::Number { .. });
                    if !number || setting.key.is_none() {
                        return Err(fails);
                    }
                    setting.check()?;
                }
                FieldOf::Worked { id, .. } if !is_id(id) => return Err(DefinitionError::Id(id)),
                FieldOf::Worked { .. } => {}
            }
        }
        Ok(())
    }
}

/// The words a setting row declares ([`SettingRow::words`]): message ids, but for an
/// option's, which may be a name written alike in every language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingWords {
    pub label: &'static str,
    /// What screen readers call it; `None` for its label.
    pub full: Option<&'static str>,
    /// Its tooltip; `None` for none.
    pub promise: Option<&'static str>,
    /// A choice's options, one for each, in their order. A boolean's two, No and Yes,
    /// make it darktable's choice of No and Yes (decision 90), false the first; with none
    /// it is a toggle. A number has none.
    pub options: &'static [Word],
}

/// A word a setting row declares ([`SettingWords`]), or one its id implies
/// ([`crate::messages::setting_row_options`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word<T = &'static str> {
    /// A message id.
    Message(T),
    /// A name written alike in every language, as a file format's "JPEG (8-bit)".
    Name(T),
}

impl SettingRow {
    /// Whether it is a boolean drawn as darktable's choice of No and Yes: one whose words
    /// name its two options (decision 90).
    pub fn no_or_yes(&self) -> bool {
        matches!(self.kind, ControlKind::Bool { .. })
            && self.words.is_some_and(|words| words.options.len() == 2)
    }

    /// Its default, darktable's.
    pub fn default(&self) -> ControlValue {
        self.control().default()
    }

    /// It as a control of its kind, which no edit stores.
    fn control(&self) -> Control {
        Control {
            id: self.id,
            kind: self.kind,
            unit: None,
            unported: false,
        }
    }

    /// Whether the setting holds together: its id, and its kind as a control's; curve
    /// points are no setting darktable has; a key in full dotted snake_case parts;
    /// declared words naming each of a choice's options, a boolean's two or none, and none
    /// for a number; and no end items, until a setting's are drawn.
    pub(crate) fn check(&self) -> Result<(), DefinitionError> {
        if !is_id(self.id) {
            return Err(DefinitionError::Id(self.id));
        }
        if !self.end.is_empty() {
            return Err(DefinitionError::EndNotDrawn(self.id));
        }
        if matches!(
            self.kind,
            ControlKind::Points { .. } | ControlKind::Text { .. }
        ) {
            return Err(DefinitionError::Row(self.id));
        }
        if let Some(key) = self.key
            && !key.split('.').all(is_id)
        {
            return Err(DefinitionError::Key(key));
        }
        if let Some(words) = self.words {
            let named = words.options.len();
            let holds = match self.kind {
                ControlKind::Choice { options, .. } => named == options.len(),
                ControlKind::Bool { .. } => named == 0 || named == 2,
                ControlKind::Number { .. }
                | ControlKind::Points { .. }
                | ControlKind::Text { .. } => named == 0,
            };
            if !holds {
                return Err(DefinitionError::SettingWords(self.id));
            }
        }
        self.control().check_kind()
    }
}
