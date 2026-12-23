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

//! Cursors (decision 104, `docs/cursors.md`, The API): what a press on the photo does,
//! one chosen at a time in the Toolbar's well. Each is data, as a tool's context menu
//! items are, so a tool declares its photo mode's cursor beside its photo modes, or a
//! cursor that runs one of its actions on a click, and runs no code of its own for it; the
//! app's owners, the well and the gestures are the app's.

use std::collections::BTreeSet;

#[cfg(doc)]
use super::End;
use super::{
    AdjustDef, DefinitionError, Face, PhotoModeDef, Picker, ProcessingDefinition, Row, is_id,
};

/// One cursor of the well.
#[derive(Debug, Clone, Copy)]
pub struct CursorDef {
    /// snake_case, unique among its owner's cursors: `spot`, `select`, `brush`.
    pub id: &'static str,
    pub group: CursorGroup,
    /// One of `apertrust-ui`'s icons by name, as a toolbar item names its icon.
    pub icon: &'static str,
    /// Its default key, the trigger as text in Qt's portable form ("K"), or none.
    pub key: Option<&'static str>,
    /// Its place in its group, 100 apart.
    pub order: u16,
    /// What it takes on the photo; none for a picker cursor, whose picker's kinds decide.
    pub gestures: &'static [Gesture],
    pub surfaces: &'static [Surface],
    /// Its amounts: setting rows of the settings schema, as a tool's `Row::Setting`.
    pub options: &'static [Row],
}

/// The groups, in the well's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CursorGroup {
    Select,
    /// The pickers' cursors, and those of the Adjust photo modes that read the photo under
    /// the pointer (decision 139), as the Tone Equalizer's Adjust on the photo.
    Pick,
    /// Crop's own: its one cursor, the frame (decision 124).
    Crop,
    /// The other Adjust photo modes' cursors (decision 124), Rotate and Perspective's
    /// Freehand rotation first, and Orientation's turns, which run an action on a click
    /// (decision 161).
    Geometry,
    Mask,
    Retouch,
    Annotate,
    CopyApply,
}

/// One of a tool's items in a cursor group's list (decision 161), after the group's
/// cursors: an option of the tool's cursor in the group, what the tool's own control
/// writes, so a person need not open its panel. Data, as a context menu item is: the tool
/// runs no code for it, and the app's registry runs an action as `tool-<tool>-<action>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WellItem {
    /// Crop or Geometry, the only groups that take items for now.
    pub group: CursorGroup,
    /// Its place among the group's items, lowest first, by convention 100 apart (100, 200,
    /// 300…), which `check` does not enforce: a new item goes between two existing ones, the
    /// gaps leaving room to insert without renumbering.
    pub order: u32,
    pub entry: WellEntry,
}

/// What a well item shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WellEntry {
    /// One of the tool's preset rows ([`ProcessingDefinition::preset_rows`], a
    /// [`Row::Preset`]'s id), shown as its options, with no heading.
    Preset(&'static str),
    /// One of the tool's actions drawn with an icon of each of two states, an
    /// [`End::Action`]'s id with [`Face::Either`], as a context menu item names one
    /// ([`MenuEntry::Action`](super::MenuEntry::Action)), shown as a choice of its two
    /// states. An action with one face runs from a cursor of its own instead
    /// ([`CursorDoes::Action`]).
    Action(&'static str),
}

impl WellEntry {
    /// What names it in an error: its preset row's or action's id.
    pub fn name(&self) -> &'static str {
        match self {
            WellEntry::Preset(id) | WellEntry::Action(id) => id,
        }
    }
}

/// A group's own settings, toggles and choices, declared once by its owner.
#[derive(Debug, Clone, Copy)]
pub struct CursorGroupDef {
    pub group: CursorGroup,
    /// `Row::Setting`s naming settings of `[cursors.<group>]`.
    pub settings: &'static [Row],
}

/// What a cursor takes on the photo (`docs/cursors.md`, On the photo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// A press and release that moves less than the drag threshold.
    Click,
    /// A drag, from the press to the release.
    Area,
    /// A drag whose direction counts: a gradient.
    Shape,
    /// The pointer's path while pressed.
    Stroke,
    /// Clicks and drags that build one shape until it is closed: a path.
    Points,
}

/// Where a cursor acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Viewer,
    Browser,
}

/// A tool's cursor: its photo mode's (decision 124), chosen exactly while that photo mode
/// is on, choosing it turning the photo mode on as the photo mode's button does and a press
/// on the photo the photo mode's; or one that runs one of the tool's actions on each click
/// on the photo (decision 161), chosen until another is.
#[derive(Debug, Clone, Copy)]
pub struct ToolCursor {
    /// Its declaration, with no gestures: its photo mode decides what a press does, a
    /// picker's kinds, and an action's cursor takes a click alone.
    pub cursor: CursorDef,
    /// What it does on the photo.
    pub does: CursorDoes,
    /// Whether the photo mode is not built yet, drawn disabled with a tooltip saying it
    /// comes later (decision 107), as an [`End::Mode`]'s `unported`:
    /// `does` then names no photo mode of the tool, and the cursor is in Crop or Geometry.
    /// Never an action's cursor.
    pub unported: bool,
}

/// What a tool's cursor does on the photo ([`ToolCursor::does`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorDoes {
    /// Turns one of the tool's photo modes on ([`ProcessingDefinition::photo_modes`]): a
    /// picker or an Adjust photo mode that reads ([`AdjustDef::reads`]), its cursor in
    /// Pick, or another Adjust photo mode, its cursor in Crop or Geometry.
    Mode(&'static str),
    /// Runs one of the tool's actions, an [`End::Action`]'s id, once on each click on the
    /// photo, as the action's button in the tool's panel runs it: Orientation's turns, its
    /// cursor in Crop or Geometry.
    Action(&'static str),
}

impl CursorDoes {
    /// The photo mode it turns on, if it turns one on.
    pub fn mode(self) -> Option<&'static str> {
        match self {
            CursorDoes::Mode(mode) => Some(mode),
            CursorDoes::Action(_) => None,
        }
    }

    /// The action it runs on a click, if it runs one.
    pub fn action(self) -> Option<&'static str> {
        match self {
            CursorDoes::Mode(_) => None,
            CursorDoes::Action(action) => Some(action),
        }
    }
}

impl ProcessingDefinition {
    /// Whether the tool's cursors hold together (`docs/cursors.md`, The API): each has an
    /// id of its own, turns on one of the tool's photo modes, or names one not built yet
    /// ([`ToolCursor::unported`]), no one-shot picker
    /// ([`Picker::once`]), each with one cursor at most, a picker's and a reading Adjust
    /// photo mode's in Pick and another Adjust photo mode's in Crop or Geometry, or runs one
    /// of the tool's actions, `runnable`, in Crop or Geometry, each with one cursor at most;
    /// each declares no gestures, acts on the Viewer alone and has no amounts.
    pub(super) fn check_cursors(
        &self,
        runnable: &BTreeSet<&'static str>,
    ) -> Result<(), DefinitionError> {
        let mut ids = BTreeSet::new();
        let mut modes = BTreeSet::new();
        let mut actions = BTreeSet::new();
        for ToolCursor {
            cursor,
            does,
            unported,
        } in self.tool.cursors
        {
            if !is_id(cursor.id) {
                return Err(DefinitionError::Id(cursor.id));
            }
            if !ids.insert(cursor.id) {
                return Err(DefinitionError::DuplicateCursor(cursor.id));
            }
            let group = match *does {
                CursorDoes::Mode(mode) => self.mode_group(cursor, mode, *unported)?,
                CursorDoes::Action(action) => {
                    // An action runs as its button does, built or not as the session reports it.
                    if *unported || !runnable.contains(action) {
                        return Err(DefinitionError::CursorAction(cursor.id));
                    }
                    if !actions.insert(action) {
                        return Err(DefinitionError::CursorsOfAction(action));
                    }
                    framing_or_geometry(cursor)
                }
            };
            if let CursorDoes::Mode(mode) = *does
                && !modes.insert(mode)
            {
                return Err(DefinitionError::CursorsOfPicker(mode));
            }
            if cursor.group != group {
                return Err(DefinitionError::CursorGroup(cursor.id));
            }
            if !cursor.gestures.is_empty() {
                return Err(DefinitionError::CursorGestures(cursor.id));
            }
            if cursor.surfaces != [Surface::Viewer] {
                return Err(DefinitionError::CursorSurfaces(cursor.id));
            }
            if !cursor.options.is_empty() {
                return Err(DefinitionError::CursorOptions(cursor.id));
            }
        }
        Ok(())
    }

    /// The group of `cursor`, which turns on the photo mode `mode`, or names one not built
    /// yet where `unported`: Pick for a picker's and a reading Adjust photo mode's, Crop or
    /// Geometry for another's. Refused where the photo mode is declared and marked not
    /// built, or not declared and not marked, and for a one-shot picker.
    fn mode_group(
        &self,
        cursor: &CursorDef,
        mode: &'static str,
        unported: bool,
    ) -> Result<CursorGroup, DefinitionError> {
        // A photo mode not built yet has nothing to declare, its cursor drawn disabled
        // until it is (decision 107); one built, its declaration.
        let declared = self.photo_mode(mode);
        if unported == declared.is_some() {
            return Err(DefinitionError::CursorPicker(cursor.id));
        }
        Ok(match declared {
            // A one-shot picker is never left on, so no cursor is chosen while it is.
            Some(PhotoModeDef::Pick(Picker { once: Some(_), .. })) => {
                return Err(DefinitionError::Once(mode));
            }
            // A mode that reads the photo under the pointer sits beside the pickers
            // (decision 139).
            Some(PhotoModeDef::Pick(_))
            | Some(PhotoModeDef::Adjust(AdjustDef { reads: Some(_), .. })) => CursorGroup::Pick,
            Some(PhotoModeDef::Adjust(AdjustDef { reads: None, .. })) | None => {
                framing_or_geometry(cursor)
            }
        })
    }
}

/// The group a cursor of Crop or Geometry is in: its own where it is one of them, else
/// Geometry, which the check then finds it is not in.
fn framing_or_geometry(cursor: &CursorDef) -> CursorGroup {
    if matches!(cursor.group, CursorGroup::Crop | CursorGroup::Geometry) {
        cursor.group
    } else {
        CursorGroup::Geometry
    }
}

impl ProcessingDefinition {
    /// Whether the tool's well items hold together (decision 161): each in Crop or Geometry,
    /// where the tool has a cursor whose options it is, naming a preset row or an action the
    /// tool has, `runnable` being its actions, an action drawn with an icon of each of two
    /// states, and no entry twice.
    pub(super) fn check_well(
        &self,
        runnable: &BTreeSet<&'static str>,
    ) -> Result<(), DefinitionError> {
        for (i, item) in self.tool.well.iter().enumerate() {
            let name = item.entry.name();
            if !matches!(item.group, CursorGroup::Crop | CursorGroup::Geometry) {
                return Err(DefinitionError::WellGroup(name));
            }
            if !(self.tool.cursors.iter()).any(|own| own.cursor.group == item.group) {
                return Err(DefinitionError::WellCursor(name));
            }
            match item.entry {
                WellEntry::Preset(id) => {
                    if !self.preset_rows.iter().any(|row| row.id == id) {
                        return Err(DefinitionError::UnknownWellPreset(id));
                    }
                }
                WellEntry::Action(id) => {
                    if !runnable.contains(id) {
                        return Err(DefinitionError::UnknownWellAction(id));
                    }
                    // One face runs from a cursor of its own.
                    let two = (self.action_ends())
                        .any(|end| end.id == id && matches!(end.face, Face::Either(..)));
                    if !two {
                        return Err(DefinitionError::WellActionFace(id));
                    }
                }
            }
            if self.tool.well[..i]
                .iter()
                .any(|other| other.entry == item.entry)
            {
                return Err(DefinitionError::DuplicateWellItem(name));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
