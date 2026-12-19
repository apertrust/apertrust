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

//! Help › Get Sample Photos… (decision 129; `docs/gui.md`, Help; `docs/library.md`, The
//! sample photos): Apertrust Sample Photos in the Pictures folder opened in folder mode,
//! got first where it is not there.
//!
//! - **Whether the folder is there** is asked of the disk on a thread of its own, never the
//!   interface's, as drops are ([`Samples::look`]); a later frame takes the answer.
//! - **Its release is looked up first,** the build's or the one `samples.release` names,
//!   by `LookUpSamples`, kept by its number ([`Samples::asked`]); its answer asks, naming
//!   the zip's size and the folder: Get Photos and Cancel ([`request`]). A lookup that
//!   fails, offline say, says why in an alert instead ([`failed_request`]), nothing asked.
//! - **There already,** the answer asks ([`again_request`]) with the size too: Open Folder
//!   opens it as a drop of it would, nothing downloaded; Get Again gets the release over
//!   the folder, so the edits made to the photos are replaced; Cancel does nothing.
//! - **Get Photos** sends `GetSamples` with the release looked up ([`Samples::release`]),
//!   whose job shows its progress and Cancel in the jobs window; its answer, kept by its
//!   number ([`Samples::sent`]), opens the folder as a drop of it would, or says why not in
//!   an alert ([`failed_request`]); a cancel says nothing.
//! - **While they download,** the item brings the jobs window to the front, asking nothing
//!   and sending nothing, so one download runs at a time ([`JOB`]).
//! - **Where the platform shows no alert,** or the system names no Pictures folder, the item
//!   is drawn disabled, saying why ([`why_not`]).
//! - **The Welcome assistant's Download and Open** takes the same steps with no question
//!   ([`Samples::assisted`], kept with each command, [`Sent`]; decision 155): the folder
//!   there is opened and nothing downloaded, else the release is looked up and got at once,
//!   and a failure is told on its page, not in an alert.
//!
//! The app's side is `App::get_samples` and the steps after it (`app/samples.rs`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use apertrust_engine::session::library::SamplesFailure;
use apertrust_library::samples::{self, Release};
use apertrust_ui::alert::{Request, Role};
use apertrust_ui::i18n::Args;
use apertrust_ui::{tr, translator};
use eframe::egui;
use eframe::egui::os::OperatingSystem;

use crate::dialog_host;
use crate::format::{self, home_relative};

/// The message that says Get Sample Photos… asks first and cannot ask here yet.
pub const NO_ALERT: &str = "samples-no-alert";
/// The message that says the system names no Pictures folder for the sample photos.
pub const NO_PICTURES: &str = "samples-no-pictures";
/// The kind of the session's job that gets the sample photos.
pub const JOB: &str = "samples";

/// Why Get Sample Photos… cannot run on `os` with the Pictures folder `pictures`: it asks
/// first, which needs the platform's alert, and needs a Pictures folder to put them in.
pub fn why_not(os: OperatingSystem, pictures: Option<&Path>) -> Option<&'static str> {
    if !dialog_host::platform::shows_alerts(os) {
        Some(NO_ALERT)
    } else {
        why_no_folder(pictures)
    }
}

/// Why the sample photos have nowhere to go with the Pictures folder `pictures`: the
/// Welcome assistant asks nothing, so it needs no alert, only a folder to put them in.
pub fn why_no_folder(pictures: Option<&Path>) -> Option<&'static str> {
    pictures.is_none().then_some(NO_PICTURES)
}

/// Get Sample Photos… between the item and its end.
#[derive(Default)]
pub struct Samples {
    /// The folder's look under way: the folder, and whether it is there, once asked.
    looking: Option<Receiver<(PathBuf, bool)>>,
    /// The `LookUpSamples` sent, whose answer asks or says why not.
    pub asked: Option<Sent>,
    /// The release looked up, which Get Photos gets.
    pub release: Option<Release>,
    /// Whether the question about the release looked up waits to be asked, once no modal
    /// dialog or alert is up.
    pub question: bool,
    /// The folder there already, until its question is answered, as the last look found it.
    pub folder: Option<PathBuf>,
    /// The `GetSamples` sent, whose answer opens the folder or says why not.
    pub sent: Option<Sent>,
    /// What was open as the `GetSamples` was sent, Collections' root, the active folder and
    /// the photo: its answer opens the sample photos' folder only over the same, never over
    /// what the person has opened since.
    pub open_then: [Option<PathBuf>; 3],
    /// Whether the folder's look under way is the Welcome assistant's Download and Open's,
    /// kept by the commands it leads to.
    pub assisted: bool,
}

/// A command of Get Sample Photos… sent: its number, which its answer names, and whether
/// the Welcome assistant's Download and Open sent it, whose click is the person's answer, so
/// no question is asked, and whose failure is told on its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent {
    pub number: u64,
    pub assisted: bool,
}

impl Samples {
    /// Asks whether `folder` is there on a thread of its own, in place of a look under way;
    /// `ctx` is asked for a frame once it has been.
    pub fn look(&mut self, folder: PathBuf, ctx: &egui::Context) {
        let (answer, looking) = mpsc::channel();
        let ctx = ctx.clone();
        let looked = std::thread::Builder::new()
            .name("samples look".into())
            .spawn(move || {
                let there = folder.is_dir();
                let _ = answer.send((folder, there));
                ctx.request_repaint();
            });
        match looked {
            Ok(_) => self.looking = Some(looking),
            Err(e) => tracing::warn!(target: "control", "samples not looked for: no thread: {e}"),
        }
    }

    /// The folder looked for and whether it is there, once the disk has said; nothing while
    /// it has not, nor with no look.
    pub fn looked(&mut self) -> Option<(PathBuf, bool)> {
        match self.looking.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => None,
            Ok(looked) => {
                self.looking = None;
                Some(looked)
            }
            Err(TryRecvError::Disconnected) => {
                self.looking = None;
                None
            }
        }
    }

    /// Waits until the look under way has answered and its thread has asked for its frame,
    /// so the next frame takes it.
    #[cfg(test)]
    pub fn wait(&mut self) {
        if let Some(looking) = self.looking.take() {
            let (answer, again) = mpsc::channel();
            if let Ok(looked) = looking.recv() {
                let _ = answer.send(looked);
            }
            // The thread's end, its sender dropped, comes after its ask.
            let _ = looking.recv();
            self.looking = Some(again);
        }
    }
}

/// "Get the sample photos?", naming the size of `release`, as looked up, and the folder
/// they go to in `pictures`, shown under `home` as `~/…`: Get Photos, the default, and
/// Cancel, its answers index 0 and 1.
pub fn request(
    ctx: &egui::Context,
    release: &Release,
    pictures: &Path,
    home: Option<&Path>,
) -> Request {
    let words = translator(ctx);
    let mut args = Args::new();
    args.set(
        "folder",
        home_relative(&samples::destination(pictures), home),
    );
    args.set("size", format::size(release.size, &words));
    let message = words.text_with("alert-samples-message", Some(&args));
    Request::new(tr(ctx, "alert-samples-title"), message)
        .button(tr(ctx, "alert-samples-button"), Role::Default)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
}

/// "Get the sample photos again?", where they are already in the folder under `pictures`,
/// naming the size of `release`, as looked up: Open Folder, the default, Get Again and
/// Cancel, its answers index 0, 1 and 2.
pub fn again_request(
    ctx: &egui::Context,
    release: &Release,
    pictures: &Path,
    home: Option<&Path>,
) -> Request {
    let words = translator(ctx);
    let mut args = Args::new();
    args.set(
        "folder",
        home_relative(&samples::destination(pictures), home),
    );
    args.set("size", format::size(release.size, &words));
    let message = words.text_with("alert-samples-again-message", Some(&args));
    Request::new(tr(ctx, "alert-samples-again-title"), message)
        .button(tr(ctx, "alert-samples-again-open"), Role::Default)
        .button(tr(ctx, "alert-samples-again-button"), Role::Destructive)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
}

/// "Can't get the sample photos", saying why, `failure`, with one button, which Return and
/// Escape both press.
pub fn failed_request(ctx: &egui::Context, failure: &SamplesFailure) -> Request {
    let words = translator(ctx);
    let mut args = Args::new();
    let id = match failure {
        SamplesFailure::Connection => "alert-samples-failed-connection",
        SamplesFailure::Status { status } => {
            args.set("status", *status);
            "alert-samples-failed-server"
        }
        SamplesFailure::Damaged => "alert-samples-failed-damaged",
        SamplesFailure::Release { number } => {
            args.set("release", *number);
            "alert-samples-failed-release"
        }
        SamplesFailure::File { path, reason } => {
            args.set("path", path.display().to_string());
            args.set("reason", reason.as_str());
            "alert-samples-failed-file"
        }
    };
    let message = words.text_with(id, Some(&args));
    Request::new(tr(ctx, "alert-samples-failed-title"), message)
        .button(tr(ctx, "alert-samples-failed-button"), Role::Cancel)
}
