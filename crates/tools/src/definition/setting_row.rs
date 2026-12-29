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

use super::{ComputedRead, Control, ControlKind, DefinitionError, End, Track, Unit, is_id};
#[cfg(doc)]
use super::{ProcessingDefinition, Row, Slider};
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
/// settings, or of a processing tool's number controls or values it works out, a separator
/// before any but the first and a unit after it.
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
    /// The controls its fields show ([`FieldOf::Control`]), in their order, as
    /// [`Row::controls`] gives them: a slice of their ids, which the fields cannot lend.
    /// [`ProcessingDefinition::check`] holds it to them.
    pub controls: &'static [&'static str],
}

/// One field of a line of fields ([`Fields`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    /// What it shows and edits: a utility's setting or a value the tool works out.
    pub of: FieldOf,
    /// Drawn before it, after the field before; none on the first, optional on the rest.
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
    /// A number control of a processing tool's, shown as it holds it and set as a slider's
    /// value field sets it, one change and one history step for each value typed. Its words
    /// are the control's ([`crate::messages::label`] and the rest), its tooltip's start its
    /// full name. A value of 0 or below typed is refused, not set: the field is drawn in its
    /// error state while it has the focus with the reason as its tooltip
    /// ([`crate::messages::field_refusal`]), and what was typed is put back when it loses
    /// it. The control's range is where the value may be, so it may hold 0 where the photo
    /// records none ([`FieldOf::Control::unknown`]). Lens correction's focal length, aperture
    /// and distance are the first.
    Control {
        /// A number control of the tool's, in a field of no other row, with a range above 0
        /// at its top.
        control: &'static str,
        /// Decimals it shows, at most: a value with fewer is written with fewer, so 5.6 is
        /// "5.6" and 8 is "8".
        decimals: u8,
        /// Whether a value of 0 stands for a value the photo records none of: the field then
        /// shows the warning state, its words
        /// [`crate::messages::field_unknown`] saying the person is to type it. Its control's
        /// range then starts at 0.
        unknown: bool,
        /// The values it offers from its chevron, Alt+↓ in the field, where it has any: a
        /// dropdown of the values [`crate::ProcessingTool::field_list`] gives, each setting
        /// the control as the same number typed does. Lens correction's three fields offer
        /// darktable's values for the chosen lens.
        list: Option<FieldList>,
    },
}

/// The values a field of a control offers ([`FieldOf::Control::list`]): what operations
/// compute (decision 87) that [`crate::ProcessingTool::field_list`] cuts them to, as Lens
/// correction's lists are cut to the range of the lens found. The session reports each
/// with the tool's state ([`crate::ProcessingDefinition::computed`]) while the line shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldList {
    /// The values operations compute that the list is worked out from, each of an operation
    /// the tool owns a parameter of ([`apertrust_plugin::Operation::computed`], asked with
    /// the same id), by id: an id of another list's, or of a computed value's row, is the
    /// same value when the operation is the same. While the tool is off the session keeps
    /// them by the tool's own values, so each must read only the tool's parameters, never
    /// its input or another tool's values.
    pub reads: &'static [ComputedRead],
}

impl FieldOf {
    /// The setting it edits, for a setting's field.
    pub fn setting(&self) -> Option<&SettingRow> {
        match self {
            FieldOf::Setting(setting) => Some(setting),
            FieldOf::Worked { .. } | FieldOf::Control { .. } => None,
        }
    }

    /// Its id, for a value the tool works out.
    pub fn worked(&self) -> Option<&'static str> {
        match *self {
            FieldOf::Worked { id, .. } => Some(id),
            FieldOf::Setting(_) | FieldOf::Control { .. } => None,
        }
    }

    /// What its list of values is cut to, for a control of the tool's that offers one.
    pub fn list(&self) -> Option<&FieldList> {
        match self {
            FieldOf::Control { list, .. } => list.as_ref(),
            FieldOf::Setting(_) | FieldOf::Worked { .. } => None,
        }
    }

    /// Its id, for a control of the tool's.
    pub fn control(&self) -> Option<&'static str> {
        match *self {
            FieldOf::Control { control, .. } => Some(control),
            FieldOf::Setting(_) | FieldOf::Worked { .. } => None,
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
    /// "f/", before an aperture's f-number.
    FNumber,
}

impl Separator {
    /// How it is written.
    pub fn text(self) -> &'static str {
        match self {
            Separator::Times => "×",
            Separator::At => "@",
            Separator::FNumber => "f/",
        }
    }
}

impl Fields {
    /// Whether it holds together (decision 107): a snake_case id and words, two or three
    /// fields, each a number setting kept under a key, holding together as a setting row
    /// does, a worked value with a snake_case id, or a control with one, `controls` naming
    /// the controls in order, with a separator before each but the first, which a control's
    /// field may leave out. Which kind a tool may hold is its kind's check.
    pub(crate) fn check(&self) -> Result<(), DefinitionError> {
        let fails = DefinitionError::Fields(self.id);
        if !is_id(self.id) {
            return Err(DefinitionError::Id(self.id));
        }
        if self.words.is_empty() || !(2..=3).contains(&self.fields.len()) {
            return Err(fails);
        }
        if (self.fields.iter().filter_map(|field| field.of.control()))
            .ne(self.controls.iter().copied())
        {
            return Err(fails);
        }
        for (at, field) in self.fields.iter().enumerate() {
            // A separator before each but the first, which a control's field need not have.
            let misplaced = if at == 0 {
                field.before.is_some()
            } else {
                field.before.is_none() && field.of.control().is_none()
            };
            if misplaced {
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
                FieldOf::Control { control, .. } if !is_id(control) => {
                    return Err(DefinitionError::Id(control));
                }
                // A list is cut to what operations compute, by snake_case ids, at least one.
                FieldOf::Control {
                    list: Some(FieldList { reads: [] }),
                    ..
                } => return Err(fails),
                FieldOf::Control {
                    list: Some(list), ..
                } => {
                    if let Some(read) = list.reads.iter().find(|read| !is_id(read.id)) {
                        return Err(DefinitionError::Id(read.id));
                    }
                }
                FieldOf::Control { list: None, .. } => {}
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
