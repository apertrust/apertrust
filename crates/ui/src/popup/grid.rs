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

//! The grid popup (`docs/gui.md`, Popups): a choice of icons laid out in rows of equal
//! length, the Customise Workspace window's tab icon picker. Its cells are the request's
//! items, each with an icon in [`Spec::icons`]: the item's words are the cell's tooltip and
//! its accessible name, the checked one is the chosen icon, drawn on `list_chosen` in
//! `text_strong`. ← and → move through the cells, ↑ and ↓ a row; the pointer chooses the
//! cell under it. It hangs under its control with its end edge on the control's.

use egui::accesskit::Role;
use egui::{Area, Context, Id, Key, Order, Rect, Sense, WidgetInfo, pos2, vec2};

use super::{Entry, Request};
use crate::Tip as _;
use crate::{Icon, theme};

/// What a grid request holds beside its items: the icon of each, in order, and how many
/// cells make a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub icons: Vec<Icon>,
    pub columns: usize,
}

/// What the pointer did to the cells this frame.
pub(super) struct Shown {
    /// The popup's rectangle, frame included.
    pub rect: Rect,
    /// A cell the pointer moved onto.
    pub hovered: Option<usize>,
    /// A cell clicked.
    pub clicked: Option<usize>,
}

/// The cell `key` moves to from `from`, among `len` cells in rows of `columns`: ← and →
/// one cell, ↑ and ↓ one row, none leaving the grid; from no cell, the first. Other keys
/// move nothing.
pub(super) fn step(columns: usize, len: usize, from: Option<usize>, key: Key) -> Option<usize> {
    let Some(at) = from else {
        return (len > 0).then_some(0);
    };
    let columns = columns.max(1);
    let to = match key {
        Key::ArrowLeft => at.checked_sub(1),
        Key::ArrowRight => Some(at + 1),
        Key::ArrowUp => at.checked_sub(columns),
        Key::ArrowDown => Some(at + columns),
        _ => None,
    };
    Some(to.filter(|to| *to < len).unwrap_or(at))
}

/// Draws the grid under its anchor, its end edge on the anchor's, kept inside the window,
/// or over it where the window's bottom would cut it, `highlight` the cell the keys or the pointer are on.
/// `moved` tells the pointer moved this frame, so only its moves highlight a cell; `cell`
/// gives a cell's id.
pub(super) fn show(
    ctx: &Context,
    id: Id,
    request: &Request,
    highlight: Option<usize>,
    moved: bool,
    cell: impl Fn(usize) -> Id,
) -> Option<Shown> {
    let spec = request.grid.as_deref()?;
    let t = theme(ctx);
    let columns = spec.columns.max(1);
    let len = request.entries.len();
    let rows = len.div_ceil(columns);
    let side = t.sizes.setting_row;
    let gap = t.spacing.xxs;
    // The frame's border and margin round the cells, as a list's.
    let edge = t.spacing.xs + t.shape.popup_hairline;
    let inner = vec2(
        columns as f32 * side + (columns - 1) as f32 * gap,
        rows as f32 * side + rows.saturating_sub(1) as f32 * gap,
    );
    let size = inner + vec2(2.0 * edge, 2.0 * edge);
    let anchor = request.anchor;
    let screen = ctx.content_rect();
    let under = anchor.bottom() + t.spacing.xxs;
    let over = anchor.top() - t.spacing.xxs - size.y;
    let y = if under + size.y > screen.bottom() && over >= screen.top() {
        over
    } else {
        under
    };
    let mut shown = Shown {
        rect: Rect::NOTHING,
        hovered: None,
        clicked: None,
    };
    let frame = egui::Frame::menu(&ctx.global_style())
        .corner_radius(t.shape.menu_radius)
        .inner_margin(t.spacing.xs);
    let response = Area::new(id.with("grid"))
        .order(Order::Foreground)
        .fixed_pos(pos2((anchor.right() - size.x).max(screen.left()), y))
        .constrain(true)
        .role(Role::Menu)
        .accessible_name(request.name.clone())
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                let (area, _) = ui.allocate_exact_size(inner, Sense::hover());
                for (index, entry) in request.entries.iter().enumerate() {
                    let (Entry::Item(item), Some(icon)) = (entry, spec.icons.get(index)) else {
                        continue;
                    };
                    let (row, column) = (index / columns, index % columns);
                    let at =
                        area.min + vec2(column as f32 * (side + gap), row as f32 * (side + gap));
                    let rect = Rect::from_min_size(at, vec2(side, side));
                    let response = ui.interact(rect, cell(index), Sense::click());
                    let chosen = item.checked == Some(true);
                    let lit = highlight == Some(index) && !chosen;
                    if ui.is_rect_visible(rect) {
                        let painter = ui.painter();
                        let (fill, ink) = if chosen {
                            (Some(t.colors.list_chosen), t.colors.text_strong)
                        } else if lit {
                            (Some(t.colors.menu_hover), t.colors.text_on_menu_hover)
                        } else {
                            (None, t.colors.text)
                        };
                        if let Some(fill) = fill {
                            painter.rect_filled(rect, t.shape.radius_large, fill);
                        }
                        let glyph =
                            Rect::from_center_size(rect.center(), vec2(icon.size(), icon.size()));
                        icon.paint(painter, glyph, ink);
                    }
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::MenuItemRadio, true, chosen, &item.text)
                    });
                    if moved && response.hovered() {
                        shown.hovered = Some(index);
                    }
                    if response.clicked() {
                        shown.clicked = Some(index);
                    }
                    response.tip(&item.text);
                }
            });
        });
    shown.rect = response.response.rect;
    Some(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_move_a_cell_or_a_row_and_stay_inside_the_grid() {
        // Ten cells in rows of four: 0..3, 4..7, 8..9.
        let go = |from, key| step(4, 10, Some(from), key);
        assert_eq!(go(5, Key::ArrowRight), Some(6));
        assert_eq!(go(5, Key::ArrowLeft), Some(4));
        assert_eq!(go(5, Key::ArrowDown), Some(9));
        assert_eq!(go(5, Key::ArrowUp), Some(1));
        // At the edges they stay.
        assert_eq!(go(0, Key::ArrowLeft), Some(0));
        assert_eq!(go(9, Key::ArrowRight), Some(9));
        assert_eq!(go(1, Key::ArrowUp), Some(1));
        // A last row of two has nothing under its cells' columns 2 and 3 from above.
        assert_eq!(go(6, Key::ArrowDown), Some(6));
        assert_eq!(go(5, Key::Enter), Some(5));
    }

    #[test]
    fn from_no_cell_a_key_goes_to_the_first() {
        assert_eq!(step(4, 10, None, Key::ArrowDown), Some(0));
        assert_eq!(step(4, 0, None, Key::ArrowDown), None);
    }
}
