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

//! The Toolbar's Update button (decision 149; `docs/gui.md`, The Toolbar): shown while an
//! update waits, at the panel's end after the last item, fixed and no item of the list.
//! Unlike the Toolbar's other buttons, which have no border, it has a rounded border in the
//! accent colour, Lucide's `circle-arrow-down` and its word, both in the accent colour, the
//! word shown whether Toolbar labels is on or not. The app says whether it shows and what
//! its tooltip says ([`Toolbar::update`](super::Toolbar::update)); the Toolbar draws it,
//! folds it into » last and reports a press as [`ToolbarAction::Update`](super::ToolbarAction).

use egui::{FontId, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use super::{ACTION, ACTION_STROKE};
use crate::Tip as _;
use crate::components::plate::{ButtonState, Touch, paint_focus, undimmed_painter};
use crate::{Icon, theme, tr};

/// The item's id under », which the Toolbar reports as [`ToolbarAction::Update`](super::ToolbarAction).
pub(super) const ID: &str = "update";

/// The side the icon is drawn at, in points.
const ICON: f32 = 18.0;

/// What the app says of the button when an update waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateButton {
    tip: String,
    at_rest: bool,
}

impl UpdateButton {
    /// A button whose tooltip is `tip`, "Apertrust 0.2.0 is available".
    pub fn new(tip: impl Into<String>) -> Self {
        UpdateButton {
            tip: tip.into(),
            at_rest: false,
        }
    }

    /// Drawn at rest whatever the pointer does, as the Toolbar's other buttons are under a
    /// task inside the main window ([`Toolbar::at_rest`](super::Toolbar::at_rest)).
    pub fn at_rest(mut self, at_rest: bool) -> Self {
        self.at_rest = at_rest;
        self
    }

    /// The tooltip the button gives, for the item under » too.
    pub(super) fn tip(&self) -> &str {
        &self.tip
    }
}

/// The word of the button, "Update".
pub(super) fn word(ctx: &egui::Context) -> String {
    tr(ctx, "toolbar-update")
}

/// The button's width: its padding, icon, a gap and its word.
pub(super) fn width(ui: &Ui) -> f32 {
    let t = theme(ui.ctx());
    let font = FontId::proportional(t.text.body);
    let word = ui
        .painter()
        .layout_no_wrap(word(ui.ctx()), font, egui::Color32::PLACEHOLDER);
    2.0 * t.spacing.m + ICON + t.spacing.s + word.size().x
}

/// Draws the button in `room`, centred up and down at [`ACTION`] high, and says whether it
/// was pressed.
pub(super) fn show(ui: &mut Ui, button: &UpdateButton, room: Rect) -> egui::Response {
    let t = theme(ui.ctx());
    let name = word(ui.ctx());
    let rect = Rect::from_center_size(room.center(), vec2(room.width(), ACTION));
    let response = ui.allocate_rect(rect, Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = &undimmed_painter(ui);
        let rest = button.at_rest.then_some(ButtonState::Rest);
        let touch = Touch::of(ui.ctx(), &response, true, rest);
        let c = &t.colors;
        let fill = if touch.pressed {
            c.accent_pressed
        } else if touch.hovered {
            c.accent_hover
        } else {
            egui::Color32::TRANSPARENT
        };
        // Under the pointer the accent fills it and the word is the text on the accent.
        let ink = if touch.pressed || touch.hovered {
            c.text_on_accent
        } else {
            c.accent_text
        };
        painter.rect(
            rect,
            t.shape.radius,
            fill,
            Stroke::new(t.shape.hairline.max(1.0), c.accent),
            StrokeKind::Inside,
        );
        let icon = Rect::from_center_size(
            pos2(rect.left() + t.spacing.m + ICON / 2.0, rect.center().y),
            vec2(ICON, ICON),
        );
        Icon::Update.paint_stroked(painter, icon, ink, ACTION_STROKE);
        let font = FontId::proportional(t.text.body);
        let galley = painter.layout_no_wrap(name.clone(), font, ink);
        let at = pos2(
            icon.right() + t.spacing.s,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(at, galley, ink);
        paint_focus(painter, rect, t.shape.radius, touch, &t);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    response.tip(button.tip().to_owned())
}
