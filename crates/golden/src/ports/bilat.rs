// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2023  darktable developers (ported from src/iop/bilat.c)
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

//! darktable's `bilat` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, bail, ensure};
use apertrust_operations::bilat;
use apertrust_plugin::ParamValues;

use super::words;
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable's local contrast params, version 3, or an older version migrated as its
/// `legacy_params` does: version 1 has no mode or mid-tone range, version 2 no mid-tone
/// range, which both take as 0.2, and version 1 the bilateral grid.
fn bilat_from_params(version: u32, bytes: &[u8]) -> Result<bilat::Settings> {
    let expected = match version {
        1 => 12,
        2 => 16,
        3 => 20,
        v => bail!("bilat params version {v} is not supported"),
    };
    ensure!(
        bytes.len() == expected,
        "bilat v{version} params are {} bytes, expected {expected}",
        bytes.len()
    );
    let word = words(bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    // Version 1 starts at sigma_r; the others with the mode.
    let (mode, first) = if version == 1 {
        (bilat::Mode::BilateralGrid, 0)
    } else {
        let index = u32::from_le_bytes(word[0]);
        let mode = bilat::Mode::from_index(index)
            .with_context(|| format!("unknown bilat mode {index}"))?;
        (mode, 1)
    };
    Ok(bilat::Settings {
        mode,
        sigma_r: f(first),
        sigma_s: f(first + 1),
        detail: f(first + 2),
        midtone: if version == 3 { f(4) } else { 0.2 },
    })
}

pub(super) fn bilat_settings(xmp: &str) -> Result<bilat::Settings> {
    let params = module_params(xmp, "bilat")?;
    bilat_from_params(params.version, &params.bytes)
}

/// A local contrast case's values with gradient parameter `index` moved by `delta`, in
/// the schema's units, which are the kernel's: detail, shadows (`sigma_s`), highlights
/// (`sigma_r`), the mid-tone range.
pub(super) fn bilat_perturbed(xmp: &str, index: usize, delta: f32) -> Result<ParamValues> {
    let mut settings = bilat_settings(xmp)?;
    match index {
        0 => settings.detail += delta,
        1 => settings.sigma_s += delta,
        2 => settings.sigma_r += delta,
        3 => settings.midtone += delta,
        _ => bail!("no bilat gradient parameter {index}"),
    }
    Ok(bilat::values(&settings))
}

/// The parameters a local contrast case's gradient check moves (docs/ports/bilat.md,
/// Gradients): the bilateral grid's detail, which its grid does not depend on. The local
/// laplacian filter's parameters all feed its pyramid, which decision 15's derivatives
/// of `main` hold fixed, so they differ from finite differences of whole renders by
/// every level but the finest, and none is named.
pub(super) fn bilat_gradient(case: &Case) -> &'static [&'static str] {
    match bilat_settings(case.xmp).map(|settings| settings.mode) {
        Ok(bilat::Mode::BilateralGrid) => &["detail"],
        Ok(bilat::Mode::LocalLaplacian) | Err(_) => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, perturbed_values, plan_values};

    #[test]
    fn test_0002_reads_as_darktables_local_laplacian_defaults() {
        let case = cases::find("bilat").unwrap();
        assert_eq!(module_params(case.xmp, "bilat").unwrap().version, 3);
        assert_eq!(
            bilat_settings(case.xmp).unwrap(),
            bilat::Settings::default()
        );
        assert!(gradient_parameters(case).is_empty());
        let edited = cases::find("bilat-bilateral").unwrap();
        let settings = bilat_settings(edited.xmp).unwrap();
        assert_eq!(settings.mode, bilat::Mode::BilateralGrid);
        assert_eq!((settings.sigma_s, settings.sigma_r), (50.0, 20.0));
        assert_eq!(settings.detail, 1.0);
        assert_eq!(gradient_parameters(edited), ["detail"]);
        let values = plan_values(edited).unwrap().unwrap();
        assert_ne!(perturbed_values(edited, 0, 1e-3).unwrap(), values);
    }

    #[test]
    fn bilats_old_versions_migrate_as_darktables_legacy_params() {
        let bytes =
            |values: &[f32]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
        let v1 = bilat_from_params(1, &bytes(&[20.0, 50.0, 0.25])).unwrap();
        assert_eq!(
            v1,
            bilat::Settings {
                mode: bilat::Mode::BilateralGrid,
                sigma_r: 20.0,
                sigma_s: 50.0,
                detail: 0.25,
                midtone: 0.2,
            }
        );
        let mut v2 = 1_u32.to_le_bytes().to_vec();
        v2.extend(bytes(&[0.5, 0.6, 0.7]));
        assert_eq!(
            bilat_from_params(2, &v2).unwrap(),
            bilat::Settings {
                mode: bilat::Mode::LocalLaplacian,
                sigma_r: 0.5,
                sigma_s: 0.6,
                detail: 0.7,
                midtone: 0.2,
            }
        );
        assert!(bilat_from_params(3, &v2).is_err());
        assert!(bilat_from_params(4, &[]).is_err());
    }
}
