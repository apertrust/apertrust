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

//! Auto adjust (decision 143; `docs/gui.md`, A section's header and Auto adjust): a
//! processing tool's wand, the one command it sends and the Toolbar's Auto adjust sends
//! with every checked tool, the tools its list holds in the pipeline's order, those the
//! workspace shows, and which of them can run now.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_engine::session::{AutoAdjustTool, Command, ControlValue, ToolState};
use apertrust_plugin::{ImageContext, Operation, ReadoutValue};
use apertrust_tools::{AutoAdjust, Controls, NoReading, ProcessingTool};

use crate::App;
use crate::mirror::pending;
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

/// Why `tool`'s auto adjust cannot run with `values` on `image`, its pickers' `settings`
/// and the `readings` of its readouts the app holds, where the tool says
/// (`ProcessingTool::auto_adjust_ready`): the message id of its reason, or `Some(None)`
/// where its code panics, which words nothing, as a picker button says nothing of a tool
/// that panics; `None` where it can. The tool's code runs on the UI thread.
pub fn unready(
    tool: &dyn ProcessingTool,
    values: &Controls,
    image: &ImageContext,
    settings: &[(&'static str, ControlValue)],
    readings: &[(&str, Result<&ReadoutValue, NoReading>)],
) -> Option<Option<&'static str>> {
    let asked = catch_unwind(AssertUnwindSafe(|| {
        tool.auto_adjust_ready(values, image, settings, readings)
    }));
    match asked {
        Ok(Ok(())) => None,
        Ok(Err(reason)) => Some(Some(reason.0)),
        Err(_) => Some(None),
    }
}

/// The tools with an auto adjust among `tools`, which the Toolbar's list holds, in the
/// pipeline's order as the session runs them: by the place in `operations` of the
/// operation that places their auto adjust (`AutoAdjust::operation`), the tools' own order
/// between two placed at the same one.
/// A tool whose operation the pipeline lacks is left out, as the session skips it.
pub fn offered(
    tools: &[&'static dyn ProcessingTool],
    operations: &[&dyn Operation],
) -> Vec<&'static dyn ProcessingTool> {
    let at = |tool: &dyn ProcessingTool| {
        let definition = tool.definition();
        let operation = definition.auto_adjust?.operation(tool.owns())?;
        operations
            .iter()
            .position(|op| op.manifest().id == operation)
    };
    let mut found: Vec<_> = (tools.iter().copied())
        .filter_map(|tool| Some((at(tool)?, tool)))
        .collect();
    found.sort_by_key(|(place, _)| *place);
    found.into_iter().map(|(_, tool)| tool).collect()
}

/// [`offered`] of this build's tools and pipeline: what the Toolbar's list holds.
pub fn listed() -> Vec<&'static dyn ProcessingTool> {
    offered(apertrust_tools::TOOLS, apertrust_operations::OPERATIONS)
}

/// `tools` without those `hides` says the current workspace hides, in no tab (decision 96;
/// a floating one is in a tab's place, never hidden): what the Toolbar's list holds and its
/// run covers. `auto_adjust.skipped` is not read or written here, so a tool hidden comes
/// back checked or unchecked as it was once shown again.
pub fn shown(
    tools: Vec<&'static dyn ProcessingTool>,
    hides: impl Fn(&str) -> bool,
) -> Vec<&'static dyn ProcessingTool> {
    let mut tools = tools;
    tools.retain(|tool| !hides(tool.definition().tool.id));
    tools
}

/// Whether `tool` is checked in the Toolbar's list while `skipped` holds the tools
/// unchecked (`auto_adjust.skipped`): any other is, so a tool new to a build starts checked.
pub fn checked(skipped: &[String], tool: &str) -> bool {
    !skipped.iter().any(|skipped| skipped == tool)
}

/// The ids of the tools `tool`'s auto adjust excludes
/// (`ProcessingDefinition::auto_adjust_excludes`).
pub fn excludes(tool: &dyn ProcessingTool) -> Vec<&'static str> {
    (tool.definition().auto_adjust_excludes.iter())
        .map(|excluded| excluded.tool)
        .collect()
}

/// `skipped` with those of `excludes` unchecked that were checked.
fn uncheck(skipped: &mut Vec<String>, excludes: &[&str]) {
    for excluded in excludes {
        if checked(skipped, excluded) {
            skipped.push((*excluded).to_owned());
        }
    }
}

/// `skipped` with `tool` checked where it was not and unchecked where it was, the ids of
/// tools this build lacks left where they are. Checked, the tools its auto adjust
/// `excludes` are unchecked (`ProcessingDefinition::auto_adjust_excludes`), so of two
/// that exclude each other one at most is checked.
pub fn toggle(skipped: &mut Vec<String>, tool: &str, excludes: &[&str]) {
    match skipped.iter().position(|skipped| skipped == tool) {
        Some(at) => {
            skipped.remove(at);
            uncheck(skipped, excludes);
        }
        None => skipped.push(tool.to_owned()),
    }
}

/// `skipped` as read from the settings, with the exclusions kept that a list written
/// before a tool declared them lacks: of two tools that exclude each other both checked,
/// the first of `tools` (the pipeline's order, [`offered`]) stays checked and the other
/// is skipped.
pub fn settled(mut skipped: Vec<String>, tools: &[&'static dyn ProcessingTool]) -> Vec<String> {
    for tool in tools {
        if checked(&skipped, tool.definition().tool.id) {
            uncheck(&mut skipped, &excludes(*tool));
        }
    }
    skipped
}

/// Whether `tool`'s auto adjust hands back what stops its `picker` in `state`, the
/// reason the session reports the picker unavailable for (`ToolState::unavailable`): there
/// that reason does not stop it (`ProcessingDefinition::hand_back`), as White Balance's in
/// the handed-over state.
pub fn hands_back(tool: &dyn ProcessingTool, state: &ToolState, picker: &str) -> bool {
    let why = (state.unavailable.iter()).find(|reported| reported.id == picker);
    (tool.definition())
        .hand_back(why.map(|reported| reported.why))
        .is_some()
}

/// Whether `tool`'s auto adjust can run on the photo with `state` its tool's values as the
/// app shows them, on `image`, with the `readings` of its readouts the app holds, as its
/// wand draws it enabled (`ProcessingTool::auto_adjust_ready`, and for one that picks its
/// picker's: ready for the tool's settings and allowed by the tool's rule for these
/// values, or stopped only by what it hands back, [`hands_back`]). Not the photo's own
/// state, which the session refuses a command on.
pub fn runs(
    tool: &dyn ProcessingTool,
    state: &ToolState,
    image: &ImageContext,
    settings: &ToolSettings,
    readings: &[(&str, Result<&ReadoutValue, NoReading>)],
) -> bool {
    let Some(auto_adjust) = tool.definition().auto_adjust else {
        return false;
    };
    let kept = settings.of(tool.definition().tool.id);
    if unready(tool, &pending::values(state), image, &kept, readings).is_some() {
        return false;
    }
    match auto_adjust {
        AutoAdjust::Pick(picker) => {
            let allowed = (state.actions.iter())
                .find(|action| action.id == picker.id)
                .is_none_or(|action| action.available);
            let allowed = allowed || hands_back(tool, state, picker.id);
            tool.picker_ready(picker.id, &kept) && allowed
        }
        // The tool's own `unready` above is all that stops it.
        AutoAdjust::Compute(_) => true,
    }
}

/// Why the Toolbar's Auto adjust cannot run, as a message's id: no photo takes edits
/// (`editable` false), because the photo open is for viewing only, `view_only`, or is
/// not live yet, or no checked tool can run (`ready` false); none where it can.
pub fn why_not(editable: bool, view_only: bool, ready: bool) -> Option<&'static str> {
    if !editable {
        return Some(if view_only {
            "action-auto-adjust-view-only"
        } else {
            "action-auto-adjust-not-live"
        });
    }
    (!ready).then_some("action-auto-adjust-none")
}

impl App {
    /// The tools the Toolbar's Auto adjust runs now, in the pipeline's order: those of its
    /// list that the workspace shows ([`shown`]), are checked and can run on the values the
    /// mirror shows ([`runs`]); none while the photo takes no edits, as the session refuses
    /// them then.
    pub(crate) fn auto_adjust_tools(&self) -> Vec<&'static str> {
        if !self.mirror.takes_edits() {
            return Vec::new();
        }
        let listed = offered(self.mirror.tools(), apertrust_operations::OPERATIONS);
        let listed = shown(listed, |tool| self.shell.workspace.shown.hides(tool));
        let skipped = &self.shell.auto_adjust_skipped;
        let settings = &self.shell.tool_settings;
        let shown = &self.mirror.values.tools;
        let runnable = listed.into_iter().filter(|tool| {
            let id = tool.definition().tool.id;
            let state = shown.iter().find(|state| state.tool == id);
            let image = self.mirror.tool_image(id);
            let readings = self.mirror.readouts.of(id);
            checked(skipped, id)
                && state.is_some_and(|state| runs(*tool, state, &image, settings, &readings))
        });
        runnable.map(|tool| tool.definition().tool.id).collect()
    }

    /// The Toolbar's Auto adjust: one command with every checked tool that can run
    /// ([`App::auto_adjust_tools`]), each with its pickers' settings as the app keeps them;
    /// the session orders them by the pipeline and makes one change of them.
    pub(crate) fn auto_adjust_checked(&mut self, ctx: &eframe::egui::Context) {
        let tools = self.auto_adjust_tools();
        if tools.is_empty() {
            return;
        }
        let command = command(&tools, &self.shell.tool_settings);
        self.send_edit(command, ctx);
    }
}

#[cfg(test)]
mod tests {
    use apertrust_operations::OPERATIONS;
    use apertrust_tools::Base;
    use apertrust_tools::testing::{self, LIFTING_BRIGHT, Leveling, Lifting, Sample};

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
        let mut values = Lifting.defaults(&image, &Base::new(OPERATIONS, &image));
        assert_eq!(unready(&Lifting, &values, &image, &[], &[]), None);
        values.set("brightness", ControlValue::Number(2.5));
        let why = unready(&Lifting, &values, &image, &[], &[]);
        assert_eq!(why, Some(Some(LIFTING_BRIGHT)));
        let sample = Sample.defaults(&image, &Base::new(OPERATIONS, &image));
        assert_eq!(unready(&Sample, &sample, &image, &[], &[]), None);
    }

    /// The list holds the tools with an auto adjust in the pipeline's order, whatever the
    /// order they are given in: exposure's before grain's; one with none is not in it.
    #[test]
    fn the_list_holds_the_tools_with_an_auto_adjust_in_the_pipeline_s_order() {
        let given: [&'static dyn ProcessingTool; 3] = [&Leveling, &Sample, &Lifting];
        let listed = offered(&given, apertrust_operations::OPERATIONS);
        let ids: Vec<_> = listed
            .iter()
            .map(|tool| tool.definition().tool.id)
            .collect();
        assert_eq!(ids, ["lifting", "leveling"]);
        assert!(offered(&[&Sample], apertrust_operations::OPERATIONS).is_empty());
    }

    /// The list holds the tools the workspace shows: one it hides is left out, whatever
    /// `skipped` says of it.
    #[test]
    fn the_list_leaves_out_the_tools_the_workspace_hides() {
        let given: [&'static dyn ProcessingTool; 2] = [&Lifting, &Leveling];
        let listed = offered(&given, apertrust_operations::OPERATIONS);
        let ids = |tools: &[&'static dyn ProcessingTool]| -> Vec<&'static str> {
            tools.iter().map(|tool| tool.definition().tool.id).collect()
        };
        let kept = shown(listed.clone(), |tool| tool == "lifting");
        assert_eq!(ids(&kept), ["leveling"]);
        assert_eq!(
            ids(&shown(listed.clone(), |_| false)),
            ["lifting", "leveling"]
        );
        assert!(shown(listed, |_| true).is_empty());
    }

    /// A tool is checked unless `skipped` holds it, and a click flips it, leaving the ids
    /// of tools this build lacks where they are.
    #[test]
    fn a_tool_is_checked_unless_it_is_skipped_and_a_click_flips_it() {
        let mut skipped = vec!["gone".to_owned()];
        assert!(checked(&skipped, "lifting"));
        toggle(&mut skipped, "lifting", &[]);
        assert_eq!(skipped, ["gone", "lifting"]);
        assert!(!checked(&skipped, "lifting"));
        toggle(&mut skipped, "lifting", &[]);
        assert_eq!(skipped, ["gone"]);
    }

    /// Checking a tool unchecks those its auto adjust excludes, once; unchecking it
    /// leaves them as they are.
    #[test]
    fn checking_a_tool_unchecks_those_it_excludes() {
        let mut skipped = vec!["lifting".to_owned()];
        toggle(&mut skipped, "lifting", &["leveling"]);
        assert_eq!(skipped, ["leveling"]);
        toggle(&mut skipped, "leveling", &["lifting"]);
        assert_eq!(skipped, ["lifting"]);
        toggle(&mut skipped, "leveling", &["lifting"]);
        assert_eq!(skipped, ["lifting", "leveling"]);
    }

    /// The face runs a tool where the tool says it is ready and its picker can start, and
    /// not where its rule gives a reason.
    #[test]
    fn a_tool_runs_where_it_is_ready() {
        let image = testing::image();
        let settings = ToolSettings::new();
        let state = crate::testing::tool_panel::untouched(&Lifting);
        assert!(runs(&Lifting, &state, &image, &settings, &[]));
        let mut bright = crate::testing::tool_panel::untouched(&Lifting);
        crate::testing::tool_panel::set(&mut bright, "brightness", ControlValue::Number(2.5), None);
        assert!(!runs(&Lifting, &bright, &image, &settings, &[]));
        let none = crate::testing::tool_panel::untouched(&Sample);
        assert!(!runs(&Sample, &none, &image, &settings, &[]));
    }

    /// The reason it cannot run: the photo's state first, then that no checked tool can.
    #[test]
    fn its_reason_is_the_photo_s_then_the_tools() {
        assert_eq!(why_not(true, false, true), None);
        assert_eq!(
            why_not(false, false, true),
            Some("action-auto-adjust-not-live")
        );
        assert_eq!(
            why_not(false, true, false),
            Some("action-auto-adjust-view-only")
        );
        assert_eq!(why_not(true, false, false), Some("action-auto-adjust-none"));
    }
}
