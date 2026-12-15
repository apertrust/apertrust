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

//! A section's tabs: plain text over a thin line, each tab as wide as its name with a little
//! room at each end, one after another from the row's start, the chosen one SemiBold and
//! underlined (a tool's content tabs, a scope's views). When the row is too narrow for
//! them, that room shrinks first, then the names in proportion to their widths, none below
//! its first two characters and an ellipsis ([`super::shrink`]), each cut at its end with
//! one, on one line. A tab may show a dot after its name, saying its content is set
//! ([`Tabs::marked`]). With no tab it draws the line alone, for the Show as switch's row on a
//! tool with one untitled tab.

use egui::{FontFamily, FontId, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use super::shrink::{Shrinkable, shares};
use super::{focus_ring, truncated};
use crate::Tip as _;
use crate::touch;
use crate::{fonts, theme, translator};

pub struct Tabs<'a> {
    name: &'a str,
    tabs: &'a [&'a str],
    selected: usize,
    /// The tabs that cannot be chosen, by index, and their tooltip.
    disabled: &'a [usize],
    disabled_tip: &'a str,
    /// The tabs that show a dot after their name, by index.
    marked: &'a [usize],
    /// Each tab's tooltip, by index, empty for none.
    tips: &'a [&'a str],
    /// How far the row reaches out before the content's edge (see [`Tabs::hang`]).
    hang: f32,
}

/// The line under the chosen tab's name: thin, so the accent stays quiet.
const UNDERLINE: f32 = 1.0;

/// The dot after a marked tab's name, as a closed group's after its title.
const DOT_RADIUS: f32 = 2.5;

impl<'a> Tabs<'a> {
    /// `name` is the tab list's name for screen readers; the tabs are translated.
    pub fn new(name: &'a str, tabs: &'a [&'a str], selected: usize) -> Self {
        Tabs {
            name,
            tabs,
            selected,
            disabled: &[],
            disabled_tip: "",
            marked: &[],
            tips: &[],
            hang: 0.0,
        }
    }

    /// The row starts `hang` points before the content's edge, where the caller put it, so
    /// that a first tab with that much padding has its name on the edge; the line under
    /// the tabs starts at the edge. A section hangs its tabs by their padding.
    pub fn hang(mut self, hang: f32) -> Self {
        self.hang = hang;
        self
    }

    /// The tabs that cannot be chosen yet, by index, drawn disabled as an action that
    /// cannot run is, with `tip`, translated, as their tooltip.
    pub fn disabled(mut self, tabs: &'a [usize], tip: &'a str) -> Self {
        self.disabled = tabs;
        self.disabled_tip = tip;
        self
    }

    /// The tabs, by index, whose content is set, as the caller reads it: a dot after the
    /// name, as a closed group shows after its title, and "set" to screen readers.
    pub fn marked(mut self, tabs: &'a [usize]) -> Self {
        self.marked = tabs;
        self
    }

    /// Each tab's tooltip, by index, translated, saying what the tab holds; empty, or
    /// past the list's end, for none. A shrunk tab's tooltip says its name whole first.
    pub fn tips(mut self, tips: &'a [&'a str]) -> Self {
        self.tips = tips;
        self
    }

    /// Returns the tab the user chose this frame.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let t = theme(ui.ctx());
        // The tab strip is a row high, 26 points, more where the type needs it.
        let height = t.sizes.row;
        let (row, list) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // With no tab, the row is the switch's alone, and no list of tabs to a screen reader.
        if !self.tabs.is_empty() {
            list.widget_info(|| WidgetInfo::labeled(Role::TabList, true, self.name));
        }
        let painter = ui.painter();
        painter.hline(
            row.left() + self.hang..=row.right(),
            row.bottom() - t.shape.hairline / 2.0,
            egui::Stroke::new(t.shape.hairline, t.colors.divider),
        );
        let font = |on: bool| {
            let family = if on {
                FontFamily::Name(fonts::SEMIBOLD.into())
            } else {
                FontFamily::Proportional
            };
            FontId::new(t.text.body, family)
        };
        // Each name is measured as the chosen tab draws it, SemiBold, so choosing another
        // tab moves none of them.
        let names: Vec<Shrinkable> = self
            .tabs
            .iter()
            .map(|&name| Shrinkable::of(ui.painter(), name, &font(true)))
            .collect();
        // Each tab has its padding at both ends: 8 points while the row has room, the
        // leftover room staying empty after the last tab; less, all tabs alike, down to 4,
        // when it hasn't. Only then do the names shrink, in proportion to their widths, as
        // a dropdown row's label and option share theirs (darktable's `label / (label +
        // value)`), none below its first two characters and an ellipsis.
        // A marked tab's dot keeps its room after the name, whatever the names shrink to.
        let dot_room = 2.0 * DOT_RADIUS + t.spacing.xs;
        let dot = |i: usize| {
            if self.marked.contains(&i) {
                dot_room
            } else {
                0.0
            }
        };
        let dots: f32 = (0..self.tabs.len()).map(dot).sum();
        let room = row.width() - dots;
        let names_width: f32 = names.iter().map(|name| name.width).sum();
        let ends = 2.0 * self.tabs.len() as f32;
        let (padding, name_widths) = if self.tabs.is_empty() {
            (0.0, Vec::new())
        } else if names_width + ends * t.spacing.xs <= room {
            (
                ((room - names_width) / ends).min(t.spacing.m),
                names.iter().map(|name| name.width).collect(),
            )
        } else {
            (t.spacing.xs, shares(&names, room - ends * t.spacing.xs))
        };
        let set = translator(ui.ctx()).text("section-tab-set");
        let mut start = row.left();
        let mut chosen = None;
        for (i, ((&name, whole), &name_width)) in
            self.tabs.iter().zip(&names).zip(&name_widths).enumerate()
        {
            let marked = dot(i);
            let width = name_width + marked + 2.0 * padding;
            let rect = Rect::from_min_size(pos2(start, row.top()), vec2(width, height));
            start += width;
            let enabled = !self.disabled.contains(&i);
            let sense = if enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(rect, list.id.with(i), sense);
            touch::disabled(&response, !enabled);
            let on = i == self.selected;
            let colour = if !enabled {
                t.colors.text_disabled
            } else if on || response.hovered() {
                t.colors.text
            } else {
                t.colors.text_secondary
            };
            // One line: a shrunk tab's name is cut at its end with an ellipsis, and its
            // tooltip says it whole, as screen readers do.
            let room = if name_width < whole.width {
                name_width
            } else {
                f32::INFINITY
            };
            let galley = ui
                .painter()
                .layout_job(truncated(name, font(on), room, colour));
            let elided = galley.elided;
            let label = galley.size();
            let at = rect.center() - vec2(marked / 2.0, 0.0) - label / 2.0;
            ui.painter_at(rect).galley(at, galley, colour);
            if marked > 0.0 {
                let centre = pos2(at.x + label.x + t.spacing.xs + DOT_RADIUS, rect.center().y);
                ui.painter_at(rect)
                    .circle_filled(centre, DOT_RADIUS, colour);
            }
            if on {
                let x = rect.center().x - marked / 2.0;
                let half = (label.x / 2.0 + t.spacing.xs).min(width / 2.0);
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        pos2(x - half, rect.bottom() - UNDERLINE),
                        pos2(x + half, rect.bottom()),
                    ),
                    0.0,
                    t.colors.accent,
                );
            }
            if response.has_focus() {
                focus_ring(ui.painter(), rect.shrink(2.0), &t);
            }
            response.widget_info(|| WidgetInfo::selected(Role::Tab, enabled, on, name));
            if marked > 0.0 {
                ui.ctx()
                    .accesskit_node_builder(response.id, |node| node.set_description(set.clone()));
            }
            let tip = self.tips.get(i).copied().filter(|tip| !tip.is_empty());
            let response = match (enabled, elided, tip) {
                (true, false, None) => response,
                (true, false, Some(tip)) => response.tip(tip),
                (true, true, None) => response.tip(name),
                (true, true, Some(tip)) => response.tip(format!("{name}\n{tip}")),
                (false, false, _) => response.tip(self.disabled_tip),
                (false, true, _) => response.tip(format!("{name}\n{}", self.disabled_tip)),
            };
            if enabled && response.clicked() && !on {
                chosen = Some(i);
            }
        }
        chosen
    }
}
