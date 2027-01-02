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

//! The level grid (`docs/gui.md`, On-photo overlays; decision 182): square cells level and
//! upright with the screen, drawn over the photo area while a photo is rotated, to put a
//! horizon or an edge level or upright.
//!
//! [`lines`] places them: a fixed pitch in points, whatever the zoom or the photo's size,
//! with a line through the area's centre. [`draw`] strokes them in the overlay's line, the
//! white over its black, thinner than a mark's and at the Guides' opacity, so the photo
//! shows through and the lines read on a dark photo as on a bright one.

use egui::{Painter, Pos2, Rect, Stroke, pos2};

/// The grid's lines over `area`, each as its two ends: the vertical ones from left to
/// right, then the horizontal ones from top to bottom, every `pitch` points from the line
/// through the area's centre, and none outside the area. None for a `pitch` that is not
/// positive.
pub fn lines(area: Rect, pitch: f32) -> Vec<[Pos2; 2]> {
    if pitch <= 0.0 || !area.is_positive() {
        return Vec::new();
    }
    let centre = area.center();
    // How many cells fit each side of the centre line, and the lines that far each way.
    let across = |from: f32, to: f32, at: f32| {
        let before = ((at - from) / pitch).floor() as i32;
        let after = ((to - at) / pitch).floor() as i32;
        (-before..=after).map(move |k| at + k as f32 * pitch)
    };
    let down = across(area.left(), area.right(), centre.x)
        .map(|x| [pos2(x, area.top()), pos2(x, area.bottom())]);
    let over = across(area.top(), area.bottom(), centre.y)
        .map(|y| [pos2(area.left(), y), pos2(area.right(), y)]);
    down.chain(over).collect()
}

/// Strokes the grid over the photo area `area` with `painter`, cut to it: each line the
/// theme's `overlay.level_grid_line` of `overlay_line` over its black
/// `overlay.level_grid_halo` of `overlay_halo`, every halo under every line, at
/// `overlay.guide_opacity`.
pub fn draw(painter: &Painter, area: Rect) {
    let theme = crate::theme(painter.ctx());
    let (sizes, colours) = (&theme.overlay, &theme.colors);
    let mut painter = painter.with_clip_rect(painter.clip_rect().intersect(area));
    painter.multiply_opacity(sizes.guide_opacity);
    let lines = lines(area, sizes.level_grid_pitch);
    for (width, colour) in [
        (sizes.level_grid_halo, colours.overlay_halo),
        (sizes.level_grid_line, colours.overlay_line),
    ] {
        for line in &lines {
            painter.line_segment(*line, Stroke::new(width, colour));
        }
    }
}

#[cfg(test)]
mod tests;
