// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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

//! Lens correction's region and point maps (decision 16), the output its input's size,
//! and a tile's region holding every tap its pixels read once clamped to and mirrored at
//! the bounds (decision 25): for the embedded-metadata method, darktable's
//! `_modify_roi_in_md`, `_distort_transform_md` and `_distort_backtransform_md`
//! (`lens.cc:3258-3346`, `2974-3048`; `docs/ports/lens.md`, Geometry); for the Lensfun
//! method, `_modify_roi_in_lf`, `_distort_transform_lf` and `_distort_backtransform_lf`
//! (`lens.cc:2015-2121`, `1851-1931`; `docs/ports/lens-lensfun.md`, Geometry), through
//! lensfun's modifier on the CPU.

use apertrust_color::interpolation::Interpolator;
use apertrust_lensfun::{CoordMap, LensType, Modifier};
use apertrust_plugin::{Extent, Geometry};

use crate::Uniforms;
use crate::lensfun::{self, pipe_size};
use crate::setup::Committed;
use sweep::Cell;

mod sweep;

/// The maps of one commit with one warp interpolator. Its operation returns none where
/// the warp moves no pixel (`crate::geometry`), so every map here moves them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensGeometry {
    pub committed: Committed,
    pub interpolator: Interpolator,
}

/// The constants of the maps at one scale: the centre, 1 over the half-diagonal and 1
/// over the image scale.
#[derive(Debug, Clone, Copy)]
struct Frame {
    w2: f32,
    h2: f32,
    r: f32,
    inv_scale_md: f32,
}

impl LensGeometry {
    /// The frame at `scale` for a stage of `full` pixels at full resolution.
    fn frame(&self, scale: f32, full: [u32; 2]) -> Frame {
        let [w2, h2, r] = Uniforms::centre(scale, full);
        Frame {
            w2,
            h2,
            r,
            inv_scale_md: 1.0 / self.committed.scale_md,
        }
    }

    /// Where channel `c` of the output point `(cx, cy)` from the centre, already divided
    /// by the image scale, samples the input: `d · cx + w2` and `d · cy + h2` with `d`
    /// the channel's spline at `r · hypot(cx, cy)`, unfused as darktable writes it here
    /// (`hypotf_refined` returns `hypotf`).
    fn sample(&self, frame: &Frame, c: usize, cx: f32, cy: f32) -> [f32; 2] {
        let radius = frame.r * cx.hypot(cy);
        let d = self.committed.splines.distortion(c, radius);
        [d * cx + frame.w2, d * cy + frame.h2]
    }

    /// The box of the positions every channel of output region `output`'s border pixels
    /// samples, least x, greatest x, least y, greatest y, at the pipe's scale: the sweep
    /// of `_modify_roi_in_md`'s top and bottom rows, then its left and right columns,
    /// with GLib's `MIN` and `MAX`. Each channel's map keeps rays from the centre and
    /// their order, so the border's box holds the interior's.
    fn source_box(&self, input: &Extent, output: [u32; 4]) -> [f32; 4] {
        let frame = self.frame(input.scale, input.full);
        let [xoff, yoff, width, height] = output.map(i64::from);
        let column = |i: i64| (i as f32 - frame.w2) * frame.inv_scale_md;
        let row = |j: i64| (j as f32 - frame.h2) * frame.inv_scale_md;
        let cxs = [column(xoff), column(xoff + (width - 1))];
        let cys = [row(yoff), row(yoff + (height - 1))];
        let mut bounds = [f32::MAX, -f32::MAX, f32::MAX, -f32::MAX];
        let mut take = |cx: f32, cy: f32| {
            for c in 0..3 {
                let [xs, ys] = self.sample(&frame, c, cx, cy);
                bounds = [
                    if bounds[0] < xs { bounds[0] } else { xs },
                    if bounds[1] > xs { bounds[1] } else { xs },
                    if bounds[2] < ys { bounds[2] } else { ys },
                    if bounds[3] > ys { bounds[3] } else { ys },
                ];
            }
        };
        for i in 0..width {
            let cx = column(xoff + i);
            for cy in cys {
                take(cx, cy);
            }
        }
        for j in 0..height {
            let cy = row(yoff + j);
            for cx in cxs {
                take(cx, cy);
            }
        }
        bounds
    }
}

/// The pixels on one axis of a bounds of `size` pixels that `interpolator`'s taps of the
/// positions from `low` to `high`, in the bounds' coordinates, read: the kernel clamps
/// each position to the bounds, as darktable to its `roi_in`, then reads `2w` pixels from
/// its floor, there its truncation, less `w − 1`, mirrored at the bounds' edges
/// (`dt_interpolation_compute_sample`, `_mirror`).
fn taps(interpolator: Interpolator, low: f32, high: f32, size: i64) -> [i64; 2] {
    let w = i64::from(interpolator.width());
    let last_pixel = (size - 1) as f32;
    let first = low.clamp(0.0, last_pixel) as i64;
    let last = high.clamp(0.0, last_pixel) as i64;
    let (from, to) = (first - w + 1, last + w);
    let mut span = [from.max(0), to.min(size - 1)];
    // Taps below 0 mirror to −i, above the last pixel to 2 · last − i.
    if from < 0 {
        span[1] = span[1].max(-from);
    }
    if to > size - 1 {
        span[0] = span[0].min(2 * (size - 1) - to);
    }
    [span[0].clamp(0, size - 1), span[1].clamp(0, size - 1)]
}

/// Every pixel the taps of the positions in `source`, the box least x, greatest x, least y
/// and greatest y at the pipe's scale, read once clamped to and mirrored at `bounds`,
/// inside them: the box a pixel wider on each side for the kernel's fused arithmetic,
/// which can differ from the CPU's in the last bits, then the pixels [`taps`] reads on
/// each axis.
fn tile_taps(interpolator: Interpolator, source: [f32; 4], bounds: [u32; 4]) -> [u32; 4] {
    let [xm, x_max, ym, y_max] = source;
    let [bx, by, bw, bh] = bounds.map(i64::from);
    let [left, right] = taps(
        interpolator,
        xm - bx as f32 - 1.0,
        x_max - bx as f32 + 1.0,
        bw,
    );
    let [top, bottom] = taps(
        interpolator,
        ym - by as f32 - 1.0,
        y_max - by as f32 + 1.0,
        bh,
    );
    [
        (bx + left) as u32,
        (by + top) as u32,
        (right - left + 1) as u32,
        (bottom - top + 1) as u32,
    ]
}

/// A region `x`, `y`, `width` and `height` of `input`'s stage at the pipe's scale held to
/// it: the planner's input there, `Extent::scaled`, can be smaller than darktable's
/// `orig_w` rounded up, so the region is cut at it.
fn within(input: &Extent, [x, y, width, height]: [i64; 4]) -> [u32; 4] {
    let [scaled_w, scaled_h] = input.scaled.map(i64::from);
    let x = x.min(scaled_w - 1).max(0);
    let y = y.min(scaled_h - 1).max(0);
    [
        x,
        y,
        width.min(scaled_w - x).max(1),
        height.min(scaled_h - y).max(1),
    ]
    .map(|side| side as u32)
}

/// GLib's `CLAMP`: the upper bound for a value above it, else the lower for one below it.
fn glib_clamp(x: i64, low: i64, high: i64) -> i64 {
    if x > high {
        high
    } else if x < low {
        low
    } else {
        x
    }
}

impl Geometry for LensGeometry {
    /// darktable's default `modify_roi_out`: the input's size.
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        input
    }

    /// darktable's `_modify_roi_in_md` at the pipe's scale, `orig_w = scale · W`: the
    /// border's box (`LensGeometry::source_box`) grown by the interpolator's width,
    /// each bound truncated toward zero as C assigns a float to an int, then clamped by
    /// GLib's `CLAMP`, x to `[0, ⌊orig_w − 2⌋]` and the width to `[1, ⌊orig_w⌋ − x]`,
    /// and likewise down. The planner's input at the pipe's scale, `Extent::scaled`, is
    /// never smaller than `⌊orig_w⌋`; the region is cut at it all the same.
    fn input_region(&self, input: &Extent, output: [u32; 4]) -> [u32; 4] {
        let [xm, x_max, ym, y_max] = self.source_box(input, output);
        let iw1 = self.interpolator.width() as f32;
        let iw2 = 2.0 * iw1;
        let x = (xm - iw1) as i64;
        let y = (ym - iw1) as i64;
        let width = (x_max + iw2 - xm + 1.0) as i64;
        let height = (y_max + iw2 - ym + 1.0) as i64;
        let orig_w = input.scale * input.full[0] as f32;
        let orig_h = input.scale * input.full[1] as f32;
        let x = glib_clamp(x, 0, (orig_w - 2.0).floor() as i64);
        let y = glib_clamp(y, 0, (orig_h - 2.0).floor() as i64);
        let width = glib_clamp(width, 1, orig_w.floor() as i64 - x);
        let height = glib_clamp(height, 1, orig_h.floor() as i64 - y);
        within(input, [x, y, width, height])
    }

    /// Every pixel the tile's taps read, clamped to and mirrored at `bounds`, inside
    /// them (`tile_taps`), from the box of the border's positions.
    /// `_modify_roi_in_md` of the tile alone can stop a tap short of them.
    fn tile_region(&self, input: &Extent, output: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
        tile_taps(self.interpolator, self.source_box(input, output), bounds)
    }

    /// darktable's `_distort_transform_md`: green's map inverted by a fixed-point
    /// iteration from the point itself, at most 10 steps, stopping once both residuals are
    /// under half a pixel. Each step is scaled by `scale_md`, the map's stretch being
    /// about `1 / scale_md`, where darktable's oscillates at 0.5 and diverges below it; at
    /// scale 1 it is darktable's (`docs/ports/lens.md`, Deliberate differences).
    fn forward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
        let frame = self.frame(1.0, input);
        let scale_md = self.committed.scale_md;
        let [mut p1, mut p2] = point;
        for _ in 0..10 {
            let cx = (p1 - frame.w2) * frame.inv_scale_md;
            let cy = (p2 - frame.h2) * frame.inv_scale_md;
            let [xs, ys] = self.sample(&frame, 1, cx, cy);
            let dist1 = point[0] - xs;
            let dist2 = point[1] - ys;
            if dist1.abs() < 0.5 && dist2.abs() < 0.5 {
                break;
            }
            p1 += dist1 * scale_md;
            p2 += dist2 * scale_md;
        }
        Some([p1, p2])
    }

    /// darktable's `_distort_backtransform_md`: green's map at full resolution.
    fn backward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
        let frame = self.frame(1.0, input);
        let cx = (point[0] - frame.w2) * frame.inv_scale_md;
        let cy = (point[1] - frame.h2) * frame.inv_scale_md;
        Some(self.sample(&frame, 1, cx, cy))
    }

    /// Yes: a warp that clamps its positions to its bounds and mirrors its taps at them.
    fn makes_any_region(&self, _input: [u32; 2]) -> bool {
        true
    }
}

/// The Lensfun method's maps of one commit with one warp interpolator, in either mode,
/// the projections and distort mode's inverses among them: its operation returns none where they move no pixel
/// ([`lensfun::geometry`]), so every map here moves them. Each builds lensfun's modifier
/// for the size it is asked at, as darktable builds one for each call.
#[derive(Debug, Clone, PartialEq)]
pub struct LensfunGeometry {
    pub committed: lensfun::Committed,
    pub interpolator: Interpolator,
}

impl LensfunGeometry {
    /// The modifier for an image of `size` pixels, the mode flipped where `flip`.
    fn modifier(&self, size: [f32; 2], flip: bool) -> Modifier {
        self.committed
            .modifier(size, flip)
            .expect("a lens wherever the maps move pixels")
            .0
    }

    /// Where pixel `(x, y)`'s red, green and blue sample, lensfun's
    /// `ApplySubpixelGeometryDistortion` for one pixel; the pixel itself for all three
    /// where `modifier` holds no map, as lensfun leaves its buffer.
    fn positions(modifier: &Modifier, x: f32, y: f32) -> [[f32; 2]; 3] {
        modifier
            .apply_subpixel_geometry_distortion(x, y)
            .unwrap_or([[x, y]; 3])
    }

    /// The box of the positions every channel of output region `output`'s border pixels
    /// samples through `modifier`, least x, greatest x, least y, greatest y: the sweep of
    /// `_modify_roi_in_lf`'s top and bottom rows, then its left and right columns, a NaN
    /// coordinate left out, with GLib's `MIN` and `MAX`. Sweeping the border alone takes
    /// each map to keep rays from the centre in order, as darktable does.
    fn source_box(modifier: &Modifier, output: [u32; 4]) -> [f32; 4] {
        let [xoff, yoff, width, height] = output.map(i64::from);
        let mut bounds = [f32::MAX, -f32::MAX, f32::MAX, -f32::MAX];
        let mut take = |x: i64, y: i64| {
            for [xs, ys] in Self::positions(modifier, x as f32, y as f32) {
                if !xs.is_nan() {
                    bounds[0] = if bounds[0] < xs { bounds[0] } else { xs };
                    bounds[1] = if bounds[1] > xs { bounds[1] } else { xs };
                }
                if !ys.is_nan() {
                    bounds[2] = if bounds[2] < ys { bounds[2] } else { ys };
                    bounds[3] = if bounds[3] > ys { bounds[3] } else { ys };
                }
            }
        };
        for i in 0..width {
            take(xoff + i, yoff);
            take(xoff + i, yoff + (height - 1));
        }
        for j in 0..height {
            take(xoff, yoff + j);
            take(xoff + (width - 1), yoff + j);
        }
        bounds
    }

    /// Whether the positions of `output`'s border bound those of its interior: where
    /// every map is radial about the lens's centre and keeps the order of the points on
    /// each ray from it ([`LensfunGeometry::keeps_order`]). Then an interior pixel lies on
    /// the ray through it between two border pixels, and so does its position between
    /// theirs. The scale, distortion and TCA are radial, and so is a projection between
    /// two radial projections, rectilinear and the fisheyes, also through
    /// equirectangular, where lensfun's f32 and double arithmetic leaves it radial to its
    /// last bits, so it is checked along eight rays. A projection to or from panoramic or
    /// equirectangular is not radial, and its maps wrap past their domain, so the border
    /// bounds nothing there.
    fn border_bounds(&self, modifier: &Modifier, output: [u32; 4]) -> bool {
        let projects = modifier
            .coord_maps()
            .iter()
            .any(|callback| matches!(callback.map, CoordMap::Geometry { .. }));
        if !projects {
            return Self::keeps_order(modifier, output, &[[1.0, 0.0]]);
        }
        let radial = |lens_type| {
            matches!(
                lens_type,
                LensType::Rectilinear
                    | LensType::Fisheye
                    | LensType::FisheyeOrthographic
                    | LensType::FisheyeStereographic
                    | LensType::FisheyeEquisolid
                    | LensType::FisheyeThoby
            )
        };
        let lens = self
            .committed
            .lens
            .as_ref()
            .map_or(LensType::Unknown, |lens| lens.lens_type);
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let rays = [
            [1.0, 0.0],
            [D, D],
            [0.0, 1.0],
            [-D, D],
            [-1.0, 0.0],
            [-D, -D],
            [0.0, -1.0],
            [D, -D],
        ];
        radial(lens)
            && radial(self.committed.settings.target)
            && Self::keeps_order(modifier, output, &rays)
    }

    /// Whether each channel's map keeps the order of the points on each ray from the
    /// lens's centre in the directions `rays` out to the farthest pixel of `output`,
    /// sampled every pixel: each radius above the last, every one finite. A radial map
    /// that does is one to one there. At a small scale a distortion polynomial is read far
    /// beyond its calibration and can turn back within the frame, and a projection gives
    /// the same point beyond the horizon of an orthographic fisheye, lensfun's stand-in
    /// for infinity or NaN past its domain, each of which breaks it.
    fn keeps_order(modifier: &Modifier, output: [u32; 4], rays: &[[f32; 2]]) -> bool {
        let centre = [
            (modifier.center_x * modifier.norm_unscale) as f32,
            (modifier.center_y * modifier.norm_unscale) as f32,
        ];
        let [xoff, yoff, width, height] = output.map(|v| v as f32);
        let far = |low: f32, size: f32, c: f32| (low - c).abs().max((low + size - 1.0 - c).abs());
        let reach = far(xoff, width, centre[0]).hypot(far(yoff, height, centre[1]));
        rays.iter().all(|[dx, dy]| {
            let mut last = [-1.0f32; 3];
            (0..=reach.ceil() as u32 + 1).all(|k| {
                let [x, y] = [centre[0] + k as f32 * dx, centre[1] + k as f32 * dy];
                let positions = Self::positions(modifier, x, y);
                last.iter_mut().zip(positions).all(|(last, [x, y])| {
                    let radius = (x - centre[0]).hypot(y - centre[1]);
                    let rises = radius.is_finite() && radius > *last;
                    *last = radius;
                    rises
                })
            })
        })
    }

    /// Green's y and red's x at `point` through `modifier`, as darktable's point maps read
    /// lensfun's buffer, its first and fourth floats.
    fn point(modifier: &Modifier, point: [f32; 2]) -> [f32; 2] {
        let [red, green, _] = Self::positions(modifier, point[0], point[1]);
        [red[0], green[1]]
    }
}

impl Geometry for LensfunGeometry {
    /// darktable's default `modify_roi_out`: the input's size.
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        input
    }

    /// darktable's `_modify_roi_in_lf` at the pipe's scale, `orig_w = scale · W`, the
    /// modifier built at `orig_w` and `orig_h` truncated: the border's box
    /// (`LensfunGeometry::source_box`), each bound that is not finite or lies outside
    /// the image replaced by the image's edge, grown by the interpolator's width, each
    /// bound truncated toward zero as C assigns a float to an int, then clamped by GLib's
    /// `CLAMP`, x to `[0, ⌊orig_w − 2⌋]` and the width to `[1, ⌈orig_w⌉ − x]`, and likewise
    /// down; then cut at the planner's input (`within`).
    fn input_region(&self, input: &Extent, output: [u32; 4]) -> [u32; 4] {
        let [orig_w, orig_h] = pipe_size(input.scale, input.full);
        let modifier = self.modifier([orig_w, orig_h], false);
        let [mut xm, mut x_max, mut ym, mut y_max] = Self::source_box(&modifier, output);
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
        let iw = self.interpolator.width() as f32;
        // GLib's MAX and MIN, in f32, each assigned to an int.
        let low = |m: f32| if 0.0 > m - iw { 0.0 } else { m - iw };
        let x = low(xm) as i64;
        let y = low(ym) as i64;
        let span = |orig: f32, start: i64, max: f32| {
            let room = orig - start as f32;
            let reach = max - start as f32 + iw;
            (if room < reach { room } else { reach }) as i64
        };
        let width = span(orig_w, x, x_max);
        let height = span(orig_h, y, y_max);
        let x = glib_clamp(x, 0, (orig_w - 2.0).floor() as i64);
        let y = glib_clamp(y, 0, (orig_h - 2.0).floor() as i64);
        let width = glib_clamp(width, 1, orig_w.ceil() as i64 - x);
        let height = glib_clamp(height, 1, orig_h.ceil() as i64 - y);
        within(input, [x, y, width, height])
    }

    /// Every pixel the tile's taps read, clamped to and mirrored at `bounds`, inside
    /// them (`tile_taps`), from the box of the border's positions at the pipe's scale.
    /// Where the border does not bound the interior's positions
    /// (`LensfunGeometry::border_bounds`), as where a map turns back within the tile's
    /// reach, Newton's iteration leaves a point unsolved or a projection is not radial,
    /// from the box of every pixel's positions, swept once a cell and kept
    /// (`sweep::reads`); the whole of `bounds` where the kernel may sample anywhere in
    /// them, as near a pole.
    fn tile_region(&self, input: &Extent, output: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
        let modifier = self.modifier(pipe_size(input.scale, input.full), false);
        if self.border_bounds(&modifier, output) {
            return tile_taps(
                self.interpolator,
                Self::source_box(&modifier, output),
                bounds,
            );
        }
        let checks = self.committed.nan_checks();
        let source = match sweep::reads(&modifier, checks, input, output, bounds) {
            Cell::Box(source) => source,
            // Every channel black: no tap, so any pixel of the bounds will do.
            Cell::Nothing => {
                let [x, y, ..] = bounds.map(|side| side as f32);
                [x, x, y, y]
            }
            Cell::Anywhere | Cell::Unswept => return bounds,
        };
        tile_taps(self.interpolator, source, bounds)
    }

    /// darktable's `_distort_transform_lf`: lensfun's maps in the other mode, at full
    /// resolution, red's x and green's y.
    fn forward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
        let modifier = self.modifier(input.map(|side| side as f32), true);
        Some(Self::point(&modifier, point))
    }

    /// darktable's `_distort_backtransform_lf`: lensfun's maps at full resolution, red's
    /// x and green's y.
    fn backward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
        let modifier = self.modifier(input.map(|side| side as f32), false);
        Some(Self::point(&modifier, point))
    }

    /// Yes: a warp that clamps its positions to its bounds and mirrors its taps at them.
    fn makes_any_region(&self, _input: [u32; 2]) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
