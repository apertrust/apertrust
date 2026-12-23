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

//! Help › Check for Updates… and the automatic check as the app runs them
//! ([`crate::update`]; decision 149): the check started on a thread, its answer taken a
//! later frame once no modal dialog is up, and told in an alert; a button of a newer
//! version's alert opens its link in the browser, or Later hides the Toolbar's Update
//! button. The automatic check, while `updates.check` is on, starts when it is due
//! ([`crate::update::schedule::Schedule`]) and only sets that button.
//!
//! Update and Restart ([`crate::update::installing`]) sends the package's download as the
//! session's job, and once downloaded quits through the app's own quit path, which saves
//! every edit, its restart the helper that finishes the update and opens the app: on the
//! macOS app, the package installed on a thread first and the helper deleting the old bundle
//! ([`crate::update::helper`]); on the Windows installer, the helper running the installer
//! ([`crate::update::installer`]). A failure is told in an alert.

use std::time::Instant;

use std::path::PathBuf;

use apertrust_base::update::Update;
use apertrust_engine::session::Command;
use apertrust_ui::alert::{Request, Role};
use apertrust_ui::components::{UpdateButton, UpdateTip};
use apertrust_ui::i18n::Args;
use apertrust_ui::{theme, tr, translator};
use eframe::egui;

use crate::actions::ActionId;
use crate::update::installing::{self, Ended};
use crate::update::{self, Outcome, Target};
use crate::{App, alerts, dialog_host, package};

/// The word after the logo in the Update button's tooltip on a development build, as the
/// app's name gives it, never translated.
const NIGHTLY: &str = "Nightly";

impl App {
    /// Whether the app looks for updates on its own: the install offers the check and
    /// `updates.check` is on.
    fn checks_automatically(&self) -> bool {
        package::offers_update_check() && self.keeper.updates_check()
    }

    /// Starts the automatic check when the schedule says it is due. No frame is asked for
    /// when the next is due: the first frame after it, a person's next input, starts it.
    pub(crate) fn update_due(&mut self, ctx: &egui::Context) {
        let on = self.checks_automatically();
        if self.update_schedule.due(Instant::now(), on) {
            self.update_check.start_automatic(ctx);
        }
    }

    /// The Toolbar's Update button, while an update waits, found on its own or by Check for
    /// Updates…. Its tooltip is the small logo, with Nightly after it on a development
    /// build, the version installed, the version available and, on a release build, a link
    /// to the update's notes; screen readers hear the alert's first sentence.
    pub(crate) fn update_button(&self, ctx: &egui::Context) -> Option<UpdateButton> {
        let update = self.update_check.button()?;
        let program = self.update_check.program;
        let installed = apertrust_base::log::full_version(program);
        let mut args = Args::new();
        args.set("app", program.app_name());
        args.set("version", update.version.as_str());
        args.set("current", program.version);
        let sentence = translator(ctx).text_with("alert-update-available", Some(&args));
        let logo = crate::about::logo(&theme(ctx));
        let mut tip = UpdateTip::new(sentence, logo, installed, update.version.as_str());
        if program.dev {
            tip = tip.nightly(NIGHTLY);
        }
        if update::notes_link(update, program.dev).is_some() {
            tip = tip.notes(tr(ctx, "alert-update-notes"));
        }
        Some(UpdateButton::new(tip))
    }

    /// Release Notes in the Update button's tooltip pressed: the waiting update's notes open
    /// in the browser, as the alert's Release Notes button opens them.
    pub(crate) fn update_notes(&mut self, ctx: &egui::Context) {
        let dev = self.update_check.program.dev;
        let url = self
            .update_check
            .button()
            .and_then(|update| update::notes_link(update, dev))
            .map(str::to_owned);
        if let Some(url) = url {
            self.platform.open_url(&url, ctx);
        }
    }

    /// The Update button pressed: the alert Check for Updates… would show for the update
    /// that waits.
    pub(crate) fn update_clicked(&mut self, ctx: &egui::Context) {
        self.update_check.tell_waiting();
        ctx.request_repaint();
    }

    /// Check for Updates…: the check started, whatever `updates.check` says; one already
    /// under way is not started again. While the Update button shows, the item reads Update
    /// Available… and tells the update that waits, as the button does, checking nothing.
    pub(crate) fn check_for_updates(&mut self, ctx: &egui::Context) {
        if self.update_check.button().is_some() {
            self.update_clicked(ctx);
        } else {
            self.update_check.start(ctx);
        }
    }

    /// Takes the check's answer, but not under a modal dialog, waiting for it to go as the
    /// files opened with the app do, and tells it in an alert. Asking while another alert is
    /// up, as one put up in this frame after `modal` was looked at is, keeps the answer
    /// waiting rather than losing it.
    pub(crate) fn update_looked(&mut self, modal: bool, ctx: &egui::Context) {
        if !self.update_check.looked() || modal {
            return;
        }
        let Some(outcome) = self.update_check.answer.as_ref() else {
            return;
        };
        let program = apertrust_base::program!();
        let app = crate::window::APP_NAME;
        let request = match (outcome, self.update_check.ready()) {
            (Outcome::Newer { .. }, Some(ready)) => update::installed_request(ctx, app, ready),
            _ => update::request(ctx, outcome, app, program.version),
        };
        let purpose = match outcome {
            Outcome::Newer { .. } => alerts::Purpose::Update,
            Outcome::Newest | Outcome::Failed(_) => alerts::Purpose::UpdateTold,
        };
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        if asked == dialog_host::Ask::Busy {
            return;
        }
        if let Some(Outcome::Newer { update, way }) = self.update_check.answer.take()
            && asked == dialog_host::Ask::Shown
        {
            self.update_check.asked = Some((update, way));
        }
        if asked != dialog_host::Ask::Shown {
            tracing::warn!(target: "control", "update check not told: {asked:?}, nothing asked");
        }
    }

    /// The button at `place` pressed on the alert about a newer version: Update and
    /// Restart, first where the app installs it, starts its install; the link a button
    /// names opens in the browser; Later, after the links, hides the Toolbar's button;
    /// Close, after it, does nothing. Once an update is in place, its quit declined, the
    /// alert's Restart restarts into it and its Later hides the button
    /// ([`update::installed_request`]).
    pub(crate) fn update_answered(&mut self, place: usize, ctx: &egui::Context) {
        let Some((update, way)) = self.update_check.asked.take() else {
            return;
        };
        if self.update_check.ready().is_some() {
            match place {
                0 => self.run_actions([ActionId::RESTART], ctx, &[]),
                1 => self.update_check.later(&update),
                _ => {}
            }
            return;
        }
        let place = match update::installs(&way) {
            Some(target) if place == 0 => return self.install_update(update, target.clone(), ctx),
            Some(_) => place - 1,
            None => place,
        };
        let links = update::links(&update, &way);
        match links.get(place) {
            Some(link) => self.platform.open_url(link.url, ctx),
            // The button after the links.
            None if place == links.len() => self.update_check.later(&update),
            None => {}
        }
    }

    /// Update and Restart: the package of `update` downloaded for `target` by the session's
    /// job, its progress and Cancel in the jobs window; while it downloads, the jobs window
    /// brought to the front, nothing sent again; while it installs, nothing; once an update
    /// is ready, its quit declined, Restart, which starts the helper that finishes it and
    /// opens the app, never a second install over the one this process runs from.
    fn install_update(&mut self, update: Update, target: Target, ctx: &egui::Context) {
        if self.update_install.installed {
            self.run_actions([ActionId::RESTART], ctx, &[]);
            return;
        }
        if self.update_install.installing() {
            return;
        }
        if self.mirror.jobs.runs(installing::JOB) {
            self.show_jobs(ctx);
            return;
        }
        let Some(package) = update.package.clone() else {
            return;
        };
        let command = Command::DownloadUpdate {
            url: package.url,
            size: package.size,
            sha256: package.sha256,
            destination: target.package(),
        };
        let number = self.send_job(command);
        self.update_install.sent(number, update, target);
    }

    /// The answer to the `DownloadUpdate` numbered `open`: installed on a thread where it
    /// is the one sent last and the package came, its end taken a later frame
    /// ([`App::update_installed`]).
    pub(crate) fn update_downloaded(
        &mut self,
        open: u64,
        result: Result<PathBuf, String>,
        ctx: &egui::Context,
    ) {
        self.update_install.downloaded(open, result, ctx);
        ctx.request_repaint();
    }

    /// Takes Update and Restart's end, but not under a modal dialog: the update ready, the
    /// app quits through Quit's path, whose restart is the helper that finishes it and opens
    /// the app (`restart::Restart::ask_launching`), the Update button and the update's alert
    /// gone; where that quit is declined, a later Quit's helper finishes it and opens
    /// nothing; or an alert that says why it was not installed, kept waiting while another
    /// alert is up.
    pub(crate) fn update_installed(&mut self, modal: bool, ctx: &egui::Context) {
        if !self.update_install.looked() || modal {
            return;
        }
        match self.update_install.ended.take() {
            Some(Ended::Ready { target, version }) => {
                let helpers = target.helpers(std::process::id());
                tracing::info!(target: "control", "update: {version} ready for {target:?}, restarting");
                self.update_check.installed(&version, &target);
                self.update_install.installed = true;
                self.restart.ask_launching(helpers);
                self.run_actions([ActionId::QUIT], ctx, &[]);
            }
            Some(Ended::Failed { version, reason }) => {
                tracing::warn!(target: "control", "update: {version} not installed: {reason}");
                let request = install_failed_request(ctx, &version, &reason);
                let purpose = alerts::Purpose::UpdateTold;
                let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
                if asked == dialog_host::Ask::Busy {
                    self.update_install.ended = Some(Ended::Failed { version, reason });
                } else if asked != dialog_host::Ask::Shown {
                    tracing::warn!(target: "control", "update failure not told: {asked:?}");
                }
            }
            None => {}
        }
    }
}

/// "Can't install the update": why the update `version` was not installed, `reason`, the
/// app as it was, with one OK.
fn install_failed_request(ctx: &egui::Context, version: &str, reason: &str) -> Request {
    let mut args = Args::new();
    args.set("app", crate::window::APP_NAME);
    args.set("version", version);
    args.set("reason", reason);
    let message = translator(ctx).text_with("alert-update-install-failed", Some(&args));
    Request::new(tr(ctx, "alert-update-install-failed-title"), message)
        .button(tr(ctx, "alert-update-ok"), Role::Default)
}
