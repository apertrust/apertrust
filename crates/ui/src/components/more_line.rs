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

//! The line at the foot of a tool that shows main controls first (decision 152; `docs/gui.md`,
//! Main controls first): "More (5)" while the rest of the tool's rows are hidden, "Less" once
//! they show, after the tool's last row.
//!
//! - The row is a collapsible group's, a panel line (`sizes.panel_line`) with 4 points above
//!   it, its words in `text_secondary` at the start, a `divider` hairline after them and a
//!   chevron at the row's end on the value fields' end edge, pointing to the end while the
//!   rest is hidden and down while it shows. The whole row is the target and one focus stop,
//!   with the hover band across it under the pointer and the focus ring after a key; Enter
//!   or Space presses it.
//! - Hidden rows off their defaults add words after the first, "· 2 changed", in the same
//!   colour ([`MoreLine::changed`]); they are the caller's, said only while the rest is hidden.
//! - To screen readers it is a button with its open state, named as the caller says
//!   ([`MoreLine::name`]): "More, 5 hidden, 2 changed", or "Less".
//! - Whether the rest shows is the caller's, kept in settings, never in the edit: the line
//!   reports a press and keeps nothing.

use egui::{FontId, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use super::{focus_ring, truncated};
use crate::{Icon, theme};

pub struct MoreLine<'a> {
    words: &'a str,
    open: bool,
    changed: Option<&'a str>,
    name: Option<&'a str>,
}

impl<'a> MoreLine<'a> {
    /// `words` is translated: "More (5)" or "Less". `open` is the caller's: whether the rest
    /// of the tool's rows show.
    pub fn new(words: &'a str, open: bool) -> Self {
        MoreLine {
            words,
            open,
            changed: None,
            name: None,
        }
    }

    /// What it says after its words where hidden rows are off their defaults, translated:
    /// "· 2 changed".
    pub fn changed(mut self, changed: Option<&'a str>) -> Self {
        self.changed = changed;
        self
    }

    /// What screen readers call it, translated, in place of its words: "More, 5 hidden,
    /// 2 changed".
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    /// Draws the row; whether the user pressed it this frame.
    pub fn show(self, ui: &mut Ui) -> bool {
        let t = theme(ui.ctx());
        let id = ui.make_persistent_id("more line");
        ui.add_space(t.spacing.xs);
        let (row, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), t.sizes.panel_line),
            Sense::hover(),
        );
        let response = ui.interact(row, id, Sense::click());
        let name = self.name.unwrap_or(self.words);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_expanded(self.open));
        if ui.is_rect_visible(row) {
            let painter = ui.painter();
            let band = row.expand2(vec2(t.spacing.xs, 0.0));
            if response.hovered() {
                painter.rect_filled(band, t.shape.radius, t.colors.hover);
            }
            let colour = t.colors.text_secondary;
            let middle = row.center().y;
            let gap = t.spacing.s;
            let side = Icon::ChevronEnd.size();
            let chevron =
                Rect::from_center_size(pos2(row.right() - side / 2.0, middle), vec2(side, side));
            let font = FontId::proportional(t.text.body);
            let mut x = row.left();
            let end = chevron.left() - gap;
            for text in [Some(self.words), self.changed].into_iter().flatten() {
                let room = (end - gap - t.spacing.l - x).max(0.0);
                let galley = painter.layout_job(truncated(text, font.clone(), room, colour));
                let width = galley.size().x;
                painter.galley(pos2(x, middle - galley.size().y / 2.0), galley, colour);
                x += width + gap;
            }
            painter.hline(
                x..=end,
                painter.round_to_pixel_center(middle),
                Stroke::new(t.shape.hairline, t.colors.divider),
            );
            let icon = if self.open {
                Icon::ChevronDown
            } else {
                Icon::ChevronEnd
            };
            icon.paint(painter, chevron, colour);
            if response.has_focus() {
                focus_ring(painter, band, &t);
            }
        }
        response.clicked()
    }
}
