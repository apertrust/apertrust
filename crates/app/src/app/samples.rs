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

//! Help › Get Sample Photos… as the app runs it ([`crate::samples`]; decision 129): the
//! folder looked for, asked first where it is not there, `GetSamples` sent on Get Photos,
//! and its answer opening the folder or saying why not.

use std::path::PathBuf;

use apertrust_engine::session::library::SamplesFailure;
use apertrust_engine::session::{Command, LibraryCommand};
use apertrust_library::samples::destination;
use eframe::egui;

use crate::opening::Opens;
use crate::{App, alerts, dialog_host, samples};

impl App {
    /// Get Sample Photos…: while they download, the jobs window, brought to the front;
    /// else Apertrust Sample Photos in the Pictures folder looked for on a thread, its
    /// answer taken a later frame ([`App::samples_looked`]). The item rests where the
    /// system names no Pictures folder ([`samples::why_not`]).
    pub(crate) fn get_samples(&mut self, ctx: &egui::Context) {
        if self.mirror.jobs.runs(samples::JOB) {
            self.show_jobs(ctx);
            return;
        }
        let Some(pictures) = self.places.pictures.as_deref() else {
            return;
        };
        self.samples.look(destination(pictures), ctx);
    }

    /// Takes the folder's look, but not under a modal dialog, waiting for it to go as the
    /// files opened with the app do: there, it opens as a drop of it would; else Get Sample
    /// Photos… asks first, naming the size and the folder, `GetSamples` sent on Get Photos
    /// ([`App::samples_confirmed`]).
    pub(crate) fn samples_looked(&mut self, modal: bool, ctx: &egui::Context) {
        if modal {
            return;
        }
        let Some((folder, there)) = self.samples.looked() else {
            return;
        };
        if there {
            self.carry_out_opening(Ok(Opens::Folder(folder)), ctx);
            return;
        }
        let Some(pictures) = self.places.pictures.as_deref() else {
            return;
        };
        let setting = self.shell.help.samples;
        let request = samples::request(ctx, setting, pictures, self.places.home.as_deref());
        let purpose = alerts::Purpose::Samples;
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        if asked != dialog_host::Ask::Shown {
            tracing::warn!(target: "control", "samples not got: {asked:?}, nothing asked");
        }
    }

    /// Get Photos pressed: `GetSamples` sent, the release `samples.release` names, into the
    /// Pictures folder, its number kept for its answer ([`App::samples_answered`]).
    pub(crate) fn samples_confirmed(&mut self) {
        let Some(parent) = self.places.pictures.clone() else {
            return;
        };
        let release = self.shell.help.samples;
        let command = LibraryCommand::GetSamples { release, parent };
        self.samples.sent = Some(self.send_job(Command::Library(command)));
    }

    /// The answer to the `GetSamples` numbered `open`, where it is the one sent last: the
    /// folder opened as a drop of it would, or an alert saying why it was not got.
    pub(crate) fn samples_answered(
        &mut self,
        open: u64,
        got: Result<PathBuf, SamplesFailure>,
        ctx: &egui::Context,
    ) {
        if self.samples.sent != Some(open) {
            return;
        }
        self.samples.sent = None;
        match got {
            Ok(folder) => self.carry_out_opening(Ok(Opens::Folder(folder)), ctx),
            Err(failure) => {
                let request = samples::failed_request(ctx, &failure);
                let purpose = alerts::Purpose::SamplesFailed;
                let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
                if asked != dialog_host::Ask::Shown {
                    tracing::warn!(target: "control", "samples failed: {failure:?}, not shown: {asked:?}");
                }
            }
        }
    }
}
