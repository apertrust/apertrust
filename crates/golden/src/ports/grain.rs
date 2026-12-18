// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2024  darktable developers (ported from src/iop/grain.c)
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

//! darktable's `grain` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, bail, ensure};
use apertrust_color::WorkingProfile;
use apertrust_operations::grain;

use super::{KernelInputs, words};
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_grain_params_t`: version 1, 12 bytes, `channel` (i32), `scale`
/// and `strength` (f32); version 2 adds `midtones_bias` (f32). `legacy_params` gives
/// version 1 a mid-tones bias of 0, "the same results as the old version". darktable's
/// `process()` ignores the channel, so it is only checked to be one of darktable's four.
pub(super) fn grain_settings(case: &Case) -> Result<grain::Settings> {
    let params = module_params(case.xmp, "grain")?;
    let expected = match params.version {
        1 => 12,
        2 => 16,
        v => bail!("grain params version {v} is not supported"),
    };
    ensure!(
        params.bytes.len() == expected,
        "grain v{} params are {} bytes, expected {expected}",
        params.version,
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let channel = i32::from_le_bytes(word[0]);
    ensure!((0..4).contains(&channel), "unknown grain channel {channel}");
    Ok(grain::Settings {
        scale: f(1),
        strength: f(2),
        midtones_bias: if params.version == 1 { 0.0 } else { f(3) },
        offset: grain::darktable_offset(case.image, grain_render_width(case.image)?),
    })
}

/// The width darktable renders a case's image at, its `roi_out->width` in an export at
/// full resolution, whose 0.3 times is the modulus of darktable's offset. A wrong width
/// gives an unrelated grain, which the case's ΔE shows at once.
fn grain_render_width(image: &str) -> Result<u32> {
    match image {
        "mire1.cr2" => Ok(3908),
        "hlrecovery.arw" => Ok(5492),
        _ => bail!("no darktable render width recorded for {image}"),
    }
}

/// The parameters a grain case's gradient check moves, and their names.
pub(super) struct GrainGradient {
    pub(super) names: &'static [&'static str],
    slots: [grain::Parameter; 3],
}

/// Every case checks the strength alone. The other two slots are not checked here
/// (docs/ports/grain.md, Gradients), and `crates/golden/tests/grain.rs` checks both:
///
/// - the mid-tones bias: a step of 1e-3 moves the paper response's table entries by
///   about 2e-6 L, below their f32 rounding, about 1e-5 L, which every pixel reading an
///   entry shares, so the forward pass's finite differences miss by 23% to 410% at the
///   cases' settings (a float32 emulation); on test 0059 the GPU's reverse mode,
///   -5.23353, equals float64 finite differences of darktable's whole formula, -5.23354;
/// - the scale: the loss's derivative is what is left of per-pixel terms of both signs,
///   2.4e4 times larger in total on test 0059, and the noise's jumps where it crosses
///   from one simplex to the next put errors of a few percent into its finite
///   differences, which a smaller step does not reduce (on test 0059, 2.4e-2 at a step
///   of 1e-3 and 1.2e-3 at 1e-2; on the synthetic sweep, the other way round).
const GRAIN_STRENGTH: GrainGradient = GrainGradient {
    names: &["strength"],
    slots: [
        grain::Parameter::Strength,
        grain::Parameter::MidtonesBias,
        grain::Parameter::Scale,
    ],
};

/// 100 ISO: none. Its grain is white noise at the synthetic sweep's pixels, so the
/// strength's derivative there, 1.0194 in float64 (the GPU's reverse mode 1.0201), is
/// what is left of per-pixel terms of both signs, and the f32 rounding of the sweep's
/// brightest levels, up to 4, puts 2.9e-2 into its finite differences at a step of
/// 1e-3, falling to 2.6e-3 at 3e-2 (docs/ports/grain.md, Gradients). On its own image
/// it passes at 1.1e-4.
const GRAIN_NONE: GrainGradient = GrainGradient {
    names: &[],
    ..GRAIN_STRENGTH
};

pub(super) fn grain_gradient(case: &Case) -> &'static GrainGradient {
    match case.name {
        "grain-fine" => &GRAIN_NONE,
        _ => &GRAIN_STRENGTH,
    }
}

pub(super) fn grain_prepare(case: &Case) -> Result<grain::Prepared> {
    // The references are rendered in darktable's default working space.
    let mut prepared = grain::prepare(&grain_settings(case)?, &WorkingProfile::linear_rec2020())?;
    prepared.gradient = grain_gradient(case).slots;
    Ok(prepared)
}

pub(super) fn grain_inputs(prepared: &grain::Prepared) -> KernelInputs {
    KernelInputs {
        params: prepared.params(),
        tables: vec![grain::permutation_table()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, gradient_step, kernel_inputs, perturbed_inputs};

    #[test]
    fn grain_test_0059_reads_as_darktable_stores_it() {
        let case = cases::find("grain").unwrap();
        assert_eq!(module_params(case.xmp, "grain").unwrap().version, 2);
        let settings = grain_settings(case).unwrap();
        // 6400 ISO, darktable's coarsest grain, one ulp below the f32 of 6400 / 213.2.
        assert_eq!(settings.scale.to_bits(), 0x41f0_266c);
        assert_eq!(settings.scale.next_up(), grain::scale_range().1);
        assert_eq!((settings.strength, settings.midtones_bias), (100.0, 100.0));
        assert_eq!(settings.offset, 758);
    }

    #[test]
    fn grain_version_1_has_no_midtones_bias() {
        let case = cases::find("grain-v1").unwrap();
        assert_eq!(module_params(case.xmp, "grain").unwrap().version, 1);
        let settings = grain_settings(case).unwrap();
        assert_eq!(settings.midtones_bias, 0.0);
        assert_eq!(settings.strength, 64.5);
        assert!((f64::from(settings.scale) * grain::SCALE_FACTOR - 1150.0).abs() < 1e-3);
    }

    #[test]
    fn grain_channels_are_read_and_ignored() {
        // darktable's process() applies every channel to lightness, so the channel only
        // has to be one of its four.
        let case = cases::find("grain").unwrap();
        let channel = |value: &str| {
            let xmp = case.xmp.replace(
                "darktable:params=\"020000006c26f0410000c842",
                &format!("darktable:params=\"{value}6c26f0410000c842"),
            );
            grain_settings(&Case {
                xmp: Box::leak(xmp.into_boxed_str()),
                ..*case
            })
        };
        let lightness = channel("02000000").unwrap();
        for hue_to_rgb in ["00000000", "01000000", "03000000"] {
            assert_eq!(channel(hue_to_rgb).unwrap(), lightness);
        }
        assert!(channel("04000000").is_err());
    }

    #[test]
    fn every_grain_case_has_kernel_inputs_and_its_gradient() {
        for case in cases::CASES.iter().filter(|case| case.operation == "grain") {
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(inputs.params.len(), grain::PARAMS_SIZE, "{}", case.name);
            assert_eq!(inputs.tables, [grain::permutation_table()], "{}", case.name);
            let gradient = grain_gradient(case);
            assert_eq!(gradient_parameters(case), gradient.names, "{}", case.name);
            let checked: &[&str] = if case.name == "grain-fine" {
                &[]
            } else {
                &["strength"]
            };
            assert_eq!(gradient.names, checked, "{}", case.name);
            let step = (case.name == "grain-agx").then_some(3e-2);
            assert_eq!(gradient_step(case), step, "{}", case.name);
            for (index, name) in gradient.names.iter().enumerate() {
                assert_eq!(gradient.slots[index].name(), *name, "{}", case.name);
                let moved = perturbed_inputs(case, index, 1e-3).unwrap();
                assert_ne!(moved, inputs, "{} slot {index}", case.name);
            }
        }
    }
}
