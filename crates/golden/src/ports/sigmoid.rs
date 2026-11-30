// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/sigmoid.c)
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

//! darktable's `sigmoid` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, bail, ensure};
use apertrust_color::RgbSpace;
use apertrust_operations::sigmoid::{self, ColorProcessing};

use super::{KernelInputs, words};
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_sigmoid_params_t`, versions 1 to 3, four-byte fields: version 1
/// has the curve, the colour processing and the hue preservation (6 fields), version 2
/// adds the insets, rotations and purity (13), version 3 the base primaries (14).
/// darktable's `legacy_params` copies an older version into zeroed version 3 params, so
/// the primaries are the working profile's, unmodified. darktable cannot read
/// version 4.
fn sigmoid_settings(xmp: &str) -> Result<sigmoid::Settings> {
    let params = module_params(xmp, "sigmoid")?;
    let fields = match params.version {
        1 => 6,
        2 => 13,
        3 => 14,
        v => bail!(
            "sigmoid params version {v} is not supported: the reference release reads up to 3"
        ),
    };
    ensure!(
        params.bytes.len() == 4 * fields,
        "sigmoid v{} params are {} bytes, expected {}",
        params.version,
        params.bytes.len(),
        4 * fields
    );
    let mut word = words(&params.bytes);
    word.resize(14, [0; 4]);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    Ok(sigmoid::Settings {
        middle_grey_contrast: f(0),
        contrast_skewness: f(1),
        display_white_target: f(2),
        display_black_target: f(3),
        color_processing: ColorProcessing::from_darktable(int(4))
            .with_context(|| format!("unknown sigmoid colour processing {}", int(4)))?,
        hue_preservation: f(5),
        inset: [f(6), f(8), f(10)],
        rotation: [f(7), f(9), f(11)],
        purity: f(12),
        base_primaries: sigmoid::BasePrimaries::from_darktable(int(13))
            .with_context(|| format!("unknown sigmoid base primaries {}", int(13)))?,
    })
}

pub(super) fn sigmoid_prepare(xmp: &str) -> Result<sigmoid::Prepared> {
    // The references are rendered in darktable's default working space.
    Ok(sigmoid::prepare(
        &sigmoid_settings(xmp)?,
        &RgbSpace::LINEAR_REC2020,
    ))
}

pub(super) fn sigmoid_inputs(prepared: &sigmoid::Prepared) -> KernelInputs {
    KernelInputs {
        params: prepared.params(),
        tables: Vec::new(),
    }
}

/// The kernel's gradient slots: its powers and target white, then what each colour
/// processing reads besides, the hue preservation or the target black (`sigmoid.slang`).
/// With RGB ratio the check's loss, R + G + B, cannot see the target black: it acts only
/// in the chroma compression, which keeps the channels' mean. Its slot is checked with
/// unequal channel weights in `tests/sigmoid.rs` instead.
pub(super) fn sigmoid_gradient(case: &Case) -> &'static [&'static str] {
    const PER_CHANNEL: [&str; 4] = [
        "film_power",
        "paper_power",
        "white_target",
        "hue_preservation",
    ];
    const RGB_RATIO: [&str; 3] = ["film_power", "paper_power", "white_target"];
    match sigmoid_settings(case.xmp).map(|settings| settings.color_processing) {
        Ok(ColorProcessing::PerChannel) => &PER_CHANNEL,
        Ok(ColorProcessing::RgbRatio) => &RGB_RATIO,
        Err(_) => &[],
    }
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::{ImageContext, ImageDesc, Operation};

    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_inputs};

    #[test]
    fn sigmoid_cases_read_as_darktable_stores_them() {
        let settings = |name: &str| sigmoid_settings(cases::find(name).unwrap().xmp).unwrap();
        let version = |name: &str| {
            module_params(cases::find(name).unwrap().xmp, "sigmoid")
                .unwrap()
                .version
        };
        // Test 0097: version 1, migrated with the primaries unmodified.
        let test_0097 = settings("sigmoid");
        assert_eq!(version("sigmoid"), 1);
        assert_eq!(
            test_0097,
            sigmoid::Settings {
                middle_grey_contrast: f32::from_bits(0x3fe4_dd30),
                contrast_skewness: f32::from_bits(0x3eb8_51ec),
                hue_preservation: f32::from_bits(0x424a_7ae2),
                ..sigmoid::Settings::default()
            }
        );
        // Test 0151 has two entries; the second, with no hue preservation, is active.
        assert_eq!(
            settings("sigmoid-no-hue-preservation"),
            sigmoid::Settings {
                hue_preservation: 0.0,
                ..test_0097
            }
        );
        // Test 0182 stores darktable's defaults as version 3.
        assert_eq!(version("sigmoid-default"), 3);
        assert_eq!(settings("sigmoid-default"), sigmoid::Settings::default());
        let ratio = settings("sigmoid-rgb-ratio");
        assert_eq!(ratio.color_processing, ColorProcessing::RgbRatio);
        assert_eq!(ratio.base_primaries, sigmoid::BasePrimaries::Srgb);
        let primaries = settings("sigmoid-primaries");
        assert_eq!(primaries.color_processing, ColorProcessing::PerChannel);
        assert_eq!(primaries.base_primaries, sigmoid::BasePrimaries::Srgb);
        assert!((primaries.purity - 0.4).abs() < 1e-6 && primaries.inset[2] == 0.2);
    }

    #[test]
    fn sigmoid_version_4_is_refused() {
        // darktable master's version 4 adds `white_target_from_output`; the reference release replaces it
        // with its defaults (tests 0183 and 0185).
        let case = cases::find("sigmoid-default").unwrap();
        let entry = |version: u32, params: &str| {
            format!("darktable:modversion=\"{version}\"\n      darktable:params=\"{params}\"")
        };
        let version_3 = "0000c03f000000000000c8426c09793c000000000000c842\
                         0000000000000000000000000000000000000000000000000000000000000000";
        let xmp = case.xmp.replace(
            &entry(3, version_3),
            &entry(4, &format!("{version_3}01000000")),
        );
        assert_ne!(xmp, case.xmp);
        assert!(sigmoid_settings(&xmp).is_err());
    }

    #[test]
    fn every_sigmoid_case_has_kernel_inputs_and_its_gradient() {
        let mut processings = Vec::new();
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "sigmoid")
        {
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(inputs.params.len(), sigmoid::PARAMS_SIZE, "{}", case.name);
            let settings = sigmoid_settings(case.xmp).unwrap();
            // The RGB ratio's target black has a slot, but the check's loss cannot see it.
            let named = match settings.color_processing {
                ColorProcessing::PerChannel => 4,
                ColorProcessing::RgbRatio => 3,
            };
            assert_eq!(gradient_parameters(case).len(), named, "{}", case.name);
            for index in 0..4 {
                let moved = perturbed_inputs(case, index, 1e-3).unwrap();
                assert_ne!(moved, inputs, "{} slot {index}", case.name);
            }
            // Through the operation, from schema values, as the engine would run it.
            let operation = sigmoid::Sigmoid;
            let params = operation
                .schema()
                .resolve(&sigmoid::values(&settings))
                .unwrap();
            let prepared = operation
                .prepare(&params, &ImageContext::full(1, 1), &ImageDesc::rgba(1, 1))
                .unwrap();
            assert_eq!(prepared.passes[0].params, inputs.params, "{}", case.name);
            processings.push(settings.color_processing);
        }
        // Both colour processings have a case.
        assert!(processings.contains(&ColorProcessing::PerChannel));
        assert!(processings.contains(&ColorProcessing::RgbRatio));
    }
}
