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

//! darktable's `hazeremoval` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, bail, ensure};
use apertrust_operations::hazeremoval;

use super::words;
use crate::xmp::module_params;

/// darktable `dt_iop_hazeremoval_params_t`, versions 1 to 3: strength and distance (f32),
/// then from version 2 `compatibility_mode` and from version 3 `adaptive` (gboolean).
/// `legacy_params` gives version 1 the compatibility mode and fixed windows, version 2
/// fixed windows. Neither is a setting of the port (`docs/ports/hazeremoval.md`,
/// Deliberate differences): fixed windows are darktable's adaptive ones at full
/// resolution, where the harness renders, and the compatibility mode's quick select,
/// which partitions wrongly, gives way to the exact selection a new instance uses, which
/// moves test 0026's A0 by about 2% (a mean ΔE2000 of 0.02 between darktable's two).
pub(super) fn hazeremoval_settings(xmp: &str) -> Result<hazeremoval::Settings> {
    let params = module_params(xmp, "hazeremoval")?;
    let size = match params.version {
        1 => 8,
        2 => 12,
        3 => 16,
        version => bail!("hazeremoval params version {version} is not supported"),
    };
    ensure!(
        params.bytes.len() == size,
        "hazeremoval v{} params are {} bytes, expected {size}",
        params.version,
        params.bytes.len()
    );
    let word = words(&params.bytes);
    Ok(hazeremoval::Settings {
        strength: f32::from_le_bytes(word[0]),
        distance: f32::from_le_bytes(word[1]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, plan_values};

    #[test]
    fn haze_removal_reads_every_params_version() {
        // Tests 0026 (version 1) and 0166 (version 2), as darktable stores them.
        let values = |name: &str| {
            let case = cases::find(name).unwrap();
            hazeremoval_settings(case.xmp).unwrap()
        };
        let v1 = module_params(cases::find("hazeremoval").unwrap().xmp, "hazeremoval").unwrap();
        assert_eq!(v1.version, 1);
        assert_eq!(
            values("hazeremoval"),
            hazeremoval::Settings {
                strength: 0.2,
                distance: 0.2
            }
        );
        assert_eq!(
            values("hazeremoval-v2"),
            hazeremoval::Settings {
                strength: 0.9,
                distance: 0.8
            }
        );
        // Version 3, with both flags, reads the same sliders.
        let case = cases::find("hazeremoval").unwrap();
        let v3: Vec<u8> = [
            0.4f32.to_le_bytes(),
            0.6f32.to_le_bytes(),
            [0; 4],
            [1, 0, 0, 0],
        ]
        .concat();
        let xmp = crate::xmp::set_params_and_version(case.xmp, "hazeremoval", 3, &v3).unwrap();
        let settings = hazeremoval_settings(&xmp).unwrap();
        assert_eq!((settings.strength, settings.distance), (0.4, 0.6));
        let v4 = crate::xmp::set_params_and_version(case.xmp, "hazeremoval", 4, &v3).unwrap();
        assert!(hazeremoval_settings(&v4).is_err());
        // Both cases run as one-instance plans, with the kernel's two gradient slots.
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "hazeremoval")
        {
            assert!(plan_values(case).unwrap().is_some());
            assert!(kernel_inputs(case).unwrap().is_none());
            assert_eq!(gradient_parameters(case), ["strength", "distance"]);
        }
    }
}
