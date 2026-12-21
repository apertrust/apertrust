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

//! A choice of two to four short options in a settings row: a well the column wide and
//! `sizes.setting_control` high, `sunken` with no frame, the options sharing its
//! width. The chosen one is filled `button` in `text_strong`, the others in
//! `text_secondary`, with no plate under the pointer. Each option's target is at least a
//! target high ([`crate::theme::Sizes::target_of`]), the well's whole height in Touch mode.
//! To screen readers a radio group named by the row's label, each option a radio button.
//!
//! Given icons ([`Segmented::icons`]), each option is its icon, the chosen one's its
//! `-filled` variant, centred in its segment, with the option's words as its tooltip and its
//! accessible name; a reason given with [`Segmented::why_disabled`] is the tooltip of every
//! option while the row is disabled.
//!
//! Given icons with words ([`Segmented::icons_with_words`]), each option is its icon, the
//! chosen one's its `-filled` variant, and its words to the icon's right, `spacing.xs` apart,
//! the pair centred in its segment, the words truncated where it is narrow; the words are
//! shown, so there is no tooltip, and they stay the accessible name. An option given no icon
//! draws its words alone.
//!
//! With [`Segmented::item_size`] each option is that size, centred in its segment, and the
//! well takes the room of its options, their gaps and padding alone ([`Segmented::width_of`]),
//! never the column's width: a caller puts it at the row's end (a right-to-left layout).
//!
//! In the high-contrast theme, where `button` and the well are both black, the chosen one is
//! outlined with `button_edge`.

use egui::{Color32, Rect, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};

use super::super::plate::{paint_chosen_edge, undimmed_painter};
use super::{body, dimmed, paint_well, ring};
use crate::tip::Tip;
use crate::{Icon, Theme, theme};

pub struct Segmented<'a> {
    name: &'a str,
    options: &'a [&'a str],
    selected: Option<usize>,
    icons: Option<&'a [Icon]>,
    words_icons: Option<&'a [Option<Icon>]>,
    item_size: Option<Vec2>,
    why_disabled: Option<&'a str>,
}

impl<'a> Segmented<'a> {
    /// `name` is the row's label and `options` the options' words, translated.
    pub fn new(name: &'a str, options: &'a [&'a str], selected: Option<usize>) -> Self {
        Segmented {
            name,
            options,
            selected,
            icons: None,
            words_icons: None,
            item_size: None,
            why_disabled: None,
        }
    }

    /// Draws each option as its icon, one for each of the options, whose words stay the
    /// tooltip and the accessible name.
    pub fn icons(mut self, icons: &'a [Icon]) -> Self {
        self.icons = Some(icons);
        self
    }

    /// Draws each option as its icon and its words to the icon's right, `icons` giving each
    /// option's icon in order, none for an option drawn as its words alone. Unlike
    /// [`Segmented::icons`] the words are shown, so there is no tooltip.
    pub fn icons_with_words(mut self, icons: &'a [Option<Icon>]) -> Self {
        self.words_icons = Some(icons);
        self
    }

    /// Makes each option `size` points, at least a target wide (Touch mode's 44), and the well
    /// as wide and high as its options and their padding and gaps, not the column wide: where
    /// the row puts a few icons at a fixed pitch.
    pub fn item_size(mut self, size: Vec2) -> Self {
        self.item_size = Some(size);
        self
    }

    /// The width of a well of `count` options of `item` size, as [`Segmented::item_size`]
    /// makes it: the options, a gap between each and the padding round them.
    pub fn width_of(t: &Theme, item: Vec2, count: usize) -> f32 {
        let count = count as f32;
        t.sizes.target_of(item.x) * count + t.spacing.xxs * (count + 1.0)
    }

    /// The tooltip of every option while the row is disabled: why it is.
    pub fn why_disabled(mut self, why: &'a str) -> Self {
        self.why_disabled = Some(why);
        self
    }

    /// Draws it across `ui`'s width, or as [`Segmented::item_size`] gives; returns the option chosen this frame.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let t = theme(ui.ctx());
        let enabled = ui.is_enabled();
        let pad = t.spacing.xxs;
        let size = match self.item_size {
            Some(item) => vec2(
                Self::width_of(&t, item, self.options.len()),
                item.y + 2.0 * pad,
            ),
            None => vec2(ui.available_width(), t.sizes.setting_control),
        };
        let (well, group) = ui.allocate_exact_size(size, Sense::hover());
        group.widget_info(|| WidgetInfo::labeled(Role::RadioGroup, enabled, self.name));
        let painter = undimmed_painter(ui);
        paint_well(&painter, well, &t);
        let count = self.options.len().max(1) as f32;
        let inner = well.shrink(pad);
        // Options of a fixed size are `pad` apart, the others share the well's width.
        let (segment, step) = match self.item_size {
            Some(item) => (t.sizes.target_of(item.x), t.sizes.target_of(item.x) + pad),
            None => (inner.width() / count, inner.width() / count),
        };
        // The options are the group's, for screen readers.
        let inside = ui.new_child(
            UiBuilder::new()
                .max_rect(well)
                .accessibility_parent(group.id),
        );
        let mut chosen = None;
        for (i, option) in self.options.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(inner.left() + i as f32 * step, inner.top()),
                vec2(segment, inner.height()),
            );
            let sense = if enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            // Each option at least a target high, the well's height in Touch mode.
            let reach = vec2(rect.width(), t.sizes.target_of(rect.height()));
            let response = inside.interact(
                Rect::from_center_size(rect.center(), reach),
                group.id.with(i),
                sense,
            );
            let on = self.selected == Some(i);
            if on {
                painter.rect_filled(rect, t.shape.radius_small, t.colors.button);
                paint_chosen_edge(&painter, rect, t.shape.radius_small, &t);
            }
            let colour = dimmed(
                &t,
                enabled,
                if on {
                    t.colors.text_strong
                } else {
                    t.colors.text_secondary
                },
            );
            match self.icons.and_then(|icons| icons.get(i)) {
                Some(icon) => {
                    let icon = if on { icon.filled() } else { *icon };
                    let side =
                        Rect::from_center_size(rect.center(), vec2(t.sizes.icon, t.sizes.icon));
                    icon.paint(&painter, side, colour);
                }
                None => {
                    let icon = self
                        .words_icons
                        .and_then(|icons| icons.get(i).copied().flatten());
                    // The icon, if any, and the gap after it take their room from the words.
                    let beside = icon.map_or(0.0, |_| t.sizes.icon + t.spacing.xs);
                    let room = rect.width() - 2.0 * t.spacing.xs - beside;
                    let words = painter.layout_job(super::super::truncated(
                        option,
                        body(&t),
                        room.max(0.0),
                        Color32::PLACEHOLDER,
                    ));
                    let left = rect.center().x - (beside + words.size().x) / 2.0;
                    if let Some(icon) = icon {
                        let icon = if on { icon.filled() } else { icon };
                        let side = Rect::from_min_size(
                            pos2(left, rect.center().y - t.sizes.icon / 2.0),
                            vec2(t.sizes.icon, t.sizes.icon),
                        );
                        icon.paint(&painter, side, colour);
                    }
                    let at = pos2(left + beside, rect.center().y - words.size().y / 2.0);
                    painter.galley(at, words, colour);
                }
            }
            if response.has_focus() {
                ring(&painter, rect, &t);
            }
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, option));
            if response.clicked() && enabled && !on {
                chosen = Some(i);
            }
            if self.icons.is_some() {
                match self.why_disabled {
                    // `tip` for screen readers and a long press, `disabled_tip` for the
                    // hover, which egui shows on no disabled widget.
                    Some(why) if !enabled => {
                        let shown = format!("{option}\n{why}");
                        response.tip(shown.clone()).disabled_tip(shown);
                    }
                    _ => {
                        response.tip(*option);
                    }
                }
            }
        }
        chosen
    }
}
