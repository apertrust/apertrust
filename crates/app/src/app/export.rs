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

//! The Export tool's and File › Export Again's exports as the app sends them (decision
//! 56; `docs/gui.md`, The Export tool): the tool's asks, the overwrite question asked first
//! where On conflict calls for it and the export held through it, the export job sent, the
//! preview asked for while the tool shows, and what the tool is told each frame. The tool
//! itself is [`crate::export`]'s.

use std::path::Path;

use apertrust_engine::session::{Command, Places};
use apertrust_engine::sidecar::{self, Reason};
use eframe::egui;

use crate::format::file_name;
use crate::mirror::{Mirror, PhotoState};
use crate::{App, alerts, dialog_host, dialogs, export, export_again, selection};

impl App {
    /// Takes what the Export tool asked of the app: the settings it changed, kept by the
    /// shell, and the export itself when Export was pressed, of the settings the shell holds,
    /// which are the tool's. The photo's edit is the session's to take as the command is
    /// handled (D12). Export pressed with On conflict replacing files asks first
    /// ([`export::Press::Confirm`]), as Export Again does: the export of the photo open
    /// then is held, and a yes sends that one, whatever photo is open when it comes
    /// ([`App::alert_answered`]). Nothing closes: the tool stays as it was, and the jobs window shows the export. Not
    /// while the app is quitting, as Export Again: a job started now would be uncounted by
    /// the quit alert's yes.
    pub(crate) fn export(&mut self, asked: export::Asked, ctx: &egui::Context) {
        // The tool's settings as they stand, its setting rows' changes routed to it
        // included.
        if asked.changed {
            self.shell.kept_export = self.export.tool.values().clone();
        }
        // The folder dialog opens a later frame, once the disk has said where
        // ([`App::finish_frame`]).
        if asked.choose_folder {
            let (path, home) = (
                self.export.tool.values().path.clone(),
                self.export.tool.home(),
            );
            self.export
                .folder
                .start(path, home.map(Path::to_owned), ctx);
        }
        if !asked.pressed {
            return;
        }
        if self.quitting() {
            tracing::warn!(target: "gpu", "export dropped: the app is quitting");
            return;
        }
        // Decided from the settings the export takes, the frame's changes in, so a change
        // to Overwrite in the frame Export was pressed in asks too.
        match export::press(&self.shell.kept_export) {
            export::Press::Start => {
                self.send_export();
                self.export.tool.note_started(ctx.input(|i| i.time));
            }
            export::Press::Confirm => self.ask_export(ctx, true),
        }
    }

    /// Takes the folder dialog's answer where it is the Export tool's folder button's: the
    /// export's path becomes the folder chosen and the file part kept, kept by the shell as
    /// a path typed is, so the preview, the Summary and the warnings follow. Returns any
    /// other answer, for Open… and the rest.
    pub(crate) fn export_destination(
        &mut self,
        chosen: dialogs::Chosen,
    ) -> Option<dialogs::Chosen> {
        let dialogs::Pick::Destination(file) = &chosen.pick else {
            return Some(chosen);
        };
        if let Some(folder) = chosen.paths.first()
            && self.export.tool.choose_folder(folder, file)
        {
            self.shell.kept_export = self.export.tool.values().clone();
        }
        None
    }

    /// Whether the app is quitting, or waits for an alert's answer to quit: no export
    /// starts then.
    fn quitting(&self) -> bool {
        self.quit.quitting() || self.quit_held
    }

    /// Asks the overwrite question, answered on a later frame ([`App::alert_answered`]),
    /// unless the setting says not to, when the export goes ahead as a yes would send it
    /// ([`App::overwrite_confirmed`]). Returns whether the question was settled, asked or
    /// skipped; if not, no export starts.
    pub(crate) fn ask_overwrite(&mut self, ctx: &egui::Context) -> bool {
        if !self.shell.overwrite.asks() {
            self.overwrite_confirmed(ctx);
            return true;
        }
        let request = alerts::overwrite_request(ctx, self.shell.overwrite.held());
        let purpose = alerts::Purpose::Overwrite;
        let shown = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        let why = match shown {
            dialog_host::Ask::Shown => return true,
            dialog_host::Ask::Busy => "another alert is up",
            dialog_host::Ask::Failed => "the alert could not be shown",
            dialog_host::Ask::NoAlerts => "this platform shows no alerts",
        };
        tracing::warn!(target: "gpu", "export not started: {why}");
        false
    }

    /// File › Export Again: darktable's export with the settings as last kept, for the
    /// photo open, with the tool left as it is. With On conflict Overwrite it asks the overwrite
    /// question first, unless the setting says not to ([`export::asks_before`],
    /// [`App::ask_overwrite`]); any other On conflict exports at once. Not while the app
    /// is quitting: a job started now would be uncounted by the quit alert's yes.
    pub(crate) fn export_again(&mut self, ctx: &egui::Context) {
        self.ask_export(ctx, false);
    }

    /// The places an export's variables read, `$(FOLDER.OPEN)` the folder the Browser shows.
    pub(crate) fn export_places(&self) -> Places {
        Places {
            open_folder: self.mirror.folder.shown().map(Path::to_owned),
            ..self.places.clone()
        }
    }

    /// Exports the selected photos, else the photo open ([`selection::exported`]), with the
    /// settings as they stand, asking the overwrite question first where On conflict calls
    /// for it and holding the export through it: File › Export Again's, or the Export
    /// tool's (`tool`), which then says it started once the export is sent. A photo open
    /// for viewing only is left out, as the tool leaves it out; with none left, nothing.
    fn ask_export(&mut self, ctx: &egui::Context, tool: bool) {
        let photos = selection::exported(&self.mirror).photos;
        if photos.is_empty() {
            return;
        }
        if self.quitting() {
            tracing::warn!(target: "gpu", "export again dropped: the app is quitting");
            return;
        }
        let command = export_again::export(photos, &self.shell.kept_export, &self.export_places());
        if !export::asks_before(self.shell.kept_export.on_conflict) {
            self.send_job(command);
            return;
        }
        if tool {
            self.again.hold_for_tool(command);
        } else {
            self.again.hold(command);
        }
        if !self.ask_overwrite(ctx) {
            self.again.declined();
        }
    }

    /// Sends a command that starts a user's job, an export or the sample photos' download,
    /// which the jobs window follows by its events, and quitting waits for until it is
    /// added.
    pub(crate) fn send_job(&mut self, command: Command) -> u64 {
        let number = self.session.send(command);
        self.mirror.jobs.starting(number);
        number
    }

    /// Sends the export of the selected photos, else the photo open, with the settings the
    /// shell holds.
    fn send_export(&mut self) {
        let photos = selection::exported(&self.mirror).photos;
        if photos.is_empty() {
            return;
        }
        let command = export_again::export(photos, &self.shell.kept_export, &self.export_places());
        self.send_job(command);
    }

    /// Asks the session for a preview of the photo open and the settings the shell holds
    /// while the Export tool is `shown`, open in the Photos tab, and again as either
    /// changes ([`export::Previews`]). A first preview for a photo, or after the tool was out
    /// of view, drops the answers to earlier ones and the answer held: they are for another
    /// photo or showing. With no photo open there is nothing to say of one, so the answer
    /// held goes too.
    pub(crate) fn preview_export(&mut self, shown: bool) {
        let photo = match &self.mirror.photo {
            PhotoState::Open(photo) => Some(photo.path.as_path()),
            _ => None,
        };
        if photo.is_none() {
            self.export.tool.forget();
        }
        let generation = self.mirror.preview_generation();
        let ask = self
            .export
            .previews
            .next(photo, shown, &self.shell.kept_export, generation);
        let (export::Ask::Changed(path, values) | export::Ask::Fresh(path, values)) = &ask else {
            return;
        };
        let number =
            self.session
                .send(export::preview_command(path, values, &self.export_places()));
        self.export.tool.sent(number);
        if matches!(ask, export::Ask::Fresh(..)) {
            self.mirror.previews_from(number);
            self.export.tool.forget();
        }
    }

    /// The overwrite question is settled in favour of exporting, by a yes or by the setting:
    /// the export held when it was asked, Export Again's or the Export tool's, of the photo
    /// that was open then, goes to the session; the tool stays as it is.
    pub(crate) fn overwrite_confirmed(&mut self, ctx: &egui::Context) {
        if let Some((command, tool)) = self.again.confirmed_by() {
            // The photo may have turned view-only while the question was open: it is taken
            // out, and with no other photo nothing is sent, nothing noted, and the hold is
            // gone.
            let Some(command) = export_again::without(command, self.view_only_photo()) else {
                return;
            };
            self.send_job(command);
            // The tool says it started now, not when the question was asked: a no says
            // nothing, and a second press waits half a second from the yes.
            if tool {
                self.export.tool.note_started(ctx.input(|i| i.time));
            }
        }
    }

    /// The path of the photo open, if an export leaves it out, open for viewing only
    /// ([`selection::exports`]).
    fn view_only_photo(&self) -> Option<&Path> {
        match &self.mirror.photo {
            PhotoState::Open(photo) if !selection::exports(photo) => Some(photo.path.as_path()),
            _ => None,
        }
    }

    /// What the Export tool is told each frame: its groups as the shell keeps them, the
    /// photo it acts on, and how the user's exports stand.
    pub(crate) fn export_shown(&self) -> export::Shown {
        let photo = match &self.mirror.photo {
            PhotoState::Open(photo) => {
                let name = file_name(&photo.path);
                // A photo on a camera card exports as any other (decision 85).
                match photo.view_only.as_ref().map(|view_only| &view_only.reason) {
                    None | Some(Reason::Card(_)) => export::Photo::Ready { name },
                    Some(Reason::Newer(_)) => export::Photo::ViewOnly {
                        name,
                        why: export::Why::Newer,
                    },
                    Some(Reason::Unreadable(_)) => {
                        let file = file_name(&sidecar::path_for(&photo.path));
                        let why = export::Why::Unreadable { file };
                        export::Photo::ViewOnly { name, why }
                    }
                }
            }
            _ => export::Photo::None,
        };
        export::Shown {
            summary: self
                .shell
                .group_open_or(export::ID, export::SUMMARY, export::SUMMARY_OPEN),
            photo,
            others: export_others(&self.mirror),
            jobs: export::Jobs {
                failed: self.mirror.jobs.failed_export(),
            },
        }
    }
}

/// The selected photos an export takes or leaves out besides the photo open
/// ([`selection::exported`]), which the Export tool counts: none with one selected.
fn export_others(mirror: &Mirror) -> export::Others {
    let exported = selection::exported(mirror);
    let open = match &mirror.photo {
        PhotoState::Open(photo) => Some(photo),
        _ => None,
    };
    // The tool counts the photo open itself where the export takes it, and leaves it out
    // where it is open for viewing only: the rest are the others. One the export passes
    // over, the listing lacking it, it neither counts nor checks (`skips_open`).
    let ready = open.is_some_and(|open| selection::exports(open));
    let pending = mirror.selection_pending();
    let taken = open.is_some_and(|open| exported.photos.contains(&open.path));
    let skips_open = !pending && ready && !taken;
    export::Others {
        taken: (exported.photos.len()).saturating_sub(usize::from(taken)),
        left_out: (exported.left_out).saturating_sub(usize::from(exported.open_left_out)),
        pending,
        skips_open,
    }
}
