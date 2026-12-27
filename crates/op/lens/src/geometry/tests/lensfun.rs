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

//! The Lensfun method's maps against darktable's `_modify_roi_in_lf`,
//! `_distort_transform_lf` and `_distort_backtransform_lf`, over the tests' lenses in
//! correct mode and in distort mode.

use apertrust_color::interpolation::mirror;
use apertrust_plugin::{ImageContext, Value};

use super::{SCALES, stage};
use crate::geometry::LensfunGeometry;
use crate::lensfun::{commit, geometry};
use crate::testing::{
    LENSFUN_LENSES, LensfunLens, NEWTON_LENSES, PROJECTED, Projected, lensfun_params,
};
use crate::{CORRECT, DISTORT, VIGNETTING, modify_flags_of};
use apertrust_plugin::Geometry;

/// The full-resolution photo the sweeps take, off any round size.
const SIZE: [u32; 2] = [6001, 4000];

fn image(size: [u32; 2]) -> ImageContext {
    ImageContext::full(size[0], size[1])
}

fn maps(lens: &LensfunLens, size: [u32; 2]) -> LensfunGeometry {
    geometry(&lensfun_params(lens, &[]), &image(size))
        .unwrap_or_else(|| panic!("{}: maps", lens.name))
}

/// The tests' lenses at image scale 1 and above it, which adds lensfun's scale map, in
/// both modes.
fn every_lens() -> impl Iterator<Item = (String, ParamsOf)> {
    lenses_in(&LENSFUN_LENSES, &[CORRECT, DISTORT])
}

/// `lenses` at image scales 1 and 1.1 in each of `modes`.
fn lenses_in(
    lenses: &'static [LensfunLens],
    modes: &'static [u32],
) -> impl Iterator<Item = (String, ParamsOf)> {
    lenses.iter().flat_map(move |lens| {
        modes.iter().flat_map(move |&mode| {
            [1.0f32, 1.1].map(move |scale| {
                let named = if mode == DISTORT {
                    "distort"
                } else {
                    "correct"
                };
                (
                    format!("{}, scale {scale}, {named} mode", lens.name),
                    ParamsOf { lens, scale, mode },
                )
            })
        })
    })
}

struct ParamsOf {
    lens: &'static LensfunLens,
    scale: f32,
    mode: u32,
}

impl ParamsOf {
    fn maps(&self, size: [u32; 2]) -> LensfunGeometry {
        let params = lensfun_params(
            self.lens,
            &[
                ("scale", Value::Float(self.scale)),
                ("inverse", Value::Choice(self.mode)),
            ],
        );
        geometry(&params, &image(size)).unwrap()
    }
}

/// The maps of `case` to `target` at image scale `scale` on a photo of `size`, from its
/// database, every correction on.
fn projected(case: &Projected, target: u32, scale: f32, size: [u32; 2]) -> LensfunGeometry {
    let params = lensfun_params(
        &case.lens,
        &[
            ("target_geom", Value::Choice(target)),
            ("scale", Value::Float(scale)),
        ],
    );
    LensfunGeometry {
        committed: commit(case.source.database(), &params, &image(size)),
        interpolator: apertrust_color::interpolation::Interpolator::Bicubic,
    }
}

/// Every lens type to every target darktable offers, at both of its image scales.
fn every_projection() -> impl Iterator<Item = (String, &'static Projected, u32, f32)> {
    PROJECTED.iter().flat_map(|case| {
        case.targets().flat_map(move |target| {
            case.scales.map(move |scale| {
                (
                    format!("{} to {target}, scale {scale}", case.lens.name),
                    case,
                    target,
                    scale,
                )
            })
        })
    })
}

/// darktable's `_modify_roi_in_lf`, restated line by line from `lens.cc:2015-2121`, for
/// region `roi_out` at `scale` of a stage of `buf_in` pixels, bicubic, in C's types.
fn dt_modify_roi_in_lf(
    maps: &LensfunGeometry,
    scale: f32,
    buf_in: [u32; 2],
    roi_out: [i32; 4],
) -> [i32; 4] {
    let orig_w = scale * buf_in[0] as f32;
    let orig_h = scale * buf_in[1] as f32;
    // `_get_modifier` takes `int` sides.
    let (modifier, _) = maps
        .committed
        .modifier([orig_w as i32 as f32, orig_h as i32 as f32], false)
        .unwrap();
    let [xoff, yoff, width, height] = roi_out;
    let mut buf = Vec::new();
    for i in 0..width {
        buf.push((xoff + i, yoff));
    }
    for i in 0..width {
        buf.push((xoff + i, yoff + (height - 1)));
    }
    for j in 0..height {
        buf.push((xoff, yoff + j));
    }
    for j in 0..height {
        buf.push((xoff + (width - 1), yoff + j));
    }
    let (mut xm, mut x_max, mut ym, mut y_max) = (f32::MAX, -f32::MAX, f32::MAX, -f32::MAX);
    // OpenMP's min and max reductions; MIN and MAX, GLib's.
    let min = |a: f32, b: f32| if a < b { a } else { b };
    let max = |a: f32, b: f32| if a > b { a } else { b };
    for (x, y) in buf {
        let channels = modifier
            .apply_subpixel_geometry_distortion(x as f32, y as f32)
            .unwrap();
        for [x, y] in channels {
            xm = if x.is_nan() { xm } else { min(xm, x) };
            x_max = if x.is_nan() { x_max } else { max(x_max, x) };
            ym = if y.is_nan() { ym } else { min(ym, y) };
            y_max = if y.is_nan() { y_max } else { max(y_max, y) };
        }
    }
    if !xm.is_finite() || !(0.0 <= xm && xm < orig_w) {
        xm = 0.0;
    }
    if !x_max.is_finite() || !(1.0 <= x_max && x_max < orig_w) {
        x_max = orig_w;
    }
    if !ym.is_finite() || !(0.0 <= ym && ym < orig_h) {
        ym = 0.0;
    }
    if !y_max.is_finite() || !(1.0 <= y_max && y_max < orig_h) {
        y_max = orig_h;
    }
    let width_i = 2.0f32;
    let x = max(0.0, xm - width_i) as i32;
    let y = max(0.0, ym - width_i) as i32;
    let w = min(orig_w - x as f32, x_max - x as f32 + width_i) as i32;
    let h = min(orig_h - y as f32, y_max - y as f32 + width_i) as i32;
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
    let w = clamp(w, 1, orig_w.ceil() as i32 - x);
    let h = clamp(h, 1, orig_h.ceil() as i32 - y);
    [x, y, w, h]
}

#[test]
fn the_input_region_is_darktables() {
    for (name, lens) in every_lens().chain(lenses_in(&NEWTON_LENSES, &[DISTORT])) {
        let maps = lens.maps(SIZE);
        for scale in SCALES {
            let input = stage(SIZE, scale);
            let [w, h] = input.scaled.map(|side| side as i32);
            for roi_out in [
                [0, 0, w, h],
                [w / 3, h / 4, w / 3, h / 2],
                [0, 0, w / 5, h / 7],
                [w - w / 6, h - h / 5, w / 6, h / 5],
                [w / 2, 0, 1, h],
            ] {
                let [x, y, width, height] = dt_modify_roi_in_lf(&maps, scale, SIZE, roi_out);
                // The planner's input stage can be a pixel smaller than darktable's
                // `orig_w` rounded up.
                let [sw, sh] = input.scaled.map(|side| side as i32);
                let (x, y) = (x.min(sw - 1), y.min(sh - 1));
                let expected = [x, y, width.min(sw - x), height.min(sh - y)].map(|v| v as u32);
                assert_eq!(
                    maps.input_region(&input, roi_out.map(|v| v as u32)),
                    expected,
                    "{name}, scale {scale}, {roi_out:?}",
                );
            }
        }
    }
}

/// Through every projection, from every lens type to every target, the input region is
/// darktable's too: its border's positions, NaN left out and an infinity or a position
/// off the frame giving the frame's edge.
#[test]
fn the_input_region_is_darktables_through_a_projection() {
    for (name, case, target, scale_md) in every_projection() {
        let maps = projected(case, target, scale_md, SIZE);
        for scale in [1.0, 0.25] {
            let input = stage(SIZE, scale);
            let [w, h] = input.scaled.map(|side| side as i32);
            for roi_out in [
                [0, 0, w, h],
                [w / 3, h / 4, w / 3, h / 2],
                [w - w / 6, h - h / 5, w / 6, h / 5],
            ] {
                let [x, y, width, height] = dt_modify_roi_in_lf(&maps, scale, SIZE, roi_out);
                let [sw, sh] = input.scaled.map(|side| side as i32);
                let (x, y) = (x.min(sw - 1), y.min(sh - 1));
                let expected = [x, y, width.min(sw - x), height.min(sh - y)].map(|v| v as u32);
                assert_eq!(
                    maps.input_region(&input, roi_out.map(|v| v as u32)),
                    expected,
                    "{name}, scale {scale}, {roi_out:?}",
                );
            }
        }
    }
}

/// Through every projection, each tile's region holds every tap its pixels take, a
/// channel whose position is not finite black where darktable's NaN checks are on and at
/// the bounds' last pixel where they are off; where the lens's projection and the
/// target's are both radial, from its border's positions alone.
#[test]
fn a_tiles_region_holds_every_tap_through_a_projection() {
    let size = [301, 200];
    for (name, case, target, scale_md) in every_projection() {
        let maps = projected(case, target, scale_md, size);
        holds_every_tap(&name, &maps, size, &[1.0, 0.5], [37, 23]);
        holds_every_tap(&name, &maps, size, &[1.0], [128, 128]);
    }
}

#[test]
fn a_tiles_region_holds_every_tap_inside_the_bounds() {
    // Tiles of 37 × 23 pixels, off the kernel's 16 × 16 workgroups, over the whole
    // output of a small stage, at several scales.
    let size = [601, 400];
    for (name, lens) in every_lens().chain(lenses_in(&NEWTON_LENSES, &[DISTORT])) {
        holds_every_tap(
            &name,
            &lens.maps(size),
            size,
            &[1.0, 0.37, 0.0625],
            [37, 23],
        );
    }
}

/// The extender on the EF 100-400mm II, whose distortion folds within the frame at a
/// small scale.
const EXTENDER: LensfunLens = LensfunLens {
    name: "the EF 100-400mm II with the 1.4x extender at 140 mm",
    camera: "Canon EOS 5D Mark II",
    lens: "Canon EF 100-400mm f/4.5-5.6L IS II USM + 1.4x extender",
    focal: 140.0,
    aperture: 8.0,
    distance: 1000.0,
    target_geom: 1,
};

/// At the scale's ends a distortion polynomial can fold inside the frame, so a tile's
/// interior samples beyond its border's positions: the region holds those taps too.
#[test]
fn a_tiles_region_holds_every_tap_where_the_map_folds() {
    let size = [600, 400];
    for lens in LENSFUN_LENSES.iter().chain([&EXTENDER]) {
        for mode in [CORRECT, DISTORT] {
            for scale in [0.1f32, 0.25, 2.0] {
                let maps = ParamsOf { lens, scale, mode }.maps(size);
                let name = format!("{}, scale {scale}, mode {mode}", lens.name);
                holds_every_tap(&name, &maps, size, &[1.0], [128, 128]);
                holds_every_tap(&name, &maps, size, &[1.0], [37, 23]);
            }
        }
    }
}

/// Every tap of every pixel of each `tile`-sized tile of the output of a stage of `size`
/// at each pipe scale lies in the tile's region, and the region in the bounds.
fn holds_every_tap(
    name: &str,
    maps: &LensfunGeometry,
    size: [u32; 2],
    scales: &[f32],
    [tw, th]: [u32; 2],
) {
    for &scale in scales {
        let input = stage(size, scale);
        let [w, h] = input.scaled;
        let pipe = crate::lensfun::pipe_size(scale, size);
        let (modifier, _) = maps.committed.modifier(pipe, false).unwrap();
        let checks = maps.committed.nan_checks();
        let bounds = maps.input_region(&input, [0, 0, w, h]);
        let [bx, by, bw, bh] = bounds;
        for ty in (0..h).step_by(th as usize) {
            for tx in (0..w).step_by(tw as usize) {
                let tile = [tx, ty, tw.min(w - tx), th.min(h - ty)];
                let region = maps.tile_region(&input, tile, bounds);
                let [rx, ry, rw, rh] = region;
                assert!(
                    rx >= bx && ry >= by && rx + rw <= bx + bw && ry + rh <= by + bh,
                    "{name}, {tile:?}: {region:?} leaves {bounds:?}",
                );
                for y in ty..ty + tile[3] {
                    for x in tx..tx + tile[2] {
                        let taken = modifier.apply_subpixel_geometry_distortion(x as f32, y as f32);
                        for [xs, ys] in taken.unwrap() {
                            let finite = xs.is_finite() && ys.is_finite();
                            if !finite && checks {
                                continue;
                            }
                            let (xs, ys) = if finite {
                                (xs, ys)
                            } else {
                                ((bx + bw - 1) as f32, (by + bh - 1) as f32)
                            };
                            let xs = (xs - bx as f32).clamp(0.0, (bw - 1) as f32);
                            let ys = (ys - by as f32).clamp(0.0, (bh - 1) as f32);
                            let (ix, iy) = (xs as i32, ys as i32);
                            for k in -1..=2 {
                                let column = bx as i32 + mirror(ix + k, bw as i32 - 1);
                                let row = by as i32 + mirror(iy + k, bh as i32 - 1);
                                assert!(
                                    (rx as i32..(rx + rw) as i32).contains(&column)
                                        && (ry as i32..(ry + rh) as i32).contains(&row),
                                    "{name}, scale {scale}, tile {tile:?}, pixel \
                                     ({x}, {y}): tap ({column}, {row}) outside {region:?}",
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn backward_is_red_s_x_and_green_s_y_at_full_resolution() {
    for (name, lens) in every_lens() {
        let maps = lens.maps(SIZE);
        let (modifier, _) = maps
            .committed
            .modifier(SIZE.map(|side| side as f32), false)
            .unwrap();
        for y in (0..=4000).step_by(400) {
            for x in (0..=6000).step_by(375) {
                let point = [x as f32 + 0.25, y as f32 - 0.5];
                let [red, green, _] = modifier
                    .apply_subpixel_geometry_distortion(point[0], point[1])
                    .unwrap();
                assert_eq!(
                    maps.backward(SIZE, point),
                    Some([red[0], green[1]]),
                    "{name}, {point:?}"
                );
            }
        }
    }
}

#[test]
fn forward_is_the_other_mode_s_red_x_and_green_y() {
    for (name, lens) in every_lens() {
        let maps = lens.maps(SIZE);
        let (modifier, _) = maps
            .committed
            .modifier(SIZE.map(|side| side as f32), true)
            .unwrap();
        for y in (0..=4000).step_by(400) {
            for x in (0..=6000).step_by(375) {
                let point = [x as f32 - 0.5, y as f32 + 0.25];
                let [red, green, _] = modifier
                    .apply_subpixel_geometry_distortion(point[0], point[1])
                    .unwrap();
                assert_eq!(
                    maps.forward(SIZE, point),
                    Some([red[0], green[1]]),
                    "{name}, {point:?}"
                );
            }
        }
    }
}

/// Forward then backward comes back to the point within lensfun's own accuracy: distort
/// mode undoes the distortion by Newton's iteration, which stops short of the point by up
/// to 0.55 pixels at the corners of a 6001 × 4000 photo (the RX100 III at scale 1.1, its
/// corner sent 800 pixels out), and red's x differs from green's by the TCA left in.
#[test]
fn forward_then_backward_returns_within_a_pixel() {
    for (name, lens) in every_lens() {
        let maps = lens.maps(SIZE);
        for y in (0..=4000).step_by(200) {
            for x in (0..=6000).step_by(300) {
                let point = [x as f32, y as f32];
                let there = maps.forward(SIZE, point).unwrap();
                let back = maps.backward(SIZE, there).unwrap();
                assert!(
                    (back[0] - point[0]).abs() < 1.0 && (back[1] - point[1]).abs() < 1.0,
                    "{name}: {point:?} to {there:?} back to {back:?}",
                );
            }
        }
    }
}

#[test]
fn the_output_keeps_the_input_s_size_and_any_region_is_made() {
    let maps = maps(&LENSFUN_LENSES[0], SIZE);
    assert_eq!(maps.extent(SIZE), SIZE);
    assert!(maps.makes_any_region(SIZE));
}

/// No maps where the render copies, moves no pixel or is not ported.
#[test]
fn the_maps_are_left_out_where_no_pixel_moves() {
    let lumix = LENSFUN_LENSES
        .iter()
        .find(|lens| lens.name.contains("Lumix"))
        .unwrap();
    let mut no_camera = lensfun_params(lumix, &[]);
    no_camera.set("camera", Value::Text(String::new()));
    let no_camera = crate::SCHEMA.resolve(&no_camera).unwrap();
    for (name, params) in [
        ("no camera", no_camera),
        (
            "devignetting alone",
            lensfun_params(
                lumix,
                &[("modify_flags", Value::Choice(modify_flags_of(VIGNETTING)))],
            ),
        ),
        (
            "no corrections",
            lensfun_params(lumix, &[("modify_flags", Value::Choice(0))]),
        ),
        (
            "devignetting alone in distort mode",
            lensfun_params(
                lumix,
                &[
                    ("inverse", Value::Choice(DISTORT)),
                    ("modify_flags", Value::Choice(modify_flags_of(VIGNETTING))),
                ],
            ),
        ),
    ] {
        assert!(geometry(&params, &image(SIZE)).is_none(), "{name}");
    }
    assert!(geometry(&lensfun_params(lumix, &[]), &image(SIZE)).is_some());
    let distort = lensfun_params(lumix, &[("inverse", Value::Choice(DISTORT))]);
    assert!(geometry(&distort, &image(SIZE)).is_some());
    // A projection moves pixels even with no correction asked for, since darktable always
    // asks lensfun for the geometry.
    let projection = lensfun_params(
        lumix,
        &[
            ("target_geom", Value::Choice(2)),
            ("modify_flags", Value::Choice(0)),
        ],
    );
    assert!(geometry(&projection, &image(SIZE)).is_some());
}
