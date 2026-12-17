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

//! A choice of one icon among many, in a settings row: a box `sizes.setting_control` high,
//! `sunken` as a text field is, with the chosen icon in `text_strong` at its start and ⌄ in
//! `text_secondary` at its end. It opens the grid popup ([`popup::Kind::Grid`]) with every
//! icon in rows, the chosen one on `list_chosen`; a click, Space, Enter or ↓ opens it, and
//! a click again closes it. Each icon's words are its cell's tooltip and accessible name.
//! To screen readers it is a combo box named by the row's label, the icon's words its
//! value.

use egui::{Key, Rect, Ui, pos2, vec2};

use super::super::field_inset;
use super::super::plate::{allocate, undimmed_painter};
use super::combo::{describe, paint_end};
use super::{dimmed, paint_well};
use crate::Tip as _;
use crate::popup::{self, Answer, Item};
use crate::{Icon, theme};

pub struct IconChoice<'a> {
    name: &'a str,
    /// Every icon the grid offers, in order, with its words, translated.
    icons: &'a [(Icon, &'a str)],
    /// The chosen icon's index among them, none where the icon shown is not one of them.
    selected: Option<usize>,
    /// The icon the box shows, which the grid need not offer.
    shown: Icon,
    columns: usize,
}

impl<'a> IconChoice<'a> {
    /// `name` is the row's label and `icons` the grid's cells, each an icon and its words,
    /// laid out `columns` to a row; `shown` is the icon the box holds and `selected` its
    /// index among `icons`, if it is one.
    pub fn new(
        name: &'a str,
        icons: &'a [(Icon, &'a str)],
        columns: usize,
        shown: Icon,
        selected: Option<usize>,
    ) -> Self {
        IconChoice {
            name,
            icons,
            selected,
            shown,
            columns,
        }
    }

    /// The box's width: just room for the icon and the chevron.
    pub fn width(t: &crate::Theme) -> f32 {
        let side = Icon::Sliders.size().min(Self::side(t));
        2.0 * field_inset(t) + side + t.spacing.s + Icon::ChevronDown.size()
    }

    /// The icon's side in the box: its own size, in the box's height less a margin.
    fn side(t: &crate::Theme) -> f32 {
        t.sizes.setting_control - 2.0 * t.spacing.xxs
    }

    /// Draws it at the start of `ui`'s width; returns the index of the icon chosen this
    /// frame.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let t = theme(ui.ctx());
        let enabled = ui.is_enabled();
        let size = vec2(Self::width(&t), t.sizes.setting_control);
        let (rect, response) = allocate(ui, size, enabled);
        let id = response.id;
        let inset = field_inset(&t);
        let words = self
            .icons
            .iter()
            .find(|(icon, _)| *icon == self.shown)
            .map_or_else(|| self.shown.name(), |(_, words)| *words);
        if ui.is_rect_visible(rect) {
            let painter = undimmed_painter(ui);
            paint_well(&painter, rect, &t);
            let middle = rect.center().y;
            let side = self.shown.size().min(Self::side(&t));
            self.shown.paint(
                &painter,
                Rect::from_center_size(
                    pos2(rect.left() + inset + side / 2.0, middle),
                    vec2(side, side),
                ),
                dimmed(&t, enabled, t.colors.text_strong),
            );
            paint_end(&painter, rect, &t, enabled, response.has_focus());
        }
        describe(&response, enabled, self.name, words);
        // The grid: a click, Space, Enter or ↓ opens it, and a click closes it again. ↓ is
        // consumed, so egui's focus does not move down too.
        let grid = id.with("grid");
        let open = popup::is_open(ui.ctx(), grid);
        let down = enabled
            && response.has_focus()
            && !open
            && ui.input_mut(|i| super::super::steps::plain(i, Key::ArrowDown));
        if enabled && (response.clicked() || down) {
            if open {
                popup::close(ui.ctx(), grid);
            } else {
                let cells = self
                    .icons
                    .iter()
                    .enumerate()
                    .map(|(i, (icon, words))| {
                        let item = Item::new(i.to_string(), *words).radio(self.selected == Some(i));
                        (item, *icon)
                    })
                    .collect();
                let request = popup::Request::grid(rect, self.name, cells, self.columns)
                    .inside(rect)
                    .opened_by(id);
                popup::open(ui.ctx(), grid, request);
            }
        }
        if !enabled && popup::is_open(ui.ctx(), grid) {
            popup::close(ui.ctx(), grid);
        }
        if popup::is_open(ui.ctx(), grid) {
            popup::show(ui.ctx());
        }
        let mut chosen = None;
        if let Some(Answer::Chosen(item)) = popup::answer(ui.ctx(), grid)
            && let Ok(i) = item.parse::<usize>()
            && self.selected != Some(i)
            && enabled
        {
            chosen = Some(i);
        }
        response.tip(words);
        chosen
    }
}
