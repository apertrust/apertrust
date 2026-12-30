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

/// The longest FIR [`fir_weights`] gives: a radius of at most this many pixels, its
/// weights fitting the colour equalizer's twenty spare uniforms (experiment, #702).
pub const FIR_MAX_RADIUS: usize = 19;

/// The tail weight below which [`fir_weights`] cuts the recursion's impulse response:
/// below f32's precision for a value near 1.
pub const FIR_TAIL: f64 = 1.0e-7;

/// The recursion's own impulse response, one side, cut where the weight left beyond it
/// on both sides is below [`FIR_TAIL`]: `w[0]` the centre, `w[k]` at ±k, each the mean of
/// the two sides (which differ by about 1e-8, `a2` and `a3` rounded apart from `a0` and
/// `a1`). Not a sampled Gaussian: the recursion run on an impulse, in f64 on darktable's
/// f32 coefficients ([`recursion_line_f64`]), so an FIR of these
/// weights with each line clamped to its edge pixel is darktable's blur, which starts
/// each line as if its edge pixel repeated for ever. `None` when the radius would pass
/// [`FIR_MAX_RADIUS`].
pub fn fir_weights(sigma: f32) -> Option<Vec<f32>> {
    // A line of zeros with an impulse in the middle: the edges are zero, so the
    // recursion's start at each edge adds nothing, and the response is the infinite
    // line's.
    const HALF: usize = 64;
    let mut line = vec![0.0f64; 2 * HALF + 1];
    line[HALF] = 1.0;
    let response = recursion_line_f64(&line, &Deriche::new(sigma));
    let side: Vec<f64> = (0..=HALF)
        .map(|k| 0.5 * (response[HALF + k] + response[HALF - k]))
        .collect();
    let tail = |radius: usize| 2.0 * side[radius + 1..].iter().map(|w| w.abs()).sum::<f64>();
    let radius = (0..HALF).find(|&radius| tail(radius) < FIR_TAIL)?;
    (radius <= FIR_MAX_RADIUS).then(|| side[..=radius].iter().map(|&w| w as f32).collect())
}

/// [`gaussian_blur`]'s recursion along one line, in f64 on darktable's f32 coefficients
/// `d`: the filter darktable means, without f32's rounding of its sums.
pub fn recursion_line_f64(x: &[f64], d: &Deriche) -> Vec<f64> {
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

/// [`gaussian_blur`] as an FIR of [`fir_weights`]: down each column, then along each row
/// of the result, every read clamped to the line's edge and each value to `min` and
/// `max`, as the kernels' FIR passes do. The experiment's CPU check of the edges (#702).
pub fn fir_blur(
    input: &[f32],
    width: usize,
    height: usize,
    ch: usize,
    min: &[f32],
    max: &[f32],
    weights: &[f32],
) -> Vec<f32> {
    assert_eq!(input.len(), width * height * ch, "a {width}×{height} image");
    let line = |read: &dyn Fn(usize) -> f32, n: usize, len: usize, k: usize| {
        let at = |m: isize| {
            let m = m.clamp(0, len as isize - 1) as usize;
            clampf(read(m), min[k], max[k])
        };
        // The tails first, the smallest weights, then the centre.
        let mut sum = 0.0f32;
        for (r, &w) in weights.iter().enumerate().skip(1).rev() {
            sum += w * (at(n as isize - r as isize) + at(n as isize + r as isize));
        }
        sum + weights[0] * at(n as isize)
    };
    let mut temp = vec![0.0f32; input.len()];
    for j in 0..height {
        for i in 0..width {
            for k in 0..ch {
                temp[(j * width + i) * ch + k] =
                    line(&|m| input[(m * width + i) * ch + k], j, height, k);
            }
        }
    }
    let mut out = vec![0.0f32; input.len()];
    for j in 0..height {
        for i in 0..width {
            for k in 0..ch {
                out[(j * width + i) * ch + k] =
                    line(&|m| temp[(j * width + m) * ch + k], i, width, k);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`gaussian_blur`] of one channel in f64 ([`recursion_line_f64`]): the exact
    /// filter, to tell the FIR's rounding from the f32 recursion's.
    fn recursion_f64(input: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f64> {
        let d = Deriche::new(sigma);
        let line = |x: &[f64]| recursion_line_f64(x, &d);
        let mut temp = vec![0.0; width * height];
        for i in 0..width {
            let column: Vec<f64> = (0..height)
                .map(|j| f64::from(input[j * width + i]))
                .collect();
            for (j, v) in line(&column).into_iter().enumerate() {
                temp[j * width + i] = v;
            }
        }
        let mut out = vec![0.0; width * height];
        for j in 0..height {
            out[j * width..(j + 1) * width]
                .copy_from_slice(&line(&temp[j * width..(j + 1) * width]));
        }
        out
    }

    #[test]
    fn the_fir_is_the_recursion_up_to_the_edges() {
        // An image with hard edges at its borders and inside, several sizes, some
        // narrower than the radius: the FIR of the recursion's impulse response, every
        // line clamped to its edge, against the recursion itself, both in f32, and each
        // against the recursion in f64. Values up to 5; the bound is relative to that.
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let max = [MEAN_BLUR_RANGE];
        let min = [-MEAN_BLUR_RANGE];
        for sigma in [0.02, 0.1, 0.2, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5] {
            let weights = fir_weights(sigma).expect("σ ≤ 1.5 fits");
            let (mut fir_gap, mut fir_exact, mut recursion_exact, mut border_gap) =
                (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for (width, height) in [(1, 1), (2, 3), (5, 4), (13, 9), (64, 40), (97, 61)] {
                let image: Vec<f32> = (0..width * height)
                    .map(|n| {
                        let (x, y) = (n % width, n / width);
                        // Bright first and last columns and rows, noise, and a step.
                        let edge = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
                        let step = if x > width / 2 { 0.5 } else { 0.0 };
                        if edge {
                            4.0 + next()
                        } else {
                            step + 0.1 * next()
                        }
                    })
                    .collect();
                let recursive = gaussian_blur(&image, width, height, 1, &min, &max, sigma);
                let fir = fir_blur(&image, width, height, 1, &min, &max, &weights);
                let exact = recursion_f64(&image, width, height, sigma);
                for n in 0..width * height {
                    let (x, y) = (n % width, n / width);
                    let (a, b, e) = (f64::from(recursive[n]), f64::from(fir[n]), exact[n]);
                    fir_gap = fir_gap.max((a - b).abs());
                    fir_exact = fir_exact.max((b - e).abs());
                    recursion_exact = recursion_exact.max((a - e).abs());
                    let near = 12;
                    if x < near || y < near || x + near >= width || y + near >= height {
                        border_gap = border_gap.max((a - b).abs());
                    }
                }
            }
            eprintln!(
                "σ {sigma}: radius {}, FIR − recursion {fir_gap:.1e} (within 12 px of a border \
                 {border_gap:.1e}), FIR − exact {fir_exact:.1e}, recursion − exact \
                 {recursion_exact:.1e}",
                weights.len() - 1
            );
            // Within a few f32 ulps at 5, and no further from the exact filter than the
            // recursion's own rounding allows.
            assert!(fir_gap < 5.0 * 4.8e-7, "σ {sigma}: {fir_gap}");
            assert!(
                fir_exact <= recursion_exact.max(1e-6) * 1.5,
                "σ {sigma}: {fir_exact}"
            );
        }
    }

    #[test]
    fn the_fir_radius_grows_with_sigma() {
        let radius = |sigma: f32| fir_weights(sigma).map(|w| w.len() - 1);
        for sigma in [
            0.02f32, 0.05, 0.1, 0.2, 0.25, 0.3, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75,
        ] {
            let w = fir_weights(sigma);
            let sum = w.as_ref().map(|w| w[0] + 2.0 * w[1..].iter().sum::<f32>());
            eprintln!("σ {sigma}: radius {:?}, sum {sum:?}", radius(sigma));
        }
        assert_eq!(radius(0.02), Some(0));
        assert!(radius(1.0).is_some_and(|r| r <= FIR_MAX_RADIUS));
        assert_eq!(radius(3.125), None);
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
