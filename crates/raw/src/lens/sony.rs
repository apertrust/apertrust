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

//! Sony's lens corrections, as darktable reads them from an ARW's raw IFD: its
//! `CORRECTION_TYPE_SONY` (`docs/ports/lens.md`, The metadata).

use rawler::formats::tiff::reader::TiffReader;
use rawler::formats::tiff::{GenericTiffReader, IFD, Value};
use rawler::rawsource::RawSource;
use rawler::tags::{ExifTag, TiffCommonTag};

use super::SonyCorrection;

/// A TIFF's Sony corrections: DistortionCorrParams, ChromaticAberrationCorrParams and
/// VignettingCorrParams from the first SubIFD of IFD0, Exiv2's `SubImage1`, where an ARW
/// holds its raw image, or, where one of the three is missing there, all three from IFD0,
/// where darktable's own DNG export copies them.
pub(super) fn tags(source: &RawSource) -> Option<SonyCorrection> {
    let tiff = GenericTiffReader::new(&mut source.reader(), 0, 0, None, &[]).ok()?;
    let root = tiff.root_ifd();
    let tags = |ifd: &IFD| {
        let values = |tag| exiv2_longs(&ifd.get_entry(tag)?.value);
        Some([
            values(ExifTag::DistortionCorrParams)?,
            values(ExifTag::ChromaticAberrationCorrParams)?,
            values(ExifTag::VignettingCorrParams)?,
        ])
    };
    let first = root
        .get_sub_ifd_all(TiffCommonTag::SubIFDs)
        .and_then(|ifds| ifds.first());
    let [d, c, v] = first.and_then(tags).or_else(|| tags(root))?;
    sony(&d, &c, &v)
}

/// A tag's values as Exiv2's `toLong` reads them, where darktable reads Sony's: `None` for
/// a tag Exiv2 would take as missing, one without values, or one of values that are not
/// numbers.
fn exiv2_longs(value: &Value) -> Option<Vec<i64>> {
    let values: Option<Vec<i64>> = (0..value.count())
        .map(|i| value.get_i64(i).ok().flatten())
        .collect();
    values.filter(|values| !values.is_empty())
}

/// darktable's reading of Sony's three tags: each starts with its count of values, `nc`
/// knots for the distortion and the vignetting and `2 · nc` for the chromatic aberration,
/// red's then blue's, with `nc` at most 16. Every index is checked, where darktable reads
/// past a short tag, and a negative count, whose knots darktable never reads, gives none
/// (`docs/ports/lens.md`, Deliberate differences, 4).
fn sony(d: &[i64], c: &[i64], v: &[i64]) -> Option<SonyCorrection> {
    let nc = *d.first()?;
    if !(nc <= 16 && 2 * nc == *c.first()? && nc == *v.first()?) {
        return None;
    }
    let nc = usize::try_from(nc).ok()?;
    let mut correction = SonyCorrection {
        nc: nc as u32,
        ..SonyCorrection::default()
    };
    // darktable stores each long in a short, as `as` keeps its low bits.
    for i in 0..nc {
        correction.distortion[i] = *d.get(i + 1)? as i16;
        correction.ca_r[i] = *c.get(i + 1)? as i16;
        correction.ca_b[i] = *c.get(nc + i + 1)? as i16;
        correction.vignetting[i] = *v.get(i + 1)? as i16;
    }
    Some(correction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lens::{LensCorrection, read};

    /// Sony's three tags, each its count first: `nc` knots of distortion, red's then
    /// blue's chromatic aberration, and vignetting.
    fn sony_tags_of(nc: i64, d: &[i64], ca_r: &[i64], ca_b: &[i64], v: &[i64]) -> [Vec<i64>; 3] {
        [
            [&[nc][..], d].concat(),
            [&[2 * nc][..], ca_r, ca_b].concat(),
            [&[nc][..], v].concat(),
        ]
    }

    #[test]
    fn reads_sony_s_tags_as_darktable() {
        // The ILCE-6400's, nc 11, its tags padded to 16 knots with zeros darktable skips.
        let d = [29, 29, 58, 144, 259, 417, 633, 891, 1222, 1639, 2156];
        let ca_r = [
            -1280, -1408, -1536, -1536, -1664, -1536, -1536, -1536, -1664, -1664, -1664,
        ];
        let ca_b = [
            0, -128, -256, -384, -512, -640, -640, -768, -896, -1024, -1152,
        ];
        let v = [0, 320, 768, 1376, 2080, 2816, 3744, 4992, 6528, 8384, 10592];
        let [mut td, mut tc, mut tv] = sony_tags_of(11, &d, &ca_r, &ca_b, &v);
        td.extend([0; 5]);
        tc.extend([0; 10]);
        tv.extend([0; 5]);
        assert_eq!((td.len(), tc.len(), tv.len()), (17, 33, 17));
        let read = sony(&td, &tc, &tv).unwrap();
        assert_eq!(read.nc, 11);
        let wide = |values: &[i16]| values.iter().map(|&x| i64::from(x)).collect::<Vec<_>>();
        assert_eq!(wide(&read.distortion[..11]), d);
        assert_eq!(wide(&read.ca_r[..11]), ca_r);
        assert_eq!(wide(&read.ca_b[..11]), ca_b);
        assert_eq!(wide(&read.vignetting[..11]), v);
        // Past the knots, nothing.
        for row in [read.distortion, read.ca_r, read.ca_b, read.vignetting] {
            assert_eq!(row[11..], [0; 5]);
        }

        // Sixteen knots, the most.
        let ramp = |base: i64| (0..16).map(|i| base + i).collect::<Vec<_>>();
        let [d, c, v] = sony_tags_of(16, &ramp(100), &ramp(200), &ramp(300), &ramp(400));
        let read = sony(&d, &c, &v).unwrap();
        assert_eq!(read.nc, 16);
        assert_eq!(wide(&read.ca_b), ramp(300));
        assert_eq!(wide(&read.vignetting), ramp(400));
    }

    #[test]
    fn sony_s_check_is_darktable_s() {
        let knots = |n: i64| (1..=n).collect::<Vec<_>>();
        let tags = |nc: i64, knots_read: i64| {
            let k = knots(knots_read);
            sony_tags_of(nc, &k, &k, &k, &k)
        };
        let nc_of = |[d, c, v]: [Vec<i64>; 3]| sony(&d, &c, &v).map(|read| read.nc);
        // Tags shorter than their counts, which darktable reads past.
        let mut short = tags(8, 8);
        short[0].truncate(5);
        // hlrecovery.arw: distortion's and chromatic aberration's counts say 11 knots,
        // vignetting's 16.
        let mut hlrecovery = tags(11, 11);
        hlrecovery[2] = [&[16][..], &knots(16)].concat();
        let mut odd = tags(11, 11);
        odd[1][0] = 21;
        for (name, tags, expected) in [
            ("2 knots", tags(2, 2), Some(2)),
            ("16 knots", tags(16, 16), Some(16)),
            // darktable records a Sony type without knots, which corrects nothing.
            ("no knots", tags(0, 0), Some(0)),
            ("17 knots", tags(17, 17), None),
            ("a negative count", tags(-1, 0), None),
            ("a short distortion tag", short, None),
            ("hlrecovery.arw", hlrecovery, None),
            ("chromatic aberration's count odd", odd, None),
            ("no values", [vec![], vec![], vec![]], None),
        ] {
            assert_eq!(nc_of(tags), expected, "{name}");
        }
    }

    #[test]
    fn sony_s_values_are_stored_as_shorts() {
        // A long tag's values keep their low 16 bits, as darktable's short does.
        let [d, c, v] = sony_tags_of(2, &[40000, -1], &[1, 2], &[3, 4], &[65537, 5]);
        let read = sony(&d, &c, &v).unwrap();
        assert_eq!(read.distortion[..2], [-25536, -1]);
        assert_eq!(read.vignetting[..2], [1, 5]);
    }

    /// One IFD's entries, little-endian: a SubIFDs entry at `sub_ifd`'s offset if given,
    /// then each tag's SSHORT values, inline where they fit in four bytes and otherwise
    /// appended to `data`, which starts at `data_start` in the file.
    fn directory(
        tags: &[(u16, Vec<i64>)],
        sub_ifd: Option<u32>,
        data_start: usize,
        data: &mut Vec<u8>,
    ) -> Vec<u8> {
        let mut entries: Vec<(u16, u16, u32, [u8; 4])> = Vec::new();
        if let Some(offset) = sub_ifd {
            entries.push((TiffCommonTag::SubIFDs.into(), 4, 1, offset.to_le_bytes()));
        }
        for (tag, values) in tags {
            let bytes: Vec<u8> = values
                .iter()
                .flat_map(|&value| (value as i16).to_le_bytes())
                .collect();
            let mut field = [0; 4];
            if bytes.len() <= 4 {
                field[..bytes.len()].copy_from_slice(&bytes);
            } else {
                field = ((data_start + data.len()) as u32).to_le_bytes();
                data.extend(&bytes);
            }
            entries.push((*tag, 8, values.len() as u32, field));
        }
        entries.sort_by_key(|entry| entry.0);
        let mut out = (entries.len() as u16).to_le_bytes().to_vec();
        for (tag, kind, count, field) in entries {
            out.extend(tag.to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend(count.to_le_bytes());
            out.extend(field);
        }
        out.extend(0u32.to_le_bytes());
        out
    }

    /// A little-endian TIFF whose IFD0 holds `ifd0`'s tags and, with `sub`, a SubIFD
    /// holding its tags.
    fn tiff(ifd0: &[(u16, Vec<i64>)], sub: Option<&[(u16, Vec<i64>)]>) -> Vec<u8> {
        let size = |entries: usize| 2 + 12 * entries + 4;
        let sub_at = 8 + size(ifd0.len() + usize::from(sub.is_some()));
        let data_start = sub_at + sub.map_or(0, |tags| size(tags.len()));
        let mut data = Vec::new();
        let link = sub.is_some().then_some(sub_at as u32);
        let root = directory(ifd0, link, data_start, &mut data);
        let sub = sub.map_or_else(Vec::new, |tags| {
            directory(tags, None, data_start, &mut data)
        });
        [&b"II*\0"[..], &8u32.to_le_bytes(), &root, &sub, &data].concat()
    }

    #[test]
    fn sony_s_tags_come_from_the_first_sub_ifd_else_ifd0() {
        let entries = |[d, c, v]: [Vec<i64>; 3]| {
            vec![
                (ExifTag::DistortionCorrParams.into(), d),
                (ExifTag::ChromaticAberrationCorrParams.into(), c),
                (ExifTag::VignettingCorrParams.into(), v),
            ]
        };
        // The raw IFD's, three knots, and IFD0's, two.
        let raw = entries(sony_tags_of(
            3,
            &[10, 20, 30],
            &[1, 2, 3],
            &[-1, -2, -3],
            &[7, 8, 9],
        ));
        let ifd0 = entries(sony_tags_of(2, &[40, 50], &[4, 5], &[-4, -5], &[1, 2]));
        let width = vec![(TiffCommonTag::ImageWidth.into(), vec![64])];
        let nc_read = |file: Vec<u8>| match read(&RawSource::new_from_slice(&file)) {
            Some(LensCorrection::Sony(sony)) => Some(sony.nc),
            None => None,
            Some(other) => panic!("{} corrections", other.name()),
        };
        let mut two_of_three = raw.clone();
        two_of_three.pop();
        let mut failing = raw.clone();
        failing[2].1[0] = 4;
        for (name, file, expected) in [
            ("an ARW's raw IFD", tiff(&width, Some(&raw)), Some(3)),
            ("both, the raw IFD's", tiff(&ifd0, Some(&raw)), Some(3)),
            (
                "IFD0's, a DNG darktable exported",
                tiff(&ifd0, None),
                Some(2),
            ),
            (
                "IFD0's where the raw IFD lacks one",
                tiff(&ifd0, Some(&two_of_three)),
                Some(2),
            ),
            // darktable takes IFD0's only where a tag is missing, not where the check
            // fails.
            (
                "none where the raw IFD's fail the check",
                tiff(&ifd0, Some(&failing)),
                None,
            ),
            ("none in either", tiff(&width, Some(&width)), None),
        ] {
            assert_eq!(nc_read(file), expected, "{name}");
        }
        // Not a TIFF at all.
        assert_eq!(nc_read(b"MM\0*".to_vec()), None);
    }
}
