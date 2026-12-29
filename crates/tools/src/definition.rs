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

//! A tool's definition (decision 28, `docs/gui.md`, Tool panels from definitions):
//! static data the app draws a panel from and MCP describes. Controls, what an edit
//! stores, are kept apart from rows, how a tab shows them, so validation, edits and MCP
//! read the controls without walking the panel.
//!
//! The rows are darktable's page as darktable has it (decision 29): its tabs, its section
//! labels and collapsible sections as [`Row::Group`]s, plain and collapsible (decision 100),
//! the rows it shows only in some modes as [`Row::When`], the rows it draws outside its notebook in [`ToolDefinition::before`] and
//! [`ToolDefinition::after`], every option of a choice, those not ported marked, its own
//! settings, which no edit stores, as [`Row::Setting`], and its buttons,
//! actions no edit stores either, as a [`Row::Line`]'s [`End::Action`]s. Which rows show
//! and which options can be chosen is the panel's, from the values, so the edit and the
//! render never depend on it.
//!
//! Two kinds of row store nothing (decision 2): a preset row, whose options each write
//! several controls ([`PresetRow`]), and a lossless view's coordinate, a second view of
//! some stored controls ([`View`]), shown by a [`Row::Slider`] that names it.
//!
//! A tool's colour pickers (decision 79) are declared apart from the rows too
//! ([`Picker`]), and each shown in one place: a slider's end item ([`End::Picker`]), a
//! line's ([`Row::Line`]), a reference row ([`Row::Reference`]), or an option of a preset
//! row that turns it on ([`PresetRow::pickers`]).

mod consistent;
mod control;
mod cursor;
mod error;
mod menus;
mod preset;
mod row;
mod setting_row;
mod shortcut;
mod temperature_scale;
mod tool;
mod widget;

pub(crate) use consistent::{Placed, hidden_setting, is_id, shows_setting};
pub use control::{
    Control, ControlKind, Curve, MAX_POINTS, MIN_GAP, MIN_POINTS, Range, Slider, Unit, points_hold,
    slider_step,
};
pub use cursor::{
    CursorDef, CursorDoes, CursorGroup, CursorGroupDef, Gesture, Surface, ToolCursor, WellEntry,
    WellItem,
};
pub use error::{ControlError, DefinitionError};
pub use menus::{
    MOST_IN_SUBMENU, MOST_ON_TOOLBAR, MenuEntry, MenuItem, Place, Section, ToolbarItem,
    check_menus, check_section, check_toolbar,
};
pub use preset::{
    Coordinate, Listed, ListedLabel, PickerKind, PresetLayout, PresetRow, Space, Typed, View,
};
pub use row::{
    ActionEnd, ButtonIcon, ComputeEnd, Computed, ComputedRead, Cut, End, Face, Fact, FactEnd,
    FieldRow, Group, GroupKind, LineStart, ModeEnd, ReadoutDef, Row, Tab, ViewEnd,
};
pub use setting_row::{
    Field, FieldList, FieldOf, Fields, Separator, SettingRow, SettingWords, Word,
};
pub use shortcut::ShortcutDef;
pub use temperature_scale::TemperatureScale;
pub use tool::{
    AUTO_ADJUST, ActionRef, AdjustDef, AutoAdjust, Excluded, Followed, HandBack, Lives, OpensIn,
    OperationReadout, PhotoModeDef, Picker, ProcessingDefinition, Published, Reset, Rewrite,
    SHOW_AS_SLIDERS, ShowAsTab, ToolDefinition,
};
pub use widget::{ChoiceStyle, NodeChannel, Track, Widget};
