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

//! The dialogs drawn inside the main window, where no second window can be made: on
//! Android, which gives an app one window (decision 122). Every dialog, the jobs and log
//! windows and the alerts the host draws elsewhere ([`super::alert_dialog`]) are drawn
//! here over the main window's view, each on a card over a dimmed backdrop that takes the
//! presses meant for what is under it, with the same content as in a window of its own
//! ([`super::draw`]), its title and close in the frame the host draws. One of each at a
//! time, as the host has them; a close takes effect at once, there being no sheet to slide
//! away. Only the card on top takes the keys, so Escape closes an alert and leaves the
//! dialog under it.
//!
//! This is the smallest form of Touch mode's dialogs inside the window (decision 94, step 5
//! of decision 122): no place or size is kept, and the cards take the content's size within
//! the window, a dialog larger than the window scrolling inside its card. The jobs
//! and log windows, modeless windows of their own on the desktop, are modal cards here for
//! now, the main window taking no press while one is up, and a dialog opening closes them
//! first, so that it is the card on top and takes the keys.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Wake, Waker};

use apertrust_ui::alert;
use apertrust_ui::components::Job;
use eframe::egui;

use super::alert_dialog::AlertDialog;
use super::{
    Answer, Ask, Closed, Dialog, Dialogs, Form, Handed, Output, Parent, Shown, dialog_mut, platform,
};
use crate::jobs;
use crate::log_window;
use crate::settings::Position;

/// The cards, the last drawn on top: the dialog, the jobs window, the log window, an alert.
const SLOTS: usize = 4;
const DIALOG: usize = 0;
const JOBS: usize = 1;
const LOG: usize = 2;
const ALERT: usize = 3;

/// A dialog drawn inside the main window.
struct Open {
    dialog: Box<dyn Dialog>,
    form: Form,
    /// What had the focus in the main window as it was asked for, which takes it back.
    opener: Option<egui::Id>,
}

/// The dialogs drawn inside the main window, as [`Dialogs`] has the host's.
#[derive(Default)]
pub struct Inside {
    open: [Option<Open>; SLOTS],
    outputs: Vec<Output>,
    closed: Option<Closed>,
    answer: Rc<Cell<Option<Answer>>>,
    /// The main window's context, which a dialog's content asks for frames through.
    main: Option<egui::Context>,
}

impl Inside {
    /// Opens `dialog` in `slot`, over the main window `main`.
    fn put(&mut self, slot: usize, mut dialog: Box<dyn Dialog>, main: &egui::Context) {
        let form = platform::form(dialog.form(main.os()), main.os());
        dialog.wake_with(Waker::from(Arc::new(Repaint(main.clone()))));
        let opener = main.memory(|m| m.focused());
        tracing::debug!(target: "gpu", "dialog {}: inside the window", dialog.id());
        self.open[slot] = Some(Open {
            dialog,
            form,
            opener,
        });
        self.main = Some(main.clone());
        main.request_repaint();
    }

    /// The card in `slot` goes, its dialog told, the focus given back after a dialog.
    fn gone(&mut self, slot: usize) {
        let Some(mut open) = self.open[slot].take() else {
            return;
        };
        open.dialog.closing();
        if slot != ALERT {
            self.closed = Some(Closed {
                opener: open.opener,
            });
        }
        if let Some(main) = &self.main {
            main.request_repaint();
        }
    }

    fn shown(&self, slot: usize) -> Option<Shown> {
        self.open[slot].as_ref().map(|open| Shown {
            form: open.form,
            focused: true,
        })
    }
}

impl Dialogs for Inside {
    fn open(&mut self, dialog: Box<dyn Dialog>, _: Option<Position>, main: &egui::Context) {
        if self.open[DIALOG].is_none() {
            // The jobs and log cards would be drawn over it and keep its keys.
            self.gone(JOBS);
            self.gone(LOG);
            self.put(DIALOG, dialog, main);
        }
    }

    fn shown(&self) -> Option<Shown> {
        self.shown(ALERT).or_else(|| self.shown(DIALOG))
    }

    fn alert_shown(&self) -> bool {
        self.open[ALERT].is_some()
    }

    fn raise(&mut self) {}

    fn closed(&mut self) -> Option<Closed> {
        self.closed.take()
    }

    fn outputs(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.outputs)
    }

    fn close(&mut self) {
        if self.open[ALERT].is_some() {
            self.gone(ALERT);
        } else {
            self.gone(DIALOG);
        }
    }

    fn hand(&mut self, handed: Handed) {
        if let Some(open) = self.open[DIALOG].as_mut()
            && open.dialog.hand(handed)
            && let Some(main) = &self.main
        {
            main.request_repaint();
        }
    }

    fn parent(&self) -> Option<Arc<dyn Parent>> {
        None
    }

    fn open_jobs(
        &mut self,
        window: jobs::Window,
        _: Option<Position>,
        main: &egui::Context,
        focus: bool,
    ) {
        match self.open[JOBS].as_mut() {
            Some(open) => {
                if let Some(shown) = dialog_mut::<jobs::Window>(&mut open.dialog) {
                    shown.again(window, focus);
                }
            }
            None => self.put(JOBS, Box::new(window), main),
        }
    }

    fn jobs_shown(&self) -> Option<Shown> {
        self.shown(JOBS)
    }

    fn set_jobs(&mut self, jobs: Vec<Job>) {
        if let Some(open) = self.open[JOBS].as_mut()
            && let Some(window) = dialog_mut::<jobs::Window>(&mut open.dialog)
        {
            window.set(jobs);
        }
    }

    fn jobs_menu(&mut self, job: u64, request: apertrust_ui::popup::Request) {
        if let Some(open) = self.open[JOBS].as_mut()
            && let Some(window) = dialog_mut::<jobs::Window>(&mut open.dialog)
        {
            window.open_menu(job, request);
        }
    }

    fn close_jobs(&mut self) {
        self.gone(JOBS);
    }

    fn open_log(&mut self, window: log_window::Window, _: Option<Position>, main: &egui::Context) {
        if self.open[LOG].is_none() {
            self.put(LOG, Box::new(window), main);
        }
    }

    fn log_shown(&self) -> Option<Shown> {
        self.shown(LOG)
    }

    fn close_log(&mut self) {
        self.gone(LOG);
    }

    fn ask(&mut self, request: &alert::Request, main: &egui::Context) -> Ask {
        if self.open[ALERT].is_some() {
            return Ask::Busy;
        }
        let dialog = AlertDialog::new(request, Rc::clone(&self.answer), main);
        self.put(ALERT, Box::new(dialog), main);
        Ask::Shown
    }

    fn answer(&mut self) -> Option<Answer> {
        self.answer.take()
    }

    fn draw(&mut self, main: &egui::Context) {
        let top = (0..SLOTS).rev().find(|slot| self.open[*slot].is_some());
        for slot in 0..SLOTS {
            let Some(open) = self.open[slot].as_mut() else {
                continue;
            };
            // A card under another takes no key: its keys, Escape's close among them, are
            // the top card's.
            let held = (Some(slot) != top).then(|| main.input_mut(|i| keys_out(&mut i.events)));
            let id = card_id(slot);
            let t = apertrust_ui::theme(main);
            let look = open.dialog.look(&t);
            let room = main.content_rect().size() * 0.9;
            let frame = egui::Frame::NONE
                .fill(look.background)
                .stroke(egui::Stroke::new(t.shape.hairline, t.colors.border))
                .corner_radius(t.shape.radius_large);
            let resizes = open.dialog.resize().is_some();
            let drawn = egui::Modal::new(id).frame(frame).show(main, |ui| {
                ui.set_max_size(room);
                if resizes {
                    ui.set_min_size(room * 0.8);
                }
                // A dialog laid out larger than the window, as Settings' is on a tablet, wider
                // in portrait and taller in landscape, scrolls inside its card; one that fits
                // keeps its size.
                egui::ScrollArea::both()
                    .id_salt("card")
                    .max_width(room.x)
                    .max_height(room.y)
                    .show(ui, |ui| super::draw(ui, open.dialog.as_mut()))
                    .inner
            });
            let drawn = drawn.inner;
            if let Some(held) = held {
                main.input_mut(|i| {
                    i.events.splice(0..0, held);
                });
            }
            self.outputs.extend(drawn.outputs);
            if drawn.close {
                self.gone(slot);
            }
        }
    }
}

/// The card in `slot`'s area.
fn card_id(slot: usize) -> egui::Id {
    egui::Id::unique("dialog inside the window").with(slot)
}

/// Takes the key presses and the text out of `events`, the rest left in order.
fn keys_out(events: &mut Vec<egui::Event>) -> Vec<egui::Event> {
    let (keys, rest) = std::mem::take(events)
        .into_iter()
        .partition(|event| matches!(event, egui::Event::Key { .. } | egui::Event::Text(_)));
    *events = rest;
    keys
}

/// Asks the main window for a frame from any thread, as a dialog's window's waker does.
struct Repaint(egui::Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}

#[cfg(test)]
mod tests;
