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

//! darktable's `soften` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, ensure};
use apertrust_operations::soften;

use super::words;
use crate::xmp::module_params;

/// darktable's soften params, version 1, its only one: size, saturation, brightness and
/// amount (the mix).
pub(super) fn soften_settings(xmp: &str) -> Result<soften::Settings> {
    let params = module_params(xmp, "soften")?;
    ensure!(
        params.version == 1,
        "soften params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 16,
        "soften v1 params are {} bytes, expected 16",
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    Ok(soften::Settings {
        size: f(0),
        saturation: f(1),
        brightness: f(2),
        amount: f(3),
    })
}

/// The parameters a soften case's gradient check moves (docs/ports/soften.md,
/// Gradients): the amount, which only `main` reads, so its derivative is the whole
/// render's (decision 11). The saturation and the brightness feed the whole-image
/// passes, whose result decision 15's derivatives of `main` hold fixed, and the size's
/// radius is a whole number, so neither is named.
pub(super) const SOFTEN_GRADIENT: [&str; 1] = ["amount"];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, perturbed_values, plan_values};

    #[test]
    fn test_0051_reads_as_its_soften() {
        let case = cases::find("soften").unwrap();
        assert_eq!(module_params(case.xmp, "soften").unwrap().version, 1);
        assert_eq!(
            soften_settings(case.xmp).unwrap(),
            soften::Settings {
                size: 33.0,
                saturation: 100.0,
                brightness: 0.5,
                amount: 75.0,
            }
        );
        assert_eq!(gradient_parameters(case), ["amount"]);
        let values = plan_values(case).unwrap().unwrap();
        let moved = perturbed_values(case, 0, 1e-3).unwrap();
        assert_ne!(moved, values);
        assert_eq!(moved.float("amount"), 75.0 + 1e-3);
        assert!(perturbed_values(case, 1, 1e-3).is_err());
    }
}
