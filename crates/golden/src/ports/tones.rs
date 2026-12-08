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

//! Tones' gradient cases (decision 131): Apertrust's own operation, with no darktable
//! sidecar, so each case's shifts are named here by the case's name. The gradient is
//! taken against the four shifts, in EV, the order of `tones_backward`'s output.

use anyhow::{Result, bail};
use apertrust_operations::tones::{self, Shifts};
use apertrust_plugin::ParamValues;

use crate::cases::Case;

/// A Tones case's shifts: every slider at 0, where the gain's derivative is its branch's
/// `ln 2`, or each moved, Highlights and Blacks down, Shadows and Whites up.
pub(super) fn tones_shifts(case: &Case) -> Result<Shifts> {
    Ok(match case.name {
        "tones" => Shifts::default(),
        "tones-mixed" => Shifts {
            highlights: -1.5,
            shadows: 2.0,
            whites: 0.5,
            blacks: -1.0,
        },
        other => bail!("no Tones case {other}"),
    })
}

/// The case's values with shift `index` moved by `delta`.
pub(super) fn tones_perturbed(case: &Case, index: usize, delta: f32) -> Result<ParamValues> {
    let mut shifts = tones_shifts(case)?;
    match index {
        0 => shifts.highlights += delta,
        1 => shifts.shadows += delta,
        2 => shifts.whites += delta,
        3 => shifts.blacks += delta,
        _ => bail!("no tones gradient parameter {index}"),
    }
    Ok(tones::values(&shifts))
}

#[cfg(test)]
mod tests {
    use crate::cases;
    use crate::ports::{gradient_parameters, perturbed_values, plan_values};

    #[test]
    fn each_tones_case_moves_each_shift_alone() {
        for case in cases::OWN.iter().filter(|case| case.operation == "tones") {
            assert!(case.is_own());
            assert_eq!(
                gradient_parameters(case),
                ["highlights", "shadows", "whites", "blacks"]
            );
            let values = plan_values(case).unwrap().unwrap();
            for (index, name) in gradient_parameters(case).iter().enumerate() {
                let moved = perturbed_values(case, index, 1e-3).unwrap();
                assert_eq!(moved.float(name), values.float(name) + 1e-3);
                for other in gradient_parameters(case).iter().filter(|o| *o != name) {
                    assert_eq!(moved.float(other), values.float(other));
                }
            }
        }
    }
}
