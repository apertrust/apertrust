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

use rawler::tags::{ExifTag, TiffCommonTag};

use super::*;
use crate::lens::testing::{Field, directory};
use crate::lens::{LensCorrection, read};

/// The OM-1 Mark II's tags with its M.12-40mm F2.8, as Exiv2 shows them.
const OM_1_DIST: [f32; 4] = [-0.02000282, 0.011160127, -0.0031677452, 1.0];
const OM_1_CA: [f32; 6] = [
    0.00023722649,
    1.9729137e-5,
    6.520748e-5,
    3.298126e-6,
    -0.00011630853,
    -0.0001507004,
];

/// An Olympus note's header: its name, a byte order and the note's version.
const OLYMPUS: &[u8] = b"OLYMPUS\0II\x03\0";
/// An OM System note's.
const OM_SYSTEM: &[u8] = b"OM SYSTEM\0\0\0II\x04\0";

#[test]
fn reads_olympus_s_tags_as_darktable() {
    let some = |values: &[f32]| Some(values.to_vec());
    let identity = [0.0, 0.0, 0.0, 1.0];
    let both = OlympusCorrection {
        has_dist: true,
        dist: OM_1_DIST,
        has_ca: true,
        ca: OM_1_CA,
    };
    for (name, dist, ca, expected) in [
        (
            "the OM-1 Mark II's",
            some(&OM_1_DIST),
            some(&OM_1_CA),
            Some(both.clone()),
        ),
        // No distortion is "0 0 0 1", whose values darktable stores all the same.
        (
            "chromatic aberration alone",
            some(&identity),
            some(&OM_1_CA),
            Some(OlympusCorrection {
                has_dist: false,
                dist: identity,
                ..both.clone()
            }),
        ),
        (
            "distortion alone",
            some(&OM_1_DIST),
            some(&[0.0; 6]),
            Some(OlympusCorrection {
                has_ca: false,
                ca: [0.0; 6],
                ..both.clone()
            }),
        ),
        (
            "no chromatic aberration tag",
            some(&OM_1_DIST),
            None,
            Some(OlympusCorrection {
                has_ca: false,
                ca: [0.0; 6],
                ..both.clone()
            }),
        ),
        // The corner's radius alone corrects nothing.
        (
            "only the corner's radius",
            some(&[0.0, 0.0, 0.0, 0.98]),
            some(&[0.0; 6]),
            None,
        ),
        ("neither tag", None, None, None),
        // A tag of another count is not read.
        (
            "distortion of three values",
            some(&OM_1_DIST[..3]),
            None,
            None,
        ),
        (
            "distortion of five values",
            some(&[OM_1_DIST.as_slice(), &[0.0]].concat()),
            None,
            None,
        ),
        (
            "chromatic aberration of five",
            None,
            some(&OM_1_CA[..5]),
            None,
        ),
    ] {
        assert_eq!(olympus(dist, ca), expected, "{name}");
    }
}

/// A directory's size in bytes with `entries` entries.
fn size(entries: usize) -> usize {
    2 + 12 * entries + 4
}

/// A maker note of `header`, then a directory pointing at an ImageProcessing directory of
/// `processing`'s fields, its offsets from the note's start, as an ORF holds it.
fn note(header: &[u8], processing: &[Field]) -> Vec<u8> {
    let processing_at = header.len() + size(1);
    let mut processing_data = Vec::new();
    let processing = directory(
        processing,
        None,
        processing_at + size(processing.len()),
        &mut processing_data,
    );
    let pointer = Field::long(OrfMakernotes::ImageProcessingIFD, processing_at as u32);
    let main = directory(&[pointer], None, 0, &mut Vec::new());
    [header, &main, &processing, &processing_data].concat()
}

/// A little-endian TIFF whose IFD0 holds `ifd0`'s fields and a pointer to an Exif IFD
/// holding the maker note `note`.
fn orf(ifd0: &[Field], note: &[u8]) -> Vec<u8> {
    let exif_at = 8 + size(ifd0.len() + 1);
    let mut fields = ifd0.to_vec();
    fields.push(Field::long(TiffCommonTag::ExifIFDPointer, exif_at as u32));
    let mut data = Vec::new();
    let data_start = exif_at + size(1);
    let root = directory(&fields, None, data_start, &mut data);
    let exif = directory(
        &[Field::undefined(ExifTag::MakerNotes, note)],
        None,
        data_start,
        &mut data,
    );
    [&b"II*\0"[..], &8u32.to_le_bytes(), &root, &exif, &data].concat()
}

#[test]
fn reads_the_maker_note_s_image_processing_directory() {
    let tags = [
        Field::floats(DISTORTION, &OM_1_DIST),
        Field::floats(CHROMATIC_ABERRATION, &OM_1_CA),
    ];
    // Sony's tags in IFD0, with three knots, which Olympus's replace.
    let sony = [
        Field::sshorts(ExifTag::DistortionCorrParams, &[3, 10, 20, 30]),
        Field::sshorts(
            ExifTag::ChromaticAberrationCorrParams,
            &[6, 1, 2, 3, 4, 5, 6],
        ),
        Field::sshorts(ExifTag::VignettingCorrParams, &[3, 7, 8, 9]),
    ];
    let width = [Field::long(TiffCommonTag::ImageWidth, 64)];
    let kind = |file: Vec<u8>| match read(&RawSource::new_from_slice(&file)) {
        Some(LensCorrection::Olympus(olympus)) => {
            assert_eq!(olympus.dist, OM_1_DIST);
            assert_eq!(olympus.ca, OM_1_CA);
            assert!(olympus.has_dist && olympus.has_ca);
            Some("Olympus")
        }
        other => other.map(|other| other.name()),
    };
    for (name, file, expected) in [
        (
            "an Olympus note",
            orf(&width, &note(OLYMPUS, &tags)),
            Some("Olympus"),
        ),
        (
            "an OM System note",
            orf(&width, &note(OM_SYSTEM, &tags)),
            Some("Olympus"),
        ),
        (
            "Olympus's after Sony's",
            orf(&sony, &note(OM_SYSTEM, &tags)),
            Some("Olympus"),
        ),
        (
            "a note without them",
            orf(&width, &note(OLYMPUS, &width)),
            None,
        ),
        (
            "a note without them leaves Sony's",
            orf(&sony, &note(OLYMPUS, &width)),
            Some("Sony"),
        ),
        // Another maker's note, whose directories rawler does not read as Olympus's.
        (
            "a Nikon note",
            orf(&width, &note(b"Nikon\0\x02\x10\0\0II", &tags)),
            None,
        ),
        // rawler's `parse_makernote` panics on these two; the reader gives none.
        ("a note cut short", orf(&width, b"OLYMPUS\0"), None),
        (
            "an OM System note in big-endian order",
            orf(&sony, &note(b"OM SYSTEM\0\0\0MM\0\x04", &tags)),
            Some("Sony"),
        ),
    ] {
        assert_eq!(kind(file), expected, "{name}");
    }
}
