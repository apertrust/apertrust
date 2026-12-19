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
//! folder looked for, then the release looked up and asked about, Open Folder, Get Again or
//! Cancel where the folder is there, Get Photos or Cancel where it is not, `GetSamples` sent
//! on Get Photos or Get Again, a photo of the folder open closed before Get Again's, and its
//! answer opening the folder, unless something else has opened since, or saying why not.
//!
//! The Welcome assistant's Download and Open ([`App::welcome_samples`], decision 155) takes
//! the same steps with no question: where the folder is there it opens, nothing downloaded;
//! else the release looked up is got at once, and the folder opens when the job answers
//! (it does not exist before: the zip is unpacked beside it and the folder renamed into
//! place). A failure is told on the assistant's page, not in an alert.

use std::path::{Path, PathBuf};

use apertrust_engine::session::library::SamplesFailure;
use apertrust_engine::session::{Command, LibraryCommand};
use apertrust_library::samples::{Release, destination};
use eframe::egui;

use crate::opening::{self, Opens};
use crate::{App, alerts, dialog_host, samples};

impl App {
    /// Get Sample Photos…: while they download, the jobs window, brought to the front;
    /// else Apertrust Sample Photos in the Pictures folder looked for on a thread, its
    /// answer taken a later frame ([`App::samples_looked`]). The item rests where the
    /// system names no Pictures folder ([`samples::why_not`]).
    pub(crate) fn get_samples(&mut self, ctx: &egui::Context) {
        self.look_for_samples(false, ctx);
    }

    /// The Welcome assistant's Download and Open: Get Sample Photos… with no question, its
    /// failure told on the assistant's page, the last one's line gone.
    pub(crate) fn welcome_samples(&mut self, ctx: &egui::Context) {
        self.welcome.failed = None;
        self.look_for_samples(true, ctx);
    }

    /// The folder looked for, `assisted` for the assistant's, or the jobs window brought
    /// forward while they download, their failure still told where it was to be.
    fn look_for_samples(&mut self, assisted: bool, ctx: &egui::Context) {
        if self.mirror.jobs.runs(samples::JOB) {
            self.show_jobs(ctx);
            return;
        }
        self.samples.assisted = assisted;
        let Some(pictures) = self.places.pictures.as_deref() else {
            return;
        };
        self.samples.look(destination(pictures), ctx);
    }

    /// Takes the folder's look, but not under a modal dialog, waiting for it to go as the
    /// files opened with the app do: the folder kept where it is there, and the release
    /// `samples.release` names, the build's where it is unset, looked up, its number kept
    /// for its answer ([`App::samples_release`]), which asks. The assistant's opens a folder
    /// there at once, looking nothing up, so it works with no connection. A question the
    /// answer keeps is asked here too, once nothing modal is up ([`App::samples_ask`]).
    pub(crate) fn samples_looked(&mut self, modal: bool, ctx: &egui::Context) {
        if modal {
            return;
        }
        if self.samples.question {
            self.samples.question = self.samples_ask(ctx);
        }
        let Some((folder, there)) = self.samples.looked() else {
            return;
        };
        self.samples.folder = there.then_some(folder);
        if self.samples.assisted && there {
            self.samples_opened(ctx);
        } else {
            self.samples_look_up();
        }
    }

    /// The release `samples.release` names, the build's where it is unset, looked up, its
    /// number and the look's mode kept for its answer.
    fn samples_look_up(&mut self) {
        let release = self.shell.help.samples;
        let command = LibraryCommand::LookUpSamples { release };
        self.samples.release = None;
        let number = self.session.send(Command::Library(command));
        let assisted = self.samples.assisted;
        self.samples.asked = Some(samples::Sent { number, assisted });
    }

    /// Open Folder pressed: the folder there opens as a drop of it would.
    pub(crate) fn samples_opened(&mut self, ctx: &egui::Context) {
        if let Some(folder) = self.samples.folder.take() {
            self.carry_out_opening(Ok(Opens::Folder(folder)), ctx);
        }
    }

    /// Get Again pressed: `GetSamples` sent over the folder there with the release looked up
    /// and named in the question, which asked it ([`App::samples_confirmed`]).
    pub(crate) fn samples_again(&mut self) {
        self.samples.folder = None;
        self.samples_confirmed(true);
    }

    /// Get Photos pressed, or Get Again, `replace`: [`App::get_samples_looked_up`], asked.
    pub(crate) fn samples_confirmed(&mut self, replace: bool) {
        self.get_samples_looked_up(replace, false);
    }

    /// The release the `LookUpSamples` numbered `open` looked up, where it is the one sent
    /// last: kept, and Get Sample Photos… asks about it once no modal dialog or alert is up
    /// ([`App::samples_ask`]), `GetSamples` sent on Get Photos or Get Again
    /// ([`App::samples_confirmed`]); the assistant's sends it at once.
    pub(crate) fn samples_release(&mut self, open: u64, release: Release, ctx: &egui::Context) {
        let Some(asked) = self.samples.asked.filter(|asked| asked.number == open) else {
            return;
        };
        self.samples.asked = None;
        self.samples.release = Some(release);
        if asked.assisted {
            self.get_samples_looked_up(false, true);
        } else {
            // Asked by the next frame's look, which waits for a modal dialog or alert to go,
            // as this answer may come while one is up.
            self.samples.question = true;
            ctx.request_repaint();
        }
    }

    /// The question about the release looked up: where the folder is there already, Open
    /// Folder, Get Again or Cancel, else Get Photos or Cancel, naming its size and the folder.
    /// Returns whether it still waits: another alert went up this frame, after the frame's
    /// look at what is modal, a refused drop's say, so the next frame asks again.
    pub(crate) fn samples_ask(&mut self, ctx: &egui::Context) -> bool {
        let (Some(pictures), Some(release)) = (
            self.places.pictures.as_deref(),
            self.samples.release.as_ref(),
        ) else {
            return false;
        };
        let home = self.places.home.as_deref();
        let (request, purpose, not) = if self.samples.folder.is_some() {
            let request = samples::again_request(ctx, release, pictures, home);
            (request, alerts::Purpose::SamplesAgain, "got again")
        } else {
            let request = samples::request(ctx, release, pictures, home);
            (request, alerts::Purpose::Samples, "got")
        };
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        let waits = asked == dialog_host::Ask::Busy;
        if asked != dialog_host::Ask::Shown && !waits {
            tracing::warn!(target: "control", "samples not {not}: {asked:?}, nothing asked");
        }
        waits
    }

    /// `GetSamples` sent, the release looked up, into the Pictures folder, over the folder
    /// there where `replace`, a photo of it open closed first ([`App::close_sample_photo`]),
    /// its number kept for its answer with whether the assistant's Download and Open
    /// sent it, `assisted` ([`App::samples_answered`]).
    fn get_samples_looked_up(&mut self, replace: bool, assisted: bool) {
        let Some(parent) = self.places.pictures.clone() else {
            return;
        };
        let Some(release) = self.samples.release.take() else {
            return;
        };
        if replace {
            self.close_sample_photo(&destination(&parent));
        }
        self.samples.open_then = self.what_is_open();
        let command = LibraryCommand::GetSamples {
            release,
            parent,
            replace,
        };
        let number = self.send_job(Command::Library(command));
        self.samples.sent = Some(samples::Sent { number, assisted });
    }

    /// The photo open, or opening, where it lies in the sample photos' `folder`, closed
    /// before Get Again's `GetSamples`: the session takes its commands in order, and its
    /// `Close` writes the edit before it returns, so no write of it lands after the job's
    /// moves, and no edit of the session's is written over the files they bring. The
    /// photo last active in its folder, it opens again once the folder does
    /// ([`Remembered`](crate::opening::Remembered)). A photo of any other folder stays.
    fn close_sample_photo(&mut self, folder: &Path) {
        let photo = self.mirror.photo.asked();
        if !photo.is_some_and(|photo| photo.starts_with(folder)) {
            return;
        }
        let session = &self.session;
        opening::close_photo(&mut self.mirror, &mut |command| session.send(command));
    }

    /// What is open: Collections' root, the active folder, open or opening, a folder chosen in
    /// the tree among them, and the photo open or opening.
    fn what_is_open(&self) -> [Option<PathBuf>; 3] {
        let folder = &self.mirror.folder;
        [folder.root(), folder.shown(), self.mirror.photo.asked()]
            .map(|path| path.map(Path::to_owned))
    }

    /// The answer to the `GetSamples` numbered `open`, or the failure of the `LookUpSamples`
    /// numbered `open`, where it is the one sent last: the folder opened as a drop of it
    /// would, unless the person has opened a folder or a photo since it was sent, which
    /// stays, the photos kept; or an alert saying why they were not got; on the Welcome
    /// assistant's page, its line, the assistant staying ([`App::welcome_failed`]).
    pub(crate) fn samples_answered(
        &mut self,
        open: u64,
        got: Result<PathBuf, SamplesFailure>,
        ctx: &egui::Context,
    ) {
        let ours = |sent: &Option<samples::Sent>| sent.is_some_and(|sent| sent.number == open);
        let answered = if ours(&self.samples.asked) {
            self.samples.asked.take()
        } else if ours(&self.samples.sent) {
            self.samples.sent.take()
        } else {
            None
        };
        let Some(samples::Sent { assisted, .. }) = answered else {
            return;
        };
        match got {
            Ok(folder) if self.what_is_open() == self.samples.open_then => {
                self.carry_out_opening(Ok(Opens::Folder(folder)), ctx);
            }
            Ok(folder) => {
                tracing::info!(target: "control", "samples got into {folder:?}, not opened over what opened since");
            }
            Err(failure) if assisted && self.welcome_failed(&failure) => {}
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
