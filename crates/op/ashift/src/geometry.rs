// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2026  darktable developers (ported from src/iop/ashift.c)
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

//! Rotate and perspective's region and point maps (decision 16): darktable's
//! `modify_roi_out`, `modify_roi_in`, `distort_transform` and `distort_backtransform`
//! (`ashift.c:1001-1287`), and a tile's region holding every tap its pixels read
//! (decision 25). See `docs/ports/ashift.md`, Geometry.

use apertrust_color::interpolation::Interpolator;
use apertrust_color::perspective::{Matrix, homography, inverse_homography, mat3mulv, project};
use apertrust_plugin::{Extent, Geometry};

use crate::Committed;

/// The maps of one set of committed values with one warp interpolator. Its operation
/// returns none at the identity; under 4 pixels of output on a side, darktable's insane
/// data, every map is the identity and the operation passes its input through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AshiftGeometry {
    pub committed: Committed,
    pub interpolator: Interpolator,
}

impl AshiftGeometry {
    /// The forward homography on the input stage, `input` at full resolution.
    pub fn forward_matrix(&self, input: [u32; 2]) -> Matrix<f32> {
        homography(&self.committed.correction, input[0], input[1])
    }

    /// The inverse homography on the input stage.
    pub fn inverse_matrix(&self, input: [u32; 2]) -> Matrix<f32> {
        inverse_homography(&self.committed.correction, input[0], input[1])
    }

    /// darktable's `modify_roi_out` at scale 1: the box of the four corner pixels mapped
    /// forward, its sides times the margins kept, floored; `None` where a side is under 4
    /// pixels, darktable's insane data, which it bypasses.
    pub fn cropped_extent(&self, input: [u32; 2]) -> Option<[u32; 2]> {
        let h = self.forward_matrix(input);
        let (mut xm, mut x_max, mut ym, mut y_max) = (f32::MAX, -f32::MAX, f32::MAX, -f32::MAX);
        for y in corners(input[1]) {
            for x in corners(input[0]) {
                let [px, py] = project(&h, [x as f32, y as f32]);
                xm = xm.min(px);
                x_max = x_max.max(px);
                ym = ym.min(py);
                y_max = y_max.max(py);
            }
        }
        let m = self.committed.margins;
        let width = ((x_max - xm + 1.0) * (m.cr - m.cl)).floor();
        let height = ((y_max - ym + 1.0) * (m.cb - m.ct)).floor();
        // `floorf` assigned to an int; anything not finite is insane too.
        (width >= 4.0 && height >= 4.0 && width.is_finite() && height.is_finite())
            .then_some([width as u32, height as u32])
    }

    /// The clip offset, darktable's `scale · (W_out / (cr − cl)) · cl` and the same down,
    /// in the order its macOS arm64 build computes it in `process` and `modify_roi_in`,
    /// `((cl · scale) · W_out) / (cr − cl)`: at scale 1 for the point maps, at the pipe's
    /// for regions and the kernel.
    pub fn clip(&self, output: [u32; 2], scale: f32) -> [f32; 2] {
        let m = self.committed.margins;
        [
            m.cl * scale * output[0] as f32 / (m.cr - m.cl),
            m.ct * scale * output[1] as f32 / (m.cb - m.ct),
        ]
    }

    /// The position in the input stage at the pipe's scale that output pixel `pixel`
    /// samples, as `modify_roi_in` and `process` compute it: the pixel's whole coordinates
    /// plus the clip offset, divided by the scale, through `inverse`, times the scale,
    /// divided by w: darktable's build scales before it divides, where its source has
    /// `(x / w) · scale` (`docs/ports/ashift.md`, Precision and special values).
    fn source(inverse: &Matrix<f32>, clip: [f32; 2], scale: f32, [x, y]: [i64; 2]) -> [f32; 2] {
        let pout = [
            (x as f32 + clip[0]) / scale,
            (y as f32 + clip[1]) / scale,
            1.0,
        ];
        let pin = mat3mulv(inverse, pout);
        [scale * pin[0] / pin[2], scale * pin[1] / pin[2]]
    }

    /// The box of the positions output region `output`'s corner pixels sample: least x,
    /// greatest x, least y, greatest y, with GLib's `MIN` and `MAX` over darktable's order
    /// of corners.
    fn source_box(&self, input: &Extent, output: [u32; 4]) -> [f32; 4] {
        let extent = self.extent(input.full);
        let inverse = self.inverse_matrix(input.full);
        let clip = self.clip(extent, input.scale);
        let [x, y, width, height] = output.map(i64::from);
        let mut bounds = [f32::MAX, -f32::MAX, f32::MAX, -f32::MAX];
        for j in [y, y + height - 1] {
            for i in [x, x + width - 1] {
                let [px, py] = Self::source(&inverse, clip, input.scale, [i, j]);
                bounds = [
                    bounds[0].min(px),
                    bounds[1].max(px),
                    bounds[2].min(py),
                    bounds[3].max(py),
                ];
            }
        }
        bounds
    }

    /// The pixels on one axis of a bounds of `size` pixels that the taps of the positions
    /// from `low` to `high`, in the bounds' coordinates, read once mirrored at its edges:
    /// `dt_interpolation_compute_pixel4c` reads `2w` pixels from its position's floor less
    /// `w − 1`, mirrored at the edges, and none for a floor outside −1 to the last pixel
    /// (darktable 5.8.0). `None` where every position lies outside.
    fn taps(&self, low: f32, high: f32, size: i64) -> Option<[i64; 2]> {
        let w = i64::from(self.interpolator.width());
        let first = (low.floor() as i64).max(-1);
        let last = (high.floor() as i64).min(size - 1);
        if first > last {
            return None;
        }
        let (from, to) = (first - w + 1, last + w);
        let mut span = [from.max(0), to.min(size - 1)];
        // Taps below 0 mirror to −i, above the last pixel to 2 · last − i.
        if from < 0 {
            span[1] = span[1].max(-from);
        }
        if to > size - 1 {
            span[0] = span[0].min(2 * (size - 1) - to);
        }
        Some([span[0].clamp(0, size - 1), span[1].clamp(0, size - 1)])
    }
}

/// darktable's corner loops, `for(x = 0; x < n; x += n − 1)`: the first and the last.
fn corners(n: u32) -> [i64; 2] {
    [0, i64::from(n.max(1)) - 1]
}

/// GLib's `CLAMP`: the upper bound for a value above it, else the lower for one below
/// it, so where they cross a value below both takes the lower.
fn glib_clamp(x: i64, low: i64, high: i64) -> i64 {
    if x > high {
        high
    } else if x < low {
        low
    } else {
        x
    }
}

impl Geometry for AshiftGeometry {
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        self.cropped_extent(input).unwrap_or(input)
    }

    /// darktable's `modify_roi_in`: the box of the output region's corner pixels taken
    /// back, grown by the interpolator's width, each bound truncated toward zero as C
    /// assigns a float to an int, then clamped by GLib's `CLAMP` to the input at the
    /// pipe's scale, its size the planner's `Extent::scaled` where darktable's is
    /// `scale · buf_in` (a deliberate difference). darktable's clamp can leave a width of
    /// 4 past the input's edge; such a region is cut at the edge, since the planner gives
    /// no pixel there. A region wholly past the right or bottom edge, which darktable
    /// starts at the edge with no width, keeps the edge's last pixel, which the kernel
    /// never reads, since the planner refuses an empty region.
    fn input_region(&self, input: &Extent, output: [u32; 4]) -> [u32; 4] {
        if self.cropped_extent(input.full).is_none() {
            return output;
        }
        let [xm, x_max, ym, y_max] = self.source_box(input, output);
        let iw1 = self.interpolator.width() as f32;
        let iw2 = 2.0 * iw1;
        let x = (xm - iw1) as i64;
        let y = (ym - iw1) as i64;
        let width = (x_max + iw2 - xm + 1.0) as i64;
        let height = (y_max + iw2 - ym + 1.0) as i64;
        let [orig_w, orig_h] = input.scaled.map(i64::from);
        let x = glib_clamp(x, 0, orig_w - 1);
        let y = glib_clamp(y, 0, orig_h - 1);
        let width = glib_clamp(width, 4, orig_w - x).min(orig_w - x);
        let height = glib_clamp(height, 4, orig_h - y).min(orig_h - y);
        [x, y, width, height].map(|side| side as u32)
    }

    /// Every pixel the tile's taps read, mirrored at `bounds`, inside them: the box of the
    /// four corners' positions, a pixel wider on each side for the kernel's fused sums,
    /// which differ in the last bits from this box's plain f32 sums, then the pixels
    /// `AshiftGeometry::taps` reads on each axis. A tile whose every position lies
    /// outside the bounds reads none; it gets one pixel of them, which it never reads.
    fn tile_region(&self, input: &Extent, output: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
        if self.cropped_extent(input.full).is_none() {
            return output;
        }
        let [xm, x_max, ym, y_max] = self.source_box(input, output);
        let [bx, by, bw, bh] = bounds.map(i64::from);
        let columns = self.taps(xm - bx as f32 - 1.0, x_max - bx as f32 + 1.0, bw);
        let rows = self.taps(ym - by as f32 - 1.0, y_max - by as f32 + 1.0, bh);
        match (columns, rows) {
            (Some([left, right]), Some([top, bottom])) => [
                (bx + left) as u32,
                (by + top) as u32,
                (right - left + 1) as u32,
                (bottom - top + 1) as u32,
            ],
            _ => [bounds[0], bounds[1], 1, 1],
        }
    }

    /// darktable's `distort_transform`: through the forward homography, divided by w,
    /// less the clip offset at full resolution.
    fn forward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
        let Some(extent) = self.cropped_extent(input) else {
            return Some(point);
        };
        let clip = self.clip(extent, 1.0);
        let [x, y] = project(&self.forward_matrix(input), point);
        Some([x - clip[0], y - clip[1]])
    }

    /// darktable's `distort_backtransform`: the clip offset at full resolution added,
    /// then through the inverse homography, divided by w.
    fn backward(&self, input: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let Some(extent) = self.cropped_extent(input) else {
            return Some([x, y]);
        };
        let clip = self.clip(extent, 1.0);
        Some(project(
            &self.inverse_matrix(input),
            [x + clip[0], y + clip[1]],
        ))
    }

    /// Yes: darktable's homography, its clip a translation, with every parameter, and
    /// the identity with darktable's insane data (decision 181).
    fn projective(&self) -> bool {
        true
    }

    /// Yes, as a warp clamping its positions to its bounds and mirroring its taps at
    /// them, but with darktable's insane data, where it runs no pass and its output is
    /// its input (decision 153).
    fn makes_any_region(&self, input: [u32; 2]) -> bool {
        self.cropped_extent(input).is_some()
    }
}

#[cfg(test)]
mod tests;
