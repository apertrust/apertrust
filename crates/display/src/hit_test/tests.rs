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

use super::{Edge, Hit, HitMap, PixelRect, hit};

/// A window 1000 by 600 pixels, its title bar 60 pixels tall, a control at its start and
/// the caption buttons at its end, each 69 pixels wide: minimise and close holes, the
/// maximise button between them.
const SIZE: (i32, i32) = (1000, 600);

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
    PixelRect {
        left,
        top,
        right,
        bottom,
    }
}

fn map() -> HitMap {
    HitMap {
        caption: Some(rect(0, 0, 1000, 60)),
        holes: vec![
            rect(10, 5, 70, 55),
            rect(793, 0, 862, 60),
            rect(931, 0, 1000, 60),
        ],
        maximise: Some(rect(862, 0, 931, 60)),
        band: Some(9),
    }
}

#[test]
fn the_band_comes_before_the_maximise_button_and_the_caption() {
    let map = map();
    let at = |x, y| hit(&map, (x, y), SIZE);
    assert_eq!(at(0, 300), Hit::Edge(Edge::Left));
    assert_eq!(at(999, 300), Hit::Edge(Edge::Right));
    assert_eq!(at(500, 599), Hit::Edge(Edge::Bottom));
    assert_eq!(at(0, 599), Hit::Edge(Edge::BottomLeft));
    assert_eq!(at(999, 599), Hit::Edge(Edge::BottomRight));
    // Over the caption, its corners and over the caption buttons.
    assert_eq!(at(500, 0), Hit::Edge(Edge::Top));
    assert_eq!(at(0, 0), Hit::Edge(Edge::TopLeft));
    assert_eq!(at(8, 8), Hit::Edge(Edge::TopLeft));
    assert_eq!(at(999, 0), Hit::Edge(Edge::TopRight));
    assert_eq!(at(900, 8), Hit::Edge(Edge::Top));
    assert_eq!(at(995, 30), Hit::Edge(Edge::Right));
    // Just inside the band.
    assert_eq!(at(9, 300), Hit::Client);
    assert_eq!(at(500, 9), Hit::Caption);
    assert_eq!(at(900, 9), Hit::Maximise);
}

#[test]
fn no_band_while_maximised() {
    let map = HitMap {
        band: None,
        ..map()
    };
    let at = |x, y| hit(&map, (x, y), SIZE);
    assert_eq!(at(0, 300), Hit::Client);
    assert_eq!(at(500, 0), Hit::Caption);
    assert_eq!(at(0, 0), Hit::Caption);
    assert_eq!(at(900, 0), Hit::Maximise);
    assert_eq!(at(999, 599), Hit::Client);
}

#[test]
fn a_control_s_hole_is_client() {
    let map = map();
    let at = |x, y| hit(&map, (x, y), SIZE);
    assert_eq!(at(40, 30), Hit::Client);
    assert_eq!(at(10, 30), Hit::Client);
    // Just outside the hole, and between it and the caption buttons.
    assert_eq!(at(70, 30), Hit::Caption);
    assert_eq!(at(400, 30), Hit::Caption);
    // Minimise and close stay the app's.
    assert_eq!(at(800, 30), Hit::Client);
    assert_eq!(at(950, 30), Hit::Client);
}

#[test]
fn the_maximise_button_is_its_own() {
    let map = map();
    let at = |x, y| hit(&map, (x, y), SIZE);
    assert_eq!(at(862, 30), Hit::Maximise);
    assert_eq!(at(930, 59), Hit::Maximise);
    assert_eq!(at(931, 30), Hit::Client);
    assert_eq!(at(861, 30), Hit::Client);
    // Over a hole it overlaps, as a neighbour's margin does.
    let overlapped = HitMap {
        holes: vec![rect(850, 0, 880, 60)],
        ..map
    };
    assert_eq!(hit(&overlapped, (870, 30), SIZE), Hit::Maximise);
    assert_eq!(hit(&overlapped, (855, 30), SIZE), Hit::Client);
}

#[test]
fn outside_the_map_is_client() {
    let map = map();
    let at = |x, y| hit(&map, (x, y), SIZE);
    assert_eq!(at(500, 60), Hit::Client);
    assert_eq!(at(500, 300), Hit::Client);
    // Outside the client area, as winit's strip above it is.
    assert_eq!(at(500, -1), Hit::Client);
    assert_eq!(at(-1, 30), Hit::Client);
    assert_eq!(at(1000, 30), Hit::Client);
    // An empty map is client everywhere.
    let empty = HitMap::default();
    for (x, y) in [(0, 0), (500, 0), (900, 30), (999, 599), (500, 300)] {
        assert_eq!(hit(&empty, (x, y), SIZE), Hit::Client, "{x},{y}");
    }
}
