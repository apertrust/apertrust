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
use crate::lens::testing::{Field, tiff};
use crate::lens::{LensCorrection, read};

/// The DC-GH6's DistortionInfo, as Exiv2 shows its bytes.
const GH6: [u8; 32] = [
    128, 29, 184, 5, 67, 2, 107, 2, 142, 253, 224, 255, 222, 1, 1, 240, 244, 3, 164, 0, 98, 1, 114,
    0, 27, 14, 152, 2, 154, 210, 106, 165,
];

/// The GH6's terms as darktable computes them.
fn gh6() -> PanasonicCorrection {
    PanasonicCorrection {
        a: 1012.0 / 32768.0,
        b: -626.0 / 32768.0,
        c: 114.0 / 32768.0,
        scale: 1.0 / (1.0 + -32.0 / 32768.0),
    }
}

#[test]
fn reads_distortion_info_as_darktable() {
    let v = values(&Value::Undefined(GH6.to_vec())).unwrap();
    assert_eq!(
        v,
        [
            7552, 1464, 579, 619, -626, -32, 478, -4095, 1012, 164, 354, 114, 3611, 664, -11622,
            -23190
        ]
    );
    let read = panasonic(&v).unwrap();
    assert_eq!(read, gh6());
    assert_eq!(read.a, 0.030_883_789);
    assert_eq!(read.scale, 1.000_977_5);
    // The S5M2's mechanical shutter shot, a pincushion.
    let mut s5m2 = [0; 16];
    (s5m2[4], s5m2[5], s5m2[7], s5m2[8], s5m2[11]) = (-372, -167, -21503, 328, -122);
    assert_eq!(
        panasonic(&s5m2),
        Some(PanasonicCorrection {
            a: 328.0 / 32768.0,
            b: -372.0 / 32768.0,
            c: -122.0 / 32768.0,
            scale: 1.0 / (1.0 + -167.0 / 32768.0),
        })
    );
}

#[test]
fn only_a_low_nibble_of_1_corrects() {
    for (flag, on) in [
        (0x0001, true),
        (0xf001_u16 as i16, true),
        (0x0011, true),
        (0x0000, false),
        (0x0002, false),
        (0x0010, false),
        (0x000f, false),
        (-1, false),
    ] {
        let mut v = values(&Value::Undefined(GH6.to_vec())).unwrap();
        v[7] = flag;
        assert_eq!(panasonic(&v).is_some(), on, "{flag:#x}");
    }
    // darktable does not check DistortionN, the thirteenth value.
    let mut v = values(&Value::Undefined(GH6.to_vec())).unwrap();
    v[12] = 2500;
    assert_eq!(panasonic(&v), Some(gh6()));
}

#[test]
fn only_32_bytes_are_read() {
    assert_eq!(values(&Value::Undefined(GH6[..31].to_vec())), None);
    assert_eq!(values(&Value::Undefined([&GH6[..], &[0]].concat())), None);
    assert_eq!(values(&Value::Undefined(Vec::new())), None);
    // Sixteen SSHORTs are 32 bytes too, which Exiv2 copies out little-endian.
    let shorts = values(&Value::Undefined(GH6.to_vec())).unwrap();
    assert_eq!(values(&Value::SShort(shorts.to_vec())), Some(shorts));
    assert_eq!(values(&Value::SShort(shorts[..15].to_vec())), None);
}

/// A hand-made TIFF of `ifd0`'s fields with an RW2's header, Panasonic's magic.
fn rw2(ifd0: &[Field]) -> Vec<u8> {
    let mut file = tiff(ifd0, None);
    file[..4].copy_from_slice(RW2);
    file
}

#[test]
fn reads_an_rw2_s_0x0119_and_a_tiff_s_0xf119() {
    let info = |tag| Field::undefined(tag, &GH6);
    let mut off = GH6;
    off[14] = 0;
    let off = Field::undefined(DISTORTION_INFO, &off);
    // Sony's tags in IFD0, with three knots, which Panasonic's replace.
    let sony = [
        Field::sshorts(ExifTag::DistortionCorrParams, &[3, 10, 20, 30]),
        Field::sshorts(
            ExifTag::ChromaticAberrationCorrParams,
            &[6, 1, 2, 3, 4, 5, 6],
        ),
        Field::sshorts(ExifTag::VignettingCorrParams, &[3, 7, 8, 9]),
    ];
    let width = Field::long(TiffCommonTag::ImageWidth, 64);
    let with = |fields: &[Field], more: Field| [fields, &[more]].concat();
    let kind = |file: Vec<u8>| match read(&RawSource::new_from_slice(&file)) {
        Some(LensCorrection::Panasonic(panasonic)) => {
            assert_eq!(panasonic, gh6());
            Some("Panasonic")
        }
        other => other.map(|other| other.name()),
    };
    for (name, file, expected) in [
        (
            "an RW2's 0x0119",
            rw2(&[width.clone(), info(DISTORTION_INFO)]),
            Some("Panasonic"),
        ),
        (
            "darktable's TIFF export's 0xf119",
            tiff(&[width.clone(), info(EXPORTED)], None),
            Some("Panasonic"),
        ),
        (
            "Panasonic's after Sony's",
            rw2(&with(&sony, info(DISTORTION_INFO))),
            Some("Panasonic"),
        ),
        // Correction off: what came before stays.
        ("correction off", rw2(&[width.clone(), off.clone()]), None),
        (
            "correction off leaves Sony's",
            rw2(&with(&sony, off)),
            Some("Sony"),
        ),
        // A TIFF's 0x0119 is Exiv2's Exif.Image.MaxSampleValue, and an RW2's 0xf119 its
        // PanasonicRaw.0xf119, neither of which darktable reads.
        (
            "a TIFF's 0x0119",
            tiff(&[width.clone(), info(DISTORTION_INFO)], None),
            None,
        ),
        (
            "an RW2's 0xf119",
            rw2(&[width.clone(), info(EXPORTED)]),
            None,
        ),
        // An RW2's 0x0119 of another size, which darktable does not read.
        (
            "31 bytes",
            rw2(&[width.clone(), Field::undefined(DISTORTION_INFO, &GH6[..31])]),
            None,
        ),
        ("neither tag", rw2(&[width]), None),
    ] {
        assert_eq!(kind(file), expected, "{name}");
    }
}
