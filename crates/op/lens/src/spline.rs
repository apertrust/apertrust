// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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

//! darktable's linear spline, `_interpolate_linear_spline` (`docs/ports/lens.md`, Setup
//! on the CPU, The linear spline), over f32 for the maps and over dual numbers for the
//! setup's tangents.

use std::ops::{Add, Div, Mul, Sub};

use apertrust_color::dual::Dual;
use apertrust_color::perspective::Real;

/// A number the spline reads: f32, or a [`Dual`] carrying its tangents.
/// Comparisons read the value alone.
pub trait Scalar:
    Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self>
{
    /// A constant.
    fn of(value: f32) -> Self;
    /// Its value.
    fn value(self) -> f32;
    /// `self · a + b` with one rounding, C's `fmaf`.
    fn mul_add(self, a: Self, b: Self) -> Self;
}

impl Scalar for f32 {
    fn of(value: f32) -> Self {
        value
    }

    fn value(self) -> f32 {
        self
    }

    fn mul_add(self, a: Self, b: Self) -> Self {
        f32::mul_add(self, a, b)
    }
}

/// The tables' tangents by the four fine-tunes, `cor_dist_ft`, `cor_vig_ft`,
/// `cor_ca_r_ft` and `cor_ca_b_ft`, in that slot order.
impl Scalar for Dual {
    fn of(value: f32) -> Self {
        Real::of(value)
    }

    fn value(self) -> f32 {
        Real::value(self)
    }

    fn mul_add(self, a: Self, b: Self) -> Self {
        Real::mul_add(self, a, b)
    }
}

/// `_interpolate_linear_spline(xi, yi, n, x)`, `n` the slices' length: `yi[0]` below the
/// first knot, the first segment from 1 holding `x` interpolated, `fmaf(x − xi[i − 1],
/// dydx, yi[i − 1])` with the slope divided first, else `yi[n − 1]`. A
/// segment of zero width gives its start value, where darktable divides by zero (a
/// deliberate difference, `docs/ports/lens.md`, Precision and special values).
pub fn interpolate<S: Scalar>(xi: &[S], yi: &[S], x: S) -> S {
    let n = xi.len().min(yi.len());
    if n == 0 {
        return S::of(0.0);
    }
    if x.value() < xi[0].value() {
        return yi[0];
    }
    for i in 1..n {
        if x.value() >= xi[i - 1].value() && x.value() <= xi[i].value() {
            let width = xi[i] - xi[i - 1];
            if width.value() == 0.0 {
                return yi[i - 1];
            }
            let dydx = (yi[i] - yi[i - 1]) / width;
            return (x - xi[i - 1]).mul_add(dydx, yi[i - 1]);
        }
    }
    yi[n - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_darktables_segments() {
        let xi = [0.0f32, 0.25, 0.5, 1.0];
        let yi = [1.0f32, 2.0, 4.0, 3.0];
        for (x, expected) in [
            // Below the first knot, the first value.
            (-1.0, 1.0),
            // On a knot, the segment ending there: its end value.
            (0.25, 2.0),
            (0.5, 4.0),
            // Inside a segment, darktable's arithmetic: the slope, then one fused step.
            (
                0.375,
                (0.375f32 - 0.25).mul_add((4.0 - 2.0) / (0.5 - 0.25), 2.0),
            ),
            (
                0.75,
                (0.75f32 - 0.5).mul_add((3.0 - 4.0) / (1.0 - 0.5), 4.0),
            ),
            (
                0.3,
                (0.3f32 - 0.25).mul_add((4.0 - 2.0) / (0.5 - 0.25), 2.0),
            ),
            // Past every segment, the last value.
            (1.5, 3.0),
        ] {
            assert_eq!(interpolate(&xi, &yi, x), expected, "at {x}");
        }
    }

    #[test]
    fn its_last_step_is_fused() {
        // A slope of 1 + 2⁻¹² from −(1 + 2⁻¹¹) at 0, read at 1 + 2⁻¹²: fused, 2⁻²⁴; a
        // product rounded on its own would lose it and give 0.
        let y0 = -(1.0 + 2.0f32.powi(-11));
        let xi = [0.0f32, 4.0];
        let yi = [y0, 3.0 + 2.0f32.powi(-11)];
        let x = 1.0 + 2.0f32.powi(-12);
        assert_eq!(interpolate(&xi, &yi, x), 2.0f32.powi(-24));
    }

    #[test]
    fn it_takes_no_segment_where_knots_fall_back() {
        // Fujifilm's vignetting table past its knots: knots 0, values 0. A radius past the
        // last real knot finds no segment, [1.06, 0] and [0, 0] holding none, and takes
        // the last value, 0, as darktable does.
        let mut xi = [0.0f32; 16];
        let mut yi = [0.0f32; 16];
        for i in 0..10 {
            xi[i] = i as f32 * 0.118;
            yi[i] = 1.0;
        }
        assert_eq!(interpolate(&xi, &yi, 0.5), 1.0);
        assert_eq!(interpolate(&xi, &yi, 1.1), 0.0);
    }

    #[test]
    fn a_segment_of_zero_width_gives_its_start_value() {
        let xi = [0.0f32, 0.5, 0.5, 1.0];
        let yi = [1.0f32, 2.0, 7.0, 3.0];
        // 0.5 lies in the first segment, ending there.
        assert_eq!(interpolate(&xi, &yi, 0.5), 2.0);
        // Knots that repeat from the start: the first segment has no width.
        let xi = [0.5f32, 0.5, 1.0];
        let yi = [2.0f32, 7.0, 3.0];
        assert_eq!(interpolate(&xi, &yi, 0.5), 2.0);
    }
}
