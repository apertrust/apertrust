// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2026  darktable developers (ported from src/common/eigf.h,
// src/common/fast_guided_filter.h, src/common/gaussian.c, src/common/luminance_mask.h and
// src/iop/toneequal.c)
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

//! darktable's luminance mask restated on the CPU, in f32 and darktable's order of
//! arithmetic: the estimators of `luminance_mask.h` and `compute_luminance_mask()`, the
//! references the kernel's whole-image passes are tested against
//! (`crates/golden/tests/toneequal.rs`), and of its readouts, the mask binned for
//! `mask_histogram` and the cursor's read of the mask for `mask_at`
//! (`crates/engine/src/pipeline/readouts/tests/`). Its
//! EIGF filter is `apertrust_color::eigf`, which the tone equalizer shares with Tones
//! (decision 65); nothing renders through them.

use apertrust_color::eigf::{MIN_FLOAT, fast_eigf_surface_blur};

use crate::{Estimator, Filter, Settings, radius};

/// darktable `CONTRAST_FULCRUM`, 2^-4.
const CONTRAST_FULCRUM: f32 = 0.0625;

/// darktable `luminance_mask()` for one pixel: an estimator of `luminance_mask.h` times
/// `exposure_boost`, its contrast compensated around `fulcrum` (`linear_contrast()`),
/// floored.
pub fn luminance(
    rgb: [f32; 3],
    method: Estimator,
    exposure_boost: f32,
    fulcrum: f32,
    contrast: f32,
) -> f32 {
    let [r, g, b] = rgb;
    let lum = match method {
        Estimator::Average => exposure_boost * (0.0 + r + g + b) / 3.0,
        Estimator::Lightness => exposure_boost * (r.max(g).max(b) + r.min(g).min(b)) / 2.0,
        Estimator::Value => exposure_boost * r.max(g).max(b),
        Estimator::Sum => exposure_boost * (0.0 + r.abs() + g.abs() + b.abs()),
        Estimator::EuclideanNorm => exposure_boost * (0.0 + r * r + g * g + b * b).sqrt(),
        Estimator::PowerNorm => {
            let (mut numerator, mut denominator) = (0.0f32, 0.0f32);
            for value in rgb.map(f32::abs) {
                let square = value * value;
                numerator += square * value;
                denominator += square;
            }
            exposure_boost * numerator / denominator
        }
        Estimator::GeometricMean => {
            exposure_boost * (1.0 * r.abs() * g.abs() * b.abs()).powf(1.0 / 3.0)
        }
    };
    ((lum - fulcrum) * contrast + fulcrum).max(MIN_FLOAT)
}

/// darktable `compute_luminance_mask()` for the ported filters, on an RGB image at full
/// resolution: no filter, EIGF or averaged EIGF. The radius is measured on `full`,
/// darktable's `piece->iwidth` and `iheight`: for a raw its readout before its crop.
pub fn compute_luminance_mask(
    pixels: &[[f32; 3]],
    width: usize,
    height: usize,
    full: [u32; 2],
    settings: &Settings,
) -> Vec<f32> {
    let exposure_boost = settings.exposure_boost.exp2();
    let (fulcrum, contrast) = match settings.details {
        Filter::Eigf => (CONTRAST_FULCRUM, settings.contrast_boost.exp2()),
        _ => (0.0, 1.0),
    };
    let mut mask: Vec<f32> = pixels
        .iter()
        .map(|&rgb| luminance(rgb, settings.method, exposure_boost, fulcrum, contrast))
        .collect();
    if matches!(settings.details, Filter::Eigf | Filter::AveragedEigf) {
        let sigma = radius(settings.blending, full) as f32;
        fast_eigf_surface_blur(
            &mut mask,
            width,
            height,
            sigma,
            1.0 / settings.feathering,
            settings.iterations.max(1) as u32,
            settings.details == Filter::AveragedEigf,
            settings.quantization,
        );
    }
    mask
}

/// darktable's `gauss_kernel`, the weights of [`get_luminance_from_buffer`]'s 3 × 3.
#[expect(
    clippy::excessive_precision,
    reason = "copied digit for digit from darktable"
)]
const GAUSS_KERNEL: [[f32; 3]; 3] = [
    [0.076555024, 0.124401914, 0.076555024],
    [0.124401914, 0.196172249, 0.124401914],
    [0.076555024, 0.124401914, 0.076555024],
];

/// darktable `get_luminance_from_buffer()`: the 3 × 3 Gaussian of `mask`, `width` ×
/// `height`, round `(x, y)`, the rows and columns past its edges clamped to them, added in
/// darktable's order; `None` off the mask, where darktable gives NaN. darktable's
/// unclamped path inside the edges reads the same pixels in the same order.
pub fn get_luminance_from_buffer(
    mask: &[f32],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
) -> Option<f32> {
    if x >= width || y >= height {
        return None;
    }
    let ys = [y.max(1) - 1, y, (y + 1).min(height - 1)];
    let xs = [x.max(1) - 1, x, (x + 1).min(width - 1)];
    let mut luminance = 0.0f32;
    for (row, weights) in ys.iter().zip(&GAUSS_KERNEL) {
        for (column, weight) in xs.iter().zip(weights) {
            luminance += mask[width * row + column] * weight;
        }
    }
    Some(luminance)
}
