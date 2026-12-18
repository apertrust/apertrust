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

//! A tool's presets as the app carries them out (decision 106; [`crate::presets`]): an
//! item of a tool's pull-down, applied as one history step for a processing tool or to the
//! settings of a utility the app holds with none; Save as Preset…, its dialog and what it
//! asked, a file it cannot write said in the dialog; Update, its alert and its yes, a file it
//! cannot write said in an alert.

use std::path::Path;

use apertrust_library::presets::PresetError;
use eframe::egui;

use crate::{App, alerts, dialog_host, presets, tool_panel};

impl App {
    /// What an item of `tool`'s presets does (decision 106; `presets.rs`): for a processing
    /// tool, a preset applied as one history step; for a utility the app holds whose
    /// presets are of its settings, as Export's and the Metadata tool's, a built-in preset
    /// or the person's applied to its settings with no history step
    /// ([`App::utility_preset`]); for both, Save as Preset… its dialog, Update its alert
    /// first. A preset that has gone or is parked by the time it is chosen is not applied.
    pub(crate) fn preset(&mut self, tool: &'static str, item: presets::Item, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let words = apertrust_ui::translator(ctx);
        if self.held_utility(tool).is_some() {
            let title = tool_panel::tool_title(&words, tool);
            let taken = || presets::taken_settings(&folder, tool, &words);
            match item {
                presets::Item::Save => self.name_preset(tool, title, taken(), ctx),
                presets::Item::Update(_) => self.ask_preset(tool, item, ctx),
                presets::Item::Builtin(_) | presets::Item::Apply(_) => {
                    self.utility_preset(&folder, tool, &item);
                }
            }
            return;
        }
        let Some(found) = self.tool(tool) else {
            return;
        };
        let title = words.text(&apertrust_tools::messages::title(tool));
        let state = self
            .mirror
            .values
            .tools
            .iter()
            .find(|state| state.tool == tool);
        match item {
            presets::Item::Apply(name) => match presets::find(&folder, found, &name) {
                Some(presets::Listed {
                    values: Ok(values), ..
                }) => {
                    let values = presets::laid_on(found.definition(), state, values);
                    self.send_edit(presets::apply(tool, &name, values), ctx);
                    self.shell.presets.choose(tool, &name);
                }
                _ => tracing::warn!(target: "settings", "{tool}'s preset {name} cannot be applied"),
            },
            presets::Item::Builtin(id) => match presets::builtin(found, &id, state, &words) {
                Some(step) => {
                    self.send_edit(step, ctx);
                }
                None => tracing::warn!(target: "settings", "{tool} has no preset built in as {id}"),
            },
            presets::Item::Save => {
                let taken = presets::taken(&folder, found, &words);
                self.name_preset(tool, title, taken, ctx);
            }
            presets::Item::Update(_) => self.ask_preset(tool, item, ctx),
        }
    }

    /// Save as Preset… of `tool`'s presets: its dialog, `title` the tool's, the names
    /// `taken` refused, a new preset's name the first free one.
    fn name_preset(
        &mut self,
        tool: &'static str,
        title: String,
        taken: Vec<String>,
        ctx: &egui::Context,
    ) {
        let name = presets::free_name(&title, 1, &taken, &apertrust_ui::translator(ctx));
        let dialog = presets::NameDialog::save(tool, title, taken, name);
        self.dialogs.open(presets::Sheet(dialog), None, ctx);
    }

    /// Update of `tool`'s preset, `item`: its alert first, the answer carried out by
    /// [`App::preset_confirmed`].
    fn ask_preset(&mut self, tool: &'static str, item: presets::Item, ctx: &egui::Context) {
        let presets::Item::Update(name) = item else {
            return;
        };
        let request = alerts::update_preset_request(ctx, &name);
        let purpose = alerts::Purpose::UpdatePreset;
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        if asked == dialog_host::Ask::Shown {
            self.preset_asked = Some(presets::Confirming::Preset { tool, name });
        }
    }

    /// A built-in preset or the person's in `folder`, `item`, applied to the settings of
    /// `tool`, a utility the app holds ([`UtilityTool::apply_preset`]), kept by the shell as
    /// a row's change is, with no history step: a utility edits no photo (decision 106).
    /// The person's preset applied is then the one Update acts on.
    ///
    /// [`UtilityTool::apply_preset`]: crate::tool_panel::utility::UtilityTool::apply_preset
    fn utility_preset(&mut self, folder: &Path, tool: &'static str, item: &presets::Item) {
        let Some(utility) = self.held_utility(tool) else {
            return;
        };
        if let Some(name) = utility.apply_preset(folder, item) {
            self.shell.presets.choose(tool, &name);
        }
        self.keep_utilities();
    }

    /// What Save as Preset… asked as its button was pressed: the tool's values now, or a
    /// utility's settings but those `--conf` gives, written as a preset, which is then the
    /// one Update acts on, and the dialog closed. A file that cannot be written leaves the
    /// dialog open, saying why under its name.
    pub(crate) fn preset_named(&mut self, asked: presets::Asked) {
        let presets::Asked::Save {
            tool,
            name,
            description,
        } = asked;
        let build = apertrust_base::program!().version;
        let named = (name.as_str(), description.as_deref());
        match self.write_preset(tool, named, build) {
            Some(Err(error)) => {
                tracing::warn!(target: "settings", "{tool}'s preset {name}: {error}");
                let why = error.to_string();
                self.dialogs.hand(dialog_host::Handed::PresetNotSaved(why));
            }
            Some(Ok(())) => {
                self.shell.presets.choose(tool, &name);
                self.dialogs.close();
            }
            None => self.dialogs.close(),
        }
    }

    /// `tool`'s values now, or a utility's settings, written as the preset `named`; none
    /// where there is nothing to write them from.
    fn write_preset(
        &mut self,
        tool: &'static str,
        named: (&str, Option<&str>),
        build: &str,
    ) -> Option<Result<(), PresetError>> {
        let folder = self.shell.presets.folder(tool)?;
        if let Some(utility) = self.held_utility(tool) {
            let settings = utility.preset_settings()?;
            let done = presets::save_settings(&folder, tool, settings, named, build);
            utility.presets_written(&folder);
            return Some(done.map(drop));
        }
        let found = self.tool(tool)?;
        let state = self.mirror.values.tools.iter().find(|s| s.tool == tool)?;
        Some(presets::save(&folder, found, state, named, build).map(drop))
    }

    /// The alert asked for a preset's Update answered yes: the tool's values now, or a
    /// utility's settings, written over it. A file that cannot be written is told in an
    /// alert.
    pub(crate) fn preset_confirmed(&mut self, ctx: &egui::Context) {
        let Some(presets::Confirming::Preset { tool, name }) = self.preset_asked.take() else {
            return;
        };
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let build = apertrust_base::program!().version;
        let done = if let Some(utility) = self.held_utility(tool) {
            let Some(settings) = utility.preset_settings() else {
                return;
            };
            let done = presets::update_settings(&folder, tool, settings, &name, build).map(drop);
            utility.presets_written(&folder);
            done
        } else {
            let Some(found) = self.tool(tool) else {
                return;
            };
            let Some(state) = self.mirror.values.tools.iter().find(|s| s.tool == tool) else {
                return;
            };
            presets::update(&folder, found, state, &name, build).map(drop)
        };
        if let Err(error) = done {
            tracing::warn!(target: "settings", "{tool}'s preset {name}: {error}");
            let request = alerts::preset_failed_request(ctx, &name, &error.to_string());
            let purpose = alerts::Purpose::PresetFailed;
            let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
            if asked != dialog_host::Ask::Shown {
                tracing::warn!(target: "settings", "{tool}'s preset {name} not told: {asked:?}");
            }
        }
    }

    /// The alert asked for a style's Delete Style… answered yes: the style's file removed.
    pub(crate) fn style_confirmed(&mut self, ctx: &egui::Context) {
        if let Some(presets::Confirming::Style { file }) = self.preset_asked.take() {
            self.delete_style(&file, ctx);
        }
    }

    /// Customise Workspace's Delete… for the workspace `id`, named `name`: its alert first,
    /// the answer carried out by [`App::workspace_confirmed`].
    pub(crate) fn ask_delete_workspace(&mut self, id: String, name: &str, ctx: &egui::Context) {
        let request = alerts::delete_workspace_request(ctx, name);
        let purpose = alerts::Purpose::DeleteWorkspace;
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        if asked == dialog_host::Ask::Shown {
            self.preset_asked = Some(presets::Confirming::Workspace { id });
        }
    }

    /// The alert asked for a workspace's Delete… answered yes: its file asked to go, the
    /// workspace and the window, which shows the workspaces, told once it has
    /// ([`App::workspace_operated`]).
    pub(crate) fn workspace_confirmed(&mut self, ctx: &egui::Context) {
        if let Some(presets::Confirming::Workspace { id }) = self.preset_asked.take() {
            let op = crate::workspaces::Op::Delete { id };
            self.shell
                .workspace_operated(crate::workspaces::Ticket::next(), op, ctx);
        }
    }
}
