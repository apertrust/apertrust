// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2026  darktable developers (ported from src/common/eigf.h,
// src/common/fast_guided_filter.h and src/common/gaussian.c)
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

//! darktable's EIGF filter (`src/common/eigf.h`, `fast_eigf_surface_blur()`) and the
//! helpers it uses restated on the CPU, in f32 and darktable's order of arithmetic, loop
//! by loop: the references the kernels' whole-image passes are tested against
//! (`crates/golden/tests/toneequal.rs`). They are the Rust side of `slang/eigf.slang`;
//! nothing renders through them.
//!
//! Shared by the tone equalizer's mask (`apertrust-op-toneequal`) and Tones' guide
//! (`apertrust-op-tones`, decision 131), the helper two operations share (decision 65),
//! its reference's too (`apertrust_op_tones::reference`). Tones runs it on linear Y
//! without quantisation, where the filter commutes with a gain above its floors,
//! `MIN_FLOAT` and its normaliser's 1e-6, so its guide follows Exposure.

use crate::gaussian::gaussian_blur;

/// darktable `MIN_FLOAT`, 2^-16: the mask's floor.
pub const MIN_FLOAT: f32 = 1.525_878_9e-5;

/// darktable `interpolate_bilinear()` on `ch` interleaved channels.
pub fn interpolate_bilinear(
    input: &[f32],
    width_in: usize,
    height_in: usize,
    width_out: usize,
    height_out: usize,
    ch: usize,
) -> Vec<f32> {
    let mut out = vec![0.0; width_out * height_out * ch];
    for i in 0..height_out {
        for j in 0..width_out {
            let x_in = (j as f32 / width_out as f32) * width_in as f32;
            let y_in = (i as f32 / height_out as f32) * height_in as f32;
            let x_prev = x_in.floor() as usize;
            let y_prev = y_in.floor() as usize;
            let x_next = (x_prev + 1).min(width_in - 1);
            let y_next = (y_prev + 1).min(height_in - 1);
            let x_prev = x_prev.min(width_in - 1);
            let y_prev = y_prev.min(height_in - 1);
            let at = |y: usize, x: usize, c: usize| input[(y * width_in + x) * ch + c];
            let dy_next = y_next as f32 - y_in;
            let dy_prev = 1.0 - dy_next;
            let dx_next = x_next as f32 - x_in;
            let dx_prev = 1.0 - dx_next;
            for c in 0..ch {
                out[(i * width_out + j) * ch + c] = dy_prev
                    * (at(y_next, x_prev, c) * dx_next + at(y_next, x_next, c) * dx_prev)
                    + dy_next * (at(y_prev, x_prev, c) * dx_next + at(y_prev, x_next, c) * dx_prev);
            }
        }
    }
    out
}

/// darktable `quantize()` with toneequal's range, 2^-14 to 4: a copy for a step of 0.
pub fn quantize(image: &[f32], sampling: f32) -> Vec<f32> {
    if sampling == 0.0 {
        return image.to_vec();
    }
    image
        .iter()
        .map(|&v| {
            // fast_clamp(), fmaxf(fminf(...)): the same for a mask, never NaN.
            (((v.log2() / sampling).floor() * sampling).exp2()).clamp(6.103_515_6e-5, 4.0)
        })
        .collect()
}

/// darktable `eigf_variance_analysis_no_mask()`: the guide's average and variance.
pub fn eigf_variance_analysis_no_mask(
    guide: &[f32],
    width: usize,
    height: usize,
    sigma: f32,
) -> Vec<f32> {
    let mut input = Vec::with_capacity(guide.len() * 2);
    let (mut min, mut max) = ([10_000_000.0f32; 2], [0.0f32; 2]);
    for &g in guide {
        let channels = [g, g * g];
        for k in 0..2 {
            min[k] = min[k].min(channels[k]);
            max[k] = max[k].max(channels[k]);
        }
        input.extend(channels);
    }
    let mut out = gaussian_blur(&input, width, height, 2, &min, &max, sigma);
    for pixel in out.as_chunks_mut::<2>().0 {
        let avg = pixel[0];
        pixel[1] -= avg * avg;
    }
    out
}

/// darktable `eigf_variance_analysis()`: the guide's average and variance, the mask's
/// average and their covariance.
pub fn eigf_variance_analysis(
    guide: &[f32],
    mask: &[f32],
    width: usize,
    height: usize,
    sigma: f32,
) -> Vec<f32> {
    let mut input = Vec::with_capacity(guide.len() * 4);
    let (mut min, mut max) = ([10_000_000.0f32; 4], [0.0f32; 4]);
    for (&g, &m) in guide.iter().zip(mask) {
        let channels = [g, g * g, m, m * g];
        for k in 0..4 {
            min[k] = min[k].min(channels[k]);
            max[k] = max[k].max(channels[k]);
        }
        input.extend(channels);
    }
    let mut out = gaussian_blur(&input, width, height, 4, &min, &max, sigma);
    for pixel in out.as_chunks_mut::<4>().0 {
        pixel[1] -= pixel[0] * pixel[0];
        pixel[3] -= pixel[0] * pixel[2];
    }
    out
}

/// The blend's last step: `DT_GF_BLENDING_LINEAR`, or `DT_GF_BLENDING_GEOMEAN`.
fn blend(image: f32, mapped: f32, geomean: bool) -> f32 {
    if geomean {
        (image * mapped.max(MIN_FLOAT)).sqrt()
    } else {
        mapped.max(MIN_FLOAT)
    }
}

/// darktable `eigf_blending_no_mask()`, in place.
pub fn eigf_blending_no_mask(image: &mut [f32], av: &[f32], feathering: f32, geomean: bool) {
    for (pixel, av) in image.iter_mut().zip(av.as_chunks::<2>().0) {
        let (avg_g, var_g) = (av[0], av[1]);
        let norm_g = (avg_g * *pixel).max(1e-6);
        let normalized_var_guide = var_g / norm_g;
        let a = normalized_var_guide / (normalized_var_guide + feathering);
        let b = avg_g - a * avg_g;
        *pixel = blend(*pixel, *pixel * a + b, geomean);
    }
}

/// darktable `eigf_blending()`, in place, `mask` the quantised guide.
pub fn eigf_blending(image: &mut [f32], mask: &[f32], av: &[f32], feathering: f32, geomean: bool) {
    for ((pixel, &m), av) in image.iter_mut().zip(mask).zip(av.as_chunks::<4>().0) {
        let (avg_g, var_g, avg_m, covar_mg) = (av[0], av[1], av[2], av[3]);
        let norm_g = (avg_g * *pixel).max(1e-6);
        let norm_m = (avg_m * m).max(1e-6);
        let normalized_var_guide = var_g / norm_g;
        let normalized_covar = covar_mg / (norm_g * norm_m).sqrt();
        let a = normalized_covar / (normalized_var_guide + feathering);
        let b = avg_m - a * avg_g;
        *pixel = blend(*pixel, *pixel * a + b, geomean);
    }
}

/// darktable `fast_eigf_surface_blur()` on a grey image in place, with toneequal's
/// quantiser range; the grid's sides at least 1, as the port makes them.
#[allow(clippy::too_many_arguments, reason = "darktable's signature")]
pub fn fast_eigf_surface_blur(
    image: &mut [f32],
    width: usize,
    height: usize,
    sigma: f32,
    feathering: f32,
    iterations: u32,
    geomean: bool,
    quantization: f32,
) {
    let scaling = sigma.clamp(1.0, 4.0);
    let ds_sigma = (sigma / scaling).max(1.0);
    let ds_height = ((height as f32 / scaling) as usize).max(1);
    let ds_width = ((width as f32 / scaling) as usize).max(1);
    for i in 0..iterations {
        let last = i + 1 == iterations;
        let geomean = last && geomean;
        let ds_image = interpolate_bilinear(image, width, height, ds_width, ds_height, 1);
        if quantization != 0.0 {
            let mask = quantize(image, quantization);
            let ds_mask = interpolate_bilinear(&mask, width, height, ds_width, ds_height, 1);
            let ds_av = eigf_variance_analysis(&ds_mask, &ds_image, ds_width, ds_height, ds_sigma);
            let av = interpolate_bilinear(&ds_av, ds_width, ds_height, width, height, 4);
            eigf_blending(image, &mask, &av, feathering, geomean);
        } else {
            let ds_av = eigf_variance_analysis_no_mask(&ds_image, ds_width, ds_height, ds_sigma);
            let av = interpolate_bilinear(&ds_av, ds_width, ds_height, width, height, 2);
            eigf_blending_no_mask(image, &av, feathering, geomean);
        }
    }
}

#[cfg(test)]
mod tests;
