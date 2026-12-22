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

//! Update and Restart between the click and the restart (decision 149):
//!
//! - **The download** is the session's job, `DownloadUpdate`, with its progress and Cancel
//!   in the jobs window, as Get Sample Photos…'s is; its number is kept ([`Installing::sent`])
//!   and, while it runs, a second click brings the jobs window to the front ([`JOB`]).
//! - **The macOS app's install** runs on a thread of its own, never the interface's, once
//!   the package is downloaded ([`Installing::downloaded`]): unpacked, checked and swapped
//!   in by [`install::install`]. A later frame takes its end ([`Installing::looked`]). The
//!   Windows installer's needs no step here: its installer runs once the app has quit.
//! - **Its end** is the restart, through the app's own quit path, its helper finishing the
//!   update, or an alert that says why the update was not installed ([`Ended`]). Where that
//!   quit is declined, the app runs on as it was: a later check's alert tells the version
//!   ready, with Restart (`update::installed_request`), which downloads nothing again but
//!   restarts, its helper finishing the update ([`Installing::installed`]), and whatever else ends the run starts the helper that
//!   finishes the update, opening nothing.
//!
//! The app's side is `App::install_update` and the steps after it (`app/updates.rs`).

use std::sync::mpsc::{self, Receiver, TryRecvError};

use apertrust_base::update::Update;
use eframe::egui;

use super::Target;
use super::install;

/// The install's answer, from its thread: done, or why not.
type Answer = Receiver<Result<(), String>>;

/// The kind of the session's job that downloads an update.
pub const JOB: &str = "update";

/// How an Update and Restart ended, told once no modal dialog is up.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// The update `version` is ready for `target`: in place of the macOS app's bundle, or the
    /// Windows installer downloaded. The app quits and the helper finishes it and opens it.
    Ready { target: Target, version: String },
    /// The update `version` was not installed, and why, the running app as it was.
    Failed { version: String, reason: String },
}

/// Update and Restart between the click and the restart.
#[derive(Default)]
pub struct Installing {
    /// The `DownloadUpdate` sent: its number, and the update and the install it is for.
    sent: Option<(u64, Update, Target)>,
    /// The macOS app's install under way on its thread, with the update and the install it
    /// is for.
    running: Option<(Answer, Update, Target)>,
    /// The end taken, waiting for no modal dialog to be up to be acted on.
    pub(crate) ended: Option<Ended>,
    /// Whether an update is ready, this run's app the old one: another is never installed
    /// over it, its old bundle the one this process runs from, or its installer waiting to
    /// run.
    pub(crate) installed: bool,
}

impl Installing {
    /// The `DownloadUpdate` numbered `number` sent, for `update` to update `target`.
    pub fn sent(&mut self, number: u64, update: Update, target: Target) {
        self.sent = Some((number, update, target));
    }

    /// The answer to the `DownloadUpdate` numbered `open`, where it is the one sent last:
    /// the package downloaded, ready for the Windows installer, for the macOS app installed
    /// on a thread of its own, `ctx` asked for a frame once it has ended; or why it was not
    /// downloaded.
    pub fn downloaded(
        &mut self,
        open: u64,
        result: Result<std::path::PathBuf, String>,
        ctx: &egui::Context,
    ) {
        if self
            .sent
            .as_ref()
            .is_none_or(|(number, ..)| *number != open)
        {
            return;
        }
        let Some((_, update, target)) = self.sent.take() else {
            return;
        };
        if let Err(reason) = result {
            let version = update.version;
            self.ended = Some(Ended::Failed { version, reason });
            return;
        }
        let Target::Bundle(bundle) = &target else {
            let version = update.version;
            self.ended = Some(Ended::Ready { target, version });
            return;
        };
        let (answer, running) = mpsc::channel();
        let (installed, ctx) = (bundle.clone(), ctx.clone());
        let started = std::thread::Builder::new()
            .name("update install".into())
            .spawn(move || {
                let result = install::install(&installed).map_err(|error| error.to_string());
                let _ = answer.send(result);
                ctx.request_repaint();
            });
        match started {
            Ok(_) => self.running = Some((running, update, target)),
            Err(error) => {
                let (version, reason) = (update.version, error.to_string());
                self.ended = Some(Ended::Failed { version, reason });
            }
        }
    }

    /// Whether an install is under way, or its end waits to be taken.
    pub fn installing(&self) -> bool {
        self.running.is_some() || self.ended.is_some()
    }

    /// Keeps the install's end once its thread has given it, and says whether one waits.
    pub fn looked(&mut self) -> bool {
        if let Some((running, ..)) = &self.running {
            let result = match running.try_recv() {
                Err(TryRecvError::Empty) => return self.ended.is_some(),
                Ok(result) => result,
                Err(TryRecvError::Disconnected) => Err("the install stopped".to_owned()),
            };
            if let Some((_, update, target)) = self.running.take() {
                self.ended = Some(match result {
                    Ok(()) => Ended::Ready {
                        target,
                        version: update.version,
                    },
                    Err(reason) => Ended::Failed {
                        version: update.version,
                        reason,
                    },
                });
            }
        }
        self.ended.is_some()
    }

    /// Waits until the install under way has ended and its thread has asked for its frame,
    /// so the next frame takes it.
    #[cfg(all(test, unix))]
    pub fn wait(&mut self) {
        if let Some((running, update, target)) = self.running.take() {
            let (answer, again) = mpsc::channel();
            if let Ok(result) = running.recv() {
                let _ = answer.send(result);
            }
            // The thread's end, its sender dropped, comes after its ask.
            let _ = running.recv();
            self.running = Some((again, update, target));
        }
    }
}
