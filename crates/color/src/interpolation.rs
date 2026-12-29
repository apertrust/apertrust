// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2026  darktable developers (ported from src/common/interpolation.c and
// src/common/math.h)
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

//! darktable's warp interpolators (`src/common/interpolation.c`), restated on the CPU
//! in f32 and darktable's order of arithmetic: bilinear, bicubic, lanczos2 and lanczos3,
//! their taps as `_compute_upsampling_kernel` makes them, `_mirror`, and
//! `dt_interpolation_compute_pixel4c`, darktable 5.8.0's CPU path. The reference the kernels'
//! `slang/interpolation.slang` is tested against (`tests/interpolation.rs`), and where a
//! warp's geometry is to learn which pixels a sample reads ([`Pixel4c`]).
//!
//! Rotate and perspective's kernel samples through it, and lens correction's sums each
//! channel from its taps (decision 65); warps interpolate in their kernels, never by
//! hardware filtering (decision 16). The engine's resample takes lanczos's taps from
//! [`lanczos`].
//!
//! darktable 5.8.0's OpenCL kernels (`data/kernels/basic.cl`, `_interpolation_pixel4`)
//! take the same taps, indices and bounds; Apertrust follows the CPU path, as
//! darktable-cli's references are rendered.

use std::f32::consts::PI;

/// The most taps an axis takes, lanczos3's 2 × 3.
pub const MAX_TAPS: usize = 6;

/// darktable's `DT_LANCZOS_EPSILON`.
const LANCZOS_EPSILON: f32 = 1e-9;

/// darktable's warp interpolators, in its `dt_interpolation_type` order, which the
/// kernels' `Interpolator` numbers them by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Interpolator {
    Bilinear,
    Bicubic,
    Lanczos2,
    Lanczos3,
}

impl Interpolator {
    pub const ALL: [Self; 4] = [
        Self::Bilinear,
        Self::Bicubic,
        Self::Lanczos2,
        Self::Lanczos3,
    ];

    /// The half width, darktable's `itor->width`: the taps span 2 × width pixels.
    pub fn width(self) -> i32 {
        match self {
            Self::Bilinear => 1,
            Self::Bicubic | Self::Lanczos2 => 2,
            Self::Lanczos3 => 3,
        }
    }

    /// The taps on one axis, 2 × width.
    pub fn count(self) -> usize {
        2 * self.width() as usize
    }

    /// One tap at `v`, as the interpolator's `_maketaps_*` computes it.
    fn tap(self, v: f32) -> f32 {
        match self {
            Self::Bilinear => 1.0 - v.abs(),
            Self::Bicubic => bicubic(v),
            Self::Lanczos2 => lanczos(2.0, v),
            Self::Lanczos3 => lanczos(3.0, v),
        }
    }
}

/// `_maketaps_bicubic`'s tap at `v`: Keys' cubic with a = −0.5, in darktable's order of
/// arithmetic, the inner piece up to |v| = 1 included.
fn bicubic(v: f32) -> f32 {
    let a = v.abs();
    let t2 = v * v;
    let t5 = 5.0 * a;
    let r12 = (a * (t5 - 8.0 - t2) + 4.0) * 0.5;
    let r01 = ((3.0 * t2 - t5) * a + 2.0) * 0.5;
    if a <= 1.0 { r01 } else { r12 }
}

/// `_maketaps_lanczos`'s tap at `v` for a half width `width`: sin(π v) as the sign of
/// v's integer part, truncated toward zero, times the fast sine of its remainder, and an
/// epsilon above and below. The engine's resample makes lanczos3's taps with it.
pub fn lanczos(width: f32, v: f32) -> f32 {
    let a = v as i32;
    let r = v - a as f32;
    let sign = if a & 1 != 0 { -1.0 } else { 1.0 };
    let sine1 = sin_fast(PI * r);
    let sine2 = sin_fast(PI * v / width);
    let num = width * sign * sine1 * sine2 + LANCZOS_EPSILON;
    let denom = PI * PI * v * v + LANCZOS_EPSILON;
    num / denom
}

/// darktable's `dt_vector_sin` (`src/common/math.h`): a parabola fitted to the sine over
/// −π to π, then sharpened, exact at 0, ±π/2 and ±π.
fn sin_fast(x: f32) -> f32 {
    let a = 4.0 / (PI * PI);
    let p = 0.225;
    let scaled = a * x * (PI - x.abs());
    scaled * (p * (scaled.abs() - 1.0) + 1.0)
}

/// One axis's taps for a position, as `_compute_upsampling_kernel` makes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taps {
    /// The weights of the pixels from `first` on, the interpolator's `count` of them,
    /// the rest 0.
    pub weights: [f32; MAX_TAPS],
    /// The pixel the first weight is for, `⌊t⌋ − width + 1`.
    pub first: i32,
    /// What the sum is divided by: 1 for bilinear and bicubic, by construction; the
    /// weights' sum for lanczos.
    pub norm: f32,
}

/// darktable's `_compute_upsampling_kernel` at position `t` on one axis. The first pixel
/// is from `floorf`, so a position just below 0 starts a pixel further left than its
/// truncation would; the taps are at `t − first`, `t − first − 1`, and so on. darktable
/// makes them four lanes at a time, `v − c` in lane c, then adds −4 for lanczos3's last
/// two, which is exact for its v between 2 and 3, so subtracting each tap's count gives
/// darktable's values.
pub fn taps(itor: Interpolator, t: f32) -> Taps {
    let first = t.floor() as i32 - itor.width() + 1;
    let v = t - first as f32;
    let mut weights = [0.0; MAX_TAPS];
    for (i, weight) in weights.iter_mut().take(itor.count()).enumerate() {
        *weight = itor.tap(v - i as f32);
    }
    let norm = match itor {
        Interpolator::Bilinear | Interpolator::Bicubic => 1.0,
        // Summed in order from 0, as darktable's loop does.
        Interpolator::Lanczos2 | Interpolator::Lanczos3 => weights[..itor.count()]
            .iter()
            .fold(0.0, |norm, weight| norm + weight),
    };
    Taps {
        weights,
        first,
        norm,
    }
}

/// darktable's `_mirror`: an index below 0 reflected at 0, one above `last` at `last`,
/// without repeating the edge. It reflects once, so an index more than `last` outside
/// stays outside.
pub fn mirror(i: i32, last: i32) -> i32 {
    if i < 0 {
        -i
    } else if i > last {
        2 * last - i
    } else {
        i
    }
}

/// Where `dt_interpolation_compute_pixel4c` reads an image for one position, and with
/// what weights, as darktable 5.8.0 has it (`79439b5d81`).
///
/// The columns and rows it reads are from `floorf`, as its taps are ([`taps`]), so a
/// position between −1 and 0 reads the pixels mirrored at the edge. A position whose
/// floor falls outside −1 to the last pixel reads nothing and gives 0.
///
/// darktable reads the pixels directly where every tap lies inside the image and through
/// `_mirror` elsewhere; mirroring an index inside the image leaves it as it is, so the
/// indices here are always mirrored. They stay inside an image at least width + 1
/// pixels on each side, as darktable's must.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pixel4c {
    pub x: Taps,
    pub y: Taps,
    /// `1 / (normh × normv)`, which the sum is multiplied by.
    pub scale: f32,
    /// The first column and row read, before mirroring: `⌊x⌋ − width + 1`.
    pub x0: i32,
    pub y0: i32,
    /// The image's size, width then height, where indices mirror.
    pub size: [usize; 2],
    /// Taps on each axis, 2 × width.
    pub count: usize,
    /// Whether the position's floor falls outside −1 to the last pixel, so nothing is
    /// read.
    pub outside: bool,
}

impl Pixel4c {
    /// The taps for position `at`, x then y, in an image of `size`, width then height.
    pub fn new(itor: Interpolator, at: [f32; 2], size: [usize; 2]) -> Self {
        let x = taps(itor, at[0]);
        let y = taps(itor, at[1]);
        // `(int)floorf(x)`, the taps' own.
        let (ix, iy) = (x.first + itor.width() - 1, y.first + itor.width() - 1);
        let [width, height] = size.map(|side| side as i32);
        Self {
            x,
            y,
            scale: 1.0 / (x.norm * y.norm),
            x0: x.first,
            y0: y.first,
            size,
            count: itor.count(),
            outside: ix < -1 || iy < -1 || ix >= width || iy >= height,
        }
    }

    /// The column of tap `j`, mirrored.
    pub fn column(&self, j: usize) -> usize {
        mirror(self.x0 + j as i32, self.size[0] as i32 - 1) as usize
    }

    /// The row of tap `i`, mirrored.
    pub fn row(&self, i: usize) -> usize {
        mirror(self.y0 + i as i32, self.size[1] as i32 - 1) as usize
    }

    /// The sum over RGBA `input`, rows top to bottom, in darktable's order: for each row
    /// i, `h` the sum over its columns j of `kh[j] × pixel`, from 0; the pixel the sum
    /// over rows of `kv[i] × h`, from 0; times the scale. 0 outside the image.
    pub fn interpolate(&self, input: &[f32]) -> [f32; 4] {
        if self.outside {
            return [0.0; 4];
        }
        let mut sum = [0.0f32; 4];
        for i in 0..self.count {
            let row = self.row(i) * self.size[0];
            let mut h = [0.0f32; 4];
            for j in 0..self.count {
                let at = 4 * (row + self.column(j));
                for (h, pixel) in h.iter_mut().zip(&input[at..at + 4]) {
                    *h += self.x.weights[j] * pixel;
                }
            }
            for (sum, h) in sum.iter_mut().zip(h) {
                *sum += self.y.weights[i] * h;
            }
        }
        sum.map(|s| s * self.scale)
    }
}

/// darktable's `dt_interpolation_compute_pixel4c`: RGBA `input`, `size` pixels (width,
/// height), rows top to bottom, sampled at `at`.
pub fn pixel4c(itor: Interpolator, input: &[f32], at: [f32; 2], size: [usize; 2]) -> [f32; 4] {
    assert_eq!(input.len(), 4 * size[0] * size[1], "a {size:?} image");
    Pixel4c::new(itor, at, size).interpolate(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The interpolators' kernels in f64: the triangle, Keys' cubic with a = −0.5 in its
    /// textbook form, and darktable's lanczos, its fast sine and epsilons included.
    fn exact(itor: Interpolator, x: f64) -> f64 {
        let a = x.abs();
        match itor {
            Interpolator::Bilinear => (1.0 - a).max(0.0),
            Interpolator::Bicubic if a <= 1.0 => 1.5 * a * a * a - 2.5 * a * a + 1.0,
            Interpolator::Bicubic if a < 2.0 => -0.5 * a * a * a + 2.5 * a * a - 4.0 * a + 2.0,
            Interpolator::Bicubic => 0.0,
            Interpolator::Lanczos2 | Interpolator::Lanczos3 => {
                let w = f64::from(itor.width());
                let pi = std::f64::consts::PI;
                let sine = |x: f64| {
                    let s = 4.0 / (pi * pi) * x * (pi - x.abs());
                    s * (0.225 * (s.abs() - 1.0) + 1.0)
                };
                // sin(π x) as sin(π r), r what truncating x leaves, signed by the parity
                // of its integer part.
                let whole = x.trunc();
                let sign = if whole.rem_euclid(2.0) == 1.0 {
                    -1.0
                } else {
                    1.0
                };
                (w * sign * sine(pi * (x - whole)) * sine(pi * x / w) + 1e-9)
                    / (pi * pi * x * x + 1e-9)
            }
        }
    }

    /// Each interpolator's taps against its kernel at t = 0, 0.25, 0.5 and 0.999: the
    /// first pixel ⌊t⌋ − width + 1, the tap of pixel `first + i` the kernel at
    /// `t − first − i`.
    #[test]
    fn the_taps_are_darktables_kernels() {
        for itor in Interpolator::ALL {
            let tolerance = 1e-6;
            for t in [0.0f32, 0.25, 0.5, 0.999] {
                let taps = taps(itor, t);
                assert_eq!(taps.first, 1 - itor.width(), "{itor:?} at {t}");
                for (i, &weight) in taps.weights.iter().enumerate() {
                    let expected = if i < itor.count() {
                        exact(itor, f64::from(t) - f64::from(taps.first) - i as f64)
                    } else {
                        0.0
                    };
                    assert!(
                        (f64::from(weight) - expected).abs() < tolerance,
                        "{itor:?} at {t}, tap {i}: {weight} against {expected}"
                    );
                }
            }
        }
        // Worked by hand: dyadic, so exact in f32.
        let weights = |itor, t| taps(itor, t).weights;
        assert_eq!(
            weights(Interpolator::Bilinear, 0.25),
            [0.75, 0.25, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(
            weights(Interpolator::Bicubic, 0.0),
            [0.0, 1.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(
            weights(Interpolator::Bicubic, 0.25),
            [-0.0703125, 0.8671875, 0.2265625, -0.0234375, 0.0, 0.0]
        );
        assert_eq!(
            weights(Interpolator::Bicubic, 0.5),
            [-0.0625, 0.5625, 0.5625, -0.0625, 0.0, 0.0]
        );
    }

    /// darktable's lanczos is the true one within 0.1 % at whole and half pixels, but its
    /// fast sine's slope at 0 is 4/π × 0.775, about 0.987, so a tap just off 0 is about
    /// 0.974 where the tap at 0 is 1: lanczos's taps jump there, and its norm divides
    /// most of the jump out.
    #[test]
    fn lanczos_is_the_true_one_but_near_its_centre() {
        let pi = std::f64::consts::PI;
        for itor in [Interpolator::Lanczos2, Interpolator::Lanczos3] {
            let w = f64::from(itor.width());
            for k in (1..4 * itor.width()).filter(|&k| k != 2 * itor.width()) {
                let x = -w + 0.5 * f64::from(k);
                let true_lanczos = w * (pi * x).sin() * (pi * x / w).sin() / (pi * pi * x * x);
                let tap = f64::from(itor.tap(x as f32));
                assert!((tap - true_lanczos).abs() < 2e-3, "{itor:?} at {x}: {tap}");
            }
            assert_eq!(itor.tap(0.0), 1.0, "{itor:?}");
            let near = itor.tap(-0.001);
            assert!((near - 0.974).abs() < 1e-3, "{itor:?}: {near}");
        }
    }

    /// The first pixel is from `floorf`: just below 0 it is a pixel further left than a
    /// truncation's.
    #[test]
    fn the_first_tap_is_from_the_floor() {
        for itor in Interpolator::ALL {
            assert_eq!(taps(itor, -0.25).first, -itor.width(), "{itor:?}");
            assert_eq!(taps(itor, 3.75).first, 4 - itor.width(), "{itor:?}");
        }
    }

    #[test]
    fn bilinear_and_bicubic_have_a_norm_of_1_and_lanczos_its_taps_sum() {
        for k in 0..=64 {
            let t = -1.0 + k as f32 / 16.0;
            for itor in Interpolator::ALL {
                let taps = taps(itor, t);
                let sum = taps.weights[..itor.count()]
                    .iter()
                    .fold(0.0, |sum, weight| sum + weight);
                match itor {
                    Interpolator::Bilinear | Interpolator::Bicubic => {
                        assert_eq!(taps.norm, 1.0, "{itor:?} at {t}");
                        assert!((sum - 1.0).abs() < 1e-6, "{itor:?} at {t}: {sum}");
                    }
                    Interpolator::Lanczos2 | Interpolator::Lanczos3 => {
                        assert_eq!(taps.norm, sum, "{itor:?} at {t}");
                        assert!((sum - 1.0).abs() < 2e-2, "{itor:?} at {t}: {sum}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_fast_sine_is_exact_where_darktable_says() {
        for x in [0.0, PI / 2.0, PI, -PI / 2.0, -PI] {
            assert!((sin_fast(x) - x.sin()).abs() < 1e-6, "{x}");
        }
        assert!((sin_fast(1.0) - 1.0f32.sin()).abs() < 2e-3);
    }

    #[test]
    fn mirror_reflects_at_the_edges_without_repeating_them() {
        let last = 6;
        assert_eq!(
            [-2, -1, 0, 3, 6, 7, 8].map(|i| mirror(i, last)),
            [2, 1, 0, 3, 6, 5, 4]
        );
    }

    /// 7 × 5 pixels, each its column, its row, column + 10 × row, and 1.
    const SIZE: [usize; 2] = [7, 5];

    fn ramp() -> Vec<f32> {
        (0..SIZE[0] * SIZE[1])
            .flat_map(|i| {
                let (x, y) = ((i % SIZE[0]) as f32, (i / SIZE[0]) as f32);
                [x, y, x + 10.0 * y, 1.0]
            })
            .collect()
    }

    fn sample(itor: Interpolator, at: [f32; 2]) -> [f32; 4] {
        pixel4c(itor, &ramp(), at, SIZE)
    }

    /// Inside, each interpolator keeps a constant; bilinear and bicubic keep a ramp.
    #[test]
    fn inside_the_ramp_is_kept() {
        for itor in Interpolator::ALL {
            let [x, y, xy, one] = sample(itor, [3.25, 2.5]);
            assert!((one - 1.0).abs() < 1e-6, "{itor:?}: {one}");
            if matches!(itor, Interpolator::Bilinear | Interpolator::Bicubic) {
                assert!((x - 3.25).abs() < 1e-5, "{itor:?}: {x}");
                assert!((y - 2.5).abs() < 1e-5, "{itor:?}: {y}");
                assert!((xy - 28.25).abs() < 1e-4, "{itor:?}: {xy}");
            }
        }
    }

    /// At each edge the taps past it read the pixels mirrored inside, worked by hand.
    #[test]
    fn at_the_edges_the_taps_mirror() {
        // Right: bilinear at 6.5 reads columns 6 and 7, mirrored to 5, half each.
        assert_eq!(sample(Interpolator::Bilinear, [6.5, 2.0])[0], 5.5);
        // Bottom: rows 4 and 5, mirrored to 3.
        assert_eq!(sample(Interpolator::Bilinear, [3.0, 4.5])[1], 3.5);
        // Left: bicubic at 0.5 reads columns −1, 0, 1 and 2, mirrored to 1, 0, 1 and 2,
        // with taps −1/16, 9/16, 9/16 and −1/16.
        assert_eq!(sample(Interpolator::Bicubic, [0.5, 2.0])[0], 0.375);
        // Top: the same down.
        assert_eq!(sample(Interpolator::Bicubic, [3.0, 0.5])[1], 0.375);
        let p = Pixel4c::new(Interpolator::Bicubic, [0.5, 2.0], SIZE);
        assert_eq!(
            (0..4).map(|j| p.column(j)).collect::<Vec<_>>(),
            [1, 0, 1, 2]
        );
    }

    /// Between −1 and 0 the columns are from `floorf`, as the taps are (darktable 5.8.0,
    /// `79439b5d81`): bilinear at −0.25 has taps 1/4 and 3/4 for columns −1 and 0, which
    /// read columns 1 and 0 once mirrored, giving the ramp's value at 0.25. darktable
    /// 5.6.2 read columns 0 and 1 from the truncation, giving 0.75.
    #[test]
    fn just_below_0_the_reads_are_the_taps_mirrored() {
        let p = Pixel4c::new(Interpolator::Bilinear, [-0.25, 2.0], SIZE);
        assert_eq!(p.x.first, -1);
        assert_eq!(p.x0, -1);
        assert_eq!([p.column(0), p.column(1)], [1, 0]);
        assert!(!p.outside);
        assert_eq!(sample(Interpolator::Bilinear, [-0.25, 2.0])[0], 0.25);
        assert_eq!(sample(Interpolator::Bilinear, [3.0, -0.25])[1], 0.25);
        // Bicubic just below 0 gives the edge pixel's value, as just above 0.
        assert!(sample(Interpolator::Bicubic, [-1e-4, 2.0])[0].abs() < 1e-3);
    }

    /// A position whose floor falls outside −1 to the last pixel gives 0 in every
    /// channel; at −1 itself the floor is −1, inside, and the taps mirror.
    #[test]
    fn outside_the_image_is_0() {
        for itor in Interpolator::ALL {
            for at in [[-1.2, 2.0], [3.0, -1.01], [7.0, 2.0], [3.0, 5.5]] {
                assert_eq!(sample(itor, at), [0.0; 4], "{itor:?} at {at:?}");
            }
            assert_ne!(sample(itor, [6.99, 4.99]), [0.0; 4], "{itor:?}");
            assert!(!Pixel4c::new(itor, [-1.0, -1.0], SIZE).outside, "{itor:?}");
        }
        // Bilinear at −1 is column −1 alone, mirrored to 1.
        assert_eq!(sample(Interpolator::Bilinear, [-1.0, 2.0])[0], 1.0);
    }

    /// Bilinear and bicubic give a pixel itself at its position, exactly, at the edges
    /// too.
    #[test]
    fn at_a_pixel_bilinear_and_bicubic_give_it() {
        let input: Vec<f32> = (0..4 * SIZE[0] * SIZE[1])
            .map(|i| ((i * 37) % 101) as f32 / 101.0)
            .collect();
        for itor in [Interpolator::Bilinear, Interpolator::Bicubic] {
            for y in 0..SIZE[1] {
                for x in 0..SIZE[0] {
                    let at = 4 * (y * SIZE[0] + x);
                    assert_eq!(
                        pixel4c(itor, &input, [x as f32, y as f32], SIZE),
                        input[at..at + 4],
                        "{itor:?} at {x}, {y}"
                    );
                }
            }
        }
    }
}
