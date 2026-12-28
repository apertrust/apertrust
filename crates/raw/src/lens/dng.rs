// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2011-2023  darktable developers (ported from src/common/dng_opcode.c)
// Copyright (C) 2009-2026  darktable developers (ported from src/common/exif.cc)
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

//! A DNG's lens corrections, as darktable 5.8.0 reads them from its OpcodeList3: its
//! `CORRECTION_TYPE_DNG` (`docs/ports/lens.md`, The metadata), the list parsed as
//! `dt_dng_opcode_process_opcode_list_3` parses it, every size checked.

use rawler::formats::tiff::{IFD, Value};
use rawler::tags::{DngTag, TiffCommonTag};

use super::DngCorrection;

/// The opcodes darktable reads from OpcodeList3.
const WARP_RECTILINEAR: u32 = 1;
const FIX_VIGNETTE_RADIAL: u32 = 3;
const GAIN_MAP: u32 = 9;

/// An opcode's header: its id, version, flags and parameters' size, four u32.
const OPCODE_HEADER: usize = 16;
/// A GainMap's eleven u32 and four doubles before its gains.
const GAIN_MAP_HEADER: usize = 11 * 4 + 4 * 8;

/// A TIFF's DNG corrections, from its IFD0 `root`: OpcodeList3 from the first SubIFD of
/// IFD0, Exiv2's `SubImage1`, where a DNG with a preview holds its raw image, or, where it
/// is missing there, from IFD0, where a DNG without one holds it (`_check_dng_opcodes`);
/// its bytes as stored. `None` where the list holds neither a WarpRectilinear nor a
/// FixVignetteRadial darktable reads.
pub(super) fn opcodes(root: &IFD) -> Option<DngCorrection> {
    let first = root
        .get_sub_ifd_all(TiffCommonTag::SubIFDs)
        .and_then(|ifds| ifds.first());
    let entry = first
        .and_then(|ifd| ifd.get_entry(DngTag::OpcodeList3))
        .or_else(|| root.get_entry(DngTag::OpcodeList3))?;
    match &entry.value {
        Value::Undefined(list) | Value::Byte(list) => opcode_list_3(list),
        _ => None,
    }
}

/// darktable's `dt_dng_opcode_process_opcode_list_3`: a big-endian u32 count, then each
/// opcode's header and parameters. Its last WarpRectilinear and FixVignetteRadial are
/// kept, a GainMap is checked for its size and skipped, and other opcodes are skipped. A
/// size that does not fit stops the parse, keeping what came before, as in darktable.
fn opcode_list_3(list: &[u8]) -> Option<DngCorrection> {
    let mut dng = DngCorrection::default();
    if read_opcodes(list, &mut dng).is_none() {
        tracing::debug!(target: "raw", "OpcodeList3: a size does not fit, the rest ignored");
    }
    // darktable's type becomes DNG with either opcode read.
    (dng.has_warp || dng.has_vignette).then_some(dng)
}

/// The opcodes of `list` into `dng`; `None` where a size stops the parse.
fn read_opcodes(list: &[u8], dng: &mut DngCorrection) -> Option<()> {
    let mut count = u32_at(list, 0)?;
    let mut offset = 4;
    while count > 0 {
        let header = list.get(offset..offset + OPCODE_HEADER)?;
        let id = u32_at(header, 0)?;
        let size = usize::try_from(u32_at(header, 12)?).ok()?;
        let parameters = list.get(offset + OPCODE_HEADER..)?.get(..size)?;
        match id {
            WARP_RECTILINEAR => warp_rectilinear(parameters, dng)?,
            FIX_VIGNETTE_RADIAL => fix_vignette_radial(parameters, dng)?,
            GAIN_MAP => gain_map(parameters)?,
            // darktable logs the rest, optional or not, and goes on.
            _ => {}
        }
        offset += OPCODE_HEADER + size;
        count -= 1;
    }
    Some(())
}

/// WarpRectilinear: its planes, 1 or 3, then six coefficients per plane, kr0 to kr3, kt0
/// and kt1, and the centre, doubles stored as floats. A later one replaces an earlier one
/// in place, so a single plane after three leaves the second and third as they were, as
/// in darktable, which reads only the first then. A value that is no finite f32 stops the
/// parse with this opcode unread, where darktable would render it: the kernel takes no
/// NaN or infinity, so the operation's inputs are checked here, at its boundary.
fn warp_rectilinear(parameters: &[u8], dng: &mut DngCorrection) -> Option<()> {
    let planes = u32_at(parameters, 0)?;
    if planes != 1 && planes != 3 {
        return None;
    }
    let planes = planes as usize;
    if parameters.len() < 4 + 8 * (planes * 6 + 2) {
        return None;
    }
    let values = (0..planes * 6 + 2)
        .map(|i| float_at(parameters, 4 + 8 * i))
        .collect::<Option<Vec<f32>>>()?;
    dng.planes = planes as u32;
    for p in 0..planes {
        dng.cwarp[p].copy_from_slice(&values[p * 6..p * 6 + 6]);
    }
    dng.centre_warp.copy_from_slice(&values[planes * 6..]);
    dng.has_warp = true;
    Some(())
}

/// FixVignetteRadial: k0 to k4, then the centre, doubles stored as floats, each a finite
/// f32 or the parse stops, as WarpRectilinear's.
fn fix_vignette_radial(parameters: &[u8], dng: &mut DngCorrection) -> Option<()> {
    let values = (0..5 + 2)
        .map(|i| float_at(parameters, 8 * i))
        .collect::<Option<Vec<f32>>>()?;
    dng.cvig.copy_from_slice(&values[..5]);
    dng.centre_vig.copy_from_slice(&values[5..]);
    dng.has_vignette = true;
    Some(())
}

/// A GainMap's checks, `_parse_and_append_gain_map`'s, whose failure stops darktable's
/// parse: its header, then whole floats, as many as its points times its map planes. Its
/// gains are not read, since lens correction does not apply them.
fn gain_map(parameters: &[u8]) -> Option<()> {
    let gains = parameters.len().checked_sub(GAIN_MAP_HEADER)?;
    if gains % 4 != 0 {
        return None;
    }
    let points = u64::from(u32_at(parameters, 32)?) * u64::from(u32_at(parameters, 36)?);
    let map_planes = u64::from(u32_at(parameters, 72)?);
    (points.checked_mul(map_planes)? == (gains / 4) as u64).then_some(())
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The double at `at` as darktable stores it, an f32, where it is a finite one.
fn float_at(bytes: &[u8], at: usize) -> Option<f32> {
    let value = f64::from_be_bytes(bytes.get(at..at + 8)?.try_into().ok()?) as f32;
    value.is_finite().then_some(value)
}

#[cfg(test)]
mod tests;
