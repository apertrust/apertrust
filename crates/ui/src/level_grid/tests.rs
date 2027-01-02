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

use super::*;
use crate::theme::{Builtin, Theme};
use egui::{Shape, vec2};

/// The pitch the design system sets, 38 points.
const PITCH: f32 = 38.0;

/// The sorted distinct values `of` takes over the lines.
fn distinct(lines: &[[Pos2; 2]], of: impl Fn(&[Pos2; 2]) -> f32) -> Vec<f32> {
    let mut values: Vec<f32> = lines.iter().map(of).collect();
    values.sort_by(f32::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    values
}

/// The x of each vertical line and the y of each horizontal one.
fn columns_and_rows(lines: &[[Pos2; 2]]) -> (Vec<f32>, Vec<f32>) {
    let (down, over): (Vec<_>, Vec<_>) = lines.iter().copied().partition(|l| l[0].x == l[1].x);
    (distinct(&down, |l| l[0].x), distinct(&over, |l| l[0].y))
}

/// The cells are squares of the pitch at every size and place of the photo area, a line
/// through its centre each way, and the lines stop at the area: no room is left for
/// another cell's line beyond the outermost each way.
#[test]
fn the_cells_are_square_at_the_pitch_about_the_area_s_centre() {
    for (min, size) in [
        (pos2(0.0, 0.0), vec2(300.0, 200.0)),
        (pos2(17.3, 40.9), vec2(1200.0, 800.0)),
        (pos2(5.0, 5.0), vec2(37.0, 39.0)),
        (pos2(-80.0, 12.0), vec2(38.0, 76.0)),
        (pos2(3.0, 3.0), vec2(2400.5, 1600.25)),
    ] {
        let area = Rect::from_min_size(min, size);
        let (columns, rows) = columns_and_rows(&lines(area, PITCH));
        for (along, at, from, to) in [
            (&columns, area.center().x, area.left(), area.right()),
            (&rows, area.center().y, area.top(), area.bottom()),
        ] {
            let case = format!("{area:?}: {along:?}");
            assert!(along.iter().any(|v| (v - at).abs() < 1e-3), "{case}");
            let gaps = along.windows(2).map(|pair| pair[1] - pair[0]);
            assert!(gaps.clone().all(|gap| (gap - PITCH).abs() < 1e-3), "{case}");
            let (first, last) = (along[0], along[along.len() - 1]);
            assert!(first >= from - 1e-3 && last <= to + 1e-3, "{case}");
            assert!(first - from < PITCH && to - last < PITCH, "{case}");
        }
    }
}

/// Each line runs the area's whole width or height, so the grid is cut to the area.
#[test]
fn every_line_runs_the_area_across() {
    let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 150.0));
    for [a, b] in lines(area, PITCH) {
        let vertical = a.x == b.x;
        let (from, to) = if vertical {
            (area.top(), area.bottom())
        } else {
            (area.left(), area.right())
        };
        let (a, b) = if vertical { (a.y, b.y) } else { (a.x, b.x) };
        assert_eq!((a, b), (from, to));
    }
}

/// No area, or no pitch, has no lines.
#[test]
fn nothing_is_drawn_over_no_area_or_with_no_pitch() {
    assert!(lines(Rect::ZERO, PITCH).is_empty());
    assert!(lines(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 100.0)), PITCH).is_empty());
    assert!(lines(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)), 0.0).is_empty());
}

/// The grid over `area`, painted by a painter that does not clip to it, as egui hands it
/// the frame's shapes.
fn painted(ctx: &egui::Context, area: Rect) -> Vec<egui::epaint::ClippedShape> {
    let output = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui.painter(), area));
    let shapes = output.shapes.clone();
    output.drop_without_applying_deltas();
    shapes
}

/// The segment's width and the alpha of its colour.
fn stroke_of(shape: &Shape) -> (f32, u8) {
    let Shape::LineSegment { stroke, .. } = shape else {
        panic!("a line segment, not {shape:?}");
    };
    (stroke.width, stroke.color.a())
}

/// The lines are the theme's: the overlay's black at `level_grid_halo` under its white at
/// `level_grid_line`, every halo before any line, each at `guide_opacity` of the colour's
/// own alpha, within a step of rounding.
#[test]
fn the_lines_are_the_overlay_s_white_over_its_black_at_the_guides_opacity() {
    let ctx = egui::Context::default();
    crate::install(&ctx, Theme::builtin(Builtin::Dark));
    let theme = crate::theme(&ctx);
    let (sizes, colours) = (&theme.overlay, &theme.colors);
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    let drawn = painted(&ctx, area);
    let count = lines(area, sizes.level_grid_pitch).len();
    assert_eq!(drawn.len(), 2 * count);
    let alpha = |colour: egui::Color32| (f32::from(colour.a()) * sizes.guide_opacity).round();
    let (halos, whites) = drawn.split_at(count);
    for (group, width, colour) in [
        (halos, sizes.level_grid_halo, colours.overlay_halo),
        (whites, sizes.level_grid_line, colours.overlay_line),
    ] {
        for clipped in group {
            let (drawn_width, drawn_alpha) = stroke_of(&clipped.shape);
            assert_eq!(drawn_width, width);
            assert!((f32::from(drawn_alpha) - alpha(colour)).abs() <= 1.0);
        }
    }
    assert!(sizes.level_grid_line < sizes.line, "thinner than a mark's");
    assert!(sizes.level_grid_halo < sizes.halo);
}

/// The painter's clip is cut to the area, whatever room it had.
#[test]
fn the_grid_is_cut_to_the_area() {
    let ctx = egui::Context::default();
    crate::install(&ctx, Theme::builtin(Builtin::Light));
    let area = Rect::from_min_size(pos2(40.0, 30.0), vec2(120.0, 90.0));
    let drawn = painted(&ctx, area);
    assert!(!drawn.is_empty());
    assert!(drawn.iter().all(|clipped| clipped.clip_rect == area));
}
