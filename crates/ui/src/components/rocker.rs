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
//! It is `sizes.rocker_width` × `sizes.rocker_height`, 18 × 12, drawn by fill alone as the
//! Switch is, with no outline: a track and on it a paddle two thirds as wide, flush, the
//! track's full height, every corner of both rounded 2 of its 12 units, nearly square. At
//! rest and focused the paddle is `text` while the tool is applied, On and Fixed, and the
//! dimmer `rocker` while it is Off, so the tools applied stand out down the panel, with
//! `rocker_mark` for I and O on it. Under the pointer, held down and disabled it takes the
//! colours the header's icon buttons' icons take, as ↺, presets and ⋯ do (`IconButton`,
//! decision 81): `text_strong`, `accent_text` and `text_disabled`. The track follows
//! the Switch's but in two states, as `track` says. The shape and the mark carry the state, never colour or
//! brightness alone.
//!
//! | Form | Drawn | Mark |
//! | --- | --- | --- |
//! | On | The paddle on the right, on a `button` track | I |
//! | Off | On mirrored: the paddle on the left, on a `sunken` track, O on it in I's stroke and colour | O |
//! | Fixed | Filled end to end, at full strength | I |
//!
//! A setting, Accent colour on rockers, draws an On rocker's paddle in the accent
//! ([`Rocker::accent`]), which a processing tool's header asks for, History's never: `accent`
//! at rest and focused, `accent_hover` under the pointer, `accent_pressed` held down and
//! `text_disabled` disabled, I on it in `text_on_accent`, `rocker_mark` while disabled. The
//! track, Off and Fixed stay as they are. The accent paddle is not held to 3:1 on its
//! track, since the accent, which the person may choose, decides it; its position and its I
//! still say On.
//!
//! High contrast, whose plates have an edge (`button_edge`), outlines the rocker in the
//! paddle's colour over `rocker_ground` instead, the paddle rounded as in the other themes.
//!
//! Its target is the header's slot, `sizes.section_slot` wide and `sizes.section_header`
//! high, 24 × 34, and 44 × 48 in Touch mode's tokens (decision 94), the rocker 18 × 12
//! inside either. Like the header's icon buttons it draws no plate in any state: lit
//! only while the pointer is inside it, high contrast's `button_edge` round the slot under
//! the pointer and held down, and the shared focus ring round the slot after a key. A click
//! or Space reports a click, which the caller turns into its command; the rocker holds no
//! state. To screen readers it
//! is a toggle button with the name its caller gives, whatever its form, and its pressed
//! state. A fixed rocker is no button: it reports no click, takes no focus and is never lit,
//! and is not in the tree, read with its header instead, whose click a click on it is; and
//! so is one its caller makes no button ([`Rocker::button`]), off for an always-on tool the
//! photo does not run. One that cannot run, while the photo takes no
//! edits, keeps its form, drawn disabled as an icon button is, and takes no click.

use egui::emath::GuiRounding as _;
use egui::{
    Color32, Id, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, vec2,
};

use super::icon_button;
use super::plate::{ButtonState, Touch, allocate, paint_focus, undimmed_painter};
use crate::{Theme, theme};

/// What a rocker shows: a tool on or off, or an always-on tool (decision 115).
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
    size: Option<Vec2>,
    accent: bool,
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
            size: None,
            accent: false,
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
    /// header's. Off and no button, an always-on tool the photo does not run (decision
    /// 115). A fixed rocker is never one.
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

    /// Its slot's size, in place of the header's slot (`section_slot` × `section_header`),
    /// as a History line's end gives it, the rocker centred in it.
    pub fn size(mut self, size: Vec2) -> Self {
        self.size = Some(size);
        self
    }

    /// Draws an On rocker's paddle in the accent, I on it in `text_on_accent`, as Settings'
    /// Accent colour on rockers asks of a processing tool's header: `accent` at rest and
    /// focused, `accent_hover` under the pointer, `accent_pressed` held down and
    /// `text_disabled` disabled, as it is without. Off and Fixed are never drawn so.
    pub fn accent(mut self, accent: bool) -> Self {
        self.accent = accent;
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
        let size = (self.size).unwrap_or(vec2(t.sizes.section_slot, t.sizes.section_header));
        let inert = !self.button;
        let enabled =
            !inert && self.enabled && ui.is_enabled() && self.state != Some(ButtonState::Disabled);
        let (rect, response) = match self.id {
            _ if inert => ui.allocate_exact_size(size, Sense::hover()),
            None => allocate(ui, size, enabled),
            // A disabled one in a disabled child, as `allocate` does it, but one that takes no
            // room of its own, so the slot stays as high as the header.
            Some(id) => {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
                if !enabled {
                    child.disable();
                }
                (rect, child.interact(rect, id, Sense::click()))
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
            // As the header's icon buttons (`IconButton`): no plate, high contrast's edge round
            // it under the pointer and held down, the other themes' transparent.
            let touched = touch.enabled && (touch.hovered || touch.pressed);
            if touched && t.colors.button_edge.a() > 0 {
                painter.rect_stroke(
                    rect,
                    t.shape.radius,
                    Stroke::new(t.shape.hairline, t.colors.button_edge),
                    StrokeKind::Inside,
                );
            }
            let rocker = Rect::from_center_size(
                rect.center(),
                vec2(t.sizes.rocker_width, t.sizes.rocker_height),
            );
            let rocker = rocker.round_to_pixels(painter.pixels_per_point());
            // The paddle at rest and focused, and for one that is no button, fixed or off
            // where the photo does not run it, never lit or drawn disabled: `text` while
            // applied, the dimmer `rocker` while off. Else lit as an icon button's icon is
            // under the pointer, held down and disabled.
            let lit = touch.hovered || touch.pressed || !touch.enabled;
            // An On paddle in the accent where asked; the mark on it then `text_on_accent`,
            // but on a paddle disabled, which is `text_disabled`.
            let accented = self.accent && self.form == RockerForm::On;
            let paddle = if inert || !lit {
                match self.form {
                    RockerForm::On if accented => t.colors.accent,
                    RockerForm::On | RockerForm::Fixed => t.colors.text,
                    RockerForm::Off => t.colors.rocker,
                }
            } else if accented && touch.enabled && touch.pressed {
                t.colors.accent_pressed
            } else if accented && touch.enabled {
                t.colors.accent_hover
            } else {
                icon_button::colour(&t, touch, icon_button::On::Off)
            };
            let mark = if accented && (inert || touch.enabled) {
                t.colors.text_on_accent
            } else {
                t.colors.rocker_mark
            };
            let track = track(&t, self.form, touch, inert);
            paint(painter, rocker, self.form, (paddle, mark), track, &t);
            if !inert {
                paint_focus(painter, rect, t.shape.radius, touch, &t);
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

/// Its corners and its paddle's, 2 units: nearly square, so it never reads as a switch's
/// round track.
fn radius(rocker: Rect) -> f32 {
    2.0 * unit(rocker)
}

/// The track under the paddle, after the Switch's (`switch.rs`): `sunken` Off and `button`
/// On, `button_hover` On under the pointer and `button_pressed` held down. It differs in two
/// states: Off under the pointer it is `sunken_hover`, where the Switch's stays `sunken`;
/// and disabled it is `sunken` On too, where the Switch's is `button`, since `text_disabled`
/// reads at 3:1 on `sunken` and not on `button`. One that is no button is at rest. High contrast's, whose plates have an edge, is
/// `rocker_ground`, the paddle's colour outlining it.
fn track(t: &Theme, form: RockerForm, touch: Touch, inert: bool) -> Color32 {
    let c = &t.colors;
    let on = form != RockerForm::Off;
    if c.button_edge.a() > 0 {
        c.rocker_ground
    } else if !inert && !touch.enabled {
        c.sunken
    } else if !inert && touch.pressed {
        c.button_pressed
    } else if !inert && touch.hovered && on {
        c.button_hover
    } else if !inert && touch.hovered {
        c.sunken_hover
    } else if on {
        c.button
    } else {
        c.sunken
    }
}

/// The rocker in `rocker`, in `form`, after the board's drawing: its paddle `paddle` with I or
/// O `mark` on it, on its track `track`, flush and rounded on every corner, and in high contrast outlined in
/// `paddle`.
fn paint(
    painter: &Painter,
    rocker: Rect,
    form: RockerForm,
    (paddle, mark): (Color32, Color32),
    track: Color32,
    t: &Theme,
) {
    let c = &t.colors;
    let u = unit(rocker);
    let r = radius(rocker);
    let width = rocker.width() * 2.0 / 3.0;
    // I, 1.5 units wide, its ends where the board's rounded ends reach.
    let stroke_i = |x: f32| {
        let x = painter.round_to_pixel_center(x);
        painter.line_segment(
            [
                pos2(x, rocker.top() + 2.65 * u),
                pos2(x, rocker.top() + 9.35 * u),
            ],
            Stroke::new(1.5 * u, mark),
        );
    };
    match form {
        RockerForm::Fixed => {
            painter.rect_filled(rocker, r, paddle);
            stroke_i(rocker.center().x);
        }
        RockerForm::On => {
            painter.rect_filled(rocker, r, track);
            // The paddle on the right, the track's full height.
            let at = Rect::from_min_max(pos2(rocker.right() - width, rocker.top()), rocker.max);
            painter.rect_filled(at, r, paddle);
            stroke_i(at.center().x);
        }
        RockerForm::Off => {
            painter.rect_filled(rocker, r, track);
            // On mirrored: the paddle on the left, O on it in I's stroke and colour, its
            // outer edge as high as I, 6.7 units.
            let at = Rect::from_min_max(rocker.min, pos2(rocker.left() + width, rocker.bottom()));
            painter.rect_filled(at, r, paddle);
            let ring = Stroke::new(1.5 * u, mark);
            painter.circle_stroke(at.center(), (3.35 - 0.75) * u, ring);
        }
    }
    // Only high contrast, whose plates have an edge, outlines it.
    if form != RockerForm::Fixed && c.button_edge.a() > 0 {
        painter.rect_stroke(rocker, r, Stroke::new(u, paddle), StrokeKind::Inside);
    }
}
