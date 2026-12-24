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

//! Olympus's and OM System's lens corrections, as darktable reads them from the maker
//! note's ImageProcessing directory: its `CORRECTION_TYPE_OLYMPUS` (`docs/ports/lens.md`,
//! The metadata).

use std::panic::{AssertUnwindSafe, catch_unwind};

use rawler::decoders::orf::{self, OrfMakernotes};
use rawler::formats::tiff::{IFD, Value};
use rawler::rawsource::RawSource;
use rawler::tags::ExifTag;

use super::{OlympusCorrection, exiv2_floats};

/// The ImageProcessing directory's distortion and chromatic aberration tags, Exiv2's
/// `Exif.OlympusIp.0x150a` and `0x150c`, which neither Exiv2 nor ExifTool names.
const DISTORTION: u16 = 0x150a;
const CHROMATIC_ABERRATION: u16 = 0x150c;

/// A TIFF's Olympus corrections, from its IFD0 `root`: the ImageProcessing directory of
/// the Exif IFD's maker note, where it is Olympus's or OM System's. rawler's
/// `orf::parse_makernote` slices the note unchecked and asserts on an OM System note's byte
/// order, so a panic there reads as no correction.
pub(super) fn tags(source: &RawSource, root: &IFD) -> Option<OlympusCorrection> {
    let exif = root.find_first_ifd_with_tag(ExifTag::MakerNotes)?;
    let Value::Undefined(note) = &exif.get_entry(ExifTag::MakerNotes)?.value else {
        return None;
    };
    // Exiv2 tells the maker notes apart by their header, and rawler parses the
    // ImageProcessing directory of these two alone.
    if !(note.starts_with(b"OLYMPUS\0") || note.starts_with(b"OM SYSTEM\0")) {
        return None;
    }
    let parsed = catch_unwind(AssertUnwindSafe(|| {
        orf::parse_makernote(&mut source.reader(), exif)
    }));
    let Ok(Ok(Some(note))) = parsed else {
        tracing::debug!(target: "raw", "Olympus maker note: rawler could not parse it");
        return None;
    };
    let processing = note
        .get_sub_ifd_all(OrfMakernotes::ImageProcessingIFD)?
        .first()?;
    let values = |tag: u16| exiv2_floats(&processing.get_entry(tag)?.value);
    olympus(values(DISTORTION), values(CHROMATIC_ABERRATION))
}

/// darktable's reading of the two tags: the distortion with four values, dk2, dk4, dk6 and
/// the corner's radius, correcting where one of the first three is not 0 (no correction
/// is "0 0 0 1"), and the chromatic aberration with six, correcting where one is not 0.
/// A tag of another count is not read; `None` where neither corrects.
fn olympus(dist: Option<Vec<f32>>, ca: Option<Vec<f32>>) -> Option<OlympusCorrection> {
    let mut olympus = OlympusCorrection::default();
    if let Some(dist) = dist.filter(|values| values.len() == 4) {
        olympus.dist.copy_from_slice(&dist);
        olympus.has_dist = dist[..3].iter().any(|&k| k != 0.0);
    }
    if let Some(ca) = ca.filter(|values| values.len() == 6) {
        olympus.ca.copy_from_slice(&ca);
        olympus.has_ca = ca.iter().any(|&k| k != 0.0);
    }
    (olympus.has_dist || olympus.has_ca).then_some(olympus)
}

#[cfg(test)]
mod tests;
