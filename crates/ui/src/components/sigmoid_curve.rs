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

//! Sigmoid's strip: the tone curve over −8 to +8 EV around middle grey, read-only, in the
//! box of AgX's strip ([`super::AgxCurve`]) with its centre cross, histogram and curve,
//! which the two share ([`super::strip`]): the centre cross falls on middle grey, with no
//! dots and no labels, since darktable draws no graph for sigmoid.

use egui::{Response, Ui};

use super::strip::{curve_line, show_strip};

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

    /// The histogram behind the curve, as [`super::AgxCurve::histogram`].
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
