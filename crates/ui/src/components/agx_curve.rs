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
//! Sigmoid's strip ([`super::SigmoidCurve`]) is the same box, cross, histogram and curve over −8
//! to +8 EV around middle grey, which falls on the cross, with no dots and no labels:
//! darktable draws no graph for sigmoid.
//!
//! It knows no tool: the caller gives the curve sampled, the marks as places and the
//! histogram's counts.

use egui::{Painter, Pos2, Response, Ui};

use super::strip::{curve_line, show_strip};
use crate::Theme;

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
