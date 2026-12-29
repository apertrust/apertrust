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

//! A tool's main controls (decision 152; `docs/tools/README.md`, rule 16): the controls,
//! groups and widgets it declares in [`ToolDefinition::main_controls`], which a workspace
//! with Main controls first on shows, the rest behind More, and what the panel shows of
//! them for the tool's values ([`MainControls`]).

use std::collections::BTreeSet;

#[cfg(doc)]
use crate::ToolDefinition;
use crate::{
    ActionEnd, ComputeEnd, Control, ControlKind, Controls, DefinitionError, End, Group, GroupKind,
    ImageContext, LineStart, ModeEnd, ProcessingDefinition, ProcessingTool, Row,
};

/// The control of a tool's Method row, which chooses how the tool works, as Dynamic Range's
/// tone mapper and Demosaic's algorithm: always a main control (rule 7).
pub const METHOD: &str = "method";

/// What a tool shows while its workspace shows main controls first (decision 152), for its
/// values: which of its rows and tabs show, and More (n)'s n. The panel draws from it, so
/// the count follows the tool's mode and method.
///
/// A row shows where it holds a main control, a control of a widget one names (rule 9), or
/// a mode's control off its default (rule 7); a group its main controls name shows whole,
/// a plain one shows the rows of it that show, and a collapsible or options group none
/// names is one closed line (rule 8). Warning lines, pick warnings, readouts and computed
/// values always show (rule 5), and a line with nothing at its start shows with the row
/// above it, whose controls its pickers and modes act on: Levels' pickers under its graph,
/// Curves' Point and Area under the curve, the Tone Equalizer's Adjust on the photo under
/// its bands. A tab shows where a row of it shows for its own sake (rule 3). A row not
/// built yet (rule 6), a control not ported, a choice with no option but its default
/// ported, a setting not kept, a line whose every item is not ported, or the guides, and
/// a row the photo hides ([`ProcessingTool::visible`]), as Exposure's camera rows on a
/// photo with nothing to undo, is hidden and not counted, nor shown by More. Rows shown
/// only for a tab chosen, a view or a setting count as the values show them, whatever the
/// panel's state.
#[derive(Debug, Clone)]
pub struct MainControls {
    /// The rows behind More, each hiding the rows inside it.
    hidden: Vec<&'static Row>,
    /// The rows not built or hidden for the photo, which More does not show either.
    never: Vec<&'static Row>,
    /// Where each of the tabs the tool shows for its values ([`ProcessingTool::tabs`])
    /// shows.
    tabs: Vec<Place>,
    more: usize,
    changed: usize,
}

/// Where a tab shows: first, behind More, or not at all, as nothing of it is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    First,
    More,
    Never,
}

impl MainControls {
    /// What `tool` shows first on the photo `image` while its controls hold `values`,
    /// every control's, the edit's over the defaults, whose defaults for the photo are
    /// `defaults`, as the session reports them: all of it, n 0, where its main controls are
    /// none or hide nothing (rule 2).
    pub fn of(
        tool: &dyn ProcessingTool,
        values: &Controls,
        defaults: &Controls,
        image: &ImageContext,
    ) -> MainControls {
        let definition = tool.definition();
        let tabs = tool.tabs(values);
        let whole = MainControls {
            hidden: Vec::new(),
            never: Vec::new(),
            tabs: vec![Place::First; tabs.len()],
            more: 0,
            changed: 0,
        };
        if definition.tool.main_controls.is_empty() {
            return whole;
        }
        let lists = Lists::new(tool, values, defaults, image);
        let mut walk = Walk::new(&lists, false);
        walk.rows(definition.tool.before, false);
        let (strip, start) = (tabs.len() > 1, walk.above);
        let mut end = None;
        let mut shown = Vec::with_capacity(tabs.len());
        for tab in tabs {
            let mut inner = Walk::new(&lists, start);
            let own = inner.rows(tab.rows, false).own;
            walk.never.extend(inner.never);
            let place = if own || !strip {
                walk.hidden.extend(inner.hidden);
                walk.more += inner.more;
                walk.hides.extend(inner.hides);
                walk.shown.extend(inner.shown);
                end = Some(end == Some(true) || inner.above);
                Place::First
            } else if tab.rows.iter().any(|row| lists.built(row)) {
                walk.more += 1;
                lists.gather(tab.rows, &mut walk.hides);
                Place::More
            } else {
                Place::Never
            };
            shown.push(place);
        }
        walk.above = end.unwrap_or(start);
        walk.rows(definition.tool.after, false);
        if walk.more == 0 {
            return whole;
        }
        let changed = (walk.hides.difference(&walk.shown))
            .filter(|id| lists.differs(id))
            .count();
        MainControls {
            hidden: walk.hidden,
            never: walk.never,
            tabs: shown,
            more: walk.more,
            changed,
        }
    }

    /// Whether `row` shows where the tab and rows around it do: false for one behind More,
    /// and for one More does not show either ([`Self::shows_with_more`]).
    /// `row` is the tool's own, reached through its definition and
    /// [`ProcessingTool::tabs`], since rows are told apart by their place in memory.
    pub fn shows(&self, row: &Row) -> bool {
        self.shows_with_more(row) && !(self.hidden.iter()).any(|hidden| std::ptr::eq(*hidden, row))
    }

    /// Whether `row` shows once More is open, where the tab and rows around it do: false
    /// only for one not built or hidden for the photo, so More adds exactly
    /// [`Self::more`]'s lines.
    pub fn shows_with_more(&self, row: &Row) -> bool {
        !(self.never.iter()).any(|never| std::ptr::eq(*never, row))
    }

    /// Whether the tab `tab` shows, by its place among the tabs the tool shows for its
    /// values (rule 3).
    pub fn shows_tab(&self, tab: usize) -> bool {
        self.tabs.get(tab) == Some(&Place::First)
    }

    /// Whether the tab `tab` shows once More is open: false only for one with nothing
    /// built.
    pub fn shows_tab_with_more(&self, tab: usize) -> bool {
        self.tabs
            .get(tab)
            .is_some_and(|place| *place != Place::Never)
    }

    /// Whether the tab strip shows: more than one tab does (rule 3).
    pub fn strip(&self) -> bool {
        self.tabs
            .iter()
            .filter(|place| **place == Place::First)
            .count()
            > 1
    }

    /// More (n)'s n, the lines More adds: a hidden row, a closed group or a hidden tab one
    /// each (rule 1); 0 for a tool shown whole, with no More line (rule 2).
    pub fn more(&self) -> usize {
        self.more
    }

    /// How many controls behind More hold a value off their default, "· N changed" (rule
    /// 4): edit values only, each once, those of a hidden row, a closed group and a hidden
    /// tab, but for one a row shown holds too; no setting counts, nor a control of a row not
    /// built or hidden for the photo, which More does not show.
    pub fn changed(&self) -> usize {
        self.changed
    }
}

/// What decides whether a row of a tool shows.
struct Lists<'d> {
    tool: &'d dyn ProcessingTool,
    definition: &'static ProcessingDefinition,
    values: &'d Controls,
    image: &'d ImageContext,
    /// Its main controls, and every control of each widget one of them names or holds
    /// (rule 9).
    main: BTreeSet<&'static str>,
    /// The controls rows follow ([`Row::When`]), each a mode (rule 7).
    modes: BTreeSet<&'static str>,
    /// Each control's untouched value for the photo, the tool's `defaults`.
    defaults: Controls,
}

impl<'d> Lists<'d> {
    fn new(
        tool: &'d dyn ProcessingTool,
        values: &'d Controls,
        defaults: &Controls,
        image: &'d ImageContext,
    ) -> Self {
        let definition = tool.definition();
        let listed = definition.tool.main_controls;
        let mut main: BTreeSet<&'static str> = listed.iter().copied().collect();
        let mut modes = BTreeSet::new();
        for row in definition.rows() {
            match row {
                Row::Custom { widget, controls }
                    if listed.contains(&widget.id())
                        || controls.iter().any(|id| listed.contains(id)) =>
                {
                    main.extend(controls.iter().copied());
                }
                Row::When { control, .. } => {
                    modes.insert(*control);
                }
                _ => {}
            }
        }
        Lists {
            tool,
            definition,
            values,
            image,
            main,
            modes,
            defaults: defaults.clone(),
        }
    }

    fn listed(&self, id: &str) -> bool {
        self.definition.tool.main_controls.contains(&id)
    }

    /// Whether `row`, no group, shows for its own sake: it holds a main control, or the
    /// control of a mode off its default (rule 7), or its main controls name it.
    fn named(&self, row: &Row) -> bool {
        match row {
            Row::Custom { widget, controls } => {
                self.listed(widget.id()) || controls.iter().any(|id| self.main.contains(id))
            }
            Row::Preset { preset, .. } => self.listed(preset),
            Row::Line {
                start: LineStart::Label(label),
                ..
            } => self.listed(label),
            _ => (row.controls().iter()).any(|id| self.main.contains(id) || self.off(id)),
        }
    }

    /// Whether the mode `control` is off its default, the photo's.
    fn off(&self, control: &str) -> bool {
        self.modes.contains(control) && self.differs(control)
    }

    /// Whether the control `control` holds a value off its default, the photo's.
    fn differs(&self, control: &str) -> bool {
        (self.values.get(control)).is_some_and(|value| self.defaults.get(control) != Some(value))
    }

    /// Adds to `into` the controls of the rows in `rows`, at any depth, that are built and
    /// drawn for these values: a mode's only while it holds, those shown only for a tab, a
    /// view or a setting as the values show them.
    fn gather(&self, rows: &'static [Row], into: &mut BTreeSet<&'static str>) {
        for row in rows {
            match row {
                Row::When { control, is, .. } if !self.holds(control, is) => {}
                _ if !self.built(row) => {}
                _ => {
                    into.extend(row.controls().iter().copied());
                    self.gather(row.rows(), into);
                }
            }
        }
    }

    /// Whether rows following `control` show: it holds one of the values `is` names.
    fn holds(&self, control: &str, is: &[&str]) -> bool {
        let Some(found) = self.definition.control(control) else {
            return false;
        };
        let value = (self.values.get(control).cloned()).unwrap_or_else(|| found.default());
        is.contains(&found.text(&value).as_str())
    }

    /// Whether `row` is built (rule 6) and shows on the photo ([`ProcessingTool::visible`]):
    /// a group or a mode with such a row inside it.
    fn built(&self, row: &Row) -> bool {
        match row {
            Row::Slider(_)
            | Row::Choice { .. }
            | Row::LensList { .. }
            | Row::Toggle { .. }
            | Row::InvertedToggle { .. }
            | Row::Line {
                start: LineStart::Control(_),
                ..
            } => !(row.controls().iter()).all(|id| {
                !self.tool.visible(id, self.image)
                    || self.definition.control(id).is_some_and(unbuilt)
            }),
            Row::Group(_)
            | Row::When { .. }
            | Row::WhenTab { .. }
            | Row::WhenView { .. }
            | Row::WhenSetting { .. } => row.rows().iter().any(|row| self.built(row)),
            // A warning line is built whatever its end items, which it may have none of.
            Row::Line {
                start: LineStart::Warning(_),
                ..
            } => true,
            Row::Line { end, .. } => end.iter().any(ported),
            Row::Setting(setting) => {
                crate::settings::setting(self.definition.tool.id, setting.id).is_some()
            }
            Row::Custom { .. }
            | Row::Preset { .. }
            | Row::Fields(_)
            | Row::Computed(_)
            | Row::Reference { .. }
            | Row::PickWarnings { .. }
            | Row::Fact(_)
            | Row::Field(_) => true,
        }
    }
}

/// Whether a control is not built yet (rule 6): not ported, or a choice with nothing to
/// choose but its default, its other options not ported, as Vignetting's dithering.
fn unbuilt(control: &Control) -> bool {
    let only_default = match control.kind {
        ControlKind::Choice {
            options,
            default,
            unported,
        } => (options.iter().enumerate())
            .all(|(at, option)| at == default as usize || unported.contains(option)),
        ControlKind::Number { .. }
        | ControlKind::Bool { .. }
        | ControlKind::Points { .. }
        | ControlKind::Text { .. } => false,
    };
    control.unported || only_default
}

/// Whether an end item is built: every one but an action, mode or compute not ported.
fn ported(end: &End) -> bool {
    match end {
        End::Action(ActionEnd { unported, .. })
        | End::Mode(ModeEnd { unported, .. })
        | End::Compute(ComputeEnd { unported, .. }) => !unported,
        End::Picker(_) | End::Warning(_) | End::Show(_) | End::View(_) => true,
    }
}

/// Whether rows show: some of them, and some for their own sake.
#[derive(Clone, Copy, Default)]
struct Shows {
    shown: bool,
    own: bool,
}

/// A walk through a page's rows, hiding and counting what is behind More, and leaving out
/// what never shows.
struct Walk<'l, 'd> {
    lists: &'l Lists<'d>,
    hidden: Vec<&'static Row>,
    never: Vec<&'static Row>,
    more: usize,
    /// Whether the last row reached shows, for a line after it with nothing at its start.
    above: bool,
    /// The controls of the rows hidden behind More, and those of the rows shown, which
    /// count the controls changed.
    hides: BTreeSet<&'static str>,
    shown: BTreeSet<&'static str>,
}

impl<'l, 'd> Walk<'l, 'd> {
    fn new(lists: &'l Lists<'d>, above: bool) -> Self {
        Walk {
            lists,
            hidden: Vec::new(),
            never: Vec::new(),
            more: 0,
            above,
            hides: BTreeSet::new(),
            shown: BTreeSet::new(),
        }
    }

    /// Walks `rows`, inside a group the main controls name where `whole`.
    fn rows(&mut self, rows: &'static [Row], whole: bool) -> Shows {
        let mut all = Shows::default();
        for row in rows {
            let shows = self.row(row, whole);
            all.shown |= shows.shown;
            all.own |= shows.own;
        }
        all
    }

    fn row(&mut self, row: &'static Row, whole: bool) -> Shows {
        match row {
            Row::When { control, is, rows } if self.lists.holds(control, is) => {
                self.rows(rows, whole)
            }
            // Not drawn for these values, More or not.
            Row::When { .. } => Shows::default(),
            Row::WhenTab { rows, .. }
            | Row::WhenView { rows, .. }
            | Row::WhenSetting { rows, .. } => self.rows(rows, whole),
            Row::Group(group) => self.group(row, group, whole),
            _ => self.line(row, whole),
        }
    }

    /// A group: shown whole where named, a plain one's title over the rows of it that show,
    /// or one closed line (rule 8).
    fn group(&mut self, row: &'static Row, group: &Group, whole: bool) -> Shows {
        let named = self.lists.listed(group.id);
        match group.kind {
            GroupKind::Plain => {
                let inner = self.rows(group.rows, whole || named);
                // Its title is no line of its own: it goes with its rows.
                if !inner.shown && self.lists.built(row) {
                    self.hidden.push(row);
                } else if !inner.shown {
                    self.never.push(row);
                }
                Shows {
                    shown: inner.shown,
                    own: inner.own || named,
                }
            }
            GroupKind::Collapsible if whole || named => {
                self.rows(group.rows, true);
                Shows {
                    shown: true,
                    own: named,
                }
            }
            GroupKind::Collapsible | GroupKind::Options => {
                self.hide(row, self.lists.built(row));
                Shows::default()
            }
        }
    }

    /// A row that is no group nor mode: one line.
    fn line(&mut self, row: &'static Row, whole: bool) -> Shows {
        let (shown, own) = match row {
            // Never hidden (rule 5).
            Row::Line {
                start: LineStart::Warning(_),
                ..
            }
            | Row::Line {
                readouts: [_, ..], ..
            }
            | Row::PickWarnings { .. }
            | Row::Computed(_) => (true, false),
            Row::Line {
                start: LineStart::None | LineStart::Spread | LineStart::CurveReadout,
                ..
            } => (whole || self.above, false),
            _ => {
                let own = self.lists.named(row);
                (whole || own, own)
            }
        };
        let built = self.lists.built(row);
        let shown = shown && built;
        if shown {
            self.shown.extend(row.controls().iter().copied());
        } else {
            self.hide(row, built);
        }
        self.above = shown;
        Shows {
            shown,
            own: own && shown,
        }
    }

    /// Hides `row` behind More, a line of n, where `counted`, leaving out the rows inside
    /// it More never shows; otherwise leaves it out.
    fn hide(&mut self, row: &'static Row, counted: bool) {
        if counted {
            self.hidden.push(row);
            self.more += 1;
            self.lists
                .gather(std::slice::from_ref(row), &mut self.hides);
            self.leave_out(row.rows());
        } else {
            self.never.push(row);
        }
        self.above = false;
    }

    /// Leaves out the rows in `rows`, at any depth, not built or hidden for the photo.
    fn leave_out(&mut self, rows: &'static [Row]) {
        for row in rows {
            if self.lists.built(row) {
                self.leave_out(row.rows());
            } else {
                self.never.push(row);
            }
        }
    }
}

impl ProcessingDefinition {
    /// Whether its main controls hold together (decision 152): each names a row of its
    /// page, a control, preset row or coordinate a row shows, a group, a line's label or
    /// a widget, outside its options groups, and none an options group or a row only
    /// inside one, never shown first (rule 8); and a tool with a Method row lists it
    /// (rule 7). An empty list, the tool shown whole, always does.
    pub(crate) fn check_main_controls(&self) -> Result<(), DefinitionError> {
        let main = self.tool.main_controls;
        if main.is_empty() {
            return Ok(());
        }
        let mut inside = Vec::new();
        for row in self.rows() {
            if let Row::Group(group) = row
                && group.kind == GroupKind::Options
            {
                within(group.rows, &mut inside);
            }
        }
        let mut named = BTreeSet::new();
        let mut options = BTreeSet::new();
        let mut method = false;
        for row in self.rows() {
            method |= row.controls().contains(&METHOD);
            let in_options = matches!(row, Row::Group(group) if group.kind == GroupKind::Options)
                || inside.iter().any(|inside| std::ptr::eq(*inside, row));
            let names = if in_options { &mut options } else { &mut named };
            names.extend(row.controls());
            match row {
                Row::Group(group) => {
                    names.insert(group.id);
                }
                Row::Preset { preset, .. } => {
                    names.insert(preset);
                }
                Row::Line {
                    start: LineStart::Label(label),
                    ..
                } => {
                    names.insert(label);
                }
                Row::Custom { widget, .. } => {
                    names.insert(widget.id());
                }
                _ => {}
            }
        }
        for &id in main {
            if !named.contains(id) && options.contains(id) {
                return Err(DefinitionError::MainControlOptions(id));
            } else if !named.contains(id) {
                return Err(DefinitionError::MainControlUnknown(id));
            }
        }
        if method && !main.contains(&METHOD) {
            return Err(DefinitionError::MainControlsMethod);
        }
        Ok(())
    }
}

/// Every row inside `rows`, at any depth, into `out`.
fn within(rows: &'static [Row], out: &mut Vec<&'static Row>) {
    for row in rows {
        out.push(row);
        within(row.rows(), out);
    }
}

#[cfg(test)]
mod tests;
