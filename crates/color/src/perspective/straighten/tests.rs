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

/// A line `length` long at `degrees` below the output's horizontal, y down.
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
/// way round, or at another length, a line gives the same.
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
        (-50.0, -40.0),
    ] {
        for length in [1.0, 30.0, 4000.0] {
            let [x, y] = line(degrees, length);
            for drawn in [[x, y], [-x, -y]] {
                let ours = straightening(drawn);
                assert!(close(ours, rotation), "{degrees}°, {length}: {ours}");
            }
        }
    }
}

/// A line of no length, or one whose angle is not a number, leaves the rotation as it is.
#[test]
fn a_line_of_no_length_changes_nothing() {
    assert_eq!(straightening([0.0, 0.0]), 0.0);
    assert_eq!(straightening([f32::NAN, 1.0]), 0.0);
}
