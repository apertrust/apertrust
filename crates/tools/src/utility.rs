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

//! The utilities (`docs/gui.md`, The Tools panel, One tool model): the Tools
//! panel's tools that edit nothing, Scopes, History, Collections, Metadata, Info, Styles
//! and Export, with
//! no [`ProcessingDefinition`](crate::ProcessingDefinition). Each is listed in [`UTILITIES`]
//! with its words, its sentence `tool-<id>-description` as a tool's, what it measures,
//! which its header's tooltip says ([`crate::about`]), what its header's ↺ does, its page
//! and the items it adds to context menus and its ⋯ (decision 91). The app draws each
//! one's page through its `UtilityTool`, its widgets the page's custom rows (decision 93).

pub mod export;
pub mod import;
pub mod metadata;

use std::collections::BTreeSet;

use crate::about::WorksOn;
use crate::definition::{Placed, hidden_setting, is_id, shows_setting};
use crate::{
    ControlKind, DefinitionError, GroupKind, LineStart, MenuEntry, MenuItem, Place, Reset, Row,
    Section, Tab, ToolDefinition, ToolbarItem, Widget, check_menus, check_toolbar,
};

/// A utility tool, which edits nothing (decision 93): the [`ToolDefinition`] every tool
/// embeds, and what it measures, if anything.
#[derive(Debug, Clone, Copy)]
pub struct UtilityDefinition {
    /// Its id, whose sentence is `tool-<id>-description`; its header's ↺, a registry
    /// action's, its own or none; its page, rows that edit nothing ([`Self::check`]), its
    /// own widgets custom rows its app module draws; and the items it adds to context menus
    /// and its ⋯ (decision 91), each the registry action that runs it, by its id, at a
    /// place, held to a tool's limits ([`crate::check_menus`]); none for a utility with
    /// nothing to add. The app builds the menus, every item where its section and order put
    /// it ([`Section`]). The actions it offers for the Toolbar are registry actions too, by
    /// their ids, any number of them (decision 92).
    pub tool: ToolDefinition,
    /// The name of `apertrust-ui`'s icon its header's slot shows in place of the chevron
    /// (decision 115), as a toolbar item names its icon (decision 92): the one the Toolbar
    /// or the tab bar already shows for it where there is one.
    pub icon: &'static str,
    pub measures: Option<WorksOn>,
    /// Its groups' titles where it declares its own, by their ids, as Export's
    /// `export-storage-options` (decision 93); the others' follow from their ids and kinds
    /// ([`crate::messages::group`], [`crate::messages::collapsible`]).
    pub titles: &'static [(&'static str, &'static str)],
    /// Its collapsible groups open at first, as Export's Global options (decision 90);
    /// every other is closed at first (decision 29).
    pub open: &'static [&'static str],
    /// Whether its header has ＋, Rows Shown, before its ⋯, which shows or hides each of
    /// its rows, as the Metadata tool's (decision 110).
    pub rows_shown: bool,
    /// Its groups' title tooltips, by their ids, each a message id, as the Metadata tool's
    /// name the standard each follows (decision 110).
    pub tips: &'static [(&'static str, &'static str)],
}

impl UtilityDefinition {
    /// Whether the utility holds together (decision 93): its id; its header's ↺ a registry
    /// action's, its own or none, never a processing tool's, a presets button allowed; its
    /// page one untitled tab, since
    /// its header draws no tab strip; no row that edits, so its rows are settings, groups,
    /// rows following a setting and custom rows naming no control, each a utility's own
    /// widget, and lines of fields of two or three number settings under keys; no action
    /// row until a utility's are bound to the registry; each group, line of fields and
    /// setting once by its id, groups inside a group only as [`crate::Group`] allows, each
    /// plain group with rows, each setting's kind as a control's; rows following a setting
    /// following a choice setting of its own, shown outside them and wherever they show,
    /// for options it has, with rows of their own; what it titles a group of its page, and
    /// what opens at first a collapsible group with rows; no cursors, until the Colour
    /// readout's design; no default shortcuts, its actions being the registry's own, which
    /// hold their keys; its toolbar items each naming an action, once, with an icon, any
    /// number of them ([`check_toolbar`]); and its context menu items held to a tool's limits
    /// ([`check_menus`]).
    pub fn check(&self) -> Result<(), DefinitionError> {
        let tool = &self.tool;
        if !is_id(tool.id) {
            return Err(DefinitionError::Id(tool.id));
        }
        if tool.reset == Reset::Tool {
            return Err(DefinitionError::UtilityHeader);
        }
        if !matches!(tool.tabs, [Tab { id: None, .. }]) {
            return Err(DefinitionError::Tabs);
        }
        let placed = tool.placed();
        let mut seen = Seen::default();
        Self::check_rows(&placed, &mut seen)?;
        // Each id is titled once, as a title is found by its id alone.
        let mut titled_once = std::collections::BTreeSet::new();
        if let Some((id, _)) = self.titles.iter().find(|(id, _)| !titled_once.insert(*id)) {
            return Err(DefinitionError::DuplicateTitle(id));
        }
        // What it titles is a group of its page, and what opens at first a collapsible one.
        let titled = self.titles.iter().map(|(id, _)| id);
        if let Some(id) = titled.copied().find(|id| !seen.groups.contains(id)) {
            return Err(DefinitionError::UnknownTitle(id));
        }
        // So is what it gives a tooltip.
        let tipped = self.tips.iter().map(|(id, _)| id);
        if let Some(id) = tipped.copied().find(|id| !seen.groups.contains(id)) {
            return Err(DefinitionError::UnknownTitle(id));
        }
        if let Some(id) = self.open.iter().find(|id| !seen.collapsible.contains(*id)) {
            return Err(DefinitionError::UnknownTitle(id));
        }
        // A group with no rows is drawn closed and disabled, so it never opens at first.
        if let Some(id) = self.open.iter().find(|id| seen.empty.contains(*id)) {
            return Err(DefinitionError::OpensEmpty(id));
        }
        // Each setting rows follow shows wherever they do, never hidden by rows it hides.
        if let Some(setting) = hidden_setting(&placed) {
            return Err(DefinitionError::Hidden(setting));
        }
        // A utility's cursors wait for the Colour readout's design (`docs/cursors.md`).
        if !tool.cursors.is_empty() {
            return Err(DefinitionError::UtilityCursors);
        }
        if !tool.shortcuts.is_empty() {
            return Err(DefinitionError::UtilityShortcuts);
        }
        // Its toolbar items have no limit: History offers the edit's six (decision 92).
        check_toolbar(tool.toolbar, None, &[])?;
        check_menus(tool.menus)
    }

    /// Checks each of the rows `placed` lists, the page's ([`ToolDefinition::placed`]), as
    /// [`Self::check`] says.
    fn check_rows(placed: &[Placed], seen: &mut Seen) -> Result<(), DefinitionError> {
        for &Placed { row, .. } in placed {
            if let Some(by) = edits(row) {
                return Err(DefinitionError::Edits(by));
            }
            match row {
                Row::Group(group) => {
                    once(&mut seen.groups, group.id, DefinitionError::DuplicateGroup)?;
                    group.check()?;
                    // Decision 100: a utility declares none until one needs it.
                    if group.kind == GroupKind::Options {
                        return Err(DefinitionError::UtilityOptions(group.id));
                    }
                    if !group.ends.is_empty() {
                        return Err(DefinitionError::GroupEnd(group.id));
                    }
                    if group.kind == GroupKind::Collapsible {
                        seen.collapsible.insert(group.id);
                        if group.rows.is_empty() {
                            seen.empty.insert(group.id);
                        }
                    }
                }
                Row::Setting(setting) => {
                    setting.check()?;
                    once(
                        &mut seen.settings,
                        setting.id,
                        DefinitionError::DuplicateSetting,
                    )?;
                }
                // Its fields' settings are the utility's, each once among them all; a
                // utility works out no value.
                Row::Fields(fields) => {
                    fields.check()?;
                    once(&mut seen.fields, fields.id, DefinitionError::Fields)?;
                    for field in fields.fields {
                        let id = field.of.setting().map(|setting| setting.id);
                        if !id.is_some_and(|id| seen.settings.insert(id)) {
                            return Err(DefinitionError::Fields(fields.id));
                        }
                    }
                }
                Row::WhenSetting { setting, is, rows } => {
                    if rows.is_empty() {
                        return Err(DefinitionError::Empty(setting));
                    }
                    let found = placed.iter().find_map(|its| match its.row {
                        Row::Setting(found) if found.id == *setting => Some(found.kind),
                        _ => None,
                    });
                    let options = match found {
                        Some(ControlKind::Choice { options, .. }) => options,
                        _ => &[],
                    };
                    // The setting shows outside the rows it hides, at any depth.
                    let hidden = shows_setting(rows, setting);
                    if is.is_empty() || hidden || !is.iter().all(|option| options.contains(option))
                    {
                        return Err(DefinitionError::SettingCondition(setting));
                    }
                }
                // Each fact once among its facts.
                Row::Fact(fact) => once(&mut seen.facts, fact.id, DefinitionError::DuplicateFact)?,
                // A field's id among the facts', since ＋ and the settings name rows by id.
                Row::Field(field) => {
                    once(&mut seen.facts, field.id, DefinitionError::DuplicateFact)?
                }
                Row::Custom { widget, .. } if !widget.is_utility() => {
                    return Err(DefinitionError::Widget(*widget));
                }
                // A line of actions alone, as `edits` leaves it.
                Row::Line {
                    end: [first, ..], ..
                } => return Err(DefinitionError::UtilityAction(first.id())),
                _ => {}
            }
        }
        Ok(())
    }
}

/// What edits in `row`, if anything, for a utility, which edits nothing (decision 93): a
/// control it names, a slider's, a choice's, a toggle's, the one rows follow, a line's at
/// its start or a custom row's; a preset row, which writes controls; a picker's rows, a
/// line with a picker or with no end item; a computed value, which an operation computes;
/// and the guides, a processing tool's. None for a setting, a line of fields, a group,
/// rows following a setting, a line of actions alone, a custom row naming no control, a
/// fact and a field, which writes library data, never the edit (decision 110).
fn edits(row: &Row) -> Option<&'static str> {
    match row {
        Row::Slider(slider) => Some(slider.control),
        Row::Choice { control, .. }
        | Row::Toggle { control, .. }
        | Row::InvertedToggle { control, .. }
        | Row::When { control, .. }
        | Row::Line {
            start: LineStart::Control(control),
            ..
        } => Some(control),
        Row::Custom { controls, .. } => controls.first().copied(),
        Row::Preset { preset, .. } => Some(preset),
        Row::Line { end, .. } if end.is_empty() || end.iter().any(|e| e.picker().is_some()) => {
            Some("pickers")
        }
        Row::Reference { picker, .. } | Row::PickWarnings { picker } => Some(picker),
        Row::Computed(computed) => Some(computed.id),
        Row::Guides => Some("guides"),
        Row::Group(_)
        | Row::WhenSetting { .. }
        | Row::WhenTab { .. }
        | Row::WhenView { .. }
        | Row::Setting(_)
        | Row::Fields(_)
        | Row::Fact(_)
        | Row::Field(_)
        | Row::Line { .. } => None,
    }
}

/// The ids a utility's page has used, by kind, each once.
#[derive(Default)]
struct Seen {
    /// Its groups of both kinds.
    groups: BTreeSet<&'static str>,
    collapsible: BTreeSet<&'static str>,
    /// The groups with no rows yet, placeholders drawn disabled and closed.
    empty: BTreeSet<&'static str>,
    settings: BTreeSet<&'static str>,
    /// Its lines of fields.
    fields: BTreeSet<&'static str>,
    /// Its facts.
    facts: BTreeSet<&'static str>,
}

/// Keeps `id` in `ids`, a snake_case id not kept before, else the error `twice` makes of
/// it.
fn once(
    ids: &mut BTreeSet<&'static str>,
    id: &'static str,
    twice: fn(&'static str) -> DefinitionError,
) -> Result<(), DefinitionError> {
    if !is_id(id) {
        return Err(DefinitionError::Id(id));
    }
    if !ids.insert(id) {
        return Err(twice(id));
    }
    Ok(())
}

/// A utility's toolbar item, the registry action `action` with `apertrust-ui`'s icon `icon`
/// (decision 92).
pub(crate) const fn item(action: &'static str, icon: &'static str) -> ToolbarItem {
    ToolbarItem {
        action,
        icon: Some(icon),
    }
}

/// History's ⋯ item `action` at `order` in `section` (decision 93).
const fn option(section: Section, order: u32, action: &'static str) -> MenuItem {
    MenuItem {
        place: Place::Options,
        section,
        order,
        entry: MenuEntry::Action(action),
    }
}

/// The utilities built: Scopes, which measures the finished picture; History, whose ↺ is
/// Reset Edit, which it adds to the photo's and a thumbnail's menus, and whose ⋯ holds
/// Compress History, Truncate History and Create a Style…, then Discard History… apart, as
/// the destructive one; Collections, the Photos tab's first; Styles, whose ⋯ holds Create
/// a Style… (decision 106); Metadata between Collections and Styles
/// ([`metadata::METADATA`]); Info, the active photo at a glance, in no built-in workspace's
/// tabs; and Export, its last ([`export::EXPORT`]). Then Import, which lives in the Import
/// sheet alone ([`import::IMPORT`], [`crate::Lives::ImportSheet`]), never in the Tools
/// panel, open at first. The pages of Scopes, History, Collections, Info and Styles are
/// their own widgets as custom rows, which keep what each drew before (decision 93):
/// Scopes' the graph with its buttons, History's its steps, Collections' its recents line
/// and its Folders, Info's its card, Styles' its lists; Metadata's are facts in groups;
/// Export's are setting rows in groups, with custom rows of its own. Scopes, History,
/// Collections, Info and Import are open at first, Metadata, Styles and Export closed, as
/// every processing tool is ([`ToolDefinition::open_at_first`]).
pub const UTILITIES: &[UtilityDefinition] = &[
    UtilityDefinition {
        tool: ToolDefinition {
            id: "scopes",
            tabs: &[Tab {
                id: None,
                rows: &[Row::Custom {
                    widget: Widget::Scopes,
                    controls: &[],
                }],
            }],
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::None,
            presets: false,
            open_at_first: true,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            shortcuts: &[],
            lives: crate::Lives::ToolsPanel,
        },
        icon: "histogram",
        measures: Some(WorksOn::Display),
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    },
    UtilityDefinition {
        tool: ToolDefinition {
            id: "history",
            tabs: &[Tab {
                id: None,
                rows: &[Row::Custom {
                    widget: Widget::History,
                    controls: &[],
                }],
            }],
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::Action("reset"),
            presets: false,
            open_at_first: true,
            menus: &[
                // Reset in the photo's and a thumbnail's menus (decision 91).
                MenuItem {
                    place: Place::Photo,
                    section: Section::EDIT,
                    order: 100,
                    entry: MenuEntry::Action("reset"),
                },
                MenuItem {
                    place: Place::Thumbnail,
                    section: Section::EDIT,
                    order: 100,
                    entry: MenuEntry::Action("reset"),
                },
                // Its ⋯, four, the most it holds (decision 93).
                option(Section::HISTORY, 100, "compress-history"),
                option(Section::HISTORY, 200, "truncate-history"),
                option(Section::HISTORY, 300, "create-style"),
                option(Section(5000), 100, "discard-history"),
            ],
            // The edit's actions for the Toolbar, the default's among them (decision 92).
            toolbar: &[
                item("reset", "reset"),
                item("undo", "undo"),
                item("redo", "redo"),
                item("copy-edit", "copy"),
                item("apply-edit", "apply"),
                item("copy-apply-parts", "copy"),
            ],
            cursors: &[],
            shortcuts: &[],
            lives: crate::Lives::ToolsPanel,
        },
        icon: "history",
        measures: None,
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    },
    UtilityDefinition {
        tool: ToolDefinition {
            id: "collections",
            tabs: &[Tab {
                id: None,
                rows: &[
                    Row::Custom {
                        widget: Widget::CollectionsTopLine,
                        controls: &[],
                    },
                    Row::Custom {
                        widget: Widget::CollectionsGroups,
                        controls: &[],
                    },
                ],
            }],
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::None,
            presets: false,
            open_at_first: true,
            menus: &[],
            // View › Collections, its tab chosen (decision 92).
            toolbar: &[item("show-collections", "library")],
            cursors: &[],
            shortcuts: &[],
            lives: crate::Lives::ToolsPanel,
        },
        icon: "library",
        measures: None,
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    },
    metadata::METADATA,
    UtilityDefinition {
        tool: ToolDefinition {
            id: "info",
            tabs: &[Tab {
                id: None,
                rows: &[Row::Custom {
                    widget: Widget::Info,
                    controls: &[],
                }],
            }],
            before: &[],
            after: &[],
            // It edits nothing and keeps no settings: no ↺, no presets.
            main_controls: &[],
            reset: Reset::None,
            presets: false,
            open_at_first: true,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            shortcuts: &[],
            lives: crate::Lives::ToolsPanel,
        },
        icon: "info",
        measures: None,
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    },
    UtilityDefinition {
        tool: ToolDefinition {
            id: "styles",
            tabs: &[Tab {
                id: None,
                rows: &[Row::Custom {
                    widget: Widget::Styles,
                    controls: &[],
                }],
            }],
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::None,
            presets: false,
            open_at_first: false,
            // Its ⋯ begins with Create a Style…; Mode ▸, Import Style… and Export Style…
            // are the app's own items after it (decision 106).
            menus: &[option(Section::HISTORY, 100, "create-style")],
            toolbar: &[],
            cursors: &[],
            shortcuts: &[],
            lives: crate::Lives::ToolsPanel,
        },
        icon: "swatch-book",
        measures: None,
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    },
    export::EXPORT,
    import::IMPORT,
];

/// The utility `id`, if it is one.
pub fn utility(id: &str) -> Option<&'static UtilityDefinition> {
    UTILITIES.iter().find(|utility| utility.tool.id == id)
}

impl UtilityDefinition {
    /// The message id of the title of its group `id` of the kind `kind`: its own where it
    /// declares one ([`Self::titles`]), else the one the id and kind imply
    /// ([`crate::messages::group_title`]).
    pub fn title(&self, id: &str, kind: GroupKind) -> String {
        match self.titles.iter().find(|(titled, _)| *titled == id) {
            Some((_, title)) => (*title).to_owned(),
            None => crate::messages::group_title(self.tool.id, id, kind),
        }
    }

    /// Whether its collapsible group `group` is open at first ([`Self::open`]).
    pub fn opens(&self, group: &str) -> bool {
        self.open.contains(&group)
    }
}

/// Whether the collapsible group `group` of the tool `tool` is open at first: a utility's
/// that it declares open (decision 90); every other closed (decision 29).
pub fn opens(tool: &str, group: &str) -> bool {
    utility(tool).is_some_and(|utility| utility.opens(group))
}

#[cfg(test)]
mod tests;
