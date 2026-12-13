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
//! draws it (`_agx_draw_curve`, `src/iop/agx.c`) in Apertrust's theme and the Zones
//! strip's size. The curve runs from the black point at the left to the white point at the
//! right, its output from the foot to the top; behind it the diagonal, a dashed line at
//! each whole EV and one at each of darktable's linear outputs (mid-grey and the stops
//! about it), and under it the EVs, every fifth and the first and the last. On it, the
//! subject and where the straight part ends at each side are dots, in the text's colour
//! so that none reads as the warning's, and a side that has lost its S shape is drawn in
//! the warning colour.
//!
//! It knows no tool: the caller gives the curve sampled and the marks as places.

use egui::{Align2, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::equalizer::STRIP;
use crate::{Theme, theme, translator};

/// darktable's linear outputs the horizontal guides stand for, mid-grey and the stops about
/// it, and white.
const GUIDES: [f32; 8] = [
    0.18 / 16.0,
    0.18 / 8.0,
    0.18 / 4.0,
    0.18 / 2.0,
    0.18,
    0.18 * 2.0,
    0.18 * 4.0,
    1.0,
];
/// How much of its colour darktable's guide lines keep.
const GUIDE_ALPHA: f32 = 0.4;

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
    range: [f32; 2],
    gamma: f32,
    subject: [f32; 2],
    shadows: CurveEnd,
    highlights: CurveEnd,
}

impl<'a> AgxCurve<'a> {
    /// `name` is its full, translated name, what screen readers say. `samples` are the
    /// curve's outputs, from 0 to 1, display-encoded, sampled evenly over its inputs from
    /// 0 at the black point to 1 at the white point, at least two (darktable draws 201);
    /// `range` is the black point and the white point, in EV from
    /// mid-grey, and `gamma` the power that takes an output to linear light, where the
    /// horizontal guides lie. `subject` is the place of the subject, an input and an
    /// output, and `shadows` and `highlights` where the straight part ends at each side.
    pub fn new(
        name: &'a str,
        samples: &'a [f32],
        range: [f32; 2],
        gamma: f32,
        subject: [f32; 2],
        (shadows, highlights): (CurveEnd, CurveEnd),
    ) -> Self {
        AgxCurve {
            name,
            samples,
            range,
            gamma,
            subject,
            shadows,
            highlights,
        }
    }

    /// Draws it, the strip with the EVs under it. It takes no input: the response is for a
    /// tooltip.
    pub fn show(self, ui: &mut Ui) -> Response {
        let t = theme(ui.ctx());
        let (outer, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), STRIP + t.spacing.xs + t.text.caption),
            Sense::hover(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, self.name));
        let area = Rect::from_min_size(outer.min, vec2(outer.width(), STRIP));
        let painter = ui.painter_at(outer);
        painter.rect_filled(area, t.shape.radius_small, t.colors.sunken);
        // The curve and its dots drawn whole inside the strip.
        let plot = area.shrink(t.sizes.curve_point / 2.0 + t.shape.hairline);
        let place = |x: f32, y: f32| {
            pos2(
                plot.left() + x * plot.width(),
                plot.bottom() - y * plot.height(),
            )
        };
        self.paint_guides(&painter, &t, plot, &place);
        self.paint_curve(&painter, &t, &place);
        self.paint_marks(&painter, &t, &place);
        self.paint_exposures(ui, &painter, &t, plot, outer);
        response
    }

    /// The diagonal, and the dashed lines: one at each whole EV, one at each linear output.
    fn paint_guides(
        &self,
        painter: &Painter,
        t: &Theme,
        plot: Rect,
        place: &dyn Fn(f32, f32) -> Pos2,
    ) {
        painter.line_segment(
            [place(0.0, 0.0), place(1.0, 1.0)],
            Stroke::new(t.shape.hairline, t.colors.border.gamma_multiply(0.5)),
        );
        let stroke = Stroke::new(
            t.shape.hairline,
            t.colors.text_secondary.gamma_multiply(GUIDE_ALPHA),
        );
        let dash = t.spacing.xxs;
        let [black, white] = self.range;
        if white - black > f32::EPSILON {
            for ev in whole(black, white) {
                let x = (ev as f32 - black) / (white - black);
                let line = [place(x, 0.0), place(x, 1.0)];
                painter.extend(Shape::dashed_line(&line, stroke, dash, dash));
            }
        }
        for linear in GUIDES {
            let y = linear.powf(1.0 / self.gamma).clamp(0.0, 1.0);
            let line = [
                pos2(plot.left(), place(0.0, y).y),
                pos2(plot.right(), place(0.0, y).y),
            ];
            painter.extend(Shape::dashed_line(&line, stroke, dash, dash));
        }
    }

    /// The curve, and over it in the warning colour the side that has lost its S shape,
    /// from the foot to the toe's end, or from the shoulder's start to the top.
    fn paint_curve(&self, painter: &Painter, t: &Theme, place: &dyn Fn(f32, f32) -> Pos2) {
        let Some(last) = self.samples.len().checked_sub(1).filter(|&last| last > 0) else {
            return;
        };
        let line = |from: usize, to: usize, colour| {
            let points = (from..=to).map(|k| place(k as f32 / last as f32, self.samples[k]));
            Shape::line(points.collect(), Stroke::new(t.sizes.curve_line, colour))
        };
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

    /// The whole EVs, every fifth and the first and the last, under their lines.
    fn paint_exposures(&self, ui: &Ui, painter: &Painter, t: &Theme, plot: Rect, outer: Rect) {
        let tr = translator(ui.ctx());
        let font = FontId::proportional(t.text.caption);
        let [black, white] = self.range;
        if white - black <= f32::EPSILON {
            return;
        }
        let evs: Vec<i32> = whole(black, white).collect();
        let (Some(&first), Some(&last)) = (evs.first(), evs.last()) else {
            return;
        };
        let y = outer.bottom() - t.text.caption / 2.0;
        for ev in evs {
            if ev % 5 != 0 && ev != first && ev != last {
                continue;
            }
            let x = plot.left() + (ev as f32 - black) / (white - black) * plot.width();
            let text = tr.format_number(f64::from(ev), 0, false);
            let galley = painter.layout_no_wrap(text, font.clone(), t.colors.text_secondary);
            // Kept inside the strip's width, as darktable keeps its labels.
            let left =
                (x - galley.size().x / 2.0).clamp(outer.left(), outer.right() - galley.size().x);
            let at = Align2::LEFT_CENTER.anchor_size(pos2(left, y), galley.size());
            painter.galley(at.min, galley, t.colors.text_secondary);
        }
    }
}

/// The whole EVs from `black` to `white`, darktable's `ceilf(black)` to `floorf(white)`.
fn whole(black: f32, white: f32) -> impl Iterator<Item = i32> {
    (black.ceil() as i32)..=(white.floor() as i32)
}
