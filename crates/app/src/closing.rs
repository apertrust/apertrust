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

//! Closing the main window and quitting (`docs/gui.md`, File): what Close Window and the
//! window's close button run, Restart run as Quit (decision 82), and what holds a close or
//! Quit: the open dialog's answer, a task inside the main window (decision 114), a job the
//! user started or an edit not yet on disk.

use eframe::egui::{self, os::OperatingSystem};

use crate::actions::{self, ActionId, State};
use crate::{Shell, alerts, mirror, restart};

/// The action that runs for `id`: for Restart (decision 82), Quit, the restart noted in
/// `restart`, so it goes through the app's own quit path, the dialog open closed as its
/// Cancel and the quit alert asked where a job runs, and Quit's own runs of itself later on
/// that path, once the dialog has gone or the jobs have ended, keep it; `launch::run`
/// starts the app again once it has ended. Where the app to start cannot be found, nothing
/// runs, and the error says why. Any other as it is.
pub(crate) fn quit_to_restart(
    id: ActionId,
    restart: &mut restart::Restart,
) -> std::io::Result<ActionId> {
    if id != ActionId::RESTART {
        return Ok(id);
    }
    restart.ask(true)?;
    Ok(ActionId::QUIT)
}

/// Whether `id` runs now, while the open dialog asks (`asking`) or not: every action but
/// Quit, which waits for its answer (`held`). AppKit's open panel hangs on the main window as
/// a sheet does, and a Quit under it, checked by hand on the M4, took the panel away and
/// left the window open, the app running on; the panel's answer is the person's to give.
pub(crate) fn hold_for_panel(id: ActionId, asking: bool, held: &mut bool) -> bool {
    if id == ActionId::QUIT && asking {
        *held = true;
        return false;
    }
    true
}

/// What Close Window runs on the main window, where it has the focus, in `state`, of
/// `registry`'s actions
/// (`docs/gui.md`, File): on the Mac with something open, Close, the start window taking the
/// main window's place, as the Mac's apps close a document's window and stay; else itself,
/// which ends the app, as Quit does. A dialog's own window with the focus leaves Close
/// disabled, so Close Window closes that window.
pub(crate) fn close_window_runs(
    registry: &actions::Registry,
    os: OperatingSystem,
    state: &State,
) -> ActionId {
    let close = registry
        .action(ActionId::CLOSE)
        .is_some_and(|a| a.enabled(state));
    if os == OperatingSystem::Mac && close {
        ActionId::CLOSE
    } else {
        ActionId::CLOSE_WINDOW
    }
}

/// Closes the task inside the main window for a close asked of the window in `input`,
/// taking the close from it (decision 114), but not the close Quit asks for, which still
/// ends the app, nor under a modal dialog or an alert (`held`), which hold the close for
/// Quit to close them first.
pub(crate) fn close_inside_first(
    shell: &mut Shell,
    input: &mut egui::RawInput,
    held: bool,
    ctx: &egui::Context,
) {
    if input.viewport().close_requested()
        && !shell.leaving
        && !held
        && shell.close_inside(ctx)
        && let Some(viewport) = input.viewports.get_mut(&input.viewport_id)
    {
        viewport.events.retain(|e| *e != egui::ViewportEvent::Close);
    }
}

/// What the main window's close button does (`docs/gui.md`, File): on the Mac, nothing under
/// a modal dialog or alert (`modal`), as Close Window rests there; closes the start window
/// where it is `shown`; does what Close does where Close Window would (`closes`); else, and
/// on Windows and Linux, and for the close Quit asked for (`quitting`), it ends the app.
pub(crate) fn close_button(
    os: OperatingSystem,
    quitting: bool,
    shown: bool,
    modal: bool,
    closes: bool,
) -> CloseButton {
    if os != OperatingSystem::Mac || quitting {
        CloseButton::Quit
    } else if modal {
        CloseButton::Rest
    } else if shown {
        CloseButton::HideStart
    } else if closes {
        CloseButton::Close
    } else {
        CloseButton::Quit
    }
}

/// What the main window's close button does ([`close_button`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CloseButton {
    Rest,
    HideStart,
    Close,
    Quit,
}

/// The open photo's edit as Quit finds it: a write under way, which it waits for, or the last
/// write failed, the open photo's or the photo left's, which it asks about.
pub(crate) fn quit_edit(saving: &mirror::Saving) -> alerts::Edit<'_> {
    match saving.failed() {
        _ if saving.writing() => alerts::Edit::Writing,
        Some(why) => alerts::Edit::Failed(why),
        None => alerts::Edit::Saved,
    }
}

/// Whether the main window's close, asked by its close button this frame, is held because a
/// job the user started runs or the edit is not on disk (`holds`): then it is cancelled,
/// for Quit to wait or to ask.
pub(crate) fn hold_close_for_jobs(ctx: &egui::Context, holds: bool) -> bool {
    let held = holds && ctx.input(|i| i.viewport().close_requested());
    if held {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    }
    held
}
