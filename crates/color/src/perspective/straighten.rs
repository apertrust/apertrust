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
//! right-drag writes and Freehand rotation's line writes here.

/// The shortest line that straightens, in points on the screen: darktable's
/// `DT_PIXEL_APPLY_DPI(25)`. Only a client measures points, so it applies this as the line
/// is let go; [`straightening`] takes the line where the photo mode's points are mapped,
/// in the operation's output (decision 124).
pub const LEAST_LINE: f32 = 25.0;

/// The rotation, in the degrees the Rotation slider shows, that levels `line`, the line
/// drawn from its start to its end in the operation's output, or sets it upright where it
/// is nearer vertical: darktable's `_calculate_straightening`, the slider's new value then
/// its value plus this. darktable takes the line drawn on the screen back to the output
/// through the geometries after the operation (`dt_dev_distort_backtransform_plus`); the
/// session maps a photo mode's points so before the tool reads them, so only the line's
/// direction in the output counts here, in any unit. 0, as darktable's, for a line of no
/// length and one whose angle is not a number.
pub fn straightening(line: [f32; 2]) -> f32 {
    // darktable's `M_PI_2f`, `M_PI_4f` and `M_PI_F`.
    use std::f32::consts::{FRAC_PI_2 as HALF_PI, FRAC_PI_4 as QUARTER_PI, PI};
    // darktable maps the line's two ends, (0, 0) and the line, and takes the first less
    // the second, then points it right.
    let (mut dx, mut dy) = (-line[0], -line[1]);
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
