// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2011-2023  darktable developers (tests of the port of src/common/dng_opcode.c)
// Copyright (C) 2009-2026  darktable developers (tests of the port of src/common/exif.cc)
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

use rawler::rawsource::RawSource;
use rawler::tags::TiffCommonTag;

use super::*;
use crate::lens::testing::{Field, tiff};
use crate::lens::{LensCorrection, read};

/// An opcode with its header: `id`, version 1.3.0.0, `flags` and its parameters.
fn opcode(id: u32, flags: u32, parameters: &[u8]) -> Vec<u8> {
    let header = [id, 0x0103_0000, flags, parameters.len() as u32];
    let header = header.iter().flat_map(|word| word.to_be_bytes());
    header.chain(parameters.iter().copied()).collect()
}

/// An opcode list of `count` opcodes, then `opcodes` one after the other.
fn list(count: u32, opcodes: &[&[u8]]) -> Vec<u8> {
    [&count.to_be_bytes()[..], &opcodes.concat()].concat()
}

fn doubles(values: &[f64]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_be_bytes())
        .collect()
}

/// WarpRectilinear's parameters: `planes` (as stored, so any number), each plane's
/// six coefficients, the centre.
fn warp(planes: u32, coefficients: &[[f64; 6]], centre: [f64; 2]) -> Vec<u8> {
    let mut parameters = planes.to_be_bytes().to_vec();
    parameters.extend(doubles(&coefficients.concat()));
    parameters.extend(doubles(&centre));
    opcode(WARP_RECTILINEAR, 0, &parameters)
}

fn vignette(k: [f64; 5], centre: [f64; 2]) -> Vec<u8> {
    opcode(
        FIX_VIGNETTE_RADIAL,
        0,
        &doubles(&[&k[..], &centre].concat()),
    )
}

/// A GainMap of `points_v` × `points_h` points and `map_planes` planes, holding
/// `gains` floats.
fn gain_map(points_v: u32, points_h: u32, map_planes: u32, gains: usize) -> Vec<u8> {
    let words = |words: &[u32]| words.iter().flat_map(|w| w.to_be_bytes()).collect();
    let parameters: Vec<u8> = [
        words(&[0, 0, 5632, 8392, 0, 3, 1, 1, points_v, points_h]),
        doubles(&[0.1, 0.1, 0.0, 0.0]),
        words(&[map_planes]),
        vec![0x3f; 4 * gains],
    ]
    .concat();
    assert_eq!(parameters.len(), GAIN_MAP_HEADER + 4 * gains);
    opcode(GAIN_MAP, 1, &parameters)
}

/// The Leica Q2's three planes, as its DNG holds them.
const Q2: [[f64; 6]; 3] = [
    [
        0.9996216308165431,
        -0.04787844936561948,
        -0.09821650922200259,
        0.05547169955651253,
        0.0,
        0.0,
    ],
    [
        0.999251106,
        -0.047206985980232964,
        -0.0985599100713025,
        0.055324309073773385,
        0.0,
        0.0,
    ],
    [
        0.9991769974193434,
        -0.04597953970427109,
        -0.09942464206440757,
        0.055257758618096245,
        0.0,
        0.0,
    ],
];
/// The Pixel 4a's one plane, the identity.
const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
const CENTRE: [f64; 2] = [0.5, 0.5];
const K: [f64; 5] = [0.21, -0.03, 0.004, -2.5e-4, 1e-5];

fn floats<const N: usize>(values: [f64; N]) -> [f32; N] {
    values.map(|value| value as f32)
}

fn q2() -> DngCorrection {
    DngCorrection {
        planes: 3,
        cwarp: Q2.map(floats),
        centre_warp: floats(CENTRE),
        has_warp: true,
        ..DngCorrection::default()
    }
}

fn pixel_4a() -> DngCorrection {
    let mut cwarp = [[0.0; 6]; 3];
    cwarp[0] = floats(IDENTITY);
    DngCorrection {
        planes: 1,
        cwarp,
        centre_warp: floats(CENTRE),
        has_warp: true,
        ..DngCorrection::default()
    }
}

fn vignetting() -> DngCorrection {
    DngCorrection {
        cvig: floats(K),
        centre_vig: [0.25, 0.75],
        has_vignette: true,
        ..DngCorrection::default()
    }
}

#[test]
fn reads_the_opcode_list_as_darktable() {
    let q2_warp = warp(3, &Q2, CENTRE);
    let pixel_4a_warp = warp(1, &[IDENTITY], CENTRE);
    let fix = vignette(K, [0.25, 0.75]);
    let both = DngCorrection {
        cvig: floats(K),
        centre_vig: [0.25, 0.75],
        has_vignette: true,
        ..q2()
    };
    // Three planes after one: the first plane replaced, the others written.
    // One plane after three: only the first replaced, the others kept, as darktable
    // writes in place.
    let mut one_after_three = q2();
    one_after_three.planes = 1;
    one_after_three.cwarp[0] = floats(IDENTITY);
    // Parameters longer than the opcode needs, skipped by their size.
    let mut padded = q2_warp.clone();
    padded[15] += 8;
    padded.extend([0xff; 8]);
    for (name, opcodes, expected) in [
        (
            "the Leica Q2's three planes",
            list(1, &[&q2_warp]),
            Some(q2()),
        ),
        (
            "the Pixel 4a's one plane, the identity",
            list(1, &[&pixel_4a_warp]),
            Some(pixel_4a()),
        ),
        (
            "FixVignetteRadial alone",
            list(1, &[&fix]),
            Some(vignetting()),
        ),
        ("both", list(2, &[&q2_warp, &fix]), Some(both.clone())),
        (
            "both, the other way round",
            list(2, &[&fix, &q2_warp]),
            Some(both.clone()),
        ),
        (
            "the last warp, three planes after one",
            list(2, &[&pixel_4a_warp, &q2_warp]),
            Some(q2()),
        ),
        (
            "the last warp, one plane after three",
            list(2, &[&q2_warp, &pixel_4a_warp]),
            Some(one_after_three),
        ),
        (
            "a GainMap skipped",
            list(2, &[&gain_map(2, 3, 3, 18), &q2_warp]),
            Some(q2()),
        ),
        (
            "a one-plane GainMap skipped",
            list(2, &[&gain_map(4, 5, 1, 20), &fix]),
            Some(vignetting()),
        ),
        (
            "an unknown opcode skipped",
            list(2, &[&opcode(2, 1, &[0; 20]), &q2_warp]),
            Some(q2()),
        ),
        ("padded parameters", list(2, &[&padded, &fix]), Some(both)),
        // darktable's type stays none with a GainMap alone.
        ("a GainMap alone", list(1, &[&gain_map(2, 3, 3, 18)]), None),
        ("no opcodes", list(0, &[&q2_warp]), None),
        (
            "an unknown opcode alone",
            list(1, &[&opcode(4, 0, &[0; 8])]),
            None,
        ),
    ] {
        assert_eq!(opcode_list_3(&opcodes), expected, "{name}");
    }
}

#[test]
fn a_size_that_does_not_fit_stops_the_parse() {
    let q2_warp = warp(3, &Q2, CENTRE);
    let fix = vignette(K, [0.25, 0.75]);
    // Three planes' worth of coefficients but one plane short.
    let two_planes = warp(3, &Q2[..2], CENTRE);
    // The size says more than the list holds.
    let mut past_the_end = q2_warp.clone();
    past_the_end[15] += 1;
    let mut nan = Q2;
    nan[1][3] = f64::NAN;
    let mut short_vignette = fix.clone();
    short_vignette.pop();
    short_vignette[15] -= 1;
    for (name, opcodes, expected) in [
        ("an empty list", Vec::new(), None),
        ("a list shorter than its count", vec![0, 0, 1], None),
        ("two planes", list(1, &[&warp(2, &Q2[..2], CENTRE)]), None),
        ("no planes", list(1, &[&warp(0, &[], CENTRE)]), None),
        (
            "three planes' count, two planes' values",
            list(1, &[&two_planes]),
            None,
        ),
        (
            "a warp without its planes",
            list(1, &[&opcode(WARP_RECTILINEAR, 0, &[0, 0, 0])]),
            None,
        ),
        (
            "parameters past the list's end",
            list(1, &[&past_the_end]),
            None,
        ),
        (
            "a short FixVignetteRadial",
            list(1, &[&short_vignette]),
            None,
        ),
        // What came before stays read.
        (
            "a short FixVignetteRadial after the warp",
            list(2, &[&q2_warp, &short_vignette]),
            Some(q2()),
        ),
        (
            "a GainMap with a gain too few, before the warp",
            list(2, &[&gain_map(2, 3, 3, 17), &q2_warp]),
            None,
        ),
        (
            "a GainMap with a gain too many, after the warp",
            list(2, &[&q2_warp, &gain_map(2, 3, 3, 19)]),
            Some(q2()),
        ),
        (
            "a GainMap's header cut short",
            list(
                2,
                &[&opcode(GAIN_MAP, 0, &[0; GAIN_MAP_HEADER - 1]), &q2_warp],
            ),
            None,
        ),
        (
            "a GainMap of part of a float",
            list(
                2,
                &[&opcode(GAIN_MAP, 0, &[0; GAIN_MAP_HEADER + 2]), &q2_warp],
            ),
            None,
        ),
        (
            "a count past the opcodes",
            list(3, &[&q2_warp, &fix]),
            Some(DngCorrection {
                cvig: floats(K),
                centre_vig: [0.25, 0.75],
                has_vignette: true,
                ..q2()
            }),
        ),
        (
            "a NaN coefficient",
            list(1, &[&warp(3, &nan, CENTRE)]),
            None,
        ),
        (
            "a coefficient past f32's range",
            list(1, &[&warp(1, &[[1e40, 0.0, 0.0, 0.0, 0.0, 0.0]], CENTRE)]),
            None,
        ),
        (
            "an infinite vignetting coefficient after the warp",
            list(
                2,
                &[
                    &q2_warp,
                    &vignette([f64::INFINITY, 0.0, 0.0, 0.0, 0.0], CENTRE),
                ],
            ),
            Some(q2()),
        ),
        (
            "an opcode's header cut short",
            [list(2, &[&q2_warp]), vec![0; OPCODE_HEADER - 1]].concat(),
            Some(q2()),
        ),
    ] {
        assert_eq!(opcode_list_3(&opcodes), expected, "{name}");
    }
}

#[test]
fn a_gain_map_s_points_times_its_planes_must_not_overflow() {
    // u32::MAX² points of u32::MAX planes overflow 64 bits, which darktable checks.
    let mut parameters = vec![0; GAIN_MAP_HEADER];
    for at in [32, 36, 72] {
        parameters[at..at + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    }
    assert_eq!(super::gain_map(&parameters), None);
    // No points of no planes and no gains is a GainMap darktable reads.
    assert_eq!(super::gain_map(&[0; GAIN_MAP_HEADER]), Some(()));
}

#[test]
fn the_list_comes_from_the_first_sub_ifd_else_ifd0() {
    let q2_list = list(1, &[&warp(3, &Q2, CENTRE)]);
    let pixel_4a_list = list(1, &[&warp(1, &[IDENTITY], CENTRE)]);
    let gain_map_list = list(1, &[&gain_map(2, 3, 3, 18)]);
    let opcodes = |bytes: &[u8]| vec![Field::undefined(DngTag::OpcodeList3, bytes)];
    let width = vec![Field::sshorts(TiffCommonTag::ImageWidth, &[64])];
    let planes_read = |file: Vec<u8>| match read(&RawSource::new_from_slice(&file)) {
        Some(LensCorrection::Dng(dng)) => Some(dng.planes),
        None => None,
        Some(other) => panic!("{} corrections", other.name()),
    };
    for (name, file, expected) in [
        (
            "the raw IFD's, a DNG with a preview",
            tiff(&width, Some(&opcodes(&q2_list))),
            Some(3),
        ),
        (
            "both, the raw IFD's",
            tiff(&opcodes(&pixel_4a_list), Some(&opcodes(&q2_list))),
            Some(3),
        ),
        (
            "IFD0's, a DNG without a preview",
            tiff(&opcodes(&pixel_4a_list), None),
            Some(1),
        ),
        (
            "IFD0's where the raw IFD has none",
            tiff(&opcodes(&q2_list), Some(&width)),
            Some(3),
        ),
        // darktable takes IFD0's only where the raw IFD has no list, not where its
        // list corrects nothing.
        (
            "none where the raw IFD's holds a GainMap alone",
            tiff(&opcodes(&q2_list), Some(&opcodes(&gain_map_list))),
            None,
        ),
        ("none in either", tiff(&width, Some(&width)), None),
    ] {
        assert_eq!(planes_read(file), expected, "{name}");
    }
}

#[test]
fn sony_s_tags_replace_a_dng_s_opcodes() {
    // darktable reads a DNG's opcodes first and Sony's tags after, as a DNG it
    // exported from an ARW holds them in IFD0.
    let sony = [
        Field::sshorts(0x7037u16, &[2, 40, 50]),
        Field::sshorts(0x7035u16, &[4, 4, 5, -4, -5]),
        Field::sshorts(0x7032u16, &[2, 1, 2]),
    ];
    let mut ifd0 = sony.to_vec();
    ifd0.push(Field::undefined(
        DngTag::OpcodeList3,
        &list(1, &[&warp(3, &Q2, CENTRE)]),
    ));
    let read = read(&RawSource::new_from_slice(&tiff(&ifd0, None)));
    assert!(matches!(read, Some(LensCorrection::Sony(_))), "{read:?}");
}

/// The GoPro HERO5 Black's GPR, which rawler cannot decode, holds its warp in IFD0:
/// three planes, red's and blue's radii scaled by 1.00037 and 1.00019, chromatic
/// aberration alone (`crates/raw/tests/corpus/lens-exiv2.txt`).
#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn the_gpr_s_warp_reads_though_rawler_cannot_decode_it() {
    let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        std::path::PathBuf::from,
    );
    let path = corpus.join("GoPro/HERO5 Black/GOPR0020.GPR");
    assert!(path.exists(), "{} is missing", path.display());
    assert!(crate::decode_file(&path).is_err());
    let source = RawSource::new(&path).unwrap();
    let mut cwarp = [[0.0; 6]; 3];
    for (plane, kr0) in [1.00037422f64, 1.0, 1.000187235].into_iter().enumerate() {
        cwarp[plane][0] = kr0 as f32;
    }
    let expected = DngCorrection {
        planes: 3,
        cwarp,
        centre_warp: floats(CENTRE),
        has_warp: true,
        ..DngCorrection::default()
    };
    assert_eq!(read(&source), Some(LensCorrection::Dng(expected)));
}
