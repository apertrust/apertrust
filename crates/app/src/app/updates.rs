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

use std::time::Instant;

use apertrust_ui::components::UpdateButton;
use apertrust_ui::i18n::Args;
use apertrust_ui::translator;
use eframe::egui;

use crate::update::{self, Outcome};
use crate::{App, alerts, dialog_host, package};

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
    /// Updates…: its tooltip names the app and the version.
    pub(crate) fn update_button(&self, ctx: &egui::Context) -> Option<UpdateButton> {
        let update = self.update_check.button()?;
        let mut args = Args::new();
        args.set("app", crate::window::APP_NAME);
        args.set("version", update.version.as_str());
        let tip = translator(ctx).text_with("toolbar-update-tip", Some(&args));
        Some(UpdateButton::new(tip))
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
        let request = update::request(ctx, outcome, crate::window::APP_NAME, program.version);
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

    /// The button at `place` pressed on the alert about a newer version: the link it names
    /// opens in the browser; Later, after the links, hides the Toolbar's button; Close,
    /// after it, does nothing.
    pub(crate) fn update_answered(&mut self, place: usize, ctx: &egui::Context) {
        let Some((update, way)) = self.update_check.asked.take() else {
            return;
        };
        let links = update::links(&update, way);
        match links.get(place) {
            Some(link) => self.platform.open_url(link.url, ctx),
            // The button after the links.
            None if place == links.len() => self.update_check.later(&update),
            None => {}
        }
    }
}
