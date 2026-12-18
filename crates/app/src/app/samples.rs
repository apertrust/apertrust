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
//! folder looked for, where it is not there the release looked up and then asked first,
//! `GetSamples` sent on Get Photos, and its answer opening the folder or saying why not.

use std::path::PathBuf;

use apertrust_engine::session::library::SamplesFailure;
use apertrust_engine::session::{Command, LibraryCommand};
use apertrust_library::samples::{Release, destination};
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
    /// files opened with the app do: there, it opens as a drop of it would; else the release
    /// `samples.release` names, the build's where it is unset, is looked up, its number kept
    /// for its answer ([`App::samples_release`]).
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
        let release = self.shell.help.samples;
        let command = LibraryCommand::LookUpSamples { release };
        self.samples.release = None;
        self.samples.asked = Some(self.session.send(Command::Library(command)));
    }

    /// The release the `LookUpSamples` numbered `open` looked up, where it is the one sent
    /// last: kept, and Get Sample Photos… asks first, naming its size and the folder,
    /// `GetSamples` sent on Get Photos ([`App::samples_confirmed`]).
    pub(crate) fn samples_release(&mut self, open: u64, release: Release, ctx: &egui::Context) {
        if self.samples.asked != Some(open) {
            return;
        }
        self.samples.asked = None;
        let Some(pictures) = self.places.pictures.as_deref() else {
            return;
        };
        let home = self.places.home.as_deref();
        let request = samples::request(ctx, &release, pictures, home);
        self.samples.release = Some(release);
        let purpose = alerts::Purpose::Samples;
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        if asked != dialog_host::Ask::Shown {
            tracing::warn!(target: "control", "samples not got: {asked:?}, nothing asked");
        }
    }

    /// Get Photos pressed: `GetSamples` sent, the release looked up, into the Pictures
    /// folder, its number kept for its answer ([`App::samples_answered`]).
    pub(crate) fn samples_confirmed(&mut self) {
        let Some(parent) = self.places.pictures.clone() else {
            return;
        };
        let Some(release) = self.samples.release.take() else {
            return;
        };
        let command = LibraryCommand::GetSamples { release, parent };
        self.samples.sent = Some(self.send_job(Command::Library(command)));
    }

    /// The answer to the `GetSamples` numbered `open`, or the failure of the `LookUpSamples`
    /// numbered `open`, where it is the one sent last: the folder opened as a drop of it
    /// would, or an alert saying why they were not got.
    pub(crate) fn samples_answered(
        &mut self,
        open: u64,
        got: Result<PathBuf, SamplesFailure>,
        ctx: &egui::Context,
    ) {
        if self.samples.asked == Some(open) {
            self.samples.asked = None;
        } else if self.samples.sent == Some(open) {
            self.samples.sent = None;
        } else {
            return;
        }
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
