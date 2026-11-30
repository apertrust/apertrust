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

//! darktable's `flip` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Result, ensure};
use apertrust_plugin::ParamValues;

use super::words;
use crate::xmp::module_params;

/// Orientation's one parameter from darktable's params version 2, its
/// `dt_image_orientation_t` as an `int32`: the schema's choice is darktable's value plus
/// one, auto (-1) the first. Version 1 is not supported: darktable merges it with the
/// image's orientation as it loads it (`legacy_params`).
pub(super) fn flip_values(xmp: &str) -> Result<ParamValues> {
    let params = module_params(xmp, "flip")?;
    ensure!(
        params.version == 2,
        "flip params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 4,
        "flip v2 params are {} bytes, expected 4",
        params.bytes.len()
    );
    let orientation = i32::from_le_bytes(words(&params.bytes)[0]);
    ensure!(
        (-1..=7).contains(&orientation),
        "flip orientation {orientation} is not darktable's"
    );
    let mut values = ParamValues::new();
    values.set(
        "orientation",
        apertrust_plugin::Value::Choice((orientation + 1) as u32),
    );
    Ok(values)
}
