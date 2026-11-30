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

//! darktable's `colorin` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, ensure};
use apertrust_plugin::ParamValues;

use crate::xmp::module_params;

/// colorin's parameters from darktable's `dt_iop_colorin_params_t`, versions 6 and 7, one
/// layout (version 7 only resolves an invalid working profile, which the operation
/// refuses as not ported anyway): the input profile's type, a file name of 512 bytes, the
/// intent, gamut clipping, blue mapping, the working profile's type and its file name.
/// The schema's profile choices are darktable's values; it has no file names.
pub(super) fn colorin_values(xmp: &str) -> Result<ParamValues> {
    use apertrust_plugin::Value;
    let params = module_params(xmp, "colorin")?;
    ensure!(
        matches!(params.version, 6 | 7),
        "colorin params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 1044,
        "colorin v{} params are {} bytes, expected 1044",
        params.version,
        params.bytes.len()
    );
    let int = |at: usize| i32::from_le_bytes(params.bytes[at..at + 4].try_into().unwrap());
    let choice = |at: usize| u32::try_from(int(at)).context("a negative colorin choice");
    let mut values = ParamValues::new();
    values.set("type", Value::Choice(choice(0)?));
    values.set("intent", Value::Choice(choice(516)?));
    values.set("normalize", Value::Choice(choice(520)?));
    values.set("blue_mapping", Value::Bool(int(524) != 0));
    values.set("type_work", Value::Choice(choice(528)?));
    Ok(values)
}

#[cfg(test)]
mod tests {
    use crate::cases;
    use crate::ports::{kernel_inputs, plan_values};

    /// Each colorin case runs as a plan with the standard matrix, linear Rec2020 to work
    /// in and its option: one clipping profile each, or blue mapping alone.
    #[test]
    fn every_colorin_case_sets_its_option() {
        use apertrust_operations::colorin::{GAMUT_CLIPPING, PROFILES};
        let mut seen = Vec::new();
        for case in cases::CASES.iter().filter(|c| c.operation == "colorin") {
            assert!(kernel_inputs(case).unwrap().is_none(), "{}", case.name);
            let values = plan_values(case).unwrap().unwrap();
            assert_eq!(PROFILES[values.choice("type") as usize], "standard_matrix");
            assert_eq!(PROFILES[values.choice("type_work") as usize], "lin_rec2020");
            assert_eq!(values.choice("intent"), 0);
            let normalize = GAMUT_CLIPPING[values.choice("normalize") as usize];
            let blue_mapping = values.flag("blue_mapping");
            assert!((normalize == "off") == blue_mapping, "{}", case.name);
            seen.push(if blue_mapping {
                "blue_mapping"
            } else {
                normalize
            });
        }
        seen.sort_unstable();
        assert_eq!(
            seen,
            [
                "adobe_rgb",
                "blue_mapping",
                "lin_rec2020",
                "lin_rec709",
                "srgb"
            ]
        );
    }
}
