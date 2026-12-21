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

//! The alerts the app asks and their answers ([`crate::alerts`]): the answer to the alert
//! asked for each purpose carried out, why the edit was not saved, and Discard History…'s
//! question.

use apertrust_engine::session::Command;
use eframe::egui;

use crate::format::file_name;
use crate::mirror::PhotoState;
use crate::{App, alerts, dialog_host, unreadable};

impl App {
    /// Does what the answer to the alert asked for `purpose` says. Overwrite: a yes sends
    /// the export, Export Again's if it asked, else the Export tool's; anything else drops
    /// Export Again and leaves the tool as it was. Quit: a yes stops the jobs that can be
    /// stopped and goes on quitting, which waits for the others; an alert that could not be
    /// shown after all leaves; anything else stays, and the next Quit asks again. Save: Try
    /// Again writes the edit again. Discard: a yes sends Discard History to the photo it
    /// was asked for, opened the same way ([`alerts::discard_confirmed`]). Help: Open opens
    /// the Guide's page and keeps its address; anything else opens and keeps nothing.
    pub(crate) fn alert_answered(
        &mut self,
        purpose: alerts::Purpose,
        answer: dialog_host::Answer,
        ctx: &egui::Context,
    ) {
        self.shell.overwrite.answered(purpose, answer);
        self.shell.discard.answered(purpose, answer);
        match alerts::then(purpose, answer, &mut self.quit, &self.mirror.jobs) {
            alerts::Then::Nothing => {
                self.again.declined();
                self.discarding = None;
                self.preset_asked = None;
                self.help_asked = None;
                self.update_check.asked = None;
                // The app stays: a restart asked with Quit is asked no more.
                if purpose == alerts::Purpose::Quit {
                    self.restart.cancel();
                }
            }
            alerts::Then::Export => self.overwrite_confirmed(ctx),
            alerts::Then::Stop(jobs) => {
                for job in jobs {
                    self.session.send(Command::CancelJob { job });
                }
                self.quit_again = true;
            }
            alerts::Then::RetrySave => {
                self.send_edit(Command::RetrySave, ctx);
            }
            alerts::Then::Discard => {
                let step = alerts::discard_confirmed(self.discarding.take(), self.discarded());
                self.discard_step(step, ctx);
            }
            alerts::Then::Leave => self.quit_again = true,
            alerts::Then::UpdatePreset => self.preset_confirmed(ctx),
            alerts::Then::DeleteStyle => self.style_confirmed(ctx),
            alerts::Then::DeleteWorkspace => self.workspace_confirmed(ctx),
            alerts::Then::ClearMetadata => {
                if let Some(command) = self.metadata.cleared(true) {
                    let sent = command.clone();
                    let number = self.send_edit(command, ctx);
                    self.metadata.command_sent(&sent, number);
                }
            }
            alerts::Then::Help => self.help_answered(ctx),
            alerts::Then::Samples => self.samples_confirmed(false),
            alerts::Then::SamplesFolder => self.samples_opened(ctx),
            alerts::Then::SamplesAgain => self.samples_again(),
            alerts::Then::Update(place) => self.update_answered(place, ctx),
            alerts::Then::Told => {}
        }
        if purpose == alerts::Purpose::ClearMetadata {
            self.metadata.cleared(false);
        }
    }

    /// Whether an alert or the open dialog keeps the main window's actions that open
    /// dialogs at rest, as a sheet does.
    pub(crate) fn asking_modal(&self) -> bool {
        self.platform.asking() || self.alerts.pending().is_some()
    }

    /// The save warning pressed: why the edit's last write failed, with Try Again, which
    /// writes it again. Nothing while another alert is up.
    pub(crate) fn ask_why_not_saved(&mut self, ctx: &egui::Context) {
        let (Some(why), PhotoState::Open(photo)) =
            (&self.mirror.saving.failure, &self.mirror.photo)
        else {
            return;
        };
        let request = alerts::save_request(ctx, &file_name(&photo.path), why);
        self.alerts
            .ask(&mut self.dialogs, alerts::Purpose::Save, &request, ctx);
    }

    /// Edit › Discard History… and the History section's ⋯ item ([`alerts::discard`]): asks
    /// first, unless the setting says not to (`history.ask_before_discard`), and sends
    /// `DiscardHistory` on a yes ([`App::alert_answered`]). An edit open for viewing only
    /// because part of its history cannot be read always asks, saying that what could not
    /// be read goes too and nothing takes it back, naming its file so a copy can be kept
    /// first (decision 78). Where the platform shows no alert, only what asks nothing runs.
    pub(crate) fn discard_history(&mut self, ctx: &egui::Context) {
        let alerts = dialog_host::platform::shows_alerts(ctx.os());
        let step = alerts::discard(self.discarded(), self.shell.discard, alerts);
        self.discard_step(step, ctx);
    }

    /// The photo open as Discard History… acts on it, if one is.
    fn discarded(&self) -> Option<alerts::Discarding> {
        let PhotoState::Open(photo) = &self.mirror.photo else {
            return None;
        };
        Some(alerts::Discarding {
            open: photo.open,
            unreadable: unreadable(&self.mirror.photo),
        })
    }

    /// Does what Discard History… is to do: asks, noting the photo asked for, the question
    /// left unasked while another alert is up; sends it; or nothing.
    fn discard_step(&mut self, step: alerts::Discard, ctx: &egui::Context) {
        self.discarding = None;
        match step {
            alerts::Discard::Nothing => {}
            alerts::Discard::Send(_) => {
                self.send_edit(Command::DiscardHistory, ctx);
            }
            alerts::Discard::Ask(asked) => {
                let PhotoState::Open(photo) = &self.mirror.photo else {
                    return;
                };
                let file = file_name(&apertrust_engine::sidecar::path_for(&photo.path));
                let held = self.shell.discard.held();
                let request = alerts::discard_request(ctx, held, asked.unreadable, &file);
                let purpose = alerts::Purpose::Discard;
                match self.alerts.ask(&mut self.dialogs, purpose, &request, ctx) {
                    dialog_host::Ask::Shown => self.discarding = Some(asked),
                    _ => {
                        tracing::warn!(target: "control", "discard history not asked: no alert shown")
                    }
                }
            }
        }
    }
}
