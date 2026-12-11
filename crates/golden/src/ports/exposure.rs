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

use anyhow::{Result, ensure};
use apertrust_operations::exposure::Exposure;
use apertrust_plugin::darktable::DarktableParams;
use apertrust_plugin::{Operation, ParamValues};

use super::KernelInputs;
use crate::xmp::module_params;

/// The schema's values of the sidecar's exposure, read through the operation's decoder of
/// darktable's parameters, at any version darktable reads (decision 51).
fn exposure_values(xmp: &str) -> Result<ParamValues> {
    let params = module_params(xmp, "exposure")?;
    Ok(Exposure.darktable_params(&DarktableParams {
        version: params.version,
        bytes: params.bytes,
    })?)
}

/// The kernel's black and exposure, in manual mode with neither compensation: the kernel
/// runs alone, with no raw's histogram or camera to compute either from.
pub(super) fn exposure(xmp: &str) -> Result<KernelInputs> {
    let values = exposure_values(xmp)?;
    ensure!(
        values.choice("mode") == 0,
        "exposure's automatic mode needs the raw's histogram, which the case's kernel has not"
    );
    ensure!(
        !values.flag("compensate_exposure_bias"),
        "exposure bias compensation needs the camera's EXIF data, which the case's kernel has not"
    );
    ensure!(
        !values.flag("compensate_hilite_pres"),
        "highlight preservation compensation needs the camera's maker notes, which the case's \
         kernel has not"
    );
    // Kernel order: black, exposure.
    Ok(KernelInputs {
        params: [values.float("black"), values.float("exposure")]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect(),
        tables: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases::CASES;
    use crate::ports::kernel_inputs;

    /// The black and the exposure each exposure case renders: test 0001's +1 EV and black
    /// 0, stored at version 5.
    const RENDERED: &[(&str, [f32; 2])] = &[("exposure", [0.0, 1.0])];

    #[test]
    fn every_exposure_case_reads_through_the_decoder_as_it_renders() {
        let cases: Vec<_> = CASES
            .iter()
            .filter(|case| case.operation == "exposure")
            .collect();
        assert_eq!(cases.len(), RENDERED.len());
        for case in cases {
            let (_, rendered) = RENDERED
                .iter()
                .find(|(name, _)| *name == case.name)
                .unwrap_or_else(|| panic!("{} renders no listed parameters", case.name));
            let inputs = kernel_inputs(case).unwrap().unwrap();
            let expected: Vec<u8> = rendered.iter().flat_map(|v| v.to_le_bytes()).collect();
            assert_eq!(inputs.params, expected, "{}", case.name);
            assert!(inputs.tables.is_empty(), "{}", case.name);
        }
    }

    /// Every case's sidecar with exposure on holds a version the decoder reads, whatever
    /// the module under test: darktable's integration tests store versions 5 to 7.
    #[test]
    fn every_case_s_exposure_decodes() {
        let mut decoded = 0;
        for case in CASES {
            if module_params(case.xmp, "exposure").is_err() {
                continue;
            }
            exposure_values(case.xmp).unwrap_or_else(|error| panic!("{}: {error}", case.name));
            decoded += 1;
        }
        assert!(decoded > 0);
    }
}
