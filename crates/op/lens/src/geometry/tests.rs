// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (restated from src/iop/lens.cc)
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

use apertrust_color::interpolation::mirror;
use apertrust_plugin::LensCorrection;

use super::*;
use crate::setup::{Splines, commit};
use crate::testing::{
    X_T3_SIZE, corrected_photo, dc_gh6, dc_s5m2, dng_vignette, every_profile, fine_tuned,
    fujifilm_photo, ilce_7rm5, ilce_6400, leica_q2, om_1_mark_ii, x_t3, x_t5, x_trans_i,
};
use crate::{ALL, DISTORTION, MODIFY_FLAG_BITS, TCA, interpolate};

/// The settings the sweeps take: darktable's defaults, `lens-fuji-finetune`'s with its
/// image scale, a strong one zoomed out, and only TCA, the knots moving with a
/// distortion that is off.
const SETTINGS: [([f32; 4], f32, u32); 4] = [
    ([1.0; 4], 1.0, ALL),
    ([1.5, 0.5, 2.0, 0.5], 1.05, ALL),
    ([2.0, 1.0, 2.0, 2.0], 0.8, ALL),
    ([1.0, 1.0, 2.0, 2.0], 1.0, 6),
];

/// Pipe scales: an export's, a half, an odd one and a small viewport's.
const SCALES: [f32; 4] = [1.0, 0.5, 0.37, 0.0625];

fn lens(
    corrections: &LensCorrection,
    size: [u32; 2],
    setting: ([f32; 4], f32, u32),
) -> LensGeometry {
    let (fine, scale_md, flags) = setting;
    let image = corrected_photo(size, corrections);
    LensGeometry {
        committed: commit(&fine_tuned(fine, scale_md, flags), &image).unwrap(),
        interpolator: Interpolator::Bicubic,
    }
}

/// The input stage at `scale`, its size rounded as the planner rounds it.
fn stage(size: [u32; 2], scale: f32) -> Extent {
    Extent {
        full: size,
        scaled: size.map(|side| (side as f32 * scale).round() as u32),
        scale,
    }
}

/// darktable's `_modify_roi_in_md`, restated line by line from `lens.cc:3258-3346`, for
/// region `roi_out` at `scale` of a stage of `buf_in` pixels, bicubic.
fn dt_modify_roi_in(
    s: &Splines,
    scale_md: f32,
    scale: f32,
    buf_in: [u32; 2],
    roi_out: [i32; 4],
) -> [i32; 4] {
    let spline = |c: usize, x: f32| interpolate(&s.knots_dist[..s.nc], &s.cor_rgb[c][..s.nc], x);
    let inv_scale_md = 1.0 / scale_md;
    let orig_w = scale * buf_in[0] as f32;
    let orig_h = scale * buf_in[1] as f32;
    let w2 = 0.5 * orig_w;
    let h2 = 0.5 * orig_h;
    let r = 1.0 / w2.hypot(h2);
    let [xoff, yoff, width, height] = roi_out;
    let cxs = [
        (xoff as f32 - w2) * inv_scale_md,
        ((xoff + (width - 1)) as f32 - w2) * inv_scale_md,
    ];
    let cys = [
        (yoff as f32 - h2) * inv_scale_md,
        ((yoff + (height - 1)) as f32 - h2) * inv_scale_md,
    ];
    let (mut xm, mut x_max, mut ym, mut y_max) = (f32::MAX, -f32::MAX, f32::MAX, -f32::MAX);
    let mut sweep = |cx: f32, cy: f32| {
        for c in 0..3 {
            let dr = spline(c, r * cx.hypot(cy));
            let xs = dr * cx + w2;
            let ys = dr * cy + h2;
            xm = if xm < xs { xm } else { xs };
            x_max = if x_max > xs { x_max } else { xs };
            ym = if ym < ys { ym } else { ys };
            y_max = if y_max > ys { y_max } else { ys };
        }
    };
    for i in 0..width {
        let cx = ((xoff + i) as f32 - w2) * inv_scale_md;
        for cy in cys {
            sweep(cx, cy);
        }
    }
    for j in 0..height {
        let cy = ((yoff + j) as f32 - h2) * inv_scale_md;
        for cx in cxs {
            sweep(cx, cy);
        }
    }
    let iw1 = 2.0f32;
    let iw2 = 2.0 * iw1;
    let x = (xm - iw1) as i32;
    let y = (ym - iw1) as i32;
    let w = (x_max + iw2 - xm + 1.0) as i32;
    let h = (y_max + iw2 - ym + 1.0) as i32;
    let clamp = |v: i32, low: i32, high: i32| {
        if v > high {
            high
        } else if v < low {
            low
        } else {
            v
        }
    };
    let x = clamp(x, 0, (orig_w - 2.0).floor() as i32);
    let y = clamp(y, 0, (orig_h - 2.0).floor() as i32);
    let w = clamp(w, 1, orig_w.floor() as i32 - x);
    let h = clamp(h, 1, orig_h.floor() as i32 - y);
    [x, y, w, h]
}

#[test]
fn the_input_region_is_darktables() {
    for (name, corrections) in every_profile() {
        for size in [X_T3_SIZE, [601, 400]] {
            for setting in SETTINGS {
                let geometry = lens(&corrections, size, setting);
                for scale in SCALES {
                    let input = stage(size, scale);
                    let [w, h] = input.scaled;
                    // The whole output, a corner tile, a central one, a pixel at the
                    // corner, a row along the bottom edge.
                    for output in [
                        [0, 0, w, h],
                        [0, 0, w / 3 + 1, h / 4 + 1],
                        [w / 3, h / 3, w / 5 + 1, h / 7 + 1],
                        [w - 1, h - 1, 1, 1],
                        [0, h - 1, w, 1],
                    ] {
                        let s = &geometry.committed.splines;
                        let dt = dt_modify_roi_in(
                            s,
                            geometry.committed.scale_md,
                            scale,
                            size,
                            output.map(|side| side as i32),
                        );
                        assert_eq!(
                            geometry.input_region(&input, output),
                            dt.map(|side| side as u32),
                            "{name}, {size:?}, {setting:?}, scale {scale}, {output:?}",
                        );
                    }
                }
            }
        }
    }
}

/// Where each channel of output pixel `(x, y)` samples its input, relative to `bounds`,
/// as `_process_md` computes it, `fmaf(dr, cx, w2)`, clamped to them.
fn positions(
    geometry: &LensGeometry,
    input: &Extent,
    bounds: [u32; 4],
    [x, y]: [u32; 2],
) -> [[f32; 2]; 3] {
    let [w2, h2, r] = Uniforms::centre(input.scale, input.full);
    let inv_scale_md = 1.0 / geometry.committed.scale_md;
    let cx = (x as f32 - w2) * inv_scale_md;
    let cy = (y as f32 - h2) * inv_scale_md;
    let radius = r * cx.hypot(cy);
    std::array::from_fn(|c| {
        let dr = geometry.committed.splines.distortion(c, radius);
        let xs = (dr.mul_add(cx, w2) - bounds[0] as f32).clamp(0.0, (bounds[2] - 1) as f32);
        let ys = (dr.mul_add(cy, h2) - bounds[1] as f32).clamp(0.0, (bounds[3] - 1) as f32);
        [xs, ys]
    })
}

#[test]
fn a_tiles_region_holds_every_tap_inside_the_bounds() {
    // Tiles of 37 × 23 pixels, off the kernel's 16 × 16 workgroups, over the whole
    // output of a small stage, at every scale.
    let size = [601, 400];
    let fujifilm = [x_t3(), x_t5(), x_trans_i()].map(LensCorrection::Fujifilm);
    let sony = [ilce_7rm5(), ilce_6400()].map(LensCorrection::Sony);
    let dng = [leica_q2(), dng_vignette()].map(LensCorrection::Dng);
    let olympus = [LensCorrection::Olympus(om_1_mark_ii())];
    let panasonic = [dc_gh6(), dc_s5m2()].map(LensCorrection::Panasonic);
    for corrections in fujifilm
        .into_iter()
        .chain(sony)
        .chain(dng)
        .chain(olympus)
        .chain(panasonic)
    {
        for setting in SETTINGS {
            let geometry = lens(&corrections, size, setting);
            for scale in SCALES {
                let input = stage(size, scale);
                let [w, h] = input.scaled;
                let bounds = geometry.input_region(&input, [0, 0, w, h]);
                let [bx, by, bw, bh] = bounds;
                for ty in (0..h).step_by(23) {
                    for tx in (0..w).step_by(37) {
                        let tile = [tx, ty, 37.min(w - tx), 23.min(h - ty)];
                        let region = geometry.tile_region(&input, tile, bounds);
                        let [rx, ry, rw, rh] = region;
                        assert!(
                            rx >= bx && ry >= by && rx + rw <= bx + bw && ry + rh <= by + bh,
                            "{tile:?}: {region:?} leaves {bounds:?}",
                        );
                        for y in ty..ty + tile[3] {
                            for x in tx..tx + tile[2] {
                                for [xs, ys] in positions(&geometry, &input, bounds, [x, y]) {
                                    let (ix, iy) = (xs as i32, ys as i32);
                                    for k in -1..=2 {
                                        let column = bx as i32 + mirror(ix + k, bw as i32 - 1);
                                        let row = by as i32 + mirror(iy + k, bh as i32 - 1);
                                        assert!(
                                            (rx as i32..(rx + rw) as i32).contains(&column)
                                                && (ry as i32..(ry + rh) as i32).contains(&row),
                                            "{setting:?}, scale {scale}, tile {tile:?}, \
                                             pixel ({x}, {y}): tap ({column}, {row}) outside \
                                             {region:?}",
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

#[test]
fn the_untiled_regions_tile_is_the_bounds_or_inside_them() {
    // A single tile covering the whole output reads no more than the bounds.
    for (name, corrections) in every_profile() {
        let geometry = lens(&corrections, X_T3_SIZE, SETTINGS[0]);
        for scale in SCALES {
            let input = stage(X_T3_SIZE, scale);
            let whole = [0, 0, input.scaled[0], input.scaled[1]];
            let bounds = geometry.input_region(&input, whole);
            let [rx, ry, rw, rh] = geometry.tile_region(&input, whole, bounds);
            let [bx, by, bw, bh] = bounds;
            assert!(
                rx >= bx && ry >= by && rx + rw <= bx + bw && ry + rh <= by + bh,
                "{name}"
            );
        }
    }
}

#[test]
fn backward_is_greens_map_at_full_resolution() {
    for (name, corrections) in every_profile() {
        for setting in SETTINGS {
            let geometry = lens(&corrections, X_T3_SIZE, setting);
            let s = &geometry.committed.splines;
            let (w2, h2) = (3120.0f32, 2080.0f32);
            let r = 1.0 / w2.hypot(h2);
            let inv_scale_md = 1.0 / geometry.committed.scale_md;
            for y in (0..=4160).step_by(416) {
                for x in (0..=6240).step_by(390) {
                    let point = [x as f32 + 0.25, y as f32 - 0.5];
                    let cx = (point[0] - w2) * inv_scale_md;
                    let cy = (point[1] - h2) * inv_scale_md;
                    let dr = interpolate(&s.knots_dist, &s.cor_rgb[1], r * cx.hypot(cy));
                    assert_eq!(
                        geometry.backward(X_T3_SIZE, point),
                        Some([dr * cx + w2, dr * cy + h2]),
                        "{name}, {setting:?}, {point:?}",
                    );
                }
            }
        }
    }
}

#[test]
fn forward_then_backward_returns_within_half_a_pixel() {
    for (name, corrections) in every_profile() {
        for setting in SETTINGS {
            let geometry = lens(&corrections, X_T3_SIZE, setting);
            for y in (0..=4160).step_by(208) {
                for x in (0..=6240).step_by(312) {
                    let point = [x as f32, y as f32];
                    let there = geometry.forward(X_T3_SIZE, point).unwrap();
                    let back = geometry.backward(X_T3_SIZE, there).unwrap();
                    assert!(
                        (back[0] - point[0]).abs() < 0.5 && (back[1] - point[1]).abs() < 0.5,
                        "{name}, {setting:?}: {point:?} to {there:?} back to {back:?}",
                    );
                }
            }
        }
    }
}

#[test]
fn forward_inverts_backward_across_the_scales_range() {
    // The scale slider's range, 0.1 to 2: darktable's fixed-point step alone oscillates
    // at 0.5 and diverges below it, where the map stretches by 1 / scale.
    for (name, corrections) in every_profile() {
        for scale_md in [0.1, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0] {
            let geometry = lens(&corrections, X_T3_SIZE, ([1.0; 4], scale_md, ALL));
            for y in (0..=4160).step_by(416) {
                for x in (0..=6240).step_by(624) {
                    let point = [x as f32, y as f32];
                    let there = geometry.forward(X_T3_SIZE, point).unwrap();
                    let back = geometry.backward(X_T3_SIZE, there).unwrap();
                    assert!(
                        (back[0] - point[0]).abs() < 0.5 && (back[1] - point[1]).abs() < 0.5,
                        "{name}, scale {scale_md}: {point:?} to {there:?} back to {back:?}",
                    );
                }
            }
        }
    }
}

#[test]
fn the_output_keeps_the_inputs_size_and_any_region_is_made() {
    let geometry = lens(&LensCorrection::Fujifilm(x_t3()), X_T3_SIZE, SETTINGS[0]);
    for size in [X_T3_SIZE, [601, 400], [1, 1]] {
        assert_eq!(geometry.extent(size), size);
        assert!(geometry.makes_any_region(size));
    }
}

#[test]
fn only_tca_moves_the_knots_with_a_distortion_that_is_off() {
    // `lens-fuji-tca`'s point: Fujifilm's knots follow the distortion fine-tune though
    // its flag is off.
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let tca = MODIFY_FLAG_BITS
        .iter()
        .position(|&bits| bits == TCA)
        .unwrap() as u32;
    let at = |ft_d: f32| commit(&fine_tuned([ft_d, 1.0, 1.0, 1.0], 1.0, tca), &image).unwrap();
    let (one, two) = (at(1.0), at(2.0));
    assert_ne!(one.splines.knots_dist, two.splines.knots_dist);
    assert_eq!(one.flags & DISTORTION, 0);
}

mod lensfun;
