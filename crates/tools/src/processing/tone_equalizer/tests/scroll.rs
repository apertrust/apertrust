// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2018-2026  darktable developers (ported from src/iop/toneequal.c)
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

//! Adjust on the photo's scroll (decision 139): the bands it writes against darktable's
//! `scrolled` and `set_new_params_interactive`, restated in f32 here, for a table of zones,
//! notches, step sizes, smoothings and bands; and a scroll no curve fits writing nothing.

use apertrust_color::tone_equalizer::{BAND_CENTRES, CURVE_CENTRES};
use apertrust_plugin::PlaceStats;

use super::*;
use crate::photo_modes::{OperationGesture, Stage, StepSize};

/// darktable's integration test 0131's bands, as its sliders show them.
const TEST_0131: [f32; 9] = [
    -1.283, -0.788, 0.445, 1.148, 1.321, 0.994, 0.211, -0.449, -0.755,
];

/// darktable `pseudo_solve()` (`src/iop/choleski.h`) restated in f32, in its source's
/// order, as `apertrust-op-toneequal`'s setup tests restate it: the lower triangles of AᵀA
/// and Aᵀy, the Cholesky factorisation, the descent and the ascent. `None` where it fails.
fn darktable_solve(sigma: f32, gains: [f32; 9]) -> Option<[f32; 8]> {
    let denominator = 2.0 * sigma * sigma;
    let a: [[f32; 8]; 9] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let d = BAND_CENTRES[i] - CURVE_CENTRES[j];
            (-d * d / denominator).exp()
        })
    });
    let mut ata = [[0.0f32; 8]; 8];
    let mut aty = [0.0f32; 8];
    for i in 0..8 {
        for j in 0..=i {
            ata[i][j] = a.iter().fold(0.0, |sum, row| sum + row[i] * row[j]);
        }
        aty[i] = (a.iter().zip(&gains)).fold(0.0, |sum, (row, &y)| sum + row[i] * y);
    }
    let mut l = [[0.0f32; 8]; 8];
    for i in 0..8 {
        for j in 0..=i {
            let sum = (l[i][..j].iter().zip(&l[j][..j])).fold(0.0, |sum, (a, b)| sum + a * b);
            if i == j {
                if ata[i][i] - sum <= 0.0 {
                    return None;
                }
                l[i][i] = (ata[i][i] - sum).sqrt();
            } else {
                l[i][j] = (ata[i][j] - sum) / l[j][j];
            }
        }
    }
    let mut z = [0.0f32; 8];
    for i in 0..8 {
        let sum = (l[i][..i].iter().zip(&z[..i])).fold(aty[i], |sum, (a, b)| sum - a * b);
        z[i] = sum / l[i][i];
    }
    let mut x = [0.0f32; 8];
    for i in (0..8).rev() {
        let sum = (i + 1..8).rev().fold(z[i], |sum, j| sum - l[j][i] * x[j]);
        x[i] = sum / l[i][i];
    }
    Some(x)
}

/// darktable's scroll on the photo in f32: `steps` events of `scrolled`, each one notch of
/// `step` EV through `set_new_params_interactive`, kept up to the first refused; `None`
/// where the first is.
fn darktable_scroll(
    bands: [f32; 9],
    exposure: f32,
    steps: i32,
    step: f32,
    sigma: f32,
) -> Option<[f32; 9]> {
    let offset = step * steps.signum() as f32;
    let mut raised = darktable_notch(bands, exposure, offset, sigma)?;
    for _ in 1..steps.unsigned_abs() {
        match darktable_notch(raised, exposure, offset, sigma) {
            Some(bands) => raised = bands,
            None => break,
        }
    }
    Some(raised)
}

/// One of darktable's `scrolled` events in f32: `set_new_params_interactive` at the zone
/// `exposure` with `blending_sigma` σ²/2, each band's gain times `exp2f` of the Gaussian
/// falloff times `offset`, the weights `pseudo_solve` fits to them, then each band's
/// `pixel_correction` at its centre, its `log2f`. `None` where the solve fails, the notch
/// refused.
fn darktable_notch(bands: [f32; 9], exposure: f32, offset: f32, sigma: f32) -> Option<[f32; 9]> {
    let blending = sigma * sigma / 2.0;
    let std = 2.0 * blending * blending;
    let gains: [f32; 9] = std::array::from_fn(|i| {
        let d = BAND_CENTRES[i] - exposure;
        bands[i].exp2() * ((-d * d / std).exp() * offset).exp2()
    });
    let factors = darktable_solve(sigma, gains)?;
    let denominator = 2.0 * sigma * sigma;
    Some(BAND_CENTRES.map(|centre| {
        let expo = centre.clamp(-8.0, 0.0);
        let result = (CURVE_CENTRES.iter().zip(&factors)).fold(0.0f32, |sum, (&c, &w)| {
            sum + (-(expo - c) * (expo - c) / denominator).exp() * w
        });
        result.clamp(0.25, 4.0).log2()
    }))
}

/// Every control at its defaults but the bands, `bands`, and Curve smoothing, `s`.
fn with(bands: [f32; 9], s: f32) -> Controls {
    let mut values = DEFINITION.defaults();
    for (band, value) in BANDS.into_iter().zip(bands) {
        values.set(band, ControlValue::Number(value));
    }
    values.set(CURVE_SMOOTHING, ControlValue::Number(s));
    values
}

/// What the tool writes for `steps` notches of `size` at a reading of `zone` EV.
fn scrolled(values: &Controls, zone: f32, steps: i32, size: StepSize) -> Option<Controls> {
    let gesture = OperationGesture::Scroll {
        reading: PlaceStats {
            mean: zone,
            min: zone,
            max: zone,
        },
        steps,
        size,
    };
    let stage = Stage {
        input: [8, 8],
        output: [8, 8],
    };
    let image = crate::testing::image();
    ToneEqualizer.gesture(ADJUST_ON_THE_PHOTO, &gesture, stage, values, &image)
}

#[test]
fn a_scroll_moves_the_bands_as_darktable_s_does() {
    // σ 0.63, 1, 1.19 and √2, the slider's low end to its default: where darktable's f32
    // solve and the f64 fit agree within 1e-3 EV a notch (`docs/ports/toneequal.md`,
    // Setup), each notch's fit starting from the last's.
    let smoothings = [-2.33, -1.0, -0.5, 0.0];
    let zones = [-9.0, -7.4, -4.0, -2.6, -0.3, 0.5];
    let notches = [
        (1, StepSize::Normal, 0.25),
        (-1, StepSize::Normal, 0.25),
        (3, StepSize::Normal, 0.25),
        (8, StepSize::Normal, 0.25),
        (1, StepSize::Coarse, 1.0),
        (-2, StepSize::Coarse, 1.0),
        (3, StepSize::Coarse, 1.0),
        (-1, StepSize::Fine, 0.1),
        (4, StepSize::Fine, 0.1),
    ];
    for bands in [[0.0; 9], TEST_0131] {
        for s in smoothings {
            let values = with(bands, s);
            let sigma = sigma(&values);
            for zone in zones {
                for (steps, size, step) in notches {
                    let case = format!("{bands:?}, s {s}, {zone} EV, {steps} × {size:?}");
                    let theirs = darktable_scroll(bands, zone, steps, step, sigma)
                        .unwrap_or_else(|| panic!("darktable refuses {case}"));
                    let ours = scrolled(&values, zone, steps, size)
                        .unwrap_or_else(|| panic!("refused {case}"));
                    for (band, theirs) in BANDS.into_iter().zip(theirs) {
                        let Some(ControlValue::Number(ours)) = ours.get(band) else {
                            panic!("{band} unwritten, {case}");
                        };
                        assert!(
                            (ours - theirs).abs() < 1e-3 * steps.unsigned_abs() as f32,
                            "{band}: {ours} against {theirs}, {case}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_scroll_no_curve_fits_writes_nothing() {
    // darktable's "the interpolation is unstable": a band that is not a number fits no
    // curve, nor does a smoothing that is not one.
    let mut values = with([0.0; 9], 0.0);
    values.set(BANDS[3], ControlValue::Number(f32::NAN));
    assert_eq!(scrolled(&values, -4.0, 1, StepSize::Normal), None);
    let values = with([0.0; 9], f32::NAN);
    assert_eq!(scrolled(&values, -4.0, 1, StepSize::Normal), None);
    // Nor do no notch, a reading that is not a number, or another mode's scroll.
    let values = with([0.0; 9], 0.0);
    assert_eq!(scrolled(&values, -4.0, 0, StepSize::Normal), None);
    assert_eq!(scrolled(&values, f32::NAN, 1, StepSize::Normal), None);
    let gesture = OperationGesture::Scroll {
        reading: PlaceStats {
            mean: -4.0,
            min: -4.0,
            max: -4.0,
        },
        steps: 1,
        size: StepSize::Normal,
    };
    let stage = Stage {
        input: [8, 8],
        output: [8, 8],
    };
    let image = crate::testing::image();
    assert_eq!(
        ToneEqualizer.gesture("another", &gesture, stage, &values, &image),
        None
    );
}
