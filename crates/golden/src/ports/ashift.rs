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

//! darktable's `ashift` parameters, as the golden cases' sidecars store them, as the
//! values of Apertrust's plan, and the warp interpolator a case's darktable settings
//! name.

use anyhow::{Result, bail};
use apertrust_plugin::{ParamValues, Value, WarpInterpolator};

use super::words;
use crate::cases::Case;
use crate::xmp::module_params;

/// The parameters rotate and perspective's derivative entry points take, in order
/// (`docs/ports/ashift.md`, Gradients).
const SLOTS: [&str; 4] = ["rotation", "lensshift_v", "lensshift_h", "shear"];

/// The slots a rotate and perspective case's gradient check moves: none. Every case's
/// output shows the warped photo's edge, past which a pixel is 0; moving a slot moves the
/// edge, and the pixels it crosses jump, a term the sum of the whole image's finite
/// differences sees at any step and no per-pixel derivative carries. So the derivatives
/// are checked per pixel where every position lies inside the photo, in
/// `crates/op/ashift/tests/gpu.rs` (`the_derivatives_are_finite_differences_inside_the_photo`),
/// as the golden-tests skill checks a parameter the loss cannot resolve.
pub(super) const ASHIFT_GRADIENT: [&str; 0] = [];

/// darktable's preference the warp interpolator is read from, as a case's `conf` sets it.
const WARP_INTERPOLATOR: &str = "plugins/lighttable/export/pixel_interpolator_warp=";

/// The schema's values from darktable's params, versions 4 and 5, as `legacy_params`
/// migrates version 4 (`ashift.c:601-646`): its fields kept, its `toggle` dropped. The
/// crop mode and version 5's drawn lines are the tool's, no parameter of the operation
/// (decision 126), so they are read past and left out.
pub(super) fn ashift_values(xmp: &str) -> Result<ParamValues> {
    let params = module_params(xmp, "ashift")?;
    // Version 4: eight floats, mode, toggle and crop mode, the four margins. Version 5:
    // eight floats, mode and crop mode, the margins, 200 floats of drawn lines, their
    // count and the quad's eight floats.
    let (size, margins) = match params.version {
        4 => (60, 11),
        5 => (892, 10),
        version => bail!("ashift params version {version} is not supported"),
    };
    let found = params.bytes.len();
    if found != size {
        bail!(
            "ashift v{} params are {found} bytes, expected {size}",
            params.version
        );
    }
    let word = words(&params.bytes);
    let float = |i: usize| f32::from_le_bytes(word[i]);
    let mut values = ParamValues::new();
    for (i, name) in [
        "rotation",
        "lensshift_v",
        "lensshift_h",
        "shear",
        "f_length",
        "crop_factor",
        "orthocorr",
        "aspect",
    ]
    .into_iter()
    .enumerate()
    {
        values.set(name, Value::Float(float(i)));
    }
    let mode = i32::from_le_bytes(word[8]);
    if !(0..=1).contains(&mode) {
        bail!("ashift lens model {mode} is not darktable's");
    }
    values.set("mode", Value::Choice(mode as u32));
    for (i, name) in ["cl", "cr", "ct", "cb"].into_iter().enumerate() {
        values.set(name, Value::Float(float(margins + i)));
    }
    Ok(values)
}

/// A rotate and perspective case's values with slot `index` moved by `delta`, in
/// the schema's units, the kernel's: degrees for the rotation. No case names a slot.
pub(super) fn ashift_perturbed(xmp: &str, index: usize, delta: f32) -> Result<ParamValues> {
    let mut values = ashift_values(xmp)?;
    let Some(name) = SLOTS.get(index) else {
        bail!("no ashift gradient parameter {index}");
    };
    values.set(name, Value::Float(values.float(name) + delta));
    Ok(values)
}

/// The warp interpolator a case's darktable settings name, as darktable looks it up by
/// name (`dt_interpolation_new`), bicubic, darktable's default, where they name none.
pub fn warp_interpolator(case: &Case) -> WarpInterpolator {
    let named = case
        .conf
        .iter()
        .find_map(|conf| conf.strip_prefix(WARP_INTERPOLATOR));
    match named {
        Some("bilinear") => WarpInterpolator::Bilinear,
        Some("lanczos2") => WarpInterpolator::Lanczos2,
        Some("lanczos3") => WarpInterpolator::Lanczos3,
        _ => WarpInterpolator::Bicubic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_values, plan_values};
    use crate::xmp::set_params_and_version;

    /// Test 0018's values, as its version 4 blob stores them: the sliders' decimals as
    /// darktable's GUI left them, 1.1400013 for 1.14.
    fn test_0018() -> ParamValues {
        let mut values = ParamValues::new();
        for (name, value) in [
            ("rotation", f32::from_bits(0x3f91_eb90)),
            ("lensshift_v", f32::from_bits(0x3db2_2d10)),
            ("lensshift_h", f32::from_bits(0xbde3_53f8)),
            ("shear", f32::from_bits(0x3d75_c28c)),
            ("f_length", 100.0),
            ("crop_factor", 1.0),
            ("orthocorr", 100.0),
            ("aspect", 1.0),
            ("cl", 0.0),
            ("cr", 1.0),
            ("ct", 0.0),
            ("cb", 1.0),
        ] {
            values.set(name, Value::Float(value));
        }
        values.set("mode", Value::Choice(0));
        values
    }

    #[test]
    fn versions_4_and_5_of_test_0018_read_as_its_values() {
        let case = cases::find("ashift").unwrap();
        assert_eq!(module_params(case.xmp, "ashift").unwrap().version, 4);
        let v4 = ashift_values(case.xmp).unwrap();
        assert_eq!(v4, test_0018());
        assert!((v4.float("rotation") - 1.14).abs() < 2e-6);
        // The same values in version 5's layout, the case's own sidecar.
        let v5 = cases::find("ashift-v5").unwrap();
        assert_eq!(module_params(v5.xmp, "ashift").unwrap().version, 5);
        assert_eq!(ashift_values(v5.xmp).unwrap(), v4);
        // The edited sidecars.
        let read = |name: &str| ashift_values(cases::find(name).unwrap().xmp).unwrap();
        let crop = read("ashift-crop");
        assert_eq!(
            ["cl", "cr", "ct", "cb"].map(|m| crop.float(m)),
            [0.05, 0.93, 0.04, 0.97]
        );
        let specific = read("ashift-specific");
        assert_eq!(specific.choice("mode"), 1);
        assert_eq!(
            ["f_length", "crop_factor", "aspect"].map(|m| specific.float(m)),
            [24.0, 1.6, 1.25]
        );
        let rotate = read("ashift-rotate");
        assert_eq!(SLOTS.map(|m| rotate.float(m)), [-30.0, 0.0, 0.0, 0.0]);
        // Another version, or a blob of another size, is refused.
        let bytes = module_params(case.xmp, "ashift").unwrap().bytes;
        let v3 = set_params_and_version(case.xmp, "ashift", 3, &bytes).unwrap();
        assert!(ashift_values(&v3).is_err());
        let short = set_params_and_version(case.xmp, "ashift", 5, &bytes).unwrap();
        assert!(ashift_values(&short).is_err());
    }

    #[test]
    fn every_case_runs_as_a_plan_with_its_interpolator() {
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "ashift")
        {
            assert!(plan_values(case).unwrap().is_some(), "{}", case.name);
            assert!(kernel_inputs(case).unwrap().is_none(), "{}", case.name);
            let interpolator = warp_interpolator(case);
            let expected = match case.name {
                "ashift-bilinear" => WarpInterpolator::Bilinear,
                "ashift-lanczos2" => WarpInterpolator::Lanczos2,
                "ashift-lanczos3" => WarpInterpolator::Lanczos3,
                _ => WarpInterpolator::Bicubic,
            };
            assert_eq!(interpolator, expected, "{}", case.name);
            assert!(gradient_parameters(case).is_empty(), "{}", case.name);
            let moved = perturbed_values(case, 0, 1e-3).unwrap();
            let values = plan_values(case).unwrap().unwrap();
            assert_eq!(moved.float("rotation"), values.float("rotation") + 1e-3);
            assert!(perturbed_values(case, 4, 1e-3).is_err());
        }
    }
}
