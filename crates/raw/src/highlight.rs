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

//! The exposure a camera holds back from the raw in a highlight-preserving mode, as
//! darktable estimates it from the maker notes (`_check_highlight_preservation` in
//! `src/common/exif.cc`, its `exif_highlight_preservation`), reading them through Exiv2
//! 0.28, over rawler's public parsers (`docs/ports/exposure.md`).
//!
//! darktable reads the first of these it finds: Canon's Auto Lighting Optimizer with its
//! Highlight Tone Priority, Fujifilm's dynamic range, Nikon's HLG tone mode or else its
//! Active D-Lighting, Olympus's gradation, Pentax's dynamic range expansion. Pentax's
//! never counts with Exiv2 0.28, which darktable reads it through as an empty data area,
//! and Sony's is left to do in darktable, so neither is read here. Canon's Highlight Tone
//! Priority and Nikon's order follow darktable 5.8.0 (`release-5.8.0`, commits
//! a8908e2622 and 4a67b36f52), ahead of the reference release.

use std::io::{Read, Seek};

use rawler::bits::Endian;
use rawler::formats::bmff::Bmff;
use rawler::formats::bmff::ext_cr3::cr3desc::Cr3DescBox;
use rawler::formats::tiff::ifd::OffsetMode;
use rawler::formats::tiff::reader::TiffReader;
use rawler::formats::tiff::{GenericTiffReader, IFD, Value};
use rawler::rawsource::RawSource;
use rawler::tags::ExifTag;

use crate::lens::raf_maker_note;

/// A highlight-preserving mode as the maker notes record it: the tag darktable reads, the
/// first of its list the raw holds, with the values Exiv2's `toLong` reads.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mode {
    /// Canon's LightingOpt (0x4018), which Exiv2 decodes into its `CanonLiOp` array.
    Canon {
        /// The Auto Lighting Optimizer, the tag's third value,
        /// `CanonLiOp.AutoLightingOptimizer`: 0 standard, 1 low, 2 strong, 3 off.
        optimizer: i64,
        /// Highlight Tone Priority, its fourth, `CanonLiOp.HighlightTonePriority`: 0 off,
        /// 1 on (D+), 2 enhanced (D+2); `None` where the tag holds no fourth value.
        tone_priority: Option<i64>,
    },
    /// Fujifilm's DevelopmentDynamicRange (0x1403), or AutoDynamicRange (0x140b) where it
    /// is missing: 100, 200 or 400 %.
    Fujifilm(i64),
    /// Nikon's ColorSpace (0x001e) at 4, the HLG tone mode.
    NikonHlg,
    /// Nikon's ActiveDLighting (0x0022), where ColorSpace is not HLG: 0 off, 1 low, 3
    /// normal, 5 high, 7 extra high, 8 to 11 extra high 1 to 4, 65535 auto.
    NikonActiveDLighting(i64),
    /// Olympus's Gradation, CameraSettings' (0x2020, tag 0x050f), or RawDevelopment2's
    /// (0x2031, tag 0x0112) where it is missing: normal, auto, low key or high key in the
    /// first three values, a fourth 1 where auto overrode the user's choice.
    OlympusGradation(Vec<i64>),
}

/// darktable's estimate of the exposure `mode` holds back, in EV, as
/// `_check_highlight_preservation` sets `exif_highlight_preservation`: 0 where it
/// estimates none.
pub(crate) fn bias(mode: &Mode) -> f32 {
    match mode {
        Mode::Canon {
            optimizer,
            tone_priority,
        } => {
            let optimizer = match optimizer {
                0 => 0.50,
                1 => 0.33,
                2 => 0.66,
                _ => 0.0,
            };
            // D+ and D+2 both hold about 1 EV back, on top of the optimizer's.
            if tone_priority.is_some_and(|state| state > 0) {
                optimizer + 1.0
            } else {
                optimizer
            }
        }
        Mode::Fujifilm(range) => match range {
            200 => 1.0,
            400 => 2.0,
            _ => 0.0,
        },
        Mode::NikonHlg => 2.0,
        // darktable: low changes no exposure; auto's strength is unknown.
        Mode::NikonActiveDLighting(level) => match level {
            3 => 0.33,
            5 => 0.66,
            7 => 1.00,
            8 => 1.10,
            9 => 1.20,
            10 => 1.30,
            11 => 1.33,
            _ => 0.0,
        },
        Mode::OlympusGradation(values) => {
            let value = |i: usize| values.get(i).copied().unwrap_or(0);
            if value(3) == 1 {
                // Auto overriding the user's choice, reported as −0.3 EV.
                0.33
            } else if (value(0), value(1), value(2)) == (-1, -1, 1) {
                // Low key, reported as −1 EV, which 0.66 matches the camera's JPEG better.
                0.66
            } else {
                // High key's deliberate overexposure darktable leaves alone.
                0.0
            }
        }
    }
}

/// The exposure the raw's highlight-preserving mode holds back, in EV, as darktable
/// estimates it: 0 where its maker notes record none darktable reads.
pub(crate) fn read(source: &RawSource, make: &str) -> f32 {
    mode(source, make).map_or(0.0, |mode| bias(&mode))
}

/// The mode the raw's maker notes record, as darktable finds it; `None` where they record
/// none darktable reads, or do not parse.
pub(crate) fn mode(source: &RawSource, make: &str) -> Option<Mode> {
    if let Some(note) = raf_maker_note(source) {
        return fujifilm(&note);
    }
    if let Some(note) = cr3_maker_note(source) {
        return canon(&note);
    }
    let mut reader = source.reader();
    let tiff = GenericTiffReader::new(&mut reader, 0, 0, None, &[]).ok()?;
    let exif = tiff.find_first_ifd_with_tag(ExifTag::MakerNotes)?;
    let Value::Undefined(data) = &exif.get_entry(ExifTag::MakerNotes)?.value else {
        return None;
    };
    // Exiv2 tells the maker notes apart by the make and their header, as here. rawler's
    // `parse_makernote` indexes the note's first bytes unchecked, so a note too short for
    // what it reads of its format is none.
    if data.starts_with(b"Nikon\0\x02") {
        if data.len() < NIKON_LEAST {
            return None;
        }
        nikon(
            &exif
                .parse_makernote(&mut reader, OffsetMode::Absolute, &[])
                .ok()??,
        )
    } else if data.starts_with(b"OLYMPUS\0") || data.starts_with(b"OM SYSTEM\0") {
        olympus(&mut reader, exif, data)
    } else if make.starts_with("Canon") {
        canon(&canon_maker_note(&mut reader, exif, data)?)
    } else {
        None
    }
}

/// What rawler's `parse_makernote` reads of any note before it knows its format: its first
/// 9 bytes, compared with "SONY DSC ". A headerless note, Canon's, needs no more.
const HEADERLESS_LEAST: usize = 9;

/// What it reads of a Nikon note: the byte order after its 10-byte header.
const NIKON_LEAST: usize = 12;

/// The Exif IFD `exif`'s Canon maker note, `data`, a headerless directory; `None` where
/// it does not parse.
pub(crate) fn canon_maker_note<R: Read + Seek>(
    reader: &mut R,
    exif: &IFD,
    data: &[u8],
) -> Option<IFD> {
    if data.len() < HEADERLESS_LEAST {
        return None;
    }
    exif.parse_makernote(reader, OffsetMode::Absolute, &[])
        .ok()?
}

/// A CR3's Canon maker note, the TIFF in its CMT3 box; `None` for a raw that is not one.
fn cr3_maker_note(source: &RawSource) -> Option<IFD> {
    Some(cr3_description(source)?.cmt3.tiff.root_ifd().clone())
}

/// A CR3's Canon description box, whose CMT1 to CMT4 boxes hold its IFD0, its Exif IFD,
/// its maker note and its GPS IFD, each a TIFF of its own; `None` for a raw that is not
/// one or whose boxes do not parse.
pub(crate) fn cr3_description(source: &RawSource) -> Option<Cr3DescBox> {
    if source.subview(4, 8).ok()? != b"ftypcrx " {
        return None;
    }
    let bmff = Bmff::new(&mut source.reader()).ok()?;
    bmff.filebox.moov.cr3desc
}

/// A tag's values as Exiv2's `toLong` reads each, where darktable's `FIND_EXIF_TAG` finds
/// the tag: present and holding at least one value.
fn longs(ifd: &IFD, tag: u16) -> Option<Vec<i64>> {
    integers(&ifd.get_entry(tag)?.value)
}

/// Every value as an integer; `None` for no values, or where any is no number rawler can
/// convert (bytes of an undefined type, text), which reads as unknown rather than as 0,
/// since 0 is a mode of its own (Canon's standard optimizer).
fn integers(value: &Value) -> Option<Vec<i64>> {
    let values = (0..value.count())
        .map(|i| value.get_i64(i).ok().flatten())
        .collect::<Option<Vec<i64>>>()?;
    (!values.is_empty()).then_some(values)
}

/// Canon's: LightingOpt's third and fourth values, where Exiv2 0.28 decodes LightingOpt
/// into the CanonLiOp array and darktable reads its AutoLightingOptimizer and, as 5.8.0
/// does, its HighlightTonePriority.
fn canon(note: &IFD) -> Option<Mode> {
    let values = longs(note, 0x4018)?;
    Some(Mode::Canon {
        optimizer: *values.get(2)?,
        tone_priority: values.get(3).copied(),
    })
}

/// Fujifilm's: DevelopmentDynamicRange, else AutoDynamicRange.
fn fujifilm(note: &IFD) -> Option<Mode> {
    longs(note, 0x1403)
        .or_else(|| longs(note, 0x140b))
        .map(|values| Mode::Fujifilm(values[0]))
}

/// Nikon's: ColorSpace where it is HLG, else ActiveDLighting, as darktable 5.8.0 reads
/// them. The reference release stopped at any ColorSpace, so read no Active D-Lighting
/// on a raw that records one.
fn nikon(note: &IFD) -> Option<Mode> {
    if longs(note, 0x001e).is_some_and(|values| values[0] == 4) {
        return Some(Mode::NikonHlg);
    }
    longs(note, 0x0022).map(|values| Mode::NikonActiveDLighting(values[0]))
}

/// Olympus's and OM System's: the Gradation of CameraSettings, else of RawDevelopment2.
/// Their maker note is a TIFF directory after a header, "OLYMPUS\0" and a byte order in
/// 12 bytes or "OM SYSTEM" and one in 16, its offsets from the note's start, and each of
/// the two is a directory of its own: at the offset its tag holds where the tag is a
/// directory pointer, or at the tag's own data where it is of the undefined type.
fn olympus<R: Read + Seek>(reader: &mut R, exif: &IFD, data: &[u8]) -> Option<Mode> {
    let gradation = |reader: &mut R, directory: u16, tag: u16| {
        longs(&olympus_directory(reader, exif, data, directory)?, tag)
    };
    gradation(reader, 0x2020, 0x050f)
        .or_else(|| gradation(reader, 0x2031, 0x0112))
        .map(Mode::OlympusGradation)
}

/// Where the maker note the Exif IFD `exif` holds starts in the file: what its directories'
/// offsets are relative to.
pub(crate) fn olympus_note_start(exif: &IFD) -> Option<u32> {
    exif.base
        .checked_add(u32::try_from(exif.get_entry(ExifTag::MakerNotes)?.offset()?).ok()?)
}

/// The sub-directory `directory` of the Olympus or OM System maker note `data`, which the
/// Exif IFD `exif` holds, as Exiv2 reads it: CameraSettings (0x2020), RawDevelopment2
/// (0x2031) or Equipment (0x2010); `None` where the note or the directory does not parse.
pub(crate) fn olympus_directory<R: Read + Seek>(
    reader: &mut R,
    exif: &IFD,
    data: &[u8],
    directory: u16,
) -> Option<IFD> {
    let start = olympus_note_start(exif)?;
    let header: usize = if data.starts_with(b"OLYMPUS\0") {
        12
    } else {
        16
    };
    let endian = match data.get(header - 4..header - 2)? {
        b"II" => Endian::Little,
        b"MM" => Endian::Big,
        _ => return None,
    };
    start.checked_add(header as u32)?;
    let note = IFD::new(reader, header as u32, start, 0, endian, &[]).ok()?;
    let entry = note.get_entry(directory)?;
    let at = match entry.value {
        Value::Undefined(_) => u32::try_from(entry.offset()?).ok()?,
        _ => note
            .get_entry_raw_with_len(directory, reader, 4)
            .ok()??
            .get_force_u32(0),
    };
    start.checked_add(at)?;
    IFD::new(reader, at, start, 0, endian, &[]).ok()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    #[test]
    fn darktable_s_estimates_by_mode() {
        // The optimizer's estimate, and 1 EV more with Highlight Tone Priority on.
        let canon = [
            (0, None, 0.5),
            (1, None, 0.33),
            (2, None, 0.66),
            (3, None, 0.0),
            (0, Some(0), 0.5),
            (3, Some(0), 0.0),
            (0, Some(1), 1.5),
            (1, Some(2), 0.33 + 1.0),
            (2, Some(1), 0.66 + 1.0),
            (3, Some(1), 1.0),
            (3, Some(2), 1.0),
        ];
        for (optimizer, tone_priority, ev) in canon {
            let mode = Mode::Canon {
                optimizer,
                tone_priority,
            };
            assert_eq!(bias(&mode), ev, "{mode:?}");
        }
        for (range, ev) in [(100, 0.0), (200, 1.0), (400, 2.0)] {
            assert_eq!(bias(&Mode::Fujifilm(range)), ev, "Fujifilm DR{range}");
        }
        assert_eq!(bias(&Mode::NikonHlg), 2.0);
        let nikon = [
            (0, 0.0),
            (1, 0.0),
            (3, 0.33),
            (5, 0.66),
            (7, 1.0),
            (8, 1.1),
            (9, 1.2),
            (10, 1.3),
            (11, 1.33),
            (65535, 0.0),
        ];
        for (level, ev) in nikon {
            assert_eq!(bias(&Mode::NikonActiveDLighting(level)), ev, "ADL {level}");
        }
        let olympus: [(&[i64], f32); 6] = [
            // Normal, user-selected: the corpus's two.
            (&[0, -1, 1, 0], 0.0),
            // Auto overriding the user's choice.
            (&[0, -1, 1, 1], 0.33),
            // Low key, then high key, which is left alone.
            (&[-1, -1, 1, 0], 0.66),
            (&[-1, -1, 1], 0.66),
            (&[1, -1, 1, 0], 0.0),
            // Auto, chosen by the user.
            (&[-1, -1, 2, 0], 0.0),
        ];
        for (values, ev) in olympus {
            assert_eq!(
                bias(&Mode::OlympusGradation(values.to_vec())),
                ev,
                "{values:?}"
            );
        }
    }

    #[test]
    fn a_value_that_is_no_number_reads_as_unknown() {
        assert_eq!(integers(&Value::SLong(vec![0, 1, 0])), Some(vec![0, 1, 0]));
        assert_eq!(integers(&Value::Undefined(vec![0, 1, 0, 0])), None);
        assert_eq!(integers(&Value::Short(Vec::new())), None);
    }

    /// A little-endian TIFF whose first directory holds only a maker note of `note`.
    fn tiff_with_maker_note(note: &[u8]) -> Vec<u8> {
        let mut tiff = b"II*\0".to_vec();
        tiff.extend_from_slice(&8u32.to_le_bytes());
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x927cu16.to_le_bytes());
        tiff.extend_from_slice(&7u16.to_le_bytes());
        tiff.extend_from_slice(&(note.len() as u32).to_le_bytes());
        if note.len() <= 4 {
            let mut inline = note.to_vec();
            inline.resize(4, 0);
            tiff.extend_from_slice(&inline);
        } else {
            tiff.extend_from_slice(&26u32.to_le_bytes());
        }
        tiff.extend_from_slice(&0u32.to_le_bytes());
        if note.len() > 4 {
            tiff.extend_from_slice(note);
        }
        tiff
    }

    #[test]
    fn a_broken_maker_note_reads_as_none_without_panicking() {
        let read = |note: &[u8], make: &str| {
            let tiff = tiff_with_maker_note(note);
            mode(&RawSource::new_from_slice(&tiff), make)
        };
        let padded = |head: &[u8]| {
            let mut note = head.to_vec();
            note.resize(64, 0);
            note
        };
        // A byte order that is neither, and a header cut short.
        assert_eq!(read(&padded(b"OLYMPUS\0XX\x03\0"), "OLYMPUS"), None);
        assert_eq!(
            read(&padded(b"OM SYSTEM\0\0\0ZZ\x04\0"), "OM Digital"),
            None
        );
        assert_eq!(read(b"OM SYSTEM\0\0\0II", "OM Digital"), None);
        // Shorter than rawler's `parse_makernote` reads, and empty.
        for note in [&b"Nikon\0\x02"[..], b"\x01\0", b""] {
            assert_eq!(read(note, "Canon"), None);
            assert_eq!(read(note, "NIKON"), None);
        }
    }

    #[test]
    fn a_short_canon_note_still_reads() {
        // The shortest Canon note darktable reads, 30 bytes: a directory of one
        // LightingOpt entry, then its three LONGs, the size and the optimizer standard,
        // +0.5 EV in darktable, with no Highlight Tone Priority.
        let note = canon_note(&[12, 0, 0]);
        assert_eq!(note.len(), 30);
        let tiff = tiff_with_maker_note(&note);
        let source = RawSource::new_from_slice(&tiff);
        assert_eq!(
            mode(&source, "Canon"),
            Some(Mode::Canon {
                optimizer: 0,
                tone_priority: None
            })
        );
        assert_eq!(read(&source, "Canon"), 0.5);
    }

    /// A Canon maker note of one LightingOpt entry, its `values` as SLONGs after the
    /// directory, at byte 44 of the TIFF [`tiff_with_maker_note`] puts the note in.
    fn canon_note(values: &[i32]) -> Vec<u8> {
        let mut note = 1u16.to_le_bytes().to_vec();
        note.extend_from_slice(&0x4018u16.to_le_bytes());
        note.extend_from_slice(&9u16.to_le_bytes());
        note.extend_from_slice(&(values.len() as u32).to_le_bytes());
        note.extend_from_slice(&44u32.to_le_bytes());
        note.extend_from_slice(&0u32.to_le_bytes());
        for value in values {
            note.extend_from_slice(&value.to_le_bytes());
        }
        note
    }

    /// A Nikon type 3 maker note: "Nikon\0", its version, then a little-endian TIFF whose
    /// directory holds each of `tags` as one SHORT.
    fn nikon_note(tags: &[(u16, u16)]) -> Vec<u8> {
        let mut note = b"Nikon\0\x02\x10\0\0II*\0".to_vec();
        note.extend_from_slice(&8u32.to_le_bytes());
        note.extend_from_slice(&(tags.len() as u16).to_le_bytes());
        for (tag, value) in tags {
            note.extend_from_slice(&tag.to_le_bytes());
            note.extend_from_slice(&3u16.to_le_bytes());
            note.extend_from_slice(&1u32.to_le_bytes());
            note.extend_from_slice(&value.to_le_bytes());
            note.extend_from_slice(&[0, 0]);
        }
        note.extend_from_slice(&0u32.to_le_bytes());
        note
    }

    /// What darktable 5.8.0 reads from each maker note, and the exposure it estimates.
    #[test]
    fn canon_s_tone_priority_and_nikon_s_active_d_lighting_read_as_5_8_0_reads_them() {
        let read_note = |note: &[u8], make: &str| {
            let source = RawSource::new_from_slice(&tiff_with_maker_note(note));
            (mode(&source, make), read(&source, make))
        };
        // LightingOpt's size, peripheral illumination, optimizer and Highlight Tone
        // Priority: D+ and D+2 with the optimizer standard and off, then each alone and
        // neither.
        let canon = [
            ([16, 0, 0, 1], 1.5),
            ([16, 0, 3, 2], 1.0),
            ([16, 0, 0, 0], 0.5),
            ([16, 0, 3, 0], 0.0),
        ];
        for (values, ev) in canon {
            let expected = Mode::Canon {
                optimizer: i64::from(values[2]),
                tone_priority: Some(i64::from(values[3])),
            };
            let read = read_note(&canon_note(&values), "Canon");
            assert_eq!(read, (Some(expected), ev), "{values:?}");
        }
        // ColorSpace (0x001e) and ActiveDLighting (0x0022): Active D-Lighting under sRGB
        // and Adobe RGB, which 5.6.2 left unread, and with no colour space; HLG over
        // Active D-Lighting; neither.
        let adl = |level| Some(Mode::NikonActiveDLighting(level));
        let nikon: [(&[(u16, u16)], _, _); 6] = [
            (&[(0x1e, 1), (0x22, 3)], adl(3), 0.33),
            (&[(0x1e, 2), (0x22, 7)], adl(7), 1.0),
            (&[(0x22, 5)], adl(5), 0.66),
            (&[(0x1e, 4), (0x22, 5)], Some(Mode::NikonHlg), 2.0),
            (&[(0x1e, 1), (0x22, 0)], adl(0), 0.0),
            (&[(0x1e, 1)], None, 0.0),
        ];
        for (tags, expected, ev) in nikon {
            let read = read_note(&nikon_note(tags), "NIKON");
            assert_eq!(read, (expected, ev), "{tags:?}");
        }
    }

    fn corpus_dir() -> PathBuf {
        std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
            PathBuf::from,
        )
    }

    /// Exiv2 0.28.9's reading of the tags darktable 5.8.0 reads, `exiv2 -pa` on each raw
    /// of the corpus, as `toLong` gives them: every Canon CR2 and CR3 but the 5D Mark II's
    /// sRAW, whose Auto Lighting Optimizer sits in its custom functions, every Fujifilm
    /// RAF but the X-H2S's, every Nikon NEF, each with ColorSpace sRGB, and both Olympus
    /// ORFs. The others hold none darktable reads: a DNG's maker note Exiv2 does not read,
    /// Pentax's and Sony's, which darktable does not count, or none at all.
    fn exiv2(name: &str) -> Option<Mode> {
        let canon = |optimizer| Mode::Canon {
            optimizer,
            tone_priority: Some(0),
        };
        Some(match name {
            "Canon/EOS 5D Mark II/09.canon.sraw1.cr2" => return None,
            "Canon/EOS 7D Mark II/capture000106.cr2" => canon(3),
            _ if name.starts_with("Canon/") => canon(0),
            "Fujifilm/X-H2S/IMG-20221005-0665.raf" => return None,
            _ if name.starts_with("Fujifilm/") => Mode::Fujifilm(100),
            "Nikon/D5100/00.nikon.12b-lossy-raw.nef" => Mode::NikonActiveDLighting(65535),
            _ if name.starts_with("Nikon/Z 9/") => Mode::NikonActiveDLighting(3),
            _ if name.starts_with("Nikon/") => Mode::NikonActiveDLighting(0),
            _ if name.starts_with("Olympus/") || name.starts_with("OM System/") => {
                Mode::OlympusGradation(vec![0, -1, 1, 0])
            }
            _ => return None,
        })
    }

    #[test]
    #[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
    fn the_corpus_reads_as_exiv2_reads_it() {
        let dir = corpus_dir();
        let list = include_str!("../tests/corpus/files.sha256");
        for name in list
            .lines()
            .filter_map(|line| Some(line.split_once("  ")?.1))
        {
            let path = dir.join(name);
            let source = RawSource::new(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
            // The make the file names, which Exiv2 picks the maker note by.
            let make = name.split('/').next().unwrap();
            assert_eq!(mode(&source, make), exiv2(name), "{name}");
        }
    }
}
