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

//! What a value or a definition can get wrong.

use apertrust_base::wire::Id;
use serde::{Deserialize, Serialize};

use super::{MAX_POINTS, MIN_GAP, MIN_POINTS, MOST_IN_SUBMENU, MOST_ON_TOOLBAR, Place, Widget};

/// A value a control cannot take.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ControlError {
    #[error("{control} takes {expected}")]
    WrongKind {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        expected: Id,
    },
    #[error("{control} is {value}, outside {min} to {max}")]
    OutOfRange {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("{control} has no option {option}")]
    NoOption {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        option: String,
    },
    #[error(
        "{control} takes {MIN_POINTS} to {MAX_POINTS} points, its ends among them, left to right, {MIN_GAP} apart"
    )]
    Points {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
    },
    /// A text of more bytes than its control takes (decision 169).
    #[error("{control} takes at most {max_bytes} bytes, not {bytes}")]
    TooLong {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        bytes: usize,
        max_bytes: usize,
    },
    #[error("{control}: cannot read {text:?}")]
    Invalid {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        text: String,
    },
    #[error("{control}: {option} is not ported yet")]
    Unported {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        option: Id,
    },
    #[error("{control} is not ported yet: it takes only its default")]
    NotPorted {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
    },
}

/// What is wrong with a definition.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum DefinitionError {
    #[error("{0:?} is not a snake_case id")]
    Id(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a tool's version starts at 1")]
    Version,
    #[error("two controls are called {0}")]
    DuplicateControl(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0}: its range, step and default do not hold together")]
    Range(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0}: its slider's soft or hard range is not in order inside its range")]
    SoftRange(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0}: its chroma track follows no hue of the tool's in degrees")]
    TrackHue(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "{0}: its options are missing, repeated or not snake_case, or its default is none of them"
    )]
    Options(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0}: an option marked unported is none of its options, or is its default")]
    Unported(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "{0}: its default points are not {MIN_POINTS} to {MAX_POINTS}, left to right, {MIN_GAP} apart"
    )]
    Points(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0}: only a number has a unit")]
    Unit(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a tool has one untitled tab, or every tab titled, each once")]
    Tabs,
    #[error("rows follow the tab {0}, which the tool lacks or leaves untitled, or they are none")]
    TabCondition(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("rows follow the view {0}, outside a tab that offers Show as")]
    ViewCondition(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a row shows {0}, which the tool lacks")]
    UnknownControl(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "{control} is in {rows} rows; each control is in exactly one, or in one per mode, no two shown at once, or only in the rows of a view covering it, besides one equalizer's at most"
    )]
    Rows {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        rows: usize,
    },
    #[error("{0} is in a row that cannot show its kind")]
    Row(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0} has options not ported, which only a list draws disabled")]
    Segmented(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two groups, or a group and a line of pickers' label, are called {0}")]
    DuplicateGroup(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the group {0} is inside a group it cannot be in: only a plain group sits inside another group, a collapsible or options one"
    )]
    GroupInGroup(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A row after an options group in its tab that is no options group (decision 100),
    /// named by its id: the first row that breaks it, a group's by its id, another row's by
    /// the control or setting it shows, or `row`.
    #[error("{0} follows an options group, which come last in a tab")]
    OptionsNotLast(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// An options group in a utility, which has none yet (decision 100).
    #[error("the options group {0} is in a utility, which declares none")]
    UtilityOptions(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the plain group {0} has no rows")]
    EmptyGroup(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A group's end items that cannot be there (decision 100): any on a plain group, whose
    /// title is no button, or one on a collapsible or options group other than a compute, a
    /// view or a one-shot picker, the only ends a group's header draws.
    #[error(
        "the group {0} has end items it cannot have: a compute, a view or a one-shot picker on a processing tool's collapsible or options group only"
    )]
    GroupEnd(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two settings are called {0}")]
    DuplicateSetting(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two actions are called {0}")]
    DuplicateAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// `tabs` is the tool's tabs' action, `tool-<tool>-tabs` (decision 98), and
    /// `auto_adjust` its wand's (decision 143), so no action end item may take either.
    #[error("{0} is reserved for one of the tool's own actions")]
    ReservedAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A tab named for Show as that cannot show two views: it has no band graph row, or
    /// more than one, or a control of the graph has no slider on the tab, or the tool has
    /// no tab strip.
    #[error(
        "the tab {0} cannot offer Show as: it needs a tab strip, one band graph row, and a slider on the tab for each control the graph names"
    )]
    ShowAs(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the action {0} is called as a control is; one availability rule takes either's id")]
    ActionIsControl(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the action {0}'s menu is no icon button's, or holds fewer than 2 or more than {MOST_IN_SUBMENU} actions"
    )]
    ActionMenu(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the tool publishes {0} twice")]
    DuplicatePublished(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the warning {0} is at the end of a row other than a slider's")]
    WarningPlace(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two warnings are called {0}")]
    DuplicateWarning(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two View end items are called {0}")]
    DuplicateViewEnd(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two computed values are called {0}")]
    DuplicateComputed(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "rows follow {0}: not a choice or a toggle of the tool, no value or one it cannot hold, or among those rows"
    )]
    Condition(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "rows follow {0} where none of its rows is sure to show: on their tab, outside its group or outside its modes; on another tab, in a group or a mode"
    )]
    Hidden(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0}: rows following it, with no row")]
    Empty(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "rows follow the setting {0}: not a choice setting of the tool, no option or one it lacks, among those rows, or rows holding a control"
    )]
    SettingCondition(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a preset row is called {0}, as a control or another preset row is")]
    DuplicatePreset(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the preset row {0}: its options are missing, with none listed, repeated or not snake_case"
    )]
    PresetOptions(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the preset row {0} writes no control, one twice or one the tool lacks")]
    PresetControls(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a row shows the preset row {0}, which the tool lacks")]
    UnknownPreset(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the preset row {0} is segmented; only a list draws Custom and options disabled")]
    SegmentedPreset(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the preset row {preset} is in {rows} rows; each is in one at most")]
    PresetRows {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        preset: Id,
        rows: usize,
    },
    #[error("two views are called {0}")]
    DuplicateView(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the view {0} covers no control, one twice, one the tool lacks or one that is no number"
    )]
    ViewControls(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the view {0} has no coordinate, or more than the controls it covers")]
    ViewCoordinates(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a coordinate is called {0}, as a control, a preset row or another coordinate is")]
    DuplicateCoordinate(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the coordinate {coordinate} is in {rows} rows; each is in one at most")]
    CoordinateRows {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        coordinate: Id,
        rows: usize,
    },
    #[error("two photo modes are called {0}, pickers or Adjust photo modes")]
    DuplicatePhotoMode(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the photo mode {0} reads, so its click is its place: Click alone, and no secondary gesture"
    )]
    ReadingGestures(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the photo mode {0} takes the scroll, so it reads: a scroll acts on its reading")]
    ScrollReads(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the picker {0} writes a control the tool lacks, or one twice")]
    PickerWrites(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the picker {0} reads a setting the tool lacks, or one twice")]
    PickerSettings(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the reference row's picker {0} writes controls; a reference's picker only measures")]
    ReferenceWrites(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the reference row's picker {0} keeps neither an L nor an L, h and c")]
    ReferenceValues(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "a pick warnings row names {0}: no picker of the tool that writes controls, or one twice"
    )]
    PickWarnings(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the picker {0}'s words follow no choice setting of the tool")]
    WordsBy(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the one-shot picker {0}: on no line's end, its face an icon of each of two states, or with a cursor"
    )]
    Once(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a row shows the picker {0}, which the tool lacks")]
    UnknownPicker(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a line holds no end item but a warning line's, or a warning line no warning")]
    EmptyLine,
    #[error("a line whose end items are spread holds pickers only, none of them one-shot")]
    SpreadLine,
    #[error(
        "the row {0} has end items not drawn there yet: a choice and a setting take none, a slider's is a picker, a warning, a mode or a view, and a view is a line's, a slider's or a group's"
    )]
    EndNotDrawn(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the readout {0}: a line with a label too, no texts, an id named twice or not snake_case, or of no reading Adjust photo mode of its tool's or with no dash"
    )]
    Readout(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// The tool's auto adjust picks with a picker it does not declare (decision 143).
    #[error("the auto adjust picks with {0}, none of the tool's pickers")]
    AutoAdjustPicker(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// The tool's auto adjust computes with no readout of the tool's to read it from
    /// (decision 147).
    #[error("the auto adjust computes {0}, but the tool declares no readout")]
    AutoAdjustCompute(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// An auto adjust excluding a tool that is no other tool's id or named twice, or a tool
    /// with no auto adjust excluding one (decision 143).
    #[error("its auto adjust cannot exclude {0}")]
    AutoAdjustExcludes(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A hand-back whose control, option or reason is no snake_case id (decision 143), by
    /// the tool it hands back to.
    #[error("its auto adjust cannot hand back to {0}")]
    AutoAdjustHandBack(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the picker {picker} is in {rows} places, rows and preset options; each is in exactly one"
    )]
    PickerRows {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        picker: Id,
        rows: usize,
    },
    #[error(
        "the preset row {0}: an option turning a picker on is none of its options, is named twice, or names a picker the tool lacks"
    )]
    PresetPickers(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A preset row's layout names an option the row lacks, or a place for the photo's
    /// listed options where it lists none.
    #[error("preset row {0} lays its list out with an option it lacks")]
    PresetLayout(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a context menu item names {0}, none of the tool's actions")]
    UnknownMenuAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the context menu item {0} is listed twice in its place")]
    DuplicateMenuItem(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("more items in the {0:?} menu than one tool may add there")]
    MenuItems(Place),
    #[error("the context menu's submenu {0} holds no action, or more than {MOST_IN_SUBMENU}")]
    SubmenuItems(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the context menu item {0} is in a section of the app's: a tool's are from EDIT up to LAYOUT"
    )]
    MenuSection(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the context menu item {0} comes before Reset: a tool's in EDIT take order 200 or more"
    )]
    MenuOrder(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a toolbar or header item names {0:?}, an empty action or one the tool lacks")]
    UnknownToolbarAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the toolbar or header item {0} is offered twice")]
    DuplicateToolbarItem(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the toolbar or header item {0} names no icon, which only a toolbar icon action leaves to its button"
    )]
    ToolbarIcon(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("more than {MOST_ON_TOOLBAR} toolbar items on a processing tool")]
    ToolbarItems,
    #[error("a default shortcut names {0:?}, none of the tool's actions or a menu's button")]
    UnknownShortcutAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the default shortcut of {0} has no key")]
    ShortcutKey(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two cursors are called {0}")]
    DuplicateCursor(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the cursor {0} names no photo mode of the tool, a picker or an Adjust one")]
    CursorPicker(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two cursors turn on the photo mode {0}; a photo mode has one cursor at most")]
    CursorsOfPicker(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the cursor {0} runs none of the tool's actions, or is marked not built")]
    CursorAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two cursors run the action {0}; an action has one cursor at most")]
    CursorsOfAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the cursor {0} is in another group than its photo mode's or its action's: Pick for a picker's or an Adjust photo mode's that reads, Crop or Geometry for another Adjust photo mode's and an action's"
    )]
    CursorGroup(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the cursor {0} declares gestures, which its photo mode decides")]
    CursorGestures(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the cursor {0} acts somewhere other than the Viewer alone")]
    CursorSurfaces(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the cursor {0} has amounts, which a photo mode's cursor has none of")]
    CursorOptions(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a well item names the preset row {0}, which the tool lacks")]
    UnknownWellPreset(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a well item names {0}, none of the tool's actions")]
    UnknownWellAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the well item {0} is listed twice")]
    DuplicateWellItem(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the well item {0} is in a group other than Crop or Geometry, the two that take items")]
    WellGroup(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the well item {0} is in a group where its tool has no cursor, whose option it is")]
    WellCursor(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the well item {0} names an action with one face, which runs from a cursor of its own")]
    WellActionFace(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "a utility declares cursors or well items, which a utility has none of until the Colour readout's"
    )]
    UtilityCursors,
    #[error("a utility declares default shortcuts, which only a processing tool's actions have")]
    UtilityShortcuts,
    #[error(
        "a utility's row edits, by {0}: a utility holds settings, labels, groups and custom rows naming no control"
    )]
    Edits(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a custom row shows {0:?}, the other kind of tool's widget")]
    Widget(Widget),
    #[error(
        "a utility's action row {0}: its rows name no action until they are bound to the registry"
    )]
    UtilityAction(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("a utility's ↺ is a registry action's, its own or none, never a processing tool's")]
    UtilityHeader,
    #[error(
        "the fields row {0}: not two or three fields, the first with no separator before it, each once, a utility's number settings kept under keys or a processing tool's number controls or worked values"
    )]
    Fields(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the fact {0} is a utility's read-only row, never a processing tool's")]
    Fact(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("two facts are called {0}")]
    DuplicateFact(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the field {0} is a utility's, never a processing tool's")]
    FieldRow(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0:?} is no key of dotted snake_case parts")]
    Key(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the setting {0}'s words name not each of its options")]
    SettingWords(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the setting {0} names a key or words of its own, which only a utility's do")]
    ToolSettingKey(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "{0} is titled but is no group of the utility's page, or opens at first but is no collapsible group of it"
    )]
    UnknownTitle(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{0} is given more than one title")]
    DuplicateTitle(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the group {0} opens at first, but has no rows, so it is drawn closed")]
    OpensEmpty(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the followed control {0}: the tool lacks it, it is listed twice, or its fallback is no option of a choice"
    )]
    Followed(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the tool follows its own action {0}, whose writes are the action's own")]
    FollowsItself(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the kept control {0}: the tool lacks it, it is listed twice, or it has a row")]
    Kept(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the mapping row of {0}: the tool lacks the control, or its transfer does not fit the control's kind or options"
    )]
    Mapping(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error(
        "the end item {0} turns on no Adjust photo mode of the tool, or computes from no readout of the tool: it must be unported"
    )]
    EndNotBuilt(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("the compute {0} is drawn with an icon of each of two states, an action's face alone")]
    EitherCompute(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A main control (decision 152) that no row of the tool's page shows: no control,
    /// preset row or coordinate of a row, no group or line's label, and no widget.
    #[error("the main control {0} is no control, group or widget of the tool's page")]
    MainControlUnknown(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A main control that is an options group, or shows only inside one, which never
    /// shows first (decision 152, rule 8).
    #[error("the main control {0} is an options group or only inside one, never shown first")]
    MainControlOptions(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// Main controls that leave out the tool's Method row, which is always one (decision
    /// 152, rule 7).
    #[error("the main controls leave out the Method row, which is always one")]
    MainControlsMethod,
}
