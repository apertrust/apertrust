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

//! The items of a cursor group's list (decision 161, `docs/cursors.md`, The well): the
//! options of a cursor of the group, its tool's choices and actions, drawn from their
//! declarations ([`ToolDefinition::well`](apertrust_tools::ToolDefinition::well)) as the
//! tool's panel shows them, run through the paths the panel and the keys use, never a way
//! of their own, and choosing the tool's cursor in the group as its face does.

use apertrust_engine::session::ToolState;
use apertrust_tools::{ActionEnd, CursorGroup, Face, ProcessingDefinition, WellEntry, messages};
use apertrust_ui::Icon;
use apertrust_ui::i18n::Args;
use eframe::egui;

use super::{Context, Cursor, Owner};
use crate::actions::{Keymap, tool_action};
use crate::tool_panel::line_rows;

/// What choosing a line of a list runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    /// An option of a preset row, as choosing it in the tool's panel does.
    Preset {
        tool: &'static str,
        preset: &'static str,
        option: &'static str,
    },
    /// An action of the tool, as its key does.
    Action {
        tool: &'static str,
        action: &'static str,
    },
}

/// What choosing a line or an item asks (decision 161): the option or action it runs, and
/// the cursor it chooses, both one person's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    /// What it runs; none for the line checked, which is already so and writes nothing.
    pub run: Option<Run>,
    /// The cursor it chooses, as that cursor's face does: its tool's cursor in the item's
    /// group ([`cursor_in`]), none where the tool has none there.
    pub cursor: Option<Cursor>,
}

impl Pressed {
    /// What the well answers to it: nothing where it runs nothing and chooses no cursor.
    pub fn asks(self) -> Option<super::Answer> {
        (self.run.is_some() || self.cursor.is_some()).then_some(super::Answer::Item(self))
    }
}

/// One line of a choice.
pub struct Line {
    pub name: String,
    pub key: Option<String>,
    pub pressed: Pressed,
}

/// One item of a group's list.
pub enum Item {
    /// Its lines, with no heading, the `chosen` one checked, none where no line is.
    Choice {
        lines: Vec<Line>,
        chosen: Option<usize>,
        why: Option<String>,
    },
    /// An item with its icon, name and key and no check.
    Action {
        icon: Icon,
        name: String,
        key: Option<String>,
        pressed: Pressed,
        why: Option<String>,
    },
}

/// The items of `group`'s list: each tool's declared well items in it, by their order, the
/// tool's order among them breaking a tie. `states` are the tools' states as their panels
/// show them.
pub fn of(
    group: CursorGroup,
    states: &[ToolState],
    cx: &Context,
    keymap: &Keymap,
    os: egui::os::OperatingSystem,
) -> Vec<Item> {
    let mut declared: Vec<(u32, &'static ProcessingDefinition, WellEntry)> = Vec::new();
    for tool in apertrust_tools::TOOLS {
        let definition = tool.definition();
        let items = definition
            .tool
            .well
            .iter()
            .filter(|item| item.group == group);
        declared.extend(items.map(|item| (item.order, definition, item.entry)));
    }
    declared.sort_by_key(|&(order, ..)| order);
    let declared = declared
        .into_iter()
        .map(|(_, definition, entry)| (definition, entry, cursor_in(definition, group)));
    let key = |tool: &str, action: &str| keymap.tip(tool_action(tool, action), os, cx.words);
    declared
        .filter_map(|(definition, entry, cursor)| {
            let state = states.iter().find(|s| s.tool == definition.tool.id)?;
            match entry {
                WellEntry::Preset(id) => preset(definition, state, id, cursor, cx),
                WellEntry::Action(id) => action(definition, state, id, cursor, cx, &key),
            }
        })
        .collect()
}

/// The cursor `definition`'s tool has in `group`, the one its items choose: its first
/// declared there, as the registry has it. None where the tool has no cursor in the group,
/// its items then running without choosing one.
fn cursor_in(definition: &'static ProcessingDefinition, group: CursorGroup) -> Option<Cursor> {
    let own = (definition.tool.cursors.iter()).find(|own| own.cursor.group == group)?;
    Some(Cursor {
        owner: Owner::Tool(definition.tool.id),
        id: own.cursor.id,
    })
}

/// Why every item of `tool` is drawn disabled: the photo still opens or takes no edit, or
/// the tool is hidden, as its cursors' lines say.
fn blocked(tool: &str, cx: &Context) -> Option<String> {
    if let Some(why) = cx.why {
        return Some(why.to_owned());
    }
    (cx.hidden == Some(tool)).then(|| {
        let mut args = Args::new();
        args.set("tool", cx.words.text(&messages::title(tool)));
        cx.words.text_with("section-hidden", Some(&args))
    })
}

/// The choice of the options of `tool`'s preset row `id`, the one its panel row shows
/// chosen, none for a typed ratio. An option that turns a picker on, the photo lists or the
/// photo cannot have now is left to the panel.
fn preset(
    definition: &'static ProcessingDefinition,
    state: &ToolState,
    id: &'static str,
    cursor: Option<Cursor>,
    cx: &Context,
) -> Option<Item> {
    let tool = definition.tool.id;
    let row = definition.preset(id)?;
    let shown = state.presets.iter().find(|shown| shown.preset == id)?;
    let layout = row.layout;
    let options: Vec<&'static str> = (row.options.iter().copied())
        .filter(|&option| !row.pickers.iter().any(|(turning, _)| *turning == option))
        .filter(|&option| {
            layout.only_matching != Some(option) || shown.matching.as_deref() == Some(option)
        })
        // One the photo cannot have now is left to the panel, which shows it disabled, unless
        // the values hold it; a row with none available is shown whole, disabled with its
        // reason.
        .filter(|&option| {
            shown.available.is_empty()
                || shown.available.contains(&option)
                || shown.matching.as_deref() == Some(option)
        })
        .collect();
    let chosen = shown
        .matching
        .as_deref()
        .and_then(|matching| options.iter().position(|&option| option == matching));
    let lines = (options.iter().enumerate())
        .map(|(at, &option)| Line {
            name: cx.words.text(&messages::preset_option(tool, id, option)),
            key: None,
            pressed: Pressed {
                // The option shown writes nothing, as the panel's row sends none.
                run: (chosen != Some(at)).then_some(Run::Preset {
                    tool,
                    preset: id,
                    option,
                }),
                cursor,
            },
        })
        .collect();
    let why = blocked(tool, cx).or_else(|| {
        shown
            .available
            .is_empty()
            .then(|| cx.words.text("preset-option-unavailable"))
    });
    Some(Item::Choice { lines, chosen, why })
}

/// `tool`'s action `id`: a choice of its two states where it is drawn with an icon of each,
/// checked by the tool's state of the values shown, its key on the state the action turns
/// to; any other action an item with its icon and its full name, as its panel button names
/// it. One with no icon, no button in the panel, or a menu of its own is left out.
fn action(
    definition: &'static ProcessingDefinition,
    state: &ToolState,
    id: &'static str,
    cursor: Option<Cursor>,
    cx: &Context,
    key: &dyn Fn(&str, &str) -> Option<String>,
) -> Option<Item> {
    let tool = definition.tool.id;
    let end: &ActionEnd = definition.action_ends().find(|end| end.id == id)?;
    if !end.menu.is_empty() {
        return None;
    }
    let reported = state.actions.iter().find(|reported| reported.id == id);
    let runs = reported.is_none_or(|reported| reported.available);
    let run = Run::Action { tool, action: id };
    let key = key(tool, id);
    let [_, full, promise] = messages::action(tool, id).map(|message| cx.words.text(&message));
    match end.face {
        Face::Either(..) => {
            let chosen = reported.and_then(|reported| reported.on).map(usize::from);
            let [first, second] = messages::action_state_names(tool, id);
            let lines = [first, second]
                .into_iter()
                .enumerate()
                .map(|(at, name)| {
                    let checked = chosen == Some(at);
                    Line {
                        name: cx.words.text(&name),
                        // The key is of the state it turns to.
                        key: key.clone().filter(|_| chosen.is_some_and(|c| c != at)),
                        pressed: Pressed {
                            run: (!checked).then_some(run),
                            cursor,
                        },
                    }
                })
                .collect();
            let why = blocked(tool, cx).or_else(|| {
                (!runs).then(|| cx.words.text(&messages::action_unavailable(tool, id)))
            });
            Some(Item::Choice { lines, chosen, why })
        }
        Face::Icon(face) => {
            let why = blocked(tool, cx).or_else(|| match (end.unported, runs) {
                (true, _) => Some(line_rows::later(cx.words, &promise)),
                (false, false) => Some(promise),
                (false, true) => None,
            });
            Some(Item::Action {
                icon: line_rows::icon(face),
                name: full,
                key,
                pressed: Pressed {
                    run: Some(run),
                    cursor,
                },
                why,
            })
        }
        Face::Text | Face::Hidden => None,
    }
}
