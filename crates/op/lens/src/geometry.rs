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

//! Lens correction's region and point maps for the embedded-metadata method (decision
//! 16): darktable's `_modify_roi_in_md`, `_distort_transform_md` and
//! `_distort_backtransform_md` (`lens.cc:3258-3346`, `2974-3048`), the output its input's
//! size, and a tile's region holding every tap its pixels read once clamped to and
//! mirrored at the bounds (decision 25). See `docs/ports/lens.md`, Geometry.

use apertrust_color::interpolation::Interpolator;
use apertrust_plugin::{Extent, Geometry};

use crate::Uniforms;
use crate::setup::Committed;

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

    /// The pixels on one axis of a bounds of `size` pixels that the taps of the positions
    /// from `low` to `high`, in the bounds' coordinates, read: the kernel clamps each
    /// position to the bounds, as darktable to its `roi_in`, then reads `2w` pixels from
    /// its truncation less `w − 1`, mirrored at the bounds' edges
    /// (`dt_interpolation_compute_sample`, `_mirror`).
    fn taps(&self, low: f32, high: f32, size: i64) -> [i64; 2] {
        let w = i64::from(self.interpolator.width());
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

    /// Every pixel the tile's taps read, clamped to and mirrored at `bounds`, inside
    /// them: the box of the border's positions, a pixel wider on each side for the
    /// kernel's fused arithmetic, which can differ from this box's plain f32 in the last
    /// bits, then the pixels `LensGeometry::taps` reads on each axis.
    /// `_modify_roi_in_md` of the tile alone can stop a tap short of them.
    fn tile_region(&self, input: &Extent, output: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
        let [xm, x_max, ym, y_max] = self.source_box(input, output);
        let [bx, by, bw, bh] = bounds.map(i64::from);
        let [left, right] = self.taps(xm - bx as f32 - 1.0, x_max - bx as f32 + 1.0, bw);
        let [top, bottom] = self.taps(ym - by as f32 - 1.0, y_max - by as f32 + 1.0, bh);
        [
            (bx + left) as u32,
            (by + top) as u32,
            (right - left + 1) as u32,
            (bottom - top + 1) as u32,
        ]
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

#[cfg(test)]
mod tests;
