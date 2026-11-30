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

//! darktable's `toneequal` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, ensure};
use apertrust_operations::toneequal;
use apertrust_plugin::ParamValues;

use super::words;
use crate::xmp::module_params;

/// darktable `dt_iop_toneequalizer_params_t` version 2, 72 bytes: the nine bands' gains,
/// -8 EV to 0 EV, then blending, smoothing, feathering, quantization, contrast_boost
/// and exposure_boost (f32), details, method and iterations (i32). Every integration
/// test stores version 2; version 1, older than darktable's repository, is not
/// supported.
pub(super) fn toneequal_settings(xmp: &str) -> Result<toneequal::Settings> {
    let params = module_params(xmp, "toneequal")?;
    ensure!(
        params.version == 2,
        "toneequal params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 72,
        "toneequal v2 params are {} bytes, expected 72",
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    Ok(toneequal::Settings {
        bands: std::array::from_fn(f),
        blending: f(9),
        smoothing: f(10),
        feathering: f(11),
        quantization: f(12),
        contrast_boost: f(13),
        exposure_boost: f(14),
        details: toneequal::Filter::from_darktable(int(15))
            .with_context(|| format!("unknown toneequal filter {}", int(15)))?,
        method: toneequal::Estimator::from_darktable(int(16))
            .with_context(|| format!("unknown toneequal estimator {}", int(16)))?,
        iterations: int(17),
    })
}

/// The tone equalizer's gradient parameters: the band gains along the default
/// directions, each a band alone, in EV, named by darktable's field and the band's EV
/// since the names below -2 EV are not the bands' labels.
pub(super) const TONEEQUAL_GRADIENT: [&str; 4] = [
    "deep_blacks -6 EV",
    "shadows -4 EV",
    "highlights -2 EV",
    "speculars 0 EV",
];

/// The schema values with the band gains moved by `delta` EV along gradient direction
/// `index`, the curve fitted again: finite differences of the whole setup.
pub(super) fn toneequal_perturbed(xmp: &str, index: usize, delta: f32) -> Result<ParamValues> {
    let mut settings = toneequal_settings(xmp)?;
    let direction = toneequal::DEFAULT_DIRECTIONS
        .get(index)
        .with_context(|| format!("no toneequal gradient parameter {index}"))?;
    for (band, step) in settings.bands.iter_mut().zip(direction) {
        *band += delta * step;
    }
    Ok(toneequal::values(&settings))
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::Operation;

    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_values, plan_values};

    #[test]
    fn every_toneequal_case_is_darktables_test_in_its_own_order() {
        use toneequal::{Estimator, Filter};
        // The bands, -8 EV to 0 EV, as the spec records them: tests 0131, 0133 and 0134;
        // 0080; 0129.
        let max = [
            -1.283, -0.788, 0.445, 1.148, 1.321, 0.994, 0.211, -0.449, -0.755,
        ];
        let eigf = [
            0.4504, 1.2911, 1.8415, 1.5761, 0.9981, 0.5974, -0.2831, -0.9871, -1.1983,
        ];
        let average = [
            0.4496, 1.2919, 1.8429, 1.5910, 1.0840, 0.7308, -0.2076, -1.0943, -1.3645,
        ];
        let sqrt2 = std::f32::consts::SQRT_2;
        // Name, bands, filter, estimator, iterations, and blending, feathering, contrast
        // and exposure compensation, quantisation and smoothing; the first three and
        // quantisation unused, and not checked, without a filter.
        let expected = [
            (
                "toneequal-max",
                max,
                Filter::None,
                Estimator::Value,
                1,
                [5.0, 1.0, 0.0, 0.13, 0.0, sqrt2],
            ),
            (
                "toneequal-geomean",
                max,
                Filter::None,
                Estimator::GeometricMean,
                1,
                [5.0, 1.0, 0.0, 0.15, 0.0, sqrt2],
            ),
            (
                "toneequal-smoothing",
                max,
                Filter::None,
                Estimator::Value,
                1,
                [5.0, 1.0, 0.0, 0.13, 0.0, 1.2],
            ),
            (
                "toneequal-eigf",
                eigf,
                Filter::Eigf,
                Estimator::EuclideanNorm,
                1,
                [5.0, 1.0, 0.79, -0.51, 0.0, sqrt2],
            ),
            (
                "toneequal-average",
                average,
                Filter::AveragedEigf,
                Estimator::Average,
                1,
                [3.0, 3.0, 0.79, 0.13, 0.0, sqrt2],
            ),
            (
                "toneequal-power",
                max,
                Filter::Eigf,
                Estimator::PowerNorm,
                1,
                [8.0, 3.0, 0.27, 0.15, 0.0, sqrt2],
            ),
            (
                "toneequal-eigf-iterations",
                eigf,
                Filter::Eigf,
                Estimator::EuclideanNorm,
                5,
                [2.0, 20.0, 0.0, -1.57, 0.0, sqrt2],
            ),
        ];
        let all: Vec<&str> = cases::CASES
            .iter()
            .filter(|case| case.operation == "toneequal")
            .map(|case| case.name)
            .collect();
        assert_eq!(all, expected.map(|e| e.0));
        for (name, bands, filter, method, iterations, numbers) in expected {
            let case = cases::find(name).unwrap();
            // darktable runs the module where Apertrust does, before colorin (decision
            // 22): the tests' own legacy order, with colorin's input profile linear
            // Rec2020, an identity, so the module sees camera RGB on both sides.
            assert!(
                case.xmp.contains("darktable:iop_order_version=\"1\"")
                    && !case.xmp.contains("darktable:iop_order_list"),
                "{name}"
            );
            // colorin's first field, the input profile: DT_COLORSPACE_LIN_REC2020. Test
            // 0080 stores version 6, version 7's layout, which legacy_params copies.
            let colorin = module_params(case.xmp, "colorin").unwrap();
            assert!(matches!(colorin.version, 6 | 7), "{name}");
            assert_eq!(colorin.bytes[..4], 4_i32.to_le_bytes(), "{name}");
            let settings = toneequal_settings(case.xmp).unwrap();
            assert_eq!(
                (settings.details, settings.method, settings.iterations),
                (filter, method, iterations),
                "{name}"
            );
            let ours = [
                settings.blending,
                settings.feathering,
                settings.contrast_boost,
                settings.exposure_boost,
                settings.quantization,
                settings.smoothing,
            ];
            // Without a filter only the mask exposure and the smoothing are read.
            let read = |index: usize| filter != Filter::None || index >= 3;
            for (index, (ours, theirs)) in ours.into_iter().zip(numbers).enumerate() {
                if !read(index) {
                    continue;
                }
                assert!(
                    (ours - theirs).abs() < 1e-5 * theirs.abs().max(1.0),
                    "{name}: {ours} against {theirs}"
                );
            }
            for (ours, theirs) in settings.bands.iter().zip(bands) {
                assert!((ours - theirs).abs() < 5e-4, "{name}: {:?}", settings.bands);
            }
            // Every case runs as a one-instance plan, its values the settings'.
            assert!(kernel_inputs(case).unwrap().is_none(), "{name}");
            let values = plan_values(case).unwrap().unwrap();
            let schema = toneequal::ToneEqual.schema();
            assert_eq!(
                toneequal::settings(&schema.resolve(&values).unwrap()),
                settings,
                "{name}"
            );
            assert_eq!(gradient_parameters(case).len(), 4, "{name}");
            for index in 0..4 {
                let moved = perturbed_values(case, index, 1e-3).unwrap();
                assert_ne!(moved, values, "{name} direction {index}");
            }
        }
    }
}
