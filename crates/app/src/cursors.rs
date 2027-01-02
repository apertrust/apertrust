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

//! The cursors in the app (decision 104; `docs/cursors.md`): the cursor that decides what a
//! press on the photo does, one chosen at a time.
//!
//! - **The registry** ([`registry`]), made once as the app starts: the app's own cursors,
//!   Select ([`AppCursors`], a [`CursorOwner`]), and every tool's cursor
//!   (`ToolDefinition::cursors`), a picker's or an Adjust photo mode's, or one that runs an
//!   action on a click, in the well's groups and their order, with each group's settings.
//! - **The mode** ([`Mode`]): the cursor chosen, Select at every start and never saved;
//!   each group's active cursor, the one its face shows, kept for the run; A held,
//!   darktable's force-pan, a drag panning while it is down. A photo mode's cursor is its
//!   photo mode's second door (decision 124): choosing it asks for its photo mode on ([`Mode::asked_mode`]), which
//!   the app sends as the photo mode's button's `On` does. The mode follows the photo mode
//!   on, as the `PhotoMode` fact shows it ([`Mode::follow`]): one with a cursor, whichever
//!   door turned it on, chooses that cursor, and its turning off chooses Select, or keeps
//!   the cursor the person chose; screen readers hear it turn on and off, with the reason
//!   where the person did not ask ([`turned_words`]).
//! - **The well's words** ([`Well`]): each group's cursors with their names, keys, what
//!   they do and why one cannot act now, which the Toolbar draws as `CursorWell`.
//!
//! On the photo, Select's drag and A held's pan as the built drag does (`docs/gui.md`, Panning), which
//! the Viewer keeps, a picker on takes every press, from either door (`pickers.rs`), and an
//! action's cursor runs its action on each click, its drag panning ([`on_photo`]).
//! The engine never hears of cursors: a cursor sends commands its owner already sends.

use std::collections::{BTreeMap, BTreeSet};

use apertrust_engine::session::{
    Command, ControlValue, PhotoModeKind, PhotoModeRef, ToolState, Values,
};
use apertrust_tools::{
    CursorDef, CursorGroup, CursorGroupDef, Gesture, ProcessingDefinition, ProcessingTool, Row,
    Surface,
};
use apertrust_ui::components::{
    CursorWell, CursorWellAction, WellCursor, WellGroup, WellOption, WellSetting,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Icon, Translator};
use eframe::egui::{self, Pos2};

use crate::actions::{Keymap, PLATFORMS, Shortcut, conflict};
use crate::settings::ToolSettings;
use crate::{photo_modes, pickers};

/// Who a cursor belongs to: the app, or a tool, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Owner {
    App,
    Tool(&'static str),
}

/// A cursor, by its owner and its id among the owner's cursors, as `CursorDef::id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cursor {
    pub owner: Owner,
    pub id: &'static str,
}

impl Cursor {
    /// Select, the default: a click selects a mark, a drag moves it, and a drag that
    /// starts on empty photo pans a zoomed photo.
    pub const SELECT: Cursor = Cursor {
        owner: Owner::App,
        id: "select",
    };
}

/// What a cursor's readiness reads of the app this frame.
pub struct Context<'a> {
    /// Why no pick can be made on the photo now, in the interface's words: the photo
    /// still opening, or open for viewing only; None where picks are taken.
    pub why: Option<&'a str>,
    /// The tool the session reports hidden from the view (`Command::Hide`, for H's
    /// planned peek), whose picks wait for it.
    pub hidden: Option<&'static str>,
    /// The pickers and the cursors' actions their tools refuse on the values shown, as the
    /// session reports them, each by its tool and id with why in the interface's words:
    /// White Balance's picker while Colour Calibration sets the light (decision 27).
    pub refused: &'a [(&'static str, &'static str, String)],
    /// The tools' settings as the app keeps them, which a picker's readiness reads.
    pub settings: &'a ToolSettings,
    /// The photo open, which a reference measured on it names as this photo.
    pub photo: Option<&'a std::path::Path>,
    pub words: &'a Translator,
    /// The platform, which says Cmd or Ctrl in a cursor's words ([`tool_how`]).
    pub os: egui::os::OperatingSystem,
}

/// What every owner of cursors but a tool implements (`docs/cursors.md`, The API); a tool's
/// photo modes' cursors share one built-in owner ([`ready`], [`Mode::asked_mode`]).
pub trait CursorOwner: Sync {
    fn cursors(&self) -> &'static [CursorDef];
    /// The settings of the groups it owns, declared once.
    fn groups(&self) -> &'static [CursorGroupDef] {
        &[]
    }
    /// Whether a press with `cursor` can act now, or why not, in the interface's words.
    fn ready(&self, cursor: &str, cx: &Context) -> Result<(), String>;
}

/// The app's own cursor: Select, whose drag off a mark is the built pan the Viewer keeps
/// (`docs/gui.md`, Panning).
pub struct AppCursors;

/// Select: Esc, where nothing focused keeps it.
const SELECT: CursorDef = CursorDef {
    id: "select",
    group: CursorGroup::Select,
    icon: "select",
    key: Some("Esc"),
    order: 100,
    gestures: &[Gesture::Click, Gesture::Area],
    surfaces: &[Surface::Viewer],
    options: &[],
};

impl CursorOwner for AppCursors {
    fn cursors(&self) -> &'static [CursorDef] {
        &[SELECT]
    }

    fn ready(&self, _cursor: &str, _cx: &Context) -> Result<(), String> {
        Ok(())
    }
}

/// One cursor of the registry: whose it is, its declaration, and for a tool's, the photo
/// mode it turns on, a picker or an Adjust photo mode, or the action it runs on a click.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub cursor: Cursor,
    pub def: &'static CursorDef,
    pub mode: Option<&'static str>,
    pub action: Option<&'static str>,
    /// Whether its photo mode is not built yet, so it is drawn disabled and never chosen
    /// ([`ready`]).
    pub unported: bool,
}

/// One group of the well and its cursors in their order. Its settings join it with the
/// first group that has some, Copy and apply's.
#[derive(Debug)]
pub struct Group {
    pub group: CursorGroup,
    pub cursors: Vec<Entry>,
}

/// Every owner's cursors, by group in the well's order, then by `order`; a group no owner
/// fills is not there. The owners' group settings are checked, none declared twice.
#[derive(Debug)]
pub struct Registry {
    groups: Vec<Group>,
}

/// Why the registry refused what its owners declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// One owner's id twice.
    Duplicate(Cursor),
    /// A key on two cursors.
    Key(&'static str),
    /// A group's settings declared twice.
    Settings(CursorGroup),
}

impl Registry {
    /// The registry of `owners`' cursors and `tools`' cursors.
    pub fn new(
        owners: &[&dyn CursorOwner],
        tools: &[&dyn ProcessingTool],
    ) -> Result<Registry, RegistryError> {
        let mut entries: Vec<Entry> = Vec::new();
        let mut settings = BTreeSet::new();
        for owner in owners {
            for def in owner.cursors() {
                let cursor = Cursor {
                    owner: Owner::App,
                    id: def.id,
                };
                entries.push(Entry {
                    cursor,
                    def,
                    mode: None,
                    action: None,
                    unported: false,
                });
            }
            for declared in owner.groups() {
                if !settings.insert(declared.group) {
                    return Err(RegistryError::Settings(declared.group));
                }
            }
        }
        for tool in tools {
            let definition = &tool.definition().tool;
            for found in definition.cursors {
                let cursor = Cursor {
                    owner: Owner::Tool(definition.id),
                    id: found.cursor.id,
                };
                entries.push(Entry {
                    cursor,
                    def: &found.cursor,
                    mode: found.does.mode(),
                    action: found.does.action(),
                    unported: found.unported,
                });
            }
        }
        for (i, entry) in entries.iter().enumerate() {
            let before = &entries[..i];
            if before.iter().any(|e| e.cursor == entry.cursor) {
                return Err(RegistryError::Duplicate(entry.cursor));
            }
            if let Some(key) = entry.def.key
                && before
                    .iter()
                    .filter_map(|e| e.def.key)
                    .any(|taken| one_press(key, taken))
            {
                return Err(RegistryError::Key(key));
            }
        }
        entries.sort_by_key(|e| (e.def.group, e.def.order));
        let mut groups: Vec<Group> = Vec::new();
        for entry in entries {
            match groups.last_mut() {
                Some(last) if last.group == entry.def.group => last.cursors.push(entry),
                _ => groups.push(Group {
                    group: entry.def.group,
                    cursors: vec![entry],
                }),
            }
        }
        Ok(Registry { groups })
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// `cursor`'s entry, if the registry has it.
    pub fn entry(&self, cursor: Cursor) -> Option<&Entry> {
        (self.groups.iter())
            .flat_map(|g| &g.cursors)
            .find(|e| e.cursor == cursor)
    }

    /// Every cursor, in the well's order.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.groups.iter().flat_map(|g| &g.cursors)
    }
}

/// Whether the keys `a` and `b`, as the cursors declare them, are one press on any
/// platform ([`conflict`]); one the app cannot read is compared as text.
fn one_press(a: &str, b: &str) -> bool {
    match (Shortcut::parse(a), Shortcut::parse(b)) {
        (Some(a), Some(b)) => PLATFORMS.iter().any(|&os| conflict(a, b, os)),
        _ => a == b,
    }
}

/// The built-in registry: the app's cursors and the built-in tools', made once.
pub fn registry() -> &'static Registry {
    static MADE: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        Registry::new(&[&AppCursors], apertrust_tools::TOOLS)
            .expect("the built-in cursors hold together")
    })
}

/// The cursor mode, the app's state for the run (`docs/cursors.md`, A cursor).
#[derive(Debug, Clone)]
pub struct Mode {
    chosen: Cursor,
    /// Each group's active cursor, the one its face shows; a group's first at start.
    active: BTreeMap<CursorGroup, Cursor>,
    /// Whether A is held, darktable's force-pan: a drag pans while it is down.
    pan_held: bool,
    /// The photo mode's cursor the person chose since [`Mode::asked_mode`] last looked,
    /// whose photo mode the app turns on: the cursor itself is chosen once it is on.
    turn_on: Option<Cursor>,
    /// The photo mode on as the well last followed it.
    following: Option<Following>,
    /// Why the photo mode on is to turn off, as the app knows from each command it sent
    /// that may end it, by that command's number: each until the session's answer to it
    /// shows the photo mode still on ([`Mode::answered`]). The turn says the reason of the
    /// command whose answer shows it ([`Mode::follow`]).
    ending: BTreeMap<u64, Ended>,
    /// Whether the person chose a cursor since [`Mode::ends`] last looked.
    chose: bool,
    /// What screen readers last heard of a photo mode turning on or off.
    turned: String,
}

/// A photo mode on as the well follows it: its cursor, if it has one, and the open of the
/// photo it was turned on for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Following {
    pub mode: PhotoModeRef,
    pub cursor: Option<Cursor>,
    pub open: Option<u64>,
}

/// A photo mode turning on or off, as the well follows it ([`Mode::follow`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned {
    /// The photo mode on now.
    pub on: Option<PhotoModeRef>,
    /// The photo mode on before, and why it turned off, where the app knows.
    pub off: Option<(Following, Option<Ended>)>,
}

/// Why a photo mode turned off, as the app knows it from what it sent (`docs/cursors.md`,
/// Keyboard and screen readers). Another photo, a photo closed and a tool turned off, which
/// end a picker alone, are read from the mirror as it turns off ([`turned_words`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The person asked: Esc, another cursor, its button or its face pressed again.
    Asked,
    /// One of its tool's controls changed.
    Control { tool: String, control: String },
    /// A tool changed otherwise: its own reset, a preset or several of its controls set
    /// together, or another tool's control.
    Tool(String),
    /// Its tool's section closed in the Tools panel.
    Closed(String),
    /// Undo, Redo, a move through the history or a rewrite of it.
    History,
    /// The reference it picks toward cleared, as Exposure's Clear Reference does.
    ReferenceCleared,
    /// The whole edit reset.
    Reset,
    /// A style applied, by its name, or a copied edit (`None`).
    Applied(Option<String>),
    /// A style cleared, by its name.
    Cleared(String),
}

/// Why `command`, sent while a picker of `tool` is on, turns it off in the session, where
/// it does: a change of `tool`, a move through the history or the edit's reset.
#[deny(
    clippy::wildcard_enum_match_arm,
    reason = "each command classified by name (decision 119)"
)]
pub fn ending_of(command: &Command, tool: &str) -> Option<Ended> {
    match command {
        Command::SetControl {
            tool: t, control, ..
        }
        | Command::ResetControl { tool: t, control }
        | Command::Keep {
            tool: t, control, ..
        } if t == tool => Some(Ended::Control {
            tool: t.clone(),
            control: control.clone(),
        }),
        Command::ResetTool { tool: t }
        | Command::SetControls { tool: t, .. }
        | Command::Compute { tool: t, .. }
        | Command::ApplyPreset { tool: t, .. }
        | Command::SetTool { tool: t, .. }
            if t == tool =>
        {
            Some(Ended::Tool(t.clone()))
        }
        Command::Undo
        | Command::Redo
        | Command::GoTo { .. }
        | Command::Compress { .. }
        | Command::Truncate { .. }
        | Command::DiscardHistory => Some(Ended::History),
        Command::Reset => Some(Ended::Reset),
        Command::Step { commands, .. } => commands.iter().find_map(|c| ending_of(c, tool)),
        // Another tool's change.
        Command::SetControl { .. }
        | Command::ResetControl { .. }
        | Command::Keep { .. }
        | Command::ResetTool { .. }
        | Command::SetControls { .. }
        | Command::Compute { .. }
        | Command::ApplyPreset { .. }
        | Command::SetTool { .. } => None,
        Command::Open(_)
        | Command::Close
        | Command::Resize { .. }
        | Command::View(_)
        | Command::Enable { .. }
        | Command::CancelGesture { .. }
        | Command::Set { .. }
        | Command::Rate { .. }
        | Command::SetMetadata { .. }
        | Command::RenameCopy { .. }
        | Command::ApplyStyle { .. }
        | Command::ApplyEdit { .. }
        | Command::ClearStyle { .. }
        | Command::UndoBatch { .. }
        | Command::Hide { .. }
        | Command::ShowView(_)
        | Command::RetrySave
        | Command::FreeMemory
        | Command::Scopes(_)
        | Command::Readouts(_)
        | Command::WarpInterpolator(_)
        | Command::LowerSlowDrags(_)
        | Command::MoveGeometryDrags(_)
        | Command::ToneMapper(_)
        | Command::PhotoMode(_)
        | Command::AutoAdjust { .. }
        | Command::CancelJob { .. }
        | Command::RetryJob { .. }
        | Command::Export { .. }
        | Command::PreviewExport { .. }
        | Command::Summarise { .. }
        | Command::TextChoices { .. }
        | Command::DownloadUpdate { .. }
        | Command::Library(_)
        | Command::Selection(_)
        | Command::Cache(_)
        | Command::Test(_) => None,
    }
}

/// Why `command`, about to be sent while the Adjust photo mode of `own` is on, ends it
/// first (`docs/cursors.md`, Adjust photo modes): a write of another tool, a control's
/// value, several at once, a reset, a preset or its rocker, from the Tools panel, a key or
/// a menu, or of the whole edit, its reset, a style applied or cleared or a copied edit applied, as
/// darktable's module losing focus says the person started on something else, or its own
/// tool's reset, which starts it over. Its own tool's controls, a control's reset among
/// them, keep it on, and so do the history's moves; the engine's follow writes are never
/// sent.
#[deny(
    clippy::wildcard_enum_match_arm,
    reason = "each command classified by name (decision 119)"
)]
pub fn left_by(command: &Command, own: &str) -> Option<Ended> {
    match command {
        Command::SetControl { tool, .. }
        | Command::SetControls { tool, .. }
        | Command::Compute { tool, .. }
        | Command::ResetControl { tool, .. }
        | Command::SetTool { tool, .. }
        | Command::Enable { tool, .. }
        | Command::Keep { tool, .. }
        | Command::ApplyPreset { tool, .. } => (tool != own).then(|| Ended::Tool(tool.clone())),
        // A tool's reset starts it over, its own included: nothing is left to adjust.
        Command::ResetTool { tool } => Some(Ended::Tool(tool.clone())),
        Command::Step { commands, .. } => commands.iter().find_map(|c| left_by(c, own)),
        Command::Reset => Some(Ended::Reset),
        Command::ApplyStyle { name, .. } => Some(Ended::Applied(Some(name.clone()))),
        Command::ApplyEdit { .. } => Some(Ended::Applied(None)),
        Command::ClearStyle { name, .. } => Some(Ended::Cleared(name.clone())),
        Command::CancelGesture { .. }
        | Command::Undo
        | Command::Redo
        | Command::GoTo { .. }
        | Command::Compress { .. }
        | Command::Truncate { .. }
        | Command::DiscardHistory
        | Command::Open(_)
        | Command::Close
        | Command::Resize { .. }
        | Command::View(_)
        | Command::FreeMemory
        | Command::Set { .. }
        | Command::Rate { .. }
        | Command::SetMetadata { .. }
        | Command::RenameCopy { .. }
        | Command::UndoBatch { .. }
        | Command::Hide { .. }
        | Command::ShowView(_)
        | Command::RetrySave
        | Command::Scopes(_)
        | Command::Readouts(_)
        | Command::WarpInterpolator(_)
        | Command::LowerSlowDrags(_)
        | Command::MoveGeometryDrags(_)
        | Command::ToneMapper(_)
        | Command::PhotoMode(_)
        | Command::AutoAdjust { .. }
        | Command::CancelJob { .. }
        | Command::RetryJob { .. }
        | Command::Export { .. }
        | Command::PreviewExport { .. }
        | Command::Summarise { .. }
        | Command::TextChoices { .. }
        | Command::DownloadUpdate { .. }
        | Command::Library(_)
        | Command::Selection(_)
        | Command::Cache(_)
        | Command::Test(_) => None,
    }
}

/// Why `change` of the Tools panel's, made while `active` is on, turns a tool's picker off
/// before it is made (`docs/pickers.md`, Turning off): Apertrust has no focused tool, so
/// darktable's module losing focus is another tool's control changing, or the picker's own
/// tool's section closing ([`closed`]), `open` saying whether a tool's section is open as
/// it is toggled. The Colour picker's stays on as built.
pub fn ended_by(
    change: &crate::tool_panel::Change,
    active: Option<PhotoModeRef>,
    open: impl Fn(&str) -> bool,
) -> Option<Ended> {
    let Some(PhotoModeRef::Tool { tool: on, .. }) = active else {
        return None;
    };
    match change {
        crate::tool_panel::Change::Toggle { tool, .. } if open(tool) => closed(tool, active),
        change => changed_by(change)
            .filter(|tool| *tool != on)
            .map(|tool| Ended::Tool(tool.to_owned())),
    }
}

/// Why `settings`, sent for `tool`'s pickers while `active` is on, turn it off in the
/// session, where they do: the picker on no longer ready with them, as Exposure's toward a
/// reference that Clear Reference clears (`docs/pickers.md`, Declaring pickers).
pub fn cleared_by(
    tools: &[&dyn ProcessingTool],
    tool: &str,
    settings: &[(&str, ControlValue)],
    active: Option<PhotoModeRef>,
) -> Option<Ended> {
    let Some(PhotoModeRef::Tool {
        tool: on,
        mode: picker,
    }) = active
    else {
        return None;
    };
    let found = tools.iter().find(|t| t.definition().tool.id == on)?;
    (on == tool && !found.picker_ready(picker, settings)).then_some(Ended::ReferenceCleared)
}

/// Why `tool`'s section closing turns the picker `active` off: where it is that tool's, as
/// its own header closes it or, with Open one processing tool at a time, another's opening
/// (`Shell::closed_picker`).
pub fn closed(tool: &str, active: Option<PhotoModeRef>) -> Option<Ended> {
    match active {
        Some(PhotoModeRef::Tool { tool: on, .. }) if on == tool => {
            Some(Ended::Closed(on.to_owned()))
        }
        _ => None,
    }
}

/// The tool whose control `change` changes.
fn changed_by(change: &crate::tool_panel::Change) -> Option<&'static str> {
    use crate::tool_panel::Change;
    match change {
        Change::Set { tool, .. }
        | Change::Cancel { tool }
        | Change::Reset { tool, .. }
        | Change::Keep { tool, .. }
        | Change::ResetTool { tool }
        | Change::Enable { tool, .. }
        | Change::Action { tool, .. }
        | Change::Compute { tool, .. }
        | Change::Once { tool, .. }
        | Change::AutoAdjust { tool }
        | Change::ApplyPreset { tool, .. }
        | Change::Typed { tool, .. }
        | Change::Field { tool, .. } => Some(tool),
        Change::Preset { tool, item } if item.edits() => Some(tool),
        Change::Step(changes) => changes.iter().find_map(changed_by),
        _ => None,
    }
}

/// The cursor of `picker`, a tool's photo mode with one in the registry.
pub fn cursor_of(picker: PhotoModeRef) -> Option<Cursor> {
    entry_of(picker).map(|e| e.cursor)
}

/// The registry's entry for `picker`'s cursor.
fn entry_of(picker: PhotoModeRef) -> Option<&'static Entry> {
    let PhotoModeRef::Tool { tool, mode: picker } = picker else {
        return None;
    };
    (registry().entries()).find(|e| e.cursor.owner == Owner::Tool(tool) && e.mode == Some(picker))
}

impl Mode {
    /// Select chosen, each group's first cursor active.
    pub fn new() -> Mode {
        let active = (registry().groups())
            .iter()
            .map(|g| (g.group, g.cursors[0].cursor))
            .collect();
        Mode {
            chosen: Cursor::SELECT,
            active,
            pan_held: false,
            turn_on: None,
            following: None,
            ending: BTreeMap::new(),
            chose: false,
            turned: String::new(),
        }
    }

    /// The cursor chosen.
    pub fn chosen(&self) -> Cursor {
        self.chosen
    }

    /// `group`'s active cursor.
    pub fn active(&self, group: CursorGroup) -> Option<Cursor> {
        self.active.get(&group).copied()
    }

    /// Chooses `cursor`, which becomes its group's active one. A photo mode's cursor is
    /// chosen exactly while its photo mode is on, so choosing one asks for its photo mode
    /// instead ([`Mode::asked_mode`]), and the mode chooses it as it follows the photo mode
    /// on ([`Mode::follow`]); an action's cursor is chosen at once, as Select is.
    pub fn choose(&mut self, cursor: Cursor) {
        if registry().entry(cursor).is_some_and(|e| e.mode.is_some()) {
            self.turn_on = Some(cursor);
        } else if self.show(cursor) {
            self.turn_on = None;
            self.chose = true;
        }
    }

    /// The photo mode the person's choice of its cursor, since this was last asked, turns
    /// on, as its button's `On` does, unless it is on already, `active`: its cursor chosen
    /// again leaves it on (`docs/cursors.md`, Keys).
    pub fn asked_mode(&mut self, active: Option<PhotoModeRef>) -> Option<PhotoModeRef> {
        let cursor = self.turn_on.take()?;
        let mode = registry().entry(cursor)?.mode;
        let (Owner::Tool(tool), Some(mode)) = (cursor.owner, mode) else {
            return None;
        };
        let mode = PhotoModeRef::Tool { tool, mode };
        (active != Some(mode)).then_some(mode)
    }

    /// Shows `cursor` chosen, the person's choice or the photo mode's; whether the registry
    /// has it.
    fn show(&mut self, cursor: Cursor) -> bool {
        let Some(entry) = registry().entry(cursor) else {
            return false;
        };
        self.chosen = cursor;
        self.active.insert(entry.def.group, cursor);
        true
    }

    /// Whether the person's choice of a cursor since this was last asked ends the tool's
    /// photo mode on, `active`, a picker or an Adjust photo mode: one other than its own
    /// cursor, Select by Esc among them (`docs/cursors.md`, A cursor). The Colour picker's
    /// stays on as built.
    pub fn ends(&mut self, active: Option<PhotoModeRef>) -> bool {
        let chose = std::mem::take(&mut self.chose);
        chose
            && matches!(active, Some(PhotoModeRef::Tool { .. }))
            && active.and_then(cursor_of) != Some(self.chosen)
    }

    /// Whether `cursor`'s face pressed again ends the photo mode on, `active`: its own
    /// cursor, as a second press on its button does (`docs/cursors.md`, The well).
    pub fn again(&self, cursor: Cursor, active: Option<PhotoModeRef>) -> bool {
        active.and_then(cursor_of) == Some(cursor)
    }

    /// The photo mode on is to turn off for `why` by the command numbered `number`, which
    /// screen readers hear as it does.
    pub fn ending(&mut self, number: u64, why: Ended) {
        self.ending.insert(number, why);
    }

    /// The session has answered the first `through` commands: the reasons noted for those
    /// of them that left the photo mode on, as a change to a keep-active picker's tool
    /// does, are dropped, so a later turn-off never says them.
    pub fn answered(&mut self, through: u64) {
        self.ending.retain(|number, _| *number > through);
    }

    /// Follows the photo mode on as the mirror shows it, `on`, a picker or an Adjust photo
    /// mode, on the photo opened by `open` (`docs/cursors.md`, A cursor): one with a cursor,
    /// whichever door turned it on, chooses that cursor; as it turns off its cursor still
    /// chosen goes back to Select, while a cursor the person chose stays. What turned, if
    /// anything did, with why the one before turned off where the app knows: the reason
    /// noted for `through`, the command whose answer the mirror shows, the app's own or the
    /// session's fact's, else the latest noted before it, as an `Off` the app sent before
    /// an `On`.
    pub fn follow(
        &mut self,
        on: Option<PhotoModeRef>,
        open: Option<u64>,
        through: Option<u64>,
    ) -> Option<Turned> {
        if on == self.following.map(|f| f.mode) {
            return None;
        }
        let before = self.following.take();
        // What ends the photo mode before, never one turned on after it.
        let ending = std::mem::take(&mut self.ending);
        let ending = through.and_then(|through| ending.range(..=through).next_back());
        let ending = ending.map(|(_, why)| why.clone());
        let cursor = on.and_then(cursor_of);
        match cursor {
            Some(cursor) => {
                self.show(cursor);
            }
            None if before.is_some_and(|b| b.cursor == Some(self.chosen)) => {
                self.show(Cursor::SELECT);
            }
            None => {}
        }
        self.following = on.map(|mode| Following { mode, cursor, open });
        Some(Turned {
            on,
            off: before.map(|before| (before, ending)),
        })
    }

    /// Whether a tool's photo mode is on, a picker or an Adjust photo mode, as the well last
    /// followed it: Esc then ends it wherever the focus is ([`crate::Shell::find_keys`]).
    pub fn in_photo_mode(&self) -> bool {
        self.following
            .is_some_and(|f| matches!(f.mode, PhotoModeRef::Tool { .. }))
    }

    /// What screen readers hear of a photo mode turning on or off: `text`, said politely.
    pub fn say_turned(&mut self, text: String) {
        self.turned = text;
    }

    /// What screen readers last heard of a photo mode turning on or off.
    pub fn turned(&self) -> &str {
        &self.turned
    }

    /// A held, or let go, this frame.
    pub fn hold_pan(&mut self, held: bool) {
        self.pan_held = held;
    }

    /// What takes a press on the photo this frame (`docs/cursors.md`, A cursor): Pan while
    /// A is held, over a photo mode too; the photo mode on that takes a press, `on`, of its
    /// kind, from either door, as darktable's button has it: a tool's picker, or an Adjust
    /// photo mode that takes a gesture; else an action's cursor chosen, whose click runs its
    /// action; else the pan, darktable's drag: Select's drag pans a zoomed photo, one that
    /// starts on a mark moving the mark once marks come with stored samples and masks.
    pub fn press(&self, on: Option<PhotoModeKind>) -> Press {
        match on {
            // A held pans over a photo mode too, darktable's force-pan.
            _ if self.pan_held => Press::Pan,
            Some(PhotoModeKind::Pick) => Press::Picker,
            Some(PhotoModeKind::Adjust) => Press::Adjust,
            // A picker cursor is chosen only while its picker is on, which takes the press.
            None => match registry().entry(self.chosen) {
                Some(Entry {
                    cursor:
                        Cursor {
                            owner: Owner::Tool(tool),
                            ..
                        },
                    action: Some(action),
                    ..
                }) => Press::Action {
                    tool,
                    action,
                    cursor: self.chosen,
                },
                _ => Press::Pan,
            },
        }
    }
}

impl Default for Mode {
    fn default() -> Mode {
        Mode::new()
    }
}

/// What a press on the photo does this frame ([`Mode::press`]).
#[derive(Clone, Copy, Debug)]
pub enum Press {
    /// The tool's picker on takes it, from either door.
    Picker,
    /// The Adjust photo mode on takes it, as the gestures it declares, from either door.
    Adjust,
    /// The chosen cursor, `cursor`, runs its tool's action on each click, as the action's
    /// button does; its drag pans a zoomed photo.
    Action {
        tool: &'static str,
        action: &'static str,
        cursor: Cursor,
    },
    /// A drag pans a zoomed photo.
    Pan,
}

impl Press {
    /// Whether a drag pans a zoomed photo: Select's and an action's cursor's, and A held's.
    pub fn pans(self) -> bool {
        matches!(self, Press::Pan | Press::Action { .. })
    }
}

/// Whether `entry` can act now, or why not (`docs/cursors.md`, A cursor): the app's own
/// always; a tool's cursor while the photo takes picks, gestures and edits, its tool is not
/// hidden from the view (`Command::Hide`), nor its picker or its action refused on the
/// values shown; a picker ready with the tool's settings, as Exposure's waits for a
/// reference, and a reference row's picker while `--conf` gives none of the reference,
/// which keeps the row's button disabled for the run (decision 43).
pub fn ready(entry: &Entry, cx: &Context) -> Result<(), String> {
    let Owner::Tool(tool) = entry.cursor.owner else {
        return AppCursors.ready(entry.cursor.id, cx);
    };
    // A photo mode not built yet says it comes later, what it will do as its promise.
    if entry.unported {
        let how = tool_how(cx.words, tool, entry.cursor.id, cx.os);
        return Err(crate::tool_panel::line_rows::later(cx.words, &how));
    }
    if let Some(why) = cx.why {
        return Err(why.to_owned());
    }
    let found = apertrust_tools::TOOLS
        .iter()
        .find(|t| t.definition().tool.id == tool);
    if cx.hidden == Some(tool) {
        let mut args = apertrust_ui::i18n::Args::new();
        args.set(
            "tool",
            cx.words.text(&apertrust_tools::messages::title(tool)),
        );
        return Err(cx.words.text_with("section-hidden", Some(&args)));
    }
    let runs = entry.mode.or(entry.action);
    let refused = (cx.refused.iter()).find(|(of, id, _)| *of == tool && Some(*id) == runs);
    if let Some((_, _, why)) = refused {
        return Err(why.clone());
    }
    // An action's cursor acts wherever its action runs.
    let Some(picker) = entry.mode else {
        return Ok(());
    };
    let settings = cx.settings.of(tool);
    if let Some(found) = found
        && !found.picker_ready(picker, &settings)
    {
        let why = apertrust_tools::messages::picker_unavailable(tool, picker);
        return Err(cx.words.text(&why));
    }
    let given = |row: &Row| match row {
        Row::Reference {
            picker: of,
            values,
            photo,
        } => *of == picker && cx.settings.reference_overridden(tool, (values, photo)),
        _ => false,
    };
    if found.is_some_and(|found| found.definition().rows().any(given)) {
        let mut args = Args::new();
        args.set("flag", apertrust_base::settings::CONF_FLAG);
        return Err(cx.words.text_with("settings-overridden", Some(&args)));
    }
    Ok(())
}

/// What screen readers hear of `turned` (`docs/cursors.md`, Keyboard and screen readers):
/// "White Balance on" as a photo mode turns on, from either door; as a tool's turns
/// off with none on after it, where the person did not ask, why: for a picker, another
/// photo, or the photo closed, against `open`, the photo open now, or its tool turned off,
/// as `values` show, none of which ends an Adjust photo mode; else what the app sent,
/// "White Balance off: Temperature changed", or no reason where it knows none.
/// Nothing where the person asked, so the next turn is said again.
pub fn turned_words(
    words: &Translator,
    tools: &[&dyn ProcessingTool],
    turned: &Turned,
    open: Option<u64>,
    values: &Values,
) -> String {
    let mut args = Args::new();
    // The one turning off, a tool's, where the person did not ask.
    let before = (turned.off.as_ref())
        .filter(|(_, why)| *why != Some(Ended::Asked))
        .and_then(|(before, why)| match before.mode {
            PhotoModeRef::Tool { tool, .. } => {
                Some((before, why, tool, picker_name(words, tools, before.mode)?))
            }
            PhotoModeRef::ColourPicker => None,
        });
    if let Some(on) = turned.on {
        let Some(name) = picker_name(words, tools, on) else {
            return String::new();
        };
        args.set("picker", name);
        // Another photo mode replacing it: both, in one announcement.
        if let Some((_, _, _, before)) = before {
            args.set("before", before);
            let replaced = if photo_modes::adjusts(tools, on) {
                "photo-mode-turned-replaced"
            } else {
                "picker-turned-replaced"
            };
            return words.text_with(replaced, Some(&args));
        }
        return words.text_with("picker-turned-on", Some(&args));
    }
    let Some((before, why, tool, name)) = before else {
        return String::new();
    };
    args.set("picker", name);
    let title = |tool: &str| words.text(&apertrust_tools::messages::title(tool));
    let with = |id: &str, name: &str, value: String| {
        let mut args = Args::new();
        args.set(name, value);
        words.text_with(id, Some(&args))
    };
    // What ends a picker alone, never an Adjust photo mode, which stays on through them.
    let picks = !photo_modes::adjusts(tools, before.mode);
    let left = picks && open != before.open;
    let off = picks && (values.tools.iter()).any(|state| state.tool == tool && !state.enabled);
    let why = match why {
        _ if left && open.is_none() => Some(words.text("picker-off-closed")),
        _ if left => Some(words.text("picker-off-photo")),
        _ if off => Some(with("picker-off-tool-off", "tool", title(tool))),
        Some(Ended::Control { tool, control }) => {
            let label = words.text(&apertrust_tools::messages::label(tool, control));
            Some(with("picker-off-control", "control", label))
        }
        Some(Ended::Tool(tool)) => Some(with("picker-off-tool", "tool", title(tool))),
        Some(Ended::Closed(tool)) => Some(with("picker-off-section", "tool", title(tool))),
        Some(Ended::History) => Some(words.text("picker-off-history")),
        Some(Ended::Reset) => Some(words.text("picker-off-reset")),
        Some(Ended::Applied(Some(style))) => Some(with("picker-off-style", "style", style.clone())),
        Some(Ended::Applied(None)) => Some(words.text("picker-off-edit-applied")),
        Some(Ended::Cleared(style)) => {
            Some(with("picker-off-style-cleared", "style", style.clone()))
        }
        Some(Ended::ReferenceCleared) => Some(words.text("picker-off-reference")),
        Some(Ended::Asked) | None => None,
    };
    match why {
        Some(why) => {
            args.set("why", why);
            words.text_with("picker-turned-off-why", Some(&args))
        }
        None => words.text_with("picker-turned-off", Some(&args)),
    }
}

/// A tool's photo mode's name as screen readers hear it turn on and off: its cursor's,
/// "White Balance" or "Freehand rotation", else a picker's tool's title and its own, as the
/// viewer bar gives them; none for the Colour picker's, whose words come with its section.
fn picker_name(
    words: &Translator,
    tools: &[&dyn ProcessingTool],
    picker: PhotoModeRef,
) -> Option<String> {
    let PhotoModeRef::Tool { tool, mode: id } = picker else {
        return None;
    };
    let found = tools.iter().find(|t| t.definition().tool.id == tool);
    if let Some(entry) = entry_of(picker) {
        return Some(tool_name(words, found.map(|t| t.definition()), entry));
    }
    let found = found?;
    let mut args = Args::new();
    args.set("tool", words.text(&apertrust_tools::messages::title(tool)));
    args.set("picker", pickers::name(words, found.definition(), id));
    Some(words.text_with("picker-bar-name", Some(&args)))
}

/// The polite live region at `at` that says a picker turning on and off, `text`: a status
/// that takes no room.
pub fn turned_region(ui: &mut egui::Ui, at: Pos2, text: &str) {
    apertrust_ui::components::announce(ui, egui::Id::unique("apertrust picker turned"), at, text);
}

/// A cursor's words and state as its face and its group's list show them.
struct Shown {
    cursor: Cursor,
    icon: Icon,
    name: String,
    key: Option<String>,
    how: Option<String>,
    /// Why it cannot act now.
    why: Option<String>,
}

/// One group's button as the well draws it.
struct GroupShown {
    name: String,
    cursors: Vec<Shown>,
    active: usize,
    /// The tools' items after its cursors (decision 161).
    items: Vec<items::Item>,
}

/// The well as this frame draws it (`docs/cursors.md`, The well): each group's cursors with
/// their icons, words and keys, the active one and the one chosen. A group's settings are drawn
/// with the first group that has some, Copy and apply's.
pub struct Well {
    groups: Vec<GroupShown>,
    chosen: Option<usize>,
    /// Why no cursor can be chosen: no photo shown.
    disabled: Option<String>,
}

impl Well {
    /// The well of the registry's groups, as `mode` has them, each cursor's key the one
    /// `keymap` binds on `os` to its action in `actions`, its readiness from `cx`; disabled
    /// while no photo is shown. Each group's list ends with its tools' items, drawn from
    /// `states`, the states of the tools that declare some as their panels show them.
    pub fn new(
        mode: &Mode,
        cx: &Context,
        actions: &crate::actions::Registry,
        keymap: &Keymap,
        os: egui::os::OperatingSystem,
        shown: bool,
        states: &[ToolState],
    ) -> Well {
        let words = cx.words;
        let mut groups = Vec::new();
        let mut chosen = None;
        for (g, group) in registry().groups().iter().enumerate() {
            let active = mode.active(group.group);
            let cursors: Vec<Shown> = (group.cursors.iter())
                .map(|entry| {
                    let (name, how) = words_of(entry, cx, os);
                    Shown {
                        cursor: entry.cursor,
                        icon: icon(entry.def.icon),
                        name,
                        key: keymap.tip(actions.cursor(entry.cursor), os, words),
                        how,
                        why: ready(entry, cx).err(),
                    }
                })
                .collect();
            let active = (cursors.iter().position(|c| Some(c.cursor) == active)).unwrap_or(0);
            if cursors.iter().any(|c| c.cursor == mode.chosen()) {
                chosen = Some(g);
            }
            groups.push(GroupShown {
                name: words.text(&format!("cursor-group-{}", group_name(group.group))),
                cursors,
                active,
                items: items::of(group.group, states, cx, keymap, os),
            });
        }
        Well {
            groups,
            chosen,
            disabled: (!shown).then(|| words.text("cursor-well-no-photo")),
        }
    }

    /// Draws it with `draw`, which hands the design system's well to the Toolbar.
    pub fn with<R>(&self, draw: impl FnOnce(CursorWell<'_>) -> R) -> R {
        let cursors: Vec<Vec<WellCursor<'_>>> = (self.groups.iter())
            .map(|group| {
                (group.cursors.iter())
                    .map(|c| {
                        let mut cursor = WellCursor::new(c.icon, &c.name);
                        if let Some(key) = &c.key {
                            cursor = cursor.key(key);
                        }
                        if let Some(how) = &c.how {
                            cursor = cursor.how(how);
                        }
                        if let Some(why) = &c.why {
                            cursor = cursor.disabled(why);
                        }
                        cursor
                    })
                    .collect()
            })
            .collect();
        // Each group's items' lines, then the settings that hold them.
        let lines: Vec<Vec<Vec<WellOption<'_>>>> = (self.groups.iter())
            .map(|group| {
                (group.items.iter())
                    .map(|item| {
                        (item.lines.iter())
                            .map(|line| {
                                let option = WellOption::new(&line.name);
                                match &line.key {
                                    Some(key) => option.key(key),
                                    None => option,
                                }
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
        let settings: Vec<Vec<WellSetting<'_>>> = (self.groups.iter().zip(&lines))
            .map(|(group, lines)| {
                (group.items.iter().zip(lines))
                    .map(|(item, options)| WellSetting::Choice {
                        heading: None,
                        options,
                        chosen: item.chosen,
                        disabled: item.why.as_deref(),
                    })
                    .collect()
            })
            .collect();
        let groups: Vec<WellGroup<'_>> = (self.groups.iter())
            .zip(&cursors)
            .zip(&settings)
            .map(|((group, cursors), settings)| {
                WellGroup::new(&group.name, cursors, group.active).settings(settings)
            })
            .collect();
        let mut well = CursorWell::new(&groups);
        if let Some(chosen) = self.chosen {
            well = well.chosen(chosen);
        }
        if let Some(why) = &self.disabled {
            well = well.disabled(why);
        }
        draw(well)
    }

    /// What the well's `action` asks for.
    pub fn answer(&self, action: CursorWellAction) -> Option<Answer> {
        match action {
            CursorWellAction::Cursor { group, cursor } => {
                let shown = self.groups.get(group)?.cursors.get(cursor)?;
                Some(Answer::Choose(shown.cursor))
            }
            CursorWellAction::Again { group } => {
                let shown = self.groups.get(group)?;
                Some(Answer::Again(shown.cursors.get(shown.active)?.cursor))
            }
            CursorWellAction::Choice {
                group,
                setting,
                option,
            } => {
                let item = self.groups.get(group)?.items.get(setting)?;
                Some(Answer::Item(item.lines.get(option)?.pressed))
            }
            // The tools' items are choices alone; the groups' own actions come with them.
            CursorWellAction::Action { .. }
            | CursorWellAction::Amounts { .. }
            | CursorWellAction::Toggle { .. } => None,
        }
    }
}

/// What a press in the well asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The cursor's action, which chooses it, or for a picker cursor turns its picker on.
    Choose(Cursor),
    /// The chosen cursor's face pressed again: a picker cursor's turns its picker off.
    Again(Cursor),
    /// A line or an item of the group's list (decision 161): what it runs and the cursor it
    /// chooses, as that cursor's face does.
    Item(items::Pressed),
}

/// A cursor's name and what a press with it does: the app's `cursor-<id>` and
/// `cursor-<id>-how`; a tool's `tool-<tool>-cursor-<cursor>` and its `-how`, or, where its
/// picker's words follow a setting, the picker's promise for it (decision 88). A tool's
/// `-how` is given `$command`, Cmd on the Mac, `os`, and Ctrl elsewhere.
fn words_of(
    entry: &Entry,
    cx: &Context,
    os: egui::os::OperatingSystem,
) -> (String, Option<String>) {
    let words = cx.words;
    let Owner::Tool(tool) = entry.cursor.owner else {
        let id = format!("cursor-{}", entry.cursor.id);
        return (words.text(&id), Some(words.text(&format!("{id}-how"))));
    };
    let found = (apertrust_tools::TOOLS.iter()).find(|t| t.definition().tool.id == tool);
    let definition = found.map(|t| t.definition());
    let name = tool_name(words, definition, entry);
    let declared = (definition.zip(entry.mode)).and_then(|(d, mode)| Some((d, d.picker(mode)?)));
    let follows = declared.and_then(|(definition, declared)| {
        pickers::by_setting(
            words,
            definition,
            declared,
            cx.settings,
            cx.photo,
            "promise",
        )
    });
    let how = follows.unwrap_or_else(|| tool_how(words, tool, entry.cursor.id, os));
    (name, Some(how))
}

/// The name of a tool's cursor (`docs/cursors.md`, Actions and words), the one place it
/// becomes its name: in the Pick group, where its mode is a picker of `definition`, the
/// label that picker shows on its area or point ([`pickers::label`]), "Colour Balance ·
/// Global hue", and where it is not, a photo mode of the tool's own, the tool's title;
/// any other group's cursor its own `tool-<tool>-cursor-<cursor>`, as Freehand rotation's
/// and Orientation's turns', which say their buttons' names.
pub(crate) fn tool_name(
    words: &Translator,
    definition: Option<&ProcessingDefinition>,
    entry: &Entry,
) -> String {
    let Owner::Tool(tool) = entry.cursor.owner else {
        return words.text(&format!("cursor-{}", entry.cursor.id));
    };
    let picker =
        (definition.zip(entry.mode)).and_then(|(d, mode)| Some((d, d.picker(mode)?, mode)));
    match (entry.def.group, picker) {
        (CursorGroup::Pick, Some((definition, _, mode))) => pickers::label(words, definition, mode),
        (CursorGroup::Pick, None) => words.text(&apertrust_tools::messages::title(tool)),
        _ => words.text(&apertrust_tools::messages::cursor(tool, entry.cursor.id)),
    }
}

/// What a press with the tool's cursor `cursor` does, its `-how`, given `$command`: Cmd on
/// the Mac, `os`, and Ctrl elsewhere. Its photo mode's button at a row's end says the same.
pub(crate) fn tool_how(
    words: &Translator,
    tool: &str,
    cursor: &str,
    os: egui::os::OperatingSystem,
) -> String {
    let mut args = Args::new();
    let mac = os == egui::os::OperatingSystem::Mac;
    args.set("command", if mac { "Cmd" } else { "Ctrl" });
    let id = apertrust_tools::messages::cursor_how(tool, cursor);
    words.text_with(&id, Some(&args))
}

/// The design system's icon of `name`, a cursor's `CursorDef::icon`. A name with no icon is a
/// typo, which debug builds and tests refuse; a release build draws the plain pipette.
pub fn icon(name: &str) -> Icon {
    (Icon::ALL.iter().copied())
        .find(|icon| icon.name() == name)
        .unwrap_or_else(|| {
            debug_assert!(false, "no icon is named {name:?}");
            Icon::Pick
        })
}

/// A group's part of its words' ids: `cursor-group-<group>`.
fn group_name(group: CursorGroup) -> &'static str {
    match group {
        CursorGroup::Select => "select",
        CursorGroup::Pick => "pick",
        CursorGroup::Crop => "crop",
        CursorGroup::Geometry => "geometry",
        CursorGroup::Mask => "mask",
        CursorGroup::Retouch => "retouch",
        CursorGroup::Annotate => "annotate",
        CursorGroup::CopyApply => "copy-apply",
    }
}

pub(crate) mod items;
pub(crate) mod on_photo;

#[cfg(test)]
mod tests;
