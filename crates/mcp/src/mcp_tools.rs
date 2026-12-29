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

//! The six MCP tools (decision 108, section 8): each one's name, the level it needs, what
//! it does in words an agent reads, and its arguments, whose JSON Schema is derived from
//! the type the adapter reads them into, so the two never differ.

use std::sync::Arc;

use rmcp::handler::server::common::schema_for_type;
use rmcp::model::{JsonObject, Tool};
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use apertrust_engine::session::Access;

use crate::access::Level;

/// One MCP tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpTool {
    ListTools,
    OpenPhoto,
    GetState,
    Render,
    Edit,
    Undo,
}

impl McpTool {
    /// Every MCP tool, the reading ones first.
    pub const ALL: [McpTool; 6] = [
        McpTool::ListTools,
        McpTool::OpenPhoto,
        McpTool::GetState,
        McpTool::Render,
        McpTool::Edit,
        McpTool::Undo,
    ];

    /// The MCP tool named `name`.
    pub fn named(name: &str) -> Option<McpTool> {
        McpTool::ALL.into_iter().find(|tool| tool.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            McpTool::ListTools => "list_tools",
            McpTool::OpenPhoto => "open_photo",
            McpTool::GetState => "get_state",
            McpTool::Render => "render",
            McpTool::Edit => "edit",
            McpTool::Undo => "undo",
        }
    }

    /// The level it is listed at and checked against before it runs. The commands it sends
    /// need no more, through [`access::needs`](crate::access::needs) with [`McpTool::own`],
    /// which a test holds.
    pub fn level(self) -> Level {
        match self {
            McpTool::ListTools | McpTool::OpenPhoto | McpTool::GetState | McpTool::Render => {
                Level::View
            }
            McpTool::Edit | McpTool::Undo => Level::Edit,
        }
    }

    /// The most the commands it sends need in a session of its own, which
    /// [`access::needs`](crate::access::needs) narrows their classes to. The photo open and
    /// the view are the agent's own there, shared with no person, so an open and a render's
    /// size need view; its undo, allowed only over its own newest step, never a batch on
    /// other photos, needs edit the open photo; an edit's step keeps its commands' own
    /// classes. The reading tools send nothing.
    pub fn own(self) -> Access {
        match self {
            McpTool::OpenPhoto | McpTool::Render => Access::View,
            McpTool::Undo => Access::EditOpenPhoto,
            McpTool::ListTools | McpTool::GetState | McpTool::Edit => Access::Person,
        }
    }

    fn description(self) -> &'static str {
        match self {
            McpTool::ListTools => {
                "The photo-editing tools Apertrust offers, with each tool's id, label and \
                 controls, and each control's id, label, the JSON Schema of its value and its \
                 default; a label is its id in words. `edit` writes these controls by their \
                 ids."
            }
            McpTool::OpenPhoto => {
                "Opens a camera raw file by its path, with the edit saved beside it \
                 (FILE.apxmp) where there is one. One photo is open at a time: opening another \
                 closes the first, its edit saved."
            }
            McpTool::GetState => {
                "The open photo: its path, each tool on or off with the values that differ \
                 from the defaults list_tools gives, the photo's own defaults among them, \
                 `notes`, each tool's warnings about its render, such as a lens correction \
                 not applied because lensfun's database has no profile for the camera, the \
                 last 20 steps of its history, newest first, with their source and note, \
                 and `through`, which `edit` takes as `seen`."
            }
            McpTool::Render => {
                "The open photo as its edit renders it, as a PNG whose long edge is \
                 `long_edge` pixels, 256 to 2048, 1024 by default, never larger than the photo, \
                 with get_state's `notes` on the render."
            }
            McpTool::Edit => {
                "Changes the open photo's edit as one step of its history, which the person \
                 sees and can undo: `writes` sets tools' controls, `enable` turns tools on or \
                 off, `note` says why in your words. Give `seen`, the `through` you last read, \
                 so a photo changed since is refused rather than overwritten. The edit is \
                 saved beside the photo."
            }
            McpTool::Undo => {
                "Takes back your own newest `edit` on the open photo. Refused where the newest \
                 change is not one of yours."
            }
        }
    }

    /// The JSON Schema of its arguments.
    fn schema(self) -> Arc<JsonObject> {
        match self {
            McpTool::ListTools | McpTool::GetState | McpTool::Undo => {
                schema_for_type::<NoArguments>()
            }
            McpTool::OpenPhoto => schema_for_type::<OpenPhoto>(),
            McpTool::Render => schema_for_type::<Render>(),
            McpTool::Edit => schema_for_type::<Edit>(),
        }
    }

    /// As `tools/list` gives it.
    pub fn tool(self) -> Tool {
        Tool::new(self.name(), self.description(), self.schema())
    }
}

/// The MCP tools `tools/list` gives at `level`: those it grants alone.
pub fn listed(level: Level) -> Vec<Tool> {
    (McpTool::ALL.into_iter())
        .filter(|tool| tool.level() <= level)
        .map(McpTool::tool)
        .collect()
}

/// An MCP tool that takes no arguments.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct NoArguments {}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct OpenPhoto {
    /// The raw file's path, absolute or from the folder apertrust-mcp started in.
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct Render {
    /// The render's long edge in pixels, 256 to 2048; 1024 where left out.
    #[schemars(range(min = 256, max = 2048))]
    pub long_edge: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct Edit {
    /// The controls to set, in order.
    #[serde(default)]
    pub writes: Vec<Write>,
    /// The tools to turn on or off, after the writes.
    #[serde(default)]
    pub enable: Vec<Enable>,
    /// Why, in your own words: the history shows it beside the step.
    pub note: String,
    /// The `through` you last read from get_state or a change; refused where the photo has
    /// changed since.
    pub seen: Option<u64>,
}

/// One control set to a value.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct Write {
    /// The tool's id, as list_tools gives it.
    pub tool: String,
    /// The control's id, as list_tools gives it.
    pub control: String,
    /// The value, as the control's schema in list_tools says: a number, an option's id, true
    /// or false, or a curve's [x, y] points.
    pub value: serde_json::Value,
}

/// A tool turned on or off.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct Enable {
    pub tool: String,
    pub on: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At view the MCP tools that change the edit are not listed; at edit all six are, each
    /// with an object's schema.
    #[test]
    fn view_lists_the_reading_mcp_tools_alone() {
        let names = |level| -> Vec<String> {
            listed(level)
                .into_iter()
                .map(|tool| tool.name.into_owned())
                .collect()
        };
        assert_eq!(
            names(Level::View),
            ["list_tools", "open_photo", "get_state", "render"]
        );
        assert_eq!(
            names(Level::Edit),
            [
                "list_tools",
                "open_photo",
                "get_state",
                "render",
                "edit",
                "undo"
            ]
        );
        for tool in listed(Level::Edit) {
            assert_eq!(tool.input_schema["type"], "object", "{}", tool.name);
        }
        let edit = McpTool::Edit.tool();
        let required = edit.input_schema["required"].as_array().unwrap();
        assert_eq!(required, &[serde_json::json!("note")]);
    }

    /// Each MCP tool's level is what the commands it sends need, as the adapter checks
    /// them: none more, so a call let through is never refused half way, and none less, so
    /// it is listed at no level above what it does.
    #[test]
    fn each_mcp_tools_level_is_what_its_commands_need() {
        use apertrust_engine::session::{Command, ControlValue, Note, StepSource};

        let sends = |tool| -> Vec<Command> {
            match tool {
                McpTool::ListTools | McpTool::GetState => Vec::new(),
                McpTool::OpenPhoto => vec![Command::Open("photo.CR2".into())],
                McpTool::Render => vec![Command::Resize {
                    width: 1024,
                    height: 1024,
                }],
                McpTool::Edit => vec![Command::Step {
                    source: StepSource::Assistant,
                    note: Some(Note::Text("Brighter".to_owned())),
                    commands: vec![
                        Command::SetControl {
                            tool: "exposure".to_owned(),
                            control: "exposure".to_owned(),
                            value: ControlValue::Number(1.0),
                            done: true,
                        },
                        Command::Enable {
                            tool: "exposure".to_owned(),
                            on: true,
                        },
                    ],
                }],
                McpTool::Undo => vec![Command::Undo],
            }
        };
        for tool in McpTool::ALL {
            // Any call may wait for the session with SETTLE besides.
            let needs = (sends(tool).iter().chain([&crate::headless::SETTLE]))
                .map(|command| crate::access::needs(command, tool.own()))
                .max()
                .unwrap_or(Access::View);
            assert_eq!(needs, tool.level().access(), "{}", tool.name());
        }
    }
}
