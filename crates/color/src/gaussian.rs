// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2026  darktable developers (ported from src/common/gaussian.c)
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

//! darktable's recursive Gaussian (`src/common/gaussian.c`, `dt_gaussian_blur` and
//! `dt_gaussian_blur_4c` of order 0, and `dt_gaussian_mean_blur` in `gaussian.h`):
//! Deriche's recursion down each column, then along each row. The coefficients are the
//! kernels' (`slang/gaussian.slang` takes them in its uniforms); the blur restated on the
//! CPU, in f32 and darktable's order of arithmetic, is the reference the kernels' line
//! passes are tested against, and nothing renders through it.
//!
//! For a small σ, up to [`SHORT_BLUR_MAX_SIGMA`], the colour equalizer's kernels run the
//! short blur instead: the recursion's own impulse response as a filter of a few taps
//! ([`short_blur_weights`]), which a GPU runs faster than the recursion's walk
//! along each line, and which gives the recursion's output up to f32's rounding.
//!
//! Shared by the colour equalizer (`apertrust-op-colorequal`), its second user, and the
//! tone equalizer's EIGF filter, whose Rust restatement (`eigf`) calls it; its kernel's
//! copy in `eigf.slang` is to move here (decision 65).

/// `dt_gaussian_blur()`'s coefficients for order 0: darktable `_compute_gauss_params()`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deriche {
    pub a0: f32,
    pub a1: f32,
    pub a2: f32,
    pub a3: f32,
    pub b1: f32,
    pub b2: f32,
    pub coefp: f32,
    pub coefn: f32,
}

impl Deriche {
    /// darktable `_compute_gauss_params()` for `DT_IOP_GAUSSIAN_ZERO`, in its f32
    /// arithmetic: `e^-2α` computed apart from `(e^-α)²`.
    pub fn new(sigma: f32) -> Self {
        let alpha = 1.695 / sigma;
        let ema = (-alpha).exp();
        let ema2 = (-2.0 * alpha).exp();
        let k = (1.0 - ema) * (1.0 - ema) / (1.0 + (2.0 * alpha * ema) - ema2);
        let (a0, a1, a2, a3) = (
            k,
            k * (alpha - 1.0) * ema,
            k * (alpha + 1.0) * ema,
            -k * ema2,
        );
        let (b1, b2) = (-2.0 * ema, ema2);
        Self {
            a0,
            a1,
            a2,
            a3,
            b1,
            b2,
            coefp: (a0 + a1) / (1.0 + b1 + b2),
            coefn: (a2 + a3) / (1.0 + b1 + b2),
        }
    }
}

/// darktable `dt_gaussian_mean_blur`'s bounds: an unbounded signal, every value clamped
/// to ±10⁹ as it is read.
pub const MEAN_BLUR_RANGE: f32 = 1.0e9;

/// darktable `CLAMPF`: `mn` when `a` is below it, even when `mn > mx`.
pub fn clampf(a: f32, mn: f32, mx: f32) -> f32 {
    if a >= mn {
        if a <= mx { a } else { mx }
    } else {
        mn
    }
}

/// darktable `dt_gaussian_blur()` (and `dt_gaussian_blur_4c()`, the same arithmetic per
/// channel) of order 0 on `ch` interleaved channels, each clamped to `min` and `max`:
/// Deriche's recursion down each column, then along each row of the result.
pub fn gaussian_blur(
    input: &[f32],
    width: usize,
    height: usize,
    ch: usize,
    min: &[f32],
    max: &[f32],
    sigma: f32,
) -> Vec<f32> {
    assert_eq!(input.len(), width * height * ch, "a {width}×{height} image");
    let d = Deriche::new(sigma);
    let clamp = |v: f32, k: usize| clampf(v, min[k], max[k]);
    let mut temp = vec![0.0f32; input.len()];
    for i in 0..width {
        for k in 0..ch {
            let at = |j: usize| (j * width + i) * ch + k;
            let mut xp = clamp(input[at(0)], k);
            let mut yb = xp * d.coefp;
            let mut yp = yb;
            for j in 0..height {
                let xc = clamp(input[at(j)], k);
                let yc = (d.a0 * xc) + (d.a1 * xp) - (d.b1 * yp) - (d.b2 * yb);
                temp[at(j)] = yc;
                xp = xc;
                yb = yp;
                yp = yc;
            }
            let mut xn = clamp(input[at(height - 1)], k);
            let mut xa = xn;
            let mut yn = xn * d.coefn;
            let mut ya = yn;
            for j in (0..height).rev() {
                let xc = clamp(input[at(j)], k);
                let yc = (d.a2 * xn) + (d.a3 * xa) - (d.b1 * yn) - (d.b2 * ya);
                xa = xn;
                xn = xc;
                ya = yn;
                yn = yc;
                temp[at(j)] += yc;
            }
        }
    }
    let mut out = vec![0.0f32; input.len()];
    for j in 0..height {
        for k in 0..ch {
            let at = |i: usize| (j * width + i) * ch + k;
            let mut xp = clamp(temp[at(0)], k);
            let mut yb = xp * d.coefp;
            let mut yp = yb;
            for i in 0..width {
                let xc = clamp(temp[at(i)], k);
                let yc = (d.a0 * xc) + (d.a1 * xp) - (d.b1 * yp) - (d.b2 * yb);
                out[at(i)] = yc;
                xp = xc;
                yb = yp;
                yp = yc;
            }
            let mut xn = clamp(temp[at(width - 1)], k);
            let mut xa = xn;
            let mut yn = xn * d.coefn;
            let mut ya = yn;
            for i in (0..width).rev() {
                let xc = clamp(temp[at(i)], k);
                let yc = (d.a2 * xn) + (d.a3 * xa) - (d.b1 * yn) - (d.b2 * ya);
                xa = xn;
                xn = xc;
                ya = yn;
                yn = yc;
                out[at(i)] += yc;
            }
        }
    }
    out
}

/// darktable `dt_gaussian_mean_blur()`, in place: [`gaussian_blur`] of an unbounded
/// signal, every channel clamped to ±[`MEAN_BLUR_RANGE`].
pub fn gaussian_mean_blur(image: &mut [f32], width: usize, height: usize, ch: usize, sigma: f32) {
    let max = vec![MEAN_BLUR_RANGE; ch];
    let min = vec![-MEAN_BLUR_RANGE; ch];
    let blurred = gaussian_blur(image, width, height, ch, &min, &max, sigma);
    image.copy_from_slice(&blurred);
}

/// The largest σ the short blur takes ([`short_blur_weights`]); a larger one runs the
/// recursion itself. The short blur's length grows with σ, and above about this one it
/// costs a GPU more than the recursion's walk does.
pub const SHORT_BLUR_MAX_SIGMA: f32 = 1.75;

/// The short blur's longest radius, at [`SHORT_BLUR_MAX_SIGMA`].
pub const SHORT_BLUR_MAX_RADIUS: usize = 19;

/// The weight [`short_blur_weights`] leaves out on both sides together: below f32's
/// precision for a value near 1.
pub const SHORT_BLUR_TAIL: f64 = 1.0e-7;

/// The short blur: the recursion's own impulse response at σ `sigma`, one side, cut
/// where the weight left beyond it on both sides is below [`SHORT_BLUR_TAIL`], or `None`
/// above [`SHORT_BLUR_MAX_SIGMA`] (and for a σ that is not positive). `w[0]` is the
/// centre's weight and `w[k]` the weight at ±k, each the mean of the two sides, which
/// differ by about 1e-8 (`a2` and `a3` are rounded apart from `a0` and `a1`).
///
/// It is not a sampled Gaussian: it is the recursion run on an impulse, in f64 on
/// darktable's f32 coefficients, whose tails are heavier than a Gaussian's (radius 11 at
/// σ 1). darktable starts each line's recursion as if its edge pixel repeated for ever,
/// so these weights along each line clamped to its edge pixel, down the columns then
/// along the rows, are darktable's blur up to f32's rounding.
pub fn short_blur_weights(sigma: f32) -> Option<Vec<f32>> {
    if sigma > SHORT_BLUR_MAX_SIGMA {
        return None;
    }
    // A line of zeros with an impulse in the middle: each end starts at zero, so the
    // response is the infinite line's.
    const HALF: usize = 2 * SHORT_BLUR_MAX_RADIUS + 2;
    let mut line = vec![0.0f64; 2 * HALF + 1];
    line[HALF] = 1.0;
    let response = recursion_line_f64(&line, &Deriche::new(sigma));
    let side: Vec<f64> = (0..=HALF)
        .map(|k| 0.5 * (response[HALF + k] + response[HALF - k]))
        .collect();
    let tail = |radius: usize| 2.0 * side[radius + 1..].iter().map(|w| w.abs()).sum::<f64>();
    // Every σ up to the largest finds its radius; a σ of 0 or less, none.
    let radius = (0..=SHORT_BLUR_MAX_RADIUS).find(|&radius| tail(radius) < SHORT_BLUR_TAIL)?;
    Some(side[..=radius].iter().map(|&w| w as f32).collect())
}

/// [`gaussian_blur`]'s recursion along one line, in f64 on darktable's f32 coefficients
/// `d`: the filter darktable means, without f32's rounding of its sums.
fn recursion_line_f64(x: &[f64], d: &Deriche) -> Vec<f64> {
    let [a0, a1, a2, a3, b1, b2, coefp, coefn] =
        [d.a0, d.a1, d.a2, d.a3, d.b1, d.b2, d.coefp, d.coefn].map(f64::from);
    let n = x.len();
    let mut y = vec![0.0; n];
    let (mut xp, mut yb) = (x[0], x[0] * coefp);
    let mut yp = yb;
    for j in 0..n {
        let yc = a0 * x[j] + a1 * xp - b1 * yp - b2 * yb;
        y[j] = yc;
        (xp, yb, yp) = (x[j], yp, yc);
    }
    let (mut xn, mut yn) = (x[n - 1], x[n - 1] * coefn);
    let (mut xa, mut ya) = (xn, yn);
    for j in (0..n).rev() {
        let yc = a2 * xn + a3 * xa - b1 * yn - b2 * ya;
        (xa, xn, ya, yn) = (xn, x[j], yn, yc);
        y[j] += yc;
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The short blur on the CPU, as the colour equalizer's kernels run it: the weights
    /// down each column, then along each row of the result, every read clamped to its
    /// line's edge and each value to `min` and `max`, the tails summed first, the
    /// smallest weights, then the centre.
    fn short_blur(
        input: &[f32],
        width: usize,
        height: usize,
        min: f32,
        max: f32,
        weights: &[f32],
    ) -> Vec<f32> {
        let line = |read: &dyn Fn(usize) -> f32, n: usize, len: usize| {
            let at = |m: isize| clampf(read(m.clamp(0, len as isize - 1) as usize), min, max);
            let n = n as isize;
            let mut sum = 0.0f32;
            for (r, &w) in weights.iter().enumerate().skip(1).rev() {
                sum += w * (at(n - r as isize) + at(n + r as isize));
            }
            sum + weights[0] * at(n)
        };
        let mut temp = vec![0.0f32; input.len()];
        for j in 0..height {
            for i in 0..width {
                temp[j * width + i] = line(&|m| input[m * width + i], j, height);
            }
        }
        let mut out = vec![0.0f32; input.len()];
        for j in 0..height {
            for i in 0..width {
                out[j * width + i] = line(&|m| temp[j * width + m], i, width);
            }
        }
        out
    }

    /// The blur the colour equalizer runs at `sigma`: the short blur up to
    /// [`SHORT_BLUR_MAX_SIGMA`], the recursion above.
    fn blur(input: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f32> {
        let range = MEAN_BLUR_RANGE;
        match short_blur_weights(sigma) {
            Some(weights) => short_blur(input, width, height, -range, range, &weights),
            None => gaussian_blur(input, width, height, 1, &[-range], &[range], sigma),
        }
    }

    /// [`gaussian_blur`] of one channel in f64 ([`recursion_line_f64`]): the exact
    /// filter, to tell the short blur's rounding from the f32 recursion's.
    fn recursion_f64(input: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f64> {
        let d = Deriche::new(sigma);
        let mut temp = vec![0.0; width * height];
        for i in 0..width {
            let column: Vec<f64> = (0..height)
                .map(|j| f64::from(input[j * width + i]))
                .collect();
            for (j, v) in recursion_line_f64(&column, &d).into_iter().enumerate() {
                temp[j * width + i] = v;
            }
        }
        let mut out = vec![0.0; width * height];
        for j in 0..height {
            out[j * width..(j + 1) * width]
                .copy_from_slice(&recursion_line_f64(&temp[j * width..(j + 1) * width], &d));
        }
        out
    }

    /// A `width` × `height` image with hard edges: bright first and last rows and
    /// columns, a step down the middle and noise, values up to 5.
    fn edged_image(width: usize, height: usize, seed: u64) -> Vec<f32> {
        let mut seed = seed;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        (0..width * height)
            .map(|n| {
                let (x, y) = (n % width, n / width);
                let edge = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
                let step = if x > width / 2 { 0.5 } else { 0.0 };
                if edge {
                    4.0 + next()
                } else {
                    step + 0.1 * next()
                }
            })
            .collect()
    }

    /// The largest difference between two images.
    fn gap(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max)
    }

    /// A few f32 ulps at the images' largest values, 5.
    const ULPS_AT_5: f32 = 5.0 * 4.8e-7;

    #[test]
    fn the_short_blur_is_the_recursion_up_to_the_edges() {
        // Images with hard edges at their borders and inside, of several sizes, some
        // narrower than the radius: the short blur, every line clamped to its edge,
        // against the recursion, both in f32, and each against the recursion in f64.
        let range = MEAN_BLUR_RANGE;
        for sigma in [0.02, 0.1, 0.2, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75] {
            let weights = short_blur_weights(sigma).expect("σ up to 1.75");
            let (mut short_gap, mut short_exact, mut recursion_exact) = (0.0f32, 0.0f64, 0.0f64);
            for (width, height) in [(1, 1), (2, 3), (5, 4), (13, 9), (40, 3), (64, 40), (97, 61)] {
                let image = edged_image(width, height, 0x2545_f491_4f6c_dd1d);
                let recursive = gaussian_blur(&image, width, height, 1, &[-range], &[range], sigma);
                let short = short_blur(&image, width, height, -range, range, &weights);
                let exact = recursion_f64(&image, width, height, sigma);
                short_gap = short_gap.max(gap(&recursive, &short));
                for n in 0..width * height {
                    short_exact = short_exact.max((f64::from(short[n]) - exact[n]).abs());
                    recursion_exact =
                        recursion_exact.max((f64::from(recursive[n]) - exact[n]).abs());
                }
            }
            // Within a few f32 ulps of the recursion, and within one and a half times
            // the recursion's own distance from the exact filter, or 1.5e-6.
            assert!(short_gap < ULPS_AT_5, "σ {sigma}: {short_gap}");
            assert!(
                short_exact <= recursion_exact.max(1e-6) * 1.5,
                "σ {sigma}: {short_exact} against the recursion's {recursion_exact}"
            );
        }
    }

    #[test]
    fn the_short_blur_weights_follow_sigma() {
        // The radius where the weight left is below 1e-7, σ by σ.
        let radius = |sigma: f32| short_blur_weights(sigma).map(|w| w.len() - 1);
        let table = [
            (0.02, 0),
            (0.1, 1),
            (0.25, 2),
            (0.5, 5),
            (0.75, 8),
            (1.0, 11),
            (1.5, 16),
            (SHORT_BLUR_MAX_SIGMA, SHORT_BLUR_MAX_RADIUS),
        ];
        for (sigma, expected) in table {
            assert_eq!(radius(sigma), Some(expected), "σ {sigma}");
        }
        // Above the largest σ, none: the recursion runs.
        let above = f32::from_bits(SHORT_BLUR_MAX_SIGMA.to_bits() + 1);
        for sigma in [above, 2.0, 3.125, 12.5] {
            assert_eq!(radius(sigma), None, "σ {sigma}");
        }
        // Each one a positive weight falling away from the centre, of unit mass: a
        // constant stays constant.
        for step in 1..=175 {
            let sigma = 0.01 * step as f32;
            let w = short_blur_weights(sigma).unwrap();
            let mass = w[0] + 2.0 * w[1..].iter().sum::<f32>();
            assert!((mass - 1.0).abs() < 1e-6, "σ {sigma}: {mass}");
            assert!(
                w.windows(2).all(|pair| pair[1] < pair[0] && pair[1] > 0.0),
                "σ {sigma}: {w:?}"
            );
            if step > 1 {
                let shorter = short_blur_weights(sigma - 0.01).unwrap();
                assert!(shorter.len() <= w.len(), "σ {sigma}");
            }
        }
    }

    #[test]
    fn the_blur_hands_over_to_the_recursion_without_a_jump() {
        // At the largest σ the short blur takes, the short blur is the recursion; just
        // above it, where the recursion takes over, the output moves no more than
        // between neighbouring σ on either side.
        let (width, height) = (97, 61);
        let image = edged_image(width, height, 0x9e37_79b9_7f4a_7c15);
        let range = MEAN_BLUR_RANGE;
        let max = SHORT_BLUR_MAX_SIGMA;
        let recursion = gaussian_blur(&image, width, height, 1, &[-range], &[range], max);
        let at_max = blur(&image, width, height, max);
        assert!(
            gap(&at_max, &recursion) < ULPS_AT_5,
            "{}",
            gap(&at_max, &recursion)
        );
        let above = f32::from_bits(max.to_bits() + 1);
        let handed_over = blur(&image, width, height, above);
        assert!(
            gap(&at_max, &handed_over) < ULPS_AT_5,
            "{}",
            gap(&at_max, &handed_over)
        );

        // σ from 1.70 to 1.80 by 0.01, the largest the short blur takes in the middle.
        let sigmas: Vec<f32> = (0..=10)
            .map(|k| if k == 5 { max } else { 1.70 + 0.01 * k as f32 })
            .collect();
        let outputs: Vec<Vec<f32>> = sigmas
            .iter()
            .map(|&s| blur(&image, width, height, s))
            .collect();
        let steps: Vec<f32> = outputs
            .windows(2)
            .map(|pair| gap(&pair[0], &pair[1]))
            .collect();
        // The step from the short blur at 1.75 to the recursion at 1.76.
        let across = 5;
        assert!(short_blur_weights(sigmas[across]).is_some());
        assert!(short_blur_weights(sigmas[across + 1]).is_none());
        let neighbours = steps[across - 1].max(steps[across + 1]);
        assert!(
            steps[across] <= neighbours + ULPS_AT_5,
            "{steps:?} across {across}"
        );
    }

    #[test]
    fn the_coefficients_sum_to_one_at_dc() {
        // A constant line stays constant: the causal and anticausal halves of the
        // recursion's gain at frequency 0 add up to 1.
        for sigma in [0.2, 0.5, 1.0, 3.125, 20.0] {
            let d = Deriche::new(sigma);
            let gain = (d.a0 + d.a1 + d.a2 + d.a3) / (1.0 + d.b1 + d.b2);
            assert!((gain - 1.0).abs() < 1e-5, "σ {sigma}: {gain}");
            assert_eq!(
                d.coefp + d.coefn,
                (d.a0 + d.a1) / (1.0 + d.b1 + d.b2) + d.coefn
            );
        }
    }

    #[test]
    fn a_constant_image_stays_constant() {
        let (width, height) = (13, 9);
        let mut image = vec![0.75f32; width * height * 2];
        gaussian_mean_blur(&mut image, width, height, 2, 1.5);
        assert!(image.iter().all(|&v| (v - 0.75).abs() < 1e-5), "{image:?}");
    }

    #[test]
    fn an_impulse_spreads_symmetrically_with_unit_mass() {
        let (width, height) = (41, 41);
        let mut image = vec![0.0f32; width * height];
        image[20 * width + 20] = 1.0;
        gaussian_mean_blur(&mut image, width, height, 1, 2.0);
        let total: f32 = image.iter().sum();
        assert!((total - 1.0).abs() < 1e-4, "{total}");
        let at = |x: usize, y: usize| image[y * width + x];
        assert!((at(17, 20) - at(23, 20)).abs() < 1e-6);
        assert!((at(20, 17) - at(20, 23)).abs() < 1e-6);
        assert!((at(17, 20) - at(20, 17)).abs() < 1e-6);
        assert!(at(20, 20) > at(21, 20) && at(21, 20) > at(22, 20));
    }

    #[test]
    fn values_are_clamped_as_they_are_read() {
        // CLAMPF bounds what the recursion sees, darktable's guard against an
        // unbounded value.
        let mut image = vec![0.0f32; 5 * 5];
        image[12] = f32::MAX;
        gaussian_mean_blur(&mut image, 5, 5, 1, 1.0);
        assert!(image.iter().all(|v| v.is_finite() && *v <= MEAN_BLUR_RANGE));
        assert_eq!(clampf(f32::NAN, -1.0, 1.0), -1.0);
        assert_eq!(clampf(4.0, 3.0, 1.0), 1.0);
        assert_eq!(clampf(0.0, 3.0, 1.0), 3.0);
    }
}
