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

//! Rotate and perspective's Straighten cursor on the photo (decision 107;
//! `docs/tools/rotate-and-perspective.md`, Straighten): darktable's right-drag
//! (`ashift.c:4819-4825`, `:5060-5072`), a line drawn along what should be level or
//! upright, which sets Rotation as it is let go.
//!
//! - **While drawing,** the line with a circle at each end, and the rotation it would add
//!   past its end, "1.20°", as darktable's `gui_post_expose` draws it
//!   (`Overlay::straighten`); a line under 25 points sets nothing, and shows no angle.
//! - **The release** gives the line drawn, which [`crate::app`] writes as Rotation
//!   (`RotateAndPerspective::straighten`), one change; the cursor stays chosen for the
//!   next line.
//! - **Esc** while drawing gives the line up, the rest of the drag then ignored; the line
//!   has the focus while it is drawn alone, so Esc after it leaves the cursor.
//! - **The pointer** is the crosshair over the photo.

use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
use apertrust_ui::components::keep_keys;
use apertrust_ui::overlay::Overlay;
use eframe::egui::{self, CursorIcon, Key, Modifiers, Pos2, Rect, Vec2, WidgetInfo, vec2};

/// The Straighten cursor's line as the Viewer shows it this frame.
pub struct OnPhoto<'a> {
    /// The photo area on screen, the part of the photo shown.
    pub area: Rect,
    /// The whole photo's rectangle on screen.
    pub photo: Rect,
    /// The tool's output's x and y on the screen, each of length 1, as the geometries after
    /// it turn and mirror them ([`axes`]).
    pub axes: [[f32; 2]; 2],
    /// The cursor's name and its tool's, for screen readers: "Straighten, Rotate and
    /// perspective".
    pub name: &'a str,
}

/// A line being drawn: where it started, in the photo's coordinates, and whether Esc gave
/// it up.
#[derive(Clone, Copy, Debug)]
struct Line {
    from: Pos2,
    cancelled: bool,
}

/// The line's node on the photo.
pub fn photo_id() -> egui::Id {
    egui::Id::unique("straighten on the photo")
}

/// Forgets a line being drawn, as the cursor stops taking the press: A held, or another
/// cursor chosen, while it was drawn.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Line>(photo_id().with("line")));
}

/// The tool's output's axes on the screen from its crop area's `corners` in the frame, as
/// `ToolState::crop_area` orders them, on a photo `size` points across and down: along its
/// top edge and down its left, each of length 1. `None` where they have no length.
pub fn axes(corners: [[f32; 2]; 4], size: Vec2) -> Option<[[f32; 2]; 2]> {
    let [c0, c1, _, c3] = corners.map(|[x, y]| vec2(x, y) * size);
    let unit = |v: Vec2| {
        (v.length() > 0.0)
            .then(|| v.normalized())
            .map(|v| [v.x, v.y])
    };
    Some([unit(c3 - c0)?, unit(c1 - c0)?])
}

/// Draws the line `on` describes and returns the line its release draws, from its start
/// to its end in points on the screen; none while drawing, for a line given up and for
/// one that sets nothing.
pub fn on_photo(ui: &mut egui::Ui, on: &OnPhoto) -> Option<[f32; 2]> {
    let ctx = ui.ctx().clone();
    let id = photo_id();
    let response = ui.interact(on.area, id, egui::Sense::drag());
    let to_photo = |at: Pos2| ((at - on.photo.min) / on.photo.size()).to_pos2();
    let to_screen = |at: Pos2| on.photo.min + at.to_vec2() * on.photo.size();
    // The line from `from`, in the photo's coordinates, to the pointer at `to` on the
    // screen, in points.
    let drawn = |from: Pos2, to: Pos2| {
        let drawn = to - to_screen(from);
        [drawn.x, drawn.y]
    };
    // The rotation it adds: 0 for one that sets nothing.
    let angle = |line: [f32; 2]| RotateAndPerspective::straightening(line, on.axes);
    let line_id = id.with("line");
    let mut line: Option<Line> = ctx.data(|d| d.get_temp(line_id));
    // Esc is the line's while one is drawn; else it leaves the cursor, as everywhere.
    keep_keys(
        &ctx,
        id,
        egui::EventFilter {
            escape: line.is_some(),
            ..Default::default()
        },
    );
    let (origin, pos, down) = ui.input(|i| {
        (
            i.pointer.press_origin(),
            i.pointer.latest_pos(),
            i.pointer.primary_down(),
        )
    });
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = origin.filter(|at| on.area.contains(*at))
    {
        line = Some(Line {
            from: to_photo(origin),
            cancelled: false,
        });
        response.request_focus();
    }
    if let Some(held) = &mut line
        && !held.cancelled
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        held.cancelled = true;
    }
    let mut asked = None;
    // Let go: the focus goes back, so the next Esc leaves the cursor.
    if !down && let Some(ended) = line.take() {
        response.surrender_focus();
        asked = pos
            .filter(|_| !ended.cancelled)
            .map(|to| drawn(ended.from, to))
            .filter(|line| angle(*line) != 0.0);
    }
    ctx.data_mut(|d| match line {
        Some(line) => {
            d.insert_temp(line_id, line);
        }
        None => d.remove::<Line>(line_id),
    });
    if line.is_some() || response.hovered() {
        ctx.set_cursor_icon(CursorIcon::Crosshair);
    }

    if let (Some(line), Some(to)) = (line.filter(|l| !l.cancelled), pos) {
        let painter = ui.painter_at(on.area);
        let overlay = Overlay::new(&painter, on.photo, 1.0);
        let shown = angle(drawn(line.from, to));
        // darktable's "%.2f°", in the interface's numbers.
        let words = apertrust_ui::translator(&ctx);
        let label = (shown != 0.0).then(|| {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("value", words.format_number(f64::from(shown), 2, false));
            words.text_with("unit-degrees-value", Some(&args))
        });
        overlay.straighten(line.from, to_photo(to), label.as_deref());
    }

    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Group, true, on.name));
    asked
}

#[cfg(test)]
mod tests;
