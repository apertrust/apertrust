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

//! darktable's `primaries` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, ensure};
use apertrust_operations::primaries;
use apertrust_plugin::{ImageContext, ImageDesc, Operation};

use super::{KernelInputs, words};
use crate::xmp::module_params;

/// darktable `dt_iop_primaries_params_t`, version 1, the only one: 32 bytes, eight f32,
/// `achromatic_tint_hue`, `achromatic_tint_purity`, then each primary's hue and purity,
/// red, green and blue; hues in radians.
pub(super) fn primaries_settings(xmp: &str) -> Result<primaries::Settings> {
    let params = module_params(xmp, "primaries")?;
    ensure!(
        params.version == 1,
        "primaries params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 32,
        "primaries v1 params are {} bytes, expected 32",
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let mut settings = primaries::Settings::default();
    for (parameter, word) in primaries::Parameter::ALL.into_iter().zip(word) {
        *settings.get_mut(parameter) = f32::from_le_bytes(word);
    }
    Ok(settings)
}

/// The settings `prepare` gives the gradient slots, which the case checks.
pub(super) const PRIMARIES_GRADIENT: [&str; 4] = [
    primaries::DEFAULT_GRADIENT[0].name(),
    primaries::DEFAULT_GRADIENT[1].name(),
    primaries::DEFAULT_GRADIENT[2].name(),
    primaries::DEFAULT_GRADIENT[3].name(),
];

/// Through the operation's `prepare`, as the engine runs it, from the settings as
/// parameter values checked against its schema. Its working space, linear Rec2020, is
/// darktable's default, the references'.
pub(super) fn primaries_inputs(settings: &primaries::Settings) -> Result<KernelInputs> {
    let operation = primaries::Primaries;
    let params = operation.schema().resolve(&primaries::values(settings))?;
    // A per-pixel operation: the image's size reaches neither its uniform nor a table.
    let prepared = operation.prepare(&params, &ImageContext::full(1, 1), &ImageDesc::rgba(1, 1))?;
    let [pass] = <[_; 1]>::try_from(prepared.passes)
        .map_err(|passes| anyhow::anyhow!("primaries prepared {} passes", passes.len()))?;
    Ok(KernelInputs {
        params: pass.params,
        tables: pass.tables,
    })
}

#[cfg(test)]
mod tests {
    use apertrust_color::RgbSpace;

    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_inputs, sweep_blind};

    #[test]
    fn primaries_test_0152_reads_as_darktable_stores_it() {
        let case = cases::find("primaries").unwrap();
        let settings = primaries_settings(case.xmp).unwrap();
        // The sidecar's hues in degrees, as darktable's sliders show them.
        let degrees = [
            settings.achromatic_tint_hue,
            settings.red_hue,
            settings.green_hue,
            settings.blue_hue,
        ]
        .map(|v| (v.to_degrees() * 10.0).round() / 10.0);
        assert_eq!(degrees, [33.2, 9.5, -8.2, 13.1]);
        let purities = [
            settings.achromatic_tint_purity,
            settings.red_purity,
            settings.green_purity,
            settings.blue_purity,
        ];
        assert_eq!(purities, [0.134, 0.843, 1.235, 0.82]);
    }

    #[test]
    fn primaries_inputs_come_through_the_operation_as_from_the_setup() {
        let case = cases::find("primaries").unwrap();
        let settings = primaries_settings(case.xmp).unwrap();
        let setup = primaries::prepare(&settings, &RgbSpace::LINEAR_REC2020);
        let inputs = kernel_inputs(case).unwrap().unwrap();
        assert_eq!(inputs.params, setup.params());
        assert!(inputs.tables.is_empty());
        assert_eq!(gradient_parameters(case).len(), 4);
        for index in 0..4 {
            assert_ne!(
                perturbed_inputs(case, index, 1e-3).unwrap(),
                inputs,
                "slot {index}"
            );
        }
    }

    #[test]
    fn the_sweep_blind_parameters_are_the_primaries_a_light_s_x_a_black_at_0_and_two_warps() {
        // The synthetic sweep skips them; the cases check them, the primaries' all four
        // slots.
        let mut blind = Vec::new();
        for case in cases::CASES {
            for name in gradient_parameters(case) {
                if let Some(reason) = sweep_blind(case, name) {
                    assert!(!reason.is_empty());
                    blind.push((case.name, *name));
                }
            }
        }
        assert_eq!(
            blind,
            [
                ("primaries", "red_hue"),
                ("primaries", "green_purity"),
                ("rgblevels-average", "black"),
                ("channelmixerrgb-from-wb-unprepared", "x"),
                ("lens-dng", "cor_dist_ft"),
                ("lens-panasonic-s5m2", "cor_dist_ft"),
            ]
        );
    }
}
