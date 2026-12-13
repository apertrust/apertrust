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

//! darktable's `rgblevels` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, ensure};
use apertrust_color::{RgbNorm, WorkingProfile};
use apertrust_operations::rgblevels::{self, Point};

use super::{KernelInputs, words};
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_rgblevels_params_t`, version 1, the only one: 44 bytes,
/// `autoscale` and `preserve_colors` (i32), then `levels[3][3]`, each channel's black,
/// grey and white points (f32).
fn rgblevels_settings(xmp: &str) -> Result<rgblevels::Settings> {
    let params = module_params(xmp, "rgblevels")?;
    ensure!(
        params.version == 1,
        "rgblevels params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 44,
        "rgblevels v1 params are {} bytes, expected 44",
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    let levels = |c: usize| rgblevels::Levels {
        black: f(2 + 3 * c),
        grey: f(3 + 3 * c),
        white: f(4 + 3 * c),
    };
    Ok(rgblevels::Settings {
        mode: rgblevels::Mode::from_darktable(int(0))
            .with_context(|| format!("unknown rgblevels autoscale {}", int(0)))?,
        preserve_colors: RgbNorm::from_darktable(int(1))
            .with_context(|| format!("unknown rgblevels preserve colors {}", int(1)))?,
        levels: [levels(0), levels(1), levels(2)],
    })
}

/// The levels an rgblevels case's gradient check moves, and their names.
pub(super) struct RgbLevelsGradient {
    pub(super) names: &'static [&'static str],
    slots: [rgblevels::Slot; 4],
}

const fn level(channel: usize, point: Point) -> rgblevels::Slot {
    rgblevels::Slot { channel, point }
}

/// Linked: the levels' black, grey and white. The fourth slot, green's grey, stands for
/// nothing and is not checked.
const RGBLEVELS_LINKED: RgbLevelsGradient = RgbLevelsGradient {
    names: &["black", "grey", "white"],
    slots: rgblevels::DEFAULT_GRADIENT,
};

/// Independent: every point and every channel at least once.
const RGBLEVELS_INDEPENDENT: RgbLevelsGradient = RgbLevelsGradient {
    names: &["R black", "G grey", "B white", "R white"],
    slots: [
        level(0, Point::Black),
        level(1, Point::Grey),
        level(2, Point::White),
        level(0, Point::White),
    ],
};

pub(super) fn rgblevels_gradient(case: &Case) -> Option<&'static RgbLevelsGradient> {
    match rgblevels_settings(case.xmp).ok()?.mode {
        rgblevels::Mode::Linked => Some(&RGBLEVELS_LINKED),
        rgblevels::Mode::Independent => Some(&RGBLEVELS_INDEPENDENT),
    }
}

pub(super) fn rgblevels_prepare(case: &Case) -> Result<rgblevels::Prepared> {
    // The references are rendered in darktable's default working space.
    let mut prepared = rgblevels::prepare(
        &rgblevels_settings(case.xmp)?,
        &WorkingProfile::linear_rec2020(),
    )?;
    if let Some(gradient) = rgblevels_gradient(case) {
        prepared.gradient = gradient.slots;
    }
    Ok(prepared)
}

/// The case's prepared levels with gradient parameter `index` moved by `delta`, in the
/// kernel's units, the levels themselves.
pub(super) fn rgblevels_perturbed(
    case: &Case,
    index: usize,
    delta: f32,
) -> Result<rgblevels::Prepared> {
    let mut prepared = rgblevels_prepare(case)?;
    let slot = *prepared
        .gradient
        .get(index)
        .with_context(|| format!("no rgblevels gradient parameter {index}"))?;
    *prepared.value_mut(slot) += delta;
    Ok(prepared)
}

/// Whether the moved levels keep darktable's invariant, which `prepare` refuses levels
/// outside of: a black below 0 lets a norm of 0 lie above black, where the kernel's
/// ratio divides by it.
pub(super) fn rgblevels_in_range(case: &Case, index: usize, delta: f32) -> Result<bool> {
    let moved = rgblevels_perturbed(case, index, delta)?;
    let settings = rgblevels::Settings {
        mode: moved.mode,
        preserve_colors: moved.preserve_colors,
        levels: moved.levels,
    };
    Ok(rgblevels::prepare(&settings, &WorkingProfile::linear_rec2020()).is_ok())
}

pub(super) fn rgblevels_inputs(prepared: &rgblevels::Prepared) -> KernelInputs {
    KernelInputs {
        params: prepared.params(),
        tables: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_inputs};

    #[test]
    fn rgblevels_test_0054_reads_as_darktable_stores_it() {
        let settings = rgblevels_settings(cases::find("rgblevels").unwrap().xmp).unwrap();
        assert_eq!(settings.mode, rgblevels::Mode::Linked);
        assert_eq!(settings.preserve_colors, RgbNorm::Luminance);
        let red = settings.levels[0];
        assert!(
            (red.black - 0.011636).abs() < 1e-6
                && (red.grey - 0.355420).abs() < 1e-6
                && (red.white - 0.6208815).abs() < 1e-6,
            "{red:?}"
        );
        // Test 0055 has two entries, linked then independent; the second is active.
        let independent =
            rgblevels_settings(cases::find("rgblevels-independent").unwrap().xmp).unwrap();
        assert_eq!(independent.mode, rgblevels::Mode::Independent);
        assert_eq!(independent.levels, settings.levels);
    }

    #[test]
    fn every_rgblevels_case_has_kernel_inputs_and_its_gradient() {
        let mut norms = Vec::new();
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "rgblevels")
        {
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(inputs.params.len(), rgblevels::PARAMS_SIZE, "{}", case.name);
            let settings = rgblevels_settings(case.xmp).unwrap();
            let expected = match settings.mode {
                rgblevels::Mode::Linked => 3,
                rgblevels::Mode::Independent => 4,
            };
            assert_eq!(gradient_parameters(case).len(), expected, "{}", case.name);
            for index in 0..expected {
                let moved = perturbed_inputs(case, index, 1e-3).unwrap();
                assert_ne!(moved, inputs, "{} slot {index}", case.name);
            }
            if settings.mode == rgblevels::Mode::Linked {
                norms.push(settings.preserve_colors);
            }
        }
        // Every way of preserving colours has a case.
        norms.sort_by_key(|norm| norm.to_darktable());
        assert_eq!(norms, RgbNorm::ALL);
    }
}
