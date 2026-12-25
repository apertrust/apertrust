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

//! Holds the lens corrections the decoder reads to what darktable reads (decision
//! 25): `corpus/lens-exiv2.txt` is Exiv2's dump of the tags, and darktable's checks and
//! arithmetic from `_check_dng_opcodes` and `_check_lens_correction_data` are restated here
//! over it, so rawler's parse meets Exiv2's and the reader meets darktable's: a DNG's,
//! Sony's, Fujifilm's, Olympus's and Panasonic's.
//!
//! Needs the raw corpus (`tools/fetch-raw-corpus.sh`) and darktable's integration
//! images (`APERTRUST_TEST_IMAGES`): `cargo test --release -p apertrust-raw -- --ignored`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use apertrust_raw::{
    DngCorrection, FujifilmCorrection, LensCorrection, OlympusCorrection, PanasonicCorrection,
    SonyCorrection,
};

const LIST: &str = include_str!("corpus/files.sha256");
const EXIV2: &str = include_str!("corpus/lens-exiv2.txt");

fn corpus_dir() -> PathBuf {
    std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    )
}

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn the_corpus_reads_as_darktable_reads_it() {
    let dir = corpus_dir();
    let names: Vec<&str> = LIST
        .lines()
        .filter_map(|line| line.split_once("  "))
        .map(|(_, name)| name)
        .collect();
    for &name in &names {
        let path = dir.join(name);
        assert!(
            path.exists(),
            "{} is missing: run tools/fetch-raw-corpus.sh",
            path.display()
        );
        // A raw rawler cannot decode has nothing to read; of them only the GoPro's GPR
        // holds corrections, which the reader's own test reads (`lens::dng`).
        let Ok(raw) = apertrust_raw::decode_file(&path) else {
            assert!(
                tags(name).is_empty() || name == GPR,
                "{name} does not decode"
            );
            continue;
        };
        check(name, raw.lens_correction);
    }

    // The GFX 50S records its corrections in eight knots, a layout darktable does
    // not read.
    let gfx = "Fujifilm/GFX 50S/20170525_0036TEST.RAF";
    assert!(names.contains(&gfx));
    assert_eq!(tags(gfx)["GeometricDistortionParams"].len(), 17);
    assert_eq!(darktable(gfx), None);
    // The four ARWs carry Sony's, the ILCE-6400's in 11 knots, the others' in 16.
    for (arw, nc) in [
        ("Sony/ILCE-1/A1_full_compressed.ARW", 16),
        ("Sony/ILCE-6400/DSC00087.ARW", 11),
        ("Sony/ILCE-7RM5/7RM5-LosslessCompressedLarge.ARW", 16),
        ("Sony/ILCE-7RM5/7RM5-LosslessCompressedSmall.ARW", 16),
    ] {
        assert!(names.contains(&arw));
        match darktable(arw) {
            Some(LensCorrection::Sony(sony)) => assert_eq!(sony.nc, nc, "{arw}"),
            other => panic!("{arw}: {other:?}"),
        }
    }
    // The Leica Q2's warp in three planes, its red, green and blue, and the Pixel 4a's in
    // one, the identity; the GoPro's in three, chromatic aberration alone. None holds a
    // FixVignetteRadial.
    for (dng, planes) in [
        ("Leica/Q2/L1000750.DNG", 3),
        ("Google/Pixel 4a/PXL_20201121_100251397.dng", 1),
        (GPR, 3),
    ] {
        assert!(names.contains(&dng));
        match darktable(dng) {
            Some(LensCorrection::Dng(read)) => {
                assert_eq!(read.planes, planes, "{dng}");
                assert!(read.has_warp && !read.has_vignette, "{dng}");
            }
            other => panic!("{dng}: {other:?}"),
        }
    }
    let Some(LensCorrection::Dng(pixel_4a)) =
        darktable("Google/Pixel 4a/PXL_20201121_100251397.dng")
    else {
        unreachable!()
    };
    assert_eq!(pixel_4a.cwarp[0], [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    // The two ORFs, both with an M.12-40mm F2.8, carry distortion and chromatic
    // aberration: the OM-1 Mark II's to the corner, radius 1, the E-M1 Mark III's high
    // resolution shot's to 0.98977 of it.
    for (orf, drs) in [
        ("OM System/OM-1 Mark II/20mp-12bit.orf", 1.0),
        ("Olympus/E-M1MarkIII/_3160529.ORF", 0.989_774_8),
    ] {
        assert!(names.contains(&orf));
        match darktable(orf) {
            Some(LensCorrection::Olympus(read)) => {
                assert!(read.has_dist && read.has_ca, "{orf}");
                assert_eq!(read.dist[3], drs, "{orf}");
            }
            other => panic!("{orf}: {other:?}"),
        }
    }
    // The three RW2s carry Panasonic's distortion: the GH6's barrel, to 1.5% at the
    // corner, the S5M2's two pincushions, to 0.5%.
    for (rw2, corner) in [
        ("Panasonic/DC-GH6/1-1.RW2", 1.015_3),
        ("Panasonic/DC-S5M2/P1126458_mechanical.RW2", 0.994_9),
        ("Panasonic/DC-S5M2/P1126473_96MP.RW2", 0.995_0),
    ] {
        assert!(names.contains(&rw2));
        match darktable(rw2) {
            Some(LensCorrection::Panasonic(read)) => {
                // The corner's output radius over its input radius.
                let f = 1.0 + read.scale * (read.a + read.b + read.c);
                assert!((f - corner).abs() < 5e-5, "{rw2}: {f}");
            }
            other => panic!("{rw2}: {other:?}"),
        }
    }
}

/// The GoPro HERO5 Black's GPR, which rawler cannot decode.
const GPR: &str = "GoPro/HERO5 Black/GOPR0020.GPR";

/// darktable's tests 0145 and 0146 render `xtransIV.raf`, an X-T3; `mire1-xtrans.raf` is
/// an X-T4. `hlrecovery.arw` records Sony's tags with counts that disagree, distortion's
/// 11 knots and vignetting's 16, which darktable's check refuses.
#[test]
#[ignore = "needs darktable's integration images (APERTRUST_TEST_IMAGES)"]
fn darktable_s_test_images_read_as_darktable_reads_them() {
    let dir = PathBuf::from(
        std::env::var_os("APERTRUST_TEST_IMAGES")
            .expect("APERTRUST_TEST_IMAGES names darktable's integration images"),
    );
    for (file, corrected) in [
        ("xtransIV.raf", true),
        ("mire1-xtrans.raf", true),
        ("hlrecovery.arw", false),
    ] {
        let name = format!("darktable/{file}");
        assert!(!tags(&name).is_empty(), "{file} has no tags in the dump");
        let raw = apertrust_raw::decode_file(dir.join(file)).unwrap();
        let read = check(&name, raw.lens_correction);
        assert_eq!(read.is_some(), corrected, "{file}");
    }
}

/// Holds a raw's corrections to darktable's, and holds that a Fujifilm's vignetting is
/// never read past its last knot; returns them.
fn check(name: &str, read: Option<LensCorrection>) -> Option<LensCorrection> {
    assert_eq!(read, darktable(name), "{name}");
    if let Some(LensCorrection::Fujifilm(fuji)) = &read {
        // darktable's vignetting table holds zeros past the last knot and divides a pixel
        // there by 1e-4 (docs/ports/lens.md, Precision); every radius in the image is
        // below 1, the half-diagonal.
        let last = fuji.cropf * fuji.knots[fuji.nc as usize - 1];
        assert!(
            last >= 1.0,
            "{name}: the last vignetting knot lies at {last} of the half-diagonal, inside \
             the corner, where darktable divides by 1e-4: a deviation for the user to \
             decide (decision 25)"
        );
    }
    read
}

/// What darktable's `_check_dng_opcodes` and `_check_lens_correction_data` store for a
/// raw's tags: a DNG's opcodes, then Sony's, then Fujifilm's, then Olympus's, then
/// Panasonic's, the later replacing the earlier, though no corpus file holds two.
fn darktable(name: &str) -> Option<LensCorrection> {
    let dng = darktable_dng(name);
    let sony = darktable_sony(name);
    let fuji = darktable_fujifilm(name);
    let olympus = darktable_olympus(name);
    let panasonic = darktable_panasonic(name);
    let found = [
        dng.is_some(),
        sony.is_some(),
        fuji.is_some(),
        olympus.is_some(),
        panasonic.is_some(),
    ];
    assert!(
        found.iter().filter(|&&found| found).count() <= 1,
        "{name} holds two"
    );
    panasonic
        .map(LensCorrection::Panasonic)
        .or(olympus.map(LensCorrection::Olympus))
        .or(fuji.map(LensCorrection::Fujifilm))
        .or(sony.map(LensCorrection::Sony))
        .or(dng.map(LensCorrection::Dng))
}

/// A file's tags in the dump, each its values as Exiv2 prints them.
fn tags(name: &str) -> HashMap<&'static str, Vec<&'static str>> {
    EXIV2
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(" | ").collect();
            (fields[0] == name).then(|| (fields[1], fields[3].split(' ').collect()))
        })
        .collect()
}

/// Exiv2's `toFloat` of a value as it prints it: a rational's numerator over its
/// denominator in f32, 0 for a zero denominator.
fn to_float(value: &str) -> f32 {
    match value.split_once('/') {
        Some((n, d)) => {
            let (n, d) = (n.parse::<i32>().unwrap(), d.parse::<i32>().unwrap());
            if d == 0 { 0.0 } else { n as f32 / d as f32 }
        }
        None => value.parse().unwrap(),
    }
}

/// What darktable's `dt_dng_opcode_process_opcode_list_3` stores for a DNG's OpcodeList3,
/// from `Exif.SubImage1`, or, where it is missing there, `Exif.Image`, restated in its own
/// offsets for the opcodes the corpus holds: every corpus list is whole, and none holds a
/// GainMap.
fn darktable_dng(name: &str) -> Option<DngCorrection> {
    let tags = tags(name);
    let list: Vec<u8> = tags
        .get("SubImage1.OpcodeList3")
        .or_else(|| tags.get("Image.OpcodeList3"))?
        .iter()
        .map(|byte| byte.parse().unwrap())
        .collect();
    let long = |at: usize| u32::from_be_bytes(list[at..at + 4].try_into().unwrap());
    let double = |at: usize| f64::from_be_bytes(list[at..at + 8].try_into().unwrap()) as f32;
    let mut dng = DngCorrection::default();
    let mut offset = 4;
    for _ in 0..long(0) {
        assert!(
            list.len() - offset >= 16,
            "{name}: an opcode's header past the list"
        );
        let (id, size) = (long(offset), long(offset + 12) as usize);
        let param = offset + 16;
        assert!(
            size <= list.len() - param,
            "{name}: an opcode past the list"
        );
        match id {
            // WarpRectilinear.
            1 => {
                let planes = long(param) as usize;
                assert!(planes == 1 || planes == 3, "{name}: {planes} planes");
                assert!(size >= 4 + 8 * (planes * 6 + 2), "{name}: a warp cut short");
                dng.planes = planes as u32;
                for p in 0..planes {
                    for i in 0..6 {
                        dng.cwarp[p][i] = double(param + 4 + 8 * (i + p * 6));
                    }
                }
                for i in 0..2 {
                    dng.centre_warp[i] = double(param + 4 + 8 * (i + planes * 6));
                }
                dng.has_warp = true;
            }
            // FixVignetteRadial.
            3 => {
                assert!(size >= 56, "{name}: a vignette cut short");
                for i in 0..5 {
                    dng.cvig[i] = double(param + 8 * i);
                }
                for i in 0..2 {
                    dng.centre_vig[i] = double(param + 8 * (5 + i));
                }
                dng.has_vignette = true;
            }
            9 => panic!("{name}: a GainMap in OpcodeList3"),
            _ => {}
        }
        offset = param + size;
    }
    (dng.has_warp || dng.has_vignette).then_some(dng)
}

/// What darktable's `_check_lens_correction_data` stores for Sony's tags, restated in its
/// own indices: all three from `Exif.SubImage1`, or, where one is missing there, all three
/// from `Exif.Image`.
fn darktable_sony(name: &str) -> Option<SonyCorrection> {
    let tags = tags(name);
    let group = |group: &str, names: [&str; 3]| {
        let [d, c, v] = names.map(|tag| tags.get(format!("{group}.{tag}").as_str()));
        Some([d?, c?, v?])
    };
    let [posd, posc, posv] = group(
        "SubImage1",
        [
            "DistortionCorrParams",
            "ChromaticAberrationCorrParams",
            "VignettingCorrParams",
        ],
    )
    .or_else(|| group("Image", ["0x7037", "0x7035", "0x7032"]))?;
    let to_long = |values: &[&str], i: usize| values[i].parse::<i64>().unwrap();
    let nc = to_long(posd, 0);
    if !(nc <= 16 && 2 * nc == to_long(posc, 0) && nc == to_long(posv, 0)) {
        return None;
    }
    let mut sony = SonyCorrection {
        nc: nc as u32,
        ..SonyCorrection::default()
    };
    for i in 0..nc as usize {
        sony.distortion[i] = to_long(posd, i + 1) as i16;
        sony.ca_r[i] = to_long(posc, i + 1) as i16;
        sony.ca_b[i] = to_long(posc, nc as usize + i + 1) as i16;
        sony.vignetting[i] = to_long(posv, i + 1) as i16;
    }
    Some(sony)
}

/// What darktable's `_check_lens_correction_data` stores for a RAF's tags, restated
/// in its own indices.
fn darktable_fujifilm(name: &str) -> Option<FujifilmCorrection> {
    let tags = tags(name);
    let (posd, posc, posv) = (
        tags.get("GeometricDistortionParams")?,
        tags.get("ChromaticAberrationParams")?,
        tags.get("VignettingParams")?,
    );
    let d = |i: usize| to_float(posd[i]);
    let c = |i: usize| to_float(posc[i]);
    let v = |i: usize| to_float(posv[i]);
    let mut fuji = FujifilmCorrection::default();
    if (posd.len(), posc.len(), posv.len()) == (19, 29, 19) {
        fuji.nc = 9;
        for i in 0..9 {
            let (kd, kc, kv) = (d(i + 1), c(i + 1), v(i + 1));
            if kd != kc || kd != kv {
                return None;
            }
            fuji.knots[i] = kd;
            fuji.distortion[i] = d(i + 10);
            fuji.ca_r[i] = c(i + 10);
            fuji.ca_b[i] = c(i + 19);
            fuji.vignetting[i] = v(i + 10);
        }
    } else if (posd.len(), posc.len(), posv.len()) == (23, 31, 23) {
        fuji.nc = 11;
        for i in 0..11 {
            let kd = d(i + 1);
            let kc = if i != 0 { c(i) } else { 0.0 };
            let kv = v(i + 1);
            if kd != kc || kd != kv {
                return None;
            }
            fuji.knots[i] = kd;
            fuji.distortion[i] = d(i + 12);
            if i != 0 {
                fuji.ca_r[i] = c(i + 10);
                fuji.ca_b[i] = c(i + 20);
            }
            fuji.vignetting[i] = v(i + 12);
        }
    } else {
        return None;
    }
    let crop_mode = tags
        .get("CropMode")
        .map(|mode| mode[0].parse::<i64>().unwrap());
    fuji.cropf = if crop_mode == Some(2) || crop_mode == Some(4) {
        1.25
    } else {
        1.0
    };
    Some(fuji)
}

/// What darktable's `_check_lens_correction_data` stores for Olympus's tags, restated in
/// its own indices: the distortion's four values, correcting where one of the first three
/// is not 0, and the chromatic aberration's six, correcting where one is not 0, each
/// Exiv2's `toFloat` of a FLOAT, the value itself.
fn darktable_olympus(name: &str) -> Option<OlympusCorrection> {
    let tags = tags(name);
    let mut olympus = OlympusCorrection::default();
    if let Some(pos) = tags.get("OlympusIp.0x150a")
        && pos.len() == 4
    {
        for (i, value) in pos.iter().enumerate() {
            let kd = to_float(value);
            olympus.dist[i] = kd;
            if kd != 0.0 && i < 3 {
                olympus.has_dist = true;
            }
        }
    }
    if let Some(pos) = tags.get("OlympusIp.0x150c")
        && pos.len() == 6
    {
        for (i, value) in pos.iter().enumerate() {
            let kc = to_float(value);
            olympus.ca[i] = kc;
            if kc != 0.0 {
                olympus.has_ca = true;
            }
        }
    }
    (olympus.has_dist || olympus.has_ca).then_some(olympus)
}

/// What darktable's `_check_lens_correction_data` stores for Panasonic's DistortionInfo,
/// restated in its own indices: `Exif.PanasonicRaw.0x0119`, else `Exif.Image.0xf119`, of 32
/// bytes, as sixteen little-endian `int16`, correcting where the low nibble of `v[7]` is 1.
fn darktable_panasonic(name: &str) -> Option<PanasonicCorrection> {
    let tags = tags(name);
    let pos = tags
        .get("PanasonicRaw.0x0119")
        .or_else(|| tags.get("Image.0xf119"))?;
    if pos.len() != 32 {
        return None;
    }
    let buf: Vec<u8> = pos.iter().map(|byte| byte.parse().unwrap()).collect();
    let v: Vec<i16> = buf
        .chunks(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    ((v[7] & 0x0f) == 1).then(|| PanasonicCorrection {
        scale: 1.0 / (1.0 + v[5] as f32 / 32768.0),
        a: v[8] as f32 / 32768.0,
        b: v[4] as f32 / 32768.0,
        c: v[11] as f32 / 32768.0,
    })
}
