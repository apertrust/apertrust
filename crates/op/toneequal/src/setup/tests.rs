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

use super::*;

fn per_pixel(bands: [f32; 9], smoothing: f32) -> Settings {
    Settings {
        bands,
        smoothing,
        details: Filter::None,
        ..Settings::defaults()
    }
}

/// The per-pixel path's geometry: the curve does not depend on the image.
const WHOLE: Geometry = Geometry {
    full: [1, 1],
    scale: 1.0,
    whole: [1, 1],
    input: [1, 1],
    corner: [0, 0],
};

/// The curve darktable fits through `bands`, in EV, at mask `exposure`.
fn curve_ev(prepared: &Prepared, exposure: f64) -> f64 {
    prepared.correction(exposure).log2()
}

/// Test 0131's bands, the golden cases' `toneequal-max`, `-geomean` and
/// `-smoothing`.
const TEST_0131: [f32; 9] = [
    -1.283, -0.788, 0.445, 1.148, 1.321, 0.994, 0.211, -0.449, -0.755,
];

/// darktable `pseudo_solve()` (`src/iop/choleski.h`) restated in f32, in its source's
/// order: the lower triangles of AᵀA and Aᵀy as sequential sums, then
/// `_choleski_decompose` (each sum of `L·L` from 0, subtracted from `A` once; failing
/// on a first pivot of 0 or less, a negative pivot or a zero divisor), the descent and
/// the ascent, which walks `j` downwards. darktable's fast-math build may fuse or
/// reorder these sums (`docs/ports/toneequal.md`, Precision). `None` where it fails.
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
            let mut sum = 0.0f32;
            for row in &a {
                sum += row[i] * row[j];
            }
            ata[i][j] = sum;
        }
        let mut sum = 0.0f32;
        for (row, &y) in a.iter().zip(&gains) {
            sum += row[i] * y;
        }
        aty[i] = sum;
    }
    if ata[0][0] <= 0.0 {
        return None;
    }
    let mut l = [[0.0f32; 8]; 8];
    for i in 0..8 {
        for j in 0..=i {
            let mut sum = 0.0f32;
            for (lik, ljk) in l[i][..j].iter().zip(&l[j][..j]) {
                sum += lik * ljk;
            }
            if i == j {
                if ata[i][i] - sum < 0.0 {
                    return None;
                }
                l[i][i] = (ata[i][i] - sum).sqrt();
            } else {
                if l[j][j] == 0.0 {
                    return None;
                }
                l[i][j] = (ata[i][j] - sum) / l[j][j];
            }
        }
    }
    // _triangular_descent: L z = Aᵀy.
    let mut z = [0.0f32; 8];
    for i in 0..8 {
        let mut sum = aty[i];
        for (lij, zj) in l[i][..i].iter().zip(&z[..i]) {
            sum -= lij * zj;
        }
        if l[i][i] == 0.0 {
            return None;
        }
        z[i] = sum / l[i][i];
    }
    // _triangular_ascent: Lᵀ x = z, j from the last down.
    let mut x = [0.0f32; 8];
    for i in (0..8).rev() {
        let mut sum = z[i];
        for j in (i + 1..8).rev() {
            sum -= l[j][i] * x[j];
        }
        if l[i][i] == 0.0 {
            return None;
        }
        x[i] = sum / l[i][i];
    }
    Some(x)
}

fn darktable_curve_ev(sigma: f32, weights: [f32; 8], exposure: f32) -> f32 {
    let denominator = 2.0 * sigma * sigma;
    let mut result = 0.0f32;
    for (&centre, &w) in CURVE_CENTRES.iter().zip(&weights) {
        let d = exposure - centre;
        result += (-d * d / denominator).exp() * w;
    }
    result.clamp(0.25, 4.0).log2()
}

/// The lowest and highest correction over the curve's range, every 0.01 EV.
fn ripple(prepared: &Prepared) -> (f64, f64) {
    (0..=800)
        .map(|k| prepared.correction(-8.0 + f64::from(k) / 100.0))
        .fold((f64::MAX, f64::MIN), |(lo, hi), c| (lo.min(c), hi.max(c)))
}

#[test]
fn zero_bands_ripple_as_darktables() {
    // darktable's curve, not an identity (decision 22): the fit of eight Gaussians
    // to nine ones ripples, at σ = √2 from 0.9907 to 1.0177, and over the smoothing
    // range, every 0.01, from 0.9708 (σ 0.80) to 1.0661 (σ 0.72)
    // (docs/ports/toneequal.md, Setup).
    let zero = |smoothing| ripple(&prepare(&per_pixel([0.0; 9], smoothing), &WHOLE).unwrap());
    let (low, high) = zero(std::f32::consts::SQRT_2);
    assert!((low - 0.9907).abs() < 2e-4, "{low}");
    assert!((high - 1.0177).abs() < 2e-4, "{high}");
    let (low, high) = (0..190)
        .map(|k| zero(SMOOTHING_MIN + k as f32 / 100.0))
        .fold((f64::MAX, f64::MIN), |(lo, hi), (l, h)| {
            (lo.min(l), hi.max(h))
        });
    assert!((low - 0.9708).abs() < 2e-4, "{low}");
    assert!((high - 1.0661).abs() < 2e-4, "{high}");
}

#[test]
fn a_uniform_offset_scales_the_ripple() {
    // The fit is linear in the gains, so k EV on every band is the zero bands'
    // curve times 2^k, up to the clamp: at most 1.8e-7 apart, from the weights'
    // rounding to f32.
    for smoothing in [1.0, std::f32::consts::SQRT_2, 2.0] {
        let zero = prepare(&per_pixel([0.0; 9], smoothing), &WHOLE).unwrap();
        for k in [-2.0f32, -0.5, 1.0, 2.0] {
            let prepared = prepare(&per_pixel([k; 9], smoothing), &WHOLE).unwrap();
            for step in 0..=80 {
                let exposure = -8.0 + f64::from(step) / 10.0;
                let correction = prepared.correction(exposure);
                let expected = (f64::from(k).exp2() * zero.correction(exposure)).clamp(0.25, 4.0);
                assert!(
                    (correction / expected - 1.0).abs() < 1e-6,
                    "{k} EV at σ {smoothing}, {exposure} EV: {correction} against {expected}"
                );
            }
        }
    }
}

#[test]
fn the_fit_matches_darktables_where_darktable_is_reproducible() {
    // Up to σ = 1.5 darktable's f32 solve and an f64 one agree within 1e-3 EV
    // (docs/ports/toneequal.md, Setup): 8e-4 EV at √2, 3e-5 at 1.2. Zero bands
    // too, whose ripple is then darktable's within 2e-5 EV (measured 4.6e-6 at 1.2,
    // 1.6e-5 at √2).
    for bands in [TEST_0131, [0.0; 9]] {
        let zero = bands == [0.0; 9];
        for (smoothing, tolerance) in [(1.2f32, 1e-4), (std::f32::consts::SQRT_2, 1e-3)] {
            let tolerance = if zero { 2e-5 } else { tolerance };
            let prepared = prepare(&per_pixel(bands, smoothing), &WHOLE).unwrap();
            let gains = bands.map(f32::exp2);
            let theirs = darktable_solve(smoothing, gains).expect("darktable's solve succeeds");
            for step in 0..=800 {
                let exposure = -8.0 + step as f32 / 100.0;
                let ours = curve_ev(&prepared, f64::from(exposure));
                let gap = (ours - f64::from(darktable_curve_ev(smoothing, theirs, exposure))).abs();
                assert!(
                    gap < tolerance,
                    "{bands:?}, σ {smoothing}, {exposure} EV: {gap}"
                );
            }
        }
    }
}

#[test]
fn the_smoothing_range_is_darktable_s_slider_s() {
    // σ at the slider's ends, -2.33 and 1.67, as `powf(M_SQRT2_F, 1.0f + s)` in f32,
    // correctly rounded from f64.
    let sigma = |s: f32| f64::from(std::f32::consts::SQRT_2).powf(f64::from(1.0 + s)) as f32;
    assert_eq!(SMOOTHING_MIN, sigma(-2.33));
    assert_eq!(SMOOTHING_MAX, sigma(1.67));
}

#[test]
fn the_fit_holds_over_the_whole_smoothing_range() {
    // Where darktable's f32 solve fails, from about 1.98, the f64 one still fits:
    // its weights reproduce the gains the bands' least squares allow, and the
    // residual is as small as at the default smoothing.
    for smoothing in [SMOOTHING_MIN, 1.0, 2.0, 2.2, SMOOTHING_MAX] {
        let sigma = f64::from(smoothing);
        let gains = TEST_0131.map(|ev| f64::from(ev).exp2());
        let x = fit(sigma, &gains).unwrap();
        let a = tone_equalizer::interpolation_matrix(sigma);
        // The normal equations hold: Aᵀ(Ax - y) = 0.
        let residual: [f64; 9] =
            std::array::from_fn(|i| (0..8).map(|j| a[i][j] * x[j]).sum::<f64>() - gains[i]);
        for normal in (0..8).map(|j| (0..9).map(|i| a[i][j] * residual[i]).sum::<f64>()) {
            assert!(normal.abs() < 1e-9, "σ {smoothing}: {normal}");
        }
    }
}

#[test]
fn the_curve_follows_smooth_bands() {
    // A Gaussian bump of +1 EV with a standard deviation of 1 EV is followed within
    // 0.05 EV at every node (docs/ports/toneequal.md, Setup).
    let bands: [f32; 9] = std::array::from_fn(|i| {
        let d = BAND_CENTRES[i] + 4.0;
        (-d * d / 2.0).exp()
    });
    let prepared = prepare(&per_pixel(bands, std::f32::consts::SQRT_2), &WHOLE).unwrap();
    for (i, &centre) in BAND_CENTRES.iter().enumerate() {
        let ev = curve_ev(&prepared, f64::from(centre));
        assert!((ev - f64::from(bands[i])).abs() < 0.05, "{centre} EV: {ev}");
    }
}

#[test]
fn directions_are_the_weights_derivatives() {
    // Against central differences of the fit, along each default direction.
    let settings = per_pixel(TEST_0131, std::f32::consts::SQRT_2);
    let prepared = prepare(&settings, &WHOLE).unwrap();
    let h = 1e-3f64;
    for (k, direction) in DEFAULT_DIRECTIONS.iter().enumerate() {
        let moved = |delta: f64| {
            let gains: [f64; 9] = std::array::from_fn(|i| {
                (f64::from(settings.bands[i]) + delta * f64::from(direction[i])).exp2()
            });
            fit(f64::from(settings.smoothing), &gains).unwrap()
        };
        let (plus, minus) = (moved(h), moved(-h));
        for j in 0..8 {
            let numeric = (plus[j] - minus[j]) / (2.0 * h);
            let analytic = f64::from(prepared.directions[k][j]);
            assert!(
                (numeric - analytic).abs() < 1e-5 * analytic.abs().max(1.0),
                "direction {k}, weight {j}: {numeric} against {analytic}"
            );
        }
    }
}

/// The curve's uniforms as the setup gave them before the curve moved to
/// `apertrust-color` (decision 65), measured on the M4: for each case its bands and
/// smoothing, its eight weights and `1 / 2σ²`, and the weights' derivatives along the
/// four default directions, as f32 bits.
#[allow(clippy::type_complexity, reason = "one recorded case a tuple")]
const BEFORE: [([f32; 9], f32, [u32; 9], [[u32; 8]; 4]); 4] = [
    (
        [0.0; 9],
        std::f32::consts::SQRT_2,
        [
            1066019424, 3202452325, 1062765668, 1041154187, 1041154170, 1062765670, 3202452321,
            1066019424, 1048576001,
        ],
        [
            [
                1078411078, 3238341602, 1095973081, 3244813738, 1095502744, 3239451140, 1085292610,
                3221434198,
            ],
            [
                3214050509, 1076063480, 3225346833, 1069531139, 1069531169, 3225346843, 1076063483,
                3214050511,
            ],
            [
                3221434202, 1085292615, 3239451143, 1095502745, 3244813737, 1095973077, 3238341597,
                1078411071,
            ],
            [
                3203999143, 1068211790, 3222837717, 1079992429, 3230687506, 1084580830, 3231540830,
                1078183784,
            ],
        ],
    ),
    (
        TEST_0131,
        1.2,
        [
            1059235964, 3207849381, 1067712991, 1060054588, 1070520019, 1013422577, 1045576028,
            1054665948, 1051838236,
        ],
        [
            [
                1067325331, 3226508884, 1085304132, 3232952038, 1083400060, 3226772544, 1073875219,
                3210352524,
            ],
            [
                3214898512, 1076302819, 3226147602, 1072552355, 1072552386, 3226147611, 1076302823,
                3214898514,
            ],
            [
                3208212516, 1071456692, 3224686015, 1081777513, 3231196267, 1083572952, 3224461823,
                1065774056,
            ],
            [
                3183944546, 1047601662, 3200992752, 1058383678, 3209537416, 1065696989, 3214615441,
                1065531908,
            ],
        ],
    ),
    (
        [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0],
        SMOOTHING_MAX,
        [
            3230513151, 1103048345, 3262279194, 1120616519, 3270717499, 1121245112, 3262926061,
            1101546888, 1033954770,
        ],
        [
            [
                1141382773, 3305957981, 1167270473, 3318276046, 1170333104, 3313793839, 1156438370,
                3285762901,
            ],
            [
                3265929165, 1132906040, 3283335615, 1126970129, 1126970166, 3283335626, 1132906043,
                3265929167,
            ],
            [
                3294151515, 1164826984, 3322182449, 1178721713, 3326664653, 1175659080, 3314346586,
                1149771378,
            ],
            [
                3273691990, 1144394114, 3302163952, 1159853856, 3308372740, 1158380513, 3297832566,
                1134159150,
            ],
        ],
    ),
    (
        [2.0, -2.0, 2.0, -2.0, 2.0, -2.0, 2.0, -2.0, 2.0],
        SMOOTHING_MIN,
        [
            1082149250, 3209396946, 1078980181, 1063710817, 1063710856, 1078980173, 3209396921,
            1082149249, 1067509200,
        ],
        [
            [
                1023635075, 3198197976, 1078357889, 3218011532, 1062430171, 3200621842, 1042388797,
                3177085061,
            ],
            [
                3185772034, 1050945482, 3208938017, 1068805844, 1068805861, 3208938034, 1050945495,
                3185772051,
            ],
            [
                3177085061, 1042388797, 3200621842, 1062430172, 3218011533, 1078357888, 3198197954,
                1023635019,
            ],
            [
                3150055114, 1015869107, 3173801094, 1035499265, 3191168453, 1052288149, 3211076222,
                1077695968,
            ],
        ],
    ),
];

#[test]
fn the_curve_is_the_setup_s_from_before_it_moved() {
    // Exact on the M4; elsewhere within an f32 step, should another platform's f64
    // exp round a last bit otherwise.
    let step = |ours: f32, theirs: u32| (i64::from(ours.to_bits()) - i64::from(theirs)).abs();
    for (bands, smoothing, curve, directions) in BEFORE {
        let prepared = prepare(&per_pixel(bands, smoothing), &WHOLE).unwrap();
        let ours = prepared
            .weights
            .into_iter()
            .chain([prepared.inverse_denominator]);
        for (i, (ours, theirs)) in ours.zip(curve).enumerate() {
            assert!(step(ours, theirs) <= 1, "σ {smoothing}, {i}: {ours}");
        }
        for (k, (ours, theirs)) in prepared.directions.iter().zip(directions).enumerate() {
            for (j, (&ours, theirs)) in ours.iter().zip(theirs).enumerate() {
                assert!(step(ours, theirs) <= 1, "σ {smoothing}, {k}, {j}: {ours}");
            }
        }
    }
}

#[test]
fn the_guided_filters_are_not_ported() {
    for details in [Filter::AveragedGuided, Filter::Guided] {
        let settings = Settings {
            details,
            ..Settings::defaults()
        };
        assert!(prepare(&settings, &WHOLE).is_err(), "{details:?}");
    }
    for details in [Filter::None, Filter::AveragedEigf, Filter::Eigf] {
        let settings = Settings {
            details,
            ..Settings::defaults()
        };
        assert!(prepare(&settings, &WHOLE).is_ok(), "{details:?}");
    }
}

/// The golden image, `mire1.cr2`: its readout, which darktable's radius is measured
/// on, and the developed image the operation gets.
const MIRE: Geometry = Geometry {
    full: [3944, 2622],
    scale: 1.0,
    whole: [3908, 2602],
    input: [3908, 2602],
    corner: [0, 0],
};

#[test]
fn the_grid_is_darktables_at_full_resolution() {
    // Blending 5%, 3% and 8% as the tests store them (docs/ports/toneequal.md, Setup
    // and Test plan), of the readout's 3944: radii 98, 58 and 157, so a downscaling
    // of 4, a grid of 977 × 650 and σ 24.5, 14.5 and 39.25 on it; 2%, the iterations
    // case's, 38 and 9.5.
    for (blending, radius_px, grid_sigma) in [
        (5.0, 98, 24.5),
        (2.9999998, 58, 14.5),
        (7.999999, 157, 39.25),
        (2.0, 38, 9.5),
    ] {
        assert_eq!(radius(blending, MIRE.full), radius_px, "{blending}");
        let settings = Settings {
            blending,
            ..Settings::defaults()
        };
        let grid = prepare(&settings, &MIRE).unwrap().mask.grid.unwrap();
        assert_eq!(grid.sigma, radius_px as f32);
        assert_eq!(grid.size, [977, 650], "{blending}");
        assert_eq!(grid.grid_sigma, grid_sigma, "{blending}");
    }
}

#[test]
fn the_radius_scales_unrounded_and_small_radii_downscale_less() {
    let settings = Settings::defaults();
    // At an eighth, σ 98 / 8 = 12.25: still a downscaling of 4, from the image at
    // that scale.
    let eighth = Geometry {
        scale: 0.125,
        whole: [489, 325],
        input: [489, 325],
        ..MIRE
    };
    let grid = prepare(&settings, &eighth).unwrap().mask.grid.unwrap();
    assert_eq!(grid.sigma, 12.25);
    assert_eq!(grid.size, [122, 81]);
    assert_eq!(grid.grid_sigma, 12.25 / 4.0);
    // A radius of 2 downscales by 2; below 1, not at all, with σ 1 on the grid.
    for (blending, scaling, grid_sigma) in [(0.13, 2.0, 1.0), (0.02, 1.0, 1.0)] {
        let settings = Settings {
            blending,
            ..Settings::defaults()
        };
        let grid = prepare(&settings, &MIRE).unwrap().mask.grid.unwrap();
        let expected = [3908, 2602].map(|side: u32| (side as f32 / scaling) as u32);
        assert_eq!(grid.size, expected, "{blending}");
        assert_eq!(grid.grid_sigma, grid_sigma, "{blending}");
    }
}

#[test]
fn deriche_coefficients_are_darktables() {
    // _compute_gauss_params() restated in f64 for σ 24.25: f32 rounding apart.
    let sigma = 24.25f64;
    let alpha = 1.695 / sigma;
    let (ema, ema2) = ((-alpha).exp(), (-2.0 * alpha).exp());
    let k = (1.0 - ema) * (1.0 - ema) / (1.0 + 2.0 * alpha * ema - ema2);
    let d = Deriche::new(sigma as f32);
    for (ours, theirs) in [
        (d.a0, k),
        (d.a1, k * (alpha - 1.0) * ema),
        (d.a2, k * (alpha + 1.0) * ema),
        (d.a3, -k * ema2),
        (d.b1, -2.0 * ema),
        (d.b2, ema2),
    ] {
        assert!((f64::from(ours) - theirs).abs() < 1e-6, "{ours} {theirs}");
    }
    // Order 0 preserves a constant: (a0 + a1 + a2 + a3) / (1 + b1 + b2) = 1.
    let gain = (d.a0 + d.a1 + d.a2 + d.a3) / (1.0 + d.b1 + d.b2);
    assert!((gain - 1.0).abs() < 1e-4, "{gain}");
}

#[test]
fn eigf_takes_one_run_of_whole_image_passes_before_main() {
    // Only the first pass reads the input, whatever the iterations: one run, and two
    // rounds of an export's tiles (decision 15).
    for (iterations, quantization) in [(1, 0.0), (1, 0.5), (5, 0.0), (3, 1.0)] {
        let settings = Settings {
            iterations,
            quantization,
            ..Settings::defaults()
        };
        let prepared = prepare(&settings, &MIRE).unwrap();
        let passes = prepared.passes();
        let n = iterations as usize;
        assert_eq!(passes.len(), 6 * n + usize::from(n > 1), "{iterations}");
        let (main, whole) = passes.split_last().unwrap();
        assert_eq!(main.entry_point, "main");
        assert_eq!(main.kind, PassKind::PerPixel);
        assert!(whole.iter().all(|pass| pass.kind == PassKind::Reduction));
        let reads_input = |pass: &Pass| pass.bindings.iter().any(|b| b.resource == Resource::Input);
        assert!(reads_input(&whole[0]));
        assert!(!whole[1..].iter().any(reads_input), "{iterations}");
        // The whole-image passes' uniforms hold no band weight.
        for pass in whole {
            assert_eq!(pass.params, prepared.whole_image_params());
            assert!(pass.params[..CURVE_SIZE].iter().all(|&b| b == 0));
        }
        assert_eq!(main.params, prepared.params());
        let scratch = prepared.scratch();
        assert_eq!(scratch.len(), SCRATCH);
        let used = |index: usize| scratch[index].bytes > UNUSED;
        assert_eq!(used(COLUMNS_MASK), quantization != 0.0);
        assert_eq!(used(STATISTICS_MASK), quantization != 0.0);
        assert_eq!(used(MASK), iterations > 1);
        assert_eq!(scratch[SAMPLES].bytes, 977 * 650 * 8);
    }
}

#[test]
fn a_band_change_leaves_the_whole_image_passes_unchanged() {
    // So a band drag, the tool's sliders, is main alone (decision 15).
    let settings = Settings::defaults();
    let moved = Settings {
        bands: TEST_0131,
        smoothing: 1.2,
        ..Settings::defaults()
    };
    let (before, after) = (
        prepare(&settings, &MIRE).unwrap(),
        prepare(&moved, &MIRE).unwrap(),
    );
    let (before, after) = (before.passes(), after.passes());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a.kind == PassKind::Reduction, a.params == b.params);
    }
}

#[test]
fn without_a_filter_main_alone_binds_unused_scratch() {
    let prepared = prepare(&per_pixel(TEST_0131, 1.2), &WHOLE).unwrap();
    let passes = prepared.passes();
    assert_eq!(passes.len(), 1);
    assert_eq!(passes[0].entry_point, "main");
    assert!(prepared.scratch().iter().all(|s| s.bytes == UNUSED));
}

#[test]
fn layout_matches_the_kernel() {
    let mut settings = Settings {
        bands: TEST_0131,
        smoothing: 1.2,
        exposure_boost: 0.5,
        contrast_boost: 1.0,
        feathering: 4.0,
        quantization: 0.5,
        method: Estimator::GeometricMean,
        ..Settings::defaults()
    };
    settings.iterations = 3;
    let prepared = prepare(&settings, &MIRE).unwrap();
    let params = prepared.params();
    assert_eq!(params.len(), PARAMS_SIZE);
    let word = |i: usize| u32::from_le_bytes(params[4 * i..4 * i + 4].try_into().unwrap());
    let float = |i: usize| f32::from_bits(word(i));
    assert_eq!(float(0), prepared.weights[0]);
    assert_eq!(float(7), prepared.weights[7]);
    assert_eq!(float(8), prepared.directions[0][0]);
    assert_eq!(float(39), prepared.directions[3][7]);
    assert_eq!(float(40), 1.0 / (2.0 * 1.2 * 1.2));
    assert_eq!([word(41), word(42), word(43)], [0; 3]);
    // MaskParams.
    let m = CURVE_SIZE / 4;
    assert_eq!(
        [word(m), word(m + 1), word(m + 2), word(m + 3)],
        [6, 4, 3, 1]
    );
    assert_eq!(float(m + 4), 0.5f32.exp2());
    assert_eq!(float(m + 5), 0.0625);
    assert_eq!(float(m + 6), 2.0);
    assert_eq!(float(m + 7), 0.25);
    assert_eq!(float(m + 8), 0.5);
    let grid = prepared.mask.grid.unwrap();
    let (across, partials) = grid.partials();
    assert_eq!([word(m + 9), word(m + 10)], [across, partials]);
    assert_eq!([across, partials], [62, 62 * 41]);
    assert_eq!(
        [word(m + 12), word(m + 13), word(m + 14), word(m + 15)],
        [3908, 2602, 977, 650]
    );
    assert_eq!([word(m + 16), word(m + 17)], [3908, 2602]);
    assert_eq!(float(m + 20), grid.deriche.a0);
    assert_eq!(float(m + 27), grid.deriche.coefn);
    assert_eq!(
        prepared.whole_image_params()[CURVE_SIZE..],
        params[CURVE_SIZE..]
    );
}

#[test]
fn darktable_enums_round_trip() {
    for value in 0..5 {
        assert_eq!(Filter::from_darktable(value).unwrap().to_darktable(), value);
    }
    for value in 0..7 {
        assert_eq!(
            Estimator::from_darktable(value).unwrap().to_darktable(),
            value
        );
    }
    assert_eq!(Filter::from_darktable(5), None);
    assert_eq!(Estimator::from_darktable(7), None);
    assert_eq!(Estimator::from_darktable(-1), None);
}

/// darktable's EV of an extended bin, `16 k / 511 − 10`, and its graph bin,
/// `CLAMP((int)(((EV + 8) / 8) · 256), 0, 255)`.
fn darktable_ev(k: usize) -> f32 {
    (16.0 * k as f64 / 511.0 - 10.0) as f32
}

fn darktable_graph_bin(k: usize) -> usize {
    (((darktable_ev(k) + 8.0) / 8.0 * 256.0) as i32).clamp(0, 255) as usize
}

/// The decode restates darktable's `compute_log_histogram_and_stats`: every pixel in one
/// bin gives both percentiles there, and the graph's bin by darktable's remap, over a table
/// of bins from the extended range's ends through the graph's.
#[test]
fn the_mask_histogram_of_one_bin_is_darktables() {
    for k in [
        0, 1, 63, 64, 65, 200, 255, 256, 383, 384, 385, 447, 448, 449, 510, 511,
    ] {
        let mut counts = vec![0u32; HISTOGRAM_BINS];
        counts[k] = 1000;
        let histogram = mask_histogram(&counts).unwrap();
        assert_eq!(histogram.pixels, 1000);
        assert_eq!(histogram.range, [-8.0, 0.0]);
        let ev = darktable_ev(k);
        assert_eq!(histogram.percentile(0.05), Some(ev), "bin {k}");
        assert_eq!(histogram.percentile(0.95), Some(ev), "bin {k}");
        let mut graph = vec![0u32; GRAPH_BINS];
        graph[darktable_graph_bin(k)] = 1000;
        assert_eq!(histogram.channels, [graph], "bin {k}");
    }
    // Below −8 EV and above 0 EV, the graph's end bins hold it.
    assert_eq!(darktable_graph_bin(0), 0);
    assert_eq!(darktable_graph_bin(511), 255);
}

/// The percentiles are the first bin from each end where the population reaches
/// `(int)(N · 0.05f)` and `(int)(N · (1 − 0.95f))`, darktable's scan.
#[test]
fn the_mask_histograms_percentiles_scan_from_each_end() {
    // 100 pixels, one a bin from bin 100: 5 from either end is the fifth bin in.
    let mut counts = vec![0u32; HISTOGRAM_BINS];
    counts[100..200].fill(1);
    let histogram = mask_histogram(&counts).unwrap();
    assert_eq!(histogram.percentile(0.05), Some(darktable_ev(104)));
    assert_eq!(histogram.percentile(0.95), Some(darktable_ev(195)));
    // 1000 pixels, 49 dark, 951 in one bin: the 50th is in that bin, from below; from
    // above (int)(1000 · 0.05f) is 49 or 50 as darktable's float rounds, in the same bin.
    let mut counts = vec![0u32; HISTOGRAM_BINS];
    counts[10] = 49;
    counts[300] = 951;
    let histogram = mask_histogram(&counts).unwrap();
    assert_eq!(histogram.percentile(0.05), Some(darktable_ev(300)));
    assert_eq!(histogram.percentile(0.95), Some(darktable_ev(300)));
    // Of another size, or of no pixel: none, or both at the first bin, as darktable leaves
    // them.
    assert_eq!(mask_histogram(&[0; 256]), None);
    let none = mask_histogram(&[0; HISTOGRAM_BINS]).unwrap();
    assert_eq!(none.pixels, 0);
    assert_eq!(none.percentile(0.05), Some(-10.0));
}

/// `mask_at`'s pass reads the places beside what `mask_histogram` reads, with the same
/// uniforms, and its counts hold each place's header and partials for each of the
/// workgroups that cover the input, 64 × 64 pixels each, for a table of sizes.
#[test]
fn mask_at_counts_a_partial_per_workgroup_and_place() {
    for (input, groups) in [([1, 1], 1), ([64, 64], 1), ([65, 64], 2), ([150, 97], 6)] {
        let geometry = Geometry {
            whole: input,
            input,
            full: input,
            ..WHOLE
        };
        let readouts = prepare(&Settings::defaults(), &geometry)
            .unwrap()
            .readouts();
        let [histogram, at] = &readouts[..] else {
            panic!("two readouts");
        };
        assert_eq!((histogram.id, at.id), (MASK_HISTOGRAM, MASK_AT));
        assert_eq!(at.pass.entry_point, MASK_AT);
        assert_eq!(at.pass.params, histogram.pass.params, "the mask's uniforms");
        assert_eq!(at.pass.size, histogram.pass.size);
        let places = Binding::new(19, Resource::ReadoutPlaces);
        assert_eq!(
            at.pass.bindings,
            [histogram.pass.bindings.clone(), vec![places]].concat()
        );
        assert_eq!(at.words, 2 * (2 + 4 * groups), "{input:?}");
    }
}

/// `mask_at`'s counts for two places: the header, each place's kind and a point's read,
/// then each place's partials, `groups` of them.
fn mask_at_words(header: [[u32; 2]; 2], partials: [&[[u32; 4]]; 2]) -> Vec<u32> {
    let partials = partials.iter().flat_map(|place| place.iter().flatten());
    (header.iter().flatten()).chain(partials).copied().collect()
}

/// A partial of `count` zones, their sum, least and greatest.
fn partial(count: u32, sum: f32, min: f32, max: f32) -> [u32; 4] {
    [count, sum.to_bits(), min.to_bits(), max.to_bits()]
}

/// A point is the log2 of its read, its three stats that one value; an area its
/// partials folded, skipping the empty ones; a place missed, or an area with no pixel,
/// none; counts of a size no pass gives, none.
#[test]
fn mask_at_decodes_points_areas_and_places_missed() {
    let point = [ReadoutPlace::POINT, 0.25f32.to_bits()];
    let area = [ReadoutPlace::AREA, 0];
    let missed = [ReadoutPlace::MISSED, 0];
    let empty = [0; 4];
    let zone = |z: f32| PlaceStats {
        mean: z,
        min: z,
        max: z,
    };
    let folded = [
        partial(3, -6.0, -3.0, -1.0),
        empty,
        partial(1, -5.0, -5.0, -5.0),
    ];
    let cases: [(_, [&[[u32; 4]]; 2], _); 4] = [
        (
            [point, area],
            [&[empty; 3], &folded],
            [
                Some(zone(-2.0)),
                Some(PlaceStats {
                    mean: -11.0 / 4.0,
                    min: -5.0,
                    max: -1.0,
                }),
            ],
        ),
        (
            [area, point],
            [&folded[..1], &[empty]],
            [
                Some(PlaceStats {
                    mean: -2.0,
                    min: -3.0,
                    max: -1.0,
                }),
                Some(zone(-2.0)),
            ],
        ),
        ([missed, area], [&[empty; 2], &[empty; 2]], [None, None]),
        ([missed, missed], [&[empty], &[empty]], [None, None]),
    ];
    for (header, partials, expected) in cases {
        let words = mask_at_words(header, partials);
        assert_eq!(mask_at(&words), Some(expected.to_vec()), "{header:?}");
    }
    let words = mask_at_words([point, area], [&[empty; 2], &folded[..2]]);
    for size in [0, 3, 4, 5, words.len() - 1, words.len() + 1] {
        let words = [words.as_slice(), &[0; 4]].concat();
        assert_eq!(mask_at(&words[..size]), None, "{size} words");
    }
}
