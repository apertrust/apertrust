// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2025-2026  darktable developers (ported from src/iop/agx.c)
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

//! darktable's `agx` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, bail, ensure};
use apertrust_color::RgbSpace;
use apertrust_operations::agx::{self, BasePrimaries};

use super::{KernelInputs, words};
use crate::xmp::module_params;

/// darktable `dt_iop_agx_params_t`, version 7: 36 four-byte fields. Versions 1 to 6
/// were unreleased, and darktable's `legacy_params` replaces them with the
/// scene-referred defaults whatever they hold. darktable cannot read version 8.
fn agx_settings(xmp: &str) -> Result<agx::Settings> {
    let params = module_params(xmp, "agx")?;
    match params.version {
        1..=6 => return Ok(agx::Settings::scene_referred_default()),
        7 => {}
        v => bail!("agx params version {v} is not supported: the reference release reads up to 7"),
    }
    agx_settings_v7(&params.bytes)
}

fn agx_settings_v7(bytes: &[u8]) -> Result<agx::Settings> {
    ensure!(
        bytes.len() == 144,
        "agx v7 params are {} bytes, expected 144",
        bytes.len()
    );
    let word = words(bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    let flag = |i: usize| match int(i) {
        0 => Ok(false),
        1 => Ok(true),
        v => bail!("agx boolean field {i} is {v}"),
    };
    let base = int(19);
    Ok(agx::Settings {
        look_lift: f(0),
        look_slope: f(1),
        look_brightness: f(2),
        look_saturation: f(3),
        look_original_hue_mix_ratio: f(4),
        range_black_relative_ev: f(5),
        range_white_relative_ev: f(6),
        // Field 7, dynamic range scaling, only drives darktable's pickers.
        curve_pivot_x: f(8),
        curve_pivot_y_linear_output: f(9),
        curve_contrast_around_pivot: f(10),
        curve_linear_ratio_below_pivot: f(11),
        curve_linear_ratio_above_pivot: f(12),
        curve_toe_power: f(13),
        curve_shoulder_power: f(14),
        curve_gamma: f(15),
        auto_gamma: flag(16)?,
        curve_target_display_black_ratio: f(17),
        curve_target_display_white_ratio: f(18),
        base_primaries: BasePrimaries::from_darktable(base)
            .with_context(|| format!("unknown agx base primaries {base}"))?,
        disable_primaries_adjustments: flag(20)?,
        inset: [f(21), f(23), f(25)],
        rotation: [f(22), f(24), f(26)],
        master_outset_ratio: f(27),
        master_unrotation_ratio: f(28),
        outset: [f(29), f(31), f(33)],
        unrotation: [f(30), f(32), f(34)],
        completely_reverse_primaries: flag(35)?,
    })
}

/// darktable's default `dynamic_range_scaling`, AgX v7's field 7.
const AGX_DYNAMIC_RANGE_SCALING: f32 = 0.1;

/// darktable `dt_iop_agx_params_t` version 7 for these settings, the inverse of
/// `agx_settings_v7`. Field 7, dynamic range scaling, gets darktable's default, since
/// only darktable's pickers read it.
pub fn agx_params_v7(settings: &agx::Settings) -> Vec<u8> {
    // Every field named, so a new one cannot be left out.
    let agx::Settings {
        look_lift,
        look_slope,
        look_brightness,
        look_saturation,
        look_original_hue_mix_ratio,
        range_black_relative_ev,
        range_white_relative_ev,
        curve_pivot_x,
        curve_pivot_y_linear_output,
        curve_contrast_around_pivot,
        curve_linear_ratio_below_pivot,
        curve_linear_ratio_above_pivot,
        curve_toe_power,
        curve_shoulder_power,
        curve_gamma,
        auto_gamma,
        curve_target_display_black_ratio,
        curve_target_display_white_ratio,
        base_primaries,
        disable_primaries_adjustments,
        inset,
        rotation,
        master_outset_ratio,
        master_unrotation_ratio,
        outset,
        unrotation,
        completely_reverse_primaries,
    } = *settings;
    let f = f32::to_le_bytes;
    let flag = |value: bool| i32::from(value).to_le_bytes();
    [
        f(look_lift),
        f(look_slope),
        f(look_brightness),
        f(look_saturation),
        f(look_original_hue_mix_ratio),
        f(range_black_relative_ev),
        f(range_white_relative_ev),
        f(AGX_DYNAMIC_RANGE_SCALING),
        f(curve_pivot_x),
        f(curve_pivot_y_linear_output),
        f(curve_contrast_around_pivot),
        f(curve_linear_ratio_below_pivot),
        f(curve_linear_ratio_above_pivot),
        f(curve_toe_power),
        f(curve_shoulder_power),
        f(curve_gamma),
        flag(auto_gamma),
        f(curve_target_display_black_ratio),
        f(curve_target_display_white_ratio),
        base_primaries.to_darktable().to_le_bytes(),
        flag(disable_primaries_adjustments),
        f(inset[0]),
        f(rotation[0]),
        f(inset[1]),
        f(rotation[1]),
        f(inset[2]),
        f(rotation[2]),
        f(master_outset_ratio),
        f(master_unrotation_ratio),
        f(outset[0]),
        f(unrotation[0]),
        f(outset[1]),
        f(unrotation[1]),
        f(outset[2]),
        f(unrotation[2]),
        flag(completely_reverse_primaries),
    ]
    .concat()
}

pub(super) fn agx_prepare(xmp: &str) -> Result<agx::Prepared> {
    // The references are rendered in darktable's default working space.
    Ok(agx::prepare(
        &agx_settings(xmp)?,
        &RgbSpace::LINEAR_REC2020,
    )?)
}

pub(super) fn agx_inputs(prepared: &agx::Prepared) -> KernelInputs {
    KernelInputs {
        params: prepared.params(),
        tables: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::kernel_inputs;

    #[test]
    fn darktable_defaults_match_the_scene_referred_default() {
        // Test 0186's AgX entry holds darktable's scene-referred defaults.
        let case = cases::find("agx-highlights").unwrap();
        assert_eq!(
            agx_settings(case.xmp).unwrap(),
            agx::Settings::scene_referred_default()
        );
    }

    #[test]
    fn unreleased_versions_become_the_defaults() {
        let case = cases::find("agx-default").unwrap();
        assert_eq!(module_params(case.xmp, "agx").unwrap().version, 4);
        assert_eq!(
            agx_settings(case.xmp).unwrap(),
            agx::Settings::scene_referred_default()
        );
    }

    #[test]
    fn version_8_is_refused() {
        let case = cases::find("agx-highlights").unwrap();
        let xmp = case
            .xmp
            .replace("darktable:modversion=\"7\"", "darktable:modversion=\"8\"");
        assert!(agx_settings(&xmp).is_err());
    }

    #[test]
    fn agx_v7_params_round_trip() {
        // darktable's own bytes for its defaults, test 0186's entry, come back unchanged.
        let case = cases::find("agx-highlights").unwrap();
        let darktable = module_params(case.xmp, "agx").unwrap();
        assert_eq!(darktable.version, 7);
        assert_eq!(
            agx_params_v7(&agx_settings_v7(&darktable.bytes).unwrap()),
            darktable.bytes
        );
        // Settings off their defaults in every kind of field come back as they were.
        let moved = agx::Settings {
            look_slope: 1.25,
            auto_gamma: true,
            base_primaries: BasePrimaries::DisplayP3,
            inset: [0.1, 0.2, 0.3],
            unrotation: [-0.01, 0.02, -0.03],
            completely_reverse_primaries: true,
            ..agx::Settings::scene_referred_default()
        };
        let bytes = agx_params_v7(&moved);
        assert_eq!(bytes.len(), 144);
        assert_eq!(agx_settings_v7(&bytes).unwrap(), moved);
    }

    #[test]
    fn every_agx_case_has_kernel_inputs() {
        for case in cases::CASES.iter().filter(|case| case.operation == "agx") {
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(inputs.params.len(), agx::PARAMS_SIZE, "{}", case.name);
        }
    }
}
