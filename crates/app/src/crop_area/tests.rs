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

use eframe::egui::{pos2, vec2};

use super::*;

const EDGES: [f32; 4] = [0.1, 0.2, 0.7, 0.9];

/// The corners the session reports for `EDGES` with nothing after the tool, and turned a
/// quarter clockwise after it: the output's (x, y) at the frame's (1 − y, x).
fn reported(turned: bool) -> [[f32; 2]; 4] {
    let [l, t, r, b] = EDGES;
    let corners = [[l, t], [l, b], [r, b], [r, t]];
    if turned {
        corners.map(|[x, y]| [1.0 - y, x])
    } else {
        corners
    }
}

fn near(a: Pos2, b: Pos2) -> bool {
    (a - b).length() < 1e-5
}

/// The map the reported corners and edges give puts any other edges where the session
/// would, upright and turned, and takes a move in the frame back to the output's.
#[test]
fn the_map_puts_other_edges_where_the_session_would() {
    for turned in [false, true] {
        let map = Map::of(reported(turned), EDGES).unwrap();
        let moved = [0.2, 0.25, 0.8, 0.95];
        let [l, t, r, b] = moved;
        let expected = [[l, t], [l, b], [r, b], [r, t]]
            .map(|[x, y]| if turned { pos2(1.0 - y, x) } else { pos2(x, y) });
        for (ours, theirs) in map.corners(moved).iter().zip(expected) {
            assert!(near(*ours, theirs), "{turned}: {ours:?} {theirs:?}");
        }
        // A move right on the frame is a move up the output once turned clockwise.
        let back = map.back(vec2(0.1, 0.0)).unwrap();
        let expected = if turned {
            vec2(0.0, -0.1)
        } else {
            vec2(0.1, 0.0)
        };
        assert!((back - expected).length() < 1e-5, "{turned}: {back:?}");
    }
    assert_eq!(Map::of(reported(false), [0.5, 0.2, 0.5, 0.9]), None);
}

/// A press inside the area takes it, its edge too; one outside does not, whichever way
/// round its corners run.
#[test]
fn a_point_is_inside_the_area_or_not() {
    let corners = [
        pos2(10.0, 10.0),
        pos2(10.0, 50.0),
        pos2(90.0, 50.0),
        pos2(90.0, 10.0),
    ];
    let reversed = [corners[3], corners[2], corners[1], corners[0]];
    for corners in [corners, reversed] {
        assert!(inside(&corners, pos2(50.0, 30.0)));
        assert!(inside(&corners, pos2(10.0, 30.0)));
        assert!(!inside(&corners, pos2(5.0, 30.0)));
        assert!(!inside(&corners, pos2(50.0, 60.0)));
    }
}
