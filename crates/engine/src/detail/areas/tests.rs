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

//! The areas of a round and their order, without a GPU, over grids of odd sizes and views
//! at the corners and the middle.

use super::*;

/// Stages of odd sizes, with and without a window, and the edges cut from them.
fn grids() -> Vec<([u32; 2], Option<[u32; 4]>, u32)> {
    vec![
        ([1000, 700], None, 256),
        ([999, 701], None, 128),
        ([4097, 3001], None, 1024),
        ([777, 555], Some([101, 37, 503, 411]), 64),
    ]
}

/// The whole stage or the window, as the areas cover it.
fn covered(stage: [u32; 2], window: Option<[u32; 4]>) -> [u32; 4] {
    window.unwrap_or([0, 0, stage[0], stage[1]])
}

#[test]
fn the_areas_tile_what_the_round_covers_once() {
    for (stage, window, edge) in grids() {
        let areas = Areas::of(stage, window, edge);
        let [x, y, width, height] = covered(stage, window);
        let mut seen = vec![0u8; (width * height) as usize];
        for index in 0..areas.len() {
            let [ax, ay, aw, ah] = areas.area(index);
            assert!(aw <= edge && ah <= edge, "{stage:?} {index}");
            for row in ay..ay + ah {
                for column in ax..ax + aw {
                    seen[((row - y) * width + column - x) as usize] += 1;
                }
            }
        }
        assert!(seen.iter().all(|&n| n == 1), "{stage:?} {window:?}");
    }
}

#[test]
fn a_stage_no_larger_than_an_edge_is_one_area() {
    let areas = Areas::of([1024, 683], None, EDGE);
    assert_eq!(areas.len(), 1);
    assert_eq!(areas.area(0), [0, 0, 1024, 683]);
}

#[test]
fn an_areas_window_holds_its_reach_inside_what_the_round_covers() {
    for (stage, window, edge) in grids() {
        let areas = Areas::of(stage, window, edge);
        let [cx, cy, cw, ch] = covered(stage, window);
        let (reach, overlap) = (29, 1);
        let size = |length: u32| (edge + 2 * reach + overlap).min(length);
        for index in 0..areas.len() {
            let [ax, ay, aw, ah] = areas.area(index);
            let [wx, wy, ww, wh] = areas.window(index, reach, overlap);
            // As large for every area, inside what the round covers.
            assert_eq!([ww, wh], [size(cw), size(ch)], "{stage:?} {index}");
            assert!(wx >= cx && wy >= cy && wx + ww <= cx + cw && wy + wh <= cy + ch);
            // Every pixel the area's values read, but past the covered part's edges.
            assert!(wx <= ax.saturating_sub(reach).max(cx));
            assert!(wy <= ay.saturating_sub(reach).max(cy));
            assert!(wx + ww >= (ax + aw + reach + overlap).min(cx + cw));
            assert!(wy + wh >= (ay + ah + reach + overlap).min(cy + ch));
        }
    }
}

#[test]
fn the_part_is_the_areas_a_region_meets() {
    let areas = Areas::of([1000, 700], None, 256);
    // Columns of 256 but the last, 232; rows of 256 but the last, 188: 4 × 3.
    assert_eq!(areas.len(), 12);
    // Inside one area; across four; touching an area's edge from outside it meets none
    // of it; two regions together.
    assert_eq!(areas.meeting(&[[10, 10, 20, 20]]), vec![0]);
    assert_eq!(areas.meeting(&[[250, 250, 10, 10]]), vec![0, 1, 4, 5]);
    assert_eq!(areas.meeting(&[[256, 0, 1, 256]]), vec![1]);
    assert_eq!(
        areas.meeting(&[[0, 0, 1, 1], [999, 699, 1, 1]]),
        vec![0, 11]
    );
    assert_eq!(areas.meeting(&[[0, 0, 1000, 700]]).len(), 12);
}

#[test]
fn the_rest_runs_nearest_the_views_centre_first() {
    for (stage, window, edge) in grids() {
        let areas = Areas::of(stage, window, edge);
        let [x, y, width, height] = covered(stage, window).map(f64::from);
        let corners_and_middle = [
            [x, y],
            [x + width, y],
            [x, y + height],
            [x + width, y + height],
            [x + width / 2.0, y + height / 2.0],
        ];
        for at in corners_and_middle {
            let none = Coverage::new(1, areas.len());
            let order = areas.nearest(at, &none);
            assert_eq!(order.len(), areas.len());
            let distance = |index: usize| {
                let [cx, cy] = centre(areas.area(index));
                (cx - at[0]).powi(2) + (cy - at[1]).powi(2)
            };
            for pair in order.windows(2) {
                let (a, b) = (distance(pair[0]), distance(pair[1]));
                assert!(a < b || (a == b && pair[0] < pair[1]), "{stage:?} {at:?}");
            }
        }
    }
}

#[test]
fn equal_distances_keep_row_order() {
    // Four areas of 100 around the stage's centre, all as far from it.
    let areas = Areas::of([200, 200], None, 100);
    let none = Coverage::new(1, areas.len());
    assert_eq!(areas.nearest([100.0, 100.0], &none), vec![0, 1, 2, 3]);
}

#[test]
fn a_pan_orders_the_rest_again_without_those_done() {
    let areas = Areas::of([1000, 700], None, 256);
    let mut coverage = Coverage::new(7, areas.len());
    // The part at the top left done.
    for index in areas.meeting(&[[0, 0, 300, 300]]) {
        coverage.mark(index);
    }
    let before = areas.nearest([150.0, 150.0], &coverage);
    assert!(!before.iter().any(|&index| coverage.done(index)));
    assert_eq!(before.len(), areas.len() - 4);
    // Panned to the bottom right: its nearest first now.
    let after = areas.nearest([990.0, 690.0], &coverage);
    assert_eq!(after[0], 11);
    assert_ne!(before, after);
    let mut same = after.clone();
    same.sort_unstable();
    let mut was = before;
    was.sort_unstable();
    assert_eq!(same, was, "the same areas left, in another order");
}

#[test]
fn a_coverage_is_complete_once_every_area_is_done() {
    // More than a word's bits; untouched until its first area is done, in the second word.
    let mut coverage = Coverage::new(3, 70);
    assert_eq!(coverage.key(), 3);
    assert!(!coverage.complete());
    assert!(coverage.untouched());
    for index in (0..70).rev() {
        assert!(!coverage.done(index));
        coverage.mark(index);
        assert!(coverage.done(index));
        assert!(!coverage.untouched());
    }
    assert!(coverage.complete());
    let mut some = Coverage::new(3, 70);
    some.mark(65);
    assert_eq!(some.missing(&[1, 65, 69]), vec![1, 69]);
}
