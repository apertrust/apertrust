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

//! The dialogs and windows beside the main window, and what they bring back: Settings and
//! Settings › Storage, the jobs and log windows, the task windows and tasks inside the main
//! window (decisions 113 and 114), a failed restart and the notice of a start that did not
//! finish (decision 82).

use apertrust_ui::components::{ActivityAction, Toolbar};
use apertrust_ui::{theme, translator};
use eframe::egui::{self, os::OperatingSystem};

use crate::actions::{ActionId, State};
use crate::opening::lands;
use crate::settings::Keeper;
use crate::shell::Ask;
use crate::{
    App, Shell, actions, apply_settings, customise_workspace, customise_workspace_dialog,
    dialog_host, dialogs, hardware, jobs, log_window, presets, recovery, reveal, settings,
    settings_dialog, start, storage, styles, task,
};

impl App {
    /// Does what Settings › Storage asked: the sizes, a Clear, whose button stays disabled
    /// until its job ends, or a folder shown in the file manager.
    pub(crate) fn storage_asked(&mut self, asked: storage::Asked) {
        let session = &self.session;
        storage::act(
            asked,
            &mut |command| session.send(command),
            &mut self.mirror.cache,
        );
    }

    /// Hands Settings › Storage what it shows, where that has changed since last handed.
    pub(crate) fn show_storage(&mut self) {
        let view = self.mirror.cache.view(&self.storage_folders);
        if view != self.storage_shown {
            self.dialogs
                .hand(dialog_host::Handed::Storage(view.clone()));
            self.storage_shown = view;
        }
    }

    /// Hands Settings why `settings.toml` cannot be written, where that has changed since
    /// last handed: the writer's thread sets it as a write fails or succeeds.
    pub(crate) fn show_unsaved(&mut self) {
        let unsaved = self.keeper.unsaved();
        if unsaved != self.unsaved_shown {
            self.dialogs.hand(dialog_host::Handed::Unsaved(unsaved));
            self.unsaved_shown = unsaved;
        }
    }

    /// Does what the log window asked: Open Diagnostics settings… opens Settings on
    /// General, as Settings… does, closing the log first where it is inside the main
    /// window; Save to file… asks where, offering the session's name
    /// in the folder the last save went to, or Downloads, unless it is asking already.
    pub(crate) fn log_asked(&mut self, asked: log_window::Asked, ctx: &egui::Context) {
        match asked {
            log_window::Asked::Settings => {
                let page = settings::registry::SETTINGS_WINDOW_PAGE.id;
                let general = apertrust_base::settings::Page::General.id();
                let general = settings_dialog::Change::Set(page, general.into());
                apply_settings(&[general], &mut self.shell, &mut self.keeper, ctx);
                // Inside the main window, in Touch mode, the log is modal, and Settings
                // waits for no modal dialog: it closes first.
                self.dialogs.close_log_inside();
                self.run_actions([ActionId::SETTINGS], ctx, &[]);
            }
            log_window::Asked::Save(text) => {
                if self.saving.is_some() {
                    return;
                }
                let name = log_window::file_name(&self.started);
                let last = self.shell.log.folder.as_deref();
                let folder = log_window::save_folder(last, self.downloads.as_deref());
                let saving = dialogs::Saving::ask(ctx, text, &name, folder.as_deref());
                self.saving = Some(saving);
            }
        }
    }

    /// Once the save dialog has its answer: writes the log's text to the file chosen, on a
    /// thread of its own, so a slow disk never holds a frame, and keeps its folder for the
    /// next save. A cancel writes nothing.
    pub(crate) fn log_saved(&mut self, ctx: &egui::Context) {
        let Some(answer) = self.saving.as_mut().and_then(|saving| saving.chosen(ctx)) else {
            return;
        };
        self.saving = None;
        let Some((path, text)) = answer else {
            return;
        };
        if let Some(folder) = path.parent() {
            self.shell.log.folder = Some(folder.to_owned());
        }
        std::thread::spawn(move || {
            if let Err(e) = std::fs::write(&path, text) {
                let path = path.display();
                tracing::warn!(target: "control", "log not saved to {path}: {e}");
            }
        });
    }

    /// Does what a button of the jobs window asked ([`jobs::Mirror::act`]). Closing the
    /// window stops nothing.
    pub(crate) fn jobs_action(&mut self, action: ActivityAction, ctx: &egui::Context) {
        let changed = match self.mirror.jobs.act(action) {
            jobs::Do::Nothing => false,
            jobs::Do::Send(command) => {
                self.session.send(command);
                false
            }
            jobs::Do::Start(command) => {
                // Try again on an import: its copies are kept by its own number too.
                let import = lands(&command, &self.mirror.jobs);
                let number = self.send_job(command);
                if import {
                    self.shell.import.landed.insert(number, Vec::new());
                }
                true
            }
            jobs::Do::Reveal(what) => {
                reveal::reveal(&what);
                false
            }
            jobs::Do::Changed => true,
            // Built here, with the keys and the state, as every menu is (decision 91).
            jobs::Do::Menu { asked, items } => {
                let state = self.state(ctx);
                let menu = jobs::row_menu(ctx, asked, items, self.shell.bound(), &state);
                self.dialogs.jobs_menu(asked.job, menu);
                false
            }
        };
        if changed {
            self.jobs_view = self.mirror.jobs.view(&translator(ctx));
            let place = self.shell.jobs_window.position;
            let view = &self.jobs_view;
            jobs::refresh(
                view,
                Vec::new(),
                &mut self.dialogs,
                jobs::Show::Update,
                place,
                ctx,
            );
        }
    }

    /// Opens `content` as `presentation` says (decision 114), sending the session its
    /// commands through a sender of the session's own, numbered with the app's: in a task
    /// window of its own (decision 113), modal to the main window ([`Shell::task_window`]),
    /// or inside the main window ([`Shell::open_inside`]), the Mac's modeless Settings
    /// closed first as a modal window's opening closes it.
    pub(crate) fn open_task(
        &mut self,
        content: Box<dyn task::Content>,
        presentation: task::Presentation,
        ctx: &egui::Context,
    ) {
        let send = self.session.sender();
        match presentation {
            task::Presentation::Window => {
                let window = self.shell.task_window(content, send, ctx);
                self.task_open = window.open();
                self.dialogs.open(window, None, ctx);
            }
            task::Presentation::Inside => {
                self.dialogs.close_modeless();
                let still = self.platform.reduce_motion();
                self.task_open = self.shell.open_inside(content, send, still, ctx);
            }
        }
    }

    /// Hands `handed` to the task open, inside the main window where it is there, else to
    /// the dialog open, a task window's.
    pub(crate) fn hand_task(&mut self, handed: dialog_host::Handed) {
        match self.shell.inside.as_mut() {
            Some(inside) => inside.hand(handed),
            None => self.dialogs.hand(handed),
        }
    }

    /// Restart could not find the app to start: nothing quits, the error is logged and
    /// Settings' waiting line says it, in the warning colour (decision 82).
    pub(crate) fn restart_failed(&mut self, error: &std::io::Error, ctx: &egui::Context) {
        tracing::error!(target: "control", "not restarted: {error}");
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("error", error.to_string());
        let said = translator(ctx).text_with("settings-restart-failed", Some(&args));
        self.hardware.restart_failed = Some(said);
        self.dialogs.hand(dialog_host::Handed::Hardware {
            running: self.hardware.clone(),
            changes: Vec::new(),
        });
    }

    /// The notice of a start that did not finish, under the Toolbar or the start window's
    /// strip, until one of its buttons is pressed: Keep sets the graphics settings to what
    /// runs, so nothing waits for a restart, but where `--conf` sets either, which then
    /// cannot change, it changes nothing and the notice stays, saying so; Try again
    /// restarts with them, `--safe-mode` left out (`recovery`).
    pub(crate) fn show_notice(&mut self, ctx: &egui::Context) {
        // Hidden while customising, so the window below the Toolbar takes no input, and
        // under a task inside the main window, whose panel it would cover.
        let Some(notice) = self
            .notice
            .clone()
            .filter(|_| self.shell.customising.draft.is_none() && self.shell.inside.is_none())
        else {
            return;
        };
        let top = if self.start.shown {
            start::STRIP
        } else {
            Toolbar::height(&theme(ctx), self.shell.labels_shown())
        };
        match notice.show(ctx, top, self.notice_held) {
            Some(recovery::Pressed::Keep) if recovery::held(&self.keeper) => {
                self.notice_held = true;
            }
            Some(recovery::Pressed::Keep) => {
                apply_settings(&notice.kept(), &mut self.shell, &mut self.keeper, ctx);
                for setting in recovery::graphics() {
                    let kept = self.keeper.value(setting);
                    self.hardware.started.keep(setting.id(), kept);
                }
                // Settings open beside it, as the Mac's modeless window, takes them too.
                self.dialogs.hand(dialog_host::Handed::Hardware {
                    running: self.hardware.clone(),
                    changes: notice.kept(),
                });
                self.notice = None;
            }
            Some(recovery::Pressed::Retry) => match self.restart.ask(false) {
                Ok(()) => self.run_actions([ActionId::RESTART], ctx, &[]),
                Err(error) => self.restart_failed(&error, ctx),
            },
            Some(recovery::Pressed::Close) => self.notice = None,
            None => {}
        }
    }
}

/// Opens Settings in the dialog host, which opens it in its platform's form, with a close
/// button but on the Mac, at `at` where its window was last left, with `shown`, Settings ›
/// Storage's sizes and the hardware running as they stand; or brings its modeless window to
/// the front.
pub(crate) fn open_settings(
    dialogs: &mut dialog_host::AppDialogs,
    keeper: &Keeper,
    shown: (&storage::View, &hardware::Running),
    at: Option<settings::Position>,
    help_why: Option<String>,
    ctx: &egui::Context,
) {
    let close = ctx.os() != OperatingSystem::Mac;
    let (storage, hardware) = shown;
    let settings = settings_dialog::Settings::new(keeper, close)
        .with_storage(storage.clone())
        .with_hardware(hardware.clone())
        .with_help_unavailable(help_why);
    dialogs.open(settings, at, ctx);
}

/// Opens Customise Workspace in the dialog host, over a draft of the workspace shown
/// (decision 96).
pub(crate) fn open_customise_workspace(
    dialogs: &mut dialog_host::AppDialogs,
    shell: &Shell,
    ctx: &egui::Context,
) {
    let draft = customise_workspace::Draft::new(
        shell.workspace.workspaces.clone(),
        &shell.workspace.shown.id,
    );
    let window = customise_workspace_dialog::CustomiseWorkspace::new(draft).given(
        shell.panel_position_given.then_some(shell.panel_position),
        shell
            .browser_position_given
            .then_some(shell.browser.position),
    );
    dialogs.open(window, None, ctx);
}

/// What the dialogs bring before each of the main window's frames, `ctx`'s, as
/// `App::logic` takes it: what the user changed in Settings, for the keeper to keep and
/// the shell to show (`Taken::settings`), and where Settings' window was left, kept for
/// next time; the app's keys pressed in a dialog's own window, the actions
/// they ask for that can run in `state`, the app's with the dialog open (`Taken::actions`);
/// what a task window asked (`Taken::tasks`); the main window's close, from its close
/// button, held for the dialog open ([`hold_close`]); and the focus back from a dialog gone.
pub(crate) fn take_dialogs(
    shell: &mut Shell,
    dialogs: &mut dialog_host::AppDialogs,
    state: &State,
    ctx: &egui::Context,
) -> Taken {
    let mut jobs = Vec::new();
    let mut log = Vec::new();
    let mut actions = Vec::new();
    let mut settings = Vec::new();
    let mut storage = Vec::new();
    let mut presets = Vec::new();
    let mut styles = Vec::new();
    let mut renamed = Vec::new();
    let mut tasks = Vec::new();
    let mut workspaces = Vec::new();
    let mut made = Vec::new();
    let mut deleting = Vec::new();
    for output in dialogs.outputs() {
        match output {
            dialog_host::Output::Keys(keys) => actions.extend(actions::read_from_dialog(
                &keys.events,
                keys.focus,
                keys.os,
                shell.bound(),
                state,
            )),
            dialog_host::Output::Settings(change) => settings.push(change),
            dialog_host::Output::Storage(asked) => storage.push(asked),
            // Settings' Restart now: the registry's action, run as the keys' are.
            dialog_host::Output::Restart => actions.push(ActionId::RESTART),
            // Asked of the app as Help is from anywhere, answered at the frame's end.
            dialog_host::Output::Help(topic) => shell.ask(Ask::Help(Some(topic))),
            dialog_host::Output::Placed { dialog, at } => match dialog {
                dialog_host::KeptWindow::Settings => shell.settings_window.position = Some(at),
                dialog_host::KeptWindow::Jobs => shell.jobs_window.position = Some(at),
                dialog_host::KeptWindow::Log => shell.log.window.position = Some(at),
            },
            // Kept in whole points, as the schema has it; only the log window's size is kept.
            dialog_host::Output::Sized { dialog, size } => match dialog {
                dialog_host::KeptWindow::Log => {
                    shell.log.window.size = Some([size.x.round(), size.y.round()]);
                }
                dialog_host::KeptWindow::Settings | dialog_host::KeptWindow::Jobs => {}
            },
            dialog_host::Output::Jobs(action) => jobs.push(action),
            dialog_host::Output::Log(asked) => log.push(asked),
            dialog_host::Output::Preset(asked) => presets.push(asked),
            dialog_host::Output::Style(asked) => styles.push(asked),
            dialog_host::Output::StyleRename {
                from,
                file,
                to,
                copy,
            } => renamed.push((from, file, to, copy)),
            dialog_host::Output::Task(task, asked) => tasks.push((task, asked)),
            dialog_host::Output::Workspace(written) => workspaces.push(written),
            dialog_host::Output::WorkspaceOp { ticket, op } => made.push((ticket, op)),
            dialog_host::Output::DeleteWorkspace { id, name } => deleting.push((id, name)),
            // Asked of the app as Help is, its dialog opened at the frame's end.
            dialog_host::Output::ImportWorkspace { ticket } => {
                shell.ask(Ask::ImportWorkspace(ticket));
            }
            dialog_host::Output::ExportWorkspace { file, text } => {
                shell.ask(Ask::ExportWorkspace { file, text });
            }
        }
    }
    let held = hold_close(ctx, dialogs);
    // A dialog closed as a task opens inside the main window, the Mac's Settings, gives no
    // focus back: the task keeps it.
    let gone = dialogs.frame(ctx, shell.inside.is_none());
    Taken {
        quit: held || gone,
        settings,
        storage,
        jobs,
        log,
        presets,
        styles,
        renamed,
        tasks,
        workspaces,
        made,
        deleting,
        actions,
    }
}

/// What the dialogs brought before a frame ([`take_dialogs`]).
pub(crate) struct Taken {
    /// Whether Quit is to run now: to close the dialog before the main window, or because
    /// the dialog Quit was held for has gone.
    pub(crate) quit: bool,
    /// What the user changed in Settings, in order, for the keeper to keep and the shell
    /// to show ([`apply_settings`]).
    pub(crate) settings: Vec<settings_dialog::Change>,
    /// What Settings › Storage asked, in order, after the settings changed with it.
    pub(crate) storage: Vec<storage::Asked>,
    /// What was pressed in the jobs window, in order.
    pub(crate) jobs: Vec<apertrust_ui::components::ActivityAction>,
    /// What the log window asked, in order.
    pub(crate) log: Vec<log_window::Asked>,
    /// What Save as Preset… asked, in order.
    pub(crate) presets: Vec<presets::Asked>,
    /// What Create a Style… asked, in order.
    pub(crate) styles: Vec<styles::Asked>,
    /// What Rename Style… and Copy to Custom Styles… asked, each style's name, its file, its
    /// new name and whether it was copied, in order.
    pub(crate) renamed: Vec<(String, String, String, bool)>,
    /// What each task window asked, by the task's id, in order (decision 113).
    pub(crate) tasks: Vec<(&'static str, task::Asked)>,
    /// What Customise Workspace's Done wrote, in order (decision 96).
    pub(crate) workspaces: Vec<crate::customise_workspace::Written>,
    /// The workspaces Customise Workspace's ⋯ made, copied or renamed, in order, already
    /// shown in the window.
    pub(crate) made: Vec<(crate::workspaces::Ticket, crate::workspaces::Op)>,
    /// The workspaces its Delete… asked to delete, each with its name, in order.
    pub(crate) deleting: Vec<(String, String)>,
    /// The actions the app's keys asked for in a dialog's own window, in order.
    pub(crate) actions: Vec<ActionId>,
}

/// Whether the main window's close, asked by its close button this frame, is held for the
/// dialog open: then it is cancelled, for Quit to close the dialog first and the window
/// once it has gone, as decision 41 has it.
fn hold_close(ctx: &egui::Context, dialogs: &dialog_host::AppDialogs) -> bool {
    let asked = ctx.input(|i| i.viewport().close_requested());
    let held = asked && dialogs.shown().is_some();
    if held {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    }
    held
}
