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

//! Auto adjust (decision 143; `docs/gui.md`, A section's header): a processing tool's
//! wand, and the one command it sends, whose rule the Toolbar's Auto adjust shares.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_engine::session::{AutoAdjustTool, Command, ControlValue};
use apertrust_plugin::ImageContext;
use apertrust_tools::{Controls, ProcessingTool};

use crate::settings::ToolSettings;

/// `Command::AutoAdjust` for `tools`, each with its pickers' settings as the app keeps
/// them.
pub fn command(tools: &[&'static str], settings: &ToolSettings) -> Command {
    let tools = (tools.iter())
        .map(|&tool| AutoAdjustTool {
            tool,
            settings: settings.of(tool),
        })
        .collect();
    Command::AutoAdjust { tools }
}

/// Why `tool`'s auto adjust cannot run with `values` on `image` and its pickers'
/// `settings`, where the tool says (`ProcessingTool::auto_adjust_ready`): the message id
/// of its reason, or `Some(None)` where its code panics, which words nothing, as a picker
/// button says nothing of a tool that panics; `None` where it can. The tool's code runs
/// on the UI thread.
pub fn unready(
    tool: &dyn ProcessingTool,
    values: &Controls,
    image: &ImageContext,
    settings: &[(&'static str, ControlValue)],
) -> Option<Option<&'static str>> {
    let asked = catch_unwind(AssertUnwindSafe(|| {
        tool.auto_adjust_ready(values, image, settings)
    }));
    match asked {
        Ok(Ok(())) => None,
        Ok(Err(reason)) => Some(Some(reason.0)),
        Err(_) => Some(None),
    }
}

#[cfg(test)]
mod tests {
    use apertrust_tools::testing::{self, LIFTING_BRIGHT, Lifting, Sample};

    use super::*;

    /// The command names the tools in the order given, each with the settings the app
    /// keeps for it.
    #[test]
    fn the_command_carries_each_tool_s_settings() {
        let settings = ToolSettings::new();
        let Command::AutoAdjust { tools } = command(&["lifting", "exposure"], &settings) else {
            unreachable!()
        };
        let named: Vec<_> = tools.iter().map(|entry| entry.tool).collect();
        assert_eq!(named, ["lifting", "exposure"]);
        assert_eq!(tools[1].settings, settings.of("exposure"));
    }

    /// The tool's own reason, by its message id; none where it is ready, as a tool that
    /// says nothing is.
    #[test]
    fn a_tool_s_reason_is_its_message() {
        let image = testing::image();
        let mut values = Lifting.defaults(&image);
        assert_eq!(unready(&Lifting, &values, &image, &[]), None);
        values.set("brightness", ControlValue::Number(2.5));
        let why = unready(&Lifting, &values, &image, &[]);
        assert_eq!(why, Some(Some(LIFTING_BRIGHT)));
        let sample = Sample.defaults(&image);
        assert_eq!(unready(&Sample, &sample, &image, &[]), None);
    }
}
