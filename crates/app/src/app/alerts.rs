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

use apertrust_engine::session::{Command, StepId};
use eframe::egui;

use crate::format::file_name;
use crate::mirror::PhotoState;
use crate::{App, alerts, dialog_host, platform, unreadable};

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
                self.compressing = None;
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
            alerts::Then::Compress => {
                let asked = self.compressing.take();
                let now = asked.and_then(|asked| self.compressed(asked.up_to));
                self.compress_step(alerts::compress_confirmed(asked, now), ctx);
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
        let alerts = platform::dialog_host::shows_alerts(ctx.os());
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

    /// Compress History, from History's header, its ⋯ and the actions' registry
    /// ([`alerts::compress`]): asks first where the History end is not at the last step, since
    /// it removes the steps after it, all of them at Original, and sends `Compress` on a yes
    /// ([`App::alert_answered`]); with the end at the last step it sends it at once. Where the
    /// platform shows no alert, only what asks nothing runs.
    pub(crate) fn compress_history(&mut self, ctx: &egui::Context) {
        self.compress_to(None, ctx);
    }

    /// A step's Compress up to Here, chosen in its menu: asks first where steps follow the
    /// step `step`, which it removes, as [`App::compress_history`] does, the step the one
    /// selected; with the step the last it sends it at once.
    pub(crate) fn compress_up_to(&mut self, step: StepId, ctx: &egui::Context) {
        self.compress_to(Some(step), ctx);
    }

    /// Compress History, or up to the step `up_to`: what [`alerts::compress`] decides.
    fn compress_to(&mut self, up_to: Option<StepId>, ctx: &egui::Context) {
        let alerts = platform::dialog_host::shows_alerts(ctx.os());
        let open = match &self.mirror.photo {
            PhotoState::Open(photo) => Some(photo.open),
            _ => None,
        };
        let drops = self.compress_drops(up_to);
        self.compress_step(alerts::compress(open, up_to, drops, alerts), ctx);
    }

    /// What Compress would remove from the mirror's history, up to the step `up_to` or the
    /// End.
    fn compress_drops(&self, up_to: Option<StepId>) -> Option<crate::history::Drops> {
        let history = self.mirror.history.as_ref()?;
        match up_to {
            None => crate::history::compress_drops(history),
            Some(step) => crate::history::step_drops(history, step),
        }
    }

    /// The photo open as Compress acts on it up to `up_to`, with what it would remove, if the
    /// question is to be asked of it: none where no photo is open or nothing would go.
    fn compressed(&self, up_to: Option<StepId>) -> Option<alerts::Compressing> {
        let PhotoState::Open(photo) = &self.mirror.photo else {
            return None;
        };
        let drops = self.compress_drops(up_to)?;
        Some(alerts::Compressing {
            open: photo.open,
            up_to,
            drops,
        })
    }

    /// Does what Compress History is to do: asks, noting the photo and what it removes, the
    /// question left unasked while another alert is up; sends it; or nothing.
    fn compress_step(&mut self, step: alerts::Compress, ctx: &egui::Context) {
        self.compressing = None;
        match step {
            alerts::Compress::Nothing => {}
            alerts::Compress::Send(up_to) => {
                self.send_edit(Command::Compress { up_to }, ctx);
            }
            alerts::Compress::Ask(asked) => {
                let request = alerts::compress_request(ctx, asked.drops);
                let purpose = alerts::Purpose::Compress;
                match self.alerts.ask(&mut self.dialogs, purpose, &request, ctx) {
                    dialog_host::Ask::Shown => self.compressing = Some(asked),
                    _ => {
                        tracing::warn!(target: "control", "compress history not asked: no alert shown")
                    }
                }
            }
        }
    }
}
