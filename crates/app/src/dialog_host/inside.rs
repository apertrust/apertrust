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
//! Each modal card is on a panel over the dimmed view below the Toolbar, as a task's inside
//! the main window is (`task::Inside`): a scrim over the room below the Toolbar that takes
//! the presses meant for what is under it, and over it the panel, on the dialog's colour
//! with the popups' radius and shadow, holding the same content as in a window of its own
//! ([`super::draw`]) with the host's frame, its title and close, at its top on every
//! platform, the Mac's too, since no window's title bar holds them. One of each at a time,
//! as the host has them, the modal ones all in one area, so a press on a scrim never brings
//! a card under it to the top; a close takes effect at once, there being no sheet to slide
//! away, except where a field of the modal card on top has the keyboard: the card is then
//! drawn once more so the field commits what it holds ([`Inside::gone`]). Only the modal
//! card on top takes the keys, so Escape closes an alert and leaves the dialog under it.
//!
//! Every card but the jobs card is modal, Settings' on the Mac among them, the main window's actions held as
//! under a task inside it, its Toolbar at rest. Tab and Shift+Tab stay among the top card's
//! stops ([`Inside::keep_tab`]), and the modal card on top has the focus, only while the
//! main window has the system's, so Close Window closes it, or another window of the host
//! with the focus. A dialog the
//! person resizes, the log window, takes the room less the margin a task's panel has; any
//! other its content's size, measured as it is drawn, centred, a dialog larger than the
//! room scrolling inside its card. No place or size is kept. A dialog opening closes the
//! log card first, so that it is the card on top and takes the keys.
//!
//! **The jobs window's card** is modal to nothing (decision 94): with no scrim, in an area
//! of its own hung under the Toolbar's jobs spinner ([`hung`]), over the modal cards but an
//! alert, so the photo and the tools stay in use while it is open, the focus left to
//! whatever has it but where a key asked for it with no modal card open, its first stop
//! then taking the focus ([`Inside::open_jobs`]), and given back to what last had it off the card where the card
//! goes with the focus in it. Tab and F6 reach it as the main window's own ([`jobs_layer`]).
//! It is drawn here in Touch mode and on Android, as are the alerts on Android.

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

/// The cards' slots: the dialog, the jobs window, the log window, an alert. The modal ones
/// are drawn in that order, the last on top, and the jobs card after them, on top of all
/// but an alert.
const SLOTS: usize = 4;
const DIALOG: usize = 0;
const JOBS: usize = 1;
const LOG: usize = 2;
const ALERT: usize = 3;
/// The modal cards, in one area over their scrims, the last on top: all but the jobs card.
const MODAL: [usize; 3] = [DIALOG, LOG, ALERT];

/// A dialog drawn inside the main window.
struct Open {
    dialog: Box<dyn Dialog>,
    /// What had the focus in the main window as it was asked for, which takes it back; for
    /// the jobs card, what last had it off the card, which takes it back if the card goes
    /// with the focus in it.
    opener: Option<egui::Id>,
    /// Its card's size as the last frame drew it, which this one is centred by; none
    /// before its first frame, which measures it unseen.
    size: Option<egui::Vec2>,
    /// The jobs card's panel as the last frame drew it, F6's region for it; none for a
    /// modal card.
    panel: Option<egui::Rect>,
    /// It goes at the end of the next frame that draws it, a field of it having given up
    /// the keyboard to commit what it holds ([`Inside::gone`]).
    closing: bool,
    /// Whether its first stop takes the focus as it is next drawn in sight: the jobs card
    /// asked for from a key.
    first: bool,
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
        // first stop in it, follows; the jobs card, modal to nothing, leaves it where it is.
        let opener = (slot != JOBS)
            .then(|| main.memory(|m| m.focused()))
            .flatten();
        if let Some(opener) = opener {
            main.memory_mut(|m| m.surrender_focus(opener));
        }
        tracing::debug!(target: "gpu", "dialog {}: inside the window", dialog.id());
        self.open[slot] = Some(Open {
            dialog,
            opener,
            size: None,
            panel: None,
            closing: false,
            first: false,
        });
        self.main = Some(main.clone());
        main.request_repaint();
    }

    /// The card in `slot` goes, its dialog told, the focus given back after a dialog, and
    /// after the jobs card if the focus was in it. Where a field of the modal card on top
    /// had the keyboard as the cards were last drawn ([`super::typing`]), the card stays one
    /// more frame first, as a window does ([`super::settle`]), which its context, the main
    /// window's, cannot draw here: the field gives up the keyboard and the card is marked
    /// closing, so the next [`Inside::draw`] draws it once more, the field committing what
    /// it holds as leaving it does, a value it refuses dropped with no error, and closes it
    /// at that frame's end.
    fn gone(&mut self, slot: usize) {
        let top = self.top() == Some(slot);
        let Some(open) = self.open[slot].as_mut() else {
            return;
        };
        if let Some(main) = &self.main
            && top
            && !open.closing
            && super::typing(main)
        {
            main.memory_mut(|m| {
                if let Some(field) = m.focused() {
                    m.surrender_focus(field);
                }
            });
            open.closing = true;
            main.request_repaint();
            return;
        }
        let Some(mut open) = self.open[slot].take() else {
            return;
        };
        open.dialog.closing();
        let in_card = |main: &egui::Context| on_card(main, main.memory(|m| m.focused()));
        let jobs = slot == JOBS && self.main.as_ref().is_some_and(in_card);
        if slot == DIALOG || slot == LOG || jobs {
            self.closed = Some(Closed {
                opener: open.opener,
            });
        }
        if let Some(main) = &self.main {
            main.request_repaint();
        }
    }

    /// The card in `slot`, if open: modal, whatever its window's form would be, with the
    /// focus if it is the modal card on top and the main window has the system's, so Close
    /// Window closes it, not a card under it, and a window of the host's with the focus,
    /// the jobs window's, is the one it closes; but the jobs card modeless and never with
    /// the focus, the main window staying the person's to use.
    fn shown(&self, slot: usize) -> Option<Shown> {
        let main = (self.main.as_ref()).is_none_or(|main| main.input(|i| i.focused));
        let focused = main && self.top() == Some(slot);
        let shown = if slot == JOBS {
            Shown {
                form: Form::Modeless,
                focused: false,
            }
        } else {
            Shown {
                form: Form::Modal,
                focused,
            }
        };
        self.open[slot].as_ref().map(|_| shown)
    }

    /// The jobs card's panel as the last frame drew it, if it is open: a region of the main
    /// window's own for F6.
    pub fn jobs_panel(&self) -> Option<egui::Rect> {
        self.open[JOBS].as_ref().and_then(|open| open.panel)
    }

    /// The modal card on top, if one is open.
    fn top(&self) -> Option<usize> {
        MODAL
            .into_iter()
            .rev()
            .find(|slot| self.open[*slot].is_some())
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
    /// Toolbar, `below`, once a frame: the modal cards in one area of their own, each over
    /// a scrim of its own, the last on top; the jobs card in another, hung under the jobs
    /// spinner, `spinner`, where the Toolbar has one ([`hung`]), over the modal cards but an
    /// alert. Then does what the cards asked.
    pub fn draw(&mut self, main: &egui::Context, below: egui::Rect, spinner: Option<egui::Rect>) {
        let t = apertrust_ui::theme(main);
        let mut drawn = Vec::new();
        if let Some(top) = self.top() {
            drawn = self.modal(main, below, top, &t);
        }
        if let Some(open) = self.open[JOBS].as_mut() {
            let focused = main.memory(|m| m.focused());
            if focused.is_some() && !on_card(main, focused) {
                open.opener = focused;
            }
            let panel = hung(below, spinner, open.size, &t);
            open.panel = Some(panel);
            let card = egui::Area::new(jobs_area_id())
                .order(egui::Order::Middle)
                .fixed_pos(panel.min)
                .interactable(true)
                .show(main, |ui| {
                    // As large as its panel, so what is under it takes none of its presses.
                    ui.allocate_exact_size(panel.size(), egui::Sense::hover());
                    card(ui, JOBS, open, below, panel, &t)
                });
            if open.first
                && let Some(stop) = first_stop(main)
            {
                open.first = false;
                main.memory_mut(|m| m.request_focus(stop));
            }
            drawn.push((JOBS, card.inner));
            // Over whatever the person last pressed, an alert alone over it.
            let on_top = if self.open[ALERT].is_some() {
                area_id()
            } else {
                jobs_area_id()
            };
            main.move_to_top(egui::LayerId::new(egui::Order::Middle, on_top));
        }
        for (slot, drawn) in drawn {
            self.outputs.extend(drawn.outputs);
            let closing = self.open[slot].as_ref().is_some_and(|open| open.closing);
            if drawn.close || closing {
                self.gone(slot);
            }
        }
    }

    /// Draws the modal cards in one area over the room below the Toolbar, `below`, each over
    /// a scrim of its own, `top` the last, which alone takes the keys; returns what each
    /// asked.
    fn modal(
        &mut self,
        main: &egui::Context,
        below: egui::Rect,
        top: usize,
        t: &Theme,
    ) -> Vec<(usize, Drawn)> {
        let mut drawn = Vec::new();
        let cards = &mut self.open;
        egui::Area::new(area_id())
            .order(egui::Order::Middle)
            .fixed_pos(below.min)
            .interactable(true)
            .show(main, |ui| {
                // As large as the room, so nothing under it takes the pointer.
                ui.allocate_exact_size(below.size(), egui::Sense::hover());
                for slot in MODAL {
                    let Some(open) = cards[slot].as_mut() else {
                        continue;
                    };
                    // Its scrim takes the presses meant for a card under it, and does
                    // nothing with them; it is no stop for Tab.
                    ui.painter().rect_filled(below, 0.0, t.colors.scrim);
                    let scrim = egui::Sense::CLICK | egui::Sense::DRAG;
                    let _ = ui.interact(below, card_id(slot), scrim);
                    // A card under another takes no key: its keys, Escape's close among
                    // them, are the top card's.
                    let panel = panel(below, open.dialog.resize(), open.size);
                    let shown = if slot == top {
                        card(ui, slot, open, below, panel, t)
                    } else {
                        without_keys(main, || card(ui, slot, open, below, panel, t))
                    };
                    drawn.push((slot, shown));
                }
            });
        drawn
    }

    /// Runs `draw`, which draws what lies under the cards over the main window, `main`, a
    /// task inside it: without the keys while a modal card is open, as a card under another,
    /// the modal card on top taking them, Escape's close and Tab among them; the jobs card,
    /// modal to nothing, takes none from it.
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
            // The log card would be drawn over it and keep its keys; the jobs card, modal
            // to nothing, keeps none and stays.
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

    /// Opens the jobs card, or asks it again: asked for by the person (`focus`) from a key,
    /// the spinner's Space or Enter, View › Jobs's shortcut or a screen reader's press, never
    /// the pointer, its first stop takes the focus, as the host's window takes it coming to
    /// the front; a tap, the card opening by itself, or a key under a modal card, which keeps
    /// the keys, leaves the focus where it is.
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
            None => self.put(JOBS, Box::new(window.inside()), main),
        }
        let keyed = focus && self.top().is_none() && !main.input(|i| i.pointer.any_click());
        if keyed && let Some(open) = self.open[JOBS].as_mut() {
            open.first = true;
            main.request_repaint();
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

/// The area the jobs card is drawn in.
fn jobs_area_id() -> egui::Id {
    egui::Id::unique("jobs card inside the window")
}

/// The jobs card's layer, which Tab and F6 reach as the main window's own, the card being
/// modal to nothing (`actions::focus::window_layer`).
pub fn jobs_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Middle, jobs_area_id())
}

/// Whether `focused` is one of the jobs card's widgets, as this frame or the last drew it.
fn on_card(main: &egui::Context, focused: Option<egui::Id>) -> bool {
    focused.is_some_and(|id| {
        main.viewport(|v| {
            let widget = (v.this_pass.widgets.get(id)).or_else(|| v.prev_pass.widgets.get(id));
            widget.is_some_and(|w| w.layer_id == jobs_layer())
        })
    })
}

/// The jobs card's first stop as this frame drew it, the first of its widgets Tab reaches;
/// none while it is measured unseen.
fn first_stop(main: &egui::Context) -> Option<egui::Id> {
    main.viewport(|v| {
        (v.this_pass.widgets.get_layer(jobs_layer()))
            .find(|w| {
                w.enabled && w.visible && w.sense.is_focusable() && w.interact_rect.is_positive()
            })
            .map(|w| w.id)
    })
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

/// The jobs card's panel over the room below the Toolbar, `below` (decision 94): its
/// content's `size` as the last frame measured it, a hair under the Toolbar, its end on the
/// jobs spinner's, `spinner`, as a pull-down hangs from its button, else on the room's,
/// kept within the room less 24 points round it, past which it scrolls. Before its first
/// frame, which measures it unseen, at the room's start, so it is measured with all of it.
fn hung(
    below: egui::Rect,
    spinner: Option<egui::Rect>,
    size: Option<egui::Vec2>,
    t: &Theme,
) -> egui::Rect {
    let room = task::inset(below, egui::Vec2::ZERO);
    let top = below.top() + t.spacing.xxs;
    let Some(size) = size else {
        return egui::Rect::from_min_size(egui::pos2(room.left(), top), egui::Vec2::ZERO);
    };
    let size = size.min(room.size());
    let end = spinner.map_or(room.right(), |spinner| spinner.right());
    let end = end.min(room.right()).max(room.left() + size.x);
    egui::Rect::from_min_size(egui::pos2(end - size.x, top), size)
}

/// Draws `open`'s card in `ui`, an area over the room below the Toolbar, `below`, as the
/// card in `slot`: on `panel` with the popups' radius, never more than its margin, and
/// shadow, a hairline round it, the dialog in it with the host's frame.
fn card(
    ui: &mut egui::Ui,
    slot: usize,
    open: &mut Open,
    below: egui::Rect,
    panel: egui::Rect,
    t: &Theme,
) -> Drawn {
    let resizes = open.dialog.resize().is_some();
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
