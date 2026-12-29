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

use apertrust_color::interpolation::Pixel4c;
use apertrust_color::perspective::Correction;

use super::*;
use crate::Margins;
use crate::testing::{SIZE, TEST_0018};

fn geometry(margins: Margins, interpolator: Interpolator) -> AshiftGeometry {
    AshiftGeometry {
        committed: Committed {
            correction: TEST_0018,
            margins,
        },
        interpolator,
    }
}

const CROPPED: Margins = Margins {
    cl: 0.05,
    cr: 0.93,
    ct: 0.04,
    cb: 0.97,
};

/// The input stage at `scale`, its size rounded as the planner rounds it.
fn stage(scale: f32) -> Extent {
    Extent {
        full: SIZE,
        scaled: SIZE.map(|side| (side as f32 * scale).round() as u32),
        scale,
    }
}

/// darktable's `modify_roi_out` at scale 1, restated from `ashift.c:1141-1210` over the
/// forward matrix: `None` for the insane-data bypass.
fn dt_modify_roi_out(h: &Matrix<f32>, [w, ht]: [u32; 2], m: Margins) -> Option<[i32; 2]> {
    let (mut xm, mut x_max, mut ym, mut y_max) = (f32::MAX, -f32::MAX, f32::MAX, -f32::MAX);
    let (width, height) = (w as i32, ht as i32);
    let mut y = 0;
    while y < height {
        let mut x = 0;
        while x < width {
            let pin = [x as f32 / 1.0, y as f32 / 1.0, 1.0];
            let mut pout = mat3mulv(h, pin);
            pout[0] /= pout[2];
            pout[1] /= pout[2];
            pout[0] *= 1.0;
            pout[1] *= 1.0;
            xm = if xm < pout[0] { xm } else { pout[0] };
            x_max = if x_max > pout[0] { x_max } else { pout[0] };
            ym = if ym < pout[1] { ym } else { pout[1] };
            y_max = if y_max > pout[1] { y_max } else { pout[1] };
            x += width - 1;
        }
        y += height - 1;
    }
    let out_w = ((x_max - xm + 1.0) * (m.cr - m.cl)).floor() as i32;
    let out_h = ((y_max - ym + 1.0) * (m.cb - m.ct)).floor() as i32;
    (out_w >= 4 && out_h >= 4).then_some([out_w, out_h])
}

/// darktable's `modify_roi_in`, restated from `ashift.c:1212-1287`, `orig_w` the
/// planner's scaled size, without Apertrust's final cut at the input's edge, each
/// position scaled before it is divided by w, as darktable's build computes it.
fn dt_modify_roi_in(
    g: &AshiftGeometry,
    input: &Extent,
    [ox, oy, ow, oh]: [u32; 4],
    itor_width: i32,
) -> [i32; 4] {
    let ih = g.inverse_matrix(input.full);
    let m = g.committed.margins;
    let buf_out = g.extent(input.full);
    let scale = input.scale;
    let orig_w = input.scaled[0] as f32;
    let orig_h = input.scaled[1] as f32;
    // The clip offset as darktable's build computes it, ((cl · s) · W_out) / (cr − cl).
    let cx = m.cl * scale * buf_out[0] as f32 / (m.cr - m.cl);
    let cy = m.ct * scale * buf_out[1] as f32 / (m.cb - m.ct);
    let (mut xm, mut x_max, mut ym, mut y_max) = (f32::MAX, -f32::MAX, f32::MAX, -f32::MAX);
    let (width, height) = (ow as i32, oh as i32);
    let mut y = 0;
    while y < height {
        let mut x = 0;
        while x < width {
            let mut pout = [
                (ox as i32 + x) as f32 + cx,
                (oy as i32 + y) as f32 + cy,
                1.0,
            ];
            pout[0] /= scale;
            pout[1] /= scale;
            let mut pin = mat3mulv(&ih, pout);
            pin[0] = scale * pin[0] / pin[2];
            pin[1] = scale * pin[1] / pin[2];
            xm = if xm < pin[0] { xm } else { pin[0] };
            x_max = if x_max > pin[0] { x_max } else { pin[0] };
            ym = if ym < pin[1] { ym } else { pin[1] };
            y_max = if y_max > pin[1] { y_max } else { pin[1] };
            if width == 1 {
                break;
            }
            x += width - 1;
        }
        if height == 1 {
            break;
        }
        y += height - 1;
    }
    let iw1 = itor_width as f32;
    let iw2 = 2.0 * iw1;
    let mut rx = (xm - iw1) as i32;
    let mut ry = (ym - iw1) as i32;
    let mut rw = (x_max + iw2 - xm + 1.0) as i32;
    let mut rh = (y_max + iw2 - ym + 1.0) as i32;
    let clamp = |x: i32, low: i32, high: i32| {
        if x > high {
            high
        } else if x < low {
            low
        } else {
            x
        }
    };
    rx = clamp(rx, 0, orig_w.floor() as i32);
    ry = clamp(ry, 0, orig_h.floor() as i32);
    rw = clamp(rw, 4, orig_w.floor() as i32 - rx);
    rh = clamp(rh, 4, orig_h.floor() as i32 - ry);
    [rx, ry, rw, rh]
}

#[test]
fn extent_is_modify_roi_out() {
    for margins in [Margins::FULL, CROPPED] {
        let g = geometry(margins, Interpolator::Bicubic);
        let expected = dt_modify_roi_out(&g.forward_matrix(SIZE), SIZE, margins)
            .map(|side| side.map(|s| s as u32));
        assert_eq!(g.cropped_extent(SIZE), expected, "{margins:?}");
        assert_eq!(Some(g.extent(SIZE)), expected, "{margins:?}");
    }
    let full = geometry(Margins::FULL, Interpolator::Bicubic).extent(SIZE);
    // The rotation and shifts grow the box past the input.
    assert!(full[0] > SIZE[0] && full[1] > SIZE[1], "{full:?}");
    // Under 4 pixels on a side the output is the input, and every map the identity.
    let thin = geometry(
        Margins {
            cl: 0.5,
            cr: 0.5005,
            ..Margins::FULL
        },
        Interpolator::Bicubic,
    );
    assert_eq!(thin.cropped_extent(SIZE), None);
    assert_eq!(thin.extent(SIZE), SIZE);
    let region = [10, 20, 300, 200];
    assert_eq!(thin.input_region(&stage(1.0), region), region);
    assert_eq!(thin.forward(SIZE, [12.5, 7.0]), Some([12.5, 7.0]));
    assert_eq!(thin.backward(SIZE, [12.5, 7.0]), Some([12.5, 7.0]));
}

/// The output regions the tests take: the whole output, tiles across it and at its
/// corners, a single row and column, at `scale`.
fn regions(g: &AshiftGeometry, scale: f32) -> Vec<[u32; 4]> {
    let extent = g.extent(SIZE);
    let [w, h] = extent.map(|side| (side as f32 * scale).round() as u32);
    let mut all = vec![[0, 0, w, h]];
    for tile in [64, 100, 333] {
        for ty in (0..h).step_by(tile as usize * 3) {
            for tx in (0..w).step_by(tile as usize * 2) {
                all.push([tx, ty, tile.min(w - tx), tile.min(h - ty)]);
            }
        }
    }
    all.push([w - 1, 0, 1, h]);
    all.push([0, h - 1, w, 1]);
    all
}

#[test]
fn input_region_is_modify_roi_in() {
    for margins in [Margins::FULL, CROPPED] {
        for interpolator in Interpolator::ALL {
            let g = geometry(margins, interpolator);
            for scale in [1.0, 0.5, 0.3127] {
                let input = stage(scale);
                for region in regions(&g, scale) {
                    let ours = g.input_region(&input, region);
                    let theirs = dt_modify_roi_in(&g, &input, region, interpolator.width());
                    // darktable's, cut where its clamp leaves the input, and where it
                    // starts at the input's edge with no width, the edge's last pixel.
                    let [x, y, width, height] = theirs;
                    let x = x.min(input.scaled[0] as i32 - 1);
                    let y = y.min(input.scaled[1] as i32 - 1);
                    let cut = [
                        x,
                        y,
                        width.min(input.scaled[0] as i32 - x).max(1),
                        height.min(input.scaled[1] as i32 - y).max(1),
                    ]
                    .map(|side| side as u32);
                    assert_eq!(ours, cut, "{interpolator:?} at {scale}, {region:?}");
                }
            }
        }
    }
}

/// A rotation large enough that a corner's taps start left of and above the input: the
/// truncation toward zero of a negative bound, then the clamp to 0.
#[test]
fn a_negative_bound_truncates_toward_zero_then_clamps() {
    let mut g = geometry(Margins::FULL, Interpolator::Lanczos3);
    g.committed.correction.rotation = 30.0;
    let input = stage(1.0);
    let extent = g.extent(SIZE);
    let corner = [0, 0, 16, 16];
    let [xm, _, ym, _] = g.source_box(&input, corner);
    assert!(xm - 3.0 < 0.0 || ym - 3.0 < 0.0, "{xm}, {ym}");
    let region = g.input_region(&input, corner);
    let theirs = dt_modify_roi_in(&g, &input, corner, 3).map(|side| side as u32);
    assert_eq!(region, theirs);
    assert!(region[0] == 0 || region[1] == 0, "{region:?}");
    let whole = [0, 0, extent[0], extent[1]];
    assert_eq!(g.input_region(&input, whole), [0, 0, SIZE[0], SIZE[1]]);
}

/// A 45° rotation of a 1000 × 1000 photo: a 16 × 16 region at the output's lower-right
/// corner maps wholly past the photo's bottom edge, where darktable's region starts at
/// the edge with no height. Ours keeps the edge's last row, so the planner, which refuses
/// an empty region, plans it; every position lies outside it, so the kernel reads none.
#[test]
fn a_region_wholly_past_the_edge_keeps_a_pixel_of_it() {
    let g = AshiftGeometry {
        committed: Committed {
            correction: Correction {
                rotation: 45.0,
                lensshift_v: 0.0,
                lensshift_h: 0.0,
                shear: 0.0,
                ..TEST_0018
            },
            margins: Margins::FULL,
        },
        interpolator: Interpolator::Bicubic,
    };
    let size = [1000, 1000];
    let input = Extent {
        full: size,
        scaled: size,
        scale: 1.0,
    };
    let [width, height] = g.extent(size);
    let corner = [width - 16, height - 16, 16, 16];
    let [_, _, ym, _] = g.source_box(&input, corner);
    let reach = Interpolator::Bicubic.width() as f32;
    assert!(ym - reach >= 1000.0, "{ym}");
    let theirs = dt_modify_roi_in(&g, &input, corner, 2);
    assert!(theirs[3] <= 0, "{theirs:?}");
    let [x, y, w, h] = g.input_region(&input, corner);
    assert_eq!([y, h], [999, 1], "{:?}", [x, y, w, h]);
    assert!(w >= 1 && x + w <= size[0], "{:?}", [x, y, w, h]);
}

/// Test 0018's output regions past the photo's right and bottom edges, where darktable's
/// region starts at the edge with no width or height, and a 5° rotation's corners: each
/// input region holds a pixel and lies inside the input.
#[test]
fn a_region_off_the_photo_stays_inside_the_input() {
    let input = stage(1.0);
    for interpolator in Interpolator::ALL {
        let g = geometry(Margins::FULL, interpolator);
        for past in [[4053, 0, 32, 32], [0, 2720, 32, 32]] {
            let [_, _, width, height] = dt_modify_roi_in(&g, &input, past, interpolator.width());
            assert!(width <= 0 || height <= 0, "{interpolator:?}, {past:?}");
            check_inside(&g, &input, past);
        }
        let mut rotated = g;
        rotated.committed.correction.rotation = 5.0;
        let [w, h] = rotated.extent(SIZE);
        for [x, y] in [[0, 0], [w - 32, 0], [0, h - 32], [w - 32, h - 32]] {
            check_inside(&rotated, &input, [x, y, 32, 32]);
        }
    }
}

fn check_inside(g: &AshiftGeometry, input: &Extent, output: [u32; 4]) {
    let [x, y, w, h] = g.input_region(input, output);
    let [iw, ih] = input.scaled;
    assert!(w >= 1 && h >= 1, "{output:?}: {:?}", [x, y, w, h]);
    assert!(x + w <= iw && y + h <= ih, "{output:?}: {:?}", [x, y, w, h]);
}

/// Every pixel of the input stage, at the pipe's scale, the taps of output pixel
/// `pixel` read, mirrored at `bounds`, as the kernel is to read them.
fn reads(g: &AshiftGeometry, input: &Extent, bounds: [u32; 4], pixel: [i64; 2]) -> Vec<[u32; 2]> {
    let extent = g.extent(input.full);
    let inverse = g.inverse_matrix(input.full);
    let clip = g.clip(extent, input.scale);
    let position = AshiftGeometry::source(&inverse, clip, input.scale, pixel);
    reads_at(g.interpolator, position, bounds)
}

/// Every pixel the taps at `position`, in the input stage at the pipe's scale, read,
/// mirrored at `bounds`: none where its floor falls outside −1 to the last pixel,
/// `Pixel4c`'s `outside`, tested before the taps are made, so that a position millions of
/// pixels away, near the horizon, never reaches them, and a sweep of many stays fast.
fn reads_at(interpolator: Interpolator, [px, py]: [f32; 2], bounds: [u32; 4]) -> Vec<[u32; 2]> {
    let at = [px - bounds[0] as f32, py - bounds[1] as f32];
    let [width, height] = [bounds[2] as f32, bounds[3] as f32];
    if !(at[0] >= -1.0 && at[0] < width && at[1] >= -1.0 && at[1] < height) {
        return Vec::new();
    }
    let sample = Pixel4c::new(interpolator, at, [bounds[2] as usize, bounds[3] as usize]);
    assert!(!sample.outside, "{at:?}");
    let mut all = Vec::new();
    for i in 0..sample.count {
        for j in 0..sample.count {
            all.push([
                bounds[0] + sample.column(j) as u32,
                bounds[1] + sample.row(i) as u32,
            ]);
        }
    }
    all
}

#[test]
fn tile_region_holds_every_mirrored_tap() {
    // A small stage, so every pixel of every tile is checked.
    let full = [360, 240];
    for margins in [Margins::FULL, CROPPED] {
        for interpolator in Interpolator::ALL {
            let g = geometry(margins, interpolator);
            for scale in [1.0, 0.5, 0.3127] {
                let input = Extent {
                    full,
                    scaled: full.map(|side| (side as f32 * scale).round() as u32),
                    scale,
                };
                let [w, h] = g
                    .extent(full)
                    .map(|side| (side as f32 * scale).round() as u32);
                let bounds = g.input_region(&input, [0, 0, w, h]);
                // Tiles off any workgroup grid, the last cut at the edge.
                for tile in [37u32, 101] {
                    for ty in (0..h).step_by(tile as usize) {
                        for tx in (0..w).step_by(tile as usize) {
                            let output = [tx, ty, tile.min(w - tx), tile.min(h - ty)];
                            let region = g.tile_region(&input, output, bounds);
                            let [rx, ry, rw, rh] = region;
                            assert!(
                                rx >= bounds[0]
                                    && ry >= bounds[1]
                                    && rx + rw <= bounds[0] + bounds[2]
                                    && ry + rh <= bounds[1] + bounds[3]
                                    && rw > 0
                                    && rh > 0,
                                "{region:?} outside {bounds:?}"
                            );
                            for j in ty..ty + output[3] {
                                for i in tx..tx + output[2] {
                                    let pixel = [i64::from(i), i64::from(j)];
                                    for [x, y] in reads(&g, &input, bounds, pixel) {
                                        assert!(
                                            (rx..rx + rw).contains(&x)
                                                && (ry..ry + rh).contains(&y),
                                            "{interpolator:?} at {scale}: {output:?} reads \
                                             ({x}, {y}) outside {region:?}"
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The tiles of `tile` pixels across the output that the horizon crosses, the line where
/// the inverse's w is 0: w is affine in the output, so those whose corners' w differ in
/// sign. Each row of tiles is searched only around where the line crosses its first and
/// last rows, since the output at the soft ends can be millions of tiles.
fn crossing_tiles(g: &AshiftGeometry, input: &Extent, tile: u32) -> Vec<[u32; 4]> {
    let extent = g.extent(input.full);
    let inverse = g.inverse_matrix(input.full);
    let clip = g.clip(extent, input.scale);
    let scale = input.scale;
    let w = |[x, y]: [u32; 2]| {
        let pout = [
            (x as f32 + clip[0]) / scale,
            (y as f32 + clip[1]) / scale,
            1.0,
        ];
        mat3mulv(&inverse, pout)[2]
    };
    // Where w is 0 on row y, in f64: a (x + cx) / s + b (y + cy) / s + c = 0.
    let [a, b, c] = inverse[2].map(f64::from);
    let [cx, cy] = clip.map(f64::from);
    let s = f64::from(scale);
    let zero = |y: u32| -(b * (f64::from(y) + cy) / s + c) * s / a - cx;
    let [width, height] = extent;
    let columns = width.div_ceil(tile);
    let mut tiles = Vec::new();
    for ty in (0..height).step_by(tile as usize) {
        let th = tile.min(height - ty);
        let (first, last) = if a == 0.0 {
            (0, columns)
        } else {
            let [x0, x1] = [zero(ty), zero(ty + th - 1)];
            let column = |x: f64| (x / f64::from(tile)).floor().clamp(0.0, f64::from(columns));
            let first = column(x0.min(x1)) as u32;
            (
                first.saturating_sub(1),
                (column(x0.max(x1)) as u32 + 2).min(columns),
            )
        };
        for tx in (first..last).map(|column| column * tile) {
            let tw = tile.min(width - tx);
            let corners = [
                [tx, ty],
                [tx + tw - 1, ty],
                [tx, ty + th - 1],
                [tx + tw - 1, ty + th - 1],
            ]
            .map(w);
            if corners.iter().any(|w| *w < 0.0) && corners.iter().any(|w| *w > 0.0) {
                tiles.push([tx, ty, tw, th]);
            }
        }
    }
    tiles
}

/// Every pixel on the edges of output region `output`, and a grid of 33 by 33 across it:
/// its positions inside the bounds reach furthest on its edges or where the bounds'
/// corners map, which the grid comes near.
fn samples([x, y, width, height]: [u32; 4]) -> Vec<[i64; 2]> {
    let grid =
        |start: u32, side: u32| (0..=32).map(move |k| i64::from(start + k * (side - 1) / 32));
    let mut all: Vec<_> = grid(x, width)
        .flat_map(|i| grid(y, height).map(move |j| [i, j]))
        .collect();
    let [left, top] = [x, y].map(i64::from);
    let [right, bottom] = [x + width - 1, y + height - 1].map(i64::from);
    all.extend((left..=right).flat_map(|i| [[i, top], [i, bottom]]));
    all.extend((top..=bottom).flat_map(|j| [[left, j], [right, j]]));
    all
}

/// The lens shifts at their soft ends with shear put the horizon inside the output, where
/// the image of a tile it crosses is unbounded on either side of it, so an inner pixel's
/// position need not lie in the box of the corners' (#1144). Over rotations of −30° to
/// 30°, tiles of 256 and 1024 pixels that the horizon crosses still hold every tap their
/// pixels read.
#[test]
fn tile_region_holds_every_tap_where_the_horizon_crosses_the_tile() {
    let input = stage(1.0);
    let (mut sets, mut horizons, mut crossing, mut reading) = (0, 0, 0, 0);
    for rotation in [-30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0] {
        for lensshift_v in [-1.0, 1.0] {
            for lensshift_h in [-1.0, 1.0] {
                for shear in [-0.2, 0.2] {
                    sets += 1;
                    let correction = Correction {
                        rotation,
                        lensshift_v,
                        lensshift_h,
                        shear,
                        ..TEST_0018
                    };
                    let mut g = geometry(Margins::FULL, Interpolator::Bicubic);
                    g.committed.correction = correction;
                    let [w, h] = g.extent(SIZE);
                    let bounds = g.input_region(&input, [0, 0, w, h]);
                    let inverse = g.inverse_matrix(SIZE);
                    let clip = g.clip([w, h], 1.0);
                    let mut reached = false;
                    for tile in [256, 1024] {
                        for output in crossing_tiles(&g, &input, tile) {
                            reached = true;
                            crossing += 1;
                            let region = g.tile_region(&input, output, bounds);
                            let [rx, ry, rw, rh] = region;
                            let mut reads_any = false;
                            for pixel in samples(output) {
                                let position = AshiftGeometry::source(&inverse, clip, 1.0, pixel);
                                for [x, y] in reads_at(g.interpolator, position, bounds) {
                                    reads_any = true;
                                    assert!(
                                        (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y),
                                        "{correction:?}: {output:?}'s pixel {pixel:?} reads \
                                         ({x}, {y}) outside {region:?}"
                                    );
                                }
                            }
                            reading += usize::from(reads_any);
                        }
                    }
                    horizons += usize::from(reached);
                }
            }
        }
    }
    // The sweep reaches the case: the horizon inside most outputs, and tiles it crosses
    // that read the photo.
    assert!(
        horizons > sets / 2 && reading >= 10,
        "the horizon in {horizons} of {sets}, {reading} of {crossing} crossing tiles reading"
    );
}

#[test]
fn forward_and_backward_are_inverse() {
    for margins in [Margins::FULL, CROPPED] {
        let g = geometry(margins, Interpolator::Bicubic);
        for y in (0..SIZE[1]).step_by(347) {
            for x in (0..SIZE[0]).step_by(411) {
                let point = [x as f32 + 0.25, y as f32 + 0.75];
                let there = g.forward(SIZE, point).unwrap();
                let back = g.backward(SIZE, there).unwrap();
                for axis in 0..2 {
                    assert!(
                        (back[axis] - point[axis]).abs() < 1e-3,
                        "{margins:?}: {point:?} -> {there:?} -> {back:?}"
                    );
                }
            }
        }
    }
    // The clip offset moves the output by the margins kept.
    let full = geometry(Margins::FULL, Interpolator::Bicubic);
    let cropped = geometry(CROPPED, Interpolator::Bicubic);
    let a = full.forward(SIZE, [100.0, 100.0]).unwrap();
    let b = cropped.forward(SIZE, [100.0, 100.0]).unwrap();
    let clip = cropped.clip(cropped.extent(SIZE), 1.0);
    assert!(clip[0] > 0.0 && clip[1] > 0.0);
    assert_eq!([a[0] - clip[0], a[1] - clip[1]], b);
}
