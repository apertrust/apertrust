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

//! What the tone mappers' strips share: the read-only box with its centre cross, the
//! histogram behind the curve and the curve's line, drawn by [`super::AgxCurve`] and
//! [`super::SigmoidCurve`]. It knows no tool: the caller gives the curve sampled and the
//! histogram's counts.

use egui::{Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::equalizer::fill_histogram;
use crate::{Theme, theme};

/// The box's height for each point of its width, the design's 130 for 296.
const ASPECT: f32 = 130.0 / 296.0;

/// A strip named `name`: its box with the centre cross, the histogram where there is one,
/// then what `paint` draws over them, given the place of an input and an output, each 0
/// to 1, on the plot. Its response is for a tooltip.
pub(super) fn show_strip(
    ui: &mut Ui,
    name: &str,
    histogram: Option<(&[f32], [f32; 2])>,
    paint: impl FnOnce(&Painter, &Theme, &dyn Fn(f32, f32) -> Pos2),
) -> Response {
    let t = theme(ui.ctx());
    let (area, response, painter) = strip_box(ui, &t, name);
    paint_cross(&painter, &t, area);
    let plot = plot_of(area, &t);
    let place = |x: f32, y: f32| place_on(plot, x, y);
    paint_histogram(&painter, &t, plot, histogram);
    paint(&painter, &t, &place);
    response
}

/// A strip's box, the width available and the design's height for it, on its ground,
/// a label of `name` to screen readers: its area, its response and its painter.
fn strip_box(ui: &mut Ui, t: &Theme, name: &str) -> (Rect, Response, Painter) {
    let width = ui.available_width();
    let (area, response) =
        ui.allocate_exact_size(vec2(width, (width * ASPECT).round()), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    let painter = ui.painter_at(area);
    painter.rect_filled(area, t.shape.radius_small, t.colors.sunken);
    (area, response, painter)
}

/// The centre cross behind a strip's curve, the Curves graph's grid lines.
fn paint_cross(painter: &Painter, t: &Theme, area: Rect) {
    let grid = Stroke::new(t.shape.hairline, t.colors.divider);
    painter.vline(area.center().x, area.y_range(), grid);
    painter.hline(area.x_range(), area.center().y, grid);
}

/// Where the curve is drawn in a strip's `area`: inside it by half a dot and a hairline,
/// so the curve and its dots are drawn whole.
fn plot_of(area: Rect, t: &Theme) -> Rect {
    area.shrink(t.sizes.curve_point / 2.0 + t.shape.hairline)
}

/// The place of the input `x` and the output `y`, each 0 to 1, on `plot`.
fn place_on(plot: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        plot.left() + x * plot.width(),
        plot.bottom() - y * plot.height(),
    )
}

/// The histogram behind the curve, where there is one, filled as the tone equalizer's.
fn paint_histogram(
    painter: &Painter,
    t: &Theme,
    plot: Rect,
    histogram: Option<(&[f32], [f32; 2])>,
) {
    if let Some(histogram) = histogram {
        let across = |x: f32| place_on(plot, x, 0.0).x;
        fill_histogram(painter, plot, histogram, &across, t.colors.graph_histogram);
    }
}

/// The curve's line through `samples`, evenly spaced from 0 to 1, over `range` of them.
pub(super) fn curve_line(
    samples: &[f32],
    range: std::ops::RangeInclusive<usize>,
    t: &Theme,
    colour: egui::Color32,
    place: &dyn Fn(f32, f32) -> Pos2,
) -> Shape {
    let last = samples.len().saturating_sub(1).max(1) as f32;
    let points = range.map(|k| place(k as f32 / last, samples[k]));
    Shape::line(points.collect(), Stroke::new(t.sizes.curve_line, colour))
}
