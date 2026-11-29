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

//! A tool's rocker (decision 115; the wireframe's rocker preview board): whether a
//! processing tool is applied, at its header's start ([`super::Section::slot`]).
//!
//! It is `sizes.rocker_width` × `sizes.rocker_height`, 15 × 12, its corners nearly square,
//! its paddle two thirds of it and its blank one third, drawn in neutral greys alone, never
//! the accent: `rocker` for every line and the filled paddle, `rocker_ground` under the rest,
//! `rocker_mark` for I on the filled paddle. On its plate, under the pointer and pressed,
//! `text_secondary` takes `rocker`'s place, 3:1 against `button` and `button_pressed`. The
//! inner edge between paddle and blank is straight in every form, and the shape and the mark
//! carry the state, never colour alone.
//!
//! | Form | Drawn | Mark |
//! | --- | --- | --- |
//! | On | The paddle filled, on the right | I |
//! | Off | The paddle hollow, on the left, sharing the outline: only its inner edge drawn | O |
//! | Fixed | Filled end to end, at full strength | I |
//!
//! Its target is the header's slot, `sizes.section_slot` wide and `sizes.section_header`
//! high, 24 × 30, 44 square once Touch mode's tokens set `section_slot` and `section_header`
//! (decision 94, planned), with the quiet plate under the pointer and while pressed, only while
//! the pointer is inside it, and the shared focus ring round the rocker itself after a key. A click or Space reports a click,
//! which the caller turns into its command; the rocker holds no state. To screen readers it
//! is a toggle button with the name its caller gives, whatever its form, and its pressed
//! state. A fixed rocker is no button: it reports no click and takes no focus and no plate,
//! and is not in the tree, read with its header instead, whose click a click on it is; and
//! so is one its caller makes no button ([`Rocker::button`]), off for a tool every photo
//! runs while the history leaves it out. One that cannot run, while the photo takes no
//! edits, keeps its form and takes no click.

use egui::emath::GuiRounding as _;
use egui::{
    Color32, CornerRadius, Id, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, pos2, vec2,
};

use super::plate::{
    ButtonState, Plate, Touch, allocate, paint_focus, paint_plate, undimmed_painter,
};
use crate::{Theme, theme};

/// What a rocker shows: a switched tool on or off, or a tool every photo runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RockerForm {
    On,
    Off,
    /// Always applied: filled end to end, no button.
    Fixed,
}

impl RockerForm {
    pub const ALL: [RockerForm; 3] = [RockerForm::Off, RockerForm::On, RockerForm::Fixed];
}

pub struct Rocker<'a> {
    form: RockerForm,
    name: &'a str,
    enabled: bool,
    button: bool,
    state: Option<ButtonState>,
    id: Option<Id>,
}

impl<'a> Rocker<'a> {
    /// `name` is what screen readers say, translated, the same in every form ("Apply
    /// Vignetting"); a fixed rocker, no button, says nothing.
    pub fn new(form: RockerForm, name: &'a str) -> Self {
        Rocker {
            form,
            name,
            enabled: true,
            button: form != RockerForm::Fixed,
            state: None,
            id: None,
        }
    }

    /// Its id from `salt`, unique in the window, in place of one counted from what is drawn
    /// before it, so its focus and what screen readers know of it stay put as rows above it
    /// come and go.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id = Some(Id::unique(salt));
        self
    }

    /// One that cannot run keeps its form and takes no click, as every control of a tool
    /// while the photo takes no edits.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Whether it is a button: one that is not is drawn in its form as a fixed rocker is,
    /// with no plate, no focus and no click, and is not in the tree, a click on it its
    /// header's. Off and no button, a tool every photo runs while the history's end lies
    /// before its default step, which the history leaves out, not the edit (decision 115).
    /// A fixed rocker is never one.
    pub fn button(mut self, button: bool) -> Self {
        self.button = button && self.form != RockerForm::Fixed;
        self
    }

    /// Whether it is a button, as [`Self::button`] leaves it.
    pub fn is_button(&self) -> bool {
        self.button
    }

    /// Draws it in `state` whatever the pointer and the keys do, as the gallery shows each
    /// state.
    pub fn state(mut self, state: ButtonState) -> Self {
        self.state = Some(state);
        self
    }

    /// What it shows, as given.
    pub fn form(&self) -> RockerForm {
        self.form
    }

    /// Draws it in a slot of its own; the response is clicked when a click or Space asks
    /// to turn the tool on or off. A fixed rocker's, or one that is no button, never is.
    pub fn show(self, ui: &mut Ui) -> Response {
        let t = theme(ui.ctx());
        let size = vec2(t.sizes.section_slot, t.sizes.section_header);
        let inert = !self.button;
        let enabled =
            !inert && self.enabled && ui.is_enabled() && self.state != Some(ButtonState::Disabled);
        let (rect, response) = match self.id {
            _ if inert => ui.allocate_exact_size(size, Sense::hover()),
            None => allocate(ui, size, enabled),
            // A disabled one in a disabled scope, as `allocate` does it.
            Some(id) => {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let response = ui
                    .scope(|ui| {
                        if !enabled {
                            ui.disable();
                        }
                        ui.interact(rect, id, Sense::click())
                    })
                    .inner;
                (rect, response)
            }
        };
        if ui.is_rect_visible(rect) {
            let painter = &undimmed_painter(ui);
            let mut touch = Touch::of(ui.ctx(), &response, enabled, self.state);
            // Lit only while the pointer is inside it, not merely near it, as egui's hit slop
            // would have it.
            if self.state.is_none() && !response.contains_pointer() {
                touch.hovered = false;
                touch.pressed = false;
            }
            if !inert {
                paint_plate(painter, rect, Plate::Quiet, touch, &t);
            }
            let rocker = Rect::from_center_size(
                rect.center(),
                vec2(t.sizes.rocker_width, t.sizes.rocker_height),
            );
            let rocker = rocker.round_to_pixels(painter.pixels_per_point());
            // On its plate its grey is `text_secondary`, so its lines keep 3:1 there.
            let line = if touch.enabled && (touch.hovered || touch.pressed) {
                t.colors.text_secondary
            } else {
                t.colors.rocker
            };
            paint(painter, rocker, self.form, line, &t);
            if !inert {
                paint_focus(painter, rocker, radius(rocker), touch, &t);
            }
        }
        if !inert {
            let (name, on) = (self.name, self.form == RockerForm::On);
            response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, name));
        }
        response
    }
}

/// The board's units: the rocker is drawn on a grid 12 of them high.
fn unit(rocker: Rect) -> f32 {
    rocker.height() / 12.0
}

/// Its corners, 2 units: nearly square, so it never reads as a switch's round track.
fn radius(rocker: Rect) -> f32 {
    2.0 * unit(rocker)
}

/// The rocker in `rocker`, in `form`, after the board's drawing, its lines and filled paddle
/// `line`.
fn paint(painter: &Painter, rocker: Rect, form: RockerForm, line: Color32, t: &Theme) {
    let c = &t.colors;
    let u = unit(rocker);
    let r = radius(rocker);
    let paddle = rocker.width() * 2.0 / 3.0;
    // I, 1.5 units wide, its ends where the board's rounded ends reach.
    let stroke_i = |x: f32| {
        let x = painter.round_to_pixel_center(x);
        painter.line_segment(
            [
                pos2(x, rocker.top() + 2.65 * u),
                pos2(x, rocker.top() + 9.35 * u),
            ],
            Stroke::new(1.5 * u, c.rocker_mark),
        );
    };
    match form {
        RockerForm::Fixed => {
            painter.rect_filled(rocker, r, line);
            stroke_i(rocker.center().x);
        }
        RockerForm::On => {
            painter.rect_filled(rocker, r, c.rocker_ground);
            // The paddle on the right, its inner edge straight.
            let rounded = r.round() as u8;
            let corners = CornerRadius {
                nw: 0,
                sw: 0,
                ne: rounded,
                se: rounded,
            };
            let at = Rect::from_min_max(pos2(rocker.right() - paddle, rocker.top()), rocker.max);
            painter.rect_filled(at, corners, line);
            stroke_i(at.center().x);
        }
        RockerForm::Off => {
            painter.rect_filled(rocker, r, c.rocker_ground);
            // The paddle on the left, hollow: its inner edge alone, inside the outline.
            let x = painter.round_to_pixel_center(rocker.left() + paddle);
            painter.line_segment(
                [pos2(x, rocker.top() + u), pos2(x, rocker.bottom() - u)],
                Stroke::new(u, line),
            );
            let o = pos2(rocker.left() + paddle / 2.0, rocker.center().y);
            painter.circle_stroke(o, 2.1 * u, Stroke::new(1.2 * u, line));
        }
    }
    if form != RockerForm::Fixed {
        painter.rect_stroke(rocker, r, Stroke::new(u, line), StrokeKind::Inside);
    }
}
