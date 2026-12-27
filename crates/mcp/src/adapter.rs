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

//! The adapter (decision 108): each MCP tool call turned into the session's commands, each
//! checked against the access granted, and their answers into the call's result. An error
//! result says in plain words what went wrong and what to do next.
//!
//! The rules the live session will hold per connection, the adapter holds itself while it
//! is the session's one client: an edit carrying a `seen` older than the edit's last change
//! is refused, `Stale`; its undo takes back only its own newest step, refused otherwise,
//! `NotOwnChange`, so it never takes back the person's change (section 6).

use std::collections::HashSet;

use apertrust_engine::session::{
    Command, History, Note, StepId, StepSource, ToolNote, ToolState, Values,
};
use apertrust_plugin::NoteKind;
use apertrust_tools::{Control, ProcessingDefinition, ProcessingTool};
use rmcp::model::{JsonObject, Tool};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::access::{self, Level};
use crate::headless::{Headless, SETTLE};
use crate::mcp_tools::{self, McpTool};
use crate::{catalogue, values};

/// The steps of the history `get_state` gives, newest first.
const STEPS_SHOWN: usize = 20;

/// The long edge a render takes where the agent gives none, and the range it may give.
const LONG_EDGE: u32 = crate::headless::FIRST_BOUNDS;
const LONG_EDGES: std::ops::RangeInclusive<u32> = 256..=2048;

/// What a call answers.
#[derive(Debug)]
pub enum Reply {
    /// JSON, given as text.
    Json(Value),
    /// A PNG, with JSON saying what it is.
    Image { png: Vec<u8>, json: Value },
}

/// The adapter: the access granted and the session.
pub struct Adapter {
    level: Level,
    headless: Headless,
    tools: &'static [&'static dyn ProcessingTool],
    /// The steps this run's edits made, on any photo, which its undo may take back where
    /// one is its photo's newest; step ids are random, so one never names another photo's.
    own: HashSet<StepId>,
}

impl Adapter {
    /// The adapter over `headless`, granted `level`.
    pub fn new(headless: Headless, level: Level) -> Adapter {
        Adapter {
            level,
            headless,
            tools: apertrust_tools::TOOLS,
            own: HashSet::new(),
        }
    }

    /// The level of access granted.
    pub fn level(&self) -> Level {
        self.level
    }

    /// The MCP tools `tools/list` gives: those of the level granted alone.
    pub fn tools(&self) -> Vec<Tool> {
        mcp_tools::listed(self.level)
    }

    /// Calls the MCP tool `name` with `arguments`: its reply, or an error result's words.
    /// `None` for a name no MCP tool has.
    pub fn call(
        &mut self,
        name: &str,
        arguments: Option<JsonObject>,
    ) -> Option<Result<Reply, String>> {
        let tool = McpTool::named(name)?;
        Some(self.call_tool(tool, arguments.unwrap_or_default()))
    }

    fn call_tool(&mut self, tool: McpTool, arguments: JsonObject) -> Result<Reply, String> {
        access::check(self.level, tool.level().access())?;
        // What any call may send to wait for the session.
        access::check(self.level, access::needs(&SETTLE, tool.own()))?;
        match tool {
            McpTool::ListTools => {
                arguments_of::<mcp_tools::NoArguments>(arguments)?;
                Ok(Reply::Json(catalogue::tools(self.tools)))
            }
            McpTool::OpenPhoto => self.open(arguments_of(arguments)?).map(Reply::Json),
            McpTool::GetState => {
                arguments_of::<mcp_tools::NoArguments>(arguments)?;
                self.state().map(Reply::Json)
            }
            McpTool::Render => self.render(arguments_of(arguments)?),
            McpTool::Edit => self.edit(arguments_of(arguments)?).map(Reply::Json),
            McpTool::Undo => {
                arguments_of::<mcp_tools::NoArguments>(arguments)?;
                self.undo().map(Reply::Json)
            }
        }
    }

    fn open(&mut self, arguments: mcp_tools::OpenPhoto) -> Result<Value, String> {
        let path = std::path::absolute(&arguments.path)
            .map_err(|error| format!("{}: {error}", arguments.path))?;
        if !path.is_file() {
            return Err(format!(
                "There is no file {}. open_photo takes a camera raw file's path.",
                path.display()
            ));
        }
        let open = Command::Open(path.clone());
        access::check(self.level, access::needs(&open, McpTool::OpenPhoto.own()))?;
        self.headless.open(path.clone()).map_err(|failure| {
            format!(
                "Apertrust could not open {}: {failure}. open_photo takes a camera raw file \
                 Apertrust's decoders read.",
                path.display()
            )
        })?;
        let (photo, values, _) = self.headless.open_photo().ok_or_else(no_photo)?;
        Ok(json!({
            "photo": photo.path,
            "camera": photo.camera,
            "width": photo.width,
            "height": photo.height,
            "view_only": photo.view_only.as_ref().map(ToString::to_string),
            "through": values.through,
        }))
    }

    fn state(&self) -> Result<Value, String> {
        let (photo, values, history) = self.headless.open_photo().ok_or_else(no_photo)?;
        let tools: Vec<Value> = (values.tools.iter())
            .filter_map(|state| Some(tool_state(self.definition(state.tool)?, state)))
            .collect();
        Ok(json!({
            "photo": photo.path,
            "view_only": photo.view_only.as_ref().map(ToString::to_string),
            "tools": tools,
            "notes": notes(values),
            "history": steps(history),
            "through": values.through,
        }))
    }

    fn render(&mut self, arguments: mcp_tools::Render) -> Result<Reply, String> {
        let long_edge = arguments.long_edge.unwrap_or(LONG_EDGE);
        if !LONG_EDGES.contains(&long_edge) {
            return Err(format!(
                "long_edge is {long_edge}, outside {} to {}.",
                LONG_EDGES.start(),
                LONG_EDGES.end()
            ));
        }
        self.headless.open_photo().ok_or_else(no_photo)?;
        // The view is the agent's own: its size is the render's.
        let resize = Command::Resize {
            width: long_edge,
            height: long_edge,
        };
        access::check(self.level, access::needs(&resize, McpTool::Render.own()))?;
        let (pixels, width, height) = (self.headless.render(long_edge))
            .map_err(|failure| format!("The render failed: {failure}."))?;
        let image = apertrust_export::Image::new(&pixels, width, height)
            .map_err(|error| format!("The render failed: {error}."))?;
        let mut png = Vec::new();
        apertrust_export::png::write(image, &apertrust_export::png::Options::default(), &mut png)
            .map_err(|error| format!("The render failed: {error}."))?;
        let values = self.headless.open_photo().map(|(_, values, _)| values);
        let through = values.map(|values| values.through);
        let notes = values.map(notes).unwrap_or_default();
        Ok(Reply::Image {
            png,
            json: json!({ "width": width, "height": height, "notes": notes, "through": through }),
        })
    }

    fn edit(&mut self, arguments: mcp_tools::Edit) -> Result<Value, String> {
        let note = arguments.note.trim();
        if note.is_empty() {
            return Err("note is empty: say in a few words what the change does.".to_owned());
        }
        if arguments.writes.is_empty() && arguments.enable.is_empty() {
            return Err("Nothing to change: give writes, enable or both.".to_owned());
        }
        let (_, _, history) = self.headless.open_photo().ok_or_else(no_photo)?;
        if let Some(seen) = arguments.seen
            && seen < history.through
        {
            return Err(format!(
                "The photo has changed since through {seen}; read it again with get_state and \
                 send the change with its through."
            ));
        }
        let mut commands = Vec::new();
        for write in &arguments.writes {
            let (definition, control) = self.control(&write.tool, &write.control)?;
            let value = values::from_json(control, &write.value)
                .map_err(|error| format!("{}.{error}", definition.tool.id))?;
            commands.push(Command::SetControl {
                tool: write.tool.clone(),
                control: write.control.clone(),
                value,
                done: true,
            });
        }
        for enable in &arguments.enable {
            self.tool(&enable.tool)?;
            commands.push(Command::Enable {
                tool: enable.tool.clone(),
                on: enable.on,
            });
        }
        // One request, one step of the history, one Undo; an assistant's never merges.
        let step = Command::Step {
            source: StepSource::Assistant,
            note: Some(Note::Text(note.to_owned())),
            commands,
        };
        access::check(self.level, access::needs(&step, McpTool::Edit.own()))?;
        let before = self
            .headless
            .open_photo()
            .map(|(_, _, history)| step_ids(history));
        let changed = self.headless.change(step);
        // Its step is its own once applied, saved or not.
        if let (Some(before), Some((_, _, history))) = (before, self.headless.open_photo()) {
            let new = (history.steps.iter())
                .filter(|step| step.source == StepSource::Assistant && !before.contains(&step.id));
            self.own.extend(new.map(|step| step.id));
        }
        let changed = changed.map_err(|failure| format!("The change was refused: {failure}."))?;
        Ok(
            json!({ "changed": changed.logged, "saved": changed.logged, "through": changed.through }),
        )
    }

    fn undo(&mut self) -> Result<Value, String> {
        let (_, _, history) = self.headless.open_photo().ok_or_else(no_photo)?;
        let newest = history
            .end
            .checked_sub(1)
            .and_then(|at| history.steps.get(at));
        if !newest.is_some_and(|step| self.own.contains(&step.id)) {
            return Err(
                "Not your change: the newest change of this photo is not one of your edits, \
                 and you may undo only your own. Ask the person to undo it."
                    .to_owned(),
            );
        }
        access::check(
            self.level,
            access::needs(&Command::Undo, McpTool::Undo.own()),
        )?;
        let changed = (self.headless.change(Command::Undo))
            .map_err(|failure| format!("The undo failed: {failure}."))?;
        Ok(json!({ "through": changed.through }))
    }

    /// The definition of the tool `id`, none for a tool this build does not know.
    fn definition(&self, id: &str) -> Option<&'static ProcessingDefinition> {
        (self.tools.iter())
            .map(|tool| tool.definition())
            .find(|definition| definition.tool.id == id)
    }

    /// The tool `id`, or an error naming the nearest ids.
    fn tool(&self, id: &str) -> Result<&'static ProcessingDefinition, String> {
        self.definition(id).ok_or_else(|| {
            let ids = self.tools.iter().map(|tool| tool.definition().tool.id);
            format!(
                "There is no tool {id}.{} list_tools lists them.",
                nearest(id, ids)
            )
        })
    }

    /// The control `control` of the tool `tool`, or an error naming the nearest ids.
    fn control(
        &self,
        tool: &str,
        control: &str,
    ) -> Result<(&'static ProcessingDefinition, &'static Control), String> {
        let definition = self.tool(tool)?;
        let found = (definition.controls.iter()).find(|c| c.id == control && !c.unported);
        let found = found.ok_or_else(|| {
            let ids = (definition.controls.iter())
                .filter(|c| !c.unported)
                .map(|c| c.id);
            format!(
                "{tool} has no control {control}.{} list_tools lists them.",
                nearest(control, ids)
            )
        })?;
        Ok((definition, found))
    }
}

/// `arguments` read as `T`, or why not.
fn arguments_of<T: DeserializeOwned>(arguments: JsonObject) -> Result<T, String> {
    serde_json::from_value(Value::Object(arguments)).map_err(|error| format!("Arguments: {error}."))
}

fn no_photo() -> String {
    "No photo is open: call open_photo with a camera raw file's path first.".to_owned()
}

/// " Did you mean …?" with up to three of `ids` nearest to `id`, or nothing.
fn nearest<'a>(id: &str, ids: impl Iterator<Item = &'a str>) -> String {
    let mut ids: Vec<(usize, &str)> = ids
        .map(|near| (strsim::levenshtein(id, near), near))
        .collect();
    ids.sort();
    let near: Vec<&str> = (ids.into_iter())
        .take_while(|(distance, near)| *distance <= near.len().max(id.len()) / 2)
        .take(3)
        .map(|(_, near)| near)
        .collect();
    if near.is_empty() {
        String::new()
    } else {
        format!(" Did you mean {}?", near.join(", "))
    }
}

/// A tool as `get_state` gives it: on or off, and each value that differs from the default
/// `list_tools` gives, so the two give every value, a photo's own defaults among them.
fn tool_state(definition: &ProcessingDefinition, state: &ToolState) -> Value {
    let values: Map<String, Value> = (state.controls.iter())
        .filter_map(|shown| {
            let control = definition.control(shown.control)?;
            (shown.value != control.default()).then(|| {
                (
                    shown.control.to_owned(),
                    values::to_json(control, &shown.value),
                )
            })
        })
        .collect();
    json!({ "tool": state.tool, "on": state.enabled, "values": values })
}

/// What the operations of the open photo's tools note of its render (decision 171), as
/// `get_state` and `render` give it: each note's tool, its kind and the operation's text, a
/// result like any other, never an error.
fn notes(values: &Values) -> Vec<Value> {
    (values.notes().into_iter())
        .map(|ToolNote { tool, note }| {
            json!({ "tool": tool, "kind": kind(note.kind), "text": note.text })
        })
        .collect()
}

/// The word for a note of `kind`. Every kind reads as a warning, as the CLI words them:
/// darktable-cli renders the photo uncorrected both where the lens is missing from
/// lensfun's database and where the database itself is.
fn kind(kind: NoteKind) -> &'static str {
    match kind {
        NoteKind::NotApplied | NoteKind::Unavailable | NoteKind::Warning => "warning",
    }
}

/// The newest steps of `history`, newest first, each with its number, from 1, whether it
/// applies, its source, its note and the tools it changed.
fn steps(history: &History) -> Vec<Value> {
    (history.steps.iter().enumerate().rev())
        .take(STEPS_SHOWN)
        .map(|(at, step)| {
            let note = step.note.as_ref().map(|note| match note {
                Note::Text(text) => text.clone(),
                Note::Message { id, .. } => id.clone(),
            });
            let tools: Vec<&str> = step
                .changes
                .iter()
                .map(|change| change.tool.as_ref())
                .collect();
            json!({
                "step": at + 1,
                "applied": at < history.end,
                "source": step.source.name(),
                "note": note,
                "tools": tools,
            })
        })
        .collect()
}

/// The ids of `history`'s steps.
fn step_ids(history: &History) -> HashSet<StepId> {
    history.steps.iter().map(|step| step.id).collect()
}

#[cfg(test)]
mod tests;
