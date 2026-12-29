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
//! - a click on a step goes to it (`Command::GoTo`, [`Pressed::GoTo`] from the list), a
//!   default step among them, on a
//!   group's line, the Defaults' among them, to its last step, and on Original to
//!   Original, but on where the end is, which changes nothing, as darktable's click on its
//!   active item; Shift-click on a step opens its tool's section ([`Pressed::Open`]), as
//!   darktable's Shift-click focuses it;
//! - a step's menu (decision 91), the app's own, by a right-click, Control-click on the
//!   Mac, Shift+F10, the Menu key or a screen reader's ShowContextMenu on its line
//!   ([`Pressed::Menu`]): Go to Step, Show Tool, Compress up to Here and Truncate after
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
//!   by default, under the pointer or with the focus, its line's or its own, none at rest
//!   (decision 115): the header rocker's second control, the same `Rocker`, On or Off as
//!   the tool renders, a click, Space or Enter turning it on or off as the header's does
//!   ([`Pressed::Enable`], `Command::Enable`), the tool's name struck through on its lines
//!   while it is off; none on a step of an always-on tool, nor on one after the history's
//!   end.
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
use apertrust_ui::Tip as _;
use apertrust_ui::components::{
    PanelBody, Rail, RailLine, RailNode, Rocker, RockerForm, context_click, focus_ring_centred,
    keep_keys, menu_asked, section_body, under_pointer,
};
use apertrust_ui::i18n::{Args, local_day};
use apertrust_ui::{Icon, Translator, fonts, theme, translator};
use eframe::egui::{self, FontId, Key, Modifiers, Role, Sense, UiBuilder, WidgetInfo, pos2, vec2};

use crate::actions::{ActionId, Stepping};
use crate::menus::Steps;
use crate::tool_panel::header::{self, Applied, Head};
use crate::tool_panel::utility::{Asked, Context, UtilityTool};

/// The section's id, by which settings keep whether it is open.
pub const ID: &str = "history";

/// What separates the parts of a tooltip's line, as the wireframe writes it.
const SEPARATOR: &str = " · ";

/// What the user did in the section's list this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pressed {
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
/// cannot, as the actions' state carries them ([`Options::can`]).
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
    /// Whether Compress History cannot run only because it would ask, the end not being at
    /// the last step, and the platform shows no alert, its tip saying so; the app's to set.
    pub compress_no_alert: bool,
}

impl Options {
    /// The actions these say whether there is something for, as the actions' state holds
    /// them (`actions::State::can`): Compress History, which rests where it would ask and
    /// no alert can be shown, and a step's Compress up to Here, which rests on its step
    /// (`State::no_alert`), Truncate History and Discard History.
    pub fn can(self) -> [(ActionId, bool); 4] {
        [
            (
                ActionId::COMPRESS_HISTORY,
                self.compress && !self.compress_no_alert,
            ),
            (ActionId::STEP_COMPRESS, self.compress),
            (ActionId::TRUNCATE_HISTORY, self.truncate),
            (ActionId::DISCARD_HISTORY, self.discard),
        ]
    }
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

/// Why Compress History cannot run, where only the platform's missing alert stops it
/// (`options.compress_no_alert`): moving the end to the last step lets it run. None where it
/// can run, or cannot for another reason.
pub fn compress_why(options: Options) -> Option<&'static str> {
    options
        .compress_no_alert
        .then_some("history-compress-no-alert")
}

/// What Compress drops that the person has not seen go: the steps after the End, or after
/// the step Compress up to Here names, which it removes. Compress asks first whenever there
/// are any ([`compress_drops`], [`step_drops`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drops {
    /// The History end, or the step chosen, is in the middle: this many steps follow the
    /// selected one.
    After(usize),
    /// The end is at Original: all this many steps, and the photo is unedited.
    All(usize),
}

/// What Compress History would remove of `history`, the open photo's, with the End where
/// it is: the steps after it, or at Original every step. None with the end at the last
/// step, where nothing the edit holds is lost and Compress runs at once.
pub fn compress_drops(history: &History) -> Option<Drops> {
    let end = history.end.min(history.steps.len());
    let after = history.steps.len() - end;
    match (end, after) {
        (_, 0) => None,
        (0, all) => Some(Drops::All(all)),
        (_, after) => Some(Drops::After(after)),
    }
}

/// What Compress up to Here would remove of `history`, the open photo's, on the step `step`:
/// the steps after it, the default ones among them. None where it is the last, which
/// compresses at once, or where the history no longer holds it.
pub fn step_drops(history: &History, step: StepId) -> Option<Drops> {
    let at = history.steps.iter().position(|s| s.id == step)?;
    match history.steps.len() - (at + 1) {
        0 => None,
        after => Some(Drops::After(after)),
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
        compress_no_alert: false,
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
    fn clicked(&self, shift: bool, editable: bool) -> Option<Pressed> {
        match self.place {
            Place::Step { .. } if shift => self.tool.map(Pressed::Open),
            _ if shift => None,
            // The end where it is changes nothing, as darktable's click on its active item.
            _ if self.there() || !editable => None,
            Place::Step { id, .. } => Some(Pressed::GoTo(Some(id))),
            // A group's line goes to its last step, as Undo and Redo move a batch whole.
            Place::Batch { last_id, .. } => Some(Pressed::GoTo(Some(last_id))),
            Place::Original { .. } => Some(Pressed::GoTo(None)),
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
/// are the session's, whose titles, controls and rows word the lines, and `now` what a
/// tool's own summary of a step reads beyond it ([`Now`]).
pub fn listed(
    history: Option<&History>,
    tools: &[&dyn ProcessingTool],
    now: &Now<'_>,
    tr: &Translator,
    today: i32,
) -> Listed {
    let mut entries = Vec::new();
    let end = history.map_or(0, |h| h.end);
    let mut day = None;
    if let Some(history) = history {
        let steps = &history.steps;
        let afters = Afters::of(steps, now);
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
                .map(|index| step_line(steps, index, end, tools, &afters, tr));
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
            entries.push(defaults_group(&steps[..defaults], end, tools, &afters, tr));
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

/// The line of the step at `index` of `steps`, numbered from 1, with the end at `end`.
fn step_line(
    steps: &[Arc<HistoryStep>],
    index: usize,
    end: usize,
    tools: &[&dyn ProcessingTool],
    afters: &Afters<'_, '_>,
    tr: &Translator,
) -> Line {
    let step = &steps[index];
    let number = index + 1;
    Line {
        place: Place::Step {
            id: step.id,
            number,
            applied: number <= end,
            end: number == end,
        },
        key: LineKey::Step(step.id),
        name: line_name(step, tools, tr),
        change: summary(steps, index, tools, afters, tr),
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
/// the first darktable adds, Raw Black/White Point, just over Original.
fn defaults_group(
    steps: &[Arc<HistoryStep>],
    end: usize,
    tools: &[&dyn ProcessingTool],
    afters: &Afters<'_, '_>,
    tr: &Translator,
) -> Entry {
    let lines = (0..steps.len())
        .rev()
        .map(|index| step_line(steps, index, end, tools, afters, tr))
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
    type Action = Pressed;

    fn definition(&self) -> &'static UtilityDefinition {
        declared()
    }

    /// Drawn apart, by `panel_body` or [`tab`], which take its actions themselves.
    fn rows_asked(&mut self, _actions: Vec<Pressed>, _out: &mut Asked) {}

    fn body(&mut self, widget: Widget, ui: &mut egui::Ui, cx: &mut Context<'_>) -> Vec<Pressed> {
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
        let now = Now {
            tools: &mirror.values.tools,
            image: mirror.photo.image(),
        };
        let asked = list(
            ui,
            history,
            mirror.tools(),
            &now,
            &toggleable,
            takes,
            today(),
            self.alone,
        );
        let mut actions = Vec::new();
        for action in asked {
            match action {
                Pressed::GoTo(step) if takes => cx.commands.push(Command::GoTo { step }),
                Pressed::GoTo(_) | Pressed::Enable { .. } if !takes => {}
                other => actions.push(other),
            }
        }
        actions
    }
}

/// Draws the History tab: History's header, every tool's from its declaration, as `head`
/// has it, staying at the top of the tab while `page`, the page drawer's rows of its page,
/// its list, scrolls under it, drawn while the section is open. ↺ runs Reset Edit, drawn
/// disabled unless `resettable`, and ⋯ holds its declared items, `registry`'s actions,
/// opening while `head` says, while there is a history. `below` takes the room left under
/// the page, open or closed. Returns what the header and the page asked for, the page
/// nothing while closed.
pub fn tab<R: Default>(
    ui: &mut egui::Ui,
    registry: &crate::actions::Registry,
    head: Head,
    resettable: bool,
    page: impl FnOnce(&mut egui::Ui) -> R,
    below: impl FnOnce(&mut egui::Ui),
) -> (Vec<header::Pressed>, R) {
    let open = head.open;
    let (mut pressed, mut asked) = (Vec::new(), R::default());
    PanelBody::new()
        .header(|ui| {
            pressed = crate::tool_panel::utility::header(ui, registry, declared(), head, resettable)
        })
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
#[expect(
    clippy::too_many_arguments,
    reason = "the history, the tools and their states, and what the app shows of each"
)]
fn list(
    ui: &mut egui::Ui,
    history: Option<&History>,
    tools: &[&dyn ProcessingTool],
    now: &Now<'_>,
    toggleable: &[(&'static str, Applied)],
    editable: bool,
    today: i32,
    follows: bool,
) -> Vec<Pressed> {
    let words = translator(ui.ctx());
    let listed = kept(ui.ctx(), history, tools, now, &words, today);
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
    actions: Vec<Pressed>,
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
    keep_keys(ui.ctx(), response.id, filter);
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
    now: &Now<'_>,
    tr: &Translator,
    today: i32,
) -> Arc<Listed> {
    let steps = history.map(|h| {
        let shared = h.steps.iter().map(|step| Arc::as_ptr(step) as usize);
        (h.through, h.end, shared.collect::<Vec<_>>())
    });
    let key = {
        use std::hash::{BuildHasher as _, BuildHasherDefault, DefaultHasher};
        let hasher = BuildHasherDefault::<DefaultHasher>::default();
        hasher.hash_one((tr.locale().id(), today, steps, now.key()))
    };
    // One slot, the latest only.
    let slot = egui::Id::unique("history lines");
    let kept = ctx.data(|data| data.get_temp::<(u64, Arc<Listed>)>(slot));
    if let Some((kept, listed)) = kept
        && kept == key
    {
        return listed;
    }
    let worded = Arc::new(listed(history, tools, now, tr, today));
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
        response.tip(words);
    }
}

/// The undone mark's row, its height.
const UNDONE_MARK: f32 = 20.0;

/// What a line's click asked for.
struct Clicked {
    response: egui::Response,
    action: Option<Pressed>,
    /// A step's menu asked for ([`Pressed::Menu`]).
    menu: Option<Pressed>,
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
    // The rocker, under the pointer and with the focus, the line's or its own; the pointer
    // over it is still over the line. Drawn as the line passes the focus on with Tab, it
    // takes it, the window's Tab giving it after the frame: its widget's id is kept from the
    // frame that drew it, so it stays drawn while it has the focus.
    let rocker_id = id.with("rocker");
    let rocker_widget = ui.data(|d| d.get_temp::<egui::Id>(rocker_id));
    let rocker_focused = rocker_widget.is_some_and(|widget| ui.memory(|m| m.has_focus(widget)));
    let over = under_pointer(ui, rect, Some(id));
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
        let mut end = rect.right() - rocker_slot(&t).x - t.spacing.xxs;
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
    let slot = rocker_slot(&t);
    let at = pos2(rect.right() - slot.x, rect.center().y - slot.y / 2.0);
    let area = egui::Rect::from_min_size(at, slot);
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
        response.tip_ui(|ui| tip_ui(ui, &line.tip))
    };
    // A click on the rocker, or Space or Enter on it, turns its tool on or off, as the
    // header's does; while the photo takes no edits it shows the state alone.
    let toggled = |(tool, applied): (&'static str, Applied)| Pressed::Enable {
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
        if rocker_widget != Some(clicked.id) {
            ui.data_mut(|d| d.insert_temp(rocker_id, clicked.id));
        }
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
    if rocker.is_none() && rocker_widget.is_some() {
        ui.data_mut(|d| d.remove::<egui::Id>(rocker_id));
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
) -> Option<Pressed> {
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
    Some(Pressed::Menu(StepMenu {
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

/// The rocker's slot, at a line's end, as the board draws it: as wide as the rocker and a
/// point each side, and 16 high.
fn rocker_slot(t: &apertrust_ui::Theme) -> egui::Vec2 {
    vec2(t.sizes.rocker_width + 2.0, 16.0)
}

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
        .size(rocker_slot(&theme(ui.ctx())))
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
        Some(id) => crate::tool_panel::tool_title(tr, id),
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
/// many; but where the tool gives a summary of its own, that, worked from its values after
/// the step, as Crop's size ([`own_summary`]). Nothing for Reset, a step of source Default
/// or a tool this build does not know, which has no control; an operation's unowned
/// parameter, with no definition, by its name, as the tooltip and screen readers have it.
/// The before and after are the tooltip's.
fn summary(
    steps: &[Arc<HistoryStep>],
    index: usize,
    tools: &[&dyn ProcessingTool],
    afters: &Afters<'_, '_>,
    tr: &Translator,
) -> Option<String> {
    let step = &steps[index];
    if step.source == StepSource::Default || is_reset(step) {
        return None;
    }
    let changed = step.changes.first()?;
    let definition = definition(tools, &changed.tool);
    if !changed.controls.is_empty()
        && let Some(own) = own_summary(afters, index, &changed.tool, tools, tr)
    {
        return Some(own);
    }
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
/// points; a text as it is. An unowned parameter's number with the decimals it needs, up to four.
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
        // A name, shown as it is, never translated.
        ControlValue::Text(text) => text.clone(),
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
/// several; none for steps neither in `history`'s log nor held for its Redo, or whose first
/// names no tool the app knows, as an operation's unowned parameters alone.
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
            // The log's, or those Redo puts back from outside it.
            let steps = [&history.steps, &history.held]
                .into_iter()
                .find_map(|steps| {
                    let at = steps.iter().position(|s| s.id == first)?;
                    steps.get(at..at + count)
                })?;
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

mod summary;

pub use summary::Now;
use summary::{Afters, own_summary};

#[cfg(test)]
mod tests;
