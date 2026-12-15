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

//! AgX's strip: the tone curve over the input range, read-only, as darktable's show curve
//! draws it (`_agx_draw_curve`, `src/iop/agx.c`) in Apertrust's theme. The curve runs from
//! the black point at the left to the white point at the right, its output from the foot to
//! the top, in a box 130 high for every 296 wide, as the design draws it, with a centre
//! cross behind it, the Curves graph's grid lines, and once the caller has one, the
//! histogram of what the curve reads of the photo, filled as the tone equalizer's graph
//! fills its histogram. On it, the subject and where the straight part ends at each side
//! are dots, in the text's colour so that none reads as the warning's, and a side that has
//! lost its S shape is drawn in the warning colour.
//!
//! Sigmoid's strip ([`SigmoidCurve`]) is the same box, cross, histogram and curve over −8
//! to +8 EV around middle grey, which falls on the cross, with no dots and no labels:
//! darktable draws no graph for sigmoid.
//!
//! It knows no tool: the caller gives the curve sampled, the marks as places and the
//! histogram's counts.

use egui::{Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::equalizer::fill_histogram;
use crate::{Theme, theme};

/// The box's height for each point of its width, the design's 130 for 296.
const ASPECT: f32 = 130.0 / 296.0;

/// Where the curve's straight part ends at one side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveEnd {
    /// The place: an input and an output, each from 0 to 1.
    pub at: [f32; 2],
    /// Whether the curve has lost its S shape on this side, drawn in the warning colour.
    pub fallback: bool,
}

pub struct AgxCurve<'a> {
    name: &'a str,
    samples: &'a [f32],
    subject: [f32; 2],
    shadows: CurveEnd,
    highlights: CurveEnd,
    histogram: Option<(&'a [f32], [f32; 2])>,
}

impl<'a> AgxCurve<'a> {
    /// `name` is its full, translated name, what screen readers say. `samples` are the
    /// curve's outputs, from 0 to 1, display-encoded, sampled evenly over its inputs from
    /// 0 at the black point to 1 at the white point, at least two (darktable draws 201).
    /// `subject` is the place of the subject, an input and an output, and `shadows` and
    /// `highlights` where the straight part ends at each side.
    pub fn new(
        name: &'a str,
        samples: &'a [f32],
        subject: [f32; 2],
        (shadows, highlights): (CurveEnd, CurveEnd),
    ) -> Self {
        AgxCurve {
            name,
            samples,
            subject,
            shadows,
            highlights,
            histogram: None,
        }
    }

    /// The histogram behind the curve: `bins`, counts evenly spaced over `range`, the
    /// curve's inputs of the first and the last, the ends holding what lies beyond; none,
    /// as until the engine has measured the photo, draws the strip without one.
    pub fn histogram(mut self, bins: &'a [f32], range: [f32; 2]) -> Self {
        self.histogram = Some((bins, range));
        self
    }

    /// Draws it. It takes no input: the response is for a tooltip.
    pub fn show(self, ui: &mut Ui) -> Response {
        show_strip(ui, self.name, self.histogram, |painter, t, place| {
            self.paint_curve(painter, t, place);
            self.paint_marks(painter, t, place);
        })
    }

    /// The curve, and over it in the warning colour the side that has lost its S shape,
    /// from the foot to the toe's end, or from the shoulder's start to the top.
    fn paint_curve(&self, painter: &Painter, t: &Theme, place: &dyn Fn(f32, f32) -> Pos2) {
        let Some(last) = self.samples.len().checked_sub(1).filter(|&last| last > 0) else {
            return;
        };
        let line =
            |from: usize, to: usize, colour| curve_line(self.samples, from..=to, t, colour, place);
        painter.add(line(0, last, t.colors.text));
        let steps = last as f32;
        if self.shadows.fallback {
            let end = (self.shadows.at[0] * steps).ceil().clamp(1.0, steps);
            painter.add(line(0, end as usize, t.colors.warning));
        }
        if self.highlights.fallback {
            let start = (self.highlights.at[0] * steps)
                .floor()
                .clamp(0.0, steps - 1.0);
            painter.add(line(start as usize, last, t.colors.warning));
        }
    }

    /// The subject and the straight part's two ends, as dots.
    fn paint_marks(&self, painter: &Painter, t: &Theme, place: &dyn Fn(f32, f32) -> Pos2) {
        for [x, y] in [self.shadows.at, self.highlights.at, self.subject] {
            painter.circle_filled(place(x, y), t.sizes.curve_point / 2.0, t.colors.text);
        }
    }
}

/// Sigmoid's strip: the tone curve over −8 to +8 EV around middle grey, read-only, in the
/// box of AgX's strip with its centre cross, and once the caller has one, the histogram of
/// what the curve reads behind it. darktable draws no graph for sigmoid.
pub struct SigmoidCurve<'a> {
    name: &'a str,
    samples: &'a [f32],
    histogram: Option<(&'a [f32], [f32; 2])>,
}

impl<'a> SigmoidCurve<'a> {
    /// `name` is its full, translated name, what screen readers say. `samples` are the
    /// curve's outputs, from 0 to 1, display-encoded, sampled evenly over its inputs from
    /// 0 at its left to 1 at its right, at least two.
    pub fn new(name: &'a str, samples: &'a [f32]) -> Self {
        SigmoidCurve {
            name,
            samples,
            histogram: None,
        }
    }

    /// The histogram behind the curve, as [`AgxCurve::histogram`].
    pub fn histogram(mut self, bins: &'a [f32], range: [f32; 2]) -> Self {
        self.histogram = Some((bins, range));
        self
    }

    /// Draws it. It takes no input: the response is for a tooltip.
    pub fn show(self, ui: &mut Ui) -> Response {
        show_strip(ui, self.name, self.histogram, |painter, t, place| {
            if let Some(last) = self.samples.len().checked_sub(1).filter(|&last| last > 0) {
                painter.add(curve_line(self.samples, 0..=last, t, t.colors.text, place));
            }
        })
    }
}

/// A strip named `name`: its box with the centre cross, the histogram where there is one,
/// then what `paint` draws over them, given the place of an input and an output, each 0
/// to 1, on the plot. Its response is for a tooltip.
fn show_strip(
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
fn curve_line(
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
