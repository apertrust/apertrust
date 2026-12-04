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

use eframe::egui::vec2;

use super::axes;

/// The output's axes on the screen follow its crop area's corners as the geometries after
/// the tool put them: straight on the photo as it is, turned with a quarter turn
/// clockwise, its x then pointing down and its y to the left, whatever the photo's shape;
/// none for an area with no width.
#[test]
fn the_axes_follow_the_corners_on_the_screen() {
    let straight = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    // A quarter turn clockwise, (x, y) to (1 - y, x), as the session maps the corners.
    let turned = straight.map(|[x, y]| [1.0 - y, x]);
    for (corners, expected) in [
        (straight, [[1.0, 0.0], [0.0, 1.0]]),
        (turned, [[0.0, 1.0], [-1.0, 0.0]]),
    ] {
        for size in [vec2(300.0, 200.0), vec2(200.0, 300.0)] {
            let found = axes(corners, size).expect("axes");
            for (ours, theirs) in found.iter().flatten().zip(expected.iter().flatten()) {
                assert!((ours - theirs).abs() < 1e-6, "{found:?}, {expected:?}");
            }
        }
    }
    // A crop area's width taken the photo's way: its axes are the screen's, unit long.
    let wide = [[0.1, 0.2], [0.1, 0.6], [0.5, 0.6], [0.5, 0.2]];
    let found = axes(wide, vec2(400.0, 100.0)).expect("axes");
    assert_eq!(found, [[1.0, 0.0], [0.0, 1.0]]);
    let flat = [[0.5, 0.0], [0.5, 1.0], [0.5, 1.0], [0.5, 0.0]];
    assert_eq!(axes(flat, vec2(300.0, 200.0)), None);
}
