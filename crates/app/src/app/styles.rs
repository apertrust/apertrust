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

//! Styles and the edit copied as the app carries them out (decision 106;
//! [`crate::styles`]): what the Styles tool asks, a style applied, cleared, renamed, copied
//! or deleted, Create a Style…'s dialog and what it asked, and Copy Edit and Apply Edit.

use apertrust_engine::session::Command;
use apertrust_ui::translator;
use eframe::egui;

use crate::mirror::PhotoState;
use crate::{App, alerts, dialog_host, presets, selection, styles};

impl App {
    /// Delete Style…'s alert answered yes: the style in `file` removed from the styles
    /// folder, the tree read again, or the Viewer saying why it could not be.
    pub(crate) fn delete_style(&mut self, file: &str, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        if let Err(error) = styles::delete(&folder, file) {
            tracing::warn!(target: "settings", "style {file}: {error}");
            let name = self
                .listed_style(file)
                .map_or(file.to_owned(), |style| style.name.clone());
            let said = styles::not_changed(&translator(ctx), styles::NOT_DELETED, &name, &error);
            self.status = Some((said, ctx.input(|i| i.time)));
        }
        self.shell.styles.listed = None;
    }

    /// What the Styles tool asked for, `action` (decision 106; `styles::tool`): a style
    /// applied to the active photo as `styles.mode` says, the Viewer saying what of it was
    /// left out; a style applied cleared; Rename Style…'s and Copy to Custom Styles…'s
    /// dialogs, each refusing a name a style holds, built in or the person's; Delete
    /// Style…'s alert; a folder of the tree opened or closed; Find style's text; and the
    /// mode.
    pub(crate) fn styles_asked(&mut self, action: styles::tool::Pressed, ctx: &egui::Context) {
        use styles::tool::Pressed;
        match action {
            // Not while the photo takes no edit yet, opening, or none at all; with
            // several selected, a view-only active photo is skipped by the batch.
            Pressed::Apply(_)
                if self.mirror.selection_pending()
                    || !self.mirror.takes_edits()
                        && !(self.mirror.takes_batches()
                            && selection::batched(&self.mirror).len() > 1) => {}
            Pressed::Clear { .. } if !self.mirror.takes_edits() => {}
            Pressed::Apply(file) => {
                let Some(style) = self.listed_style(&file).cloned() else {
                    return;
                };
                let (mode, applied) = (self.shell.style_mode, &self.mirror.values.styles);
                if let Some(mut command) = styles::tool::apply(&style, mode, applied) {
                    // Every selected photo, as one batch (decision 109).
                    if let Command::ApplyStyle { photos, .. } = &mut command {
                        *photos = selection::batched(&self.mirror);
                    }
                    self.send_edit(command, ctx);
                    if let Some(said) = styles::tool::left_out(&style, &translator(ctx)) {
                        self.status = Some((said, ctx.input(|i| i.time)));
                    }
                }
            }
            Pressed::Clear { name, file } => {
                self.send_edit(styles::tool::clear(&name, &file), ctx);
            }
            Pressed::Rename(ref file) | Pressed::Copy(ref file) => {
                let Some(folder) = self.shell.presets.styles() else {
                    return;
                };
                let Some(name) = self.listed_style(file).map(|style| style.name.clone()) else {
                    return;
                };
                let words = translator(ctx);
                let refused = styles::refused(&folder, &words);
                let file = file.clone();
                let dialog = match action {
                    Pressed::Copy(_) => styles::RenameDialog::copy(name, file, refused, &words),
                    _ => styles::RenameDialog::new(name, file, refused),
                };
                self.dialogs.open(presets::Sheet(dialog), None, ctx);
            }
            Pressed::Delete(file) => {
                let Some(style) = self.listed_style(&file) else {
                    return;
                };
                let request = alerts::delete_request(ctx, &style.name, "style");
                let purpose = alerts::Purpose::DeletePreset;
                let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
                if asked == dialog_host::Ask::Shown {
                    self.preset_asked = Some(presets::Confirming::Style { file });
                }
            }
            Pressed::Toggle(path) => {
                let open = &mut self.shell.styles.open;
                if !open.remove(&path) {
                    open.insert(path);
                }
            }
            Pressed::Find(text) => self.shell.styles.find = text,
            Pressed::Mode(mode) => self.shell.style_mode = mode,
        }
        ctx.request_repaint();
    }

    /// The style the Styles tool lists in `file` ([`styles::tool::Listed::file`]).
    fn listed_style(&self, file: &str) -> Option<&styles::tool::Listed> {
        let mut listed = self.shell.styles.listed.iter().flatten();
        listed.find(|style| style.file() == file)
    }

    /// What Rename Style… asked: the style `from`, in `file`, named `to`, the tree read
    /// again, or the Viewer saying why it could not be.
    pub(crate) fn rename_style(
        &mut self,
        (from, file): (&str, &str),
        to: &str,
        ctx: &egui::Context,
    ) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        if let Err(error) = styles::rename(&folder, file, to) {
            tracing::warn!(target: "settings", "style {from}: {error}");
            let said = styles::not_changed(&translator(ctx), styles::NOT_RENAMED, from, &error);
            self.status = Some((said, ctx.input(|i| i.time)));
        }
        self.shell.styles.listed = None;
    }

    /// What Copy to Custom Styles… asked: the built-in style shown as `from`, in `file`,
    /// `builtin:<id>`, written into the styles folder as `to`, the tree read again, or the
    /// Viewer saying why it could not be.
    pub(crate) fn copy_style(&mut self, (from, file): (&str, &str), to: &str, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        let Some(id) = file.strip_prefix(styles::tool::BUILT_IN_FILE) else {
            return;
        };
        let build = apertrust_base::program!().version;
        if let Err(error) = styles::copy(&folder, id, to, build) {
            tracing::warn!(target: "settings", "style {to}: {error}");
            let said = styles::not_changed(&translator(ctx), styles::NOT_COPIED, from, &error);
            self.status = Some((said, ctx.input(|i| i.time)));
        }
        self.shell.styles.listed = None;
    }

    /// Create a Style… and Save Edit as Style… (decision 106; `styles`): their dialog,
    /// over the tools the active photo's edit touches, refusing the styles' names.
    pub(crate) fn style_dialog(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        let words = translator(ctx);
        let lines = styles::lines(self.mirror.tools(), &self.mirror.values.tools, &words);
        let dialog = styles::StyleDialog::new(styles::refused(&folder, &words), lines);
        self.dialogs.open(presets::Sheet(dialog), None, ctx);
    }

    /// What Create a Style… asked as Create was pressed: the tools checked written as a
    /// style with their values now, and the Viewer saying so, or why it could not be,
    /// which is logged under `-d settings` too. No history step: no photo changes.
    pub(crate) fn create_style(&mut self, asked: styles::Asked, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        let build = apertrust_base::program!().version;
        let (tools, states) = (self.mirror.tools(), &self.mirror.values.tools);
        let done = styles::create(&folder, tools, states, &asked, build);
        self.shell.styles.listed = None;
        if let Err(error) = &done {
            tracing::warn!(target: "settings", "style {}: {error}", asked.name);
        }
        let said = styles::said(&translator(ctx), &asked.name, done.as_ref().err());
        self.status = Some((said, ctx.input(|i| i.time)));
    }

    /// Copy Edit (decision 106; `styles::Copied`): the active photo's edit, its tools safe
    /// to copy, kept for the run in place of any copied before, and the Viewer saying "Edit
    /// copied: 5 tools". No history step, nothing written.
    pub(crate) fn copy_edit(&mut self, ctx: &egui::Context) {
        let PhotoState::Open(photo) = &self.mirror.photo else {
            return;
        };
        if !styles::can_copy(&self.mirror, self.session.values_due()) {
            return;
        }
        let copied =
            styles::Copied::new(&photo.path, self.mirror.tools(), &self.mirror.values.tools);
        self.status = Some((copied.said(&translator(ctx)), ctx.input(|i| i.time)));
        self.shell.copied = Some(copied);
    }

    /// Apply Edit (decisions 106 and 109): the edit copied applied in Append mode, to the
    /// active photo, or with several selected to every one of them as one batch, which
    /// skips and names a photo that cannot take it.
    pub(crate) fn apply_copied(&mut self, ctx: &egui::Context) {
        let copied = self.shell.copied.as_ref();
        let Some(copied) = copied.filter(|copied| styles::can_apply(Some(copied), &self.mirror))
        else {
            return;
        };
        let command = Command::ApplyEdit {
            from: copied.from.clone(),
            tools: copied.tools.clone(),
            photos: selection::batched(&self.mirror),
        };
        self.send_edit(command, ctx);
    }
}
