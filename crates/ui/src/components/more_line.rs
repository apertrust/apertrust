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
//! - The row is a panel line (`sizes.panel_line`) with 4 points above it: its words in
//!   `text_secondary` centred between its start and the chevron, a `divider` hairline on
//!   each side of them, and a chevron at the row's end on the value fields' end edge,
//!   pointing down while the rest is hidden, as the rows open below it, and up while it
//!   shows, as Less folds them back up. Where the words are too long, the hairlines go
//!   first, then the words are cut with …. It is never drawn as a collapsible group's
//!   header, whose words start the row and whose chevron points to the end. The whole row
//!   is the target and one focus stop, with the hover band across it under the pointer and
//!   the focus ring after a key; Enter or Space presses it.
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
            let side = Icon::ChevronDown.size();
            let chevron =
                Rect::from_center_size(pos2(row.right() - side / 2.0, middle), vec2(side, side));
            let font = FontId::proportional(t.text.body);
            let stroke = Stroke::new(t.shape.hairline, t.colors.divider);
            let y = painter.round_to_pixel_center(middle);
            // The words and what changed, one run centred between the row's start and the
            // chevron's gap, cut with … where too long; the hairline on each side of it,
            // gone before the words shrink.
            let (start, end) = (row.left(), chevron.left() - gap);
            let span = (end - start).max(0.0);
            let words = painter.layout_job(truncated(self.words, font.clone(), span, colour));
            let after = (span - words.size().x - gap).max(0.0);
            let changed = self
                .changed
                .filter(|_| after > 0.0)
                .map(|text| painter.layout_job(truncated(text, font.clone(), after, colour)));
            let run = words.size().x + changed.as_ref().map_or(0.0, |c| gap + c.size().x);
            let mut x = start + ((span - run) / 2.0).max(0.0);
            if x - gap > start {
                painter.hline(start..=x - gap, y, stroke);
            }
            for galley in std::iter::once(words).chain(changed) {
                let width = galley.size().x;
                painter.galley(pos2(x, middle - galley.size().y / 2.0), galley, colour);
                x += width + gap;
            }
            if x < end {
                painter.hline(x..=end, y, stroke);
            }
            // Down while the rest is hidden, as it opens below; up while it shows, as Less
            // folds it back up.
            let icon = if self.open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            };
            icon.paint(painter, chevron, colour);
            if response.has_focus() {
                focus_ring(painter, band, &t);
            }
        }
        response.clicked()
    }
}
