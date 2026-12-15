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
//! settings of a utility the app holds with none; Save as Preset… and Rename…, their
//! dialog and what it asked; Update and Delete, their alert and its yes.

use std::path::Path;

use eframe::egui;

use crate::mirror::pending::Pending;
use crate::{App, alerts, dialog_host, presets, tool_panel};

impl App {
    /// What an item of `tool`'s presets does (decision 106; `presets.rs`): for a processing
    /// tool, Default settings and a preset applied as one history step each; for a utility
    /// the app holds whose presets are of its settings, as Export's and the Metadata tool's,
    /// Default settings, a built-in preset and the person's applied to its settings with no
    /// history step ([`App::utility_preset`]); for both, Save as Preset… and Rename… their
    /// dialog, Update and Delete their alert first. A preset that has gone or is parked by
    /// the time it is chosen is not applied.
    pub(crate) fn preset(&mut self, tool: &'static str, item: presets::Item, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let words = apertrust_ui::translator(ctx);
        if self.held_utility(tool).is_some() {
            let title = tool_panel::tool_title(&words, tool);
            let taken = || presets::taken_settings(&folder, tool, &words);
            match item {
                presets::Item::Save | presets::Item::Rename(_) => {
                    self.name_preset(tool, title, taken(), item, ctx);
                }
                presets::Item::Update(_) | presets::Item::Delete(_) => {
                    self.ask_preset(tool, item, ctx);
                }
                presets::Item::Default | presets::Item::Builtin(_) | presets::Item::Apply(_) => {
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
            presets::Item::Default => {
                let number = self.send_edit(presets::default_settings(tool), ctx);
                self.pend(number, Pending::ResetTool { tool });
            }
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
            presets::Item::Save | presets::Item::Rename(_) => {
                let taken = presets::taken(&folder, found, &words);
                self.name_preset(tool, title, taken, item, ctx);
            }
            presets::Item::Update(_) | presets::Item::Delete(_) => self.ask_preset(tool, item, ctx),
        }
    }

    /// Save as Preset… or Rename… of `tool`'s presets, `item`: their dialog, `title` the
    /// tool's, the names `taken` refused, a new preset's name the first free one.
    fn name_preset(
        &mut self,
        tool: &'static str,
        title: String,
        taken: Vec<String>,
        item: presets::Item,
        ctx: &egui::Context,
    ) {
        let dialog = match item {
            presets::Item::Rename(name) => presets::NameDialog::rename(tool, title, taken, name),
            _ => {
                let name = presets::free_name(&title, 1, &taken, &apertrust_ui::translator(ctx));
                presets::NameDialog::save(tool, title, taken, name)
            }
        };
        self.dialogs.open(presets::Sheet(dialog), None, ctx);
    }

    /// Update or Delete of `tool`'s preset, `item`: its alert first, the answer carried out
    /// by [`App::preset_confirmed`].
    fn ask_preset(&mut self, tool: &'static str, item: presets::Item, ctx: &egui::Context) {
        let (purpose, request, name) = match item {
            presets::Item::Update(name) => (
                alerts::Purpose::UpdatePreset,
                alerts::update_preset_request(ctx, &name),
                name,
            ),
            presets::Item::Delete(name) => (
                alerts::Purpose::DeletePreset,
                alerts::delete_preset_request(ctx, &name),
                name,
            ),
            _ => return,
        };
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        if asked == dialog_host::Ask::Shown {
            self.preset_asked = Some(presets::Confirming::Preset { tool, name });
        }
    }

    /// Default settings, a built-in preset or the person's in `folder`, `item`, applied to
    /// the settings of `tool`, a utility the app holds ([`UtilityTool::apply_preset`]), kept
    /// by the shell as a row's change is, with no history step: a utility edits no photo
    /// (decision 106). The person's preset applied is then the one Update, Rename… and
    /// Delete… act on.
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

    /// What Save as Preset… or Rename… asked as its button was pressed: the tool's values
    /// now, or a utility's settings but those `--conf` gives, written as a preset, or its
    /// preset renamed, which is then the one Update, Rename… and Delete… act on. A file that
    /// cannot be written is logged under `-d settings`.
    pub(crate) fn preset_named(&mut self, asked: presets::Asked) {
        let (tool, name) = match &asked {
            presets::Asked::Save { tool, name, .. } => (*tool, name.clone()),
            presets::Asked::Rename { tool, to, .. } => (*tool, to.clone()),
        };
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let build = apertrust_base::program!().version;
        let done = if let Some(utility) = self.held_utility(tool) {
            let done = match &asked {
                presets::Asked::Save { description, .. } => {
                    let Some(settings) = utility.preset_settings() else {
                        return;
                    };
                    let named = (name.as_str(), description.as_deref());
                    presets::save_settings(&folder, tool, settings, named, build)
                }
                presets::Asked::Rename { from, .. } => {
                    presets::rename_settings(&folder, tool, from, &name)
                }
            };
            utility.presets_written(&folder);
            done
        } else {
            let Some(found) = self.tool(tool) else {
                return;
            };
            match &asked {
                presets::Asked::Save { description, .. } => {
                    let Some(state) = self.mirror.values.tools.iter().find(|s| s.tool == tool)
                    else {
                        return;
                    };
                    let named = (name.as_str(), description.as_deref());
                    presets::save(&folder, found, state, named, build)
                }
                presets::Asked::Rename { from, .. } => presets::rename(&folder, found, from, &name),
            }
        };
        match done {
            Ok(_) => self.shell.presets.choose(tool, &name),
            Err(error) => tracing::warn!(target: "settings", "{tool}'s preset {name}: {error}"),
        }
    }

    /// The alert asked for a preset answered yes: Update writes the tool's values now, or a
    /// utility's settings, over it, Delete removes it, so it is gone from the list at once;
    /// Delete Style… removes the style's file.
    pub(crate) fn preset_confirmed(&mut self, update: bool, ctx: &egui::Context) {
        let (tool, name) = match self.preset_asked.take() {
            Some(presets::Confirming::Preset { tool, name }) => (tool, name),
            Some(presets::Confirming::Style { file }) => return self.delete_style(&file, ctx),
            None => return,
        };
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let build = apertrust_base::program!().version;
        let done = if let Some(utility) = self.held_utility(tool) {
            let done = if update {
                let Some(settings) = utility.preset_settings() else {
                    return;
                };
                presets::update_settings(&folder, tool, settings, &name, build).map(drop)
            } else {
                presets::delete_settings(&folder, tool, &name)
            };
            utility.presets_written(&folder);
            done
        } else {
            let Some(found) = self.tool(tool) else {
                return;
            };
            if update {
                let Some(state) = self.mirror.values.tools.iter().find(|s| s.tool == tool) else {
                    return;
                };
                presets::update(&folder, found, state, &name, build).map(drop)
            } else {
                presets::delete(&folder, found, &name)
            }
        };
        match done {
            Ok(()) if !update => self.shell.presets.forget(tool, &name),
            Ok(()) => {}
            Err(error) => tracing::warn!(target: "settings", "{tool}'s preset {name}: {error}"),
        }
    }
}
