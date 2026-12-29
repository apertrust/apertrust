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
use crate::DISTORT;
use crate::geometry::LensfunGeometry;
use crate::lensfun::{geometry, pipe_size};
use crate::testing::{NEWTON_LENSES, lensfun_params};
use apertrust_plugin::{Geometry, ImageContext, Value};

/// The Sigma 8mm circular fisheye in distort mode, whose Newton iterations leave the
/// frame's corners unsolved, on a photo of `size`.
fn sigma(size: [u32; 2]) -> LensfunGeometry {
    let params = lensfun_params(&NEWTON_LENSES[0], &[("inverse", Value::Choice(DISTORT))]);
    geometry(&params, &ImageContext::full(size[0], size[1])).unwrap()
}

fn stage(size: [u32; 2]) -> Extent {
    Extent {
        full: size,
        scaled: size,
        scale: 1.0,
    }
}

/// Every position a tile's pixels sample, clamped to the bounds, lies in the box its
/// cells give: over a grid of tiles off the cells' of a 601 × 400 photo, corners among
/// them.
#[test]
fn the_reads_hold_every_position_of_the_tile_s_pixels() {
    let size = [601, 400];
    let maps = sigma(size);
    let input = stage(size);
    let (modifier, _) = maps
        .committed
        .modifier(pipe_size(1.0, size), false)
        .unwrap();
    let checks = maps.committed.nan_checks();
    let bounds = maps.input_region(&input, [0, 0, size[0], size[1]]);
    let [bx, by, bw, bh] = bounds.map(|side| side as f32);
    for ty in (0..size[1]).step_by(45) {
        for tx in (0..size[0]).step_by(70) {
            let tile = [tx, ty, 70.min(size[0] - tx), 45.min(size[1] - ty)];
            let Cell::Box([x0, x1, y0, y1]) = reads(&modifier, checks, &input, tile, bounds) else {
                panic!("{tile:?}: a box");
            };
            for y in ty..ty + tile[3] {
                for x in tx..tx + tile[2] {
                    let positions = modifier
                        .apply_subpixel_geometry_distortion(x as f32, y as f32)
                        .unwrap();
                    for [px, py] in positions {
                        let [px, py] = [px.clamp(bx, bx + bw - 1.0), py.clamp(by, by + bh - 1.0)];
                        assert!(
                            (x0..=x1).contains(&px) && (y0..=y1).contains(&py),
                            "{tile:?}, pixel ({x}, {y}): ({px}, {py}) outside \
                             [{x0}, {x1}] × [{y0}, {y1}]",
                        );
                    }
                }
            }
        }
    }
}

/// A sweep is kept: asked again for the same tile with the same modifier and bounds, its
/// cells are those swept the first time, and other bounds sweep anew, the oldest of more
/// than [`KEPT`] sweeps dropped.
#[test]
fn a_sweep_is_kept_for_the_same_modifier_and_bounds() {
    let size = [301, 200];
    let maps = sigma(size);
    let input = stage(size);
    let (modifier, _) = maps
        .committed
        .modifier(pipe_size(1.0, size), false)
        .unwrap();
    let checks = maps.committed.nan_checks();
    let tile = [0, 0, 64, 64];
    let kept = Sweeps::new();
    let key = |bounds| Key {
        modifier: modifier.clone(),
        checks,
        bounds,
        scaled: size,
    };
    let swept = |bounds| {
        let sweeps = kept.0.lock().unwrap();
        let sweep = sweeps.iter().find(|sweep| sweep.key == key(bounds));
        sweep.map(|sweep| {
            (sweep.cells.lock().unwrap().iter())
                .filter(|cell| **cell != Cell::Unswept)
                .count()
        })
    };
    let bounds = maps.input_region(&input, [0, 0, size[0], size[1]]);
    let first = kept.reads(&modifier, checks, &input, tile, bounds);
    // The tile's two cells across and two down.
    assert_eq!(swept(bounds), Some(4));
    assert_eq!(kept.reads(&modifier, checks, &input, tile, bounds), first);
    assert_eq!(swept(bounds), Some(4));
    let others: Vec<[u32; 4]> = (1..=KEPT as u32)
        .map(|k| [k, 0, size[0] - k, size[1]])
        .collect();
    for &other in &others {
        kept.reads(&modifier, checks, &input, tile, other);
        assert_eq!(swept(other), Some(4), "{other:?}");
    }
    assert_eq!(swept(bounds), None, "the oldest dropped");
}

#[test]
fn a_tile_over_a_cell_that_may_sample_anywhere_may_too() {
    let reads = [
        Cell::Nothing,
        Cell::Box([1.0, 2.0, 3.0, 4.0]),
        Cell::Anywhere,
    ];
    let all = reads
        .iter()
        .fold(Cell::Nothing, |all, cell| all.with(*cell));
    assert_eq!(all, Cell::Anywhere);
    assert_eq!(
        Cell::Box([1.0, 2.0, 3.0, 4.0]).with(Cell::Box([0.0, 1.5, 3.5, 5.0])),
        Cell::Box([0.0, 2.0, 3.0, 5.0])
    );
    assert_eq!(Cell::Nothing.with(Cell::Nothing), Cell::Nothing);
}
