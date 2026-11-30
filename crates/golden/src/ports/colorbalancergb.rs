// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/colorbalancergb.c)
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

//! darktable's `colorbalancergb` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, bail, ensure};
use apertrust_operations::colorbalancergb::{self, SaturationFormula, Settings};
use apertrust_plugin::{ImageContext, ImageDesc, Operation};

use super::{KernelInputs, words};
use crate::xmp::module_params;

/// darktable `dt_iop_colorbalancergb_params_t`, versions 1 to 5. Each version appends
/// fields; darktable's upgrade fills the missing ones as below, picks the JzAzBz
/// saturation formula for every version before 5, and divides version 1's global
/// saturation by 100.
pub(super) fn color_balance_settings(xmp: &str) -> Result<Settings> {
    let params = module_params(xmp, "colorbalancergb")?;
    let expected_words = match params.version {
        1 => 24,
        2 => 28,
        3 => 29,
        4 => 32,
        5 => 33,
        v => bail!("colorbalancergb params version {v} is not supported"),
    };
    let word = words(&params.bytes);
    ensure!(
        word.len() == expected_words && params.bytes.len() % 4 == 0,
        "colorbalancergb v{} params are {} bytes, expected {}",
        params.version,
        params.bytes.len(),
        expected_words * 4
    );
    let f = |i: usize, default: f32| word.get(i).map_or(default, |w| f32::from_le_bytes(*w));

    Ok(Settings {
        shadows_y: f(0, 0.0),
        shadows_c: f(1, 0.0),
        shadows_h: f(2, 0.0),
        midtones_y: f(3, 0.0),
        midtones_c: f(4, 0.0),
        midtones_h: f(5, 0.0),
        highlights_y: f(6, 0.0),
        highlights_c: f(7, 0.0),
        highlights_h: f(8, 0.0),
        global_y: f(9, 0.0),
        global_c: f(10, 0.0),
        global_h: f(11, 0.0),
        shadows_weight: f(12, 1.0),
        white_fulcrum: f(13, 0.0),
        highlights_weight: f(14, 1.0),
        chroma_shadows: f(15, 0.0),
        chroma_highlights: f(16, 0.0),
        chroma_global: f(17, 0.0),
        chroma_midtones: f(18, 0.0),
        saturation_global: if params.version == 1 {
            f(19, 0.0) / 100.0
        } else {
            f(19, 0.0)
        },
        saturation_highlights: f(20, 0.0),
        saturation_midtones: f(21, 0.0),
        saturation_shadows: f(22, 0.0),
        hue_angle: f(23, 0.0),
        brilliance_global: f(24, 0.0),
        brilliance_highlights: f(25, 0.0),
        brilliance_midtones: f(26, 0.0),
        brilliance_shadows: f(27, 0.0),
        mask_grey_fulcrum: f(28, 0.1845),
        vibrance: f(29, 0.0),
        grey_fulcrum: f(30, 0.1845),
        contrast: f(31, 0.0),
        saturation_formula: match word.get(32).map(|w| i32::from_le_bytes(*w)) {
            None | Some(0) => SaturationFormula::JzAzBz,
            Some(1) => SaturationFormula::Ucs,
            Some(v) => bail!("unknown colorbalancergb saturation formula {v}"),
        },
    })
}

/// Through the operation's `prepare`, as the engine runs it, from the settings as
/// parameter values checked against its schema. Its working space, linear Rec2020, is
/// darktable's default, the references'.
pub(super) fn color_balance_inputs(settings: &Settings) -> Result<KernelInputs> {
    let operation = colorbalancergb::ColorBalanceRgb;
    let params = operation
        .schema()
        .resolve(&colorbalancergb::values(settings))?;
    // A per-pixel operation: the image's size reaches neither its uniforms nor its table.
    let prepared = operation.prepare(&params, &ImageContext::full(1, 1), &ImageDesc::rgba(1, 1))?;
    let [pass] = <[_; 1]>::try_from(prepared.passes)
        .map_err(|passes| anyhow::anyhow!("colorbalancergb prepared {} passes", passes.len()))?;
    Ok(KernelInputs {
        params: pass.params,
        tables: pass.tables,
    })
}

#[cfg(test)]
mod tests {
    use apertrust_color::WorkingProfile;

    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_inputs};

    #[test]
    fn colorbalancergb_inputs_come_through_the_operation_as_from_the_setup() {
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "colorbalancergb")
        {
            let settings = color_balance_settings(case.xmp).unwrap();
            let setup =
                colorbalancergb::prepare(&settings, &WorkingProfile::linear_rec2020()).unwrap();
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(inputs.params, setup.params, "{}", case.name);
            assert_eq!(inputs.tables, [setup.table()], "{}", case.name);
            for index in 0..gradient_parameters(case).len() {
                assert_ne!(
                    perturbed_inputs(case, index, 1e-3).unwrap(),
                    inputs,
                    "{} slot {index}",
                    case.name
                );
            }
        }
    }

    #[test]
    fn each_colorbalancergb_case_keeps_its_saturation_formula() {
        // Test 0083 is params version 4, which darktable's legacy_params, and so this module,
        // gives JzAzBz whatever the schema's default; test 0093 is version 5 with
        // darktable UCS, the default.
        for (name, version, formula) in [
            ("colorbalancergb", 4, SaturationFormula::JzAzBz),
            ("colorbalancergb-ucs", 5, SaturationFormula::Ucs),
        ] {
            let case = cases::find(name).unwrap();
            let params = module_params(case.xmp, "colorbalancergb").unwrap();
            assert_eq!(params.version, version, "{name}");
            let settings = color_balance_settings(case.xmp).unwrap();
            assert_eq!(settings.saturation_formula, formula, "{name}");
        }
        let ucs = color_balance_settings(cases::find("colorbalancergb-ucs").unwrap().xmp).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(ucs.chroma_global, 0.3) && near(ucs.saturation_global, 0.3));
        assert!(near(ucs.saturation_shadows, 0.5) && near(ucs.brilliance_highlights, 0.1));
        assert!(near(ucs.vibrance, 0.2) && ucs.contrast == 0.0);
    }

    #[test]
    fn colorbalancergb_version_1_divides_global_saturation_by_100() {
        // Test 0083's version 4 fields, cut to version 1's 24, as darktable reads them.
        let case = cases::find("colorbalancergb").unwrap();
        let v4 = module_params(case.xmp, "colorbalancergb").unwrap();
        assert_eq!(v4.version, 4);
        let xmp =
            crate::xmp::set_params_and_version(case.xmp, "colorbalancergb", 1, &v4.bytes[..24 * 4])
                .unwrap();
        let (old, new) = (
            color_balance_settings(case.xmp).unwrap(),
            color_balance_settings(&xmp).unwrap(),
        );
        assert_eq!(new.saturation_global, old.saturation_global / 100.0);
        assert_eq!(new.hue_angle, old.hue_angle);
        assert_eq!(new.brilliance_global, 0.0);
        assert_eq!(new.contrast, 0.0);
        assert_eq!(new.grey_fulcrum, 0.1845);
        assert_eq!(new.saturation_formula, SaturationFormula::JzAzBz);
    }
}
