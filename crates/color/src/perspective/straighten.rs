// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2026  darktable developers (ported from src/iop/ashift.c)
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

//! Rotate and perspective's straightening line (decision 125): darktable's
//! `_calculate_straightening` (`src/iop/ashift.c:4070-4110`), the rotation that makes a
//! line drawn on the photo level, or upright where it is nearer vertical, which its
//! right-drag writes and the Straighten cursor's line writes here.

/// The shortest line that straightens, in points on the screen: darktable's
/// `DT_PIXEL_APPLY_DPI(25)`.
pub const LEAST_LINE: f32 = 25.0;

/// The rotation, in the degrees the Rotation slider shows, that levels `line`, the line
/// drawn from its start to its end in points on the screen, or sets it upright where it
/// is nearer vertical: darktable's `_calculate_straightening`, the slider's new value then
/// its value plus this. `axes` are the operation's output's x and y on the screen, each of
/// length 1, as the geometries after the operation turn and mirror them, darktable's
/// `dt_dev_distort_backtransform_plus` from the operation's place, which take the line
/// back to the output. 0, as darktable's, for a line under [`LEAST_LINE`], one whose angle
/// is not a number, and axes that span no plane.
pub fn straightening(line: [f32; 2], axes: [[f32; 2]; 2]) -> f32 {
    // darktable's `M_PI_2f`, `M_PI_4f` and `M_PI_F`.
    use std::f32::consts::{FRAC_PI_2 as HALF_PI, FRAC_PI_4 as QUARTER_PI, PI};
    if line[0].hypot(line[1]) < LEAST_LINE {
        return 0.0;
    }
    // The line in the output: its coefficients along the two axes.
    let [[ux, uy], [wx, wy]] = axes;
    let det = ux * wy - uy * wx;
    if det == 0.0 {
        return 0.0;
    }
    let along = (line[0] * wy - line[1] * wx) / det;
    let across = (ux * line[1] - uy * line[0]) / det;
    // darktable maps the line's two ends, (0, 0) and the line, and takes the first less
    // the second, then points it right.
    let (mut dx, mut dy) = (-along, -across);
    if dx < 0.0 {
        dx = -dx;
        dy = -dy;
    }
    let angle = libm::atan2f(dy, dx);
    if !(-HALF_PI..=HALF_PI).contains(&angle) {
        return 0.0;
    }
    let close = if angle > QUARTER_PI {
        HALF_PI - angle
    } else if angle < -QUARTER_PI {
        -HALF_PI - angle
    } else {
        -angle
    };
    // darktable's `rad2degf`, then held to ±180°.
    let mut a = close / PI * 180.0;
    if a < -180.0 {
        a += 360.0;
    }
    if a > 180.0 {
        a -= 360.0;
    }
    a
}

#[cfg(test)]
mod tests;
