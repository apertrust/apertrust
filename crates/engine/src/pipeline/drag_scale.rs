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

//! The scale a slow slider drag at Fit would take (decision 132; `docs/engine.md`, The
//! live frame in bounded submissions): a step's cost by its passes' last GPU times,
//! [`Pipeline::drag_cost`], and the scale that cost gives, [`drag_scale`].
//!
//! [`Pipeline::drag_cost`]: super::Pipeline::drag_cost

use std::f64::consts::FRAC_1_SQRT_2;

use super::CHUNK_BOUND;

/// The GPU time a drag's step may take at the fitted scale, in milliseconds: one frame at
/// 60 Hz. A drag whose step costs no more stays at the fitted scale.
pub const DRAG_BUDGET: f64 = 16.7;

/// The GPU time a lowered step aims for, in milliseconds: about one chunk
/// ([`CHUNK_BOUND`]), so it leaves the window its frame.
pub const DRAG_TARGET: f64 = CHUNK_BOUND;

/// The scales a drag may take, as fractions of the fitted scale's sides, largest first:
/// 1/√2, 1/2, 1/(2√2) and 1/4, each half the pixels of the one before.
pub const DRAG_SCALES: [f64; 4] = [FRAC_1_SQRT_2, 0.5, FRAC_1_SQRT_2 / 2.0, 0.25];

/// What a drag's step costs on the GPU at the fitted scale, in milliseconds, by its
/// passes' last times: the passes at full resolution, which no scale shortens (the raw
/// stage, demosaic and the viewport's downscale, where the drag's tool binds one of
/// them), and those at the viewport's scale, which scale with their pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DragCost {
    pub full_ms: f64,
    pub scaled_ms: f64,
}

impl DragCost {
    /// The step's cost at the fitted scale.
    pub fn total_ms(self) -> f64 {
        self.full_ms + self.scaled_ms
    }

    /// The step's predicted cost at `scale` of the fitted scale's sides: the passes at
    /// full resolution keep their cost, the rest scale with their pixels.
    pub fn at(self, scale: f64) -> f64 {
        self.full_ms + self.scaled_ms * scale * scale
    }
}

/// The scale of the fitted scale's sides a drag whose step costs `cost` renders at, or
/// `None` where it stays at the fitted scale: within [`DRAG_BUDGET`], or where even the
/// smallest scale would not halve the step, its cost in passes at full resolution.
/// Otherwise the largest of [`DRAG_SCALES`] whose predicted cost is within
/// [`DRAG_TARGET`], else the smallest.
pub fn drag_scale(cost: DragCost) -> Option<f64> {
    let smallest = DRAG_SCALES[DRAG_SCALES.len() - 1];
    if cost.total_ms() <= DRAG_BUDGET || cost.at(smallest) > cost.total_ms() / 2.0 {
        return None;
    }
    let within = DRAG_SCALES
        .into_iter()
        .find(|&scale| cost.at(scale) <= DRAG_TARGET);
    Some(within.unwrap_or(smallest))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each cost gives its scale: the fitted scale within the budget, at its edge too,
    /// and where even 1/4 would not halve the step; else the largest scale within the
    /// target, at its edge too, or 1/4.
    #[test]
    fn a_drag_s_cost_gives_its_scale() {
        let [root_half, half, root_eighth, quarter] = DRAG_SCALES.map(Some);
        let cases: &[(f64, f64, Option<f64>, &str)] = &[
            (0.0, 7.3, None, "an Exposure drag, within the budget"),
            (0.0, DRAG_BUDGET, None, "at the budget"),
            (DRAG_BUDGET, 0.0, None, "at the budget, at full resolution"),
            (0.0, 20.0, root_half, "1/√2 within the target"),
            (0.0, 40.0, half, "1/2 within the target"),
            (0.0, 48.0, half, "1/2 at the target"),
            (0.0, 48.1, root_eighth, "1/2 just past the target"),
            (5.0, 30.0, root_eighth, "1/(2√2) within the target"),
            (0.0, 113.0, quarter, "the colour equalizer"),
            (0.0, 200.0, quarter, "past the target even at 1/4"),
            (14.0, 16.0, quarter, "1/4 just halves the step"),
            (14.5, 16.0, None, "1/4 would not halve the step"),
            (230.0, 10.0, None, "White balance, at full resolution"),
        ];
        for &(full_ms, scaled_ms, expected, case) in cases {
            let cost = DragCost { full_ms, scaled_ms };
            assert_eq!(drag_scale(cost), expected, "{case}: {cost:?}");
        }
    }

    /// The scales run from the largest down, each half the pixels of the one before.
    #[test]
    fn each_scale_halves_the_pixels_of_the_one_before() {
        for pair in DRAG_SCALES.windows(2) {
            let ratio = (pair[1] * pair[1]) / (pair[0] * pair[0]);
            assert!((ratio - 0.5).abs() < 1e-12, "{pair:?}");
        }
    }
}
