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

//! The edit's history as the app words and draws it (`docs/history.md`, In the app;
//! decision 78): the History tab, and what Undo and Redo would do, named as History
//! names a step, for Edit's items.
//!
//! A step with a note reads its note, Reset's among them, and one without its tool's
//! title; a batch, the steps one change made on several tools, its note, else the name
//! of its first step the app knows and how many more it knows; a `GoTo` taken back or put back, Go to Step. darktable's
//! label after a • and a layer after a · join a tool's title with layers (Phase 4).
//!
//! **The section** lists the mirror's `History` as darktable's history module lists its
//! stack (`src/libs/history.c`, `gui_update`), the wireframe's History frame:
//!
//! - a line per step, newest at the top, numbered from 1, its tool's name, as
//!   darktable's history item reads, even with a note, Reset's reading Reset, then what
//!   changed in the small text, as the board "Photo · History tab: one line says what
//!   changed" draws it, and its source's tag at its end only where it is not the
//!   person's own (Auto, Style, Assistant); the end's line chosen, on `list_chosen`, as
//!   darktable's active item, and the steps after it in the secondary text, which
//!   darktable draws as any other (`docs/history.md`, Against darktable), the undone mark
//!   under them;
//! - a batch, one change's steps on several tools, one closed line, a group: its note
//!   or how many tools, its steps' numbers as a range, its tools' titles, its source;
//!   the chevron, or →, opens it, its steps indented under it, and it opens itself when
//!   the end lands inside it; a click on it goes to its last step, as Undo moves it whole.
//!   Closed with the end inside it, it is the end's line, the undone mark under it.
//!   Which groups are open the app keeps while it runs, never saved;
//! - a heading over each day's steps, from their clocks: Today, Yesterday with its date,
//!   then the date, in the interface's language; No date over steps of unknown time under
//!   a day's;
//! - the rail down the lines' start (`Rail`): a dot a step, a square a group, Reset's
//!   glyph, the end a larger filled dot, or square, the undone steps hollow on a dashed
//!   rail;
//! - then a new photo's default steps, 1 to n, one closed group, Defaults, which opens as
//!   a batch does, its steps numbered and with no tag, and Original, 0, chosen at end 0;
//! - a step's tooltip: a small table, a row for each control it changed, its label, its
//!   value before, an arrow and its value after as its row writes them, in lined-up
//!   columns, then its note, who made it and when apart, on the local clock in the
//!   interface's language; a group's, its steps' rows under each tool's title; a
//!   default step's who and when alone;
//! - a click on a step goes to it (`Command::GoTo`, [`Action::GoTo`] from the list), a
//!   default step among them, on a
//!   group's line, the Defaults' among them, to its last step, and on Original to
//!   Original, but on where the end is, which changes nothing, as darktable's click on its
//!   active item; Shift-click on a step opens its tool's section ([`Action::Open`]), as
//!   darktable's Shift-click focuses it;
//! - a step's menu (decision 91), the app's own, by a right-click, Control-click on the
//!   Mac, Shift+F10, the Menu key or a screen reader's ShowContextMenu on its line
//!   ([`Action::Menu`]): Go to Step, Show Tool, Compress up to Here and Truncate after
//!   Here, which the shell opens and runs on the step (`menus::Place::Step`,
//!   [`stepping`]);
//! - the keys, a tree's: ↑ and ↓ move between the lines, → opens a group, or goes into
//!   one open, ← closes it, or goes from a line inside it to it, Home to the newest line
//!   and End to Original, a key with nothing to do keeping the focus; Enter does what a
//!   click does, Shift+Enter what Shift-click does. To screen readers a tree of items,
//!   each named by its number and name, a group by its numbers, name and tools, its
//!   tooltip its description, the end selected, each saying where it is among its level's,
//!   a group expanded or not, offering Expand or Collapse, its Click going to its last
//!   step as a click does, the lines inside one a level down in a group of their own; the
//!   day headings named, never focused;
//! - its header, every tool's, from its declaration (decision 93; [`tab`]): ↺, Reset Edit,
//!   which resets the edit as one step; the header stays at the top of the tab while the
//!   list scrolls under it, and the end is scrolled into sight whenever it moves, while
//!   History is alone in its tab ([`HistoryTool::alone`]);
//! - its ⋯, the items it declares, registry actions the menu builder lists
//!   (`menus::options`): Compress History, darktable's compress history stack; Truncate
//!   History, darktable's Ctrl-click on it, an item of its own; Create a Style…, which
//!   opens its dialog (`styles`); and Discard History…, which asks first, as Edit's does,
//!   each available as [`options`] says;
//! - the rocker at the end of a step's line of a tool that is not always on, switched or on
//!   by default, under the pointer or with the focus, none at rest (decision 115): the
//!   header rocker's second control, the same `Rocker`, On or Off as the tool renders, a
//!   click, Space or Enter turning it on or off as the header's does ([`Action::Enable`],
//!   `Command::Enable`), the tool's name struck through on its lines while it is off; none
//!   on a step of an always-on tool, nor on one after the history's end.
//!

use std::collections::HashSet;
use std::sync::Arc;

use apertrust_engine::session::{
    BatchId, Command, ControlChange, ControlValue, History, HistoryStep, Mark, Move, Note, StepId,
    StepSource, ToolChange,
};
use apertrust_tools::utility::UtilityDefinition;
use apertrust_tools::{
    ControlKind, ProcessingDefinition, ProcessingTool, Row, Slider, Widget, messages,
};
use apertrust_ui::components::{
    PanelBody, Rail, RailLine, RailNode, Rocker, RockerForm, context_click, focus_ring_centred,
    menu_asked, section_body,
};
use apertrust_ui::i18n::{Args, local_day};
use apertrust_ui::{Icon, Translator, fonts, theme, translator};
use eframe::egui::{self, FontId, Key, Modifiers, Role, Sense, UiBuilder, WidgetInfo, pos2, vec2};

use crate::actions::Stepping;
use crate::menus::Steps;
use crate::tools::{Applied, Head, Pressed};
use crate::utility::{Context, UtilityTool};

/// The section's id, by which settings keep whether it is open.
pub const ID: &str = "history";

/// What separates the parts of a tooltip's line, as the wireframe writes it.
const SEPARATOR: &str = " · ";

/// What the user did in the section's list this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Go to a step, or to Original with `None`: `Command::GoTo`, which History's body sends
    /// ([`HistoryTool`]).
    GoTo(Option<StepId>),
    /// Open this tool's section in the Tools panel.
    Open(&'static str),
    /// The rocker on this tool's line clicked (decision 115): the tool turned on or off, its
    /// values kept, as its rocker turns it, `Command::Enable`.
    Enable { tool: &'static str, on: bool },
    /// A step's menu asked for on its line (decision 91), which the shell opens.
    Menu(StepMenu),
}

/// A History step's menu as its line asks for it (decision 91): the step, by its id and
/// number, the tool Show Tool opens, as Shift-click does, where it hangs from and the line
/// the focus goes back to as it closes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepMenu {
    pub step: StepId,
    pub number: usize,
    pub tool: Option<&'static str>,
    /// The point right-clicked, or the line's bottom left where the keys asked.
    pub at: egui::Pos2,
    pub line: egui::Id,
}

/// What a step's menu's items can do on `step` of `history`, the open photo's, `tool`
/// whether it has one Show Tool opens (`actions::Stepping`): Go to Step anywhere but the
/// end, Truncate after Here where a step follows it, which it drops, a default one among
/// them (decision 78). None where the history no longer holds the step, and nothing runs.
pub fn stepping(history: Option<&History>, step: StepId, tool: bool) -> Option<Stepping> {
    let history = history?;
    let at = history.steps.iter().position(|s| s.id == step)?;
    Some(Stepping {
        end: at + 1 == history.end,
        tool,
        truncate: at + 1 < history.steps.len(),
    })
}

/// What the section's ⋯ items can do now ([`options`]), each drawn disabled where it
/// cannot, as the actions' state carries them (`actions::State`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub compress: bool,
    pub truncate: bool,
    pub discard: bool,
    /// Whether the edit is open for viewing only because part of its history cannot be
    /// read, which Discard History starts afresh, its tip saying so.
    pub unreadable: bool,
    /// Whether Discard History cannot run only because it would ask and the platform shows
    /// no alert, its tip saying so; the app's to set.
    pub no_alert: bool,
}

/// Why Discard History… cannot run, where only the platform's missing alert stops it
/// (`options.no_alert`): with the question on, turning it off lets it run; on an
/// unreadable edit, which always asks, nothing does. None where it can run, or cannot for
/// another reason.
pub fn discard_why(options: Options) -> Option<&'static str> {
    match (options.no_alert, options.unreadable) {
        (false, _) => None,
        (true, false) => Some("history-discard-no-alert"),
        (true, true) => Some("history-discard-no-alert-unreadable"),
    }
}

/// What Compress History, Truncate History and Discard History can do on `history`, the
/// open photo's, where it `takes` edits, live and not open for viewing only, or is open
/// for viewing only because part of its history cannot be read, `unreadable`, which
/// Discard History alone is taken on, starting it afresh (decision 78). Each is offered
/// only where the history shows it has something to do, from what `History` tells:
///
/// - Compress History where a step follows the end, which it drops, a default one among
///   them, or a step is not a default one: a history of default steps alone with the end
///   after them is compressed already. It may still find nothing to do, each tool's step
///   up to the end its last and none empty, which `History` does not tell; the session
///   then records nothing.
/// - Truncate History where a step follows the end, which it would drop, a default one
///   among them.
/// - Discard History where the end lies before a step, or a step is not a default one: a
///   history of default steps alone with the end after them is a new photo's, which it
///   leaves as it is. Always on an `unreadable` edit.
pub fn options(history: Option<&History>, takes: bool, unreadable: bool) -> Options {
    let Some(history) = history else {
        return Options {
            discard: unreadable,
            unreadable,
            ..Options::default()
        };
    };
    let own = |step: &Arc<HistoryStep>| step.source != StepSource::Default;
    let end = history.end.min(history.steps.len());
    let after = end < history.steps.len();
    let compress = takes && (after || history.steps.iter().any(own));
    Options {
        compress,
        truncate: takes && after,
        discard: unreadable || (takes && compress),
        unreadable,
        no_alert: false,
    }
}

/// Where a line stands in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A step, numbered from 1: `applied` while it is at or under the end, and `end` the
    /// last applied.
    Step {
        id: StepId,
        number: usize,
        applied: bool,
        end: bool,
    },
    /// A batch's line, its group's, or the Defaults', the default steps': its steps
    /// numbered `first` to `last`, the last's id `last_id`, which a click goes to; `applied`
    /// while its first is at or under the end, and `end` where the end is its last, which
    /// it shows while closed.
    Batch {
        last_id: StepId,
        first: usize,
        last: usize,
        applied: bool,
        end: bool,
    },
    /// Original, 0: `there` and `end` at end 0.
    Original { end: bool, there: bool },
}

/// A group of lines shown as one that opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupKey {
    /// A batch's steps.
    Batch(BatchId),
    /// A new photo's default steps.
    Defaults,
}

/// What a line is, which keeps its widget's id, and so its focus, whatever opens or
/// closes over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineKey {
    Step(StepId),
    Group(GroupKey),
    Original,
}

/// One line of the list, in the interface's words.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub place: Place,
    pub key: LineKey,
    pub name: String,
    /// What changed, after the name in the small text, cut at its end where the line has no
    /// room; none where there is nothing to say, as on a default step. A group's, its
    /// tools or how many.
    pub change: Option<String>,
    /// What changed as screen readers hear it in the step's name, its values before and
    /// after, since they have no tooltip to rest on.
    pub heard: Option<String>,
    /// Its source's tag at its end, where it is not the person's own: Auto, Style or
    /// Assistant.
    pub tag: Option<String>,
    pub tip: Tip,
    /// Its node on the rail; a group's is drawn the end's only while it is closed.
    pub node: RailNode,
    /// The tool Shift-click and a step's Show Tool open; none where the app does not know
    /// it, as an operation's unowned parameters or a newer build's tool.
    pub tool: Option<&'static str>,
    /// A step's one tool the app knows, whose rocker at the line's end toggles it where it is
    /// not always on (decision 115), its name struck through while it is off; none on
    /// Reset's, a group's line or Original, nor where the app does not know it.
    pub rocker: Option<&'static str>,
}

/// What the list holds, newest first, worded once for a history ([`kept`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// A day's heading, over its steps.
    Day(String),
    Line(Line),
    /// A group: its line, and the lines it holds, newest first. `holds_end` where the end
    /// is inside it, under its last step, where it opens itself.
    Group {
        key: GroupKey,
        line: Line,
        lines: Vec<Line>,
        holds_end: bool,
    },
}

/// A history's list as the section draws it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Listed {
    pub entries: Vec<Entry>,
    /// How many steps are undone.
    pub undone: usize,
}

impl Listed {
    /// Every line, a group's and those it holds after it, in the list's order.
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.entries.iter().flat_map(|entry| {
            let (line, inside): (Option<&Line>, &[Line]) = match entry {
                Entry::Day(_) => (None, &[]),
                Entry::Line(line) => (Some(line), &[]),
                Entry::Group { line, lines, .. } => (Some(line), lines),
            };
            line.into_iter().chain(inside)
        })
    }
}

/// A line's tooltip.
#[derive(Clone, Debug, PartialEq)]
pub enum Tip {
    /// Words alone: Original's.
    Text(String),
    /// A step's: each tool's changes, then who made it and when, each part apart
    /// ("You", "21/10/2026, 17:52").
    Changes {
        tools: Vec<Changed>,
        by: Vec<String>,
    },
}

/// What a step changed of one tool, for its tooltip.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    /// The tool's title, over its rows where the step touched several tools.
    pub heading: Option<String>,
    pub rows: Vec<TipRow>,
}

/// One row of a step's tooltip.
#[derive(Clone, Debug, PartialEq)]
pub enum TipRow {
    /// A control's label, and its value before and after as its row writes them.
    Value {
        label: String,
        before: String,
        after: String,
    },
    /// Something said whole: a control kept, released or set by Auto.
    Said(String),
}

impl Tip {
    /// What screen readers hear of it, plain text in the order it is drawn: "Exposure,
    /// +0.700 EV to +1.200 EV; You, 21/10/2026, 17:52".
    pub fn said(&self, tr: &Translator) -> String {
        let (tools, by) = match self {
            Tip::Text(text) => return text.clone(),
            Tip::Changes { tools, by } => (tools, by),
        };
        let mut parts = Vec::new();
        for changed in tools {
            parts.extend(changed.heading.clone());
            for row in &changed.rows {
                parts.push(match row {
                    TipRow::Value {
                        label,
                        before,
                        after,
                    } => {
                        let mut args = Args::new();
                        args.set("control", label.as_str());
                        args.set("before", before.as_str());
                        args.set("after", after.as_str());
                        tr.text_with("history-said-change", Some(&args))
                    }
                    TipRow::Said(said) => said.clone(),
                });
            }
        }
        parts.push(by.join(", "));
        parts.join("; ")
    }
}

impl Line {
    /// Its number: a step's, and Original's 0; a group's line has none.
    fn number(&self) -> Option<usize> {
        match self.place {
            Place::Step { number, .. } => Some(number),
            Place::Original { .. } => Some(0),
            Place::Batch { .. } => None,
        }
    }

    /// Its numbers as its line writes them: a step's, Original's 0, a batch's first and
    /// last with an en dash between, "12–16".
    fn numbers(&self, tr: &Translator) -> Option<String> {
        let number = |n: usize| tr.format_number(n as f64, 0, false);
        match self.place {
            Place::Batch { first, last, .. } => Some(range(&number(first), &number(last))),
            _ => self.number().map(number),
        }
    }

    /// Whether it is the end's line: Original at end 0; a group's line where the end is its
    /// last. A group's line is drawn chosen only while it is closed.
    fn end(&self) -> bool {
        matches!(
            self.place,
            Place::Step { end: true, .. }
                | Place::Batch { end: true, .. }
                | Place::Original { end: true, .. }
        )
    }

    /// Whether it is a group's line, which opens.
    fn group(&self) -> bool {
        matches!(self.place, Place::Batch { .. })
    }

    /// Whether it takes a click or a Shift-click, which its hover band says: a click going
    /// somewhere while the photo takes edits (`editable`), or a Shift-click opening its
    /// tool, whatever the photo. A group's line always takes one,
    /// on its chevron. Original, the end already there, takes neither.
    fn takes(&self, editable: bool) -> bool {
        (editable && !self.there()) || self.tool.is_some() || self.group()
    }

    /// Whether a click goes nowhere: on the end's line, or on Original while the end is
    /// there.
    fn there(&self) -> bool {
        match self.place {
            Place::Step { end, .. } | Place::Batch { end, .. } => end,
            Place::Original { there, .. } => there,
        }
    }

    /// Whether it is a step after the end, greyed; a batch whose every step is.
    fn greyed(&self) -> bool {
        matches!(
            self.place,
            Place::Step { applied: false, .. } | Place::Batch { applied: false, .. }
        )
    }

    /// What a click on it asks for, Shift held or not, where the photo takes edits
    /// (`editable`).
    fn clicked(&self, shift: bool, editable: bool) -> Option<Action> {
        match self.place {
            Place::Step { .. } if shift => self.tool.map(Action::Open),
            _ if shift => None,
            // The end where it is changes nothing, as darktable's click on its active item.
            _ if self.there() || !editable => None,
            Place::Step { id, .. } => Some(Action::GoTo(Some(id))),
            // A group's line goes to its last step, as Undo and Redo move a batch whole.
            Place::Batch { last_id, .. } => Some(Action::GoTo(Some(last_id))),
            Place::Original { .. } => Some(Action::GoTo(None)),
        }
    }
}

/// A range of numbers, its first and last with an en dash between.
fn range(first: &str, last: &str) -> String {
    format!("{first}\u{2013}{last}")
}

/// The list from `history`, the open photo's, in `tr`'s words: its steps newest first, a
/// batch's as a group, with a heading over each day's, then the Defaults group, a new
/// photo's default steps, also newest first, then Original; Original alone with no
/// history. `today` is the
/// local calendar's day now ([`local_day`]), which the headings count back from. `tools`
/// are the session's, whose titles, controls and rows word the lines.
pub fn listed(
    history: Option<&History>,
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
    today: i32,
) -> Listed {
    let mut entries = Vec::new();
    let end = history.map_or(0, |h| h.end);
    let mut day = None;
    if let Some(history) = history {
        let steps = &history.steps;
        // The default steps, which the log begins with, are the Defaults group.
        let defaults = (steps.iter())
            .take_while(|step| step.source == StepSource::Default)
            .count();
        // Newest first: the steps from `first` to `last`, one change's, each pass.
        let mut next = steps.len();
        while next > defaults {
            let last = next - 1;
            let mut first = last;
            if let Some(batch) = steps[last].batch {
                while first > defaults && steps[first - 1].batch == Some(batch) {
                    first -= 1;
                }
            }
            next = first;
            let newest = &steps[last];
            let on = (newest.clock.when > 0)
                .then(|| local_day(newest.clock.when))
                .flatten();
            // A step of unknown time, under a day's steps, has a heading of its own, No
            // date, never the newer day's; at the top it has none.
            if on != day {
                match on {
                    Some(on) => entries.push(Entry::Day(heading(on, today, tr))),
                    None if !entries.is_empty() => {
                        entries.push(Entry::Day(tr.text("history-day-unknown")));
                    }
                    None => {}
                }
                day = on;
            }
            let lines = (first..=last)
                .rev()
                .map(|index| step_line(&steps[index], index + 1, end, tools, tr));
            match steps[last].batch {
                Some(batch) if first < last => entries.push(Entry::Group {
                    key: GroupKey::Batch(batch),
                    line: batch_line(&steps[first..=last], first + 1, end, tools, tr),
                    // The source is the group's, on its line alone.
                    lines: lines.map(|line| Line { tag: None, ..line }).collect(),
                    holds_end: (first + 1..last + 1).contains(&end),
                }),
                _ => entries.extend(lines.map(Entry::Line)),
            }
        }
        if defaults > 0 {
            entries.push(defaults_group(&steps[..defaults], end, tools, tr));
        }
    }
    let original = end == 0;
    entries.push(Entry::Line(Line {
        place: Place::Original {
            end: original,
            there: end == 0,
        },
        key: LineKey::Original,
        name: tr.text("history-original"),
        change: None,
        heard: None,
        tag: None,
        tip: Tip::Text(tr.text("history-original-tip")),
        node: if original {
            RailNode::End
        } else {
            RailNode::Step
        },
        tool: None,
        rocker: None,
    }));
    Listed {
        entries,
        undone: history.map_or(0, |h| h.steps.len().saturating_sub(h.end)),
    }
}

/// A step's line, numbered `number`, with the end at `end`.
fn step_line(
    step: &HistoryStep,
    number: usize,
    end: usize,
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
) -> Line {
    Line {
        place: Place::Step {
            id: step.id,
            number,
            applied: number <= end,
            end: number == end,
        },
        key: LineKey::Step(step.id),
        name: line_name(step, tools, tr),
        change: summary(step, tools, tr),
        heard: heard(step, tools, tr),
        tag: tag(step.source, tr),
        tip: tip(step, tools, tr),
        node: match () {
            () if is_reset(step) => RailNode::Reset { end: number == end },
            () if number == end => RailNode::End,
            () if number > end => RailNode::Undone,
            () => RailNode::Step,
        },
        tool: (step.changes.iter()).find_map(|change| known(tools, &change.tool)),
        rocker: match &step.changes[..] {
            [change] if !is_reset(step) => known(tools, &change.tool),
            _ => None,
        },
    }
}

/// A batch's line, its `steps` numbered from `first`, with the end at `end`: its note,
/// which its last step carries, else how many tools; its tools' titles in its steps'
/// order; the last step's source; a tooltip with each step's rows under its tool's
/// title, then its note, who and when.
fn batch_line(
    steps: &[Arc<HistoryStep>],
    first: usize,
    end: usize,
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
) -> Line {
    let newest = &steps[steps.len() - 1];
    let last = first + steps.len() - 1;
    let name = match &newest.note {
        Some(note) => noted(note, tr),
        None => {
            let mut args = Args::new();
            args.set("count", steps.len());
            tr.text_with("history-group-tools", Some(&args))
        }
    };
    let titles: Vec<String> = (steps.iter())
        .filter_map(|step| step.changes.first())
        .map(|change| title(tools, &change.tool, tr))
        .collect();
    let mut changed = Vec::new();
    for step in steps {
        for change in &step.changes {
            changed.push(Changed {
                heading: Some(title(tools, &change.tool, tr)),
                rows: change_rows(change, tools, tr),
            });
        }
    }
    let Tip::Changes { by, .. } = tip(newest, tools, tr) else {
        unreachable!("a step's tooltip has its changes")
    };
    let applied = first <= end;
    Line {
        place: Place::Batch {
            last_id: newest.id,
            first,
            last,
            applied,
            end: last == end,
        },
        key: LineKey::Group(GroupKey::Batch(newest.batch.unwrap_or(BatchId(0)))),
        name,
        change: Some(titles.join(", ")),
        heard: None,
        tag: tag(newest.source, tr),
        tip: Tip::Changes { tools: changed, by },
        node: RailNode::Group {
            end: last == end,
            undone: !applied,
        },
        tool: None,
        rocker: None,
    }
}

/// The Defaults group, a new photo's default `steps`, numbered from 1, with the end at
/// `end`: its line, "Defaults", how many tools, its numbers' range, which a click goes to
/// the last of as a batch's does, and the default steps' lines, newest first, as the steps:
/// the first darktable adds, Raw black/white point, just over Original.
fn defaults_group(
    steps: &[Arc<HistoryStep>],
    end: usize,
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
) -> Entry {
    let lines = (1..=steps.len())
        .rev()
        .map(|number| step_line(&steps[number - 1], number, end, tools, tr))
        .collect();
    let newest = &steps[steps.len() - 1];
    let last = steps.len();
    let Tip::Changes { by, .. } = tip(newest, tools, tr) else {
        unreachable!("a step's tooltip has its changes")
    };
    let mut args = Args::new();
    args.set("count", steps.len());
    let applied = end >= 1;
    Entry::Group {
        key: GroupKey::Defaults,
        line: Line {
            place: Place::Batch {
                last_id: newest.id,
                first: 1,
                last,
                applied,
                end: last == end,
            },
            key: LineKey::Group(GroupKey::Defaults),
            name: tr.text("history-defaults"),
            change: Some(tr.text_with("history-defaults-tools", Some(&args))),
            heard: None,
            tag: None,
            tip: Tip::Changes {
                tools: Vec::new(),
                by,
            },
            node: RailNode::Group {
                end: last == end,
                undone: !applied,
            },
            tool: None,
            rocker: None,
        },
        lines,
        holds_end: (1..last).contains(&end),
    }
}

/// A day's heading, `day` counted as [`local_day`] counts it: Today, Yesterday with its
/// date, else its date alone.
fn heading(day: i32, today: i32, tr: &Translator) -> String {
    match today - day {
        0 => tr.text("history-day-today"),
        1 => {
            let mut args = Args::new();
            args.set("date", tr.format_day(day, today));
            tr.text_with("history-day-yesterday", Some(&args))
        }
        _ => tr.format_day(day, today),
    }
}

/// The local calendar's day now, as [`local_day`] counts it, which the day headings count
/// back from.
pub fn today() -> i32 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.map_or(0, |since| since.as_millis() as u64);
    local_day(now).unwrap_or_default()
}

/// A row of the list as drawn this frame, groups open or closed.
#[derive(Clone, Copy, Debug)]
enum Drawn<'a> {
    Day(&'a str),
    /// The space over the Defaults' line.
    Gap,
    Line(Shown<'a>),
    /// The undone mark, under the last undone line shown.
    Undone,
}

/// A line as drawn this frame.
#[derive(Clone, Copy, Debug)]
struct Shown<'a> {
    line: &'a Line,
    /// 0 at the top, 1 inside a group, as AccessKit counts, from 0.
    level: usize,
    /// A group's line: whether it is open.
    open: Option<bool>,
    /// A line inside a group: the group's.
    within: Option<GroupKey>,
    /// Drawn the end's, on `list_chosen`: the end's line, or a closed group's holding
    /// the end.
    chosen: bool,
    /// A closed group's line holding the end, some of its steps undone and out of sight.
    holds: bool,
    /// Where it is among the lines of its level, its group's inside one, from 0, and how
    /// many they are, as screen readers say "3 of 9".
    position: usize,
    set: usize,
    rail: Rail,
}

/// The rows `listed` draws with the groups in `open` open: a group's lines under its own
/// while open, a gap over the Defaults' line, the undone mark under the last undone line,
/// or under a closed group's holding the end, whose undone steps are out of sight, and the
/// rail through them all, dashed under an undone line and through the rows between.
fn drawn<'a>(listed: &'a Listed, open: &HashSet<GroupKey>) -> Vec<Drawn<'a>> {
    let mut rows = Vec::new();
    let shown = |line: &'a Line, level, open: Option<bool>, within, holds_end: bool| {
        let holds = holds_end && open == Some(false);
        Shown {
            line,
            level,
            open,
            within,
            chosen: (line.end() && open != Some(true)) || holds,
            holds,
            position: 0,
            set: 0,
            rail: Rail {
                node: match line.node {
                    RailNode::Group { undone, .. } => RailNode::Group {
                        end: holds || (line.end() && open != Some(true)),
                        undone,
                    },
                    node => node,
                },
                above: RailLine::None,
                below: RailLine::None,
            },
        }
    };
    for entry in &listed.entries {
        match entry {
            Entry::Day(day) => rows.push(Drawn::Day(day)),
            Entry::Line(line) => rows.push(Drawn::Line(shown(line, 0, None, None, false))),
            Entry::Group {
                key,
                line,
                lines,
                holds_end,
            } => {
                let is_open = open.contains(key);
                if *key == GroupKey::Defaults && !rows.is_empty() {
                    rows.push(Drawn::Gap);
                }
                rows.push(Drawn::Line(shown(line, 0, Some(is_open), None, *holds_end)));
                if is_open {
                    let inside = (lines.iter()).map(|line| shown(line, 1, None, Some(*key), false));
                    rows.extend(inside.map(Drawn::Line));
                }
            }
        }
    }
    // Each line's place among its level's, a group's lines among their group's.
    let mut sets: Vec<(usize, Option<GroupKey>, Vec<usize>)> = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        if let Drawn::Line(shown) = row {
            let set = (sets.iter_mut())
                .find(|(level, within, _)| *level == shown.level && *within == shown.within);
            match set {
                Some((_, _, members)) => members.push(at),
                None => sets.push((shown.level, shown.within, vec![at])),
            }
        }
    }
    for (_, _, members) in &sets {
        for (position, &at) in members.iter().enumerate() {
            if let Drawn::Line(shown) = &mut rows[at] {
                shown.position = position;
                shown.set = members.len();
            }
        }
    }
    let last_undone = rows
        .iter()
        .rposition(|row| matches!(row, Drawn::Line(shown) if shown.line.greyed() || shown.holds));
    if let Some(at) = last_undone.filter(|_| listed.undone > 0) {
        rows.insert(at + 1, Drawn::Undone);
    }
    // The rail between the lines: dashed under an undone line, solid else, and through
    // the rows between two lines as under the one above.
    let under = |line: &Line| {
        if line.greyed() {
            RailLine::Dashed
        } else {
            RailLine::Solid
        }
    };
    let lines: Vec<usize> = (rows.iter().enumerate())
        .filter_map(|(at, row)| matches!(row, Drawn::Line(_)).then_some(at))
        .collect();
    let mut above = RailLine::None;
    for (at, row) in rows.iter_mut().enumerate() {
        if let Drawn::Line(shown) = row {
            shown.rail.above = above;
            if lines.last().is_some_and(|&last| last > at) {
                shown.rail.below = under(shown.line);
            }
            above = shown.rail.below;
        }
    }
    rows
}

/// The rail through a row between lines, `rows[at]`: as under the line above it, none
/// where no line is above or below it.
fn through(rows: &[Drawn<'_>], at: usize) -> RailLine {
    let rail = |row: &Drawn<'_>| match row {
        Drawn::Line(shown) => Some(shown.rail.below),
        _ => None,
    };
    let below = rows[at + 1..].iter().any(|row| rail(row).is_some());
    match rows[..at].iter().rev().find_map(rail) {
        Some(above) if below => above,
        _ => RailLine::None,
    }
}

/// History's declaration, among the utilities (decision 93).
pub fn declared() -> &'static UtilityDefinition {
    apertrust_tools::utility::utility(ID).expect("History is built in")
}

/// History as a utility tool (decision 93): its page, the steps as one custom row
/// (`Widget::History`), drawn by the page drawer through its body from the mirror's
/// history, the open photo's, disabled where there is none. A step is gone to only while
/// the photo takes edits, live and not open for viewing only, its `GoTo` sent with the
/// frame's commands; so is a tool turned on or off by the rocker, which the app sends as its
/// rocker's change, the photo's tools that are not always on, on or off as the mirror's
/// values have them, pending changes shown (decision 115).
#[derive(Debug, Default)]
pub struct HistoryTool {
    /// Whether History is alone in its tab, its header at the top ([`tab`]): only then is
    /// its end scrolled into sight as it moves, so it never scrolls a tab it shares away
    /// from the tool being edited, or from a section Export… or a History line revealed.
    pub alone: bool,
}

impl UtilityTool for HistoryTool {
    type Action = Action;

    fn definition(&self) -> &'static UtilityDefinition {
        declared()
    }

    fn body(&mut self, widget: Widget, ui: &mut egui::Ui, cx: &mut Context<'_>) -> Vec<Action> {
        if widget != Widget::History {
            return Vec::new();
        }
        let mirror = cx.mirror();
        let takes = mirror.takes_edits();
        let toggleable: Vec<(&'static str, Applied)> = (mirror.values.tools.iter())
            .filter(|state| !state.always_on)
            .map(|state| (state.tool, Applied::of(state)))
            .collect();
        let history = mirror.history.as_ref();
        let asked = list(
            ui,
            history,
            mirror.tools(),
            &toggleable,
            takes,
            today(),
            self.alone,
        );
        let mut actions = Vec::new();
        for action in asked {
            match action {
                Action::GoTo(step) if takes => cx.commands.push(Command::GoTo { step }),
                Action::GoTo(_) | Action::Enable { .. } if !takes => {}
                other => actions.push(other),
            }
        }
        actions
    }
}

/// Draws the History tab: History's header, every tool's from its declaration, as `head`
/// has it, staying at the top of the tab while `page`, the page drawer's rows of its page,
/// its list, scrolls under it, drawn while the section is open. ↺ runs Reset Edit, drawn
/// disabled unless `resettable`, and ⋯ holds its declared items, opening while `head`
/// says, while there is a history. `below` takes the room left under the page, open or
/// closed. Returns what the header and the page asked for, the page nothing while closed.
pub fn tab<R: Default>(
    ui: &mut egui::Ui,
    head: Head,
    resettable: bool,
    page: impl FnOnce(&mut egui::Ui) -> R,
    below: impl FnOnce(&mut egui::Ui),
) -> (Vec<Pressed>, R) {
    let open = head.open;
    let (mut pressed, mut asked) = (Vec::new(), R::default());
    PanelBody::new()
        .header(|ui| pressed = crate::utility::header(ui, declared(), head, resettable))
        .show(ui, |ui| {
            if open {
                asked = section_body(ui, page);
            }
            below(ui);
        });
    (pressed, asked)
}

/// Draws the section's list, a tree, and returns what a click or a key asked for; the end
/// scrolled into sight as it moves where it `follows` it ([`HistoryTool::alone`]). The
/// rocker is drawn on the lines of the `toggleable` tools, those not always on, each as its
/// header's rocker shows it.
fn list(
    ui: &mut egui::Ui,
    history: Option<&History>,
    tools: &[&dyn ProcessingTool],
    toggleable: &[(&'static str, Applied)],
    editable: bool,
    today: i32,
    follows: bool,
) -> Vec<Action> {
    let words = translator(ui.ctx());
    let listed = kept(ui.ctx(), history, tools, &words, today);
    let base = ui.make_persistent_id("history lines");
    let open_id = base.with("open");
    let mut open: HashSet<GroupKey> = ui.data(|d| d.get_temp(open_id)).unwrap_or_default();
    // The end moved, or another photo's history came: the group it lands inside opens,
    // and it is scrolled into sight.
    let seen_id = base.with("end");
    let seen = history.map(|h| (h.end, h.steps.len(), h.steps.first().map(|s| s.id)));
    let moved =
        ui.data(|d| d.get_temp::<Option<(usize, usize, Option<StepId>)>>(seen_id)) != Some(seen);
    if moved {
        ui.data_mut(|d| d.insert_temp(seen_id, seen));
        for entry in &listed.entries {
            if let Entry::Group {
                key,
                holds_end: true,
                ..
            } = entry
            {
                open.insert(*key);
            }
        }
    }
    let rows = drawn(&listed, &open);
    // Disabled through the list's own builder, so the lines are its children, as screen
    // readers count them.
    let title = words.text("section-history");
    let tree = UiBuilder::new()
        .id_salt("history lines")
        .accessibility_role(Role::Tree)
        .accessibility_label(&title);
    let tree = if history.is_some() {
        tree
    } else {
        tree.disabled()
    };
    let mut pass = Pass {
        order: (rows.iter())
            .filter_map(|row| match row {
                Drawn::Line(shown) => Some(*shown),
                _ => None,
            })
            .collect(),
        // One numbers' column for the whole section, so the names stay put as it scrolls.
        columns: Columns::of(ui.ctx(), &listed, &words),
        rows: &rows,
        undone: listed.undone,
        base,
        editable,
        toggleable,
        moved: moved && follows,
        index: 0,
        actions: Vec::new(),
        toggled: Vec::new(),
    };
    ui.scope_builder(tree, |ui| {
        // Rows stack with no space between, so the rail runs through.
        ui.spacing_mut().item_spacing.y = 0.0;
        let top = pass.order.iter().filter(|shown| shown.level == 0).count();
        ui.ctx()
            .accesskit_node_builder(ui.unique_id(), |node| node.set_size_of_set(top));
        let mut at = 0;
        while at < rows.len() {
            let Some(group) = inside(&rows[at]) else {
                pass.row(ui, at);
                at += 1;
                continue;
            };
            // An open group's lines, and the undone mark among them, in a group of their
            // own, so screen readers count them apart from the top's.
            let run = (rows[at..].iter())
                .take_while(|row| matches!(row, Drawn::Undone) || inside(row).is_some())
                .count();
            let count = (rows[at..at + run].iter())
                .filter(|row| inside(row).is_some())
                .count();
            let lines = UiBuilder::new()
                .id_salt(("history group", group))
                .accessibility_role(Role::Group);
            ui.scope_builder(lines, |ui| {
                ui.ctx()
                    .accesskit_node_builder(ui.unique_id(), |node| node.set_size_of_set(count));
                for row in at..at + run {
                    pass.row(ui, row);
                }
            });
            at += run;
        }
    });
    let Pass {
        actions, toggled, ..
    } = pass;
    if !toggled.is_empty() {
        for key in toggled {
            let LineKey::Group(group) = key else { continue };
            if !open.remove(&group) {
                open.insert(group);
            }
        }
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
    actions
}

/// The group of a line inside one.
fn inside(row: &Drawn<'_>) -> Option<GroupKey> {
    match row {
        Drawn::Line(shown) => shown.within,
        _ => None,
    }
}

/// One frame's drawing of the list's rows, and what they asked for.
struct Pass<'a> {
    rows: &'a [Drawn<'a>],
    /// The lines in order, for the keys, and the index of the next one drawn.
    order: Vec<Shown<'a>>,
    index: usize,
    columns: Columns,
    undone: usize,
    /// The id the lines' ids are made from.
    base: egui::Id,
    editable: bool,
    /// The photo's tools that are not always on, each as its header's rocker shows it,
    /// which the rocker toggles.
    toggleable: &'a [(&'static str, Applied)],
    /// Whether the end moved, to be scrolled into sight.
    moved: bool,
    actions: Vec<Action>,
    /// The groups to open or close.
    toggled: Vec<LineKey>,
}

impl Pass<'_> {
    /// Draws the row `rows[at]`.
    fn row(&mut self, ui: &mut egui::Ui, at: usize) {
        let rows = self.rows;
        let shown = match &rows[at] {
            Drawn::Day(day) => return day_row(ui, day, through(rows, at), self.columns),
            Drawn::Gap => return gap_row(ui, through(rows, at)),
            Drawn::Undone => return undone_mark(ui, self.undone, self.columns),
            Drawn::Line(shown) => shown,
        };
        let id_of = |key: LineKey| self.base.with(key);
        let on = (shown.line.rocker).and_then(|tool| {
            let mut toggleable = self.toggleable.iter();
            toggleable
                .find(|(id, _)| *id == tool)
                .map(|(_, applied)| *applied)
        });
        let out = line_row(
            ui,
            id_of(shown.line.key),
            shown,
            self.columns,
            self.editable,
            on,
        );
        self.actions.extend(out.action);
        self.actions.extend(out.menu);
        if out.toggle {
            self.toggled.push(shown.line.key);
        }
        if self.moved && shown.chosen {
            out.response.scroll_to_me(None);
        }
        if out.response.has_focus() {
            match keyed(ui, &out.response, &self.order, self.index) {
                Some(Keyed::Focus(to)) => {
                    let to = id_of(self.order[to].line.key);
                    ui.memory_mut(|m| m.request_focus(to));
                }
                Some(Keyed::Toggle) => self.toggled.push(shown.line.key),
                None => {}
            }
        }
        self.index += 1;
    }
}

/// What a key did on a focused line.
enum Keyed {
    /// Move the focus to the line at this index.
    Focus(usize),
    /// Open or close the focused group.
    Toggle,
}

/// The keys of a tree on the focused line, `order[index]`, its `response`: ↑ and ↓ the
/// line above and below, Home the first and End the last; → opens a closed group and
/// goes into an open one, ← closes an open group and goes from a line inside one to its
/// group's. The arrows kept from egui's own moves of the focus, which might leave the list.
fn keyed(
    ui: &egui::Ui,
    response: &egui::Response,
    order: &[Shown<'_>],
    index: usize,
) -> Option<Keyed> {
    let filter = egui::EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
    let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    let shown = order[index];
    if pressed(Key::ArrowUp) {
        return index.checked_sub(1).map(Keyed::Focus);
    }
    if pressed(Key::ArrowDown) {
        return (index + 1 < order.len()).then_some(Keyed::Focus(index + 1));
    }
    if pressed(Key::Home) {
        return Some(Keyed::Focus(0));
    }
    if pressed(Key::End) {
        return Some(Keyed::Focus(order.len() - 1));
    }
    if pressed(Key::ArrowRight) {
        return match shown.open {
            Some(false) => Some(Keyed::Toggle),
            Some(true) => (index + 1 < order.len()).then_some(Keyed::Focus(index + 1)),
            None => None,
        };
    }
    if pressed(Key::ArrowLeft) {
        if shown.open == Some(true) {
            return Some(Keyed::Toggle);
        }
        let within = shown.within?;
        let group = order[..index]
            .iter()
            .rposition(|line| line.line.key == LineKey::Group(within))?;
        return Some(Keyed::Focus(group));
    }
    None
}

/// [`listed`], worded once for each history, language and day and kept in egui's memory:
/// a history of hundreds of steps would otherwise be worded again each frame. A history is
/// told from another by its `through`, its end and its steps, each
/// behind the `Arc` the session shares while the step stays as it is.
fn kept(
    ctx: &egui::Context,
    history: Option<&History>,
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
    today: i32,
) -> Arc<Listed> {
    let steps = history.map(|h| {
        let shared = h.steps.iter().map(|step| Arc::as_ptr(step) as usize);
        (h.through, h.end, shared.collect::<Vec<_>>())
    });
    let key = {
        use std::hash::{BuildHasher as _, BuildHasherDefault, DefaultHasher};
        BuildHasherDefault::<DefaultHasher>::default().hash_one((tr.locale().id(), today, steps))
    };
    // One slot, the latest only.
    let slot = egui::Id::unique("history lines");
    let kept = ctx.data(|data| data.get_temp::<(u64, Arc<Listed>)>(slot));
    if let Some((kept, listed)) = kept
        && kept == key
    {
        return listed;
    }
    let worded = Arc::new(listed(history, tools, tr, today));
    ctx.data_mut(|data| data.insert_temp(slot, (key, Arc::clone(&worded))));
    worded
}

/// The rail, from a line's start, as the board draws it.
const RAIL: f32 = 4.0;

/// Where the numbers' column starts, from a line's start, clear of the rail's nodes, and
/// the gap between the column and the names.
const NUMBERS: f32 = 14.0;
const NAME_GAP: f32 = 8.0;

/// How far a group's name stands after its chevron, and a line inside a group after the
/// group's: the chevron's width and its gap.
const CHEVRON: f32 = 13.0;

/// The range the numbers' column is wide enough for by default: two-digit steps, as a
/// batch's line writes them, so the names stay put as a history grows its first groups.
const DEFAULT_RANGE: (usize, usize) = (12, 16);

/// The numbers' column of a section: as wide as its widest number, the highest step's or
/// a batch's range, or a two-digit range, whichever is widest, in the caption size; each
/// number centred in it, and the names after it. One for the whole section, so nothing
/// moves as it scrolls or a group opens.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Columns {
    width: f32,
}

impl Columns {
    /// The column for `listed`, measured in `ctx`'s caption font.
    fn of(ctx: &egui::Context, listed: &Listed, tr: &Translator) -> Columns {
        let t = theme(ctx);
        let font = FontId::proportional(t.text.caption);
        let width_of = |text: String| {
            ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text, font.clone(), t.colors.text))
                .size()
                .x
        };
        let number = |n: usize| tr.format_number(n as f64, 0, false);
        let (first, last) = DEFAULT_RANGE;
        let highest = listed.lines().filter_map(Line::number).max().unwrap_or(0);
        let ranges = (listed.entries.iter()).filter_map(|entry| match entry {
            Entry::Group { line, .. } => line.numbers(tr),
            _ => None,
        });
        let widest = [range(&number(first), &number(last)), number(highest)]
            .into_iter()
            .chain(ranges)
            .map(width_of)
            .fold(0.0, f32::max);
        Columns { width: widest }
    }

    /// Where a number `width` wide starts, centred in the column.
    fn number_at(self, width: f32) -> f32 {
        NUMBERS + (self.width - width) / 2.0
    }

    /// Where the names start, after the column.
    fn name(self) -> f32 {
        NUMBERS + self.width + NAME_GAP
    }
}

/// A day's heading, 18 points high: its words in the caption's medium weight and the
/// secondary text, where the names start, the rail through it as `rail` says. To screen
/// readers a heading, never focused.
fn day_row(ui: &mut egui::Ui, day: &str, rail: RailLine, columns: Columns) {
    let t = theme(ui.ctx());
    let size = vec2(ui.available_width(), DAY);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let through = Rail {
            node: RailNode::None,
            above: rail,
            below: rail,
        };
        let enabled = ui.is_enabled();
        through.paint(
            painter,
            rect,
            rect.left() + RAIL,
            t.colors.panel,
            enabled,
            &t,
        );
        let font = FontId::new(t.text.caption, egui::FontFamily::Name(fonts::MEDIUM.into()));
        let colour = t.colors.text_secondary;
        let room = rect.right() - rect.left() - columns.name();
        if let Some(galley) = cut_at(painter, day, font, colour, room) {
            // A point under the middle, nearer the steps it heads, as the board sets it.
            let at = pos2(
                rect.left() + columns.name(),
                rect.center().y + 1.0 - galley.size().y / 2.0,
            );
            painter.galley(at, galley, colour);
        }
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, ui.is_enabled(), day));
}

/// A day heading's row, its height.
const DAY: f32 = 18.0;

/// The space over the Defaults' line, the rail through it as `rail` says.
fn gap_row(ui: &mut egui::Ui, rail: RailLine) {
    let t = theme(ui.ctx());
    // Space alone, no widget, which screen readers would count among the list's.
    let rect = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), GAP));
    ui.add_space(GAP);
    if ui.is_rect_visible(rect) {
        let through = Rail {
            node: RailNode::None,
            above: rail,
            below: rail,
        };
        let enabled = ui.is_enabled();
        through.paint(
            ui.painter(),
            rect,
            rect.left() + RAIL,
            t.colors.panel,
            enabled,
            &t,
        );
    }
}

/// The gap's height.
const GAP: f32 = 4.0;

/// The mark under the undone steps, `count` of them: "↑ 2 undone · your next edit
/// replaces them" in the caption's secondary text, cut at the row's end with its whole
/// words in its tooltip, then a dashed line to the row's end, the rail dashed through it,
/// as the board draws it. To screen readers a note, not one of the list's items, in words
/// with no arrow or dot: "2 undone: your next edit replaces them".
fn undone_mark(ui: &mut egui::Ui, count: usize, columns: Columns) {
    let t = theme(ui.ctx());
    let tr = translator(ui.ctx());
    let mut args = Args::new();
    args.set("count", count);
    let words = tr.text_with("history-undone", Some(&args));
    let said = tr.text_with("history-undone-said", Some(&args));
    let size = vec2(ui.available_width(), UNDONE_MARK);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let mut cut = false;
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let rail = Rail {
            node: RailNode::None,
            above: RailLine::Dashed,
            below: RailLine::Dashed,
        };
        rail.paint(painter, rect, rect.left() + RAIL, t.colors.panel, true, &t);
        let font = FontId::proportional(t.text.caption);
        let middle = rect.center().y;
        let start = rect.left() + columns.name();
        let shown = cut_at(
            painter,
            &words,
            font,
            t.colors.text_secondary,
            rect.right() - start,
        );
        let width = shown.as_ref().map_or(0.0, |galley| galley.size().x);
        cut = shown.as_ref().is_none_or(|galley| galley.text() != words);
        if let Some(galley) = shown {
            let at = pos2(start, middle - galley.size().y / 2.0);
            painter.galley(at, galley, t.colors.text_secondary);
        }
        let after = start + width + t.spacing.s;
        if after < rect.right() {
            let stroke = egui::Stroke::new(t.shape.hairline, t.colors.text_disabled);
            painter.extend(egui::Shape::dashed_line(
                &[pos2(after, middle), pos2(rect.right(), middle)],
                stroke,
                2.0,
                2.0,
            ));
        }
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Note, true, &said));
    if cut {
        response.on_hover_text(words);
    }
}

/// The undone mark's row, its height.
const UNDONE_MARK: f32 = 20.0;

/// What a line's click asked for.
struct Clicked {
    response: egui::Response,
    action: Option<Action>,
    /// A step's menu asked for ([`Action::Menu`]).
    menu: Option<Action>,
    /// A group's chevron was clicked: open or close it.
    toggle: bool,
}

/// One line, `sizes.panel_line` high, as the board draws it, its widget `id`: its piece
/// of the rail, its number, or a batch's range, centred in the section's numbers' column,
/// a group's chevron, the name, a group's in the medium weight and a line inside a group
/// indented under it, then what changed in the small text, cut at its end where there is
/// no room, and the tag before the rocker's room at the row's end; the end's on
/// `list_chosen`, an undone step's in `text_secondary`; and the rocker on a step up to the
/// end of a tool not always on, `on` as its header's rocker shows it ([`rocker_button`]),
/// its tool's name struck through in `text_secondary` while it is off. Returns what a
/// click, or Enter, asked for, the rocker's toggle among it, and a step's menu asked for
/// ([`step_menu`]).
#[expect(
    clippy::too_many_lines,
    reason = "one History line's drawing and its input, in the order egui needs them"
)]
fn line_row(
    ui: &mut egui::Ui,
    id: egui::Id,
    shown: &Shown<'_>,
    columns: Columns,
    editable: bool,
    on: Option<Applied>,
) -> Clicked {
    let t = theme(ui.ctx());
    let words = translator(ui.ctx());
    let line = shown.line;
    let rect = egui::Rect::from_min_size(
        ui.cursor().min,
        vec2(ui.available_width(), t.sizes.panel_line),
    );
    // Asked before the line takes its interest in the focus, which Tab passes on there.
    let focused = ui.memory(|m| m.has_focus(id));
    let response = ui.interact(rect, id, Sense::click());
    ui.advance_cursor_after_rect(rect);
    // A line the keys reach is scrolled into sight.
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    // The rocker, under the pointer and with the focus, the line's or its own last frame; the
    // pointer over it is still over the line. Drawn as the line passes the focus on with
    // Tab, it takes it next.
    let rocker_id = id.with("rocker");
    let rocker_focused = ui.data(|d| d.get_temp::<bool>(rocker_id)).unwrap_or(false);
    let over = ui.rect_contains_pointer(rect);
    let focused = focused || response.has_focus() || rocker_focused;
    // None on a step after the end, which does not apply.
    let toggleable = (line.rocker).zip(on).filter(|_| !line.greyed());
    let rocker = toggleable.filter(|_| over || focused);
    let off = on.is_some_and(|applied| applied.form() != RockerForm::On);
    let (chosen, greyed) = (shown.chosen, line.greyed());
    let start = rect.left()
        + columns.name()
        + if shown.open.is_some() || shown.level > 0 {
            CHEVRON
        } else {
            0.0
        };
    let chevron = shown.open.map(|_| {
        egui::Rect::from_min_max(
            pos2(rect.left() + columns.name() - 2.0, rect.top()),
            pos2(start, rect.bottom()),
        )
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let band = rect.expand2(vec2(t.spacing.xs, 0.0));
        let hovered = (response.hovered() || rocker.is_some() && over) && line.takes(editable);
        let ground = if chosen {
            t.colors.list_chosen
        } else if hovered {
            t.colors.hover
        } else {
            t.colors.panel
        };
        if ground != t.colors.panel {
            painter.rect_filled(band, t.shape.radius, ground);
        }
        let enabled = ui.is_enabled();
        shown
            .rail
            .paint(painter, rect, rect.left() + RAIL, ground, enabled, &t);
        // The end in the strong text, its change and number in the text; an undone step
        // all in the secondary text, which still reads as a line that takes a click.
        let (ink, quiet, number) = if !enabled {
            let off = t.colors.text_disabled;
            (off, off, off)
        } else if chosen {
            (t.colors.text_strong, t.colors.text, t.colors.text)
        } else if greyed {
            let secondary = t.colors.text_secondary;
            (secondary, secondary, secondary)
        } else {
            (
                t.colors.text,
                t.colors.text_secondary,
                t.colors.text_secondary,
            )
        };
        // A tool turned off: its name in the secondary text, struck through below.
        let ink = if off && enabled {
            t.colors.text_secondary
        } else {
            ink
        };
        let caption = FontId::proportional(t.text.caption);
        let middle = rect.center().y;
        let centred =
            |galley: &std::sync::Arc<egui::Galley>, x: f32| pos2(x, middle - galley.size().y / 2.0);
        if let Some(n) = line.numbers(&words) {
            let galley = painter.layout_no_wrap(n, caption.clone(), number);
            let at = centred(&galley, rect.left() + columns.number_at(galley.size().x));
            painter.galley(at, galley, number);
        }
        // A group's chevron where the names start, in the line's ink while it is chosen
        // or under the pointer, else the secondary text.
        if let Some(open) = shown.open {
            let icon = if open {
                Icon::ChevronDown
            } else {
                Icon::Chevron
            };
            let colour = if !enabled {
                t.colors.text_disabled
            } else if chosen || hovered {
                ink
            } else {
                t.colors.text_secondary
            };
            let at = pos2(rect.left() + columns.name() - 1.0, middle - 5.0);
            icon.paint(
                painter,
                egui::Rect::from_min_size(at, vec2(10.0, 10.0)),
                colour,
            );
        }
        // Every line leaves the rocker's room at its end, so the tags line up.
        let mut end = rect.right() - ROCKER - t.spacing.xxs;
        if let Some(tag) = &line.tag {
            let tagged = if chosen {
                t.colors.text_secondary
            } else {
                quiet
            };
            let galley = painter.layout_no_wrap(tag.clone(), caption.clone(), tagged);
            end -= galley.size().x;
            painter.galley(centred(&galley, end), galley, tagged);
            end -= t.spacing.s;
        }
        let body = if line.group() {
            FontId::new(t.text.body, egui::FontFamily::Name(fonts::MEDIUM.into()))
        } else {
            FontId::proportional(t.text.body)
        };
        let small = FontId::proportional(t.text.small);
        // The name first, but a name cut leaves part of what changed in sight.
        let width_of = |text: &str, font: &FontId| {
            painter
                .layout_no_wrap(text.to_owned(), font.clone(), ink)
                .size()
                .x
        };
        let changed = (line.change.as_ref()).map(|change| width_of(change, &small) + t.spacing.s);
        let room = name_room(end - start, width_of(&line.name, &body), changed);
        let name = cut_at(painter, &line.name, body, ink, room);
        let after = start + name.as_ref().map_or(0.0, |name| name.size().x) + t.spacing.s;
        if let Some(name) = name {
            let (at, size) = (centred(&name, start), name.size());
            painter.galley(at, name, ink);
            if off {
                let stroke = egui::Stroke::new(t.shape.hairline, ink);
                painter.hline(at.x..=at.x + size.x, at.y + size.y / 2.0, stroke);
            }
        }
        // What changed, cut at its end where the line has no room.
        let change = (line.change.as_ref())
            .and_then(|change| cut_at(painter, change, small, quiet, end - after));
        if let Some(galley) = change {
            painter.galley(centred(&galley, after), galley, quiet);
        }
        if response.has_focus() {
            focus_ring_centred(painter, band, &t);
        }
    }
    // Worded only when asked, by screen readers: a long history has many lines.
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::TreeItem, enabled, said(line, &words)));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_selected(chosen);
        node.set_level(shown.level);
        node.set_position_in_set(shown.position);
        // A group's line opens and closes by its own actions; its click goes to its last
        // step, as a pointer's click on the line does.
        if let Some(open) = shown.open {
            node.set_expanded(open);
            node.add_action(if open {
                egui::accesskit::Action::Collapse
            } else {
                egui::accesskit::Action::Expand
            });
        }
        // A later step's description says first that it does not apply, as does one of a
        // tool that is off, struck through.
        node.set_description(if greyed || off {
            format!(
                "{}\n{}",
                words.text("section-not-applied"),
                line.tip.said(&words)
            )
        } else {
            line.tip.said(&words)
        });
    });
    let at = pos2(rect.right() - ROCKER, rect.center().y - ROCKER / 2.0);
    let area = egui::Rect::from_min_size(at, vec2(ROCKER, ROCKER));
    // Whether the primary button's press under way began on the rocker, kept from its frame
    // and read from the press's own event: egui forgets where a press began as it is let
    // go, before the frame's widgets are drawn where both come in one frame, as a tap's do.
    // Only where the line offers a rocker as the press begins: one on a step after the end
    // is no rocker's, whatever the end does before it is let go.
    let rocker_press = id.with("rocker press");
    let began = ui.input(|i| {
        (i.events.iter().rev()).find_map(|event| match event {
            egui::Event::PointerButton {
                button: egui::PointerButton::Primary,
                pressed: true,
                pos,
                ..
            } => Some(toggleable.is_some() && area.contains(*pos)),
            _ => None,
        })
    });
    if let Some(on_rocker) = began {
        ui.data_mut(|d| d.insert_temp(rocker_press, on_rocker));
    }
    // The pointer on the rocker shows no tooltip, as the header's rocker shows none: the
    // line's, open, would stay while the pointer is inside the line.
    let on_rocker = rocker.is_some()
        && ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|p| area.contains(p));
    let response = if on_rocker {
        response
    } else {
        response.on_hover_ui(|ui| tip_ui(ui, &line.tip))
    };
    // A click on the rocker, or Space or Enter on it, turns its tool on or off, as the
    // header's does; while the photo takes no edits it shows the state alone.
    let toggled = |(tool, applied): (&'static str, Applied)| Action::Enable {
        tool,
        on: applied.form() != RockerForm::On,
    };
    let rocker_response = rocker.map(|(tool, on)| {
        // Over the line, and inside its item for screen readers.
        let builder = UiBuilder::new()
            .id_salt(rocker_id)
            .max_rect(area)
            .accessibility_parent(response.id);
        let clicked = rocker_button(&mut ui.new_child(builder), tool, on, editable);
        let focused = clicked.has_focus();
        ui.data_mut(|d| d.insert_temp(rocker_id, focused));
        clicked
    });
    // A context click on the rocker, a right-click or a Control-click on the Mac, is the
    // line's: it opens the step's menu, as on the rest of the line, and never toggles.
    let rocker_context =
        (rocker_response.as_ref()).filter(|rocker| context_click(ui.ctx(), rocker));
    let rocked = rocker
        .zip(rocker_response.as_ref())
        .and_then(|(rocker, clicked)| {
            let toggles = clicked.clicked() && editable && rocker_context.is_none();
            toggles.then_some(toggled(rocker))
        });
    if rocker.is_none() && rocker_focused {
        ui.data_mut(|d| d.remove::<bool>(rocker_id));
    }
    // A screen reader's Expand on a closed group, or Collapse on an open one.
    let disclosed = shown.open.is_some_and(|open| {
        let asked = if open {
            egui::accesskit::Action::Collapse
        } else {
            egui::accesskit::Action::Expand
        };
        ui.input(|i| i.has_accesskit_action_request(response.id, asked))
    });
    let menu = step_menu(ui, &response, rocker_context, line);
    let mut clicked = Clicked {
        action: rocked,
        menu,
        toggle: disclosed,
        response: response.clone(),
    };
    // A Control-click on the Mac asks for the menu, and goes nowhere.
    if !response.clicked() || menu.is_some() {
        return clicked;
    }
    // A pointer's press that began on the rocker is the rocker's, though the line took it where
    // the rocker was not drawn yet, the pointer arriving and pressing in one frame, as a tap
    // does: it toggles the tool and goes to no step. A key's click is the line's.
    if let Some(rocker) = toggleable
        && pressed_on(ui, rocker_press)
    {
        clicked.action = editable.then_some(toggled(rocker));
        return clicked;
    }
    // The chevron, under the pointer, opens or closes the group; a key's click goes to it.
    let on_chevron = (response.interact_pointer_pos())
        .is_some_and(|at| chevron.is_some_and(|chevron| chevron.contains(at)));
    if on_chevron {
        clicked.toggle = true;
    } else {
        clicked.action = line.clicked(shift_clicked(ui), editable);
    }
    clicked
}

/// A step's menu asked for on its line, `response` (decision 91): by a right-click, or a
/// Control-click on the Mac, on the line or on its rocker, `rocker` where it was the rocker's, hung
/// from the point clicked; by Shift+F10 or the Menu key with the focus, or a screen
/// reader's ShowContextMenu, from the line's bottom left. Only a step's line has one,
/// which tells screen readers so; a group's and Original's have none.
fn step_menu(
    ui: &egui::Ui,
    response: &egui::Response,
    rocker: Option<&egui::Response>,
    line: &Line,
) -> Option<Action> {
    let Place::Step { id, number, .. } = line.place else {
        return None;
    };
    let keys = menu_asked(ui.ctx(), response);
    let clicked = rocker.or_else(|| context_click(ui.ctx(), response).then_some(response));
    let at = match clicked.and_then(egui::Response::interact_pointer_pos) {
        Some(at) => at,
        None if clicked.is_some() || keys => response.rect.left_bottom(),
        None => return None,
    };
    Some(Action::Menu(StepMenu {
        step: id,
        number,
        tool: line.tool,
        at,
        line: response.id,
    }))
}

/// Whether this frame's click is the primary button's release of a press that began on the
/// rocker, as its frame kept it under `rocker_press`; a key's click is not.
fn pressed_on(ui: &egui::Ui, rocker_press: egui::Id) -> bool {
    let released = ui.input(|i| {
        i.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                }
            )
        })
    });
    released && ui.data(|d| d.get_temp::<bool>(rocker_press)) == Some(true)
}

/// The rocker's slot, at a line's end, as the board draws it: the rocker and a point round
/// it.
const ROCKER: f32 = 16.0;

/// The rocker on a step's line of `tool`, not always on, `applied` as its header's rocker
/// shows it (decision 115): the same `Rocker`, On or Off, a button taking a click only
/// where `enabled`. To screen readers as the header's: named "Apply Grain", pressed while
/// the tool is on, described by the tool's state.
fn rocker_button(ui: &mut egui::Ui, tool: &str, applied: Applied, enabled: bool) -> egui::Response {
    let words = translator(ui.ctx());
    let title = words.text(&messages::title(tool));
    let mut args = Args::new();
    args.set("section", title.as_str());
    let name = words.text_with("section-rocker", Some(&args));
    let response = Rocker::new(applied.form(), &name)
        .button(true)
        .enabled(enabled)
        .size(vec2(ROCKER, ROCKER))
        .show(ui);
    if let Some(said) = applied.words() {
        let said = words.text(said);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(said));
    }
    response
}

/// A line's name as screen readers hear it: a step's number, name and what changed, its
/// values before and after; a group's numbers, name and tools, the Defaults' how many;
/// Original's name.
fn said(line: &Line, words: &Translator) -> String {
    let mut args = Args::new();
    args.set("name", line.name.as_str());
    match line.place {
        Place::Step { number, .. } => {
            args.set("number", number);
            let id = match &line.heard {
                Some(change) => {
                    args.set("change", change.as_str());
                    "history-step-name-change"
                }
                None => "history-step-name",
            };
            words.text_with(id, Some(&args))
        }
        Place::Batch { first, last, .. } => {
            args.set("first", first);
            args.set("last", last);
            args.set("tools", line.change.clone().unwrap_or_default());
            words.text_with("history-group-name", Some(&args))
        }
        Place::Original { .. } => line.name.clone(),
    }
}

/// The room a line's name gets of `room`, the name `name` points wide and what changed
/// after it `changed`, its gap included: all it needs where it fits beside what changed
/// whole, or beside what changed's share, its width up to a third of the room; else the
/// room less that share, so a name cut leaves part of what changed in sight.
fn name_room(room: f32, name: f32, changed: Option<f32>) -> f32 {
    let share = changed.map_or(0.0, |changed| changed.min(room / 3.0));
    if name <= room - share {
        room
    } else {
        room - share
    }
}

/// Draws a line's tooltip. A step's is a small table: a row for each control, its label,
/// its value before, an arrow and its value after, the values right-aligned in the small
/// text a slider row writes its value in, so they line up down the rows; a tool's
/// title over its rows where the step touched several; then who made it and when, apart,
/// in the secondary text.
fn tip_ui(ui: &mut egui::Ui, tip: &Tip) {
    let t = theme(ui.ctx());
    let (tools, by) = match tip {
        Tip::Text(text) => {
            ui.label(text);
            return;
        }
        Tip::Changes { tools, by } => (tools, by),
    };
    let font = FontId::proportional(t.text.small);
    let fonts = ui.ctx().clone();
    let layout = |text: &str, colour| {
        fonts.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font.clone(), colour))
    };
    // The columns, as wide as their widest cell across every tool's rows: label, before,
    // the arrow, after.
    let arrow = layout("→", t.colors.text_secondary);
    let mut widths = [0.0_f32; 3];
    for row in tools.iter().flat_map(|changed| &changed.rows) {
        if let TipRow::Value {
            label,
            before,
            after,
        } = row
        {
            for (width, text) in widths.iter_mut().zip([label, before, after]) {
                *width = width.max(layout(text, t.colors.text).size().x);
            }
        }
    }
    let gap = t.spacing.s;
    let before_end = widths[0] + gap + widths[1];
    let arrow_start = before_end + gap;
    let after_end = arrow_start + arrow.size().x + gap + widths[2];
    let height = arrow.size().y;
    for changed in tools {
        if let Some(heading) = &changed.heading {
            let medium = FontId::new(t.text.small, egui::FontFamily::Name(fonts::MEDIUM.into()));
            let heading = egui::RichText::new(heading)
                .font(medium)
                .color(t.colors.text);
            ui.label(heading);
        }
        for row in &changed.rows {
            let TipRow::Value {
                label,
                before,
                after,
            } = row
            else {
                if let TipRow::Said(said) = row {
                    ui.label(
                        egui::RichText::new(said)
                            .font(font.clone())
                            .color(t.colors.text),
                    );
                }
                continue;
            };
            let (rect, _) = ui.allocate_exact_size(vec2(after_end, height), Sense::hover());
            let painter = ui.painter();
            let at = |x: f32| pos2(rect.left() + x, rect.top());
            let ink = t.colors.text;
            painter.galley(at(0.0), layout(label, ink), ink);
            let before = layout(before, ink);
            painter.galley(at(before_end - before.size().x), before, ink);
            painter.galley(at(arrow_start), arrow.clone(), t.colors.text_secondary);
            let after = layout(after, ink);
            painter.galley(at(after_end - after.size().x), after, ink);
        }
    }
    // Apart from the rows; a default step's alone.
    if !tools.is_empty() {
        ui.add_space(t.spacing.xs);
    }
    let by = egui::RichText::new(by.join(SEPARATOR))
        .font(font)
        .color(t.colors.text_secondary);
    ui.label(by);
}

/// Whether this frame's click came with Shift held, as the click's own event says: the
/// primary button's release, or Enter's or Space's press. Not the input's modifiers, which
/// are only as fresh as the last change egui was told of: a change lost while a modal
/// dialog held the window's input would leave Shift down there, and every click a
/// Shift-click. A screen reader's click carries none, and is plain.
pub(crate) fn shift_clicked(ui: &egui::Ui) -> bool {
    ui.input(|i| {
        (i.events.iter().rev())
            .find_map(|event| match event {
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers,
                    ..
                }
                | egui::Event::Key {
                    key: egui::Key::Enter | egui::Key::Space,
                    pressed: true,
                    modifiers,
                    ..
                } => Some(modifiers.shift),
                _ => None,
            })
            .unwrap_or(false)
    })
}

/// `id` among `tools`, as the app knows it; none for a tool or an operation it does
/// not.
fn known(tools: &[&dyn ProcessingTool], id: &str) -> Option<&'static str> {
    (tools.iter())
        .map(|tool| tool.definition().tool.id)
        .find(|known| *known == id)
}

/// The definition of the tool `id`, where the app knows it.
fn definition(tools: &[&dyn ProcessingTool], id: &str) -> Option<&'static ProcessingDefinition> {
    (tools.iter())
        .map(|tool| tool.definition())
        .find(|definition| definition.tool.id == id)
}

/// A tool's title, or the stored name of one the app does not know.
fn title(tools: &[&dyn ProcessingTool], id: &str, tr: &Translator) -> String {
    match known(tools, id) {
        Some(id) => tr.text(&messages::title(id)),
        None => id.to_owned(),
    }
}

/// A source's tag: You, Auto, Style, Assistant or Default.
fn source(source: StepSource, tr: &Translator) -> String {
    tr.text(match source {
        StepSource::You => "history-source-you",
        StepSource::Auto => "history-source-auto",
        StepSource::Style => "history-source-style",
        StepSource::Assistant => "history-source-assistant",
        StepSource::Default => "history-source-default",
    })
}

/// Whether `step` is Reset's, the one step touching every tool it reset.
fn is_reset(step: &HistoryStep) -> bool {
    matches!(&step.note, Some(Note::Message { id, .. }) if id == Note::RESET)
}

/// What of `text` a line shows in `room` points, `width_of` measuring a string: the whole
/// where it fits, else its longest start that fits with … after it; nothing where not
/// even one character and … fit, so a lone … never shows, as epaint would paint one at no
/// width, over what comes after.
fn fit(text: &str, room: f32, width_of: impl Fn(&str) -> f32) -> Option<String> {
    if width_of(text) <= room {
        return Some(text.to_owned());
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |count: usize| {
        let start: String = chars[..count].iter().collect();
        format!("{}{ELLIPSIS}", start.trim_end())
    };
    let fits = |count: usize| width_of(&cut(count)) <= room;
    if chars.len() < 2 || !fits(1) {
        return None;
    }
    // The longest start that fits: `fitting` does, `over` does not.
    let (mut fitting, mut over) = (1, chars.len());
    while over - fitting > 1 {
        let middle = (fitting + over) / 2;
        if fits(middle) {
            fitting = middle;
        } else {
            over = middle;
        }
    }
    Some(cut(fitting))
}

/// What a cut line ends in.
const ELLIPSIS: char = '…';

/// `text` on one line in `font`, cut at its end with … where it is wider than `width`
/// ([`fit`]); none where nothing of it fits.
fn cut_at(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    colour: egui::Color32,
    width: f32,
) -> Option<std::sync::Arc<egui::Galley>> {
    let width_of = |text: &str| {
        let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), colour);
        galley.size().x
    };
    let shown = fit(text, width, width_of)?;
    Some(painter.layout_no_wrap(shown, font, colour))
}

/// A step's tag: its source where it is not the person's own, Auto, Style or Assistant;
/// You only in the tooltip.
fn tag(source_of: StepSource, tr: &Translator) -> Option<String> {
    match source_of {
        StepSource::You | StepSource::Default => None,
        other => Some(source(other, tr)),
    }
}

/// What a step changed, as its line says it after the tool's name: one number its
/// control's label and which way it went, "Shadows ↑" or "Strength ↓", the arrow alone
/// where the control is the tool's own, as Exposure's slider, and no arrow where it did
/// not move; any other control, a curve, a choice, a toggle, or one kept, released or set
/// by Auto, its label alone, none where it is the tool's own; several controls how
/// many. Nothing for Reset, a step of source Default or a tool this build does not know,
/// which has no control; an operation's unowned parameter, with no definition, by its
/// name, as the tooltip and screen readers have it. The before and after are the
/// tooltip's.
fn summary(step: &HistoryStep, tools: &[&dyn ProcessingTool], tr: &Translator) -> Option<String> {
    if step.source == StepSource::Default || is_reset(step) {
        return None;
    }
    let changed = step.changes.first()?;
    let definition = definition(tools, &changed.tool);
    match changed.controls.as_slice() {
        [] => None,
        [one] => {
            let label = Some(label(definition, one.control, tr))
                .filter(|label| *label != title(tools, &changed.tool, tr));
            let arrow = match (&one.before, &one.after) {
                (ControlValue::Number(before), ControlValue::Number(after)) if after > before => {
                    Some(UP)
                }
                (ControlValue::Number(before), ControlValue::Number(after)) if after < before => {
                    Some(DOWN)
                }
                _ => None,
            };
            match (label, arrow) {
                (Some(label), Some(arrow)) => Some(format!("{label} {arrow}")),
                (Some(label), None) => Some(label),
                (None, arrow) => arrow.map(str::to_owned),
            }
        }
        several => {
            let mut args = Args::new();
            args.set("count", several.len());
            Some(tr.text_with("history-line-controls", Some(&args)))
        }
    }
}

/// The arrows of a number that went up or down: glyphs, the same in every language.
const UP: &str = "↑";
const DOWN: &str = "↓";

/// What a step changed as screen readers hear it in its name: each control's label and its
/// value before and after, as the tooltip has them, the label left out where it is the
/// tool's own; nothing where the line says nothing.
fn heard(step: &HistoryStep, tools: &[&dyn ProcessingTool], tr: &Translator) -> Option<String> {
    if step.source == StepSource::Default || is_reset(step) {
        return None;
    }
    let changed = step.changes.first()?;
    let definition = definition(tools, &changed.tool);
    let own = title(tools, &changed.tool, tr);
    let parts: Vec<String> = (changed.controls.iter())
        .map(|control| match control_change(definition, control, tr) {
            TipRow::Value {
                label,
                before,
                after,
            } => {
                let mut args = Args::new();
                args.set("before", before);
                args.set("after", after);
                if label == own {
                    return tr.text_with("history-said-change-alone", Some(&args));
                }
                args.set("control", label);
                tr.text_with("history-said-change", Some(&args))
            }
            TipRow::Said(said) => said,
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// A control's label, or an unowned parameter's name, with no definition.
fn label(
    definition: Option<&'static ProcessingDefinition>,
    control: &str,
    tr: &Translator,
) -> String {
    match definition {
        Some(definition) => tr.text(&messages::label(definition.tool.id, control)),
        None => control.to_owned(),
    }
}

/// A step's line: its tool's title, as darktable's history item reads, even with a note,
/// which its tooltip gives; the stored name of a tool the app does not know, as a newer
/// build's or an operation's unowned parameters; Reset's, which touches every tool it
/// reset, its note, Reset. A step that names nothing reads its source, so a line never
/// reads empty.
fn line_name(step: &HistoryStep, tools: &[&dyn ProcessingTool], tr: &Translator) -> String {
    match (&step.note, step.changes.as_slice()) {
        (Some(note), _) if is_reset(step) => noted(note, tr),
        (_, [one]) => title(tools, &one.tool, tr),
        (Some(note), _) => noted(note, tr),
        (None, _) => source(step.source, tr),
    }
}

/// A step's tooltip: its tool's changes, then its note, who made it and when, on the
/// local clock. Reset's, the one step of several tools, has a heading over each
/// tool's rows, and its note is its line's name. A default step, the photo's own, has
/// who and when alone.
fn tip(step: &HistoryStep, tools: &[&dyn ProcessingTool], tr: &Translator) -> Tip {
    let several = step.changes.len() > 1;
    let mut changed = Vec::new();
    let shown = (step.source != StepSource::Default).then_some(&step.changes);
    for change in shown.into_iter().flatten() {
        let rows = change_rows(change, tools, tr);
        // A tool with nothing to describe, as a newer build's, shows by its heading
        // alone, and on a step of its own by the line's name.
        if several || !rows.is_empty() {
            changed.push(Changed {
                heading: several.then(|| title(tools, &change.tool, tr)),
                rows,
            });
        }
    }
    // A style's or an assistant's note, beside who and when.
    let note = step.note.as_ref().filter(|_| !is_reset(step));
    let mut by: Vec<String> = note.map(|note| noted(note, tr)).into_iter().collect();
    by.push(source(step.source, tr));
    // A version 1 edit whose file's time was unknown has none.
    if step.clock.when > 0 {
        by.push(tr.format_date_time(step.clock.when));
    }
    Tip::Changes { tools: changed, by }
}

/// One tool's change as its tooltip rows: the tool turned on or off first, its on state
/// before and after (decision 115), none where it stayed as it was; then its controls'.
fn change_rows(change: &ToolChange, tools: &[&dyn ProcessingTool], tr: &Translator) -> Vec<TipRow> {
    let definition = definition(tools, &change.tool);
    let on_off = |on: bool| tr.text(if on { "history-on" } else { "history-off" });
    let turned = (change.enabled)
        .filter(|[before, after]| before != after)
        .map(|[before, after]| TipRow::Value {
            label: tr.text("history-applied"),
            before: on_off(before),
            after: on_off(after),
        });
    let controls = (change.controls.iter()).map(|control| control_change(definition, control, tr));
    turned.into_iter().chain(controls).collect()
}

/// One control's change, as darktable's history tooltip writes it: its label, its value
/// before and after, as its row writes them; or, with its value the same, that it was
/// kept, released or set by Auto. An operation's unowned parameter, with no definition,
/// by its name.
fn control_change(
    definition: Option<&'static ProcessingDefinition>,
    change: &ControlChange,
    tr: &Translator,
) -> TipRow {
    let label = match definition {
        Some(definition) => tr.text(&messages::label(definition.tool.id, change.control)),
        None => change.control.to_owned(),
    };
    if change.before == change.after {
        let id = match change.mark {
            [_, Some(Mark::Kept)] => "history-kept",
            [_, Some(Mark::Auto)] => "history-auto",
            [_, None] => "history-released",
        };
        let mut args = Args::new();
        args.set("control", label);
        return TipRow::Said(tr.text_with(id, Some(&args)));
    }
    let value = |value| value_text(definition, change.control, value, tr);
    TipRow::Value {
        label,
        before: value(&change.before),
        after: value(&change.after),
    }
}

/// A control's value as its row writes it: a number with its row's decimals, signed
/// where its range spans zero, and its unit; a choice's option; on or off; a curve's
/// points. An unowned parameter's number with the decimals it needs, up to four.
fn value_text(
    definition: Option<&'static ProcessingDefinition>,
    control: &str,
    value: &ControlValue,
    tr: &Translator,
) -> String {
    let defined =
        definition.and_then(|definition| Some((definition, definition.control(control)?)));
    match value {
        ControlValue::Number(number) => {
            let number = f64::from(*number);
            let Some((definition, control)) = defined else {
                return tr.format_number(number, natural_decimals(number), false);
            };
            let signed = matches!(control.kind, ControlKind::Number { min, max, .. } if min < 0.0 && max > 0.0);
            let decimals = (definition.rows())
                .find_map(|row| match row {
                    Row::Slider(slider) if slider.control == control.id => Some(slider.decimals),
                    _ => None,
                })
                .unwrap_or(Slider::new(control.id).decimals);
            let text = tr.format_number(number, usize::from(decimals), signed);
            match control.unit {
                Some(unit) => {
                    let mut args = Args::new();
                    args.set("value", text);
                    tr.text_with(&messages::unit_value(unit), Some(&args))
                }
                None => text,
            }
        }
        ControlValue::Choice(index) => {
            let option = defined.and_then(|(definition, control)| match control.kind {
                ControlKind::Choice { options, .. } => {
                    let option = options.get(*index as usize)?;
                    Some(messages::option(definition.tool.id, control.id, option))
                }
                _ => None,
            });
            match option {
                Some(option) => tr.text(&option),
                None => tr.format_number(f64::from(*index), 0, false),
            }
        }
        ControlValue::Bool(on) => tr.text(if *on { "history-on" } else { "history-off" }),
        ControlValue::Points(points) => {
            let mut args = Args::new();
            args.set("count", points.len());
            tr.text_with("history-points", Some(&args))
        }
    }
}

/// The decimals `value` needs, up to four: 0.5 needs one, 2 none.
fn natural_decimals(value: f64) -> usize {
    (0..4)
        .find(|&decimals| {
            let scale = 10f64.powi(decimals as i32);
            ((value * scale).round() - value * scale).abs() < 1e-6
        })
        .unwrap_or(4)
}

/// What Undo and Redo would do in `history`, the open photo's, in `tr`'s words: none where
/// there is nothing to do, or nothing to name. `tools` are the session's, whose titles
/// name a step; no notes for the ratings, which the app adds.
pub fn steps(history: Option<&History>, tools: &[&dyn ProcessingTool], tr: &Translator) -> Steps {
    let side = |wanted: fn(&History) -> Option<Move>| {
        let history = history?;
        named(history, wanted(history)?, tools, tr)
    };
    Steps {
        undo: side(|h| h.undo),
        redo: side(|h| h.redo),
        ..Steps::default()
    }
}

/// What `moved` does, as History names it, with how many photos where it moves a batch on
/// several; none for steps not in `history`, or whose first names no tool the app knows, as
/// an operation's unowned parameters alone.
fn named(
    history: &History,
    moved: Move,
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
) -> Option<String> {
    match moved {
        Move::GoTo => Some(tr.text("history-go-to-step")),
        Move::Compress => Some(tr.text("history-compress")),
        Move::Truncate => Some(tr.text("history-truncate")),
        Move::DiscardHistory => Some(tr.text("history-discard")),
        // A change of the Metadata tool's fields or the copy's name, never a step
        // (decision 110).
        // One field by its label, "Undo Title"; several at once as Metadata.
        Move::Metadata { field, photos } => {
            let named = match field {
                Some(field) => crate::metadata::fields::label(field, tr),
                None => tr.text("history-metadata"),
            };
            // A batch on several photos (decision 109): "Title on 12 Photos".
            if photos < 2 {
                return Some(named);
            }
            let mut args = Args::new();
            args.set("step", named.as_str());
            args.set("count", photos as f64);
            Some(tr.text_with("history-on-photos", Some(&args)))
        }
        Move::CopyName => Some(tr.text("history-copy-name")),
        // A rating's change, never a step: its action's name (decision 110).
        Move::Field { change, photos } => {
            let named = crate::rating::undo_words(change, tr);
            // A batch on several photos (decision 109): "3 stars on 12 Photos".
            if photos < 2 {
                return Some(named);
            }
            let mut args = Args::new();
            args.set("step", named.as_str());
            args.set("count", photos as f64);
            Some(tr.text_with("history-on-photos", Some(&args)))
        }
        Move::Steps {
            first,
            count,
            photos,
        } => {
            let at = history.steps.iter().position(|s| s.id == first)?;
            let steps = history.steps.get(at..at + count)?;
            let named = name(steps, tools, tr)?;
            // A batch on several photos, which it moves on each (decision 109): "Warm film
            // on 12 Photos".
            if photos < 2 {
                return Some(named);
            }
            let mut args = Args::new();
            args.set("step", named.as_str());
            args.set("count", photos as f64);
            Some(tr.text_with("history-on-photos", Some(&args)))
        }
    }
}

/// The name of one change's steps: its note, which a batch's steps share and its last
/// carries, a Reset's coming first; else the name of its first step the app knows, and how
/// many more of those it knows.
fn name(
    steps: &[Arc<HistoryStep>],
    tools: &[&dyn ProcessingTool],
    tr: &Translator,
) -> Option<String> {
    if let Some(note) = &steps.last()?.note {
        return Some(noted(note, tr));
    }
    let mut known = steps.iter().filter_map(|step| step_name(step, tools, tr));
    let first = known.next()?;
    let more = known.count();
    if more == 0 {
        return Some(first);
    }
    let mut args = Args::new();
    args.set("tool", first);
    args.set("count", more);
    Some(tr.text_with("history-tools", Some(&args)))
}

/// One step's name: its note, else its tool's title.
fn step_name(step: &HistoryStep, tools: &[&dyn ProcessingTool], tr: &Translator) -> Option<String> {
    if let Some(note) = &step.note {
        return Some(noted(note, tr));
    }
    let change = step.changes.first()?;
    (tools.iter())
        .any(|m| m.definition().tool.id == change.tool)
        .then(|| tr.text(&apertrust_tools::messages::title(&change.tool)))
}

/// A note's words: an assistant's as written, Apertrust's own in `tr`'s.
fn noted(note: &Note, tr: &Translator) -> String {
    match note {
        Note::Text(text) => text.clone(),
        Note::Message { id, args } => {
            let mut fluent = Args::new();
            for (key, value) in args {
                fluent.set(key.as_str(), value.as_str());
            }
            tr.text_with(id, Some(&fluent))
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use apertrust_engine::history::{Clock, MachineId};
    use apertrust_engine::session::{BatchId, StepId, StepSource, ToolChange};
    use apertrust_ui::{Builtin, Locale, Theme};
    use egui::accesskit::{Role as AccessRole, Toggled};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::*;

    /// A step of source You touching `tools`, one, or a reset's several, with `note`.
    pub fn step(id: u64, tools: &[&'static str], note: Option<Note>) -> Arc<HistoryStep> {
        Arc::new(HistoryStep {
            id: StepId(id),
            clock: Clock::at(0, None, MachineId::UNKNOWN),
            source: StepSource::You,
            note,
            batch: None,
            changes: tools
                .iter()
                .map(|tool| ToolChange {
                    tool: (*tool).into(),
                    enabled: None,
                    controls: Vec::new(),
                })
                .collect(),
        })
    }

    /// A history including `through` commands, its `steps` all applied, with `undo` and
    /// `redo` as given.
    pub fn history(
        through: u64,
        steps: Vec<Arc<HistoryStep>>,
        undo: Option<Move>,
        redo: Option<Move>,
    ) -> History {
        History {
            through,
            end: steps.len(),
            steps,
            undo,
            redo,
        }
    }

    /// `steps`, one change's of several tools, sharing the batch `batch`.
    pub fn batched(batch: u64, steps: Vec<Arc<HistoryStep>>) -> Vec<Arc<HistoryStep>> {
        (steps.into_iter())
            .map(|step| {
                Arc::new(HistoryStep {
                    batch: Some(BatchId(batch)),
                    ..(*step).clone()
                })
            })
            .collect()
    }

    /// Undo or Redo moving the `count` steps from the step `first` on.
    pub fn moving(first: u64, count: usize) -> Move {
        Move::Steps {
            first: StepId(first),
            count,
            photos: 1,
        }
    }

    fn words(history: Option<&History>, locale: Locale) -> Steps {
        let tr = Translator::new(locale);
        steps(history, apertrust_tools::TOOLS, &tr)
    }

    #[test]
    fn undo_and_redo_name_the_steps_as_history_does() {
        let style = || Some(Note::Text("Style".to_owned()));
        let mut steps = vec![step(1, &["exposure"], None)];
        steps.extend(batched(
            9,
            vec![
                step(2, &["exposure"], None),
                step(3, &["colorbalancergb"], None),
                step(4, &["agx"], None),
            ],
        ));
        steps.push(step(5, &["exposure", "agx"], Some(Note::reset())));
        steps.extend(batched(
            8,
            vec![step(6, &["exposure"], style()), step(7, &["agx"], style())],
        ));
        steps.push(step(
            8,
            &["exposure"],
            Some(Note::Text("Brighter".to_owned())),
        ));
        // An operation's unowned parameters, which no tool's title names: rgblevels's here,
        // a state made for the test, since every operation an unedited photo runs has its
        // tool now and no edit could hold one.
        steps.push(step(9, &["rgblevels"], None));
        steps.push(step(10, &[], None));
        steps.extend(batched(
            7,
            vec![
                step(11, &["rgblevels"], None),
                step(12, &["exposure"], None),
                step(13, &["rgblevels"], None),
                step(14, &["agx"], None),
            ],
        ));
        let named = |undo, redo| {
            let history = history(15, steps.clone(), undo, redo);
            words(Some(&history), Locale::EnGb)
        };
        let undo = |first, count| named(Some(moving(first, count)), None).undo;
        assert_eq!(undo(1, 1).as_deref(), Some("Exposure"));
        // A batch: its first tool and how many more; the part `GoTo` left of one alike.
        assert_eq!(undo(2, 3).as_deref(), Some("Exposure and 2 more"));
        assert_eq!(undo(3, 2).as_deref(), Some("Colour balance RGB and 1 more"));
        assert_eq!(undo(5, 1).as_deref(), Some("Reset"));
        // A batch with a note: its note.
        assert_eq!(undo(6, 2).as_deref(), Some("Style"));
        // A batch on several photos: how many it moves (decision 109).
        let on_photos = Move::Steps {
            first: StepId(6),
            count: 2,
            photos: 12,
        };
        let across = named(Some(on_photos), None).undo;
        assert_eq!(across.as_deref(), Some("Style on 12 Photos"));
        assert_eq!(undo(8, 1).as_deref(), Some("Brighter"));
        // A batch of steps the app does not all know: the first it knows, and how many more
        // it knows.
        assert_eq!(undo(11, 4).as_deref(), Some("Exposure and 1 more"));
        assert_eq!(undo(11, 2).as_deref(), Some("Exposure"));
        // Nothing the app can name, or steps not in the log: Undo reads Undo alone.
        assert_eq!(undo(9, 1), None);
        assert_eq!(undo(10, 1), None);
        assert_eq!(undo(13, 1), None);
        assert_eq!(undo(14, 2), None);
        assert_eq!(undo(15, 1), None);
        let go_to = named(Some(moving(1, 1)), Some(Move::GoTo));
        assert_eq!(go_to.redo.as_deref(), Some("Go to Step"));
        // No history, or nothing to do.
        assert_eq!(words(None, Locale::EnGb), Steps::default());
        assert_eq!(named(None, None), Steps::default());
    }

    #[test]
    fn a_step_is_named_in_the_interface_s_language() {
        let mut steps = vec![step(1, &["exposure"], None)];
        steps.extend(batched(
            9,
            vec![
                step(2, &["exposure"], None),
                step(3, &["colorbalancergb"], None),
                step(4, &["agx"], None),
            ],
        ));
        let undo = |first, count, locale| {
            let history = history(3, steps.clone(), Some(moving(first, count)), None);
            words(Some(&history), locale).undo
        };
        assert_eq!(undo(1, 1, Locale::Uk).as_deref(), Some("Експозиція"));
        assert_eq!(undo(1, 1, Locale::Pl).as_deref(), Some("Ekspozycja"));
        assert_eq!(
            undo(2, 3, Locale::Uk).as_deref(),
            Some("Експозиція та ще 2 інструменти")
        );
        assert_eq!(
            undo(2, 3, Locale::Pl).as_deref(),
            Some("Ekspozycja i jeszcze 2 narzędzia")
        );
    }

    /// 21 October 2026, 17:52 on the local clock, the wireframe's, in milliseconds since
    /// 1970 in UTC: the tooltips read the same whatever the machine's zone.
    fn wireframe_s_time() -> u64 {
        use chrono::TimeZone as _;
        let local = (chrono::Local.with_ymd_and_hms(2026, 10, 21, 17, 52, 0))
            .single()
            .expect("a time the local clock has");
        u64::try_from(local.timestamp_millis()).expect("after 1970")
    }

    fn number(control: &'static str, before: f32, after: f32) -> ControlChange {
        ControlChange {
            control,
            before: ControlValue::Number(before),
            after: ControlValue::Number(after),
            mark: [None, Some(Mark::Kept)],
        }
    }

    /// A step of `source` with `note`, its `changes` each a tool's.
    fn made(
        id: u64,
        source: StepSource,
        note: Option<Note>,
        changes: Vec<ToolChange>,
    ) -> Arc<HistoryStep> {
        Arc::new(HistoryStep {
            id: StepId(id),
            clock: Clock::at(wireframe_s_time(), None, MachineId::UNKNOWN),
            source,
            note,
            batch: None,
            changes,
        })
    }

    fn change(
        tool: &'static str,
        enabled: Option<[bool; 2]>,
        controls: Vec<ControlChange>,
    ) -> ToolChange {
        ToolChange {
            tool: tool.into(),
            enabled,
            controls,
        }
    }

    fn change_of(tool: &'static str, controls: Vec<ControlChange>) -> ToolChange {
        ToolChange {
            tool: tool.into(),
            enabled: None,
            controls,
        }
    }

    /// A photo's history of five steps, one tool each, the end at the third, so the last
    /// two are greyed: Exposure, Grain turned on, an Auto step of Exposure, a reset of both,
    /// and an assistant's step of Exposure with its note. [`with_defaults`] gives it a new
    /// photo's default steps under them.
    fn photo_s(end: usize) -> History {
        let exposure =
            |before, after| change("exposure", None, vec![number("exposure", before, after)]);
        let steps = vec![
            made(0xa1, StepSource::You, None, vec![exposure(0.7, 1.2)]),
            made(
                0xa2,
                StepSource::You,
                None,
                vec![change(
                    "grain",
                    Some([false, true]),
                    vec![number("strength", 25.0, 30.0)],
                )],
            ),
            made(0xa3, StepSource::Auto, None, vec![exposure(1.2, 0.95)]),
            made(
                0xa4,
                StepSource::You,
                Some(Note::reset()),
                vec![
                    exposure(0.95, 0.7),
                    change(
                        "grain",
                        Some([true, false]),
                        vec![number("strength", 30.0, 25.0)],
                    ),
                ],
            ),
            made(
                0xa5,
                StepSource::Assistant,
                Some(Note::Text("Brighter shadows".to_owned())),
                vec![change(
                    "exposure",
                    None,
                    vec![
                        number("exposure", 0.7, 1.5),
                        number("black_level", 0.0, 0.01),
                    ],
                )],
            ),
        ];
        History {
            through: 12,
            steps,
            end,
            undo: None,
            redo: None,
        }
    }

    /// How many default steps a new photo is given, of the tools the app runs.
    const DEFAULT_STEPS: usize = 10;

    /// `history`'s steps after a new photo's default steps, one of each of darktable's
    /// default tools, numbered 1 to [`DEFAULT_STEPS`], the end at `end`.
    fn with_defaults(history: History, end: usize) -> History {
        let defaults = apertrust_engine::history::default_tools(
            apertrust_tools::TOOLS,
            apertrust_operations::OPERATIONS,
        );
        assert_eq!(defaults.len(), DEFAULT_STEPS);
        let mut steps: Vec<_> = (defaults.iter().enumerate())
            .map(|(index, tool)| {
                made(
                    0xd0 + index as u64,
                    StepSource::Default,
                    None,
                    vec![change(tool, None, Vec::new())],
                )
            })
            .collect();
        steps.extend(history.steps.iter().cloned());
        History {
            steps,
            end,
            ..history
        }
    }

    /// The local calendar's day of [`wireframe_s_time`], today as the tests have it.
    fn today() -> i32 {
        local_day(wireframe_s_time()).expect("a day the local clock has")
    }

    fn listed_in(history: Option<&History>, locale: Locale) -> Listed {
        listed(
            history,
            apertrust_tools::TOOLS,
            &Translator::new(locale),
            today(),
        )
    }

    /// Every line, a group's and those it holds, open or closed.
    fn lines_in(history: Option<&History>, locale: Locale) -> Vec<Line> {
        listed_in(history, locale).lines().cloned().collect()
    }

    #[test]
    fn the_lines_are_the_steps_newest_first_then_original() {
        let history = photo_s(3);
        let lines = lines_in(Some(&history), Locale::EnGb);
        let shown: Vec<(Option<usize>, &str, Option<&str>)> = (lines.iter())
            .map(|line| (line.number(), line.name.as_str(), line.tag.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [
                // A note leaves the line its tool's name, as darktable's; the source
                // only where it is not the person's own.
                (Some(5), "Exposure", Some("Assistant")),
                (Some(4), "Reset", None),
                (Some(3), "Exposure", Some("Auto")),
                (Some(2), "Grain", None),
                (Some(1), "Exposure", None),
                (Some(0), "Original", None),
            ]
        );
        // The end at the third step: it is chosen, the two after it greyed.
        let state: Vec<(bool, bool)> = (lines.iter())
            .map(|line| (line.end(), line.greyed()))
            .collect();
        assert_eq!(
            state,
            [
                (false, true),
                (false, true),
                (true, false),
                (false, false),
                (false, false),
                (false, false)
            ]
        );
        // Each opens its first tool the app knows; Original none.
        assert_eq!(lines[2].tool, Some("exposure"));
        assert_eq!(lines[3].tool, Some("grain"));
        assert_eq!(lines[5].tool, None);
        // At end 0 every step is greyed, and Original is chosen.
        let lines = lines_in(Some(&photo_s(0)), Locale::EnGb);
        let chosen: Vec<&str> = (lines.iter())
            .filter(|line| line.end())
            .map(|line| line.name.as_str())
            .collect();
        assert_eq!(chosen, ["Original"]);
        assert!(lines[..5].iter().all(Line::greyed));
        // No history: Original alone.
        let alone = lines_in(None, Locale::EnGb);
        assert_eq!(alone.len(), 1);
        assert_eq!(listed_in(None, Locale::EnGb).entries.len(), 1);
        assert_eq!(
            alone[0].place,
            Place::Original {
                end: true,
                there: true
            }
        );
    }

    /// A new photo's default steps are one closed group, Defaults, over Original: its
    /// numbers' range 1 to n, how many tools, and inside it the default steps numbered,
    /// with no tag, each opening its tool; the photo's own steps numbered after them.
    #[test]
    fn the_default_steps_are_the_defaults_group_numbered_from_1() {
        let n = DEFAULT_STEPS;
        let history = with_defaults(photo_s(5), n + 3);
        let tr = Translator::new(Locale::EnGb);
        let listed = listed_in(Some(&history), Locale::EnGb);
        let (line, lines) = (listed.entries.iter())
            .find_map(|entry| match entry {
                Entry::Group {
                    key: GroupKey::Defaults,
                    line,
                    lines,
                    ..
                } => Some((line, lines)),
                _ => None,
            })
            .expect("the Defaults group");
        assert_eq!(line.name, "Defaults");
        assert_eq!(line.numbers(&tr).as_deref(), Some("1\u{2013}10"));
        assert_eq!(line.change.as_deref(), Some("10 tools every photo runs"));
        assert!(line.group() && !line.greyed());
        let shown: Vec<(Option<usize>, &str, Option<&str>)> = (lines.iter())
            .map(|line| (line.number(), line.name.as_str(), line.tag.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [
                (Some(10), "AgX", None),
                (Some(9), "Colour calibration", None),
                (Some(8), "Exposure", None),
                (Some(7), "Orientation", None),
                (Some(6), "Highlight reconstruction", None),
                (Some(5), "White balance", None),
                (Some(4), "Output colour profile", None),
                (Some(3), "Input colour profile", None),
                (Some(2), "Demosaic", None),
                (Some(1), "Raw black/white point", None),
            ]
        );
        assert_eq!(lines[0].tool, Some("agx"));
        let all = lines_in(Some(&history), Locale::EnGb);
        assert_eq!(all[0].number(), Some(n + 5));
        // At end 0 the group is undone, greyed, and Original chosen; with the end inside it
        // the group holds the end.
        let at_0 = lines_in(Some(&with_defaults(photo_s(5), 0)), Locale::EnGb);
        let defaults = (at_0.iter()).find(|line| line.name == "Defaults").unwrap();
        assert!(defaults.greyed() && !defaults.end());
        assert!(at_0.last().is_some_and(Line::end));
        let inside = listed_in(Some(&with_defaults(photo_s(5), 4)), Locale::EnGb);
        assert!(inside.entries.iter().any(|entry| matches!(
            entry,
            Entry::Group {
                key: GroupKey::Defaults,
                holds_end: true,
                ..
            }
        )));
    }

    fn value(label: &str, before: &str, after: &str) -> TipRow {
        TipRow::Value {
            label: label.to_owned(),
            before: before.to_owned(),
            after: after.to_owned(),
        }
    }

    /// A step that turns its tool on or off has a row of its own, before its controls', the
    /// tool's on state before and after (decision 115): an `Enable` step, which changes no
    /// value, off to on and on to off; none where the state stayed, nor on a control's step.
    #[test]
    fn a_step_turning_its_tool_on_or_off_has_a_row_of_its_own() {
        let tr = Translator::new(Locale::EnGb);
        let rows = |enabled: Option<[bool; 2]>, controls: Vec<ControlChange>| -> Vec<TipRow> {
            let step = made(
                1,
                StepSource::You,
                None,
                vec![change("grain", enabled, controls)],
            );
            match super::tip(&step, apertrust_tools::TOOLS, &tr) {
                Tip::Changes { tools, .. } => tools.into_iter().flat_map(|t| t.rows).collect(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(
            rows(Some([false, true]), Vec::new()),
            [value("Applied", "Off", "On")]
        );
        assert_eq!(
            rows(Some([true, false]), Vec::new()),
            [value("Applied", "On", "Off")]
        );
        assert!(rows(Some([true, true]), Vec::new()).is_empty());
        assert_eq!(
            rows(None, vec![number("strength", 25.0, 30.0)]),
            [value("Strength", "25.00%", "30.00%")]
        );
    }

    /// A batch's tooltip gives each tool's on state the same row its step's would: a step in
    /// the batch turning its tool on shows Applied Off to On under the tool's heading, before
    /// its controls, and screen readers hear it.
    #[test]
    fn a_batch_s_tooltip_has_the_on_off_row_of_a_tool_it_turns_on() {
        let steps = batched(
            7,
            vec![
                made(
                    0xe1,
                    StepSource::You,
                    None,
                    vec![change_of("exposure", vec![number("exposure", 0.0, 0.7)])],
                ),
                made(
                    0xe2,
                    StepSource::You,
                    None,
                    vec![change(
                        "grain",
                        Some([false, true]),
                        vec![number("strength", 25.0, 30.0)],
                    )],
                ),
            ],
        );
        let history = history(2, steps, None, None);
        let lines = lines_in(Some(&history), Locale::EnGb);
        let batch = (lines.iter())
            .find(|line| matches!(line.place, Place::Batch { .. }))
            .expect("the batch's line");
        let Tip::Changes { tools, .. } = &batch.tip else {
            panic!("{:?}", batch.tip)
        };
        assert_eq!(
            tools,
            &[
                Changed {
                    heading: Some("Exposure".to_owned()),
                    rows: vec![value("Exposure", "+0.000 EV", "+0.700 EV")],
                },
                Changed {
                    heading: Some("Grain".to_owned()),
                    rows: vec![
                        value("Applied", "Off", "On"),
                        value("Strength", "25.00%", "30.00%"),
                    ],
                },
            ]
        );
        let said = batch.tip.said(&Translator::new(Locale::EnGb));
        assert!(
            said.contains("Grain; Applied, Off to On; Strength"),
            "{said}"
        );
    }

    #[test]
    fn a_step_s_tooltip_has_a_row_a_control_then_who_and_when() {
        let history = photo_s(3);
        let tip = |locale, number: usize| {
            let lines = lines_in(Some(&history), locale);
            let line = (lines.into_iter())
                .find(|line| matches!(line.place, Place::Step { number: n, .. } if n == number))
                .expect("the step's line");
            line.tip
        };
        let when = || "21/10/2026, 17:52".to_owned();
        // One tool: its rows with no heading, the line naming it.
        assert_eq!(
            tip(Locale::EnGb, 2),
            Tip::Changes {
                tools: vec![Changed {
                    heading: None,
                    rows: vec![
                        value("Applied", "Off", "On"),
                        value("Strength", "25.00%", "30.00%"),
                    ],
                }],
                by: vec!["You".to_owned(), when()],
            }
        );
        // A note beside who and when, the line keeping its tool's name.
        assert_eq!(
            tip(Locale::EnGb, 5),
            Tip::Changes {
                tools: vec![Changed {
                    heading: None,
                    rows: vec![
                        value("Exposure", "+0.700 EV", "+1.500 EV"),
                        value("Black level correction", "+0.0000", "+0.0100"),
                    ],
                }],
                by: vec![
                    "Brighter shadows".to_owned(),
                    "Assistant".to_owned(),
                    when()
                ],
            }
        );
        // Reset, the one step of several tools: each tool's rows under its title, its
        // note its line's name.
        assert_eq!(
            tip(Locale::EnGb, 4),
            Tip::Changes {
                tools: vec![
                    Changed {
                        heading: Some("Exposure".to_owned()),
                        rows: vec![value("Exposure", "+0.950 EV", "+0.700 EV")],
                    },
                    Changed {
                        heading: Some("Grain".to_owned()),
                        rows: vec![
                            value("Applied", "On", "Off"),
                            value("Strength", "30.00%", "25.00%"),
                        ],
                    },
                ],
                by: vec!["You".to_owned(), when()],
            }
        );
        // A default step: who and when alone.
        let applied = made(
            12,
            StepSource::Default,
            None,
            vec![change("exposure", None, vec![number("exposure", 0.0, 0.7)])],
        );
        let tr = Translator::new(Locale::EnGb);
        assert_eq!(
            super::tip(&applied, apertrust_tools::TOOLS, &tr),
            Tip::Changes {
                tools: Vec::new(),
                by: vec!["Default".to_owned(), when()],
            }
        );
        // For screen readers, plain text in the same order, in each language.
        let said = |locale, number| tip(locale, number).said(&Translator::new(locale));
        assert_eq!(
            said(Locale::EnGb, 1),
            "Exposure, +0.700 EV to +1.200 EV; You, 21/10/2026, 17:52"
        );
        assert_eq!(
            said(Locale::EnGb, 4),
            "Exposure; Exposure, +0.950 EV to +0.700 EV; Grain; Applied, On to Off; \
             Strength, 30.00% to 25.00%; You, 21/10/2026, 17:52"
        );
        assert_eq!(
            said(Locale::EnGb, 5),
            "Exposure, +0.700 EV to +1.500 EV; Black level correction, +0.0000 to +0.0100; \
             Brighter shadows, Assistant, 21/10/2026, 17:52"
        );
        assert_eq!(
            said(Locale::EnUs, 1),
            "Exposure, +0.700 EV to +1.200 EV; You, 10/21/2026, 5:52\u{202f}PM"
        );
        assert_eq!(
            said(Locale::Uk, 1),
            "Експозиція, з +0,700 EV на +1,200 EV; Ви, 21.10.2026, 17:52"
        );
        assert_eq!(
            said(Locale::Pl, 2),
            "Zastosowano, z Wył. na Wł.; Siła, z 25,00% na 30,00%; Ty, 21.10.2026, 17:52"
        );
    }

    #[test]
    fn a_value_reads_as_its_row_writes_it_and_a_tool_this_build_lacks_by_its_name() {
        let tr = Translator::new(Locale::EnGb);
        let exposure = definition(apertrust_tools::TOOLS, "exposure");
        let words = |change: &ControlChange| control_change(exposure, change, &tr);
        let choice = ControlChange {
            control: "mode",
            before: ControlValue::Choice(1),
            after: ControlValue::Choice(0),
            mark: [None, None],
        };
        assert_eq!(words(&choice), value("Mode", "Automatic", "Manual"));
        let flag = ControlChange {
            control: "camera_bias",
            before: ControlValue::Bool(true),
            after: ControlValue::Bool(false),
            mark: [None, None],
        };
        assert_eq!(
            words(&flag),
            value("Compensate camera exposure", "On", "Off")
        );
        let mut kept = number("exposure", 0.7, 0.7);
        assert_eq!(words(&kept), TipRow::Said("Exposure kept".to_owned()));
        kept.mark = [Some(Mark::Kept), None];
        assert_eq!(words(&kept), TipRow::Said("Exposure released".to_owned()));
        // A parameter no tool owns, by its name, with the decimals it needs.
        let black = ControlChange {
            control: "black",
            before: ControlValue::Number(0.0),
            after: ControlValue::Number(0.0125),
            mark: [None, None],
        };
        assert_eq!(
            control_change(None, &black, &tr),
            value("black", "0", "0.0125")
        );
        // A tool a newer build wrote: its stored name, nothing to describe.
        let newer = made(
            9,
            StepSource::You,
            None,
            vec![change("lens_2030", None, Vec::new())],
        );
        let history = History {
            end: 1,
            ..photo_s(0)
        };
        let history = History {
            steps: vec![newer],
            ..history
        };
        let lines = lines_in(Some(&history), Locale::EnGb);
        assert_eq!(lines[0].name, "lens_2030");
        assert_eq!(lines[0].tool, None);
        assert_eq!(lines[0].tip.said(&tr), "You, 21/10/2026, 17:52");
        // Beside a known tool, its title alone, with nothing after it.
        let both = made(
            10,
            StepSource::You,
            None,
            vec![
                change("exposure", None, vec![number("exposure", 0.7, 1.2)]),
                change("lens_2030", None, Vec::new()),
            ],
        );
        assert_eq!(
            tip(&both, apertrust_tools::TOOLS, &tr).said(&tr),
            "Exposure; Exposure, +0.700 EV to +1.200 EV; lens_2030; You, 21/10/2026, 17:52"
        );
        // A step that names nothing reads its source, never an empty line.
        let bare = made(11, StepSource::Auto, None, Vec::new());
        assert_eq!(line_name(&bare, apertrust_tools::TOOLS, &tr), "Auto");
    }

    /// The History section drawn from a history the test holds, as the Tools panel draws
    /// it, its header from its declaration and its ⋯'s items as the menu builder lists
    /// them, and what it reported.
    struct Scene {
        history: Option<History>,
        editable: bool,
        resettable: bool,
        /// What the ⋯ items can do, as the actions' state carries it.
        options: Options,
        /// The number of the photo's open.
        photo: Option<u64>,
        /// The tools that are not always on, each as its header's rocker shows it, from the
        /// mirror's values: every one on at its defaults at first.
        toggleable: Vec<(&'static str, Applied)>,
        actions: Vec<Action>,
        /// What its header asked for.
        pressed: Vec<Pressed>,
        /// The Tools panel's width; the theme's where none.
        panel: Option<f32>,
        /// Whether History is alone in its tab ([`HistoryTool::alone`]).
        alone: bool,
    }

    fn scene(look: Theme, size: egui::Vec2, history: Option<History>) -> Harness<'static, Scene> {
        scene_on(look, size, history, None)
    }

    /// [`scene`] on the platform `os`, where given.
    fn scene_on(
        look: Theme,
        size: egui::Vec2,
        history: Option<History>,
        os: Option<egui::os::OperatingSystem>,
    ) -> Harness<'static, Scene> {
        let builder = Harness::builder().with_size(size);
        let builder = match os {
            Some(os) => builder.with_os(os),
            None => builder,
        };
        builder
            .with_context_setup(move |ctx| {
                apertrust_ui::install(ctx, look.clone());
                apertrust_ui::set_locale(ctx, Locale::EnGb);
            })
            .build_ui_state(
                |ui, scene: &mut Scene| {
                    // The Tools panel at its usual width at the window's end, the photo's
                    // surround before it, where a tooltip too wide for the panel goes.
                    let t = theme(ui.ctx());
                    let window = ui.max_rect();
                    let side = egui::Rect::from_min_max(
                        pos2(
                            window.right() - scene.panel.unwrap_or(t.sizes.tools_panel),
                            window.top(),
                        ),
                        window.max,
                    );
                    ui.painter()
                        .rect_filled(window, 0.0, t.colors.photo_surround);
                    ui.painter().rect_filled(side, 0.0, t.colors.panel);
                    let history = scene.history.as_ref();
                    let o = scene.options;
                    let state = crate::actions::State {
                        compress: o.compress,
                        truncate: o.truncate,
                        discard: o.discard,
                        unreadable: o.unreadable,
                        discard_why: discard_why(o),
                        ..crate::actions::tests::everything()
                    };
                    let keymap = crate::actions::Keymap::defaults(ui.ctx().os());
                    let head = Head {
                        open: true,
                        options: crate::menus::options(ui.ctx(), ID, &keymap, &state),
                        enabled: history.is_some(),
                        photo: scene.photo,
                        ..Head::default()
                    };
                    let tools = apertrust_tools::TOOLS;
                    let (mut pressed, mut actions) = (Vec::new(), Vec::new());
                    ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let (toggleable, editable) = (&scene.toggleable, scene.editable);
                        let page = |ui: &mut egui::Ui| {
                            list(
                                ui,
                                history,
                                tools,
                                toggleable,
                                editable,
                                today(),
                                scene.alone,
                            )
                        };
                        (pressed, actions) = tab(ui, head, scene.resettable, page, |_| {});
                    });
                    scene.actions.extend(actions);
                    scene.pressed.extend(pressed);
                },
                Scene {
                    options: options(history.as_ref(), true, false),
                    photo: None,
                    history,
                    editable: true,
                    resettable: true,
                    toggleable: (apertrust_tools::TOOLS.iter())
                        .map(|tool| tool.definition())
                        .filter(|definition| !definition.always_on)
                        .map(|definition| (definition.tool.id, Applied::AtDefaults))
                        .collect(),
                    actions: Vec::new(),
                    pressed: Vec::new(),
                    panel: None,
                    alone: true,
                },
            )
    }

    fn photo_scene(end: usize) -> Harness<'static, Scene> {
        scene(
            Theme::default(),
            egui::vec2(320.0, 520.0),
            Some(photo_s(end)),
        )
    }

    /// The list's line named `name`, or "`name`, what changed".
    fn item<'a>(harness: &'a Harness<'_, Scene>, name: &'a str) -> egui_kittest::Node<'a> {
        let named = |node: &egui_kittest::Node<'_>| {
            let label = node.accesskit_node().label().unwrap_or_default();
            label == name || label.starts_with(&format!("{name}, "))
        };
        (harness.query_all_by_role(AccessRole::TreeItem))
            .find(named)
            .unwrap_or_else(|| panic!("no line {name}"))
    }

    /// Whether a line named `name` is shown.
    fn shows(harness: &Harness<'_, Scene>, name: &str) -> bool {
        (harness.query_all_by_role(AccessRole::TreeItem)).any(|node| {
            let label = node.accesskit_node().label().unwrap_or_default();
            label == name || label.starts_with(&format!("{name}, "))
        })
    }

    /// Opens or closes the group named `name` with a click on its chevron.
    fn chevron(harness: &mut Harness<'_, Scene>, name: &str) {
        let line = item(harness, name).rect();
        let at = pos2(line.left() + 56.0, line.center().y);
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run();
    }

    #[test]
    fn a_click_goes_to_a_step_and_shift_click_opens_its_tool() {
        let mut harness = photo_scene(3);
        harness.run();
        item(&harness, "Step 1: Exposure").click();
        harness.run();
        item(&harness, "Step 5: Exposure").click();
        harness.run();
        item(&harness, "Original").click();
        harness.run();
        // The end where it is: nothing, as darktable's click on its active item.
        item(&harness, "Step 3: Exposure").click();
        harness.run();
        assert_eq!(
            harness.state().actions,
            [
                Action::GoTo(Some(StepId(0xa1))),
                Action::GoTo(Some(StepId(0xa5))),
                Action::GoTo(None),
            ]
        );
        harness.state_mut().actions.clear();
        // Shift-click opens the tool, of a step, the end's too; Original has none.
        let shift_click = |harness: &mut Harness<'_, Scene>, name: &str| {
            item(harness, name).click_modifiers(egui::Modifiers::SHIFT);
            harness.run();
        };
        shift_click(&mut harness, "Step 2: Grain");
        shift_click(&mut harness, "Step 3: Exposure");
        shift_click(&mut harness, "Original");
        assert_eq!(
            harness.state().actions,
            [Action::Open("grain"), Action::Open("exposure")]
        );
        // On a photo that takes no edit, a click goes nowhere; Shift-click still opens.
        harness.state_mut().actions.clear();
        harness.state_mut().editable = false;
        harness.run();
        item(&harness, "Step 1: Exposure").click();
        harness.run();
        item(&harness, "Step 2: Grain").click();
        harness.run();
        shift_click(&mut harness, "Step 2: Grain");
        assert_eq!(harness.state().actions, [Action::Open("grain")]);
    }

    /// The rocker named `name`, if drawn: its pressed state, a toggle's.
    fn rocker(harness: &Harness<'_, Scene>, name: &str) -> Option<Option<Toggled>> {
        (harness.query_by_role_and_label(AccessRole::Button, name))
            .map(|node| node.accesskit_node().toggled())
    }

    /// Whether any rocker is drawn.
    fn any_rocker(harness: &Harness<'_, Scene>) -> bool {
        (harness.query_all_by_role(AccessRole::Button)).any(|node| {
            let label = node.accesskit_node().label().unwrap_or_default();
            label.starts_with("Apply ")
        })
    }

    /// Sets whether `tool`, not always on, is on, as the mirror's values would report it.
    fn turned(harness: &mut Harness<'_, Scene>, tool: &str, on: bool) {
        let toggleable = &mut harness.state_mut().toggleable;
        let at = toggleable.iter().position(|(id, _)| *id == tool).unwrap();
        toggleable[at].1 = if on {
            Applied::AtDefaults
        } else {
            Applied::Off
        };
        harness.run();
    }

    /// The rocker's toggle of `tool`, turning it on where `on`.
    fn enable(tool: &'static str, on: bool) -> Action {
        Action::Enable { tool, on }
    }

    /// The primary button pressed or let go at `at`.
    fn button(harness: &mut Harness<'_, Scene>, at: egui::Pos2, pressed: bool) {
        harness.event(egui::Event::PointerMoved(at));
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }

    /// Whether the line named `name` has its name struck through: a level line across its
    /// name's middle.
    fn struck(harness: &Harness<'_, Scene>, name: &str) -> bool {
        fn level(shape: &egui::Shape, within: egui::Rect) -> bool {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().any(|shape| level(shape, within)),
                egui::Shape::LineSegment { points: [a, b], .. } => {
                    a.y == b.y && (b.x - a.x).abs() > 8.0 && within.contains(*a)
                }
                _ => false,
            }
        }
        let line = item(harness, name).rect();
        let middle = egui::Rect::from_center_size(line.center(), vec2(line.width(), 6.0));
        (harness.output().shapes.iter()).any(|clipped| level(&clipped.shape, middle))
    }

    /// The rocker at the end of a step's line of a switched tool (decision 115): none at rest,
    /// the tool on or off; under the pointer, the header's rocker, named as it is, pressed
    /// while the tool is on and described by the tool's state; a click turning the tool off,
    /// then on, and going to no step. With the line's focus, and with its own after Tab,
    /// where Space and Enter toggle it. On a photo that takes no edits it shows the state
    /// and takes no click.
    #[test]
    fn the_rocker_toggles_its_switched_tool() {
        const GRAIN: &str = "Apply Grain";
        let mut harness = photo_scene(3);
        harness.run();
        assert!(!any_rocker(&harness));
        // Off, no crossed-out rocker at rest either: its lines struck through say so.
        turned(&mut harness, "grain", false);
        assert!(!any_rocker(&harness));
        turned(&mut harness, "grain", true);
        item(&harness, "Step 2: Grain").hover();
        harness.run();
        assert_eq!(rocker(&harness, GRAIN), Some(Some(Toggled::True)));
        // Described as the header's rocker is.
        let said = |harness: &Harness<'_, Scene>| {
            let node = harness.get_by_role_and_label(AccessRole::Button, GRAIN);
            node.accesskit_node().description().unwrap_or_default()
        };
        assert_eq!(said(&harness), "Applied at its defaults");
        harness
            .get_by_role_and_label(AccessRole::Button, GRAIN)
            .click();
        harness.run();
        assert_eq!(harness.state().actions, [enable("grain", false)]);
        // Off: not pressed, and a click turns it on.
        harness.state_mut().actions.clear();
        turned(&mut harness, "grain", false);
        assert_eq!(rocker(&harness, GRAIN), Some(Some(Toggled::False)));
        assert_eq!(said(&harness), "Not applied");
        harness
            .get_by_role_and_label(AccessRole::Button, GRAIN)
            .click();
        harness.run();
        assert_eq!(harness.state().actions, [enable("grain", true)]);
        // The keys: the line's focus shows it, Tab moves the focus onto it, and Space and
        // Enter there toggle it.
        harness.state_mut().actions.clear();
        turned(&mut harness, "grain", true);
        harness.remove_cursor();
        harness.run();
        assert!(!any_rocker(&harness));
        item(&harness, "Step 2: Grain").focus();
        harness.run();
        assert!(rocker(&harness, GRAIN).is_some());
        harness.key_press(Key::Tab);
        harness.run();
        harness.run();
        assert!(
            harness
                .get_by_role_and_label(AccessRole::Button, GRAIN)
                .is_focused()
        );
        for key in [Key::Space, Key::Enter] {
            harness.key_press(key);
            harness.run();
        }
        assert_eq!(
            harness.state().actions,
            [enable("grain", false), enable("grain", false)]
        );
        assert!(
            harness
                .get_by_role_and_label(AccessRole::Button, GRAIN)
                .is_focused()
        );
        // A photo that takes no edits: the state shown, no click taken.
        harness.state_mut().actions.clear();
        harness.state_mut().editable = false;
        turned(&mut harness, "grain", false);
        item(&harness, "Step 2: Grain").hover();
        harness.run();
        let node = harness.get_by_role_and_label(AccessRole::Button, GRAIN);
        assert_eq!(node.accesskit_node().toggled(), Some(Toggled::False));
        assert!(node.accesskit_node().is_disabled());
        let at = node.rect().center();
        button(&mut harness, at, true);
        button(&mut harness, at, false);
        harness.run();
        assert!(harness.state().actions.is_empty());
        assert!(struck(&harness, "Step 2: Grain"));
    }

    /// The rocker on a step of a tool on by default, Exposure (decision 115): under the pointer
    /// alone, a click turning it off, then on, as on a switched tool's. At Original, every
    /// step after the end, none.
    #[test]
    fn the_rocker_toggles_a_tool_on_by_default() {
        const EXPOSURE: &str = "Apply Exposure";
        let mut harness = photo_scene(3);
        harness.remove_cursor();
        harness.run();
        assert!(!any_rocker(&harness));
        item(&harness, "Step 3: Exposure").hover();
        harness.run();
        assert_eq!(rocker(&harness, EXPOSURE), Some(Some(Toggled::True)));
        harness
            .get_by_role_and_label(AccessRole::Button, EXPOSURE)
            .click();
        harness.run();
        assert_eq!(harness.state().actions, [enable("exposure", false)]);
        turned(&mut harness, "exposure", false);
        assert_eq!(rocker(&harness, EXPOSURE), Some(Some(Toggled::False)));
        harness
            .get_by_role_and_label(AccessRole::Button, EXPOSURE)
            .click();
        harness.run();
        assert_eq!(
            harness.state().actions,
            [enable("exposure", false), enable("exposure", true)]
        );
        // At Original every step is after the end: no rocker.
        let mut harness = photo_scene(0);
        turned(&mut harness, "exposure", false);
        item(&harness, "Step 1: Exposure").hover();
        harness.run();
        assert!(!any_rocker(&harness));
    }

    /// The rocker is on a step up to the history's end alone, the end's own among them: none
    /// on a step after it, which does not apply.
    #[test]
    fn the_rocker_is_on_a_step_up_to_the_end_alone() {
        let mut harness = photo_scene(2);
        harness.run();
        item(&harness, "Step 3: Exposure").hover();
        harness.run();
        assert!(!any_rocker(&harness));
        item(&harness, "Step 2: Grain").hover();
        harness.run();
        assert!(rocker(&harness, "Apply Grain").is_some());
        item(&harness, "Step 1: Exposure").hover();
        harness.run();
        assert!(rocker(&harness, "Apply Exposure").is_some());
    }

    /// While a switched tool is off its name is struck through on its lines, and only on
    /// its own: not on another tool's, nor on Reset's, which names several; its lines'
    /// descriptions say first that it is not applied.
    #[test]
    fn a_tool_s_lines_are_struck_through_while_it_is_off() {
        let steps = (1..=4)
            .map(|n| step(n, &[if n % 2 == 0 { "grain" } else { "vignette" }], None))
            .collect();
        let mut harness = scene(
            Theme::default(),
            egui::vec2(320.0, 400.0),
            Some(history(4, steps, None, None)),
        );
        harness.remove_cursor();
        harness.run();
        let lines = [
            "Step 1: Vignetting",
            "Step 2: Grain",
            "Step 3: Vignetting",
            "Step 4: Grain",
        ];
        let struck_lines = |harness: &Harness<'_, Scene>| {
            (lines.iter().copied())
                .filter(|line| struck(harness, line))
                .collect::<Vec<_>>()
        };
        assert!(struck_lines(&harness).is_empty());
        turned(&mut harness, "grain", false);
        assert_eq!(struck_lines(&harness), ["Step 2: Grain", "Step 4: Grain"]);
        turned(&mut harness, "grain", true);
        assert!(struck_lines(&harness).is_empty());
        let mut harness = photo_scene(3);
        harness.remove_cursor();
        let said = |harness: &Harness<'_, Scene>, name| {
            let node = item(harness, name).accesskit_node();
            node.description().unwrap_or_default().to_owned()
        };
        assert!(!said(&harness, "Step 2: Grain").starts_with("Not applied"));
        turned(&mut harness, "grain", false);
        assert!(struck(&harness, "Step 2: Grain"));
        assert!(!struck(&harness, "Step 4: Reset"));
        assert!(!struck(&harness, "Step 3: Exposure"));
        // Screen readers hear it too, as a later step's: "Not applied" first.
        assert!(said(&harness, "Step 2: Grain").starts_with("Not applied\n"));
        assert!(!said(&harness, "Step 3: Exposure").starts_with("Not applied"));
    }

    /// A press on a line's rocker before the rocker is drawn, the pointer arriving and pressing in
    /// one frame, as a tap does, is the rocker's: its release toggles the tool and goes to no
    /// step.
    #[test]
    fn a_press_on_a_rocker_not_yet_drawn_toggles_its_tool() {
        let mut harness = photo_scene(3);
        harness.remove_cursor();
        harness.run();
        assert!(!any_rocker(&harness));
        let line = item(&harness, "Step 2: Grain").rect();
        let at = egui::pos2(line.right() - ROCKER / 2.0, line.center().y);
        harness.state_mut().actions.clear();
        // Both in one frame: the harness gives each event it queues a frame of its own.
        let events = &mut harness.input_mut().events;
        events.push(egui::Event::PointerMoved(at));
        events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
        assert!(harness.state().actions.is_empty());
        button(&mut harness, at, false);
        harness.run();
        assert_eq!(harness.state().actions, [enable("grain", false)]);
    }

    /// A press on the rocker's place on a step after the end, where no rocker is offered, is
    /// no rocker's, though the end moves past that step before it is let go: its release
    /// toggles nothing.
    #[test]
    fn a_press_where_no_rocker_is_offered_toggles_nothing_when_the_end_moves() {
        let mut harness = photo_scene(1);
        harness.remove_cursor();
        harness.run();
        let line = item(&harness, "Step 2: Grain").rect();
        let at = egui::pos2(line.right() - ROCKER / 2.0, line.center().y);
        harness.state_mut().actions.clear();
        let events = &mut harness.input_mut().events;
        events.push(egui::Event::PointerMoved(at));
        events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
        assert!(!any_rocker(&harness));
        // The end moves past the step while the button is down.
        harness.state_mut().history = Some(photo_s(3));
        harness.step();
        button(&mut harness, at, false);
        harness.run();
        let actions = &harness.state().actions;
        assert!(
            !actions.iter().any(|a| matches!(a, Action::Enable { .. })),
            "{actions:?}"
        );
    }

    /// A tap on a line's rocker, the pointer arriving, pressing and letting go in one frame,
    /// toggles the tool and goes to no step.
    #[test]
    fn a_tap_on_a_rocker_toggles_its_tool() {
        let mut harness = photo_scene(3);
        harness.remove_cursor();
        harness.run();
        let line = item(&harness, "Step 2: Grain").rect();
        let at = egui::pos2(line.right() - ROCKER / 2.0, line.center().y);
        harness.state_mut().actions.clear();
        // All in one frame: the harness gives each event it queues a frame of its own.
        let events = &mut harness.input_mut().events;
        events.push(egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        harness.run();
        assert_eq!(harness.state().actions, [enable("grain", false)]);
    }

    /// A context click on the rocker is the line's: a Control-click on the Mac, and a
    /// right-click, open the step's menu, as on the rest of the line, and never toggle the
    /// tool.
    #[test]
    fn a_context_click_on_the_rocker_opens_the_step_s_menu_and_never_toggles() {
        let control = egui::Modifiers {
            ctrl: true,
            ..egui::Modifiers::NONE
        };
        for (os, button, modifiers) in [
            (
                egui::os::OperatingSystem::Mac,
                egui::PointerButton::Primary,
                control,
            ),
            (
                egui::os::OperatingSystem::Nix,
                egui::PointerButton::Secondary,
                egui::Modifiers::NONE,
            ),
        ] {
            let size = egui::vec2(320.0, 520.0);
            let mut harness = scene_on(Theme::default(), size, Some(photo_s(3)), Some(os));
            harness.run();
            item(&harness, "Step 2: Grain").hover();
            harness.run();
            let at = harness
                .get_by_role_and_label(AccessRole::Button, "Apply Grain")
                .rect()
                .center();
            harness.event(egui::Event::PointerMoved(at));
            harness.run();
            for pressed in [true, false] {
                harness.event(egui::Event::PointerButton {
                    pos: at,
                    button,
                    pressed,
                    modifiers,
                });
                harness.run();
            }
            let actions = &harness.state().actions;
            assert!(
                !actions.iter().any(|a| matches!(a, Action::Enable { .. })),
                "{os:?}: {actions:?}"
            );
            assert!(
                matches!(
                    actions[..],
                    [Action::Menu(StepMenu {
                        step: StepId(0xa2),
                        number: 2,
                        ..
                    })]
                ),
                "{os:?}: {actions:?}"
            );
        }
    }

    /// The rocker as the board draws it: the pointer on Grain's rocker, lit, no tooltip shown;
    /// then Grain turned off, the rocker Off and Grain's name struck through.
    #[test]
    fn the_rocker_is_photographed() {
        let mut results = egui_kittest::SnapshotResults::new();
        let mut harness = scene(
            Theme::builtin(Builtin::Dark),
            egui::vec2(640.0, 480.0),
            Some(photo_s(3)),
        );
        harness.run();
        item(&harness, "Step 2: Grain").hover();
        harness.run();
        let at = harness
            .get_by_role_and_label(AccessRole::Button, "Apply Grain")
            .rect()
            .center();
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
        harness.snapshot("history-tab-rocker");
        results.extend(harness.take_snapshot_results());
        turned(&mut harness, "grain", false);
        harness.snapshot("history-tab-rocker-off");
        results.extend(harness.take_snapshot_results());
    }

    /// The rocker is on a step of a tool that is not always on alone, switched or on by
    /// default: none on a step of an always-on tool, the default steps' among them, on
    /// Reset's line, a group's or the Defaults', nor on Original.
    #[test]
    fn the_rocker_is_on_a_step_of_a_tool_not_always_on_alone() {
        let mut harness = photo_scene(3);
        harness.run();
        for name in ["Step 4: Reset", "Original"] {
            item(&harness, name).hover();
            harness.run();
            assert!(!any_rocker(&harness), "{name}");
        }
        for (name, rocker_name) in [
            ("Step 2: Grain", "Apply Grain"),
            ("Step 3: Exposure", "Apply Exposure"),
        ] {
            item(&harness, name).hover();
            harness.run();
            assert!(rocker(&harness, rocker_name).is_some(), "{name}");
        }
        let mut harness = scene(
            Theme::default(),
            egui::vec2(320.0, 900.0),
            Some(with_defaults(styled(6), 4)),
        );
        harness.run();
        for name in [
            "Steps 13 to 15: Warm film",
            "Steps 1 to 10: Defaults",
            "Step 1: Raw black/white point",
        ] {
            item(&harness, name).hover();
            harness.run();
            assert!(!any_rocker(&harness), "{name}");
        }
    }

    /// The default steps are inside the Defaults' group, closed at first: a click on the
    /// group goes to its last step, as a batch's does, a click on one inside it to it, and
    /// Shift-click opens its tool.
    #[test]
    fn a_click_on_the_defaults_goes_to_their_last_step() {
        let mut harness = scene(
            Theme::default(),
            egui::vec2(320.0, 640.0),
            Some(with_defaults(photo_s(5), DEFAULT_STEPS + 3)),
        );
        harness.run();
        let group = "Steps 1 to 10: Defaults";
        assert!(!shows(&harness, "Step 1: Raw black/white point"));
        item(&harness, group).click();
        harness.run();
        chevron(&mut harness, group);
        item(&harness, "Step 1: Raw black/white point").click();
        harness.run();
        item(&harness, "Step 2: Demosaic").click_modifiers(egui::Modifiers::SHIFT);
        harness.run();
        assert_eq!(
            harness.state().actions,
            [
                Action::GoTo(Some(StepId(0xd9))),
                Action::GoTo(Some(StepId(0xd0))),
                Action::Open("demosaic"),
            ]
        );
    }

    /// A line's hover band says it takes a click or a Shift-click: a step always, its
    /// Shift-click opening its tool; Original only while a click on it goes somewhere,
    /// not at end 0 nor on a photo that takes no edit.
    #[test]
    fn the_hover_band_marks_a_line_that_takes_a_click_or_a_shift_click() {
        let lines = |end| lines_in(Some(&photo_s(end)), Locale::EnGb);
        let named = |lines: &[Line], name: &str| {
            (lines.iter().find(|line| line.name == name).cloned()).expect(name)
        };
        let at_0 = lines(0);
        assert!(!named(&at_0, "Original").takes(true));
        assert!(named(&at_0, "Grain").takes(true));
        assert!(named(&at_0, "Grain").takes(false));
        let at_3 = lines(3);
        assert!(named(&at_3, "Original").takes(true));
        assert!(!named(&at_3, "Original").takes(false));
        assert!(named(&at_3, "Grain").takes(false));
    }

    /// At end 0, a click on Original changes nothing: the end is there already, Original
    /// chosen, the default steps' group undone with the photo's steps.
    #[test]
    fn at_end_0_a_click_on_original_goes_nowhere() {
        let mut harness = scene(
            Theme::default(),
            egui::vec2(320.0, 640.0),
            Some(with_defaults(photo_s(5), 0)),
        );
        harness.run();
        let selected =
            |harness: &Harness<'_, Scene>, name| item(harness, name).accesskit_node().is_selected();
        assert_eq!(selected(&harness, "Original"), Some(true));
        assert_eq!(selected(&harness, "Steps 1 to 10: Defaults"), Some(false));
        item(&harness, "Original").click();
        harness.run();
        assert!(harness.state().actions.is_empty());
        item(&harness, "Step 11: Exposure").click();
        harness.run();
        assert_eq!(harness.state().actions, [Action::GoTo(Some(StepId(0xa1)))]);
    }

    /// What the options offer, from what `History` tells: Compress where a step follows the
    /// end or is not a default one, Truncate where one lies after the end, a default one
    /// among them, Discard where the history is not a new photo's; none where the photo
    /// takes no edits, Discard alone where its history cannot be read.
    #[test]
    fn the_options_offer_only_what_the_history_shows_they_can_do() {
        let options = |history: &History, takes, unreadable| {
            let o = options(Some(history), takes, unreadable);
            (o.compress, o.truncate, o.discard)
        };
        let steps = photo_s(3);
        let last = steps.steps.len();
        assert_eq!(options(&steps, true, false), (true, true, true));
        // At the last step, nothing after the end to drop.
        let at_last = History {
            end: last,
            ..steps.clone()
        };
        assert_eq!(options(&at_last, true, false), (true, false, true));
        // At Original every step is after the end.
        assert_eq!(
            options(&with_defaults(photo_s(0), 0), true, false),
            (true, true, true)
        );
        // A new photo's default steps alone, the end after them: nothing to do. The end
        // among them: Compress and Truncate drop the later ones, and Discard applies them
        // all again.
        let defaults = |end| History {
            steps: with_defaults(photo_s(0), 0).steps[..DEFAULT_STEPS].to_vec(),
            end,
            ..photo_s(0)
        };
        assert_eq!(
            options(&defaults(DEFAULT_STEPS), true, false),
            (false, false, false)
        );
        assert_eq!(options(&defaults(4), true, false), (true, true, true));
        // Not live, or open for viewing only: nothing, but Discard on an unreadable one.
        assert_eq!(options(&steps, false, false), (false, false, false));
        assert_eq!(options(&steps, false, true), (false, false, true));
        let none = super::options(None, false, true);
        assert_eq!(
            (none.compress, none.truncate, none.discard),
            (false, false, true)
        );
        assert_eq!(super::options(None, true, false), Options::default());
    }

    /// What a step's menu's items can do on a step (decision 91): Go to Step anywhere but
    /// the end; Truncate after Here where a step lies after it, a default step alone among
    /// them; nothing on a step the history no longer holds.
    #[test]
    fn a_step_s_menu_offers_what_its_step_can_do() {
        let history = with_defaults(photo_s(0), DEFAULT_STEPS + 3);
        let at = |id, tool| stepping(Some(&history), StepId(id), tool);
        let stepped = |end, tool, truncate| {
            Some(Stepping {
                end,
                tool,
                truncate,
            })
        };
        // The end, the person's third step, with two after it.
        assert_eq!(at(0xa3, true), stepped(true, true, true));
        // The last: nothing after it to drop.
        assert_eq!(at(0xa5, false), stepped(false, false, false));
        // A default step, the person's steps after it.
        assert_eq!(at(0xd0, true), stepped(false, true, true));
        // Default steps alone after it, which it drops too.
        let defaults = History {
            steps: history.steps[..DEFAULT_STEPS].to_vec(),
            end: 2,
            ..history.clone()
        };
        let first = stepping(Some(&defaults), StepId(0xd0), true);
        assert_eq!(first, stepped(false, true, true));
        assert_eq!(at(0xff, true), None);
        assert_eq!(stepping(None, StepId(0xa1), true), None);
    }

    /// Opens the header's options, ⋯.
    fn open_options(harness: &mut Harness<'_, Scene>) {
        harness
            .get_by_role_and_label(AccessRole::Button, "History options")
            .click();
        harness.run();
    }

    /// The registry action `id`, as History's header runs it.
    fn run(id: crate::actions::ActionId) -> Pressed {
        Pressed::Run(id)
    }

    /// The header's ⋯, its declared items: Compress History, Truncate History, an item of
    /// its own, Create a Style… and Discard History…, each with its tip, each running its
    /// registry action; where one cannot run it is disabled and runs nothing.
    #[test]
    fn the_options_compress_truncate_and_discard_each_an_item_of_its_own() {
        use crate::actions::ActionId;
        let mut harness = photo_scene(3);
        harness.run();
        open_options(&mut harness);
        for name in [
            "Compress History",
            "Truncate History",
            "Create a Style…",
            "Discard History…",
        ] {
            let item = harness.get_by_role_and_label(AccessRole::MenuItem, name);
            assert!(!item.accesskit_node().is_disabled(), "{name}");
        }
        // ⋯ again closes it.
        open_options(&mut harness);
        for (name, id) in [
            ("Compress History", ActionId::COMPRESS_HISTORY),
            ("Truncate History", ActionId::TRUNCATE_HISTORY),
            ("Create a Style…", ActionId::CREATE_STYLE),
            ("Discard History…", ActionId::DISCARD_HISTORY),
        ] {
            harness.state_mut().pressed.clear();
            open_options(&mut harness);
            harness
                .get_by_role_and_label(AccessRole::MenuItem, name)
                .click();
            harness.run();
            assert_eq!(harness.state().pressed, [run(id)], "{name}");
        }
        assert!(harness.state().actions.is_empty());
        // With nothing after the end, Truncate History is disabled.
        harness.state_mut().pressed.clear();
        let last = photo_s(3).steps.len();
        harness.state_mut().options = options(Some(&photo_s(last)), true, false);
        open_options(&mut harness);
        let truncate = harness.get_by_role_and_label(AccessRole::MenuItem, "Truncate History");
        assert!(truncate.accesskit_node().is_disabled());
        truncate.click();
        harness.run();
        assert!(harness.state().pressed.is_empty());
        open_options(&mut harness);
        // Where nothing can run, each is disabled and a click runs nothing.
        harness.state_mut().options = Options::default();
        open_options(&mut harness);
        for name in ["Compress History", "Discard History…"] {
            let item = harness.get_by_role_and_label(AccessRole::MenuItem, name);
            assert!(item.accesskit_node().is_disabled(), "{name}");
            item.click();
            harness.run();
        }
        assert!(harness.state().pressed.is_empty());
    }

    /// History's ⋯, a utility's (decision 91): the app's Reset first, before its own items,
    /// enabled as its ↺, Reset edit, is and running as it does; no Copy Settings or Paste
    /// Settings, which are a processing tool's.
    #[test]
    fn the_options_begin_with_reset_as_the_header_s() {
        let mut harness = photo_scene(3);
        harness.run();
        open_options(&mut harness);
        let top = |h: &Harness<'_, Scene>, words: &str| {
            h.get_by_role_and_label(AccessRole::MenuItem, words)
                .rect()
                .top()
        };
        assert!(top(&harness, "Reset") < top(&harness, "Compress History"));
        assert!(harness.query_by_label("Copy Settings").is_none());
        assert!(harness.query_by_label("Paste Settings").is_none());
        harness
            .get_by_role_and_label(AccessRole::MenuItem, "Reset")
            .click();
        harness.run();
        assert_eq!(
            harness.state().pressed,
            [run(crate::actions::ActionId::RESET)]
        );
        harness.state_mut().pressed.clear();
        harness.state_mut().resettable = false;
        open_options(&mut harness);
        let reset = harness.get_by_role_and_label(AccessRole::MenuItem, "Reset");
        assert!(reset.accesskit_node().is_disabled());
        reset.click();
        harness.run();
        assert!(harness.state().pressed.is_empty());
    }

    /// A menu opened for one photo closes as another opens, and chooses nothing for it.
    #[test]
    fn the_options_menu_closes_as_another_photo_opens() {
        let mut harness = photo_scene(3);
        harness.state_mut().photo = Some(1);
        harness.run();
        open_options(&mut harness);
        assert!(harness.query_by_label("Compress History").is_some());
        harness.state_mut().photo = Some(2);
        harness.run();
        harness.run();
        assert!(harness.query_by_label("Compress History").is_none());
        assert!(harness.state().pressed.is_empty());
        // Opened for this photo, it chooses for it.
        open_options(&mut harness);
        harness
            .get_by_role_and_label(AccessRole::MenuItem, "Compress History")
            .click();
        harness.run();
        let compress = run(crate::actions::ActionId::COMPRESS_HISTORY);
        assert_eq!(harness.state().pressed, [compress]);
    }

    /// Discard History…'s tip where no alert can be shown: the setting's way out where the
    /// edit reads whole, none where it cannot be read, which always asks.
    #[test]
    fn where_no_alert_can_be_shown_discard_says_why() {
        let blocked = |unreadable| Options {
            no_alert: true,
            unreadable,
            ..Options::default()
        };
        assert_eq!(discard_why(Options::default()), None);
        assert_eq!(
            discard_why(blocked(false)),
            Some("history-discard-no-alert")
        );
        assert_eq!(
            discard_why(blocked(true)),
            Some("history-discard-no-alert-unreadable")
        );
    }

    /// The options as the board draws them, Truncate History an item of its own.
    #[test]
    fn the_options_are_photographed() {
        let mut harness = scene(
            Theme::builtin(Builtin::Dark),
            egui::vec2(480.0, 360.0),
            Some(photo_s(3)),
        );
        harness.run();
        open_options(&mut harness);
        harness.snapshot("history-tab-options");
    }

    #[test]
    fn reset_in_the_header_runs_while_the_edit_holds_anything() {
        let mut harness = photo_scene(3);
        harness.run();
        harness
            .get_by_role_and_label(AccessRole::Button, "Reset edit")
            .click();
        harness.run();
        let reset = run(crate::actions::ActionId::RESET);
        assert_eq!(harness.state().pressed, [reset]);
        harness.state_mut().pressed.clear();
        harness.state_mut().resettable = false;
        harness.run();
        let reset = harness.get_by_role_and_label(AccessRole::Button, "Reset edit");
        assert!(reset.accesskit_node().is_disabled());
        reset.click();
        harness.run();
        assert!(harness.state().pressed.is_empty());
        // The header opens and closes the section, as every section's.
        harness
            .get_by_role_and_label(AccessRole::Button, "History")
            .click();
        harness.run();
        assert_eq!(harness.state().pressed, [Pressed::Toggle]);
    }

    #[test]
    fn the_arrows_move_between_lines_and_enter_goes_to_the_step() {
        let mut harness = photo_scene(3);
        harness.run();
        item(&harness, "Step 3: Exposure").focus();
        harness.run();
        harness.key_press(egui::Key::ArrowDown);
        harness.run();
        assert!(
            item(&harness, "Step 2: Grain")
                .accesskit_node()
                .is_focused()
        );
        harness.key_press(egui::Key::ArrowDown);
        harness.run();
        harness.key_press(egui::Key::ArrowUp);
        harness.run();
        harness.key_press(egui::Key::ArrowUp);
        harness.run();
        assert!(
            item(&harness, "Step 3: Exposure")
                .accesskit_node()
                .is_focused()
        );
        harness.key_press(egui::Key::ArrowUp);
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert_eq!(harness.state().actions, [Action::GoTo(Some(StepId(0xa4)))]);
        // Home the newest line, End Original, and neither leaves the list.
        let focused = |harness: &Harness<'_, Scene>, name| item(harness, name).is_focused();
        harness.key_press(egui::Key::End);
        harness.run();
        assert!(focused(&harness, "Original"));
        harness.key_press(egui::Key::ArrowDown);
        harness.run();
        assert!(focused(&harness, "Original"));
        harness.key_press(egui::Key::Home);
        harness.run();
        assert!(focused(&harness, "Step 5: Exposure"));
        harness.key_press(egui::Key::ArrowUp);
        harness.run();
        assert!(focused(&harness, "Step 5: Exposure"));
        // → opens the Defaults, the default steps' group, and goes into them open; ← goes
        // back to their line and closes them.
        let mut harness = scene(
            Theme::default(),
            egui::vec2(320.0, 640.0),
            Some(with_defaults(photo_s(5), DEFAULT_STEPS + 5)),
        );
        harness.run();
        let group = "Steps 1 to 10: Defaults";
        item(&harness, "Step 15: Exposure").focus();
        harness.run();
        harness.key_press(egui::Key::End);
        harness.run();
        harness.key_press(egui::Key::ArrowUp);
        harness.run();
        assert!(focused(&harness, group));
        harness.key_press(egui::Key::ArrowRight);
        harness.run();
        assert!(shows(&harness, "Step 10: AgX"));
        assert!(focused(&harness, group));
        harness.key_press(egui::Key::ArrowRight);
        harness.run();
        assert!(focused(&harness, "Step 10: AgX"));
        harness.key_press(egui::Key::ArrowDown);
        harness.run();
        assert!(focused(&harness, "Step 9: Colour calibration"));
        // Shift+Enter opens the line's tool.
        harness.state_mut().actions.clear();
        harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
        harness.run();
        assert_eq!(harness.state().actions, [Action::Open("channelmixerrgb")]);
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        assert!(focused(&harness, group));
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        assert!(!shows(&harness, "Step 10: AgX"));
        assert!(focused(&harness, group));
    }

    #[test]
    fn screen_readers_hear_each_line_s_name_tooltip_and_the_end() {
        let mut harness = photo_scene(3);
        harness.run();
        let list = harness.get_by_role_and_label(AccessRole::Tree, "History");
        // Today's heading, the five steps, the undone mark under the two undone, and
        // Original.
        assert_eq!(list.children().count(), 8);
        harness.get_by_role_and_label(AccessRole::Heading, "Today");
        let end = item(&harness, "Step 3: Exposure");
        assert_eq!(end.accesskit_node().is_selected(), Some(true));
        let first = item(&harness, "Step 1: Exposure");
        assert_eq!(first.accesskit_node().is_selected(), Some(false));
        assert_eq!(
            first.accesskit_node().description().as_deref(),
            Some("Exposure, +0.700 EV to +1.200 EV; You, 21/10/2026, 17:52")
        );
        // A step after the end says first that it does not apply.
        let later = item(&harness, "Step 5: Exposure");
        let said = later.accesskit_node().description().unwrap_or_default();
        assert!(said.starts_with("Not applied\n"), "{said}");
        // The Defaults' line, the default steps' group: a top item, level 0, expanded or
        // not, its numbers, name and how many, its default steps a level down.
        let mut harness = scene(
            Theme::default(),
            egui::vec2(320.0, 640.0),
            Some(with_defaults(photo_s(5), DEFAULT_STEPS + 3)),
        );
        harness.run();
        let group = "Steps 1 to 10: Defaults";
        let defaults = item(
            &harness,
            "Steps 1 to 10: Defaults, 10 tools every photo runs",
        );
        assert_eq!(defaults.accesskit_node().level(), Some(0));
        assert_eq!(defaults.accesskit_node().data().is_expanded(), Some(false));
        assert_eq!(
            defaults.accesskit_node().description().as_deref(),
            Some("Default, 21/10/2026, 17:52")
        );
        chevron(&mut harness, group);
        let defaults = item(&harness, group);
        assert_eq!(defaults.accesskit_node().data().is_expanded(), Some(true));
        let default = item(&harness, "Step 8: Exposure");
        assert_eq!(default.accesskit_node().level(), Some(1));
        assert_eq!(
            default.accesskit_node().description().as_deref(),
            Some("Default, 21/10/2026, 17:52")
        );
    }

    #[test]
    fn with_no_history_original_alone_is_drawn_disabled() {
        let mut harness = scene(Theme::default(), egui::vec2(320.0, 120.0), None);
        harness.state_mut().resettable = false;
        harness.run();
        let original = item(&harness, "Original");
        assert!(original.accesskit_node().is_disabled());
        original.click();
        harness.run();
        assert!(harness.state().actions.is_empty());
        assert_eq!(
            harness
                .get_by_role_and_label(AccessRole::Tree, "History")
                .children()
                .count(),
            1
        );
    }

    /// The lines are worded once for a history, a language and a day, and again when any
    /// changes: the end moved, a step described anew, another language, another day.
    #[test]
    fn the_lines_are_worded_once_for_each_history_language_and_day() {
        let ctx = egui::Context::default();
        let tools = apertrust_tools::TOOLS;
        let (en, uk) = (Translator::new(Locale::EnGb), Translator::new(Locale::Uk));
        let history = photo_s(3);
        let kept_now =
            |history: &History, tr: &Translator| kept(&ctx, Some(history), tools, tr, today());
        let first = kept_now(&history, &en);
        assert!(Arc::ptr_eq(&first, &kept_now(&history, &en)));
        let moved = History {
            end: 2,
            ..history.clone()
        };
        let again = kept_now(&moved, &en);
        assert!(!Arc::ptr_eq(&first, &again));
        assert!(again.lines().nth(3).is_some_and(Line::end));
        let mut anew = moved.clone();
        anew.steps[0] = Arc::new((*anew.steps[0]).clone());
        let described = kept_now(&anew, &en);
        assert!(!Arc::ptr_eq(&again, &described));
        let ukrainian = kept_now(&anew, &uk);
        assert_eq!(
            ukrainian.lines().nth(4).map(|line| line.name.as_str()),
            Some("Експозиція")
        );
        // The next day, its heading says Yesterday.
        let tomorrow = kept(&ctx, Some(&anew), tools, &uk, today() + 1);
        assert!(!Arc::ptr_eq(&ukrainian, &tomorrow));
        assert_eq!(
            tomorrow.entries.first(),
            Some(&Entry::Day("Учора, 21 жовтня".to_owned()))
        );
    }

    /// The section as the board draws it: each line saying what changed, the rail, the
    /// end mid-list with the undone mark under the two undone steps and the second step's
    /// tooltip shown under it, in the dark and light themes; and at an older step, the
    /// first, four undone over it.
    #[test]
    fn the_history_section_is_photographed() {
        let mut results = egui_kittest::SnapshotResults::new();
        for (which, name, end, hovered) in [
            (Builtin::Dark, "history-tab-dark", 3, true),
            (Builtin::Light, "history-tab-light", 3, true),
            (Builtin::Dark, "history-tab-older", 1, false),
        ] {
            let mut harness = scene(
                Theme::builtin(which),
                egui::vec2(640.0, 480.0),
                Some(photo_s(end)),
            );
            harness.run();
            if hovered {
                item(&harness, "Step 2: Grain").hover();
                harness.run();
            }
            harness.snapshot(name);
            results.extend(harness.take_snapshot_results());
        }
    }

    /// The numbers' column: wide enough for a two-digit range by default, wider once the
    /// highest step's number needs it; each number centred in it, and the names starting
    /// after the widest.
    #[test]
    fn the_numbers_are_centred_in_a_column_as_wide_as_the_widest() {
        let base = photo_s(0);
        let with = |count: usize| {
            let steps = (0..count)
                .map(|i| Arc::clone(&base.steps[i % base.steps.len()]))
                .collect();
            let history = History {
                steps,
                end: count,
                ..base.clone()
            };
            listed_in(Some(&history), Locale::EnGb)
        };
        // 104 steps, the last four a batch: its range, 101–104, is the widest.
        let batched_at = |count: usize| {
            // The steps cycled, as `with` does, with ids of their own.
            let steps: Vec<Arc<HistoryStep>> = (0..count)
                .map(|i| {
                    let step = &base.steps[i % base.steps.len()];
                    Arc::new(HistoryStep {
                        id: StepId(0x100 + i as u64),
                        batch: (i + 4 >= count).then_some(BatchId(0xb9)),
                        ..(**step).clone()
                    })
                })
                .collect();
            let history = History {
                steps,
                end: count,
                ..base.clone()
            };
            listed_in(Some(&history), Locale::EnGb)
        };
        let lines = [with(9), with(99), with(150), with(12_345), batched_at(104)];
        let mut harness = Harness::builder()
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                move |ui, measured: &mut Vec<(Columns, Vec<f32>)>| {
                    if !measured.is_empty() {
                        return;
                    }
                    let t = theme(ui.ctx());
                    let font = FontId::proportional(t.text.caption);
                    let width_of = |text: &str| {
                        let galley = ui.painter().layout_no_wrap(
                            text.to_owned(),
                            font.clone(),
                            t.colors.text,
                        );
                        galley.size().x
                    };
                    let tr = Translator::new(Locale::EnGb);
                    for listed in &lines {
                        let columns = Columns::of(ui.ctx(), listed, &tr);
                        let widths = ["9", "99", "150", "12345", "12\u{2013}16", "101\u{2013}104"]
                            .map(width_of)
                            .to_vec();
                        measured.push((columns, widths));
                    }
                },
                Vec::new(),
            );
        harness.run();
        let measured = &harness.state()[..];
        let (default, widths) = (measured[0].0, &measured[0].1);
        // Up to 99, and here past it, the two-digit range sets the width.
        assert_eq!(default.width, widths[4]);
        assert_eq!(measured[1].0, default);
        assert_eq!(measured[2].0, default);
        // A number wider than it widens the column, and the names move by as much.
        let wide = measured[3].0;
        assert_eq!(wide.width, widths[3]);
        assert!(wide.name() - default.name() == wide.width - default.width);
        // A batch's range wider than the default widens it too.
        assert!(widths[5] > widths[4]);
        assert_eq!(measured[4].0.width, widths[5]);
        for (columns, widths) in [(default, &widths[..3]), (wide, &widths[..4])] {
            let centre = NUMBERS + columns.width / 2.0;
            for &width in widths {
                let start = columns.number_at(width);
                assert!(
                    (start + width / 2.0 - centre).abs() < 1e-3,
                    "{width} off centre"
                );
                assert!(start >= NUMBERS - 1e-3, "{width} starts before the column");
                assert!(start + width + NAME_GAP <= columns.name() + 1e-3);
            }
        }
    }

    /// What a line shows in a given room: the whole where it fits, else its longest start
    /// with … after it, the space before the … dropped, and nothing where not even one
    /// character and … fit, so a lone … never paints over the tag.
    /// A name gets the room it needs where what changed fits beside it, or a third of the
    /// room is left; else it is cut, leaving what changed up to a third of the room.
    #[test]
    fn a_name_cut_leaves_part_of_what_changed_in_sight() {
        // Both fit.
        assert_eq!(name_room(120.0, 60.0, Some(40.0)), 120.0);
        // What changed is cut, the name whole, a third of the room left to it.
        assert_eq!(name_room(120.0, 80.0, Some(60.0)), 120.0);
        // The name too long: cut to leave a third, or what changed whole where less.
        assert_eq!(name_room(120.0, 110.0, Some(60.0)), 80.0);
        assert_eq!(name_room(120.0, 110.0, Some(20.0)), 100.0);
        // Nothing changed to say: the name has the room.
        assert_eq!(name_room(120.0, 200.0, None), 120.0);
    }

    #[test]
    fn a_line_is_cut_at_its_end_and_never_to_a_lone_ellipsis() {
        // A character a point.
        let width_of = |text: &str| text.chars().count() as f32;
        let shown = |text: &str, room: f32| fit(text, room, width_of);
        assert_eq!(shown("Strength ↑", 10.0).as_deref(), Some("Strength ↑"));
        assert_eq!(shown("Strength ↑", 9.0).as_deref(), Some("Strength…"));
        assert_eq!(shown("Strength ↑", 5.0).as_deref(), Some("Stre…"));
        assert_eq!(shown("Strength ↑", 2.0).as_deref(), Some("S…"));
        assert_eq!(shown("Strength ↑", 1.0), None);
        assert_eq!(shown("Strength ↑", 0.0), None);
        assert_eq!(shown("Strength ↑", -3.0), None);
        assert_eq!(shown("↑", 1.0).as_deref(), Some("↑"));
        assert_eq!(shown("↑", 0.5), None);
        // A space before the cut is dropped.
        assert_eq!(shown("Two controls", 5.0).as_deref(), Some("Two…"));
    }

    /// The section at the Tools panel's narrowest, 240 points: a line's change cut, the
    /// undone mark cut with its whole words in its tooltip, and a tag kept whole.
    #[test]
    fn at_the_narrowest_tools_panel_the_lines_and_the_mark_are_cut() {
        let mut harness = scene(
            Theme::builtin(Builtin::Dark),
            egui::vec2(480.0, 480.0),
            Some(photo_s(3)),
        );
        harness.state_mut().panel = Some(240.0);
        harness.run();
        harness.snapshot("history-tab-narrow");
        let note = (harness.query_all_by_role(AccessRole::Note).next()).expect("the mark");
        assert_eq!(
            note.accesskit_node().label().as_deref(),
            Some("2 undone: your next edit replaces them")
        );
        note.hover();
        harness.run();
        harness.get_by_label("↑ 2 undone · your next edit replaces them");
    }

    /// Each line says what changed after its tool's name, the control with a direction:
    /// a number's label and ↑ or ↓, the arrow alone where it is the tool's own control,
    /// no arrow where it did not move; any other control its label; several how many;
    /// Reset and a default step nothing. Screen readers hear the values
    /// before and after in the step's name.
    #[test]
    fn a_line_says_what_changed_and_which_way() {
        let tr = Translator::new(Locale::EnGb);
        let said = |tool, controls| {
            let step = made(1, StepSource::You, None, vec![change_of(tool, controls)]);
            summary(&step, apertrust_tools::TOOLS, &tr)
        };
        let shown = |text: &str| Some(text.to_owned());
        // The tool's own control: the arrow alone.
        assert_eq!(
            said("exposure", vec![number("exposure", 0.7, 1.2)]),
            shown("↑")
        );
        assert_eq!(
            said("exposure", vec![number("exposure", 1.2, 0.7)]),
            shown("↓")
        );
        assert_eq!(
            said("grain", vec![number("strength", 25.0, 12.0)]),
            shown("Strength ↓")
        );
        // Kept at its value: the label, no arrow; the tool's own, nothing.
        assert_eq!(
            said("grain", vec![number("strength", 25.0, 25.0)]),
            shown("Strength")
        );
        assert_eq!(said("exposure", vec![number("exposure", 0.7, 0.7)]), None);
        // A choice and a toggle: the label alone.
        let choice = ControlChange {
            control: "mode",
            before: ControlValue::Choice(1),
            after: ControlValue::Choice(0),
            mark: [None, None],
        };
        assert_eq!(said("exposure", vec![choice]), shown("Mode"));
        let curve = ControlChange {
            control: "luma_points",
            before: ControlValue::Points(Vec::new()),
            after: ControlValue::Points(vec![[0.5, 0.6]]),
            mark: [None, Some(Mark::Kept)],
        };
        let curved = said("tone_curve", vec![curve]).expect("its label");
        assert!(!curved.contains(['↑', '↓']), "{curved}");
        // Several: how many, in each language.
        let two = vec![
            number("exposure", 0.7, 1.2),
            number("black_level", 0.0, 0.01),
        ];
        assert_eq!(said("exposure", two.clone()), shown("2 controls"));
        let step = made(1, StepSource::You, None, vec![change_of("exposure", two)]);
        let pl = Translator::new(Locale::Pl);
        let uk = Translator::new(Locale::Uk);
        let tools = apertrust_tools::TOOLS;
        assert_eq!(summary(&step, tools, &pl).as_deref(), Some("2 parametry"));
        assert_eq!(summary(&step, tools, &uk).as_deref(), Some("2 параметри"));
        // Reset, a Default step and a newer build's tool: nothing.
        let reset = made(
            2,
            StepSource::You,
            Some(Note::reset()),
            vec![
                change_of("exposure", Vec::new()),
                change_of("grain", Vec::new()),
            ],
        );
        assert_eq!(summary(&reset, tools, &tr), None);
        let applied = made(
            3,
            StepSource::Default,
            None,
            vec![change_of("exposure", vec![number("exposure", 0.0, 0.7)])],
        );
        assert_eq!(summary(&applied, tools, &tr), None);
        assert_eq!(said("lens_2030", Vec::new()), None);
        // An operation's unowned parameter, with no definition: its name, as the tooltip's;
        // rgblevels's, a state made for the test, as no tool owns it yet.
        assert_eq!(
            said("rgblevels", vec![number("gamma", 1.0, 1.2)]),
            shown("gamma ↑")
        );
        let lines = lines_in(Some(&photo_s(3)), Locale::EnGb);
        assert!(
            (lines.iter())
                .all(|line| line.number().is_some() || line.group() || line.change.is_none())
        );
        // Screen readers: the values before and after in the step's name.
        let mut harness = photo_scene(3);
        harness.run();
        harness.get_by_role_and_label(
            AccessRole::TreeItem,
            "Step 1: Exposure, +0.700 EV to +1.200 EV",
        );
        harness.get_by_role_and_label(
            AccessRole::TreeItem,
            "Step 2: Grain, Strength, 25.00% to 30.00%",
        );
        harness.get_by_role_and_label(AccessRole::TreeItem, "Step 4: Reset");
    }

    /// The rail as the board draws it: a dot a step, the end a larger dot, Reset its glyph,
    /// undone steps hollow on a dashed rail; and the undone mark, its words in each
    /// language, under the last undone step.
    #[test]
    fn the_rail_and_the_undone_mark_show_where_the_edit_stands() {
        let n = DEFAULT_STEPS;
        let listed = listed_in(Some(&with_defaults(photo_s(5), n + 3)), Locale::EnGb);
        let closed = HashSet::new();
        let rows = drawn(&listed, &closed);
        let rails: Vec<Rail> = (rows.iter())
            .filter_map(|row| match row {
                Drawn::Line(shown) => Some(shown.rail),
                _ => None,
            })
            .collect();
        let nodes: Vec<RailNode> = rails.iter().map(|rail| rail.node).collect();
        let group = |end, undone| RailNode::Group { end, undone };
        assert_eq!(
            nodes,
            [
                RailNode::Undone,
                RailNode::Reset { end: false },
                RailNode::End,
                RailNode::Step,
                RailNode::Step,
                group(false, false),
                RailNode::Step,
            ]
        );
        assert_eq!(
            (rails[0].above, rails[0].below),
            (RailLine::None, RailLine::Dashed)
        );
        assert_eq!(rails[2].above, RailLine::Dashed);
        assert_eq!(rails[2].below, RailLine::Solid);
        assert_eq!(rails.last().map(|rail| rail.below), Some(RailLine::None));
        // Today's heading first, no rail over it; the mark under the second line, the
        // last undone; the gap over the Defaults, the rail solid through it.
        assert!(matches!(rows[0], Drawn::Day("Today")));
        assert_eq!(through(&rows, 0), RailLine::None);
        assert!(matches!(rows[3], Drawn::Undone));
        assert_eq!(listed.undone, 2);
        let gap = (rows.iter().position(|row| matches!(row, Drawn::Gap))).expect("the gap");
        assert_eq!(through(&rows, gap), RailLine::Solid);
        // At end 0 every step is undone, the default steps among them, and Original is
        // the end.
        let at_0 = listed_in(Some(&with_defaults(photo_s(5), 0)), Locale::EnGb);
        let node_of = |open: &HashSet<GroupKey>, name: &str| {
            (drawn(&at_0, open).into_iter())
                .find_map(|row| match row {
                    Drawn::Line(shown) if shown.line.name == name => Some(shown.rail.node),
                    _ => None,
                })
                .expect(name)
        };
        assert_eq!(node_of(&closed, "Defaults"), group(false, true));
        let defaults = HashSet::from([GroupKey::Defaults]);
        assert_eq!(node_of(&defaults, "AgX"), RailNode::Undone);
        assert_eq!(node_of(&defaults, "Original"), RailNode::End);
        assert_eq!(at_0.undone, n + 5);
        let mut harness = photo_scene(3);
        harness.run();
        // To screen readers a note, its words with no arrow or dot.
        harness.get_by_role_and_label(AccessRole::Note, "2 undone: your next edit replaces them");
        let words = |locale, count: usize| {
            let mut args = Args::new();
            args.set("count", count);
            Translator::new(locale).text_with("history-undone", Some(&args))
        };
        assert_eq!(
            words(Locale::EnGb, 1),
            "↑ 1 undone · your next edit replaces it"
        );
        // Ukrainian's pronoun follows the number itself: "його" for 1 alone, not 21.
        assert!(words(Locale::Uk, 1).ends_with("його замінить"));
        assert!(words(Locale::Uk, 21).ends_with("їх замінить"));
        assert_eq!(
            words(Locale::Uk, 3),
            "↑ 3 скасовані · наступна зміна їх замінить"
        );
        assert_eq!(
            words(Locale::Pl, 5),
            "↑ 5 cofniętych · następna edycja je zastąpi"
        );
    }

    /// A day in milliseconds.
    const DAY_MS: u64 = 24 * 60 * 60 * 1000;

    /// A step of `source` with `note` made `days` before [`wireframe_s_time`], its
    /// `changes` each a tool's, in `batch` where there is one.
    fn dated(
        id: u64,
        days: u64,
        batch: Option<u64>,
        source: StepSource,
        note: Option<Note>,
        changes: Vec<ToolChange>,
    ) -> Arc<HistoryStep> {
        Arc::new(HistoryStep {
            id: StepId(id),
            clock: Clock::at(wireframe_s_time() - days * DAY_MS, None, MachineId::UNKNOWN),
            source,
            note,
            batch: batch.map(BatchId),
            changes,
        })
    }

    /// A photo's history over two days, the end at `end`: yesterday Exposure and Grain;
    /// today a style, Warm film, on Colour balance RGB, Grain and Vignetting, one batch,
    /// steps 3 to 5, then Exposure again.
    fn styled(end: usize) -> History {
        let one = |tool, control, before, after| {
            vec![change_of(tool, vec![number(control, before, after)])]
        };
        let warm = || Some(Note::Text("Warm film".to_owned()));
        let steps = vec![
            dated(
                0xc1,
                1,
                None,
                StepSource::You,
                None,
                one("exposure", "exposure", 0.0, 0.7),
            ),
            dated(
                0xc2,
                1,
                None,
                StepSource::You,
                None,
                one("grain", "strength", 25.0, 12.0),
            ),
            dated(
                0xc3,
                0,
                Some(0xb1),
                StepSource::Style,
                warm(),
                vec![change_of(
                    "colorbalancergb",
                    vec![number("vibrance", 0.0, 0.2), number("contrast", 0.0, 0.1)],
                )],
            ),
            dated(
                0xc4,
                0,
                Some(0xb1),
                StepSource::Style,
                warm(),
                one("grain", "strength", 12.0, 30.0),
            ),
            dated(
                0xc5,
                0,
                Some(0xb1),
                StepSource::Style,
                warm(),
                one("vignette", "brightness", 0.0, -0.2),
            ),
            dated(
                0xc6,
                0,
                None,
                StepSource::You,
                None,
                one("exposure", "exposure", 0.7, 0.9),
            ),
        ];
        History {
            through: 9,
            steps,
            end,
            undo: None,
            redo: None,
        }
    }

    fn styled_scene(end: usize) -> Harness<'static, Scene> {
        scene(
            Theme::builtin(Builtin::Dark),
            egui::vec2(640.0, 480.0),
            Some(styled(end)),
        )
    }

    /// A batch is one closed line: its note, its numbers as a range, its tools' titles,
    /// its source, a square on the rail, and its steps inside it, a level down.
    #[test]
    fn a_batch_is_one_closed_group_of_its_steps() {
        let listed = listed_in(Some(&styled(6)), Locale::EnGb);
        let tr = Translator::new(Locale::EnGb);
        let group = (listed.entries.iter())
            .find_map(|entry| match entry {
                Entry::Group {
                    key: GroupKey::Batch(_),
                    line,
                    lines,
                    holds_end,
                    ..
                } => Some((line, lines, *holds_end)),
                _ => None,
            })
            .expect("the style's group");
        let (line, lines, holds_end) = group;
        assert_eq!(line.name, "Warm film");
        assert_eq!(line.numbers(&tr).as_deref(), Some("3\u{2013}5"));
        assert_eq!(
            line.change.as_deref(),
            Some("Colour balance RGB, Grain, Vignetting")
        );
        assert_eq!(line.tag.as_deref(), Some("Style"));
        assert_eq!(
            line.node,
            RailNode::Group {
                end: false,
                undone: false
            }
        );
        assert!(!holds_end);
        let numbers: Vec<Option<usize>> = lines.iter().map(Line::number).collect();
        assert_eq!(numbers, [Some(5), Some(4), Some(3)]);
        // Its tooltip: each step's rows under its tool's title, then the note, who and
        // when.
        let Tip::Changes { tools, by } = &line.tip else {
            panic!("a group's tooltip has its changes")
        };
        let headings: Vec<Option<&str>> = (tools.iter())
            .map(|changed| changed.heading.as_deref())
            .collect();
        assert_eq!(
            headings,
            [
                Some("Colour balance RGB"),
                Some("Grain"),
                Some("Vignetting")
            ]
        );
        assert_eq!(by[..2], ["Warm film".to_owned(), "Style".to_owned()]);
        // A batch without a note: how many tools, in each language.
        let plain = History {
            steps: (styled(6).steps.into_iter())
                .map(|step| {
                    Arc::new(HistoryStep {
                        note: None,
                        ..(*step).clone()
                    })
                })
                .collect(),
            ..styled(6)
        };
        let named = |locale| {
            let listed = listed_in(Some(&plain), locale);
            (listed.lines())
                .find(|line| matches!(line.place, Place::Batch { .. }))
                .map(|line| line.name.clone())
        };
        assert_eq!(named(Locale::EnGb).as_deref(), Some("3 tools"));
        assert_eq!(named(Locale::Uk).as_deref(), Some("3 інструменти"));
        assert_eq!(named(Locale::Pl).as_deref(), Some("3 narzędzia"));
        let mut harness = styled_scene(6);
        harness.run();
        let header = item(&harness, "Steps 3 to 5: Warm film");
        assert_eq!(header.accesskit_node().level(), Some(0));
        assert!(!shows(&harness, "Step 4: Grain"));
    }

    /// An edit copied and applied is one batch named by its note (decisions 106 and 109),
    /// "Applied from IMG_2041.ARW" in each language, with the Style tag.
    #[test]
    fn a_batch_applied_from_a_photo_is_named_by_its_note() {
        let applied = History {
            steps: (styled(6).steps.into_iter())
                .map(|step| {
                    let note = (step.note.is_some()).then(|| Note::applied_from("IMG_2041.ARW"));
                    Arc::new(HistoryStep {
                        note,
                        ..(*step).clone()
                    })
                })
                .collect(),
            ..styled(6)
        };
        let line = |locale| {
            let listed = listed_in(Some(&applied), locale);
            let batch = (listed.lines()).find(|line| matches!(line.place, Place::Batch { .. }));
            batch.map(|line| (line.name.clone(), line.tag.clone()))
        };
        let style = Some("Style".to_owned());
        let en = ("Applied from IMG_2041.ARW".to_owned(), style);
        assert_eq!(line(Locale::EnGb), Some(en));
        for (locale, name) in [
            (Locale::Uk, "Застосовано з IMG_2041.ARW"),
            (Locale::Pl, "Zastosowano z IMG_2041.ARW"),
        ] {
            let named = line(locale).map(|(name, _)| name);
            assert_eq!(named.as_deref(), Some(name), "{locale:?}");
        }
    }

    /// A click on a batch's line goes to its last step, as Undo moves it whole; its
    /// chevron, or →, opens it, its steps under it, and the end inside it shows there.
    #[test]
    fn a_group_opens_on_its_chevron_and_a_click_goes_to_its_last_step() {
        let mut harness = styled_scene(2);
        harness.run();
        item(&harness, "Steps 3 to 5: Warm film").click();
        harness.run();
        assert_eq!(harness.state().actions, [Action::GoTo(Some(StepId(0xc5)))]);
        harness.state_mut().actions.clear();
        chevron(&mut harness, "Steps 3 to 5: Warm film");
        assert!(harness.state().actions.is_empty());
        let inside = item(&harness, "Step 4: Grain");
        assert_eq!(inside.accesskit_node().level(), Some(1));
        let header = item(&harness, "Steps 3 to 5: Warm film");
        assert_eq!(header.accesskit_node().data().is_expanded(), Some(true));
        // A step inside goes to itself; ← on it goes to its group's line, ← there closes it.
        item(&harness, "Step 4: Grain").click();
        harness.run();
        assert_eq!(harness.state().actions, [Action::GoTo(Some(StepId(0xc4)))]);
        item(&harness, "Step 4: Grain").focus();
        harness.run();
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        assert!(item(&harness, "Steps 3 to 5: Warm film").is_focused());
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        assert!(!shows(&harness, "Step 4: Grain"));
        // At its last step, the closed line is the end, chosen.
        let mut harness = styled_scene(5);
        harness.run();
        let header = item(&harness, "Steps 3 to 5: Warm film");
        assert_eq!(header.accesskit_node().is_selected(), Some(true));
        assert!(!shows(&harness, "Step 5: Vignetting"));
    }

    /// The end landing inside a group opens it, and the step there is chosen; the group
    /// stays as the person leaves it until the end moves again.
    #[test]
    fn a_group_opens_itself_when_the_end_lands_inside_it() {
        let mut harness = styled_scene(6);
        harness.run();
        assert!(!shows(&harness, "Step 4: Grain"));
        harness.state_mut().history = Some(styled(4));
        harness.run();
        let end = item(&harness, "Step 4: Grain");
        assert_eq!(end.accesskit_node().is_selected(), Some(true));
        assert_eq!(
            item(&harness, "Steps 3 to 5: Warm film")
                .accesskit_node()
                .is_selected(),
            Some(false)
        );
        chevron(&mut harness, "Steps 3 to 5: Warm film");
        assert!(!shows(&harness, "Step 4: Grain"));
        harness.run();
        assert!(!shows(&harness, "Step 4: Grain"));
        // Closed with the end inside, its line is the end's, chosen, its square the end's,
        // and the undone mark under it counts the steps out of sight with those over it.
        let header = item(&harness, "Steps 3 to 5: Warm film");
        assert_eq!(header.accesskit_node().is_selected(), Some(true));
        let line = header.rect();
        let note = harness
            .get_by_role_and_label(AccessRole::Note, "2 undone: your next edit replaces them");
        assert!(note.rect().top() >= line.bottom() - 0.5);
        let listed = listed_in(Some(&styled(4)), Locale::EnGb);
        let closed = HashSet::new();
        let node = (drawn(&listed, &closed).into_iter())
            .find_map(|row| match row {
                Drawn::Line(shown) if shown.line.name == "Warm film" => Some(shown.rail.node),
                _ => None,
            })
            .expect("the group's line");
        assert_eq!(
            node,
            RailNode::Group {
                end: true,
                undone: false
            }
        );
        // A click on it still goes to its last step.
        item(&harness, "Steps 3 to 5: Warm film").click();
        harness.run();
        assert_eq!(harness.state().actions, [Action::GoTo(Some(StepId(0xc5)))]);
    }

    /// Sends a screen reader's `action` to the line named `name`.
    fn act(harness: &Harness<'_, Scene>, name: &str, action: egui::accesskit::Action) {
        let line = item(harness, name);
        let (target_node, target_tree) = line.accesskit_node().locate();
        harness.event(egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                target_node,
                target_tree,
                action,
                data: None,
            },
        ));
    }

    /// Screen readers open a group with Expand and close it with Collapse, which it offers
    /// by its state; their Click goes to its last step, as a click on the line does, and
    /// opens nothing.
    #[test]
    fn screen_readers_open_and_close_a_group_by_its_own_actions() {
        use egui::accesskit::Action as Ask;
        let mut harness = styled_scene(6);
        harness.run();
        let group = "Steps 3 to 5: Warm film";
        let offers = |harness: &Harness<'_, Scene>, ask| {
            item(harness, group)
                .accesskit_node()
                .data()
                .supports_action(ask)
        };
        assert!(offers(&harness, Ask::Expand));
        assert!(!offers(&harness, Ask::Collapse));
        act(&harness, group, Ask::Expand);
        harness.run();
        assert!(shows(&harness, "Step 4: Grain"));
        assert!(offers(&harness, Ask::Collapse));
        assert!(harness.state().actions.is_empty());
        item(&harness, group).click_accesskit();
        harness.run();
        assert_eq!(harness.state().actions, [Action::GoTo(Some(StepId(0xc5)))]);
        assert!(shows(&harness, "Step 4: Grain"));
        act(&harness, group, Ask::Collapse);
        harness.run();
        assert!(!shows(&harness, "Step 4: Grain"));
        // A step's line offers neither.
        let step = item(&harness, "Step 6: Exposure");
        assert!(!step.accesskit_node().data().supports_action(Ask::Expand));
    }

    /// The keys that have nothing to do keep the focus where it is: → on a line with
    /// nothing inside, ← on a top line, ← on a closed group.
    #[test]
    fn the_arrows_with_nothing_to_do_keep_the_focus() {
        let mut harness = styled_scene(6);
        harness.run();
        let focused = |harness: &Harness<'_, Scene>, name| item(harness, name).is_focused();
        item(&harness, "Step 6: Exposure").focus();
        harness.run();
        for key in [egui::Key::ArrowRight, egui::Key::ArrowLeft] {
            harness.key_press(key);
            harness.run();
            assert!(focused(&harness, "Step 6: Exposure"), "{key:?}");
        }
        let group = "Steps 3 to 5: Warm film";
        item(&harness, group).focus();
        harness.run();
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        assert!(focused(&harness, group));
        assert!(!shows(&harness, "Step 4: Grain"));
        assert!(harness.state().actions.is_empty());
    }

    /// Screen readers say where a line is among its level's, "2 of 6", a group's lines
    /// among their group's, the headings, the gap and the mark not counted.
    #[test]
    fn each_line_says_where_it_is_among_its_level_s() {
        let mut harness = styled_scene(6);
        harness.run();
        chevron(&mut harness, "Steps 3 to 5: Warm film");
        let tree = harness.get_by_role_and_label(AccessRole::Tree, "History");
        // Step 6, the batch, steps 2 and 1, and Original.
        assert_eq!(tree.accesskit_node().data().size_of_set(), Some(5));
        let position = |name| {
            item(&harness, name)
                .accesskit_node()
                .data()
                .position_in_set()
        };
        assert_eq!(position("Step 6: Exposure"), Some(0));
        assert_eq!(position("Steps 3 to 5: Warm film"), Some(1));
        assert_eq!(position("Step 2: Grain"), Some(2));
        assert_eq!(position("Original"), Some(4));
        // The batch's three lines, in a group of their own.
        let group = harness.get_by_role(AccessRole::Group);
        assert_eq!(group.accesskit_node().data().size_of_set(), Some(3));
        assert_eq!(group.children().count(), 3);
        assert_eq!(position("Step 5: Vignetting"), Some(0));
        assert_eq!(position("Step 3: Colour balance RGB"), Some(2));
    }

    /// A heading over each day's steps: Today, Yesterday with its date, then the date
    /// alone, with its year where it is another year's; named for screen readers, never
    /// focused.
    #[test]
    fn a_heading_names_each_day_the_edit_was_worked_on() {
        let listed = listed_in(Some(&styled(6)), Locale::EnGb);
        let days: Vec<&str> = (listed.entries.iter())
            .filter_map(|entry| match entry {
                Entry::Day(day) => Some(day.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(days, ["Today", "Yesterday, 20 October"]);
        let tr = Translator::new(Locale::EnGb);
        let day = today();
        assert_eq!(heading(day - 6, day, &tr), "15 October");
        assert_eq!(heading(day - 300, day, &tr), "25 December 2025");
        let uk = Translator::new(Locale::Uk);
        assert_eq!(heading(day, day, &uk), "Сьогодні");
        assert_eq!(heading(day - 1, day, &uk), "Учора, 20 жовтня");
        let pl = Translator::new(Locale::Pl);
        assert_eq!(heading(day - 1, day, &pl), "Wczoraj, 20 października");
        // A step whose time is unknown, a version 1 edit's, has none over it.
        let unknown = listed_in(
            Some(&history(1, vec![step(1, &["exposure"], None)], None, None)),
            Locale::EnGb,
        );
        assert!(!unknown.entries.iter().any(|e| matches!(e, Entry::Day(_))));
        // Under a day's steps, steps of unknown time have a heading of their own, never
        // the newer day's.
        let mixed = History {
            steps: vec![
                dated(0xd1, 1, None, StepSource::You, None, Vec::new()),
                step(0xd2, &["exposure"], None),
                dated(0xd3, 0, None, StepSource::You, None, Vec::new()),
            ],
            end: 3,
            ..styled(6)
        };
        let days: Vec<String> = (listed_in(Some(&mixed), Locale::EnGb).entries.into_iter())
            .filter_map(|entry| match entry {
                Entry::Day(day) => Some(day),
                _ => None,
            })
            .collect();
        assert_eq!(days, ["Today", "No date", "Yesterday, 20 October"]);
        let mut harness = styled_scene(6);
        harness.run();
        harness.get_by_role_and_label(AccessRole::Heading, "Yesterday, 20 October");
    }

    /// A batch, closed and open, under today's heading and over yesterday's, and the
    /// Defaults open with the end on the fourth default step, as the board draws them.
    #[test]
    fn the_groups_and_the_days_are_photographed() {
        let mut results = egui_kittest::SnapshotResults::new();
        let mut harness = styled_scene(6);
        harness.run();
        harness.snapshot("history-tab-group");
        results.extend(harness.take_snapshot_results());
        chevron(&mut harness, "Steps 3 to 5: Warm film");
        harness.remove_cursor();
        harness.run();
        harness.snapshot("history-tab-group-open");
        results.extend(harness.take_snapshot_results());
        let mut harness = scene(
            Theme::builtin(Builtin::Dark),
            egui::vec2(640.0, 504.0),
            Some(with_defaults(styled(6), 5)),
        );
        harness.run();
        // Open of itself, the end inside it, at White balance.
        harness.remove_cursor();
        harness.run();
        harness.snapshot("history-tab-defaults");
        results.extend(harness.take_snapshot_results());
    }

    /// The end, Original at the list's foot, is scrolled into sight as it moves where
    /// History is alone in its tab, and never where it shares one, whose scroll belongs to
    /// the tool being edited or the section Export… revealed.
    #[test]
    fn the_end_is_scrolled_into_sight_only_where_history_is_alone() {
        for alone in [true, false] {
            let mut long = styled(6);
            let base = long.steps.clone();
            long.steps = (0..30)
                .map(|i| {
                    let step = &base[i % base.len()];
                    Arc::new(HistoryStep {
                        id: StepId(0x1000 + i as u64),
                        batch: step
                            .batch
                            .map(|batch| BatchId(batch.0 + (i / base.len()) as u64)),
                        clock: Clock::at(wireframe_s_time(), None, MachineId::UNKNOWN),
                        ..(**step).clone()
                    })
                })
                .collect();
            long.end = 30;
            let mut harness = scene(
                Theme::builtin(Builtin::Dark),
                egui::vec2(640.0, 240.0),
                Some(long.clone()),
            );
            harness.run();
            // Between History's header and the window's foot, the list's viewport.
            let header = harness.get_by_role_and_label(AccessRole::Button, "History");
            let (top, foot) = (header.rect().bottom(), 240.0);
            let in_sight = |harness: &Harness<'_, Scene>| {
                let original = item(harness, "Original").rect();
                (original.top() >= top && original.bottom() <= foot, original)
            };
            let first_row =
                |harness: &Harness<'_, Scene>| item(harness, "Step 30: Exposure").rect().top();
            let first = first_row(&harness);
            let (seen, before) = in_sight(&harness);
            assert!(
                !seen && before.top() >= foot,
                "Original starts below: {before:?}"
            );
            // The end moves to Original, at the list's foot.
            harness.state_mut().alone = alone;
            harness.state_mut().history = Some(History { end: 0, ..long });
            harness.run();
            let (seen, after) = in_sight(&harness);
            if alone {
                assert!(seen, "alone: Original scrolled into sight, {after:?}");
            } else {
                // Sharing its tab, History never scrolls it: the list's first row, which
                // nothing above it moves, stays where it was. (Original itself moves down
                // as the undone steps' note opens above it.)
                assert_eq!(first_row(&harness), first, "shared: the tab scrolled");
            }
        }
    }

    /// A history longer than the panel scrolled to its end: History's header stays at the
    /// top, the list under it, with a hairline and a shadow under the header.
    #[test]
    fn the_header_stays_at_the_top_as_a_long_history_scrolls() {
        let mut long = styled(6);
        let base = long.steps.clone();
        long.steps = (0..30)
            .map(|i| {
                let step = &base[i % base.len()];
                Arc::new(HistoryStep {
                    id: StepId(0x1000 + i as u64),
                    batch: step
                        .batch
                        .map(|batch| BatchId(batch.0 + (i / base.len()) as u64)),
                    clock: Clock::at(wireframe_s_time(), None, MachineId::UNKNOWN),
                    ..(**step).clone()
                })
            })
            .collect();
        long.end = 30;
        let mut harness = scene(
            Theme::builtin(Builtin::Dark),
            egui::vec2(640.0, 480.0),
            Some(long),
        );
        harness.run();
        let top = |harness: &Harness<'_, Scene>| {
            (harness.get_by_role_and_label(AccessRole::Button, "History"))
                .rect()
                .top()
        };
        let before = top(&harness);
        // The end, at the top, is in sight; End goes to Original, scrolled into sight.
        item(&harness, "Step 30: Exposure").focus();
        harness.run();
        harness.key_press(egui::Key::End);
        harness.run();
        assert!(item(&harness, "Original").is_focused());
        harness.remove_cursor();
        harness.run();
        harness.snapshot("history-tab-scrolled");
        assert_eq!(top(&harness), before);
        let first = item(&harness, "Step 30: Exposure").rect();
        assert!(first.top() < before, "{first:?} scrolled under the header");
    }
}
