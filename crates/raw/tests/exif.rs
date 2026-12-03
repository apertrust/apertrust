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

//! Holds the EXIF tags rawler's metadata lacks, which `apertrust-raw` reads through
//! rawler's TIFF parser for the Metadata tool (decision 110), to what Exiv2 reads of them:
//! `corpus/exif-tags.txt` is Exiv2 0.28's dump of the same tags over every raw.pixls.us
//! sample, and lists each raw whose tags cannot be reached, with why. Holds each sample's
//! focal length and crop factor to darktable's arithmetic over Exiv2's dump of the tags it
//! reads them from, `corpus/focal-exiv2.txt`, made and read the same way.
//!
//! Needs the raw corpus (`tools/fetch-raw-corpus.sh`):
//! `cargo test --release -p apertrust-raw -- --ignored`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use apertrust_raw::{Exif, RawFile, Resolution};

const LIST: &str = include_str!("corpus/files.sha256");
const EXIV2: &str = include_str!("corpus/exif-tags.txt");
const FOCAL: &str = include_str!("corpus/focal-exiv2.txt");

fn corpus_dir() -> PathBuf {
    std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    )
}

/// A file's lines in the dump: each tag with its value as Exiv2 prints it, and why its
/// tags cannot be reached where they cannot.
#[derive(Default)]
struct Dumped {
    tags: BTreeMap<&'static str, &'static str>,
    unread: Option<&'static str>,
}

/// The files of the dump `text`.
fn dumped(text: &'static str) -> BTreeMap<&'static str, Dumped> {
    let mut files: BTreeMap<&str, Dumped> = BTreeMap::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.splitn(4, " | ").collect();
        let file = files.entry(fields[0]).or_default();
        match fields[1] {
            "unread" => file.unread = Some(fields[2]),
            tag => {
                file.tags.insert(tag, fields.get(3).copied().unwrap_or(""));
            }
        }
    }
    files
}

/// Every raw of the corpus, by its name in `files.sha256`, each checked to be there.
fn corpus() -> Vec<(&'static str, PathBuf)> {
    let dir = corpus_dir();
    let names = LIST.lines().filter_map(|line| line.split_once("  "));
    names
        .map(|(_, name)| {
            let path = dir.join(name);
            assert!(
                path.exists(),
                "{} is missing: run tools/fetch-raw-corpus.sh",
                path.display()
            );
            (name, path)
        })
        .collect()
}

/// A text as Exiv2 prints it, as the reader keeps it: trimmed, none where empty.
fn text(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// A number as Exiv2 prints it, a rational's numerator over its denominator as its
/// `toFloat` reads it, 0 for a zero denominator.
fn number(value: Option<&str>) -> Option<f32> {
    let value = value?.trim();
    Some(match value.split_once('/') {
        Some((n, d)) => {
            let (n, d) = (n.parse::<f64>().unwrap(), d.parse::<f64>().unwrap());
            if d == 0.0 { 0.0 } else { (n / d) as f32 }
        }
        None => value.parse().unwrap(),
    })
}

/// What the reader gives for the tags Exiv2 printed.
fn expected(tags: &BTreeMap<&str, &str>) -> Exif {
    let get = |tag: &str| tags.get(tag).copied();
    let short = |tag: &str| number(get(tag)).map(|n| n as u16);
    let resolution = match (number(get("XResolution")), number(get("YResolution"))) {
        (Some(x), Some(y)) => Some(Resolution {
            x,
            y,
            unit: short("ResolutionUnit").unwrap_or(2),
        }),
        _ => None,
    };
    Exif {
        make_written: text(get("Make")),
        model_written: text(get("Model")),
        software: text(get("Software")),
        image_description: text(get("ImageDescription")),
        resolution,
        digital_zoom: number(get("DigitalZoomRatio")),
        contrast: short("Contrast"),
        saturation: short("Saturation"),
        sharpness: short("Sharpness"),
        unique_image_id: text(get("ImageUniqueID")),
        focal_length_35mm: number(get("FocalLengthIn35mmFilm")).filter(|mm| *mm > 0.0),
        ..Exif::default()
    }
}

/// The fields of `exif` the dump holds.
fn read(exif: &Exif) -> Exif {
    Exif {
        make_written: exif.make_written.clone(),
        model_written: exif.model_written.clone(),
        software: exif.software.clone(),
        image_description: exif.image_description.clone(),
        resolution: exif.resolution,
        digital_zoom: exif.digital_zoom,
        contrast: exif.contrast,
        saturation: exif.saturation,
        sharpness: exif.sharpness,
        unique_image_id: exif.unique_image_id.clone(),
        focal_length_35mm: exif.focal_length_35mm,
        ..Exif::default()
    }
}

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn the_corpus_reads_the_tags_exiv2_reads() {
    let dumped = dumped(EXIV2);
    let mut failed = Vec::new();
    for (name, path) in corpus() {
        let file = dumped
            .get(name)
            .unwrap_or_else(|| panic!("{name} is not in exif-tags.txt"));
        let Ok(exif) = apertrust_raw::read_exif_file(&path) else {
            if file.unread.is_none() {
                failed.push(format!("{name}: no EXIF, and not listed unread"));
            }
            continue;
        };
        if file.unread.is_some() {
            assert!(!exif.unread.is_empty(), "{name}: listed unread, but read");
            assert_eq!(read(&exif), Exif::default(), "{name}");
            continue;
        }
        assert!(exif.unread.is_empty(), "{name}: unread {:?}", exif.unread);
        let mut wanted = expected(&file.tags);
        // A CR3 with no ImageUniqueID has rawler's unique id in its place.
        if wanted.unique_image_id.is_none() && name.to_lowercase().ends_with(".cr3") {
            wanted.unique_image_id = exif.unique_image_id.clone();
        }
        if read(&exif) != wanted {
            failed.push(format!(
                "{name}:\n  read {:?}\n  Exiv2 {wanted:?}",
                read(&exif)
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Each value of a tag as Exiv2's `toFloat` and `toLong` read it: a rational's numerator
/// over its denominator in f32, 0 for a zero denominator.
fn values(value: &str) -> Vec<f32> {
    let one = |value: &str| match value.split_once('/') {
        Some((n, d)) => {
            let (n, d) = (n.parse::<f32>().unwrap(), d.parse::<f32>().unwrap());
            if d == 0.0 { 0.0 } else { n / d }
        }
        None => value.parse().unwrap(),
    };
    value.split_whitespace().map(one).collect()
}

/// Exiv2's `focalLength` (`easyaccess.cpp`, 0.28.9): the first of these tags the file has.
const FOCAL_LENGTH: [&str; 9] = [
    "Photo.FocalLength",
    "Image.FocalLength",
    "Canon.FocalLength",
    "NikonLd2.FocalLength",
    "NikonLd3.FocalLength",
    "MinoltaCsNew.FocalLength",
    "Pentax.FocalLength",
    "PentaxDng.FocalLength",
    "Casio2.FocalLength",
];

/// darktable's `dt_cropfactors` (`src/common/exif.cc:90`).
const CROP_FACTORS: [(&str, f32); 7] = [
    ("Canon EOS 5D Mark IV", 1.0),
    ("Canon EOS 6D Mark II", 1.0),
    ("FinePix SL1000", 5.6),
    ("FinePix E550", 4.65),
    ("XF10", 1.5),
    ("FinePix S1", 5.6),
    ("FinePix HS10 HS11", 5.64),
];

/// darktable's focal length and crop factor, its `exif_focal_length` and `exif_crop`, from
/// the tags Exiv2 printed (`_exif_decode_exif_data`, `src/common/exif.cc:1481-1610`), each
/// 0 where it finds none.
fn darktable(tags: &BTreeMap<&str, &str>) -> (f32, f32) {
    let get = |tag: &str| tags.get(tag).map(|value| values(value));
    let first = |tag: &str| get(tag).and_then(|values| values.first().copied());
    let whole = |tag: &str| first(tag).map_or(0, |value| value as u32);
    let focal = FOCAL_LENGTH
        .iter()
        .find_map(|tag| Some((*tag, get(tag)?)))
        .map_or(0.0, |(tag, values)| {
            if tag == "Canon.FocalLength" && values.len() == 4 {
                values[1]
            } else {
                values[0]
            }
        });
    let mut crop = 0.0;
    if let Some(mm35) = first("Photo.FocalLengthIn35mmFilm") {
        crop = if mm35 > 0.0 && focal > 0.0 {
            mm35 / focal
        } else {
            0.0
        };
    }
    let full_frame = 36.0_f32.hypot(24.0);
    if crop == 0.0
        && let Some(mut x) = first("Photo.FocalPlaneXResolution")
    {
        let mut y = first("Photo.FocalPlaneYResolution").unwrap_or(0.0);
        let per_mm = match first("Photo.FocalPlaneResolutionUnit").map(|unit| unit as u32) {
            Some(2) => 25.4,
            Some(3) => 10.0,
            _ => 1.0,
        };
        x /= per_mm;
        y /= per_mm;
        let (mut width, mut height) = (
            whole("Photo.PixelXDimension"),
            whole("Photo.PixelYDimension"),
        );
        if width == 0 && first("SubImage1.NewSubfileType") == Some(0.0) {
            (width, height) = (
                whole("SubImage1.ImageWidth"),
                whole("SubImage1.ImageLength"),
            );
        }
        if width == 0 {
            (width, height) = (whole("Image.ImageWidth"), whole("Image.ImageLength"));
        }
        crop = 0.0;
        if width != 0 && height != 0 {
            crop = full_frame / (width as f32 / x).hypot(height as f32 / y);
            if (1.0 - crop).abs() < 0.1 {
                crop = 1.0;
            }
            if (2.0 - crop).abs() < 0.1 {
                crop = 2.0;
            }
        }
    }
    let diagonal = tags
        .get("OlympusEq.FocalPlaneDiagonal")
        .or_else(|| tags.get("Olympus.FocalPlaneDiagonal"));
    if crop == 0.0
        && let Some(diagonal) = diagonal
    {
        let (n, d) = diagonal.split_once('/').unwrap();
        let (n, d) = (n.parse::<f64>().unwrap(), d.parse::<f64>().unwrap());
        crop = if n != 0.0 && d != 0.0 {
            (f64::from(full_frame) / (n / d)) as f32
        } else {
            0.0
        };
    }
    let model = tags
        .get("Image.Model")
        .or_else(|| tags.get("PanasonicRaw.Model"))
        .map_or("", |model| model.trim_end());
    if let Some((_, factor)) = CROP_FACTORS.iter().find(|(name, _)| *name == model) {
        crop = *factor;
    }
    (focal, crop)
}

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn the_corpus_reads_the_focal_length_and_crop_factor_darktable_reads() {
    let dumped = dumped(FOCAL);
    let mut failed = Vec::new();
    for (name, path) in corpus() {
        let file = dumped
            .get(name)
            .unwrap_or_else(|| panic!("{name} is not in focal-exiv2.txt"));
        let read = RawFile::open(&path).and_then(|raw| raw.metadata());
        let Ok((raw, _)) = read else {
            if file.unread.is_none() {
                failed.push(format!("{name}: no metadata, and not listed unread"));
            }
            continue;
        };
        assert!(file.unread.is_none(), "{name}: listed unread, but read");
        let wanted = darktable(&file.tags);
        if (raw.focal_length, raw.crop_factor) != wanted {
            failed.push(format!(
                "{name}: read {} mm, {}; darktable {} mm, {}",
                raw.focal_length, raw.crop_factor, wanted.0, wanted.1
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
