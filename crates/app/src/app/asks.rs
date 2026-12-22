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

//! What the shell asks of the app, [`Ask`], answered each in its own way, in the order the
//! shell hands them in.

use eframe::egui;

use crate::app::dialogs::{open_customise_workspace, open_settings};
use crate::shell::Ask;
use crate::{App, dialogs, help, jobs, log_window, rating, selection, task};

impl App {
    /// Answers what an action or a widget asked of the app ([`Ask`]), each in its own way,
    /// in the order the shell hands them in ([`Shell::take_asked`], [`Shell::take_ask`]):
    /// those after an action are carried out, and those of the frame's end return the
    /// dialog they open over the window ([`App::finish_frame`]); the Import tool's Folder
    /// starts looking for its folder, whose chooser opens a later frame.
    ///
    /// [`Shell::take_asked`]: crate::Shell::take_asked
    /// [`Shell::take_ask`]: crate::Shell::take_ask
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each ask answered here by name (decision 119)"
    )]
    pub(crate) fn answer(&mut self, ask: Ask, ctx: &egui::Context) -> Option<dialogs::Pick> {
        match ask {
            Ask::Settings => {
                let shown = (&self.storage_shown, &self.hardware);
                let at = self.shell.settings_window.position;
                // Its footer's Help rests where Help cannot run, saying why (decision 97).
                let help_why = help::why_not(&self.shell.help, ctx);
                open_settings(&mut self.dialogs, &self.keeper, shown, at, help_why, ctx);
            }
            Ask::CustomiseWorkspace => {
                open_customise_workspace(&mut self.dialogs, &self.shell, ctx)
            }
            Ask::ShowJobs => self.show_jobs(ctx),
            Ask::ExportAgain => self.export_again(ctx),
            Ask::Task(content) => {
                // Touch mode always opens it inside; the start window never does.
                let (chosen, mode) = (self.shell.import.opens, self.shell.mode);
                let presentation = task::presentation(chosen, mode, self.start.shown);
                self.open_task(content, presentation, ctx);
            }
            Ask::Step(next) => {
                let session = &self.session;
                let send = &mut |command| session.send(command);
                selection::step(next, &mut self.mirror, send);
            }
            // On every selected photo, which way a toggle goes following the active photo
            // (decision 37), or with none open the rating they share.
            Ask::Rate(rate) => {
                if let Some(rating) = selection::rateable(&self.mirror) {
                    let photos = selection::batched(&self.mirror);
                    self.send_rating(rating::command(rate.change(rating), photos));
                }
            }
            Ask::DiscardHistory => self.discard_history(ctx),
            Ask::CompressHistory => self.compress_history(ctx),
            Ask::CreateStyle => self.style_dialog(ctx),
            Ask::CopyEdit => self.copy_edit(ctx),
            Ask::ApplyEdit => self.apply_copied(ctx),
            Ask::ToolAction { tool, action } => self.tool_action(tool, action, ctx),
            Ask::Enable(tool) => self.enable(tool, ctx),
            Ask::AutoAdjust(tool) => {
                self.change(crate::tool_panel::Change::AutoAdjust { tool }, ctx)
            }
            Ask::AutoAdjustChecked => self.auto_adjust_checked(ctx),
            Ask::OpenRecent(path) => self.open_folder(path),
            Ask::Close => self.close(),
            Ask::ShowLog => {
                let place = self.shell.log.window;
                let size = place.size.map(egui::Vec2::from);
                let window = log_window::Window::new(self.kept.clone(), size);
                self.dialogs.open_log(window, place.position, ctx);
            }
            Ask::Help(topic) => self.help(topic.as_ref(), ctx),
            Ask::Feedback(form) => self.feedback(form, ctx),
            Ask::GetSamples => self.get_samples(ctx),
            Ask::CheckForUpdates => self.check_for_updates(ctx),
            Ask::Welcome => self.welcome_again(ctx),
            Ask::GridOff => {
                let session = &self.session;
                let send = &mut |command| session.send(command);
                selection::show_selected(&mut self.mirror, send);
            }
            Ask::ViewOff => self.view_off(),
            Ask::Open => return Some(dialogs::Pick::Files),
            Ask::OpenFolder => return Some(dialogs::Pick::Folder),
            // Asked under the main window or the start window: its chooser opens a later
            // frame, once the disk has said what of Folder is there.
            Ask::ImportFolder(start) => {
                self.shell
                    .import
                    .chooser
                    .start(start, self.places.home.clone(), ctx);
                self.shell.import.asker = Some(std::rc::Rc::clone(&self.task_open));
            }
            Ask::Locate(path) => return Some(dialogs::Pick::Locate(path)),
            Ask::ImportWorkspace(ticket) => {
                return Some(dialogs::Pick::ImportWorkspace(ticket));
            }
            Ask::ExportWorkspace { file, text } => {
                return Some(dialogs::Pick::ExportWorkspace { file, text });
            }
        }
        None
    }

    /// The jobs window opened, or brought to the front where it is open, where it was left.
    pub(crate) fn show_jobs(&mut self, ctx: &egui::Context) {
        let (show, at) = (jobs::Show::Front, self.shell.jobs_window.position);
        let dialogs = &mut self.dialogs;
        jobs::refresh(&self.jobs_view, Vec::new(), dialogs, show, at, ctx);
    }
}
