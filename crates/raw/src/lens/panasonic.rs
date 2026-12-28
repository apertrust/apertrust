// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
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

//! Panasonic's distortion correction, as darktable 5.8.0 reads it from an RW2's IFD0: its
//! `CORRECTION_TYPE_PANASONIC` (`docs/ports/lens.md`, The metadata).

use rawler::formats::tiff::{IFD, Value};
use rawler::rawsource::RawSource;

use super::PanasonicCorrection;

/// An RW2's DistortionInfo in IFD0, Exiv2's `Exif.PanasonicRaw.0x0119`, a number
/// `rawler::tags::TiffCommonTag` names MaxSampleValue.
const DISTORTION_INFO: u16 = 0x0119;
/// Where darktable's own TIFF and DNG export copies it, in IFD0, `Exif.Image.0xf119`.
const EXPORTED: u16 = 0xf119;
/// An RW2's header: TIFF's little-endian one with Panasonic's magic, 0x55. Exiv2 reads
/// such a file's IFD0 as the PanasonicRaw group and any other TIFF's as Image.
const RW2: &[u8; 4] = b"IIU\0";

/// A TIFF's Panasonic corrections, from its IFD0 `root`: an RW2's 0x0119, or another
/// TIFF's 0xf119, as Exiv2 names them, 32 bytes of any type.
pub(super) fn tags(source: &RawSource, root: &IFD) -> Option<PanasonicCorrection> {
    let tag = if source.subview(0, 4).ok()? == RW2 {
        DISTORTION_INFO
    } else {
        EXPORTED
    };
    // Exiv2 takes a tag without values as missing.
    let value = &root.get_entry(tag)?.value;
    if value.count() == 0 {
        return None;
    }
    panasonic(&values(value)?)
}

/// Exiv2's `copy(buf, littleEndian)` of a tag of 32 bytes, read as sixteen `int16`, as
/// darktable reads it on a little-endian machine; `None` for a tag of another size.
fn values(value: &Value) -> Option<[i16; 16]> {
    if value.byte_size() != 32 {
        return None;
    }
    let mut bytes = Vec::with_capacity(32);
    value.write(&mut bytes).ok()?;
    let bytes: [u8; 32] = bytes.try_into().ok()?;
    Some(std::array::from_fn(|i| {
        i16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]])
    }))
}

/// darktable's reading of DistortionInfo's sixteen values: on where the low nibble of the
/// eighth is 1, then `scale = 1 / (1 + v[5] / 32768)`, `a = v[8] / 32768`, `b = v[4] /
/// 32768` and `c = v[11] / 32768`, in f32. darktable does not check `v[12]`.
fn panasonic(v: &[i16; 16]) -> Option<PanasonicCorrection> {
    ((v[7] & 0x0f) == 1).then(|| PanasonicCorrection {
        a: f32::from(v[8]) / 32768.0,
        b: f32::from(v[4]) / 32768.0,
        c: f32::from(v[11]) / 32768.0,
        scale: 1.0 / (1.0 + f32::from(v[5]) / 32768.0),
    })
}

#[cfg(test)]
mod tests;
