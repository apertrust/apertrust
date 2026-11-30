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

//! darktable's `exposure` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, bail, ensure};

use super::{KernelInputs, words};
use crate::xmp::module_params;

/// darktable `dt_iop_exposure_params_t`, versions 5 and 6: mode (i32), black, exposure,
/// deflicker percentile and target level (f32), then in version 6 a flag to compensate
/// the camera's exposure bias (i32).
pub(super) fn exposure(xmp: &str) -> Result<KernelInputs> {
    let params = module_params(xmp, "exposure")?;
    let expected = match params.version {
        5 => 20,
        6 => 24,
        v => bail!("exposure params version {v} is not supported"),
    };
    ensure!(
        params.bytes.len() == expected,
        "exposure v{} params are {} bytes, expected {expected}",
        params.version,
        params.bytes.len()
    );
    let word = words(&params.bytes);
    ensure!(
        i32::from_le_bytes(word[0]) == 0,
        "exposure deflicker mode is not ported"
    );
    if params.version == 6 && i32::from_le_bytes(word[5]) != 0 {
        bail!("exposure bias compensation needs EXIF data and is not ported");
    }
    // Kernel order: black, exposure.
    Ok(KernelInputs {
        params: [word[1], word[2]].concat(),
        tables: Vec::new(),
    })
}
