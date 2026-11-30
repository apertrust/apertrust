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

//! darktable's `bloom` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, bail, ensure};
use apertrust_operations::bloom;
use apertrust_plugin::ParamValues;

use super::words;
use crate::xmp::module_params;

/// darktable's bloom params, version 1, its only one: size, threshold and strength.
pub(super) fn bloom_settings(xmp: &str) -> Result<bloom::Settings> {
    let params = module_params(xmp, "bloom")?;
    ensure!(
        params.version == 1,
        "bloom params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 12,
        "bloom v1 params are {} bytes, expected 12",
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    Ok(bloom::Settings {
        size: f(0),
        threshold: f(1),
        strength: f(2),
    })
}

/// The parameters a bloom case's gradient check moves (docs/ports/bloom.md, Gradients):
/// none, since a slot is exact or not declared (decision 11). `main` carries the strength's derivative for the pixels past the threshold, but
/// finite differences of whole renders also see the pixels whose scaled lightness
/// crosses it, which on test 0050 make the strength's derivative 3.8 times `main`'s, at
/// every step from 1e-3 to 0.1; on the synthetic sweep a step of 1e-3 happens to cross
/// none, and larger ones put the gap at 15%. The threshold's derivative is all
/// crossings, and the size's radius a whole number. `crates/golden/tests/bloom.rs`
/// checks the strength's derivative where no pixel crosses, on an image with none near
/// the threshold and with the threshold moved in proportion to the lights.
pub(super) const BLOOM_GRADIENT: [&str; 0] = [];

/// A bloom case's values with gradient parameter `index` moved by `delta`, in the
/// schema's units, which are the kernel's: the strength, slot 0 of its derivative entry
/// points, which no case names.
pub(super) fn bloom_perturbed(xmp: &str, index: usize, delta: f32) -> Result<ParamValues> {
    let mut settings = bloom_settings(xmp)?;
    match index {
        0 => settings.strength += delta,
        _ => bail!("no bloom gradient parameter {index}"),
    }
    Ok(bloom::values(&settings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, perturbed_values, plan_values};

    #[test]
    fn test_0050_reads_as_its_bloom() {
        let case = cases::find("bloom").unwrap();
        assert_eq!(module_params(case.xmp, "bloom").unwrap().version, 1);
        assert_eq!(
            bloom_settings(case.xmp).unwrap(),
            bloom::Settings {
                size: 40.0,
                threshold: 85.0,
                strength: 70.0,
            }
        );
        assert!(gradient_parameters(case).is_empty());
        let values = plan_values(case).unwrap().unwrap();
        assert_ne!(perturbed_values(case, 0, 1e-3).unwrap(), values);
        assert!(perturbed_values(case, 1, 1e-3).is_err());
    }
}
