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

//! Help › Check for Updates… as the app runs it ([`crate::update`]; decision 149): the check
//! started on a thread, its answer taken a later frame once no modal dialog is up, and told
//! in an alert; a button of a newer version's alert opens its link in the browser.

use eframe::egui;

use crate::update::{self, Outcome};
use crate::{App, alerts, dialog_host};

impl App {
    /// Check for Updates…: the check started, whatever `updates.check` says; one already
    /// under way is not started again.
    pub(crate) fn check_for_updates(&mut self, ctx: &egui::Context) {
        self.update_check.start(ctx);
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
    /// opens in the browser; Close, after the links, opens nothing.
    pub(crate) fn update_answered(&mut self, place: usize, ctx: &egui::Context) {
        let Some((update, way)) = self.update_check.asked.take() else {
            return;
        };
        if let Some(link) = update::links(&update, way).get(place) {
            self.platform.open_url(link.url, ctx);
        }
    }
}
