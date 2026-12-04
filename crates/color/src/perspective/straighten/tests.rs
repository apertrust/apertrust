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

/// No geometry after the operation: its x right and its y down on the screen.
const UPRIGHT: [[f32; 2]; 2] = [[1.0, 0.0], [0.0, 1.0]];
/// A quarter turn clockwise after it: its x points down the screen, its y to the left.
const QUARTER: [[f32; 2]; 2] = [[0.0, 1.0], [-1.0, 0.0]];
/// Mirrored left to right after it: its x points left.
const MIRRORED: [[f32; 2]; 2] = [[-1.0, 0.0], [0.0, 1.0]];

/// A line `length` points long at `degrees` below the screen's horizontal, y down.
fn line(degrees: f32, length: f32) -> [f32; 2] {
    let radians = degrees.to_radians();
    [length * radians.cos(), length * radians.sin()]
}

fn close(ours: f32, theirs: f32) -> bool {
    (ours - theirs).abs() < 1e-4
}

/// darktable's answers, worked from `_calculate_straightening`: a line within 45° of level
/// is levelled, its angle taken off the rotation; one nearer vertical is set upright, so
/// at 46° the slider gains 44° and at 89° one. A level line needs nothing. Drawn the other
/// way round, a line gives the same.
#[test]
fn a_line_is_levelled_or_set_upright_whichever_is_nearer() {
    for (degrees, rotation) in [
        (0.0, 0.0),
        (10.0, -10.0),
        (44.0, -44.0),
        (46.0, 44.0),
        (89.0, 1.0),
        (-10.0, 10.0),
        (-46.0, -44.0),
    ] {
        let [x, y] = line(degrees, 30.0);
        for drawn in [[x, y], [-x, -y]] {
            let ours = straightening(drawn, UPRIGHT);
            assert!(close(ours, rotation), "{degrees}°: {ours}");
        }
    }
}

/// A quarter turn after the operation takes the line back to the output first, as
/// darktable's `dt_dev_distort_backtransform_plus` does: a line 10° off level on the screen
/// is 10° off upright in the output, set upright by the same rotation, which turns the
/// screen as it turns the output. A mirror reverses it.
#[test]
fn the_line_is_taken_back_through_the_geometries_after_the_operation() {
    for (degrees, rotation) in [
        (0.0, 0.0),
        (10.0, -10.0),
        (44.0, -44.0),
        (46.0, 44.0),
        (89.0, 1.0),
    ] {
        let turned = straightening(line(degrees, 30.0), QUARTER);
        assert!(close(turned, rotation), "{degrees}° turned: {turned}");
        let mirrored = straightening(line(degrees, 30.0), MIRRORED);
        assert!(
            close(mirrored, -rotation),
            "{degrees}° mirrored: {mirrored}"
        );
    }
}

/// A line under 25 points on the screen is ignored, whatever its angle; 25 is enough.
#[test]
fn a_line_under_25_points_is_ignored() {
    assert_eq!(straightening(line(10.0, 24.9), UPRIGHT), 0.0);
    assert_eq!(straightening(line(46.0, 20.0), QUARTER), 0.0);
    assert_eq!(straightening([0.0, 0.0], UPRIGHT), 0.0);
    assert!(close(straightening(line(10.0, 25.0), UPRIGHT), -10.0));
}

/// Axes that span no plane, which no geometry gives, leave the rotation as it is.
#[test]
fn axes_spanning_no_plane_change_nothing() {
    assert_eq!(
        straightening(line(10.0, 30.0), [[1.0, 0.0], [1.0, 0.0]]),
        0.0
    );
}
