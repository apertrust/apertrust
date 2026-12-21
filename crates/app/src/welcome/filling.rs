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

//! The assistant filling the window, in Touch mode (decision 155, decision 94): on Android
//! the window is the screen, and a finger wants no first column beside the pages. The logo
//! and the steps become a header under the start window's strip, the steps as dots, the
//! current one in `accent`; the page takes the rest of the window, its rows at touch size,
//! and the foot is as it is.

use super::*;

/// Whether the assistant fills the window: in Touch mode, which is Android's own.
pub fn fills(ctx: &egui::Context) -> bool {
    apertrust_ui::mode(ctx) == apertrust_ui::Mode::Touch
}

/// The header's height under the strip, and the logo's width in it, in points.
pub(super) const HEADER: f32 = 56.0;
const LOGO_WIDTH: f32 = 144.0;

impl Columns {
    /// The places when the assistant fills `whole`, the strip ending at `strip`: the header
    /// is the first column's place, the page under it the second's, and the foot spans the
    /// window's width, a button high.
    pub fn filling(whole: Rect, strip: f32, t: &Theme) -> Columns {
        let header = Rect::from_min_max(whole.min, pos2(whole.right(), strip + HEADER));
        let second = Rect::from_min_max(pos2(whole.left(), header.bottom()), whole.max);
        let height = t.sizes.target_of(t.sizes.control);
        let bottom = whole.bottom() - t.spacing.xl;
        Columns {
            whole,
            first: header,
            second,
            foot: Rect::from_min_max(
                pos2(whole.left() + t.spacing.xl, bottom - height),
                pos2(whole.right() - t.spacing.xl, bottom),
            ),
            top: header.bottom() + t.spacing.s,
            inset: t.spacing.m + t.spacing.xxs,
            filling: true,
        }
    }
}

/// The header: the logo at its start and the steps as dots at its end, on `sunken` with a
/// `divider` rule under it, as the first column is drawn.
pub(super) fn header(ui: &mut Ui, shown: Page, columns: &Columns) {
    let ctx = ui.ctx().clone();
    let t = theme(&ctx);
    let words = translator(&ctx);
    let band = columns.first;
    let line = t.shape.separator_width;
    ui.painter().rect_filled(band, 0.0, t.colors.sunken);
    let rule = Rect::from_x_y_ranges(band.x_range(), band.bottom() - line..=band.bottom());
    ui.painter().rect_filled(rule, 0.0, t.colors.divider);
    // Under the strip, where the window's buttons are.
    let room = Rect::from_min_max(pos2(band.left(), band.bottom() - HEADER), band.max);

    let mut logo = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_max(
                pos2(room.left() + t.spacing.xxl, room.top()),
                pos2(room.right(), room.bottom()),
            ))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let width = LOGO_WIDTH.min(room.width() / 2.0);
    crate::about::logo(&t).show(&mut logo, width, &words.text("app-name"));

    let side = t.sizes.icon;
    let gap = t.spacing.s;
    let count = Page::all().len() as f32;
    let dots = Rect::from_min_max(
        pos2(
            room.right() - t.spacing.xxl - count * side - (count - 1.0) * gap,
            room.top(),
        ),
        pos2(room.right() - t.spacing.xxl, room.bottom()),
    );
    let label = words.text("welcome-steps");
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(dots)
            .layout(Layout::left_to_right(Align::Center))
            .accessibility_role(Role::List)
            .accessibility_label(&label),
        |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for page in Page::all() {
                dot(ui, *page, shown, side, &t);
            }
        },
    );
}

/// One step's dot: a tick-less mark, the one shown a dot in `accent`, those done a quiet
/// filled one and those to come a ring; its word, for screen readers, as the steps' rows.
fn dot(ui: &mut Ui, page: Page, shown: Page, side: f32, t: &Theme) {
    let words = translator(ui.ctx());
    let label = words.text(page.step());
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let (now, done) = (page == shown, page.place() < shown.place());
    let painter = ui.painter();
    if now {
        painter.circle_filled(rect.center(), 5.0, t.colors.accent);
    } else if done {
        painter.circle_filled(rect.center(), 3.5, t.colors.text_secondary);
    } else {
        let ring = egui::Stroke::new(1.5, t.colors.text_disabled);
        painter.circle_stroke(rect.center(), 3.25, ring);
    }
    describe_step(ui, &response, &label, now, done);
}
