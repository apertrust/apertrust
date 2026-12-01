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

//! The main window as the start window (`docs/gui.md`, The start window; [`crate::start`]):
//! whether it shows, the window taking its size and place and the main window's back, its
//! close, hidden on the Mac, and the main window shown again where it was hidden.

use eframe::egui::{self, os::OperatingSystem};

use crate::actions::{ActionId, State};
use crate::mirror::{Mirror, PhotoState};
use crate::window::{MAXIMISES, WindowMin, placed_on_monitor, reshape, start_placement};
use crate::{App, folder, settings, start};

impl App {
    /// Whether the main window is the start window this frame ([`shows_start`]): it becomes
    /// it as nothing is open, the first recent chosen and the recents checked again, and the
    /// main window again as something opens, shown if it was hidden. The window takes the
    /// start window's size and place, centred where the main window was, once it is neither
    /// full screen nor maximised, and again as the interface's scale changes; and the main
    /// window's back, whose size it does not keep until it has it.
    pub(crate) fn follow_start(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let wanted = self.shows_start(ctx);
        let window = frame.winit_window();
        if wanted != self.start.shown {
            self.start.shown = wanted;
            self.window_min = WindowMin::default();
            if wanted {
                self.start.list = start::List::shown();
                self.start.reshape = true;
                self.shell.recents.check();
            } else {
                self.reveal(ctx);
                if let Some(window) = window {
                    let placement = placed_on_monitor(window, self.shell.window);
                    reshape(ctx, window, &placement, false);
                }
                self.start.settling = Some(start::SIZE * self.start.zoom);
            }
        }
        let zoom = ctx.zoom_factor();
        let viewport = ctx.input(|i| i.viewport().clone());
        let full_screen = viewport.fullscreen.unwrap_or(false);
        let maximised = MAXIMISES && viewport.maximized.unwrap_or(false);
        let changed = self.start.zoom != zoom;
        match start_shape(wanted, self.start.reshape, changed, full_screen, maximised) {
            StartShape::Keep => {}
            StartShape::LeaveFullScreen => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                ctx.request_repaint();
            }
            StartShape::Unmaximise => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                ctx.request_repaint();
            }
            StartShape::Resize { centred } => {
                let placement = start_placement(&self.shell.window, zoom);
                let placement = settings::Window {
                    position: placement.position.filter(|_| centred),
                    ..placement
                };
                if let Some(window) = window {
                    reshape(ctx, window, &placement, true);
                }
                self.start.reshape = false;
                self.start.zoom = zoom;
            }
        }
    }

    /// Whether the main window is to be the start window now ([`shows_start`]).
    pub(crate) fn shows_start(&self, ctx: &egui::Context) -> bool {
        let looking = self.opened.looking() || self.drops.looking() || self.join.pending();
        let modal = self.state(ctx).modal;
        shows_start(opened(&self.mirror), looking, modal, self.start.shown)
    }

    /// Shows the main window again where the start window was closed on the Mac, with the
    /// focus.
    pub(crate) fn reveal(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.start.hidden) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// The start window's close, asked by its close button, Escape or Close Window: on the
    /// Mac the window is hidden and the app runs on, its menu bar there; elsewhere the app
    /// leaves, as Quit does.
    pub(crate) fn close_start(&mut self, ctx: &egui::Context) {
        if !std::mem::take(&mut self.start.close) || !self.start.shown {
            return;
        }
        match start_closes(ctx.os()) {
            StartCloses::Hide => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.start.hidden = true;
            }
            StartCloses::Quit => self.run_actions([ActionId::QUIT], ctx, &[]),
        }
    }
}

/// What closing the start window does on `os`: on the Mac it hides, the app running on with
/// its menu bar; elsewhere the app leaves, as Quit does.
pub(crate) fn start_closes(os: OperatingSystem) -> StartCloses {
    if os == OperatingSystem::Mac {
        StartCloses::Hide
    } else {
        StartCloses::Quit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartCloses {
    Hide,
    Quit,
}

/// Whether `chosen`, from the Mac's menus with the start window hidden, shows it again: any
/// but those in [`OVER_NO_WINDOW`]. Quit's alert shows it itself, should Quit ask.
pub(crate) fn reveals_for(chosen: &[ActionId]) -> bool {
    chosen.iter().any(|id| !OVER_NO_WINDOW.contains(id))
}

/// What the window does this frame as the start window `shown` (`wanted`), as it is to take
/// the start window's place (`reshape`) or the scale has `changed`: leave full screen, then
/// its maximised state, then take the start window's size, centred where the main window
/// was only as it becomes the start window; nothing otherwise.
pub(crate) fn start_shape(
    wanted: bool,
    reshape: bool,
    changed: bool,
    full_screen: bool,
    maximised: bool,
) -> StartShape {
    if !wanted || !(reshape || changed) {
        StartShape::Keep
    } else if full_screen {
        StartShape::LeaveFullScreen
    } else if maximised {
        StartShape::Unmaximise
    } else {
        StartShape::Resize { centred: reshape }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartShape {
    Keep,
    LeaveFullScreen,
    Unmaximise,
    Resize { centred: bool },
}

/// What a choice in the Mac's menus runs with the start window closed, its window hidden,
/// without showing it again: what opens a window of its own, or leaves, or changes only the
/// recents; and Close Window, the start window being closed already.
pub(crate) const OVER_NO_WINDOW: [ActionId; 6] = [
    ActionId::QUIT,
    ActionId::CLOSE_WINDOW,
    ActionId::SETTINGS,
    ActionId::SHOW_LOG,
    ActionId::SHOW_JOBS,
    ActionId::CLEAR_RECENT,
];

/// The actions' availability, `state`, with the main window as the start window
/// (`docs/gui.md`, The start window): as with a modeless dialog's window with the focus, the
/// view's keys rest and so do the items that act on the main window or its photo, and Close
/// Window closes it, but under a modal dialog or alert over it.
pub(crate) fn in_start(mut state: State) -> State {
    state.dialog = true;
    state.dialog_window |= !state.modal;
    state
}

/// Whether anything is open in `mirror`, a folder or a photo, opening, open or failed.
pub(crate) fn opened(mirror: &Mirror) -> bool {
    !matches!(mirror.folder.folder, folder::Folder::None)
        || !matches!(mirror.photo, PhotoState::None)
}

/// Whether the main window is the start window (`docs/gui.md`, The start window): never
/// while anything is `opened`; with nothing, it stays so once `shown`, and becomes so but
/// while what the system or a drop handed the app is still `looking`, or a modal dialog or
/// alert is over the main window (`modal`), as the refusal of what was handed over is. The
/// main window then shows with nothing open until it is answered: the one time it does.
pub(crate) fn shows_start(opened: bool, looking: bool, modal: bool, shown: bool) -> bool {
    !opened && (shown || !(looking || modal))
}
