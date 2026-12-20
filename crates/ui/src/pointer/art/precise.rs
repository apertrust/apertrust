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

//! The precise pointer (decision 130, `docs/gui.md`, Pointer art): the open-centred
//! crosshair, drawn in code as whole-pixel rectangles with antialiasing off, never from an
//! SVG, so its hotspot pixel and the ring round it stay empty at every size; and its badge,
//! the cursor's icon stroked in the palette's outline and then its fill, in the canvas's
//! diagonal corner.

use resvg::tiny_skia::{self, Pixmap};

use super::hex;
use crate::pointer::{Badge, Palette};

/// The crosshair's measures in a box `side` pixels square (`docs/gui.md`, Pointer art).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Crosshair {
    /// The box's side, `B`.
    pub(super) side: u32,
    /// The hotspot's row and column, the square's centre pixel, rounded down.
    pub(super) hotspot: u32,
    /// How far each arm's fill reaches either side of the hotspot's row or column: the arm
    /// `2 × half + 1` pixels wide.
    pub(super) half: u32,
    /// The outline's width all round the fill.
    pub(super) outline: u32,
}

/// How far from the hotspot, in pixels, each arm's outline begins: the hotspot and the ring
/// round it hold nothing.
pub(super) const OPEN: u32 = 2;

impl Crosshair {
    /// The crosshair in a box `side` pixels square: each arm `2 × floor(B / 48) + 1` wide,
    /// edged by `max(1, round(B / 32))`.
    pub(super) fn new(side: u32) -> Crosshair {
        Crosshair {
            side,
            hotspot: side / 2,
            half: side / 48,
            outline: ((side as f32 / 32.0).round() as u32).max(1),
        }
    }

    /// The arms' rectangles, left, right, up and down, each as its left, top, right and
    /// bottom in pixels, the right and bottom excluded: grown by `grow` either side across
    /// the arm, starting `from` pixels from the hotspot along it and stopping `inset` short of
    /// the box's edge. The outline's are grown by its width from [`OPEN`]; the fill's from
    /// `OPEN` and the outline, the outline short of the edge.
    fn arms(self, grow: u32, from: u32, inset: u32) -> [[u32; 4]; 4] {
        let Crosshair {
            side, hotspot: h, ..
        } = self;
        // Across the arm: its rows, or its columns.
        let near = (h - self.half).saturating_sub(grow);
        let far = h + self.half + 1 + grow;
        // Along it, on each side of the hotspot.
        let before = [inset, (h + 1).saturating_sub(from)];
        let after = [h + from, side - inset];
        [
            [before[0], near, before[1], far],
            [after[0], near, after[1], far],
            [near, before[0], far, before[1]],
            [near, after[0], far, after[1]],
        ]
    }
}

/// Paints the rectangles `rects`, in the canvas's pixels from `origin`, in `colour`, every
/// pixel whole: antialiasing off. An empty one paints nothing.
fn fill(canvas: &mut Pixmap, origin: [u32; 2], rects: &[[u32; 4]], colour: egui::Color32) {
    let mut paint = tiny_skia::Paint {
        anti_alias: false,
        ..tiny_skia::Paint::default()
    };
    let [r, g, b, a] = colour.to_srgba_unmultiplied();
    paint.set_color_rgba8(r, g, b, a);
    for &[left, top, right, bottom] in rects {
        let at = |v: u32, o: u32| (v + o) as f32;
        let rect = tiny_skia::Rect::from_ltrb(
            at(left, origin[0]),
            at(top, origin[1]),
            at(right, origin[0]),
            at(bottom, origin[1]),
        );
        if let Some(rect) = rect.filter(|r| r.width() > 0.0 && r.height() > 0.0) {
            canvas.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
        }
    }
}

/// The badged canvas's side for a box of `side`: round(1.5 × `B`).
pub(super) fn canvas_of(side: u32) -> u32 {
    (3 * side).div_ceil(2)
}

/// The badge's side for a box of `side`: round(0.5 × `B`).
pub(super) fn badge_of(side: u32) -> u32 {
    side.div_ceil(2)
}

/// The precise pointer in a box `side` pixels square, painted in `palette`, unpremultiplied
/// colours premultiplied, with its hotspot; with a badge, on a canvas of [`canvas_of`] whose
/// corner by the badge's side holds the crosshair and whose diagonal one holds the badge,
/// [`badge_of`] square, the hotspot moving with the crosshair. None where `canvas` is over
/// `cap` pixels a side, or the icon cannot be drawn.
pub(super) fn draw(
    side: u32,
    badge: Option<Badge>,
    palette: Palette,
    cap: u32,
) -> Option<(Pixmap, [u32; 2])> {
    let canvas_side = if badge.is_some() {
        canvas_of(side)
    } else {
        side
    };
    if canvas_side > cap {
        return None;
    }
    let mut canvas = Pixmap::new(canvas_side, canvas_side)?;
    // The crosshair's corner: the start and the top, unless the badge's side moves it.
    let rest = canvas_side - side;
    let (to_end, below) = badge.map_or((true, true), |b| (b.side.to_end(), b.side.below()));
    let origin = [if to_end { 0 } else { rest }, if below { 0 } else { rest }];
    let cross = Crosshair::new(side);
    let o = cross.outline;
    fill(
        &mut canvas,
        origin,
        &cross.arms(o, OPEN, 0),
        palette.outline,
    );
    fill(
        &mut canvas,
        origin,
        &cross.arms(0, OPEN + o, o),
        palette.fill,
    );
    if let Some(badge) = badge {
        let pixels = badge_of(side);
        let icon = icon(badge, pixels, side, palette)?;
        let at = |away: bool| if away { canvas_side - pixels } else { 0 };
        canvas.draw_pixmap(
            at(to_end) as i32,
            at(below) as i32,
            icon.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    let hotspot = [origin[0] + cross.hotspot, origin[1] + cross.hotspot];
    Some((canvas, hotspot))
}

/// The badge's icon `pixels` square for a box of `side`, stroked as the overlay strokes it
/// (`Overlay::icon`): first in the palette's outline at the halo's width, then in its fill at
/// the line's, the line `max(1, B / 24)` pixels and the halo three times that, the halo
/// whole in the square.
fn icon(badge: Badge, pixels: u32, side: u32, palette: Palette) -> Option<Pixmap> {
    let line = (side as f32 / 24.0).max(1.0);
    let halo = 3.0 * line;
    let stroked = |stroke, colour| {
        crate::icons::stroked_pixmap(badge.icon, pixels, stroke, halo, &hex(colour))
    };
    let mut drawn = stroked(halo, palette.outline)?;
    let over = stroked(line, palette.fill)?;
    drawn.draw_pixmap(
        0,
        0,
        over.as_ref(),
        &tiny_skia::PixmapPaint::default(),
        tiny_skia::Transform::identity(),
        None,
    );
    Some(drawn)
}

#[cfg(test)]
mod tests;
