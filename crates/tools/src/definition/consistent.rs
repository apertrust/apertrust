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

//! Whether a definition holds together ([`ProcessingDefinition::check`]), the first
//! thing [`crate::check`] holds every tool to, and where each row of a page shows.

use std::collections::BTreeSet;

use super::CursorDoes;
use super::control::points_hold;
use super::shortcut::check_shortcuts;
use super::{
    AUTO_ADJUST, ActionEnd, AutoAdjust, ChoiceStyle, ComputeEnd, Computed, Control, ControlKind,
    DefinitionError, End, Face, FieldOf, Gesture, Group, GroupKind, LineStart, MOST_IN_SUBMENU,
    MOST_ON_TOOLBAR, ModeEnd, OpensIn, Picker, PresetRow, ProcessingDefinition, ReadoutDef,
    Rewrite, Row, SHOW_AS_SLIDERS, ShowAsTab, Slider, TemperatureScale, ToolDefinition, Track,
    Unit, View, ViewEnd, Widget, check_menus, check_section, check_toolbar,
};
#[cfg(doc)]
use super::{AdjustDef, ShortcutDef, ToolCursor};
use crate::mapping::{Map, Mapping};

/// snake_case ASCII: a lowercase letter, then lowercase letters, digits and single
/// underscores, not ending in one. Message ids join ids with hyphens, so none can
/// contain one.
pub(crate) fn is_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !id.contains("__")
        && !id.ends_with('_')
}

impl ProcessingDefinition {
    /// Whether the definition holds together: ids, ranges, options, tabs, groups inside
    /// a group only as [`Group`] allows, each plain group with rows, modes of a choice or a
    /// toggle with rows of their own, each
    /// where the control it follows is sure to show, or following a control that another
    /// tab shows outside any collapsible group or mode, each control in exactly one row
    /// that can show it, or in one per mode, no two of them shown at once, or in none
    /// and only in the rows of the views covering it or of a preset row writing it, or in
    /// none at all where the tool's follow writes it ([`Self::followed`], each the tool's once,
    /// a fallback an option of its choice), each action it follows another tool's
    /// ([`Self::follows_actions`]),
    /// besides, for a number, in one band graph's or colour wheels' row at most, the one
    /// widget allowed beside a control's own rows, the colour wheels over twelve numbers,
    /// each wheel's Luminance, Hue and Chroma ([`Widget::ColourWheels`]), each preset row with options of its own or listed,
    /// writing controls the tool has, in one row at most and a list, each view
    /// covering number controls of the tool, each once, with a coordinate for each or
    /// fewer,
    /// each coordinate with its range in one slider row at most, each slider's soft range
    /// in order inside its control's or coordinate's range, a chroma track's hue a number
    /// control of the tool in degrees ([`Track::Chroma`]), the tonal ranges' graph over
    /// three percentages of the tool's, no row of theirs ([`Widget::TonalRanges`]), the
    /// levels graph over three numbers, the handles that are their only row
    /// ([`Widget::Levels`]), each
    /// setting once, its kind as a control's, and each action once. Control, preset row and coordinate ids
    /// are unique together. Each picker has an id of its own, writes controls of the
    /// tool and reads its settings, each once, its words following a choice setting of the
    /// tool if any, and is in exactly one place: a row's end item, a reference row, or a
    /// drawn preset row's option that turns it on, an option of the row named once; a
    /// one-shot one ([`Picker::once`]) on a line's end or a group's header, an icon or a
    /// text. An auto adjust that picks reads one of the tool's pickers
    /// ([`AutoAdjust::Pick`]); one that excludes
    /// others names each other tool once, and a hand-back's control, option and reason
    /// are snake_case ([`Self::auto_adjust_excludes`]). A
    /// line holds at least one end item, each action at a row's end has a snake_case id
    /// unique among the tool's actions, no control's and not a reserved one, `tabs` or
    /// [`AUTO_ADJUST`], a slider's end item is a picker,
    /// a warning or a mode, a mode's and a compute's id snake_case, unique among the tool's
    /// modes and cursors or its actions, and either unported until it is built, a warning's id snake_case and unique among them and on a slider
    /// alone or a warning line, a tool shown named by its id, and a choice and a setting have none yet. Rows following a setting follow a choice setting of the tool,
    /// shown wherever they are, for options it has, and hold no control and not it. A
    /// reference row's picker writes no control, and its two settings are the tool's,
    /// each once. A last
    /// pick row names a picker of the tool that writes controls, once. A line of fields
    /// holds number controls of the tool's, each once among its lines and in a range above 0
    /// at its top ([`FieldOf::Control`]), or values the tool works out, each once, whose ids
    /// are their own ([`FieldOf::Worked`]). Each context menu
    /// item names one of its actions, once in its place, and no place holds more of
    /// them than it takes ([`check_menus`]). Each toolbar item names one of its actions,
    /// once, with an icon unless it is an icon action's, two at most ([`check_toolbar`]).
    /// Each default shortcut names one of its actions, as a menu item does, on a key
    /// ([`ShortcutDef`]).
    /// Each cursor has an id of its own and turns
    /// on a photo mode of the tool, a picker's or a reading Adjust photo mode's in Pick and
    /// another Adjust photo mode's in Crop or Geometry, no photo mode with two and no one-shot
    /// picker, or runs one of its actions, in Crop or Geometry, no action with two, each on
    /// the Viewer alone, with no gestures and no amounts ([`ToolCursor`]). Each well item is
    /// in a group where the tool has a cursor, a two-state action's or a preset row's
    /// ([`WellItem`](super::WellItem)).
    /// An Adjust photo mode that reads takes a click alone, its place, and no secondary
    /// press ([`AdjustDef::reads`]); one that takes the scroll reads
    /// ([`AdjustDef::scroll`]). Its main controls name rows of its page, no options group,
    /// and its Method row where it has one ([`ToolDefinition::main_controls`]).
    #[expect(
        clippy::too_many_lines,
        reason = "one check per rule of a definition, each a few lines, its helpers beside it"
    )]
    pub fn check(&self) -> Result<(), DefinitionError> {
        if !is_id(self.tool.id) {
            return Err(DefinitionError::Id(self.tool.id));
        }
        if self.version == 0 {
            return Err(DefinitionError::Version);
        }
        let mut published = BTreeSet::new();
        for id in self.publishes {
            if !is_id(id) {
                return Err(DefinitionError::Id(id));
            }
            if !published.insert(*id) {
                return Err(DefinitionError::DuplicatePublished(id));
            }
        }
        let mut ids = BTreeSet::new();
        for control in self.controls {
            if !is_id(control.id) {
                return Err(DefinitionError::Id(control.id));
            }
            if !ids.insert(control.id) {
                return Err(DefinitionError::DuplicateControl(control.id));
            }
            control.check_kind()?;
        }
        // Each followed control is the tool's, once, and a fallback an option of its choice.
        let mut followed = BTreeSet::new();
        for found in self.followed {
            let holds = self.control(found.control).is_some_and(|control| {
                match (control.kind, found.rewrite) {
                    (_, Rewrite::Never | Rewrite::Any) => true,
                    (ControlKind::Choice { options, .. }, Rewrite::Fallback(fallback)) => {
                        options.contains(&fallback)
                    }
                    _ => false,
                }
            });
            if !holds || !followed.insert(found.control) {
                return Err(DefinitionError::Followed(found.control));
            }
        }
        // Each kept control is the tool's, once.
        let mut kept = BTreeSet::new();
        for &id in self.kept {
            if self.control(id).is_none() || !kept.insert(id) {
                return Err(DefinitionError::Kept(id));
            }
        }
        if let Some(row) = self.mapping.iter().find(|row| !self.maps(row)) {
            return Err(DefinitionError::Mapping(row.control));
        }
        // An action it follows is another tool's: its own action writes what it writes.
        if let Some(own) = (self.follows_actions.iter()).find(|found| found.tool == self.tool.id) {
            return Err(DefinitionError::FollowsItself(own.action));
        }
        for preset in self.preset_rows {
            if !is_id(preset.id) {
                return Err(DefinitionError::Id(preset.id));
            }
            // A preset row's id is in the controls' namespace (`docs/engine.md`, Preset
            // rows and lossless views).
            if !ids.insert(preset.id) {
                return Err(DefinitionError::DuplicatePreset(preset.id));
            }
            self.check_preset(preset)?;
        }
        let mut views = BTreeSet::new();
        for view in self.views {
            if !is_id(view.id) {
                return Err(DefinitionError::Id(view.id));
            }
            if !views.insert(view.id) {
                return Err(DefinitionError::DuplicateView(view.id));
            }
            self.check_view(view)?;
            for coordinate in view.coordinates {
                if !is_id(coordinate.id) {
                    return Err(DefinitionError::Id(coordinate.id));
                }
                // Addressed like a control, so in the controls' namespace too.
                if !ids.insert(coordinate.id) {
                    return Err(DefinitionError::DuplicateCoordinate(coordinate.id));
                }
                if !range_holds(coordinate.min, coordinate.max, coordinate.step) {
                    return Err(DefinitionError::Range(coordinate.id));
                }
            }
        }
        let titled = self.tool.tabs.iter().filter(|tab| tab.id.is_some()).count();
        let tab_ids: BTreeSet<_> = self.tool.tabs.iter().filter_map(|tab| tab.id).collect();
        let tabs_hold = match self.tool.tabs.len() {
            0 => false,
            1 => true,
            n => titled == n && tab_ids.len() == n,
        };
        if !tabs_hold {
            return Err(DefinitionError::Tabs);
        }
        if let Some(id) = tab_ids.iter().find(|id| !is_id(id)) {
            return Err(DefinitionError::Id(id));
        }
        self.tool.check_options_last()?;
        let mut offered = BTreeSet::new();
        for &ShowAsTab { tab, .. } in self.show_as {
            if !offered.insert(tab) || !self.shows_two_views(tab) {
                return Err(DefinitionError::ShowAs(tab));
            }
        }
        let placed = self.placed();
        let (mut groups, mut settings, mut actions, mut computed) = (
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
        );
        let mut pick_warnings = BTreeSet::new();
        let mut readouts = BTreeSet::new();
        // The actions that run, which a context menu, the toolbar or a shortcut may name.
        let mut runnable = BTreeSet::new();
        let mut warnings = BTreeSet::new();
        // Each mode's end item's id, with the view it is drawn in: one in each view of a
        // tab with two views, never twice in one.
        let mut modes: Vec<(&str, Option<OpensIn>)> = Vec::new();
        let mut views = BTreeSet::new();
        // Its lines of fields' ids, and the values they work out.
        let (mut lines, mut worked, mut shown_in_fields) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        // What its lists are cut to, each by id with its operation: two lists may read the
        // same value, and no row of a computed value's is one of them.
        let mut list_reads: Vec<(&str, &str)> = Vec::new();
        for &Placed { row, ref at } in &placed {
            // A group with no rows has nothing behind it yet; rows following a control
            // must be rows.
            if let Row::When {
                control: id, rows, ..
            }
            | Row::WhenSetting {
                setting: id, rows, ..
            }
            | Row::WhenTab { tab: id, rows } = row
                && rows.is_empty()
            {
                return Err(DefinitionError::Empty(id));
            }
            if let Row::WhenView { view, rows: [] } = row {
                return Err(DefinitionError::Empty(view.id()));
            }
            // A utility's widget is drawn by its own body, which a processing tool has none
            // of (decision 93).
            if let Row::Custom { widget, .. } = row
                && widget.is_utility()
            {
                return Err(DefinitionError::Widget(*widget));
            }
            // The zones' histogram draws its tool's readout (decision 19), which it declares.
            if let Row::Custom {
                widget: Widget::ZonesHistogram,
                ..
            } = row
                && self.readouts.is_empty()
            {
                return Err(DefinitionError::Widget(Widget::ZonesHistogram));
            }
            // The tonal ranges' graph reads three percentages of its tool's (decision 138).
            if let Row::Custom {
                widget: Widget::TonalRanges,
                controls,
            } = row
                && !(controls.len() == 3
                    && controls.iter().all(|id| {
                        self.control(id).is_some_and(|control| {
                            matches!(control.kind, ControlKind::Number { .. })
                                && control.unit == Some(Unit::Percent)
                        })
                    }))
            {
                return Err(DefinitionError::Widget(Widget::TonalRanges));
            }
            // The levels graph's handles are three numbers of the tool's (decision 150).
            if let Row::Custom {
                widget: Widget::Levels,
                controls,
            } = row
                && !(controls.len() == 3
                    && controls.iter().all(|id| {
                        self.control(id).is_some_and(|control| {
                            matches!(control.kind, ControlKind::Number { .. })
                        })
                    }))
            {
                return Err(DefinitionError::Widget(Widget::Levels));
            }
            // AgX's and Sigmoid's strips draw what their tool gives from all its values
            // (decisions 141 and 146), so they name no control.
            if let Row::Custom {
                widget: widget @ (Widget::AgxCurve | Widget::SigmoidCurve),
                controls,
            } = row
                && !controls.is_empty()
            {
                return Err(DefinitionError::Widget(*widget));
            }
            // The colour wheels edit four wheels' Luminance, Hue and Chroma (decision 138).
            if let Row::Custom {
                widget: Widget::ColourWheels,
                controls,
            } = row
                && !self.wheels_hold(controls)
            {
                return Err(DefinitionError::Widget(Widget::ColourWheels));
            }
            // A group's header draws a compute, a view and a one-shot picker, on a collapsible
            // or options group: a picker that stays on needs an area and a mode of its own.
            if let Row::Group(group) = row
                && (group.ends.iter()).any(|end| {
                    group.kind == GroupKind::Plain
                        || !match end {
                            End::Compute(_) | End::View(_) => true,
                            End::Picker(id) => self.picker(id).is_some_and(|p| p.once.is_some()),
                            End::Action(_) | End::Warning(_) | End::Mode(_) | End::Show(_) => false,
                        }
                })
            {
                return Err(DefinitionError::GroupEnd(group.id));
            }
            // A warning is a slider's alone, its id snake_case and the tool's once.
            if let Some(id) = row.end().iter().find_map(End::warning) {
                if !matches!(row, Row::Slider(_)) {
                    return Err(DefinitionError::WarningPlace(id));
                }
                if !is_id(id) {
                    return Err(DefinitionError::Id(id));
                }
                if !warnings.insert(id) {
                    return Err(DefinitionError::DuplicateWarning(id));
                }
            }
            // A mode turns on one of the tool's Adjust photo modes (decision 124), its id the
            // tool's modes' once and no cursor's but that photo mode's own, and a compute is
            // an action, its id the actions' once; until their photo modes are built, and a
            // compute's tool declares a readout it works from (decision 19), or the compute
            // reads what an operation computes (decision 87), each is drawn disabled
            // (decision 107).
            for end in row.end() {
                let (id, unported, set) = match end {
                    End::Mode(ModeEnd { id, unported, .. }) => (id, unported, None),
                    // An icon of each of two states is an action's face alone.
                    End::Compute(ComputeEnd {
                        id,
                        face: Face::Either(..),
                        ..
                    }) => return Err(DefinitionError::EitherCompute(id)),
                    End::Compute(ComputeEnd { id, unported, .. }) => {
                        (id, unported, Some(&mut actions))
                    }
                    // A tool shown is named by its id.
                    End::Show(tool) if !is_id(tool) => return Err(DefinitionError::Id(tool)),
                    // A view is drawn at a line's end, a slider's or a group's header's, its id
                    // the tool's views' once.
                    End::View(ViewEnd { id, .. }) => {
                        if !is_id(id) {
                            return Err(DefinitionError::Id(id));
                        }
                        if !matches!(row, Row::Line { .. } | Row::Slider(_) | Row::Group(_)) {
                            return Err(DefinitionError::EndNotDrawn(id));
                        }
                        if !views.insert(*id) {
                            return Err(DefinitionError::DuplicateViewEnd(id));
                        }
                        continue;
                    }
                    End::Picker(_) | End::Action(_) | End::Warning(_) | End::Show(_) => continue,
                };
                if !is_id(id) {
                    return Err(DefinitionError::Id(id));
                }
                let cursor = (self.tool.cursors.iter())
                    .any(|c| c.cursor.id == *id && c.does != CursorDoes::Mode(id));
                // A mode's id is the modes' once in each view, as a tab with two views draws
                // the button in each (decision 139); an action's, once.
                let fresh = match set {
                    Some(set) => set.insert(*id),
                    None => {
                        let twice = modes.iter().any(|&(other, view)| {
                            other == *id && (view.is_none() || at.view.is_none() || view == at.view)
                        });
                        modes.push((id, at.view));
                        !twice
                    }
                };
                if !fresh || cursor || self.control(id).is_some() {
                    return Err(DefinitionError::DuplicateAction(id));
                }
                // A compute works from a readout, or from what an operation computes
                // (decision 87).
                let built = match end {
                    End::Compute(compute) => {
                        !self.readouts.is_empty() || !compute.computed.is_empty()
                    }
                    _ => self.adjust_mode(id).is_some(),
                };
                if !unported && !built {
                    return Err(DefinitionError::EndNotBuilt(id));
                }
            }
            // Each action at a row's end, and each of a menu's, has an id of its own among
            // the tool's actions, never a control's: availability asks one rule with
            // either. A menu is an icon button's, of 2 to `MOST_IN_SUBMENU` actions, and
            // its button runs nothing.
            for ActionEnd { id, face, menu, .. } in row.end().iter().filter_map(End::action) {
                let fits = menu.is_empty()
                    || (matches!(face, Face::Icon(_))
                        && (2..=MOST_IN_SUBMENU).contains(&menu.len()));
                if !fits {
                    return Err(DefinitionError::ActionMenu(id));
                }
                for (id, runs) in std::iter::once((id, menu.is_empty()))
                    .chain(menu.iter().map(|item| (item, true)))
                {
                    if !is_id(id) {
                        return Err(DefinitionError::Id(id));
                    }
                    let reserved = *id == "tabs"
                        || *id == AUTO_ADJUST
                        || (TemperatureScale::IDS.contains(id) && self.has_temperature_scale());
                    if reserved || (*id == SHOW_AS_SLIDERS && !self.show_as.is_empty()) {
                        return Err(DefinitionError::ReservedAction(id));
                    }
                    if !actions.insert(*id) {
                        return Err(DefinitionError::DuplicateAction(id));
                    }
                    if self.control(id).is_some() {
                        return Err(DefinitionError::ActionIsControl(id));
                    }
                    if runs {
                        runnable.insert(*id);
                    }
                }
            }
            // A chroma track is coloured by a hue of the tool's, a node's by its Range shift,
            // a number in degrees.
            if let Row::Slider(Slider {
                control,
                track: Track::Chroma { hue } | Track::Node { shift: hue, .. },
                ..
            }) = row
                && !self.control(hue).is_some_and(|hue| {
                    matches!(hue.kind, ControlKind::Number { .. })
                        && hue.unit == Some(Unit::Degrees)
                })
            {
                return Err(DefinitionError::TrackHue(control));
            }
            // A slider's hard range lies inside its control's, as its soft range does
            // inside either.
            if let Row::Slider(Slider {
                control,
                hard: Some(hard),
                ..
            }) = row
                && let Some(range) = self.number_range(control)
                && !soft_holds(*hard, range)
            {
                return Err(DefinitionError::SoftRange(control));
            }
            match row {
                Row::Line { start, end, .. } => {
                    // A warning line is the words alone, with no end item needed.
                    if end.is_empty() && !matches!(start, LineStart::Warning(_)) {
                        return Err(DefinitionError::EmptyLine);
                    }
                    // A warning line's warnings are the tool's, as a slider's warning is.
                    if let LineStart::Warning(ids) = start {
                        if ids.is_empty() {
                            return Err(DefinitionError::EmptyLine);
                        }
                        for id in *ids {
                            if !is_id(id) {
                                return Err(DefinitionError::Id(id));
                            }
                            if !warnings.insert(*id) {
                                return Err(DefinitionError::DuplicateWarning(id));
                            }
                        }
                    }
                    // A spread line draws labelled pickers: no other end item, no one-shot.
                    if matches!(start, LineStart::Spread)
                        && !end.iter().all(|item| match item {
                            End::Picker(id) => self.picker(id).is_some_and(|p| p.once.is_none()),
                            _ => false,
                        })
                    {
                        return Err(DefinitionError::SpreadLine);
                    }
                    // A line's label shares a plain group's words, so its id is one.
                    if let LineStart::Label(id) = start {
                        if !is_id(id) {
                            return Err(DefinitionError::Id(id));
                        }
                        if !groups.insert(*id) {
                            return Err(DefinitionError::DuplicateGroup(id));
                        }
                    }
                }
                // A slider's one end item is a picker, a warning, a mode, a view or a compute
                // with an icon, its quad, until the other kinds are drawn there.
                Row::Slider(Slider {
                    control,
                    end:
                        Some(
                            End::Action(_)
                            | End::Show(_)
                            | End::Compute(ComputeEnd {
                                face: Face::Text | Face::Hidden,
                                ..
                            }),
                        ),
                    ..
                }) => return Err(DefinitionError::EndNotDrawn(control)),
                Row::Choice { control, end, .. } if !end.is_empty() => {
                    return Err(DefinitionError::EndNotDrawn(control));
                }
                // The names it lists are the operation's for the parameter the control
                // binds as it is, and the notes it reads are ids of the operation's.
                Row::LensList {
                    control,
                    not_found,
                    not_detected,
                } => {
                    if let Some(id) = [not_found, not_detected].into_iter().find(|id| !is_id(id)) {
                        return Err(DefinitionError::Id(id));
                    }
                    let bound = self
                        .mapping
                        .iter()
                        .any(|row| row.control == *control && matches!(row.map, Map::Same));
                    if !bound || not_found == not_detected {
                        return Err(DefinitionError::Row(control));
                    }
                }
                Row::Group(group) => {
                    if !is_id(group.id) {
                        return Err(DefinitionError::Id(group.id));
                    }
                    if !groups.insert(group.id) {
                        return Err(DefinitionError::DuplicateGroup(group.id));
                    }
                    group.check()?;
                }
                Row::When { control, is, rows } => {
                    self.check_mode(control, is, rows)?;
                    let shown = placed.iter().any(|its| {
                        its.row.controls().contains(control)
                            && (its.at.shows_wherever(at) || its.at.shows_on_another_tab(at))
                    });
                    if !shown {
                        return Err(DefinitionError::Hidden(control));
                    }
                }
                Row::WhenTab { tab, .. } => {
                    // A tab of the strip, which only a tool with a strip has.
                    if !tab_ids.contains(tab) || self.tool.tabs.len() < 2 {
                        return Err(DefinitionError::TabCondition(tab));
                    }
                }
                Row::WhenView { view, .. } => {
                    // The tab of a Show as, where the view is one of its two.
                    let offered = at.page.is_some_and(|tab| {
                        (self.tool.tabs.get(tab))
                            .is_some_and(|tab| self.shows_as(tab.show_as_name()))
                    });
                    if !offered {
                        return Err(DefinitionError::ViewCondition(view.id()));
                    }
                }
                Row::WhenSetting { setting, is, rows } => {
                    let found = placed.iter().find_map(|its| match its.row {
                        Row::Setting(row) if row.id == *setting => Some((row, &its.at)),
                        _ => None,
                    });
                    let Some((found, its)) = found else {
                        return Err(DefinitionError::SettingCondition(setting));
                    };
                    let ControlKind::Choice { options, .. } = found.kind else {
                        return Err(DefinitionError::SettingCondition(setting));
                    };
                    let holds = !is.is_empty() && is.iter().all(|value| options.contains(value));
                    if !holds || holds_control(rows) || shows_setting(rows, setting) {
                        return Err(DefinitionError::SettingCondition(setting));
                    }
                    if !its.shows_wherever(at) {
                        return Err(DefinitionError::Hidden(setting));
                    }
                }
                Row::Slider(Slider {
                    label: Some(words), ..
                }) if !is_id(words) => return Err(DefinitionError::Id(words)),
                Row::Slider(Slider {
                    control,
                    soft: Some(soft),
                    hard,
                    ..
                }) => {
                    // A control or a coordinate the tool lacks is refused below.
                    if let Some(range) = self.number_range(control)
                        && !soft_holds(*soft, hard.unwrap_or(range))
                    {
                        return Err(DefinitionError::SoftRange(control));
                    }
                }
                Row::Preset { preset, .. } if self.preset(preset).is_none() => {
                    return Err(DefinitionError::UnknownPreset(preset));
                }
                Row::Preset {
                    preset,
                    style: ChoiceStyle::Segmented,
                    ..
                } => return Err(DefinitionError::SegmentedPreset(preset)),
                // A processing tool's fields are number controls of its own, shown by no other
                // field and above 0 where they can be, or values it works out, each once, in
                // rows of ids of their own.
                Row::Fields(fields) => {
                    fields.check()?;
                    if !lines.insert(fields.id) {
                        return Err(DefinitionError::Fields(fields.id));
                    }
                    for read in fields
                        .fields
                        .iter()
                        .filter_map(|field| field.of.list())
                        .flat_map(|list| list.reads)
                    {
                        let known = list_reads.iter().find(|(id, _)| *id == read.id);
                        if computed.contains(read.id)
                            || known.is_some_and(|(_, operation)| *operation != read.operation)
                        {
                            return Err(DefinitionError::DuplicateComputed(read.id));
                        }
                        if known.is_none() {
                            list_reads.push((read.id, read.operation));
                        }
                    }
                    for field in fields.fields {
                        let holds = match field.of {
                            FieldOf::Worked { id, .. } => worked.insert(id),
                            FieldOf::Control {
                                control, unknown, ..
                            } => {
                                let range = self.number_range(control);
                                shown_in_fields.insert(control)
                                    && range.is_some_and(|(min, max)| {
                                        max > 0.0 && (min == 0.0 || !unknown)
                                    })
                            }
                            FieldOf::Setting(_) => false,
                        };
                        if !holds {
                            return Err(DefinitionError::Fields(fields.id));
                        }
                    }
                }
                // Facts are a utility's, never the edit's.
                Row::Fact(fact) => return Err(DefinitionError::Fact(fact.id)),
                Row::Field(field) => return Err(DefinitionError::FieldRow(field.id)),
                Row::Setting(setting) => {
                    if !settings.insert(setting.id) {
                        return Err(DefinitionError::DuplicateSetting(setting.id));
                    }
                    // A processing tool's are its own, `tools.<tool>.<id>`, with the words
                    // their ids imply.
                    if setting.key.is_some() || setting.words.is_some() {
                        return Err(DefinitionError::ToolSettingKey(setting.id));
                    }
                    setting.check()?;
                }
                // Its settings are the tool's, each once, an L or an L, h and c with the photo,
                // and its picker writes no control.
                Row::Reference {
                    picker,
                    values,
                    photo,
                } => {
                    if !matches!(values.len(), 1 | 3) {
                        return Err(DefinitionError::ReferenceValues(picker));
                    }
                    for id in values.iter().chain([photo]) {
                        if !is_id(id) {
                            return Err(DefinitionError::Id(id));
                        }
                        if !settings.insert(*id) {
                            return Err(DefinitionError::DuplicateSetting(id));
                        }
                    }
                    if self.picker(picker).is_some_and(|p| !p.writes.is_empty()) {
                        return Err(DefinitionError::ReferenceWrites(picker));
                    }
                }
                // What it warns of is what its picker wrote: one of the tool's that writes.
                Row::PickWarnings { picker } => {
                    if !self.picker(picker).is_some_and(|p| !p.writes.is_empty()) {
                        return Err(DefinitionError::PickWarnings(picker));
                    }
                    if !pick_warnings.insert(*picker) {
                        return Err(DefinitionError::PickWarnings(picker));
                    }
                }
                Row::Computed(Computed { id, .. }) => {
                    if !is_id(id) {
                        return Err(DefinitionError::Id(id));
                    }
                    if !computed.insert(*id) || list_reads.iter().any(|(read, _)| read == id) {
                        return Err(DefinitionError::DuplicateComputed(id));
                    }
                }
                _ => {}
            }
            // Readouts stand in the label's place, their ids and their texts' ids their
            // words'. One of a photo mode's reading shows a reading Adjust photo mode of
            // the tool's, with a dash for no reading (decision 139).
            if let Row::Line {
                start,
                readouts: found,
                ..
            } = row
            {
                for readout in *found {
                    let ReadoutDef {
                        id, texts, mode, ..
                    } = *readout;
                    let named = |text: &&str| {
                        is_id(text) && texts.iter().filter(|t| *t == text).count() == 1
                    };
                    let reads = mode.is_none_or(|mode| {
                        self.adjust_mode(mode)
                            .is_some_and(|adjust| adjust.reads.is_some())
                            && texts.contains(&ReadoutDef::NONE)
                    });
                    if matches!(start, LineStart::Label(_))
                        || !is_id(id)
                        || texts.is_empty()
                        || !texts.iter().all(named)
                        || !reads
                        || !readouts.insert(id)
                    {
                        return Err(DefinitionError::Readout(id));
                    }
                }
            }
            if let Some(picker) = row.pickers().find(|id| self.picker(id).is_none()) {
                return Err(DefinitionError::UnknownPicker(picker));
            }
            for &id in row.controls() {
                let Some(control) = self.control(id) else {
                    // A view's coordinate, which only a slider shows.
                    match (row, self.coordinate(id)) {
                        (Row::Slider(_), Some(_)) => continue,
                        (_, Some(_)) => return Err(DefinitionError::Row(id)),
                        (_, None) => return Err(DefinitionError::UnknownControl(id)),
                    }
                };
                let fits = match (row, control.kind) {
                    (Row::Slider(_), ControlKind::Number { .. })
                    | (Row::Toggle { .. } | Row::InvertedToggle { .. }, ControlKind::Bool { .. })
                    | (Row::LensList { .. }, ControlKind::Text { .. })
                    | (
                        Row::Custom {
                            widget: Widget::Equalizer | Widget::HueCurve | Widget::ColourWheels,
                            ..
                        },
                        ControlKind::Number { .. },
                    ) => true,
                    (
                        Row::Custom {
                            widget: Widget::Equalizer | Widget::HueCurve | Widget::ColourWheels,
                            ..
                        },
                        _,
                    ) => false,
                    (Row::Custom { .. }, _) => true,
                    // Its actions write it, whatever its kind.
                    (Row::Line { .. }, _) => true,
                    (Row::Fields(_), ControlKind::Number { .. }) => true,
                    (Row::Choice { style, .. }, ControlKind::Choice { unported, .. }) => {
                        if *style == ChoiceStyle::Segmented && !unported.is_empty() {
                            return Err(DefinitionError::Segmented(id));
                        }
                        true
                    }
                    _ => false,
                };
                if !fits {
                    return Err(DefinitionError::Row(id));
                }
            }
        }
        let rows_of = |id: &str| -> Vec<&Placed> {
            placed
                .iter()
                .filter(|placed| placed.row.controls().contains(&id))
                .collect()
        };
        for control in self.controls {
            // The tonal ranges' graph only reads the controls it names, so it is no row of
            // theirs.
            let all: Vec<&Placed> = (rows_of(control.id).into_iter())
                .filter(|placed| {
                    !matches!(
                        placed.row,
                        Row::Custom {
                            widget: Widget::TonalRanges,
                            ..
                        }
                    )
                })
                .collect();
            // A band graph over controls with rows of their own is a second view of them,
            // the tone equalizer's graph of its bands or the colour equalizer's of its
            // nodes, and so are the colour wheels (decision 138), so only their own rows
            // count; one at most. They are the only widgets allowed so.
            let (custom, own): (Vec<&Placed>, Vec<&Placed>) = all.iter().partition(|placed| {
                matches!(
                    placed.row,
                    Row::Custom {
                        widget: Widget::Equalizer | Widget::HueCurve | Widget::ColourWheels,
                        ..
                    }
                )
            });
            if custom.len() > 1 {
                return Err(DefinitionError::Rows {
                    control: control.id,
                    rows: all.len(),
                });
            }
            let rows = if own.is_empty() { custom } else { own };
            let apart = rows
                .iter()
                .enumerate()
                .all(|(i, a)| rows[i + 1..].iter().all(|b| a.apart(b)));
            // A control in no row of its own shows through the views covering it, or
            // through a preset row that writes it, as White Balance's `light` does
            // through Settings (decision 27).
            let viewed = || {
                self.views
                    .iter()
                    .filter(|view| view.controls.contains(&control.id))
                    .flat_map(|view| view.coordinates)
                    .any(|coordinate| !rows_of(coordinate.id).is_empty())
            };
            let preset_shown = || {
                self.preset_rows
                    .iter()
                    .filter(|preset| preset.controls.contains(&control.id))
                    .any(|preset| {
                        placed.iter().any(|placed| {
                            matches!(placed.row, Row::Preset { preset: id, .. } if *id == preset.id)
                        })
                    })
            };
            // Or in no row at all, where the tool's follow writes it, or where it keeps a
            // value a page of its own leaves out, which then has no row (decision 126).
            let followed = || self.followed.iter().any(|f| f.control == control.id);
            let kept = self.kept.contains(&control.id);
            if kept && !rows.is_empty() {
                return Err(DefinitionError::Kept(control.id));
            }
            if (rows.is_empty() && !viewed() && !preset_shown() && !followed() && !kept) || !apart {
                return Err(DefinitionError::Rows {
                    control: control.id,
                    rows: rows.len(),
                });
            }
        }
        for coordinate in self.views.iter().flat_map(|view| view.coordinates) {
            let rows = rows_of(coordinate.id).len();
            if rows > 1 {
                return Err(DefinitionError::CoordinateRows {
                    coordinate: coordinate.id,
                    rows,
                });
            }
        }
        for preset in self.preset_rows {
            let rows = placed
                .iter()
                .filter(|placed| match placed.row {
                    Row::Preset { preset: id, .. } => *id == preset.id,
                    _ => false,
                })
                .count();
            if rows > 1 {
                return Err(DefinitionError::PresetRows {
                    preset: preset.id,
                    rows,
                });
            }
        }
        // Its pickers' and Adjust photo modes' ids are one namespace, which clients name
        // them by (decision 124).
        let mut modes = BTreeSet::new();
        for mode in self.photo_modes() {
            if !is_id(mode.id()) {
                return Err(DefinitionError::Id(mode.id()));
            }
            if !modes.insert(mode.id()) {
                return Err(DefinitionError::DuplicatePhotoMode(mode.id()));
            }
        }
        // A mode that reads takes its click as its fixed place, never as a gesture of its
        // tool, and leaves the drag free and the secondary press to the photo's menu
        // (decision 139).
        for adjust in self.adjust.iter().filter(|adjust| adjust.reads.is_some()) {
            if adjust.gestures != [Gesture::Click] || !adjust.secondary.is_empty() {
                return Err(DefinitionError::ReadingGestures(adjust.id));
            }
        }
        // A scroll acts on the reading at its place, so a mode that takes it reads.
        if let Some(adjust) = (self.adjust.iter()).find(|a| a.scroll && a.reads.is_none()) {
            return Err(DefinitionError::ScrollReads(adjust.id));
        }
        // An auto adjust picks with a picker of the tool's own (decision 143).
        if let Some(AutoAdjust::Pick(picker)) = self.auto_adjust
            && !self.pickers.contains(picker)
        {
            return Err(DefinitionError::AutoAdjustPicker(picker.id));
        }
        // An auto adjust that computes reads a readout of the tool's, and takes the id of a
        // compute, never the wand's own action (decision 147).
        if let Some(AutoAdjust::Compute(id)) = self.auto_adjust {
            if id == AUTO_ADJUST {
                return Err(DefinitionError::ReservedAction(id));
            }
            if self.readouts.is_empty() {
                return Err(DefinitionError::AutoAdjustCompute(id));
            }
        }
        // The tools its auto adjust excludes: others, each once, a hand-back's ids
        // snake_case, whether it picks or computes (decision 156).
        for (i, excluded) in self.auto_adjust_excludes.iter().enumerate() {
            let tool = excluded.tool;
            let twice = self.auto_adjust_excludes[..i]
                .iter()
                .any(|e| e.tool == tool);
            if self.auto_adjust.is_none() || !is_id(tool) || tool == self.tool.id || twice {
                return Err(DefinitionError::AutoAdjustExcludes(tool));
            }
            if let Some(hand_back) = excluded.hand_back {
                let ids = [hand_back.control, hand_back.option, hand_back.ends];
                if !ids.into_iter().all(is_id) {
                    return Err(DefinitionError::AutoAdjustHandBack(tool));
                }
            }
        }
        for picker in self.pickers {
            self.check_picker(picker, &settings)?;
            // Counted where they are named, so a row naming one twice shows it twice; a
            // drawn preset row's option that turns it on is a place too.
            let in_rows = placed
                .iter()
                .flat_map(|placed| placed.row.pickers())
                .filter(|&id| id == picker.id)
                .count();
            let by_options = self
                .preset_rows
                .iter()
                .filter(|preset| {
                    placed.iter().any(|placed| match placed.row {
                        // The row's own end item for the picker is its place already, the
                        // option another door to it.
                        Row::Preset {
                            preset: id, end, ..
                        } => *id == preset.id && !end.iter().any(|e| e.picker() == Some(picker.id)),
                        _ => false,
                    })
                })
                .flat_map(|preset| preset.pickers)
                .filter(|(_, id)| *id == picker.id)
                .count();
            let rows = in_rows + by_options;
            if rows != 1 {
                return Err(DefinitionError::PickerRows {
                    picker: picker.id,
                    rows,
                });
            }
            // A one-shot picker's button is drawn on a line or a group's header alone, an
            // icon or a text.
            if let Some(face) = picker.once {
                let on_line = placed.iter().any(|placed| {
                    matches!(placed.row, Row::Line { .. } | Row::Group(_))
                        && placed.row.pickers().any(|id| id == picker.id)
                });
                if !on_line || matches!(face, Face::Either(..)) {
                    return Err(DefinitionError::Once(picker.id));
                }
            }
        }
        if !self.show_as.is_empty() {
            runnable.insert(SHOW_AS_SLIDERS);
        }
        // The Temperature Scale's three, for a tool with a temperature slider.
        if self.has_temperature_scale() {
            runnable.extend(TemperatureScale::IDS);
        }
        for item in self.tool.menus {
            let entry = item.entry.actions();
            if let Some(action) = entry.iter().find(|action| !runnable.contains(*action)) {
                return Err(DefinitionError::UnknownMenuAction(action));
            }
            check_section(item)?;
        }
        check_menus(self.tool.menus)?;
        let (header, toolbar) = (self.tool.header.iter(), self.tool.toolbar.iter());
        let unknown = header
            .chain(toolbar)
            .find(|item| !runnable.contains(item.action));
        if let Some(item) = unknown {
            return Err(DefinitionError::UnknownToolbarAction(item.action));
        }
        let buttons: Vec<&str> = (self.rows())
            .flat_map(|row| row.end().iter().filter_map(End::action))
            .filter(|action| matches!(action.face, Face::Icon(_)) && action.menu.is_empty())
            .map(|action| action.id)
            .collect();
        check_toolbar(self.tool.header, None, &[])?;
        check_toolbar(self.tool.toolbar, Some(MOST_ON_TOOLBAR), &buttons)?;
        check_shortcuts(self.tool.shortcuts, &runnable)?;
        self.check_cursors(&runnable)?;
        self.check_well(&runnable)?;
        self.check_main_controls()
    }

    /// Whether the tab `tab` can be shown as sliders and as a view of the tool's own
    /// ([`Self::show_as`]): the tool has a tab strip, or the tab is its only one and untitled
    /// ([`ShowAsTab::UNTITLED`]), whose strip's row holds the switch alone; and the tab holds
    /// one band graph row or colour wheels row, whose every control a slider shows on the tab
    /// too; each colour wheel's in a plain group of its own ([`Group::wheel`]).
    fn shows_two_views(&self, tab: &str) -> bool {
        let rows = (self.tool.tabs.iter())
            .find(|found| found.show_as_name() == tab)
            .map_or(&[][..], |found| found.rows);
        let graphs: Vec<&Row> = (rows.iter())
            .filter(|row| {
                matches!(
                    row,
                    Row::Custom {
                        widget: Widget::Equalizer | Widget::HueCurve | Widget::ColourWheels,
                        ..
                    }
                )
            })
            .collect();
        let [graph] = graphs[..] else {
            return false;
        };
        let wheels_grouped = match graph {
            Row::Custom {
                widget: Widget::ColourWheels,
                controls,
            } => (controls.chunks(3)).all(|wheel| Group::wheel(rows, wheel).is_some()),
            _ => true,
        };
        (self.tool.strip() || tab == ShowAsTab::UNTITLED)
            && !graph.controls().is_empty()
            && (graph.controls().iter()).all(|control| shows_slider(rows, control))
            && wheels_grouped
    }

    /// Whether a mapping row's transfer fits its control: [`Map::Same`] a number, a flag or
    /// a text, [`Map::Factor`] a number by a factor that is finite and not 0,
    /// [`Map::Choice`] a choice whose every option it pairs once with a stored value of its
    /// own.
    fn maps(&self, row: &Mapping) -> bool {
        let Some(control) = self.control(row.control) else {
            return false;
        };
        match (row.map, control.kind) {
            (
                Map::Same,
                ControlKind::Number { .. } | ControlKind::Bool { .. } | ControlKind::Text { .. },
            ) => true,
            (Map::Factor(factor), ControlKind::Number { .. }) => {
                factor.is_finite() && factor != 0.0
            }
            (Map::Choice(pairs), ControlKind::Choice { options, .. }) => {
                let ids: BTreeSet<&str> = pairs.iter().map(|(id, _)| *id).collect();
                let stored: BTreeSet<u32> = pairs.iter().map(|(_, value)| *value).collect();
                pairs.len() == options.len()
                    && ids.len() == pairs.len()
                    && stored.len() == pairs.len()
                    && options.iter().all(|option| ids.contains(option))
            }
            _ => false,
        }
    }

    /// Whether `controls` are four colour wheels' ([`Widget::ColourWheels`]): twelve, each
    /// wheel's Luminance, a percentage, its Hue, in degrees round the circle from 0° to
    /// 360°, and its Chroma, a percentage from 0.
    fn wheels_hold(&self, controls: &[&str]) -> bool {
        let number = |id: &str, unit: Unit| {
            (self.control(id)).and_then(|control| match control.kind {
                ControlKind::Number { min, max, .. } if control.unit == Some(unit) => {
                    Some((min, max))
                }
                _ => None,
            })
        };
        controls.len() == 12
            && controls.chunks(3).all(|wheel| {
                let &[luminance, hue, chroma] = wheel else {
                    return false;
                };
                number(luminance, Unit::Percent).is_some()
                    && number(hue, Unit::Degrees) == Some((0.0, 360.0))
                    && number(chroma, Unit::Percent).is_some_and(|(min, _)| min == 0.0)
            })
    }

    /// Whether a picker's writes are controls of the tool and the settings it reads
    /// are the tool's, `settings` being their ids, each once.
    fn check_picker(
        &self,
        picker: &Picker,
        settings: &BTreeSet<&str>,
    ) -> Result<(), DefinitionError> {
        let writes: BTreeSet<_> = picker.writes.iter().collect();
        let writes_hold = writes.len() == picker.writes.len()
            && picker.writes.iter().all(|id| self.control(id).is_some());
        if !writes_hold {
            return Err(DefinitionError::PickerWrites(picker.id));
        }
        let reads: BTreeSet<_> = picker.settings.iter().collect();
        let reads_hold = reads.len() == picker.settings.len()
            && picker.settings.iter().all(|id| settings.contains(id));
        if !reads_hold {
            return Err(DefinitionError::PickerSettings(picker.id));
        }
        if let Some(words_by) = picker.words_by
            && (self.choice_setting(words_by).is_none() || !reads.contains(&words_by))
        {
            return Err(DefinitionError::WordsBy(picker.id));
        }
        Ok(())
    }

    /// The range of a number control or a coordinate called `id`.
    fn number_range(&self, id: &str) -> Option<(f32, f32)> {
        match self.control(id).map(|control| control.kind) {
            Some(ControlKind::Number { min, max, .. }) => Some((min, max)),
            Some(_) => None,
            None => self.coordinate(id).map(|(view, at)| {
                let coordinate = &view.coordinates[at];
                (coordinate.min, coordinate.max)
            }),
        }
    }

    /// Whether a preset row holds together: options that are ids, each once, some of its
    /// own or those the photo lists ([`PresetRow::listed`]), and controls of the tool,
    /// each once.
    fn check_preset(&self, preset: &PresetRow) -> Result<(), DefinitionError> {
        let options: BTreeSet<_> = preset.options.iter().collect();
        let options_hold = (!preset.options.is_empty() || preset.listed)
            && options.len() == preset.options.len()
            && preset.options.iter().all(|option| is_id(option));
        if !options_hold {
            return Err(DefinitionError::PresetOptions(preset.id));
        }
        let controls: BTreeSet<_> = preset.controls.iter().collect();
        let controls_hold = !preset.controls.is_empty()
            && controls.len() == preset.controls.len()
            && preset.controls.iter().all(|id| self.control(id).is_some());
        if !controls_hold {
            return Err(DefinitionError::PresetControls(preset.id));
        }
        // An option that turns a picker on is one of the row's, once, and names a picker
        // of the tool.
        let turning: BTreeSet<_> = preset.pickers.iter().map(|(option, _)| option).collect();
        let pickers_hold = turning.len() == preset.pickers.len()
            && preset.pickers.iter().all(|(option, picker)| {
                preset.options.contains(option) && self.picker(picker).is_some()
            });
        if !pickers_hold {
            return Err(DefinitionError::PresetPickers(preset.id));
        }
        // The options its layout names are the row's own, and the listed ones need the
        // row to list.
        let layout = preset.layout;
        let named = [
            layout.listed_before,
            layout.separator_before,
            layout.only_matching,
        ];
        let layout_holds = named.iter().flatten().all(|o| preset.options.contains(o))
            && (layout.listed_before.is_none() || preset.listed);
        if !layout_holds {
            return Err(DefinitionError::PresetLayout(preset.id));
        }
        Ok(())
    }

    /// Whether a view holds together: number controls of the tool, each once, and a
    /// coordinate for each, so it can be an invertible change of their coordinates, or
    /// fewer, where the tool's model drops a scale of them, as White Balance's
    /// temperature and tint drop the coefficients' (decision 27).
    fn check_view(&self, view: &View) -> Result<(), DefinitionError> {
        let controls: BTreeSet<_> = view.controls.iter().collect();
        let numbers = view.controls.iter().all(|id| {
            self.control(id)
                .is_some_and(|control| matches!(control.kind, ControlKind::Number { .. }))
        });
        if view.controls.is_empty() || controls.len() != view.controls.len() || !numbers {
            return Err(DefinitionError::ViewControls(view.id));
        }
        if view.coordinates.is_empty() || view.coordinates.len() > view.controls.len() {
            return Err(DefinitionError::ViewCoordinates(view.id));
        }
        Ok(())
    }

    /// Whether rows can follow `control` for the values `is` names: a choice or a toggle
    /// of the tool, values it holds, and none of the rows its own.
    fn check_mode(
        &self,
        control: &'static str,
        is: &[&str],
        rows: &[Row],
    ) -> Result<(), DefinitionError> {
        let values: &[&str] = match self.control(control).map(|found| found.kind) {
            Some(ControlKind::Choice { options, .. }) => options,
            Some(ControlKind::Bool { .. }) => &["false", "true"],
            _ => return Err(DefinitionError::Condition(control)),
        };
        let holds = !is.is_empty() && is.iter().all(|value| values.contains(value));
        if !holds || shows(rows, control) {
            return Err(DefinitionError::Condition(control));
        }
        Ok(())
    }
}

impl ToolDefinition {
    /// Whether, on each tab's page, the options groups come last (decision 100): once one
    /// appears, every row after it is one too. A page is the tool's `before` rows, the tab's,
    /// then its `after` rows, as the panel draws it, the rows of a mode, a tab's or a setting's
    /// counting in place.
    pub(super) fn check_options_last(&self) -> Result<(), DefinitionError> {
        let mut rows = Vec::new();
        for tab in self.tabs {
            rows.clear();
            for part in [self.before, tab.rows, self.after] {
                flatten(part, &mut rows);
            }
            options_last(&rows)?;
        }
        Ok(())
    }

    /// Every row in the order the panel lists them, each before the rows inside it, with
    /// where it shows: its tab, its group, its modes and the settings it follows. A lone
    /// tab draws no tab strip, so its rows show beside those before and after it.
    pub(crate) fn placed(&self) -> Vec<Placed<'static>> {
        let mut placed = Vec::new();
        let strip = self.strip();
        let tabs = self.tabs.iter().enumerate();
        let all = std::iter::once((None, self.before))
            .chain(tabs.map(|(i, tab)| (Some(i), tab.rows)))
            .chain(std::iter::once((None, self.after)));
        for (page, rows) in all {
            let at = Where {
                tab: page.filter(|_| strip),
                page,
                ..Where::default()
            };
            place(rows, &at, &mut placed);
        }
        placed
    }
}

/// The first setting that rows follow ([`Row::WhenSetting`]) but that is not sure to show
/// wherever they do, as two settings each among the rows the other hides; none where every
/// such setting shows. `placed` is a page's rows ([`ToolDefinition::placed`]). A setting
/// the page lacks is no concern of this.
pub(crate) fn hidden_setting(placed: &[Placed]) -> Option<&'static str> {
    placed.iter().find_map(|Placed { row, at }| {
        let Row::WhenSetting { setting, .. } = row else {
            return None;
        };
        let its = placed.iter().find_map(|its| match its.row {
            Row::Setting(found) if found.id == *setting => Some(&its.at),
            _ => None,
        })?;
        (!its.shows_wherever(at)).then_some(*setting)
    })
}

/// A row, and where its definition puts it.
pub(crate) struct Placed<'d> {
    pub(crate) row: &'d Row,
    pub(super) at: Where,
}

/// Where a row shows: its tab, `None` for the rows before and after every tab's; its
/// collapsible group, a plain one being always open; each mode it shows in, as the control it follows and the values it
/// shows for, outermost first; and each setting's options it shows for
/// ([`Row::WhenSetting`]), kept apart, as settings and controls are.
#[derive(Clone, Default)]
pub(super) struct Where {
    tab: Option<usize>,
    /// The tab the row is in, a lone one too, which has no strip: `None` for the rows before
    /// and after the tabs.
    page: Option<usize>,
    group: Option<&'static str>,
    pub(super) modes: Vec<Condition>,
    settings: Vec<Condition>,
    /// The tab whose being chosen shows it ([`Row::WhenTab`]), where the row is outside the
    /// notebook.
    when_tab: Option<&'static str>,
    /// The view whose being shown shows it ([`Row::WhenView`]).
    view: Option<OpensIn>,
}

/// A control or a setting rows follow, and the values they show for.
type Condition = (&'static str, &'static [&'static str]);

impl Placed<'_> {
    /// Whether the two rows are never shown at once: one follows a control for values
    /// the other follows it for none of, or they are on two tabs, or shown only while two
    /// tabs are chosen, as a control an instance's tabs share has a row on each (decision
    /// 140).
    fn apart(&self, other: &Placed) -> bool {
        let apart = |ours: &[Condition], theirs: &[Condition]| {
            ours.iter().any(|(control, is)| {
                theirs
                    .iter()
                    .any(|(other, its)| control == other && is.iter().all(|v| !its.contains(v)))
            })
        };
        let (ours, theirs) = (&self.at, &other.at);
        let tabs = matches!((ours.tab, theirs.tab), (Some(a), Some(b)) if a != b);
        let when_tabs = matches!((ours.when_tab, theirs.when_tab), (Some(a), Some(b)) if a != b);
        let views = matches!((ours.view, theirs.view), (Some(a), Some(b)) if a != b);
        apart(&ours.modes, &theirs.modes)
            || apart(&ours.settings, &theirs.settings)
            || tabs
            || when_tabs
            || views
    }
}

impl Where {
    /// Whether a row here shows whenever one at `other` does: on every tab or on its tab,
    /// outside any group or in its group, and in each of these modes because `other` is
    /// in it too, for some of its values only.
    fn shows_wherever(&self, other: &Where) -> bool {
        let tab = self.tab.is_none() || self.tab == other.tab;
        let group = self.group.is_none() || self.group == other.group;
        let when_tab = self.when_tab.is_none() || self.when_tab == other.when_tab;
        let view = self.view.is_none() || self.view == other.view;
        let within = |ours: &[Condition], theirs: &[Condition]| {
            ours.iter().all(|(control, is)| {
                theirs
                    .iter()
                    .any(|(other, its)| control == other && its.iter().all(|v| is.contains(v)))
            })
        };
        tab && group
            && when_tab
            && view
            && within(&self.modes, &other.modes)
            && within(&self.settings, &other.settings)
    }

    /// Whether a row here is on a tab other than `other`'s and shows whenever its own tab
    /// is open, outside any group or mode: a control that rows on another tab may follow,
    /// as the Tone Equalizer shows Zone spread only for some of the filters chosen with
    /// Preserve details, which it places below it.
    fn shows_on_another_tab(&self, other: &Where) -> bool {
        self.tab.is_some()
            && self.tab != other.tab
            && self.group.is_none()
            && self.when_tab.is_none()
            && self.view.is_none()
            && self.modes.is_empty()
            && self.settings.is_empty()
    }
}

/// Places `rows` and the rows inside them, at `at` and inside the groups and modes they
/// are in.
fn place<'d>(rows: &'d [Row], at: &Where, placed: &mut Vec<Placed<'d>>) {
    for row in rows {
        placed.push(Placed {
            row,
            at: at.clone(),
        });
        let mut inside = at.clone();
        match row {
            // A plain group is always open, so only a collapsible or options one hides its rows.
            Row::Group(Group {
                id,
                kind: GroupKind::Collapsible | GroupKind::Options,
                ..
            }) => inside.group = Some(id),
            Row::When { control, is, .. } => inside.modes.push((control, is)),
            Row::WhenTab { tab, .. } => inside.when_tab = Some(tab),
            Row::WhenView { view, .. } => inside.view = Some(*view),
            Row::WhenSetting { setting, is, .. } => inside.settings.push((setting, is)),
            _ => {}
        }
        place(row.rows(), &inside, placed);
    }
}

/// Whether the options groups come last among `rows`, a page's in the order drawn: the first
/// row after an options group that is none is the error.
fn options_last(rows: &[&Row]) -> Result<(), DefinitionError> {
    let is_options =
        |row: &&Row| matches!(row, Row::Group(group) if group.kind == GroupKind::Options);
    let Some(first) = rows.iter().position(is_options) else {
        return Ok(());
    };
    match rows[first..].iter().find(|row| !is_options(row)) {
        None => Ok(()),
        Some(Row::Group(group)) => Err(DefinitionError::OptionsNotLast(group.id)),
        Some(Row::Setting(setting)) => Err(DefinitionError::OptionsNotLast(setting.id)),
        Some(row) => Err(DefinitionError::OptionsNotLast(
            row.controls().first().copied().unwrap_or("row"),
        )),
    }
}

/// `rows` in the order drawn, the rows of a mode, a tab's or a setting's among them in place
/// of it, a group's inside it.
fn flatten<'r>(rows: &'r [Row], out: &mut Vec<&'r Row>) {
    for row in rows {
        match row {
            Row::When { rows, .. }
            | Row::WhenTab { rows, .. }
            | Row::WhenView { rows, .. }
            | Row::WhenSetting { rows, .. } => {
                flatten(rows, out);
            }
            _ => out.push(row),
        }
    }
}

/// Whether `rows`, or the rows inside them, show `control`.
fn shows(rows: &[Row], control: &str) -> bool {
    rows.iter()
        .any(|row| row.controls().contains(&control) || shows(row.rows(), control))
}

/// Whether `rows`, or the rows inside them, have a slider for `control`.
fn shows_slider(rows: &[Row], control: &str) -> bool {
    rows.iter().any(|row| {
        matches!(row, Row::Slider(slider) if slider.control == control)
            || shows_slider(row.rows(), control)
    })
}

/// Whether `rows`, or the rows inside them, show any control or a preset row, which writes
/// controls.
fn holds_control(rows: &[Row]) -> bool {
    rows.iter().any(|row| {
        matches!(row, Row::Preset { .. }) || !row.controls().is_empty() || holds_control(row.rows())
    })
}

/// Whether `rows`, or the rows inside them, show the setting `setting`.
pub(crate) fn shows_setting(rows: &[Row], setting: &str) -> bool {
    rows.iter().any(|row| {
        matches!(row, Row::Setting(found) if found.id == setting)
            || shows_setting(row.rows(), setting)
    })
}

/// Whether a number's range holds together: finite ends in order, and a step that fits.
fn range_holds(min: f32, max: f32, step: f32) -> bool {
    min.is_finite() && max.is_finite() && min < max && step > 0.0 && step <= max - min
}

/// Whether a slider's soft range holds together: finite ends in order, inside the range,
/// as darktable's `dt_bauhaus_slider_set_soft_range` keeps it.
fn soft_holds((low, high): (f32, f32), (min, max): (f32, f32)) -> bool {
    low.is_finite() && high.is_finite() && min <= low && low < high && high <= max
}

impl Control {
    /// Whether the kind holds together, for [`ProcessingDefinition::check`].
    pub(super) fn check_kind(&self) -> Result<(), DefinitionError> {
        let id = self.id;
        match self.kind {
            ControlKind::Number {
                min,
                max,
                step,
                default,
            } => {
                if !range_holds(min, max, step) || !(min..=max).contains(&default) {
                    return Err(DefinitionError::Range(id));
                }
            }
            ControlKind::Choice {
                options,
                default,
                unported,
            } => {
                let unique: BTreeSet<_> = options.iter().collect();
                let holds = !options.is_empty()
                    && unique.len() == options.len()
                    && options.iter().all(|option| is_id(option))
                    && (default as usize) < options.len();
                if !holds {
                    return Err(DefinitionError::Options(id));
                }
                let marked = unported.iter().all(|option| options.contains(option))
                    && !unported.contains(&options[default as usize]);
                if !marked {
                    return Err(DefinitionError::Unported(id));
                }
            }
            ControlKind::Bool { .. } => {}
            ControlKind::Points { default } => {
                if !points_hold(default) {
                    return Err(DefinitionError::Points(id));
                }
            }
            // Its default one of its values, which takes at least one byte.
            ControlKind::Text { default, max_bytes } => {
                if max_bytes == 0 || apertrust_plugin::text::check(default, max_bytes).is_err() {
                    return Err(DefinitionError::Range(id));
                }
            }
        }
        if self.unit.is_some() && !matches!(self.kind, ControlKind::Number { .. }) {
            return Err(DefinitionError::Unit(id));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
