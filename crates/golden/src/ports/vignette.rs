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

//! darktable's `vignette` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, ensure};
use apertrust_operations::vignette::{self, Parameter};

use super::{KernelInputs, words};
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_vignette_params_t`, version 4: 44 bytes, `scale`,
/// `falloff_scale`, `brightness`, `saturation` and `center` x and y (f32), `autoratio`
/// (gboolean), `whratio` and `shape` (f32), `dithering` and `unbound` (i32).
pub(super) fn vignette_settings(xmp: &str) -> Result<vignette::Settings> {
    let params = module_params(xmp, "vignette")?;
    ensure!(
        params.version == 4,
        "vignette params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 44,
        "vignette v4 params are {} bytes, expected 44",
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    Ok(vignette::Settings {
        scale: f(0),
        falloff_scale: f(1),
        brightness: f(2),
        saturation: f(3),
        center: [f(4), f(5)],
        autoratio: int(6) != 0,
        whratio: f(7),
        shape: f(8),
        dithering: vignette::Dithering::from_darktable(int(9))
            .with_context(|| format!("unknown vignette dithering {}", int(9)))?,
        unbound: int(10) != 0,
    })
}

/// The parameters a vignette case's gradient check moves, and their names.
pub(super) struct VignetteGradient {
    pub(super) names: &'static [&'static str],
    slots: [Parameter; 4],
}

/// Test 0045: the brightness, the radii and the ratio.
///
/// No case checks the saturation here: the check's loss is the output's R + G + B, and
/// the saturation step keeps the channels' mean, so that loss's derivative with respect
/// to it is 0 but where clipping breaks the mean, and the check compares rounding noise
/// (docs/ports/vignette.md, Gradients). `crates/golden/tests/vignette.rs` checks it with
/// unequal channel weights.
const VIGNETTE_TEST_0045: VignetteGradient = VignetteGradient {
    names: &["brightness", "scale", "falloff_scale", "whratio"],
    slots: [
        Parameter::Brightness,
        Parameter::Scale,
        Parameter::FalloffScale,
        Parameter::Whratio,
    ],
};

/// The automatic ratio: the centre, the shape and the inner radius.
const VIGNETTE_AUTORATIO: VignetteGradient = VignetteGradient {
    names: &["center_x", "center_y", "shape", "scale"],
    slots: [
        Parameter::CenterX,
        Parameter::CenterY,
        Parameter::Shape,
        Parameter::Scale,
    ],
};

/// A ratio below 1: the ratio, the shape, the centre's y and the inner radius. Not the
/// centre's x: at shape 0.37 the vignette's sides are nearly straight columns, which a
/// step of the centre's x moves by 0.18 of the synthetic sweep's pixels, so a whole
/// column of the sweep often straddles the fall-off's kink, while the two sides'
/// contributions cancel in the total (docs/ports/vignette.md, Gradients).
const VIGNETTE_NARROW: VignetteGradient = VignetteGradient {
    names: &["whratio", "shape", "center_y", "scale"],
    slots: [
        Parameter::Whratio,
        Parameter::Shape,
        Parameter::CenterY,
        Parameter::Scale,
    ],
};

/// The star, a shape above 2, whose cusps on the centre's axes the centre would move
/// across pixels: the shape, the ratio and the radii.
const VIGNETTE_STAR: VignetteGradient = VignetteGradient {
    names: &["shape", "whratio", "scale", "falloff_scale"],
    slots: [
        Parameter::Shape,
        Parameter::Whratio,
        Parameter::Scale,
        Parameter::FalloffScale,
    ],
};

/// Clipped: the brightness and the fall-off's width, which leave the inner radius in
/// place. Moving the inner radius, the centre, the ratio or the shape moves the jump
/// darktable's gate makes for a value outside [0, 1] across pixels. The last two slots
/// are not checked.
const VIGNETTE_CLIPPED: VignetteGradient = VignetteGradient {
    names: &["brightness", "falloff_scale"],
    slots: [
        Parameter::Brightness,
        Parameter::FalloffScale,
        Parameter::Scale,
        Parameter::Saturation,
    ],
};

/// A white vignette, unclipped: the brightness, the radii and the shape. Not the centre:
/// a float64 emulation of the check gives its y 1.4e-2 on the synthetic sweep
/// (docs/ports/vignette.md, Gradients).
const VIGNETTE_WHITE: VignetteGradient = VignetteGradient {
    names: &["brightness", "scale", "falloff_scale", "shape"],
    slots: [
        Parameter::Brightness,
        Parameter::Scale,
        Parameter::FalloffScale,
        Parameter::Shape,
    ],
};

pub(super) fn vignette_gradient(case: &Case) -> &'static VignetteGradient {
    match case.name {
        "vignette-autoratio" => &VIGNETTE_AUTORATIO,
        "vignette-narrow" => &VIGNETTE_NARROW,
        "vignette-star" => &VIGNETTE_STAR,
        "vignette-clip" => &VIGNETTE_CLIPPED,
        "vignette-white" => &VIGNETTE_WHITE,
        _ => &VIGNETTE_TEST_0045,
    }
}

pub(super) fn vignette_prepare(case: &Case) -> Result<vignette::Prepared> {
    let mut prepared = vignette::prepare(&vignette_settings(case.xmp)?)?;
    prepared.gradient = vignette_gradient(case).slots;
    Ok(prepared)
}

pub(super) fn vignette_inputs(prepared: &vignette::Prepared) -> KernelInputs {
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
    fn vignette_test_0045_reads_as_darktable_stores_it() {
        let settings = vignette_settings(cases::find("vignette").unwrap().xmp).unwrap();
        assert_eq!(
            settings,
            vignette::Settings {
                scale: 69.4,
                falloff_scale: 32.08,
                brightness: -0.968,
                saturation: -0.82,
                center: [-0.116, 0.13],
                autoratio: false,
                whratio: 1.172,
                shape: 1.49,
                // Test 0045 dithers at 8 bits; the case has dithering off.
                dithering: vignette::Dithering::Off,
                unbound: true,
            }
        );
        let clip = vignette_settings(cases::find("vignette-clip").unwrap().xmp).unwrap();
        assert!(!clip.unbound && clip.brightness > 0.0);
    }

    #[test]
    fn every_vignette_case_has_kernel_inputs_and_its_gradient() {
        let mut checked = Vec::new();
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "vignette")
        {
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(inputs.params.len(), vignette::PARAMS_SIZE, "{}", case.name);
            let gradient = vignette_gradient(case);
            assert_eq!(gradient_parameters(case), gradient.names, "{}", case.name);
            for (index, name) in gradient.names.iter().enumerate() {
                assert_eq!(gradient.slots[index].name(), *name, "{}", case.name);
                let moved = perturbed_inputs(case, index, 1e-3).unwrap();
                assert_ne!(moved, inputs, "{} slot {index}", case.name);
                checked.push(gradient.slots[index]);
            }
        }
        // Every continuous parameter's gradient is checked on some case, but the
        // saturation's, which the check's loss cannot see.
        for parameter in Parameter::ALL {
            assert_eq!(
                checked.contains(&parameter),
                parameter != Parameter::Saturation,
                "{parameter:?}"
            );
        }
    }
}
