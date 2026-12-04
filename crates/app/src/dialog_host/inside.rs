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

//! The dialogs drawn inside the main window: in Touch mode, where every dialog opens there
//! (decisions 94 and 114), and on Android, which gives an app one window (decision 122).
//! Each is a card on a panel over the dimmed view below the Toolbar, as a task's inside the
//! main window is (`task::Inside`): a scrim over the room below the Toolbar that takes the
//! presses meant for what is under it, and over it the panel, on the dialog's colour with
//! the popups' radius and shadow, holding the same content as in a window of its own
//! ([`super::draw`]) with the host's frame, its title and close, at its top on every
//! platform, the Mac's too, since no window's title bar holds them. One of each at a time,
//! as the host has them, all in one area, so a press on a scrim never brings a card under
//! it to the top; a close takes effect at once, there being no sheet to slide away. Only
//! the card on top takes the keys, so Escape closes an alert and leaves the dialog under it.
//!
//! Every card is modal, Settings' on the Mac among them, the main window's actions held as
//! under a task inside it, its Toolbar at rest; but Android's jobs card keeps its window's
//! modeless form, modal to nothing, so Android's shortcuts are not held while it shows. Tab
//! and Shift+Tab stay among the top card's stops ([`Inside::keep_tab`]), and the top card
//! has the focus, only while the main window has the system's, so Close Window closes it,
//! or another window of the host with the focus. A dialog the person resizes, the log window, takes the room less the
//! margin a task's panel has; any other its content's size, measured as it is drawn,
//! centred, a dialog larger than the room scrolling inside its card. No place or size is
//! kept. In Touch mode on the desktop only the dialogs and the log window are drawn here; on
//! Android the jobs window and the alerts are too, and a dialog opening closes the jobs and
//! log cards first, so that it is the card on top and takes the keys.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Wake, Waker};

use apertrust_ui::components::{Job, focus_tab, wrapped_tab};
use apertrust_ui::{Theme, alert};
use eframe::egui::{self, UiBuilder};

use super::alert_dialog::AlertDialog;
use super::{
    Answer, Ask, Closed, Dialog, Dialogs, Drawn, Form, Handed, Output, Parent, Resize, Shown,
    dialog_mut,
};
use crate::jobs;
use crate::log_window;
use crate::settings::Position;
use crate::task;

/// The cards, the last drawn on top: the dialog, the jobs window, the log window, an alert.
const SLOTS: usize = 4;
const DIALOG: usize = 0;
const JOBS: usize = 1;
const LOG: usize = 2;
const ALERT: usize = 3;

/// A dialog drawn inside the main window.
struct Open {
    dialog: Box<dyn Dialog>,
    /// What had the focus in the main window as it was asked for, which takes it back.
    opener: Option<egui::Id>,
    /// Its card's size as the last frame drew it, which this one is centred by; none
    /// before its first frame, which measures it unseen.
    size: Option<egui::Vec2>,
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
        dialog.wake_with(Waker::from(Arc::new(Repaint(main.clone()))));
        // What had the focus behind lets go of it, so the card's own first focus, or Tab's
        // first stop in it, follows.
        let opener = main.memory(|m| m.focused());
        if let Some(opener) = opener {
            main.memory_mut(|m| m.surrender_focus(opener));
        }
        tracing::debug!(target: "gpu", "dialog {}: inside the window", dialog.id());
        self.open[slot] = Some(Open {
            dialog,
            opener,
            size: None,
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

    /// The card drawn on top, if any is open.
    fn top(&self) -> Option<usize> {
        (0..SLOTS).rev().find(|slot| self.open[*slot].is_some())
    }

    /// The card in `slot`, if open: modal, whatever its window's form would be, but the
    /// jobs window's, modeless as in its window; with the focus if it is the card on top
    /// and the main window has the system's, so Close Window closes it, not a card under
    /// it, and a window of the host's with the focus, the jobs window's, is the one it
    /// closes.
    fn shown(&self, slot: usize) -> Option<Shown> {
        let main = (self.main.as_ref()).is_none_or(|main| main.input(|i| i.focused));
        let focused = main && self.top() == Some(slot);
        let form = if slot == JOBS {
            Form::Modeless
        } else {
            Form::Modal
        };
        self.open[slot].as_ref().map(|_| Shown { form, focused })
    }

    /// Keeps Tab and Shift+Tab among the stops of the card on top, as a sheet does, before
    /// anything of the frame is drawn ([`wrapped_tab`]): egui's own move goes through the
    /// main window's whole context, under the scrim too. Its stops are what the last frame
    /// drew after its scrim, the cards under it drawn before. F6's regions rest under it.
    pub fn keep_tab(&self, main: &egui::Context) {
        let Some(top) = self.top() else {
            return;
        };
        let Some(forward) = main.input(|i| i.events.iter().rev().find_map(focus_tab)) else {
            return;
        };
        let layer = egui::LayerId::new(egui::Order::Middle, area_id());
        let scrim = card_id(top);
        let stops: Vec<egui::Id> = main.viewport(|viewport| {
            (viewport.prev_pass.widgets.get_layer(layer))
                .skip_while(|w| w.id != scrim)
                .filter(|w| w.enabled && w.sense.is_focusable() && w.interact_rect.is_positive())
                .map(|w| w.id)
                .collect()
        });
        let focused = main.memory(|m| m.focused());
        if let Some(target) = wrapped_tab(&stops, focused, forward) {
            main.memory_mut(|m| {
                m.move_focus(egui::FocusDirection::None);
                m.request_focus(target);
            });
        }
    }

    /// Draws what is open over the main window, whose context is `main`, below its
    /// Toolbar, `below`, once a frame, in one area of its own: each card over a scrim of
    /// its own, the last on top, and does what the cards asked.
    pub fn draw(&mut self, main: &egui::Context, below: egui::Rect) {
        let Some(top) = self.top() else {
            return;
        };
        let t = apertrust_ui::theme(main);
        let mut drawn = Vec::new();
        let cards = &mut self.open;
        egui::Area::new(area_id())
            .order(egui::Order::Middle)
            .fixed_pos(below.min)
            .interactable(true)
            .show(main, |ui| {
                // As large as the room, so nothing under it takes the pointer.
                ui.allocate_exact_size(below.size(), egui::Sense::hover());
                for (slot, open) in cards.iter_mut().enumerate() {
                    let Some(open) = open else {
                        continue;
                    };
                    // Its scrim takes the presses meant for a card under it, and does
                    // nothing with them; it is no stop for Tab.
                    ui.painter().rect_filled(below, 0.0, t.colors.scrim);
                    let scrim = egui::Sense::CLICK | egui::Sense::DRAG;
                    let _ = ui.interact(below, card_id(slot), scrim);
                    // A card under another takes no key: its keys, Escape's close among
                    // them, are the top card's.
                    let shown = if slot == top {
                        card(ui, slot, open, below, &t)
                    } else {
                        without_keys(main, || card(ui, slot, open, below, &t))
                    };
                    drawn.push((slot, shown));
                }
            });
        for (slot, drawn) in drawn {
            self.outputs.extend(drawn.outputs);
            if drawn.close {
                self.gone(slot);
            }
        }
    }

    /// Runs `draw`, which draws what lies under the cards over the main window, `main`, a
    /// task inside it: without the keys while a card is open, as a card under another, the
    /// card on top taking them, Escape's close and Tab among them.
    pub fn under<R>(&self, main: &egui::Context, draw: impl FnOnce() -> R) -> R {
        if self.top().is_some() {
            without_keys(main, draw)
        } else {
            draw()
        }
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
}

/// The area the cards are drawn in.
fn area_id() -> egui::Id {
    egui::Id::unique("dialogs inside the window")
}

/// The scrim under the card in `slot`.
fn card_id(slot: usize) -> egui::Id {
    egui::Id::unique("dialog inside the window").with(slot)
}

/// The panel of a card over the room below the Toolbar, `below`: for a dialog the person
/// resizes (`resize`), the room less the margin a task's panel has, from its least
/// ([`task::inset`]); for any other its content's `size` as the last frame measured it,
/// centred, never more than the room less 24 points round it, past which it scrolls.
fn panel(below: egui::Rect, resize: Option<Resize>, size: Option<egui::Vec2>) -> egui::Rect {
    if let Some(resize) = resize {
        return task::inset(below, resize.least);
    }
    let room = task::inset(below, egui::Vec2::ZERO);
    egui::Rect::from_center_size(below.center(), size.unwrap_or_default().min(room.size()))
}

/// Draws `open`'s card in `ui`, the area over the room below the Toolbar, `below`, as the
/// card in `slot`: on its [`panel`] with the popups' radius, never more than its margin,
/// and shadow, a hairline round it, the dialog in it with the host's frame.
fn card(ui: &mut egui::Ui, slot: usize, open: &mut Open, below: egui::Rect, t: &Theme) -> Drawn {
    let resizes = open.dialog.resize().is_some();
    let panel = panel(below, open.dialog.resize(), open.size);
    let margin = ((below.size() - panel.size()) / 2.0).min_elem();
    let radius = t.shape.popup_radius.min(margin);
    let look = open.dialog.look(t);
    let painter = ui.painter();
    painter.add(task::panel_shadow(t, 1.0).as_shape(panel, radius));
    painter.rect(
        panel,
        radius,
        look.background,
        egui::Stroke::new(t.shape.hairline, t.colors.border),
        egui::StrokeKind::Inside,
    );
    // A content's size is measured over all the room it may take, from its panel's corner,
    // and its first frame unseen, so it is centred by the size it takes.
    let room = task::inset(below, egui::Vec2::ZERO);
    let (most, mut builder) = if resizes {
        (panel.size(), UiBuilder::new().max_rect(panel))
    } else {
        let grown = egui::Rect::from_min_max(panel.min, room.max.max(panel.max));
        (room.size(), UiBuilder::new().max_rect(grown))
    };
    builder = builder.id_salt(card_id(slot).with("card"));
    if open.size.is_none() && !resizes {
        builder = builder.sizing_pass().invisible();
    }
    let mut inner = ui.new_child(builder);
    inner.set_clip_rect(room.union(panel).intersect(ui.clip_rect()));
    let scrolled = egui::ScrollArea::both()
        .id_salt("card")
        .max_width(most.x)
        .max_height(most.y)
        .show(&mut inner, |ui| {
            if resizes {
                ui.set_min_size(most);
            }
            super::draw_in(ui, open.dialog.as_mut(), true)
        });
    // The content's own size, not the scroll area's, whose bars come and go over frames.
    let size = scrolled.content_size;
    if !resizes && open.size != Some(size) {
        open.size = Some(size);
        ui.ctx().request_repaint();
    }
    scrolled.inner
}

/// Runs `draw` with the key presses and the text out of `main`'s input, put back first
/// after it: what is drawn under the card on top, which takes the keys.
fn without_keys<R>(main: &egui::Context, draw: impl FnOnce() -> R) -> R {
    let held = main.input_mut(|i| keys_out(&mut i.events));
    let drawn = draw();
    main.input_mut(|i| {
        i.events.splice(0..0, held);
    });
    drawn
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
