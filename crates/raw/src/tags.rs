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

//! The EXIF tags rawler's metadata leaves out, read through its public TIFF parser, as
//! `lens.rs` reads Fujifilm's FujiIFD: IFD0's Make, Model, Software, ImageDescription and
//! resolution, and the Exif IFD's DigitalZoomRatio, Contrast, Saturation, Sharpness,
//! ImageUniqueID, FocalLengthIn35mmFilm and what the crop factor is worked out from
//! ([`crate::cropfactors`]), and a Canon maker note's FocalLength, the focal length where
//! the EXIF records none. With them, what darktable's lens correction reads from the maker
//! notes for the lens's identity (`docs/ports/lens-lensfun.md`, The lens's identity): the
//! focus distance from Canon's, Olympus's and Sony's, Panasonic's LensType, and the camera's
//! shading compensation from Panasonic's and Olympus's. Nikon's focus distance is in its
//! enciphered lens data, which rawler deciphers only for its own use, so it is not read.
//!
//! The IFDs are found where Exiv2 finds them: at the file's TIFF header for the formats
//! built on TIFF (DNG, CR2, NEF, ARW, ORF, RW2, PEF, SRW, 3FR and the rest), with IFD0's
//! tags, and the 35 mm equivalent, a Panasonic raw lacks from the JPEG it embeds, in a CR3's CMT1 and CMT2 boxes, and in
//! the EXIF of a RAF's embedded JPEG. Any other file, or one
//! whose structure does not parse, has none of them ([`read`] gives `None`).

use std::io::{Read, Seek};

use rawler::formats::tiff::ifd::OffsetMode;
use rawler::formats::tiff::reader::TiffReader;
use rawler::formats::tiff::{GenericTiffReader, IFD, TiffAscii, Value};
use rawler::rawsource::RawSource;
use rawler::tags::ExifTag;

use crate::Resolution;
use crate::cropfactors::{Dimensions, FocalPlane};
use crate::highlight::{canon_maker_note, cr3_description, olympus_directory};
use crate::lens::{exiv2_floats, raf_exif};

/// IFD0's tags.
const MAKE: u16 = 0x010f;
const MODEL: u16 = 0x0110;
const IMAGE_DESCRIPTION: u16 = 0x010e;
const SOFTWARE: u16 = 0x0131;
const X_RESOLUTION: u16 = 0x011a;
const Y_RESOLUTION: u16 = 0x011b;
const RESOLUTION_UNIT: u16 = 0x0128;
const IMAGE_WIDTH: u16 = 0x0100;
const IMAGE_LENGTH: u16 = 0x0101;
const NEW_SUBFILE_TYPE: u16 = 0x00fe;
const SUB_IFDS: u16 = 0x014a;
/// A Panasonic raw's embedded JPEG, and where its EXIF's TIFF header sits in it: after its
/// SOI and APP1 markers, APP1's length and "Exif\0\0".
const JPG_FROM_RAW: u16 = 0x002e;
const JPEG_EXIF: u32 = 12;
/// The Exif IFD's.
const PIXEL_X_DIMENSION: u16 = 0xa002;
const PIXEL_Y_DIMENSION: u16 = 0xa003;
const FOCAL_PLANE_X_RESOLUTION: u16 = 0xa20e;
const FOCAL_PLANE_Y_RESOLUTION: u16 = 0xa20f;
const FOCAL_PLANE_RESOLUTION_UNIT: u16 = 0xa210;
const DIGITAL_ZOOM_RATIO: u16 = 0xa404;
const FOCAL_LENGTH_IN_35MM_FILM: u16 = 0xa405;
const CONTRAST: u16 = 0xa408;
const SATURATION: u16 = 0xa409;
const SHARPNESS: u16 = 0xa40a;
const IMAGE_UNIQUE_ID: u16 = 0xa420;
const LENS_MAKE: u16 = 0xa433;
/// Olympus's Equipment directory in its maker note, and its FocalPlaneDiagonal.
const OLYMPUS_EQUIPMENT: u16 = 0x2010;
const FOCAL_PLANE_DIAGONAL: u16 = 0x0103;
/// Canon's FocalLength in its maker note, Exiv2's `Exif.Canon.FocalLength`.
const CANON_FOCAL_LENGTH: u16 = 0x0002;
/// Canon's ShotInfo and FileInfo, Exiv2's CanonSi and CanonFi: arrays of 16-bit values,
/// the first the array's size, each later one a tag of its own by its index. ShotInfo's
/// SubjectDistance is its 19th (0x13), in cm; FileInfo's FocusDistanceUpper and
/// FocusDistanceLower its 20th and 21st (0x14, 0x15), in cm, signed.
const CANON_SHOT_INFO: u16 = 0x0004;
const CANON_SUBJECT_DISTANCE: usize = 0x13;
const CANON_FILE_INFO: u16 = 0x0093;
const CANON_FOCUS_DISTANCE_UPPER: usize = 0x14;
const CANON_FOCUS_DISTANCE_LOWER: usize = 0x15;
/// Olympus's FocusInfo directory and its FocusDistance, Exiv2's
/// `Exif.OlympusFi.FocusDistance`; its CameraSettings directory and its
/// ShadingCompensation, `Exif.OlympusCs.0x050c`.
const OLYMPUS_FOCUS_INFO: u16 = 0x2050;
const OLYMPUS_FOCUS_DISTANCE: u16 = 0x0305;
const OLYMPUS_CAMERA_SETTINGS: u16 = 0x2020;
const OLYMPUS_SHADING_COMPENSATION: u16 = 0x050c;
/// Panasonic's maker note: "Panasonic" and three NULs, then a directory in the file's byte
/// order whose offsets count from the TIFF header; its LensType, ASCII, and its
/// ShadingCompensation, `Exif.Panasonic.0x008a`.
const PANASONIC_HEADER: &[u8] = b"Panasonic\0\0\0";
const PANASONIC_LENS_TYPE: u16 = 0x0051;
const PANASONIC_SHADING_COMPENSATION: u16 = 0x008a;
/// Sony's maker note tag 0x9402, enciphered bytes Exiv2 reads as its Sony2Fp array, and
/// FocusPosition2, its byte at 0x2d.
const SONY_2_FP: u16 = 0x9402;
const SONY_FOCUS_POSITION_2: usize = 0x2d;
/// What rawler's `parse_makernote` reads of a Sony note before its directory: its first 9
/// bytes, compared with "SONY DSC ", then the 2 after its 12-byte header.
const SONY_NOTE_LEAST: usize = 14;

/// The [`crate::Exif`] fields read here, by name, which [`crate::Exif::unread`] lists for a
/// file whose IFDs cannot be reached.
pub(crate) const FIELDS: &[&str] = &[
    "make_written",
    "model_written",
    "software",
    "image_description",
    "resolution",
    "digital_zoom",
    "contrast",
    "saturation",
    "sharpness",
    "unique_image_id",
    "focal_length_35mm",
    "crop_factor",
];

/// The tags rawler's metadata leaves out, each `None` where the file has no such tag, a
/// text trimmed and none where it is empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Tags {
    pub make: Option<String>,
    pub model: Option<String>,
    pub software: Option<String>,
    pub image_description: Option<String>,
    pub resolution: Option<Resolution>,
    pub digital_zoom: Option<f32>,
    pub contrast: Option<u16>,
    pub saturation: Option<u16>,
    pub sharpness: Option<u16>,
    pub unique_image_id: Option<String>,
    /// LensMake as Exiv2's `toString` gives it, up to its first NUL and untrimmed, which
    /// darktable's renaming of Sigma's lenses compares with "SIGMA".
    pub lens_make: Option<String>,
    /// FocalLengthIn35mmFilm, in mm; none for 0, which EXIF reads as unknown.
    pub focal_length_35mm: Option<f32>,
    pub focal_plane: Option<FocalPlane>,
    pub dimensions: Dimensions,
    pub olympus_diagonal: Option<(u32, u32)>,
    /// A Canon maker note's FocalLength, in mm, as darktable reads it
    /// ([`canon_focal_length`]).
    pub canon_focal_length: Option<f32>,
    /// The focus distance in m darktable reads from a maker note before the EXIF's
    /// SubjectDistance: Canon's ([`canon_focus_distance`]) or Olympus's
    /// ([`olympus_focus_distance`]).
    pub maker_focus_distance: Option<f32>,
    /// Sony's FocusPosition2, deciphered ([`sony_focus_position`]), from which darktable
    /// works the focus distance out where nothing before gives one.
    pub sony_focus_position: Option<u8>,
    /// Panasonic's LensType as Exiv2 prints it, trimmed, empty where the tag holds no
    /// text; darktable prefers it to the lens's other names.
    pub panasonic_lens_type: Option<String>,
    /// Whether the camera applied its own shading compensation, darktable's
    /// `exif_shading_compensation` (`_check_shading_compensation`): Panasonic's 0x008a,
    /// else Olympus's CameraSettings 0x050c, one value, 1.
    pub shading_compensation: bool,
}

/// The tags of the raw `source`, where its IFDs can be reached; `None` otherwise.
pub(crate) fn read(source: &RawSource) -> Option<Tags> {
    if let Some(description) = cr3_description(source) {
        let root = description.cmt1.tiff.root_ifd();
        let mut tags = of(root, Some(description.cmt2.tiff.root_ifd()));
        let note = description.cmt3.tiff.root_ifd();
        tags.canon_focal_length = canon_focal_length(note);
        tags.maker_focus_distance = canon_focus_distance(note);
        return Some(tags);
    }
    if let Some(root) = raf_exif(source) {
        return Some(of(&root, root.get_sub_ifd(ExifTag::ExifOffset)));
    }
    let mut reader = source.reader();
    let tiff = GenericTiffReader::new(&mut reader, 0, 0, None, &[]).ok()?;
    let root = tiff.root_ifd();
    let exif = root.get_sub_ifd(ExifTag::ExifOffset);
    let mut tags = of(root, exif);
    let make = tags.make.clone().unwrap_or_default();
    if let Some(exif) = exif {
        olympus(&mut reader, exif, &mut tags);
        // Exiv2 takes a maker note for Canon's and Sony's by the make.
        if make.starts_with("Canon") {
            let note = canon_note(&mut reader, exif);
            tags.canon_focal_length = note.as_ref().and_then(canon_focal_length);
            // darktable takes Olympus's FocusInfo before Canon's FileInfo.
            tags.maker_focus_distance = tags
                .maker_focus_distance
                .or_else(|| note.as_ref().and_then(canon_focus_distance));
        } else if make.starts_with("SONY") {
            let model = tags.model.as_deref().unwrap_or_default();
            tags.sony_focus_position =
                sony_note(&mut reader, exif).and_then(|note| sony_focus_position(&note, model));
        }
    }
    // A Panasonic raw's IFD0 holds few of them: Exiv2 takes the rest of IFD0's, and the
    // 35 mm equivalent its own Exif IFD lacks, from the EXIF of the JPEG it embeds, which
    // holds its maker note too.
    let jpeg = panasonic_jpeg(source, root);
    let jpeg_exif = jpeg
        .as_ref()
        .and_then(|jpeg| jpeg.get_sub_ifd(ExifTag::ExifOffset));
    let panasonic = (exif.and_then(|exif| panasonic_note(&mut reader, exif)))
        .or_else(|| jpeg_exif.and_then(|exif| panasonic_note(&mut reader, exif)));
    if let Some(note) = panasonic {
        tags.panasonic_lens_type = panasonic_lens_type(&note);
        tags.shading_compensation = note
            .get_entry(PANASONIC_SHADING_COMPENSATION)
            .is_some_and(|entry| is_on(&entry.value));
    }
    if let Some(jpeg) = &jpeg {
        tags = tags.or(of(jpeg, jpeg_exif));
    }
    Some(tags)
}

/// The IFD0 of the JPEG a Panasonic raw embeds as its JpgFromRaw (0x002E), where its APP1
/// comes first, as Panasonic writes it.
fn panasonic_jpeg(source: &RawSource, root: &IFD) -> Option<IFD> {
    let at = u32::try_from(root.get_entry(JPG_FROM_RAW)?.offset()?).ok()?;
    let start = source.subview(u64::from(at), u64::from(JPEG_EXIF)).ok()?;
    if !starts_with_exif(start) {
        return None;
    }
    IFD::new_root(&mut source.reader(), at.checked_add(JPEG_EXIF)?).ok()
}

/// Whether `start`, a JPEG's first bytes, is SOI then APP1, its two-byte length, then
/// "Exif\0\0", so that its TIFF header follows.
fn starts_with_exif(start: &[u8]) -> bool {
    start.len() == JPEG_EXIF as usize
        && start[..4] == [0xff, 0xd8, 0xff, 0xe1]
        && &start[6..] == b"Exif\0\0"
}

impl Tags {
    /// These tags, each of IFD0's and the 35 mm equivalent missing taken from `other`'s.
    fn or(self, other: Tags) -> Tags {
        Tags {
            focal_length_35mm: self.focal_length_35mm.or(other.focal_length_35mm),
            make: self.make.or(other.make),
            model: self.model.or(other.model),
            software: self.software.or(other.software),
            image_description: self.image_description.or(other.image_description),
            resolution: self.resolution.or(other.resolution),
            ..self
        }
    }
}

/// The tags `root`, IFD0, and `exif`, its Exif IFD, hold.
pub(crate) fn of(root: &IFD, exif: Option<&IFD>) -> Tags {
    let exif_tag = |tag: u16| exif.and_then(|exif| exif.get_entry(tag)).map(|e| &e.value);
    let root_tag = |tag: u16| root.get_entry(tag).map(|e| &e.value);
    let whole = |value: Option<&Value>| value.and_then(|v| v.get_u32(0).ok().flatten());
    let resolution = match (
        number(root_tag(X_RESOLUTION)),
        number(root_tag(Y_RESOLUTION)),
    ) {
        (Some(x), Some(y)) => Some(Resolution {
            x,
            y,
            unit: short(root_tag(RESOLUTION_UNIT)).unwrap_or(2),
        }),
        _ => None,
    };
    let focal_plane = number(exif_tag(FOCAL_PLANE_X_RESOLUTION)).map(|x| FocalPlane {
        x,
        y: number(exif_tag(FOCAL_PLANE_Y_RESOLUTION)).unwrap_or(0.0),
        unit: whole(exif_tag(FOCAL_PLANE_RESOLUTION_UNIT)).unwrap_or(1),
    });
    let pair = |ifd: &IFD, width: u16, height: u16| {
        let get = |tag| whole(ifd.get_entry(tag).map(|e| &e.value)).unwrap_or(0);
        [get(width), get(height)]
    };
    // Exiv2's SubImage1: the first of IFD0's SubIFDs, a DNG's raw where it is the primary
    // image.
    let sub_image = (root.sub_ifds().get(&SUB_IFDS))
        .and_then(|subs| subs.first())
        .filter(|sub| whole(sub.get_entry(NEW_SUBFILE_TYPE).map(|e| &e.value)) == Some(0))
        .map(|sub| pair(sub, IMAGE_WIDTH, IMAGE_LENGTH));
    Tags {
        make: text(root_tag(MAKE)),
        model: text(root_tag(MODEL)),
        software: text(root_tag(SOFTWARE)),
        image_description: text(root_tag(IMAGE_DESCRIPTION)),
        resolution,
        digital_zoom: number(exif_tag(DIGITAL_ZOOM_RATIO)),
        contrast: short(exif_tag(CONTRAST)),
        saturation: short(exif_tag(SATURATION)),
        sharpness: short(exif_tag(SHARPNESS)),
        unique_image_id: text(exif_tag(IMAGE_UNIQUE_ID)),
        lens_make: match exif_tag(LENS_MAKE) {
            Some(Value::Ascii(ascii)) => ascii.strings().first().cloned(),
            _ => None,
        },
        focal_length_35mm: number(exif_tag(FOCAL_LENGTH_IN_35MM_FILM)).filter(|mm| *mm > 0.0),
        focal_plane,
        dimensions: Dimensions {
            exif: exif.map_or([0, 0], |exif| {
                pair(exif, PIXEL_X_DIMENSION, PIXEL_Y_DIMENSION)
            }),
            sub_image,
            image: pair(root, IMAGE_WIDTH, IMAGE_LENGTH),
        },
        olympus_diagonal: None,
        canon_focal_length: None,
        maker_focus_distance: None,
        sony_focus_position: None,
        panasonic_lens_type: None,
        shading_compensation: false,
    }
}

/// A text tag's first string, trimmed; none where it is no text or empty.
fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Ascii(ascii) => {
            let text = ascii.strings().first()?.trim();
            (!text.is_empty()).then(|| text.to_owned())
        }
        _ => None,
    }
}

/// A tag's first value as Exiv2's `toFloat` reads it, a rational with a zero denominator 0.
fn number(value: Option<&Value>) -> Option<f32> {
    exiv2_floats(value?)?.first().copied()
}

/// A tag's first value as a whole number of 16 bits.
fn short(value: Option<&Value>) -> Option<u16> {
    value?.get_u16(0).ok().flatten()
}

/// The Canon maker note the Exif IFD `exif` holds.
fn canon_note<R: Read + Seek>(reader: &mut R, exif: &IFD) -> Option<IFD> {
    let Value::Undefined(data) = &exif.get_entry(ExifTag::MakerNotes)?.value else {
        return None;
    };
    canon_maker_note(reader, exif, data)
}

/// The Canon maker note `note`'s FocalLength as darktable reads `Exif.Canon.FocalLength`
/// (`exif.cc:1481-1490`): its second value where it has four, FocalType coming first
/// (Exiv2's issue 1083), else its first.
fn canon_focal_length(note: &IFD) -> Option<f32> {
    let values = exiv2_floats(&note.get_entry(CANON_FOCAL_LENGTH)?.value)?;
    if values.len() == 4 {
        values.get(1).copied()
    } else {
        values.first().copied()
    }
}

/// What an Olympus or OM System maker note in the Exif IFD `exif` gives: its
/// FocalPlaneDiagonal, its focus distance and its shading compensation, where the note is
/// one.
fn olympus<R: Read + Seek>(reader: &mut R, exif: &IFD, tags: &mut Tags) {
    let Some(Value::Undefined(data)) = exif.get_entry(ExifTag::MakerNotes).map(|e| &e.value) else {
        return;
    };
    if !(data.starts_with(b"OLYMPUS\0") || data.starts_with(b"OM SYSTEM\0")) {
        return;
    }
    let mut directory = |tag| olympus_directory(reader, exif, data, tag);
    tags.olympus_diagonal = directory(OLYMPUS_EQUIPMENT).and_then(|equipment| {
        match &equipment.get_entry(FOCAL_PLANE_DIAGONAL)?.value {
            Value::Rational(values) => values.first().map(|r| (r.n, r.d)),
            _ => None,
        }
    });
    tags.maker_focus_distance =
        directory(OLYMPUS_FOCUS_INFO).and_then(|info| olympus_focus_distance(&info));
    tags.shading_compensation = directory(OLYMPUS_CAMERA_SETTINGS).is_some_and(|settings| {
        (settings.get_entry(OLYMPUS_SHADING_COMPENSATION)).is_some_and(|entry| is_on(&entry.value))
    });
}

/// Olympus's FocusDistance as darktable reads `Exif.OlympusFi.FocusDistance`
/// (`exif.cc:2504-2529`): its numerator in mm, the denominator ignored, which some cameras
/// write wrongly, as Exiv2's `toRational` gives it, a signed 32-bit number, and 0 for one
/// below.
fn olympus_focus_distance(info: &IFD) -> Option<f32> {
    let numerator = match &info.get_entry(OLYMPUS_FOCUS_DISTANCE)?.value {
        Value::Rational(values) => values.first()?.n as i32,
        Value::SRational(values) => values.first()?.n,
        _ => return None,
    };
    Some((0.001 * f64::from(numerator)).max(0.0) as f32)
}

/// Canon's focus distance as darktable reads it (`exif.cc:2530-2555`): FileInfo's
/// FocusDistanceUpper where it has one, 0 where that is 0 or below, else the mean of the
/// upper and lower where the lower is above 0; else ShotInfo's SubjectDistance; in m, in
/// darktable's float and double steps.
fn canon_focus_distance(note: &IFD) -> Option<f32> {
    let element = |tag: u16, at: usize| {
        let value = &note.get_entry(tag)?.value;
        value.get_i64(at).ok().flatten()
    };
    // Exiv2 reads FileInfo's elements as signed.
    let signed = |at| element(CANON_FILE_INFO, at).map(|v| f32::from(v as u16 as i16));
    if let Some(upper) = signed(CANON_FOCUS_DISTANCE_UPPER) {
        if upper <= 0.0 {
            return Some(0.0);
        }
        let mut distance = (f64::from(upper) / 100.0) as f32;
        if let Some(lower) = signed(CANON_FOCUS_DISTANCE_LOWER)
            && lower > 0.0
        {
            distance = (f64::from(distance) + f64::from(lower) / 100.0) as f32;
            distance = (f64::from(distance) / 2.0) as f32;
        }
        return Some(distance);
    }
    let subject = element(CANON_SHOT_INFO, CANON_SUBJECT_DISTANCE)?;
    Some((f64::from(subject as u16) / 100.0) as f32)
}

/// The Sony maker note the Exif IFD `exif` holds, rawler's parse of it, with or without its
/// "SONY DSC " header.
fn sony_note<R: Read + Seek>(reader: &mut R, exif: &IFD) -> Option<IFD> {
    let Value::Undefined(data) = &exif.get_entry(ExifTag::MakerNotes)?.value else {
        return None;
    };
    if data.len() < SONY_NOTE_LEAST {
        return None;
    }
    exif.parse_makernote(reader, OffsetMode::Absolute, &[])
        .ok()?
}

/// Sony's FocusPosition2: the byte at 0x2d of the note `note`'s tag 0x9402 once
/// deciphered, which Exiv2 reads for every model but those whose IFD0 Model starts with
/// "SLT-", "HV" or "ILCA-" (`sony2FpSelector`).
fn sony_focus_position(note: &IFD, model: &str) -> Option<u8> {
    if ["SLT-", "HV", "ILCA-"]
        .iter()
        .any(|prefix| model.starts_with(prefix))
    {
        return None;
    }
    let (Value::Undefined(bytes) | Value::Byte(bytes)) = &note.get_entry(SONY_2_FP)?.value else {
        return None;
    };
    bytes
        .get(SONY_FOCUS_POSITION_2)
        .map(|&byte| sony_decipher(byte))
}

/// Exiv2's `sonyTagDecipher` for one byte: below 249, the byte whose cube modulo 249 it
/// is; 249 and above, itself.
fn sony_decipher(byte: u8) -> u8 {
    if byte >= 249 {
        return byte;
    }
    (0..249u32)
        .find(|i| i * i * i % 249 == u32::from(byte))
        .map_or(byte, |i| i as u8)
}

/// The Panasonic maker note the Exif IFD `exif` holds, its directory after its 12-byte
/// header, which rawler's `parse_makernote` does not skip.
fn panasonic_note<R: Read + Seek>(reader: &mut R, exif: &IFD) -> Option<IFD> {
    let entry = exif.get_entry(ExifTag::MakerNotes)?;
    let Value::Undefined(data) = &entry.value else {
        return None;
    };
    if !data.starts_with(PANASONIC_HEADER) {
        return None;
    }
    let at = u32::try_from(entry.offset()?)
        .ok()?
        .checked_add(PANASONIC_HEADER.len() as u32)?;
    IFD::new(reader, at, exif.base, exif.corr, exif.endian, &[]).ok()
}

/// Panasonic's LensType as darktable copies `Exif.Panasonic.LensType`: Exiv2 prints the
/// text up to its first NUL, darktable trims it; a tag of no values Exiv2 takes as missing.
fn panasonic_lens_type(note: &IFD) -> Option<String> {
    match &note.get_entry(PANASONIC_LENS_TYPE)?.value {
        Value::Ascii(ascii) if has_values(ascii) => Some(
            ascii
                .strings()
                .first()
                .map_or("", |text| text.trim())
                .to_owned(),
        ),
        _ => None,
    }
}

/// Whether an ASCII tag holds any byte: a tag of none rawler reads as one empty string.
fn has_values(ascii: &TiffAscii) -> bool {
    !ascii.as_bytes().is_empty() || ascii.strings().iter().any(|text| !text.is_empty())
}

/// darktable's test of a shading compensation tag: one value, which Exiv2's `toLong` reads
/// as 1.
fn is_on(value: &Value) -> bool {
    value.count() == 1 && value.get_i64(0).ok().flatten() == Some(1)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rawler::formats::tiff::{Entry, Rational};

    use super::*;

    /// An IFD holding `entries`, each a tag and its value.
    pub(crate) fn ifd(entries: Vec<(u16, Value)>) -> IFD {
        let entries: BTreeMap<u16, Entry> = entries
            .into_iter()
            .map(|(tag, value)| {
                let entry = Entry {
                    tag,
                    value,
                    embedded: None,
                };
                (tag, entry)
            })
            .collect();
        IFD {
            entries,
            ..IFD::default()
        }
    }

    pub(crate) fn ascii(text: &str) -> Value {
        Value::Ascii(TiffAscii::new(text))
    }

    pub(crate) fn rational(n: u32, d: u32) -> Value {
        Value::Rational(vec![Rational::new(n, d)])
    }

    #[test]
    fn reads_ifd0_s_texts_trimmed_and_its_resolution() {
        let root = ifd(vec![
            (MAKE, ascii("OLYMPUS CORPORATION    ")),
            (MODEL, ascii("E-M1MarkIII     ")),
            (SOFTWARE, ascii("Version 1.0")),
            (IMAGE_DESCRIPTION, ascii("                               ")),
            (X_RESOLUTION, rational(300, 1)),
            (Y_RESOLUTION, rational(300, 1)),
        ]);
        let tags = of(&root, None);
        assert_eq!(tags.make.as_deref(), Some("OLYMPUS CORPORATION"));
        assert_eq!(tags.model.as_deref(), Some("E-M1MarkIII"));
        assert_eq!(tags.software.as_deref(), Some("Version 1.0"));
        // A description of spaces is none.
        assert_eq!(tags.image_description, None);
        // Inches where the unit is missing, as EXIF has it.
        assert_eq!(
            tags.resolution,
            Some(Resolution {
                x: 300.0,
                y: 300.0,
                unit: 2
            })
        );
        let centimetres = ifd(vec![
            (X_RESOLUTION, rational(118, 1)),
            (Y_RESOLUTION, rational(118, 1)),
            (RESOLUTION_UNIT, Value::Short(vec![3])),
        ]);
        assert_eq!(of(&centimetres, None).resolution.map(|r| r.unit), Some(3));
        // Half a resolution is none.
        let half = ifd(vec![(X_RESOLUTION, rational(72, 1))]);
        assert_eq!(of(&half, None).resolution, None);
    }

    #[test]
    fn reads_the_exif_ifd_s_tags() {
        let exif = ifd(vec![
            (DIGITAL_ZOOM_RATIO, rational(16, 16)),
            (CONTRAST, Value::Short(vec![1])),
            (SATURATION, Value::Short(vec![2])),
            (SHARPNESS, Value::Short(vec![0])),
            (IMAGE_UNIQUE_ID, ascii("4F2A0000000000000000000000000001")),
            (FOCAL_LENGTH_IN_35MM_FILM, Value::Short(vec![28])),
            (FOCAL_PLANE_X_RESOLUTION, rational(5_000_000, 1000)),
            (FOCAL_PLANE_RESOLUTION_UNIT, Value::Short(vec![3])),
            (PIXEL_X_DIMENSION, Value::Long(vec![6000])),
            (PIXEL_Y_DIMENSION, Value::Short(vec![4000])),
        ]);
        let tags = of(&ifd(Vec::new()), Some(&exif));
        assert_eq!(tags.digital_zoom, Some(1.0));
        assert_eq!(
            (tags.contrast, tags.saturation, tags.sharpness),
            (Some(1), Some(2), Some(0))
        );
        assert_eq!(
            tags.unique_image_id.as_deref(),
            Some("4F2A0000000000000000000000000001")
        );
        assert_eq!(tags.focal_length_35mm, Some(28.0));
        assert_eq!(
            tags.focal_plane,
            Some(FocalPlane {
                x: 5000.0,
                y: 0.0,
                unit: 3
            })
        );
        assert_eq!(tags.dimensions.exif, [6000, 4000]);
        // A zero denominator reads as 0, and a 35 mm equivalent of 0 as unknown.
        let zero = ifd(vec![
            (DIGITAL_ZOOM_RATIO, rational(0, 0)),
            (FOCAL_LENGTH_IN_35MM_FILM, Value::Short(vec![0])),
        ]);
        let tags = of(&ifd(Vec::new()), Some(&zero));
        assert_eq!(
            (tags.digital_zoom, tags.focal_length_35mm),
            (Some(0.0), None)
        );
        // A tag of another type than the standard's is none.
        let odd = ifd(vec![
            (CONTRAST, ascii("high")),
            (MAKE, Value::Short(vec![1])),
        ]);
        let tags = of(&odd, Some(&odd));
        assert_eq!((tags.contrast, tags.make), (None, None));
    }

    /// A Panasonic raw's own Exif IFD has no FocalLengthIn35mmFilm: the embedded JPEG's has
    /// it, which Exiv2 merges; a value the raw has is kept.
    #[test]
    fn a_panasonic_raw_takes_the_35mm_equivalent_from_its_embedded_jpeg() {
        let own = of(
            &ifd(vec![(MAKE, ascii("Panasonic"))]),
            Some(&ifd(Vec::new())),
        );
        assert_eq!(own.focal_length_35mm, None);
        let jpeg_exif = ifd(vec![(FOCAL_LENGTH_IN_35MM_FILM, Value::Short(vec![24]))]);
        let jpeg = of(&ifd(vec![(SOFTWARE, ascii("Ver.1.0"))]), Some(&jpeg_exif));
        let merged = own.or(jpeg);
        assert_eq!(merged.focal_length_35mm, Some(24.0));
        assert_eq!(merged.software.as_deref(), Some("Ver.1.0"));
        let own = ifd(vec![(FOCAL_LENGTH_IN_35MM_FILM, Value::Short(vec![28]))]);
        let kept = of(&ifd(Vec::new()), Some(&own)).or(of(&ifd(Vec::new()), Some(&jpeg_exif)));
        assert_eq!(kept.focal_length_35mm, Some(28.0));
    }

    #[test]
    fn reads_the_first_sub_ifd_s_size_only_for_the_primary_image() {
        let mut root = ifd(vec![
            (IMAGE_WIDTH, Value::Long(vec![256])),
            (IMAGE_LENGTH, Value::Long(vec![171])),
        ]);
        let raw = ifd(vec![
            (NEW_SUBFILE_TYPE, Value::Long(vec![0])),
            (IMAGE_WIDTH, Value::Long(vec![6048])),
            (IMAGE_LENGTH, Value::Long(vec![4024])),
        ]);
        root.sub.insert(SUB_IFDS, vec![raw]);
        let dimensions = of(&root, None).dimensions;
        assert_eq!(dimensions.sub_image, Some([6048, 4024]));
        assert_eq!(dimensions.image, [256, 171]);
        let preview = ifd(vec![(NEW_SUBFILE_TYPE, Value::Long(vec![1]))]);
        root.sub.insert(SUB_IFDS, vec![preview]);
        assert_eq!(of(&root, None).dimensions.sub_image, None);
    }

    /// darktable reads Exif.Canon.FocalLength at its second value where it has four.
    #[test]
    fn reads_a_canon_focal_length_of_four_values_at_its_second() {
        let note = |value| ifd(vec![(CANON_FOCAL_LENGTH, value)]);
        let four = note(Value::Short(vec![0, 28, 52635, 63988]));
        assert_eq!(canon_focal_length(&four), Some(28.0));
        let one = note(Value::Short(vec![50]));
        assert_eq!(canon_focal_length(&one), Some(50.0));
        let three = note(Value::Short(vec![1, 70, 0]));
        assert_eq!(canon_focal_length(&three), Some(1.0));
        assert_eq!(canon_focal_length(&note(Value::Short(Vec::new()))), None);
        assert_eq!(canon_focal_length(&ifd(Vec::new())), None);
    }

    #[test]
    fn a_file_that_is_no_raw_has_none() {
        let source = RawSource::new_from_slice(b"not a raw file at all");
        assert_eq!(read(&source), None);
    }

    /// A Panasonic JPEG's EXIF is read only after SOI, APP1, its length and "Exif\0\0".
    #[test]
    fn an_embedded_jpeg_is_read_only_where_its_exif_comes_first() {
        let exif = *b"\xff\xd8\xff\xe1\x12\x34Exif\0\0";
        assert!(starts_with_exif(&exif));
        // JFIF's APP0 first, a wrong signature, a cut start.
        assert!(!starts_with_exif(b"\xff\xd8\xff\xe0\x00\x10JFIF\0\x01"));
        assert!(!starts_with_exif(b"\xff\xd8\xff\xe1\x12\x34Exif\0\x01"));
        assert!(!starts_with_exif(&exif[..8]));
    }
}

/// The maker notes' values: the focus distances, Panasonic's lens type and the shading
/// compensation.
#[cfg(test)]
mod maker_note_tests {
    use super::tests::{ascii, ifd, rational};
    use super::*;

    /// Canon's arrays as rawler reads them: 16-bit values, `values` from index 0.
    fn canon_note(shot_info: Option<Vec<u16>>, file_info: Option<Vec<u16>>) -> IFD {
        let mut entries = Vec::new();
        if let Some(values) = shot_info {
            entries.push((CANON_SHOT_INFO, Value::Short(values)));
        }
        if let Some(values) = file_info {
            entries.push((CANON_FILE_INFO, Value::Short(values)));
        }
        ifd(entries)
    }

    /// An array with `upper` and `lower` at FileInfo's indices, or `subject` at ShotInfo's.
    fn file_info(upper: i16, lower: Option<i16>) -> Vec<u16> {
        let mut values = vec![0; CANON_FOCUS_DISTANCE_UPPER + 1];
        values[CANON_FOCUS_DISTANCE_UPPER] = upper as u16;
        if let Some(lower) = lower {
            values.push(lower as u16);
        }
        values
    }

    fn shot_info(subject: u16) -> Vec<u16> {
        let mut values = vec![0; CANON_SUBJECT_DISTANCE + 1];
        values[CANON_SUBJECT_DISTANCE] = subject;
        values
    }

    /// darktable's Canon reading: the mean of FileInfo's upper and lower distances, the
    /// upper alone where the lower is 0 or missing, 0 where the upper is 0 or below, which
    /// stops the search; ShotInfo's SubjectDistance only without FileInfo's upper.
    #[test]
    fn reads_canon_s_focus_distance_as_darktable() {
        // mire1.cr2's 378 and 286 cm, which darktable shows as 3.32 m.
        let both = canon_note(Some(shot_info(500)), Some(file_info(378, Some(286))));
        assert_eq!(canon_focus_distance(&both), Some(3.32));
        let upper = canon_note(None, Some(file_info(51, Some(0))));
        assert_eq!(canon_focus_distance(&upper), Some(0.51));
        let no_lower = canon_note(None, Some(file_info(96, None)));
        assert_eq!(canon_focus_distance(&no_lower), Some(0.96));
        // The 90D's −1: none, ShotInfo's never read.
        let unknown = canon_note(Some(shot_info(494)), Some(file_info(-1, Some(527))));
        assert_eq!(canon_focus_distance(&unknown), Some(0.0));
        let zero = canon_note(Some(shot_info(494)), Some(file_info(0, Some(0))));
        assert_eq!(canon_focus_distance(&zero), Some(0.0));
        // A FileInfo too short for the upper distance, then ShotInfo's, in cm.
        let short = canon_note(Some(shot_info(494)), Some(vec![0; 10]));
        assert_eq!(canon_focus_distance(&short), Some(4.94));
        assert_eq!(canon_focus_distance(&canon_note(None, None)), None);
        assert_eq!(
            canon_focus_distance(&canon_note(Some(vec![0; 5]), None)),
            None
        );
    }

    /// The numerator in mm, whatever the denominator, and none below 0.
    #[test]
    fn reads_olympus_s_focus_distance_as_darktable() {
        let info = |value| ifd(vec![(OLYMPUS_FOCUS_DISTANCE, value)]);
        assert_eq!(
            olympus_focus_distance(&info(rational(3225, 10))),
            Some(3.225)
        );
        assert_eq!(olympus_focus_distance(&info(rational(605, 1))), Some(0.605));
        // A numerator past i32's range reads as negative, so 0.
        assert_eq!(
            olympus_focus_distance(&info(rational(u32::MAX, 1))),
            Some(0.0)
        );
        assert_eq!(olympus_focus_distance(&info(Value::Short(vec![605]))), None);
        assert_eq!(olympus_focus_distance(&ifd(Vec::new())), None);
    }

    /// Exiv2's cipher: a byte `b` below 249 is enciphered as `b³ mod 249`.
    #[test]
    fn deciphers_sony_s_bytes_as_exiv2() {
        for b in 0..249u32 {
            assert_eq!(u32::from(sony_decipher((b * b * b % 249) as u8)), b);
        }
        for b in 249..=255 {
            assert_eq!(sony_decipher(b), b);
        }
    }

    #[test]
    fn reads_sony_s_focus_position_but_for_the_models_exiv2_leaves_out() {
        // 208 enciphered, the ILCE-1's position.
        let mut bytes = vec![0; SONY_FOCUS_POSITION_2 + 1];
        bytes[SONY_FOCUS_POSITION_2] = (208u32 * 208 * 208 % 249) as u8;
        let note = ifd(vec![(SONY_2_FP, Value::Undefined(bytes))]);
        assert_eq!(sony_focus_position(&note, "ILCE-1"), Some(208));
        for model in ["SLT-A99V", "HV", "ILCA-99M2"] {
            assert_eq!(sony_focus_position(&note, model), None);
        }
        let short = ifd(vec![(
            SONY_2_FP,
            Value::Undefined(vec![0; SONY_FOCUS_POSITION_2]),
        )]);
        assert_eq!(sony_focus_position(&short, "ILCE-1"), None);
        assert_eq!(sony_focus_position(&ifd(Vec::new()), "ILCE-1"), None);
    }

    #[test]
    fn reads_panasonic_s_lens_type_up_to_its_first_nul_trimmed() {
        let note = |value| ifd(vec![(PANASONIC_LENS_TYPE, value)]);
        let lens = note(ascii("SAMYANG 35-150mm F2-2.8              "));
        assert_eq!(
            panasonic_lens_type(&lens).as_deref(),
            Some("SAMYANG 35-150mm F2-2.8")
        );
        // A blank tag is still the lens darktable takes: none.
        let blank = note(Value::Ascii(TiffAscii::new_from_raw(&[0; 60])));
        assert_eq!(panasonic_lens_type(&blank).as_deref(), Some(""));
        assert_eq!(panasonic_lens_type(&note(Value::Short(vec![1]))), None);
        assert_eq!(panasonic_lens_type(&ifd(Vec::new())), None);
    }

    /// One value, 1; anything else is off.
    #[test]
    fn a_shading_compensation_tag_is_on_for_one_value_of_1() {
        assert!(is_on(&Value::Short(vec![1])));
        assert!(!is_on(&Value::Short(vec![0])));
        assert!(!is_on(&Value::Short(vec![1, 1])));
        assert!(!is_on(&Value::Short(Vec::new())));
        assert!(!is_on(&ascii("1")));
    }

    /// A little-endian TIFF: IFD0 holding an Exif IFD pointer, the Exif IFD holding the
    /// maker note `note`, which starts at the returned offset.
    fn tiff_with_maker_note(make: &str, note: &dyn Fn(u32) -> Vec<u8>) -> Vec<u8> {
        let mut make = make.as_bytes().to_vec();
        make.push(0);
        // IFD0 at 8: two entries, Make and ExifOffset, then the next IFD's offset.
        let make_at = 8 + 2 + 2 * 12 + 4;
        let exif_at = make_at + make.len() as u32;
        let note_at = exif_at + 2 + 12 + 4;
        let note = note(note_at);
        let mut tiff = b"II*\0".to_vec();
        tiff.extend_from_slice(&8u32.to_le_bytes());
        tiff.extend_from_slice(&2u16.to_le_bytes());
        for (tag, kind, count, value) in [
            (MAKE, 2u16, make.len() as u32, make_at),
            (0x8769, 4, 1, exif_at),
        ] {
            tiff.extend_from_slice(&tag.to_le_bytes());
            tiff.extend_from_slice(&kind.to_le_bytes());
            tiff.extend_from_slice(&count.to_le_bytes());
            tiff.extend_from_slice(&value.to_le_bytes());
        }
        tiff.extend_from_slice(&0u32.to_le_bytes());
        tiff.extend_from_slice(&make);
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x927cu16.to_le_bytes());
        tiff.extend_from_slice(&7u16.to_le_bytes());
        tiff.extend_from_slice(&(note.len() as u32).to_le_bytes());
        tiff.extend_from_slice(&note_at.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());
        tiff.extend_from_slice(&note);
        tiff
    }

    /// A Panasonic maker note at `at` with its header, then a directory of a LensType of
    /// `lens` and a ShadingCompensation of `shading`, its offsets from the TIFF's start.
    fn panasonic_note_bytes(at: u32, lens: &[u8], shading: u16) -> Vec<u8> {
        let mut note = PANASONIC_HEADER.to_vec();
        let lens_at = at + note.len() as u32 + 2 + 2 * 12 + 4;
        note.extend_from_slice(&2u16.to_le_bytes());
        note.extend_from_slice(&PANASONIC_LENS_TYPE.to_le_bytes());
        note.extend_from_slice(&2u16.to_le_bytes());
        note.extend_from_slice(&(lens.len() as u32).to_le_bytes());
        note.extend_from_slice(&lens_at.to_le_bytes());
        note.extend_from_slice(&PANASONIC_SHADING_COMPENSATION.to_le_bytes());
        note.extend_from_slice(&3u16.to_le_bytes());
        note.extend_from_slice(&1u32.to_le_bytes());
        note.extend_from_slice(&u32::from(shading).to_le_bytes());
        note.extend_from_slice(&0u32.to_le_bytes());
        note.extend_from_slice(lens);
        note
    }

    /// Panasonic's maker note, behind a header rawler's own parse does not skip: its lens
    /// type and its shading compensation, on and off.
    #[test]
    fn reads_a_panasonic_maker_note_s_lens_type_and_shading_compensation() {
        for shading in [1, 0] {
            let tiff = tiff_with_maker_note("Panasonic", &|at| {
                panasonic_note_bytes(at, b"LEICA DG 12-60/F2.8-4.0\0", shading)
            });
            let tags = read(&RawSource::new_from_slice(&tiff)).unwrap();
            assert_eq!(tags.make.as_deref(), Some("Panasonic"));
            assert_eq!(
                tags.panasonic_lens_type.as_deref(),
                Some("LEICA DG 12-60/F2.8-4.0")
            );
            assert_eq!(tags.shading_compensation, shading == 1);
        }
        // Without the header the note is not Panasonic's.
        let tiff = tiff_with_maker_note("Panasonic", &|at| {
            panasonic_note_bytes(at, b"LEICA\0", 1)[PANASONIC_HEADER.len()..].to_vec()
        });
        let tags = read(&RawSource::new_from_slice(&tiff)).unwrap();
        assert_eq!(
            (tags.panasonic_lens_type, tags.shading_compensation),
            (None, false)
        );
    }

    /// A maker note cut short, of every maker read here, reads as none without a panic.
    #[test]
    fn a_maker_note_cut_short_reads_as_none() {
        for (make, head) in [
            ("Panasonic", PANASONIC_HEADER),
            ("SONY", b"SONY DSC \0\0\0"),
            ("Canon", b"\x05\0"),
            ("OLYMPUS", b"OLYMPUS\0II\x03\0"),
            ("OM Digital Solutions", b"OM SYSTEM\0\0\0II\x04\0"),
        ] {
            for len in [0, 1, head.len(), head.len() + 2] {
                let mut note = head.to_vec();
                note.resize(len, 0xff);
                let tiff = tiff_with_maker_note(make, &|_| note.clone());
                let tags = read(&RawSource::new_from_slice(&tiff)).unwrap();
                assert_eq!(tags.maker_focus_distance, None, "{make} {len}");
                assert_eq!(tags.sony_focus_position, None, "{make} {len}");
                assert_eq!(tags.panasonic_lens_type, None, "{make} {len}");
                assert!(!tags.shading_compensation, "{make} {len}");
            }
        }
    }
}
