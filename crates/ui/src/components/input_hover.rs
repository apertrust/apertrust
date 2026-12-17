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

//! What every text input shows under the pointer (`docs/gui.md`, A field's states): a
//! hairline border inside its edge, faded in over the theme's `motion.hover_ms`, on top of
//! whatever the well already does under the pointer (`FieldWell`'s lighter `sunken_hover`).
//!
//! One helper for `ValueField`, `TextField`, `PathField` and `FieldWell`, drawn as the focus
//! ring is but one point wide, inside the edge and in the neutral `input_hover_border`, so
//! it is never taken for focus. It stays while the input is edited with the pointer over
//! it, shows nothing on a disabled one and none at rest, and where the theme's motion is at
//! zero it comes and goes at once.

use egui::{Color32, Id, Painter, Rect, Stroke, StrokeKind, Ui};

use super::under_pointer;
use crate::{Theme, theme};

/// Where a text input stands under the pointer this frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InputHover {
    /// The pointer is over it, and it is enabled.
    pub hovered: bool,
    /// How far its border has faded in, from 0 to 1.
    amount: f32,
}

impl InputHover {
    /// The input `id` over `rect`, `enabled` or not and in an enabled `ui` or not, under the
    /// pointer or not. Ask it
    /// before the well is drawn, since the fill depends on it, and draw
    /// [`border`](Self::border) after the fill.
    pub fn of(ui: &Ui, id: Id, rect: Rect, enabled: bool) -> Self {
        let hovered = enabled && ui.is_enabled() && under_pointer(ui, rect, Some(id));
        let seconds = theme(ui.ctx()).motion.hover_ms / 1000.0;
        let amount = ui
            .ctx()
            .animate_bool_with_time(id.with("input hover"), hovered, seconds);
        Self { hovered, amount }
    }

    /// The well's fill for a field that lightens under the pointer while it is not
    /// `editing`: `sunken_hover` for `sunken`.
    pub fn lifted(self, editing: bool, t: &Theme) -> Color32 {
        if self.hovered && !editing {
            t.colors.sunken_hover
        } else {
            t.colors.sunken
        }
    }

    /// The border, a hairline inside `rect` at its corners' `radius`, in
    /// `input_hover_border` at the strength it has faded in to.
    pub fn border(self, painter: &Painter, rect: Rect, radius: f32, t: &Theme) {
        if self.amount > 0.0 {
            let colour = t.colors.input_hover_border.gamma_multiply(self.amount);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(t.shape.hairline, colour),
                StrokeKind::Inside,
            );
        }
    }
}
