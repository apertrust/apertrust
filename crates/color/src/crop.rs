// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2021-2026  darktable developers (ported from src/iop/crop.c)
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

//! Crop's sizes, darktable's `crop.c` (`docs/ports/crop.md`), which its operation and its
//! tool share (decision 65): the frame's clamps (`commit_params`), the window it keeps of
//! its input (`modify_roi_out`), an export's alignment to an exact aspect
//! (`_reduce_aligners`), and the corner of the region it reads at a scale
//! (`modify_roi_in`), each in f32 as darktable computes it.

/// darktable's `MIN_CROP_SIZE`: the smallest frame, a fraction of the input's side.
pub const MIN_CROP_SIZE: f32 = 0.01;

/// The frame `commit_params` renders: left and top clamped to 0…0.99, right and bottom to
/// 0.01…1, each on its own, so a right edge left of the left one stays there.
pub fn clamped([left, top, right, bottom]: [f32; 4]) -> [f32; 4] {
    [
        left.clamp(0.0, 1.0 - MIN_CROP_SIZE),
        top.clamp(0.0, 1.0 - MIN_CROP_SIZE),
        right.clamp(MIN_CROP_SIZE, 1.0),
        bottom.clamp(MIN_CROP_SIZE, 1.0),
    ]
}

/// darktable's `_reduce_aligners`: the aspect's two terms, their absolute values and at
/// least 1, divided by 7, 6, 5, 4, 3 and 2 in turn while both divide, and whether the
/// aspect is exact, both at most 16 and one above 1, which only then aligns an export.
pub fn reduce_aligners(width: i32, height: i32) -> ([i32; 2], bool) {
    let mut terms = [width, height].map(|term| term.unsigned_abs().max(1));
    for divisor in (2..=7).rev() {
        while terms.iter().all(|term| term % divisor == 0) {
            terms = terms.map(|term| term / divisor);
        }
    }
    let exact = terms.iter().all(|&term| term <= 16) && terms.iter().any(|&term| term > 1);
    (terms.map(|term| term as i32), exact)
}

/// The window crop keeps of an input `input` wide and high at full resolution, x, y,
/// width and height: darktable's `modify_roi_out` for the clamped `frame`, left, top,
/// right and bottom, and the aspect `ratio`, `ratio_d` and `ratio_n`. In an `export`, with
/// both terms non-zero and exact, darktable's alignment trims the width and height to
/// multiples of the reduced terms, half the trim on each side. darktable's sides are at
/// least 4 pixels; where that would carry the window past the input's edge, it is pulled
/// back so it ends there, where darktable would read past its buffer.
pub fn window(
    input: [u32; 2],
    frame: [f32; 4],
    [ratio_d, ratio_n]: [i32; 2],
    export: bool,
) -> [u32; 4] {
    let [left, top, right, bottom] = clamped(frame);
    let [w, h] = input.map(|side| side as f32);
    // darktable's products in f32, each truncated toward zero as C's `(int)` does.
    let (px, py) = (w * left, h * top);
    let (odx, ody) = (w * (right - left), h * (bottom - top));
    let mut x = (px as i64).max(0);
    let mut y = (py as i64).max(0);
    let mut width = (odx as i64).max(4);
    let mut height = (ody as i64).max(4);
    if export && ratio_d != 0 && ratio_n != 0 {
        let (align_w, align_h) = match width >= height {
            true => (ratio_d, ratio_n),
            false => (ratio_n, ratio_d),
        };
        let ([align_w, align_h], exact) = reduce_aligners(align_w, align_h);
        if exact {
            let (dw, dh) = (width % i64::from(align_w), height % i64::from(align_h));
            x += dw / 2;
            y += dh / 2;
            width = (width - dw).max(4);
            height = (height - dh).max(4);
        }
    }
    let [w, h] = input.map(i64::from);
    let (width, height) = (width.min(w), height.min(h));
    [
        x.min(w - width) as u32,
        y.min(h - height) as u32,
        width as u32,
        height as u32,
    ]
}

/// The corner of the region crop reads for an output region at `at`, at the pipe's
/// `scale`, of an input `full` wide and high at full resolution: darktable's
/// `modify_roi_in`, `at` plus `(float)(W · scale) · cx` truncated toward zero as C's
/// `int += float` truncates it, clamped to 0…`floor(W · scale)`. darktable's corner is
/// the unaligned `cx`'s, an export's alignment shifting its window's size alone.
pub fn region_corner(full: [u32; 2], scale: f32, frame: [f32; 4], at: [u32; 2]) -> [u32; 2] {
    let [left, top, ..] = clamped(frame);
    let corner = |axis: usize, fraction: f32| {
        let side = full[axis] as f32 * scale;
        let moved = (at[axis] as f32 + side * fraction) as i64;
        moved.clamp(0, side.floor() as i64) as u32
    };
    [corner(0, left), corner(1, top)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// darktable's aspects, 22 at `crop.c:1266` and 5.8's 1.91:1, `d` and `n`, and whether
    /// each is exact.
    const ASPECTS: [(&str, i32, i32, bool); 23] = [
        ("freehand", 0, 0, false),
        ("original image", 1, 0, false),
        ("square", 1, 1, false),
        ("10:8 in print", 2445, 2032, false),
        ("5:4", 5, 4, true),
        ("11x14", 14, 11, true),
        ("45x35", 45, 35, true),
        ("8.5x11", 110, 85, false),
        ("4:3", 4, 3, true),
        ("5x7", 7, 5, true),
        ("ISO 216", 14_142_136, 10_000_000, false),
        ("3:2", 3, 2, true),
        ("16:10", 16, 10, true),
        ("golden cut", 16_180_340, 10_000_000, false),
        ("16:9", 16, 9, true),
        ("widescreen", 185, 100, false),
        ("1.91:1", 1080, 566, false),
        ("2:1", 2, 1, true),
        ("CinemaScope", 235, 100, false),
        ("21:9", 237, 100, false),
        ("anamorphic", 239, 100, false),
        ("65:24", 65, 24, false),
        ("3:1", 300, 100, true),
    ];

    /// darktable's `modify_roi_out`, restated from its source in f32 and C's ints, the
    /// aspect from `ratio_d` and `ratio_n` as `commit_params` hands them on.
    fn modify_roi_out(input: [u32; 2], frame: [f32; 4], ratio: [i32; 2], export: bool) -> [i32; 4] {
        let [cx, cy, cw, ch] = clamped(frame);
        let (w, h) = (input[0] as i32, input[1] as i32);
        let px = w as f32 * cx;
        let py = h as f32 * cy;
        let odx = w as f32 * (cw - cx);
        let ody = h as f32 * (ch - cy);
        let mut out = [
            (px as i32).max(0),
            (py as i32).max(0),
            (odx as i32).max(4),
            (ody as i32).max(4),
        ];
        let [ratio_d, ratio_n] = ratio;
        if !export || ratio_d == 0 || ratio_n == 0 {
            return out;
        }
        let landscape = out[2] >= out[3];
        let mut align_w = if landscape { ratio_d } else { ratio_n };
        let mut align_h = if landscape { ratio_n } else { ratio_d };
        align_w = align_w.abs().max(1);
        align_h = align_h.abs().max(1);
        for i in (2..=7).rev() {
            while align_w % i == 0 && align_h % i == 0 {
                align_w /= i;
                align_h /= i;
            }
        }
        let exact = align_w <= 16 && align_h <= 16 && (align_w > 1 || align_h > 1);
        let dw = if exact { out[2] % align_w } else { 0 };
        let dh = if exact { out[3] % align_h } else { 0 };
        out[0] += dw / 2;
        out[1] += dh / 2;
        out[2] = (out[2] - dw).max(4);
        out[3] = (out[3] - dh).max(4);
        out
    }

    #[test]
    fn the_window_is_modify_roi_out() {
        let frames = [
            [0.0, 0.0, 1.0, 1.0],
            [0.05, 0.04, 0.9503, 0.94142],
            [0.213, 0.087, 0.677, 0.541],
            [0.1, 0.3, 0.45, 0.97],
            [0.0, 2.67e-7, 0.4298, 0.6428],
        ];
        let ratios = [
            [0, 0],
            [3, 2],
            [-3, 2],
            [4, 3],
            [16, 9],
            [5, 4],
            [7, 5],
            [1, 1],
            [-1, -1],
        ];
        for input in [[3908, 2602], [6000, 4000], [2602, 3908]] {
            for frame in frames {
                for ratio in ratios {
                    for export in [false, true] {
                        let ours = window(input, frame, ratio, export).map(|v| v as i32);
                        let theirs = modify_roi_out(input, frame, ratio, export);
                        assert_eq!(ours, theirs, "{input:?} {frame:?} {ratio:?} {export}");
                    }
                }
            }
        }
        // The 3:2 case on mire1.cr2: 3518 by 2345 trimmed to 3516 by 2344, a pixel in
        // from the left.
        let frame = [0.05, 0.04, 0.9503, 0.94142];
        assert_eq!(
            window([3908, 2602], frame, [3, 2], false),
            [195, 104, 3518, 2345]
        );
        assert_eq!(
            window([3908, 2602], frame, [3, 2], true),
            [196, 104, 3516, 2344]
        );
    }

    #[test]
    fn reduce_aligners_is_darktables() {
        for (name, d, n, exact) in ASPECTS {
            assert_eq!(reduce_aligners(d, n).1, exact, "{name}");
        }
        assert_eq!(reduce_aligners(45, 35), ([9, 7], true));
        assert_eq!(reduce_aligners(300, 100), ([3, 1], true));
        assert_eq!(reduce_aligners(-16, 10), ([8, 5], true));
        assert_eq!(reduce_aligners(110, 85), ([22, 17], false));
    }

    #[test]
    fn minus_one_and_freehand_never_align() {
        let frame = [0.1, 0.1, 0.9, 0.9];
        let unaligned = window([3908, 2602], frame, [0, 0], false);
        for ratio in [[-1, -1], [0, 0], [1, 0], [-1, 0], [1, 1]] {
            assert_eq!(
                window([3908, 2602], frame, ratio, true),
                unaligned,
                "{ratio:?}"
            );
        }
    }

    #[test]
    fn the_window_stays_inside_a_small_input() {
        // At 99% of a 300-pixel side the box is 3 pixels, which darktable makes 4, from
        // pixel 297: one past the edge, so the window is pulled back to 296.
        assert_eq!(
            window([300, 200], [0.99, 0.99, 1.0, 1.0], [0, 0], false),
            [296, 196, 4, 4]
        );
        // An input under 4 pixels keeps its own size.
        assert_eq!(
            window([3, 2], [0.5, 0.5, 1.0, 1.0], [0, 0], false),
            [0, 0, 3, 2]
        );
        // A right edge left of the left one gives darktable's 4 pixels.
        assert_eq!(
            window([100, 100], [0.5, 0.5, 0.2, 0.2], [0, 0], false),
            [50, 50, 4, 4]
        );
    }

    #[test]
    fn the_region_corner_is_modify_roi_in() {
        let frame = [0.213, 0.087, 0.677, 0.541];
        // At scale 1, the window's corner, unaligned.
        let [x, y, ..] = window([3908, 2602], frame, [0, 0], false);
        assert_eq!(region_corner([3908, 2602], 1.0, frame, [0, 0]), [x, y]);
        // At a scale, darktable's f32 sum, truncated: 3908 · 0.137 = 535.396, · 0.213 =
        // 114.04, plus 10; 2602 · 0.137 · 0.087 = 31.01.
        assert_eq!(
            region_corner([3908, 2602], 0.137, frame, [10, 0]),
            [124, 31]
        );
        // Clamped to the input's side at the scale.
        assert_eq!(
            region_corner([100, 100], 0.5, [0.99, 0.0, 1.0, 1.0], [5, 0]),
            [50, 0]
        );
    }
}
