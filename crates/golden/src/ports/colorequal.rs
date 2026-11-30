// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2022-2026  darktable developers (ported from src/iop/colorequal.c)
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

//! darktable's `colorequal` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, bail, ensure};
use apertrust_operations::colorequal;
use apertrust_plugin::ParamValues;

use super::words;
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_colorequal_params_t` from a case's sidecar, migrated to version 4
/// as its `legacy_params` does (docs/ports/colorequal.md, Parameter versions).
pub(super) fn colorequal_settings(xmp: &str) -> Result<colorequal::Settings> {
    let params = module_params(xmp, "colorequal")?;
    colorequal_from_params(params.version, &params.bytes)
}

/// darktable's color equalizer params, version 4 (32 four-byte fields: threshold,
/// smoothing_hue, contrast, white_level, chroma_size, param_size, use_filter as an int,
/// the saturation, hue and brightness nodes red to magenta, hue_shift) or version 1, the
/// same without hue_shift (124 bytes), which `legacy_params` takes through versions 2
/// and 3: hue_shift 0; the threshold 0.024, the saturation and brightness nodes brought
/// to 3/4 of their departure from 1; then the threshold raised by 0.1 and the contrast
/// `-5 · max(0, threshold - 0.024)`, 0. Versions 2 and 3 are refused: darktable's
/// migrations from them copy all but the last field, leaving hue_shift uninitialised.
fn colorequal_from_params(version: u32, bytes: &[u8]) -> Result<colorequal::Settings> {
    use colorequal::NODES;
    let expected = match version {
        1 => 124,
        4 => 128,
        v => bail!("colorequal params version {v} is not supported"),
    };
    ensure!(
        bytes.len() == expected,
        "colorequal v{version} params are {} bytes, expected {expected}",
        bytes.len()
    );
    let word = words(bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let nodes = |first: usize| -> [f32; NODES] { std::array::from_fn(|k| f(first + k)) };
    let mut settings = colorequal::Settings {
        threshold: f(0),
        smoothing_hue: f(1),
        contrast: f(2),
        white_level: f(3),
        chroma_size: f(4),
        param_size: f(5),
        use_filter: i32::from_le_bytes(word[6]) != 0,
        saturation: nodes(7),
        hue: nodes(15),
        brightness: nodes(23),
        hue_shift: if version == 4 { f(31) } else { 0.0 },
    };
    if version == 1 {
        // Version 2 to 3.
        settings.threshold = 0.024;
        let soften = |v: f32| 1.0 + 0.75 * (v - 1.0);
        settings.saturation = settings.saturation.map(soften);
        settings.brightness = settings.brightness.map(soften);
        // Version 3 to 4.
        let old = settings.threshold;
        settings.threshold = old + 0.1;
        settings.contrast = -5.0 * 0.0f32.max(old - 0.024);
    }
    Ok(settings)
}

/// The parameters a colour equalizer case's gradient check moves, in the order of its
/// derivative entry points' slots (docs/ports/colorequal.md, Gradients): the hue,
/// saturation and brightness curves' red nodes, exact without the guided filter. The
/// fourth slot, the white level, is exact too, but its whole-render total on test 0158
/// is what is left of per-pixel terms of both signs, which the near-grey pixels crossing
/// darktable's neutral threshold (chroma above `NORM_MIN`) outweigh in finite
/// differences at every step; the synthetic sweep resolves it at 1e-2, and
/// `crates/golden/tests/colorequal.rs` checks it on an image away from that threshold.
/// With the guided filter, every slot feeds the filter's whole-image passes as well as
/// `main`, so none is exact and the case names none (decision 11).
pub(super) fn colorequal_gradient(case: &Case) -> &'static [&'static str] {
    match colorequal_settings(case.xmp) {
        Ok(settings) if !settings.use_filter => &COLOREQUAL_GRADIENT[..3],
        _ => &[],
    }
}

const COLOREQUAL_GRADIENT: [&str; 4] = ["hue_red", "sat_red", "bright_red", "white_level"];

/// A colour equalizer case's values with gradient parameter `index` moved by `delta`, in
/// the schema's units, which are the kernel's: EV, degrees and the curves' values.
pub(super) fn colorequal_perturbed(xmp: &str, index: usize, delta: f32) -> Result<ParamValues> {
    let mut settings = colorequal_settings(xmp)?;
    match index {
        0 => settings.hue[0] += delta,
        1 => settings.saturation[0] += delta,
        2 => settings.brightness[0] += delta,
        3 => settings.white_level += delta,
        _ => bail!("no colorequal gradient parameter {index}"),
    }
    Ok(colorequal::values(&settings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, perturbed_values, plan_values};

    #[test]
    fn tests_0158_and_0159_read_as_version_1_migrated() {
        let guided = cases::find("colorequal").unwrap();
        let unguided = cases::find("colorequal-no-filter").unwrap();
        for case in [guided, unguided] {
            assert_eq!(module_params(case.xmp, "colorequal").unwrap().version, 1);
        }
        let soften = |v: f32| 1.0 + 0.75 * (v - 1.0);
        let settings = colorequal_settings(guided.xmp).unwrap();
        assert!(settings.use_filter);
        assert_eq!((settings.chroma_size, settings.param_size), (2.0, 25.0));
        assert_eq!(settings.white_level, 1.0);
        assert_eq!(settings.threshold, 0.024f32 + 0.1);
        assert_eq!((settings.contrast, settings.hue_shift), (0.0, 0.0));
        assert_eq!(settings.saturation[0], soften(1.3297));
        assert_eq!(settings.brightness[7], soften(0.6816));
        assert_eq!(settings.hue[0], 42.749985);
        assert!(gradient_parameters(guided).is_empty());

        // The second of 0158's two entries.
        let settings = colorequal_settings(unguided.xmp).unwrap();
        assert!(!settings.use_filter);
        assert_eq!((settings.chroma_size, settings.param_size), (5.0, 5.0));
        assert_eq!(settings.white_level, f32::from_bits(0x3f66_6668));
        assert_eq!(settings.hue[1], -101.69);
        assert_eq!(settings.saturation[2], soften(0.4813));
        assert_eq!(gradient_parameters(unguided), &COLOREQUAL_GRADIENT[..3]);
        let values = plan_values(unguided).unwrap().unwrap();
        for (index, name) in COLOREQUAL_GRADIENT.iter().enumerate() {
            let moved = perturbed_values(unguided, index, 0.125).unwrap();
            assert_eq!(moved.float(name) - values.float(name), 0.125, "{name}");
        }
        assert!(perturbed_values(unguided, 4, 1e-3).is_err());
        assert!(colorequal_from_params(2, &[0; 128]).is_err());
    }
}
