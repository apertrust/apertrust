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

//! The session's classifiers of commands (decision 119): each answers each command as the
//! lists here say, by its variant. Their matches name every variant, so a new command does
//! not compile until each has decided it; these lists hold what they decided.

use super::protocol::{COMMAND_VARIANTS, every_command};
use super::*;
use crate::history::Wrote;
use crate::session::history::{
    completes, gesture_of, in_step, keeps_gesture, resets, target, writes, wrote,
};
use crate::testing::Hold;

/// The commands `on_edit` answers false for: every other acts on the open photo's edit.
const OFF_EDIT: &[&str] = &[
    "Open",
    "Close",
    "Resize",
    "View",
    "FreeMemory",
    "Scopes",
    "Readouts",
    "WarpInterpolator",
    "LowerSlowDrags",
    "MoveGeometryDrags",
    "ToneMapper",
    "Hide",
    "ShowView",
    "PhotoMode",
    "AutoAdjust",
    "CancelJob",
    "RetryJob",
    "Export",
    "PreviewExport",
    "Summarise",
    "TextChoices",
    "DownloadUpdate",
    "Library",
    "Selection",
    "Rate",
    "SetMetadata",
    "RenameCopy",
    "Cache",
    "Test",
];

/// The moves through the history and its rewrites, `history_move`'s.
const HISTORY_MOVES: &[&str] = &[
    "Undo",
    "Redo",
    "GoTo",
    "Compress",
    "Truncate",
    "DiscardHistory",
];

/// What a `Step` may hold, `in_step`'s.
const IN_STEP: &[&str] = &[
    "SetControl",
    "SetControls",
    "ResetControl",
    "ResetTool",
    "SetTool",
    "Enable",
    "Keep",
    "ApplyPreset",
    "Set",
    "Reset",
];

/// The commands changing the tool they name, `changed_tool`'s; `Reset` changes every tool.
/// A `Compute` is answered as the `SetControls` it becomes.
const CHANGE_THEIR_TOOL: &[&str] = &[
    "SetControl",
    "SetControls",
    "Compute",
    "ResetControl",
    "ResetTool",
    "SetTool",
    "Enable",
    "CancelGesture",
    "Keep",
    "ApplyPreset",
];

/// The commands completing a change, `completes`'s: `SetControl` only where `done`, and a
/// `Step` but of a gesture's changes alone.
const COMPLETE: &[&str] = &[
    "SetControls",
    "Compute",
    "ResetControl",
    "ResetTool",
    "SetTool",
    "Enable",
    "Keep",
    "ApplyPreset",
    "Reset",
    "ClearStyle",
];

/// The commands that leave a gesture under way as it was, `keeps_gesture`'s.
const KEEP_GESTURE: &[&str] = &["CancelGesture", "RetrySave"];

/// The commands that write the tool they name, `writes`'s, `Enable` not among them;
/// `Reset` writes every tool.
const WRITE_THEIR_TOOL: &[&str] = &[
    "SetControl",
    "SetControls",
    "Compute",
    "ResetControl",
    "ResetTool",
    "SetTool",
    "Keep",
    "ApplyPreset",
];

/// The commands that report the tool they name written, `wrote`'s; `Set` reports its
/// operation, `Reset` everything.
const WROTE_THEIR_TOOL: &[&str] = &[
    "SetControl",
    "SetControls",
    "Compute",
    "ResetControl",
    "ResetTool",
    "SetTool",
    "Enable",
    "Keep",
    "ApplyPreset",
];

/// The commands with a target a change merges by, `target`'s; a `Step` of one command
/// has its command's.
const TARGETED: &[&str] = &["SetControl", "ResetControl", "ApplyPreset", "Enable"];

/// A command's variant, as its `Debug` begins.
fn variant(command: &Command) -> String {
    let debug = format!("{command:?}");
    let name = debug.split(|c: char| !c.is_alphanumeric()).next();
    name.unwrap_or_default().to_owned()
}

/// The tool a command names, else exposure's.
fn tool_of(command: &Command) -> &str {
    let debug_tool = match command {
        Command::SetControl { tool, .. }
        | Command::SetControls { tool, .. }
        | Command::Compute { tool, .. }
        | Command::ResetControl { tool, .. }
        | Command::ResetTool { tool }
        | Command::SetTool { tool, .. }
        | Command::Enable { tool, .. }
        | Command::CancelGesture { tool }
        | Command::Keep { tool, .. }
        | Command::ApplyPreset { tool, .. } => Some(tool.as_str()),
        _ => None,
    };
    debug_tool.unwrap_or("exposure")
}

/// A gesture's change, `SetControl { done: false }`.
fn gesture_change(command: &Command) -> bool {
    matches!(command, Command::SetControl { done: false, .. })
}

/// Every command `every_command` gives, each `Step`'s commands too, with a gesture's
/// change, a `Step` of such changes alone, a `Step` of one command and a test's own.
fn commands() -> Vec<Command> {
    let gesture = Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(0.25),
        done: false,
    };
    let step = |commands| Command::Step {
        source: StepSource::Assistant,
        note: None,
        commands,
    };
    let mut commands = every_command();
    let held: Vec<Command> = (commands.iter())
        .filter_map(|command| match command {
            Command::Step { commands, .. } => Some(commands.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    commands.extend(held);
    commands.extend([
        gesture.clone(),
        step(vec![gesture.clone(), gesture]),
        step(vec![Command::Enable {
            tool: "grain".to_owned(),
            on: true,
        }]),
        step(vec![
            Command::Reset,
            Command::ResetTool {
                tool: "exposure".to_owned(),
            },
        ]),
        Command::Test(TestCommand::HoldExport(Hold::new().0)),
    ]);
    commands
}

/// What `resets` answers for `command`: the edit's every tool for `Reset`, the tool a
/// `ResetTool` names, a `Step`'s commands' in turn.
fn expected_resets(command: &Command) -> Vec<Wrote> {
    match (variant(command).as_str(), command) {
        ("Reset", _) => vec![Wrote::All],
        ("ResetTool", _) => vec![Wrote::Tool(tool_of(command).to_owned())],
        (_, Command::Step { commands, .. }) => commands.iter().flat_map(expected_resets).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn each_classifier_answers_each_command_as_its_list_says() {
    let mut seen = BTreeSet::new();
    for command in commands() {
        let name = variant(&command);
        let name = name.as_str();
        seen.insert(name.to_owned());
        let is = |list: &[&str]| list.contains(&name);
        let held = match &command {
            Command::Step { commands, .. } => commands.as_slice(),
            _ => &[],
        };
        let tool = tool_of(&command);
        let why = format!("{command:?}");

        assert_eq!(on_edit(&command), !is(OFF_EDIT), "on_edit: {why}");
        assert_eq!(
            history_move(&command).is_some(),
            is(HISTORY_MOVES),
            "history_move: {why}"
        );
        assert_eq!(in_step(&command), is(IN_STEP), "in_step: {why}");

        let changed = match name {
            "Reset" => Some(None),
            _ if is(CHANGE_THEIR_TOOL) => Some(Some(tool.to_owned())),
            _ => None,
        };
        assert_eq!(changed_tool(&command), changed, "changed_tool: {why}");

        let completed = match name {
            "SetControl" => !gesture_change(&command),
            "Step" => held.iter().any(|command| !gesture_change(command)),
            _ => is(COMPLETE),
        };
        assert_eq!(completes(&command).is_some(), completed, "completes: {why}");

        assert_eq!(resets(&command), expected_resets(&command), "resets: {why}");

        let gesture = match name {
            "SetControl" => gesture_change(&command),
            "Step" => !held.is_empty() && held.iter().all(gesture_change),
            _ => false,
        };
        assert_eq!(gesture_of(&command).is_some(), gesture, "gesture_of: {why}");
        assert_eq!(
            keeps_gesture(&command),
            is(KEEP_GESTURE),
            "keeps_gesture: {why}"
        );

        let written = is(WRITE_THEIR_TOOL) || name == "Reset";
        assert_eq!(writes(&command, tool), written, "writes: {why}");
        assert!(
            !writes(&command, "no such tool") || name == "Reset",
            "writes: {why}"
        );

        let reported = match name {
            "Set" => vec!["operation"],
            "Reset" => vec!["all"],
            _ if is(WROTE_THEIR_TOOL) => vec!["tool"],
            _ => Vec::new(),
        };
        let kinds: Vec<_> = (wrote(&command).iter())
            .map(|wrote| match wrote {
                Wrote::Tool(_) => "tool",
                Wrote::Operation(_) => "operation",
                Wrote::All => "all",
            })
            .collect();
        assert_eq!(kinds, reported, "wrote: {why}");

        let targeted = match (name, held) {
            ("Step", [command]) => target(command).is_some(),
            _ => is(TARGETED),
        };
        assert_eq!(target(&command).is_some(), targeted, "target: {why}");
    }
    // Every command was asked, a test's own among them.
    assert_eq!(seen.len(), COMMAND_VARIANTS + 1, "{seen:?}");
}
