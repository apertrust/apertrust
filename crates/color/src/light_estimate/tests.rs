// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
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
use crate::Mat3;

/// `chroma_grid`'s grid: 128 × 128 bins over −1 to 3.
const RANGE: [f32; 2] = [-1.0, 3.0];
const BINS: u32 = 128;

/// The raw corpus's decoded data, the cameras' D65 matrices among it
/// (`apertrust-raw`'s `tests/corpus/expected.txt`).
const CORPUS: &str = include_str!("../../../raw/tests/corpus/expected.txt");

/// Every corpus camera with a D65 matrix, by its maker and model, once each.
fn corpus() -> Vec<(String, Mat3)> {
    let mut cameras: Vec<(String, Mat3)> = Vec::new();
    for line in CORPUS.lines() {
        let mut fields = line.split(" | ");
        let (Some(_), Some(camera)) = (fields.next(), fields.next()) else {
            continue;
        };
        let Some(d65) = (fields.find(|f| f.starts_with("matrices ")))
            .and_then(|matrices| matrices.split(' ').find_map(|m| m.strip_prefix("D65:")))
        else {
            continue;
        };
        let values: Vec<f32> = d65
            .split(',')
            .map(|v| v.parse().expect("a number"))
            .collect();
        let matrix = std::array::from_fn(|row| std::array::from_fn(|col| values[row * 3 + col]));
        if !cameras.iter().any(|(name, _)| name == camera) {
            cameras.push((camera.to_owned(), matrix));
        }
    }
    cameras
}

/// The corpus camera `name`'s matrices.
fn camera(name: &str) -> Matrices {
    let (_, matrix) = (corpus().into_iter())
        .find(|(camera, _)| camera == name)
        .unwrap_or_else(|| panic!("{name} in the corpus"));
    Matrices::camera(&matrix)
}

/// Three corpus cameras of three makers, Bayer and X-Trans.
const CAMERAS: [&str; 3] = ["Canon EOS 5D Mark IV", "Nikon Z 6", "Fujifilm X-T5"];

/// Where a grey under the light at `t` K and `ln_tint` falls on the grid.
fn grey(matrices: &Matrices, t: f64, ln_tint: f64) -> [f64; 2] {
    let c = matrices.coefficients(t, ln_tint.exp());
    [c[0].ln(), c[2].ln()]
}

/// A patch of colour: cells round `at` on the grid, spread by `spread` each way as noise
/// spreads a surface's cells, `weight` in all.
struct Patch {
    at: [f64; 2],
    spread: f64,
    weight: f64,
}

/// The counts of `patches` on the grid: each bin the weight of each patch's Gaussian that
/// falls in it, rounded.
fn counts(patches: &[Patch]) -> Vec<u32> {
    let [low, high] = RANGE.map(f64::from);
    let step = (high - low) / f64::from(BINS);
    let edge = |i: u32| low + f64::from(i) * step;
    let mut counts = vec![0u32; (BINS * BINS) as usize];
    for patch in patches {
        let share = |i: u32, axis: usize| {
            let z = |x: f64| (x - patch.at[axis]) / (patch.spread * std::f64::consts::SQRT_2);
            0.5 * (libm::erf(z(edge(i + 1))) - libm::erf(z(edge(i))))
        };
        for row in 0..BINS {
            let down = share(row, 1);
            for column in 0..BINS {
                let w = patch.weight * share(column, 0) * down;
                counts[(row * BINS + column) as usize] += w.round() as u32;
            }
        }
    }
    counts
}

/// The estimate of `counts`, `cells` cells counted, through `matrices`.
fn estimated(counts: &[u32], cells: u64, matrices: &Matrices) -> LightEstimate {
    let counts = Counts {
        counts,
        range: RANGE,
        size: [BINS; 2],
        cells,
    };
    estimate(&counts, matrices)
}

/// The estimate's error from the light at `t` K and `ln_tint`: in mired and in `ln(tint)`.
fn error(estimate: &Estimate, t: f64, ln_tint: f64) -> (f64, f64) {
    (
        (1e6 / estimate.temperature - 1e6 / t).abs(),
        (estimate.tint.ln() - ln_tint).abs(),
    )
}

/// A grey's cells, spread as noise spreads them, 600,000 cells' weight.
fn grey_patch(at: [f64; 2]) -> Patch {
    Patch {
        at,
        spread: 0.02,
        weight: 600_000.0 * 8.0,
    }
}

/// The light a grey is lit by, through three cameras' matrices, from 2000 K to 12000 K
/// but from 3800 to 4100 K (below), at five tints, on the lattice and between its steps, is
/// found within a step of the lattice, a mired and 0.005 of `ln(tint)`, its coefficients
/// the model's at the light found. The lattice's mired and tint found are compared with
/// the true ones as whole steps, so no rounding decides the bound: at 2000 K, the
/// lattice's end, the error is a full step, 499 mired found for 500.
#[test]
fn a_grey_s_light_is_found_within_a_mired_and_a_tint_step() {
    let (mut worst_mired, mut worst_tint) = (0.0f64, 0.0f64);
    for name in CAMERAS {
        let matrices = camera(name);
        for t in [
            2000.0, 2500.0, 3200.0, 3700.0, 4200.0, 4300.0, 5500.0, 6500.0, 9000.0, 12000.0,
        ] {
            for ln_tint in [-0.0825, -0.0125, 0.0, 0.0475, 0.0975] {
                let counts = counts(&[grey_patch(grey(&matrices, t, ln_tint))]);
                let LightEstimate::Estimate(found) = estimated(&counts, 600_000, &matrices) else {
                    panic!("{name} at {t} K, {ln_tint}: no estimate");
                };
                // The lattice's point found, in whole mired and tint steps, against the
                // true light's, in the same units.
                let mired = ((1e6 / found.temperature).round() - 1e6 / t).abs();
                let tint = ((found.tint.ln() / TINT_STEP).round() - ln_tint / TINT_STEP).abs();
                let case = format!("{name} at {t} K, {ln_tint}: {found:?}");
                assert!(mired <= 1.0 && tint <= 1.0 + 1e-9, "{case}");
                assert!(found.share > 0.75, "{case}");
                let model = matrices.coefficients(found.temperature, found.tint);
                assert_eq!(found.coefficients, model, "{case}");
                (worst_mired, worst_tint) = (worst_mired.max(mired), worst_tint.max(tint));
            }
        }
    }
    let worst_tint = worst_tint * TINT_STEP;
    println!("worst error: {worst_mired:.3} mired, {worst_tint:.4} of ln(tint)");
}

/// About 4000 K, where the model's light turns from a black body to daylight, two lights
/// some 6 mired and 0.02 of `ln(tint)` apart give a grey within 0.007 of each other, so
/// the light found may be either: its coefficients neutralise the grey within 1 %.
#[test]
fn about_4000_k_the_light_found_neutralises_the_grey() {
    for name in CAMERAS {
        let matrices = camera(name);
        for t in [
            3800.0, 3900.0, 3990.0, 3999.0, 4000.0, 4001.0, 4050.0, 4100.0,
        ] {
            for ln_tint in [-0.0825, -0.05, 0.0, 0.0475, 0.0975] {
                let at = grey(&matrices, t, ln_tint);
                let counts = counts(&[grey_patch(at)]);
                let LightEstimate::Estimate(found) = estimated(&counts, 600_000, &matrices) else {
                    panic!("{name} at {t} K, {ln_tint}: no estimate");
                };
                let c = found.coefficients;
                let off = (c[0].ln() - at[0]).hypot(c[2].ln() - at[1]);
                assert!(off < 0.01, "{name} at {t} K, {ln_tint}: {found:?}, {off}");
                let (mired, _) = error(&found, t, ln_tint);
                assert!(mired < 8.0, "{name} at {t} K, {ln_tint}: {found:?}");
            }
        }
    }
}

/// The nearest any light searched comes to `at` on the grid, through `matrices`.
fn nearest_light(matrices: &Matrices, at: [f64; 2]) -> f64 {
    (MIRED.0..=MIRED.1)
        .flat_map(|mired| [-20, 0, 20].map(|tint| (mired, tint)))
        .map(|(mired, tint)| {
            grey(
                matrices,
                1e6 / f64::from(mired),
                f64::from(tint) * TINT_STEP,
            )
        })
        .map(|[u, v]| (u - at[0]).hypot(v - at[1]))
        .fold(f64::INFINITY, f64::min)
}

/// Saturated colours, each far from where any light searched puts its grey.
fn saturated(matrices: &Matrices, weight: f64) -> Vec<Patch> {
    let patches: Vec<Patch> = [[-0.5, 2.5], [1.8, -0.5], [2.2, 2.4]]
        .map(|at| Patch {
            at,
            spread: 0.08,
            weight,
        })
        .into_iter()
        .collect();
    for patch in &patches {
        assert!(nearest_light(matrices, patch.at) > 0.3, "{:?}", patch.at);
    }
    patches
}

/// A grey that saturated colours of three times its weight surround is still found,
/// where grey-world's mean would lie far from it.
#[test]
fn a_grey_among_larger_saturated_colours_is_still_found() {
    for name in CAMERAS {
        let matrices = camera(name);
        let (t, ln_tint) = (5500.0, 0.0);
        let grey_at = grey(&matrices, t, ln_tint);
        let mut patches = saturated(&matrices, 3.0 * 600_000.0 * 8.0 / 3.0);
        patches.push(grey_patch(grey_at));
        let LightEstimate::Estimate(found) = estimated(&counts(&patches), 600_000, &matrices)
        else {
            panic!("{name}: no estimate");
        };
        let (mired, tint) = error(&found, t, ln_tint);
        assert!(mired <= 1.0 && tint <= 0.005 + 1e-12, "{name}: {found:?}");
        assert!(
            found.share > 0.15 && found.share < 0.25,
            "{name}: {found:?}"
        );
    }
}

/// Saturated colours alone, no grey, give no estimate, as too few cells do though they
/// hold a grey; from 10,000 cells on there is one.
#[test]
fn no_grey_and_too_few_cells_give_no_estimate() {
    let matrices = camera(CAMERAS[0]);
    let no_grey = counts(&saturated(&matrices, 600_000.0 * 8.0));
    assert_eq!(
        estimated(&no_grey, 600_000, &matrices),
        LightEstimate::NoEstimate
    );
    let a_grey = counts(&[grey_patch(grey(&matrices, 5000.0, 0.0))]);
    assert_eq!(
        estimated(&a_grey, LEAST_CELLS - 1, &matrices),
        LightEstimate::NoEstimate
    );
    assert!(matches!(
        estimated(&a_grey, LEAST_CELLS, &matrices),
        LightEstimate::Estimate(_)
    ));
    // Nothing counted, or counts of another size.
    let empty = vec![0; (BINS * BINS) as usize];
    assert_eq!(
        estimated(&empty, 600_000, &matrices),
        LightEstimate::NoEstimate
    );
    assert_eq!(
        estimated(&a_grey[1..], 600_000, &matrices),
        LightEstimate::NoEstimate
    );
}

/// The winner's share below [`LEAST_SHARE`] of the weight gives no estimate: a grey holding
/// a little under it beside colours holding the rest.
#[test]
fn a_grey_under_the_least_share_of_the_weight_gives_no_estimate() {
    let matrices = camera(CAMERAS[1]);
    let grey_at = grey(&matrices, 4300.0, 0.0);
    for (grey_share, found) in [(0.8 * LEAST_SHARE, false), (2.0 * LEAST_SHARE, true)] {
        let total = 600_000.0 * 8.0;
        let mut patches = saturated(&matrices, total * (1.0 - grey_share) / 3.0);
        patches.push(Patch {
            weight: total * grey_share,
            ..grey_patch(grey_at)
        });
        let estimate = estimated(&counts(&patches), 600_000, &matrices);
        assert_eq!(
            matches!(estimate, LightEstimate::Estimate(_)),
            found,
            "{grey_share}"
        );
    }
}

/// The same grid gives the same estimate, bit for bit.
#[test]
fn the_same_grid_gives_the_same_estimate_bit_for_bit() {
    let matrices = camera(CAMERAS[2]);
    let mut patches = saturated(&matrices, 1_000_000.0);
    patches.push(grey_patch(grey(&matrices, 3700.0, 0.03)));
    let counts = counts(&patches);
    let bits = |estimate: LightEstimate| match estimate {
        LightEstimate::Estimate(e) => [e.temperature, e.tint, e.share]
            .into_iter()
            .chain(e.coefficients)
            .map(f64::to_bits)
            .collect::<Vec<_>>(),
        LightEstimate::NoEstimate => panic!("an estimate"),
    };
    let first = bits(estimated(&counts, 600_000, &matrices));
    assert_eq!(bits(estimated(&counts, 600_000, &matrices)), first);
}

/// A light whose coefficients leave the operation's 0 to 8 is not searched: through a
/// camera whose blue a fifth as sensitive puts 2000 K's blue past 8, a grey there gives
/// the nearest light within 0 to 8, or none.
#[test]
fn a_light_beyond_the_operation_s_coefficients_is_not_searched() {
    let mut matrix = corpus()[0].1;
    matrix[2] = matrix[2].map(|v| v * 0.2);
    let matrices = Matrices::camera(&matrix);
    assert!(matrices.coefficients(2000.0, 1.0)[2] > 8.0);
    let counts = counts(&[grey_patch(grey(&matrices, 2000.0, 0.0))]);
    if let LightEstimate::Estimate(found) = estimated(&counts, 600_000, &matrices) {
        assert!(
            found.coefficients.iter().all(|&c| (0.0..=8.0).contains(&c)),
            "{found:?}"
        );
        assert!(found.temperature > 2000.0, "{found:?}");
    }
}

/// Of equal scores the lower mired wins, then the lower tint.
#[test]
fn ties_go_to_the_lower_mired_then_the_lower_tint() {
    let at = |mired, tint, score| Scored {
        mired,
        tint,
        coefficients: [1.0; 3],
        score,
    };
    let candidates = [
        at(200, 0, 5.0),
        at(150, 4, 5.0),
        at(150, -4, 5.0),
        at(100, 0, 4.0),
    ];
    let best = winner(candidates.into_iter()).expect("one");
    assert_eq!((best.mired, best.tint), (150, -4));
}

/// Every corpus camera's grey under every light searched, 2000 to 12000 K at Tint ±10,
/// lies inside the grid with 0.25 to spare each way.
#[test]
fn every_corpus_camera_s_locus_lies_inside_the_grid() {
    let [low, high] = RANGE.map(f64::from);
    let cameras = corpus();
    assert!(cameras.len() >= 25, "{} cameras", cameras.len());
    for (name, matrix) in cameras {
        let matrices = Matrices::camera(&matrix);
        for mired in MIRED.0..=MIRED.1 {
            for tint in [TINT.0, 0, TINT.1] {
                let ln_tint = f64::from(tint) * TINT_STEP;
                let [u, v] = grey(&matrices, 1e6 / f64::from(mired), ln_tint);
                let inside = |x: f64| x >= low + 0.25 && x <= high - 0.25;
                assert!(
                    inside(u) && inside(v),
                    "{name} at {mired} mired, {ln_tint}: {u}, {v}"
                );
            }
        }
    }
}
