// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/lens.cc)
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

//! Holds what the decoder reads of the lens's identity for the Lensfun method
//! (`docs/ports/lens-lensfun.md`, The lens's identity) to darktable 5.8.0's reading of
//! every corpus raw and darktable's test images:
//!
//! - the focus distance, to the one darktable-cli expands, `corpus/identity-darktable.txt`;
//! - the camera and lens lensfun's database gives for the names Apertrust reads, to those
//!   it gives for darktable's names, searched as darktable's `reload_defaults` searches;
//! - the camera's shading compensation, to Exiv2's dump of its tags,
//!   `corpus/shading-exiv2.txt`;
//! - a DNG's baseline exposure, to Exiv2's dump of its tags,
//!   `corpus/baseline-exposure-exiv2.txt`.
//!
//! Each raw where Apertrust differs is listed with why. Needs the raw corpus
//! (`tools/fetch-raw-corpus.sh`) and darktable's integration images
//! (`APERTRUST_TEST_IMAGES`): `cargo test --release -p apertrust-raw -- --ignored`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use apertrust_lensfun::{Database, MlStr, Search};
use apertrust_raw::{RawFile, RawImage};

const LIST: &str = include_str!("corpus/files.sha256");
const DARKTABLE: &str = include_str!("corpus/identity-darktable.txt");
const SHADING: &str = include_str!("corpus/shading-exiv2.txt");
const BASELINE: &str = include_str!("corpus/baseline-exposure-exiv2.txt");

/// Every raw by its name in the fixtures, with its path: the corpus's and darktable's
/// test images, each checked to be there.
fn raws() -> Vec<(String, PathBuf)> {
    let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    );
    let images = PathBuf::from(
        std::env::var_os("APERTRUST_TEST_IMAGES")
            .expect("APERTRUST_TEST_IMAGES names darktable's integration images"),
    );
    let corpus = (LIST.lines().filter_map(|line| line.split_once("  ")))
        .map(|(_, name)| (name.to_owned(), corpus.join(name)));
    let darktable = DARKTABLE
        .lines()
        .filter_map(|line| line.strip_prefix("darktable/")?.split_once(" | "))
        .map(|(file, _)| (format!("darktable/{file}"), images.join(file)));
    let raws: Vec<_> = corpus.chain(darktable).collect();
    for (_, path) in &raws {
        assert!(path.exists(), "{} is missing", path.display());
    }
    raws
}

/// darktable-cli's reading: each raw's lens and focus distance, `None` where it exported
/// no file.
fn darktable() -> BTreeMap<&'static str, Option<(&'static str, &'static str)>> {
    let lines = DARKTABLE.lines().filter(|line| !line.starts_with('#'));
    lines
        .map(|line| {
            // A lens's name may hold " | " itself ("Sigma 50mm f/1.4 DG HSM | A").
            let (file, rest) = line.split_once(" | ").unwrap();
            let read = (rest != "unexported").then(|| {
                let (lens, distance) = rest.rsplit_once(" | ").unwrap();
                (lens, distance)
            });
            (file, read)
        })
        .collect()
}

/// The raw's metadata, `None` for one rawler cannot read.
fn metadata(path: &Path) -> Option<RawImage> {
    Some(RawFile::open(path).ok()?.metadata().ok()?.0)
}

/// The raws whose focus distance differs from darktable's, with why.
const FOCUS_DIFFERS: &[(&str, &str)] = &[
    (
        "Nikon/D5100/00.nikon.12b-lossy-raw.nef",
        "Nikon's lens data, enciphered",
    ),
    (
        "Nikon/D850/Nikon-D850-12bit-lossless-compressed.NEF",
        "Nikon's lens data, enciphered",
    ),
    (
        "Nikon/D850/Nikon-D850-14bit-compressed.NEF",
        "Nikon's lens data, enciphered",
    ),
    ("Nikon/Z 6/DSC_0750.NEF", "Nikon's lens data, enciphered"),
    (
        "Nikon/Z 9/Nikon_-_NIKON_Z_9_-_14bit_compressed_(Lossless).NEF",
        "Nikon's lens data, enciphered",
    ),
    (
        "Nikon/Z 9/Nikon_-_NIKON_Z_9_-_14bit_compressed_(Lossy_High_Efficiency).NEF",
        "Nikon's lens data, enciphered",
    ),
    ("darktable/bayer4.crw", "a CRW's maker note, no TIFF"),
];

#[test]
#[ignore = "needs the raw corpus and APERTRUST_TEST_IMAGES"]
fn the_focus_distance_is_darktable_s_but_where_listed() {
    let darktable = darktable();
    let mut wrong = Vec::new();
    for (name, path) in raws() {
        let Some(Some((_, expected))) = darktable.get(name.as_str()) else {
            continue;
        };
        let read = metadata(&path).map_or(0.0, |raw| raw.exif_lens.focus_distance);
        let read = format!("{read:.2}");
        let listed = FOCUS_DIFFERS.iter().any(|(raw, _)| *raw == name);
        if (read == *expected) == listed {
            wrong.push(format!("{name}: {read}, darktable's {expected}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// lensfun's database as Apertrust ships it.
static DATABASE: LazyLock<Database> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/lensfun");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".xml"))
        .collect();
    names.sort();
    let files: Vec<(String, Vec<u8>)> = names
        .into_iter()
        .map(|name| (name.clone(), std::fs::read(folder.join(&name)).unwrap()))
        .collect();
    Database::from_files(files.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).unwrap()
});

fn name(text: Option<&MlStr>) -> &str {
    text.map_or("", MlStr::as_str)
}

/// `_lens_sanitize`: the name cut before its first " or " or " (", unless that is at its
/// start.
fn sanitize(lens: &str) -> &str {
    let cut = [" or ", " ("]
        .iter()
        .filter_map(|text| lens.find(text))
        .min();
    match cut {
        Some(at) if at > 0 => &lens[..at],
        _ => lens,
    }
}

/// The camera and lens darktable's defaults choose for a maker, model and lens name
/// (`reload_defaults`), as `maker model` and the lens's model; `None` for one not found.
fn chosen(maker: &str, model: &str, lens: &str) -> (Option<String>, Option<String>) {
    if maker.is_empty() && model.is_empty() {
        return (None, None);
    }
    let cameras = DATABASE.find_cameras_ext(Some(maker), Some(model), Search::DEFAULT);
    let Some(camera) = cameras.first().map(|found| found.entry) else {
        return (None, None);
    };
    let camera_name = format!(
        "{} {}",
        name(camera.maker.as_ref()),
        name(camera.model.as_ref())
    );
    // A fixed lens's camera has a mount that starts in lower case.
    let fixed = camera
        .mount
        .as_deref()
        .is_some_and(|mount| mount.starts_with(|c: char| c.is_ascii_lowercase()));
    let mut lens = sanitize(lens);
    let mut lenses = DATABASE.find_lenses(Some(camera), None, Some(lens), Search::DEFAULT);
    if lenses.is_empty() && fixed {
        lens = "";
        lenses = DATABASE.find_lenses(Some(camera), None, None, Search::DEFAULT);
    }
    let model_of = |at: usize| name(lenses[at].entry.model.as_ref()).to_owned();
    if lenses.is_empty() {
        return (Some(camera_name), None);
    }
    // No name on a fixed-lens camera: the lens of the shortest model, the first of them.
    let at = if lens.is_empty() && fixed {
        (0..lenses.len())
            .min_by_key(|&at| model_of(at).len())
            .unwrap()
    } else {
        0
    };
    (Some(camera_name), Some(model_of(at)))
}

/// The raws whose camera or lens, chosen from Apertrust's names, differs from darktable's
/// choice, with why.
const CHOICE_DIFFERS: &[(&str, &str)] = &[
    (
        "Canon/EOS 5D Mark II/09.canon.sraw1.cr2",
        "no name: every lens of the mount matches, where Exiv2's \"Unknown Lens (169)\" none",
    ),
    (
        "Canon/EOS 5D Mark IV/B13A0729.CR2",
        "LensModel's \"24-70mm\" finds Canon's, where Exiv2's two names joined by *OR* none",
    ),
    (
        "Pentax/K-1 Mark II/_IMG2387.DNG",
        "no name: Pentax's LensType needs Exiv2's table, so the mount's first lens",
    ),
    (
        "Pentax/K-3 Mark III/IMGP9854.PEF",
        "rawler names the Sigma, where Exiv2's \"Unknown (0x0821)\" finds none",
    ),
    (
        "Samsung/NX1/2016-07-23-142101_sam_9364.srw",
        "rawler's longer name has words the database's lacks, Exiv2's shorter one none",
    ),
];

#[test]
#[ignore = "needs the raw corpus and APERTRUST_TEST_IMAGES"]
fn the_lookup_chooses_from_apertrust_s_names_what_it_chooses_from_darktable_s() {
    let darktable = darktable();
    let mut wrong = Vec::new();
    let mut report = Vec::new();
    for (name, path) in raws() {
        let Some(Some((lens, _))) = darktable.get(name.as_str()) else {
            continue;
        };
        let Some(raw) = metadata(&path) else {
            continue;
        };
        let identity = &raw.exif_lens;
        let ours = chosen(&identity.maker, &identity.model, &identity.lens);
        let theirs = chosen(&identity.maker, &identity.model, lens);
        report.push(format!(
            "{name}\n  read {:?}, darktable {lens:?}\n  chooses {ours:?}\n  darktable {theirs:?}",
            identity.lens
        ));
        let listed = CHOICE_DIFFERS.iter().any(|(raw, _)| *raw == name);
        if (ours == theirs) == listed {
            wrong.push(format!("{name}: {ours:?}, darktable's {theirs:?}"));
        }
    }
    println!("{}", report.join("\n"));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "needs the raw corpus and APERTRUST_TEST_IMAGES"]
fn the_shading_compensation_is_exiv2_s_by_darktable_s_rule() {
    let dumped: BTreeMap<&str, &str> = SHADING
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split(" | ").collect();
            (fields[0], line)
        })
        .collect();
    let mut on = Vec::new();
    for (name, path) in raws() {
        // darktable's rule: one value, 1.
        let expected = dumped
            .get(name.as_str())
            .is_some_and(|line| line.ends_with("| Short 1 | 1"));
        // rawler reads neither the GPR nor the 3FR, which hold no such tag.
        let Some(raw) = metadata(&path) else {
            assert!(!dumped.contains_key(name.as_str()), "{name} does not read");
            continue;
        };
        assert_eq!(raw.shading_compensation, expected, "{name}");
        if expected {
            on.push(name);
        }
    }
    assert_eq!(
        on,
        [
            "Panasonic/DC-S5M2/P1126458_mechanical.RW2",
            "Panasonic/DC-S5M2/P1126473_96MP.RW2"
        ]
    );
}

#[test]
#[ignore = "needs the raw corpus and APERTRUST_TEST_IMAGES"]
fn the_baseline_exposure_is_exiv2_s_by_darktable_s_rule() {
    // darktable 5.8.0's rule: each tag of one value, as `toFloat` reads a rational, summed
    // in f32 and clamped to ±10 EV.
    let mut dumped: BTreeMap<&str, f32> = BTreeMap::new();
    for line in BASELINE.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split(" | ").collect();
        let (n, d) = fields[3].split_once('/').unwrap();
        let (n, d) = (n.parse::<i32>().unwrap(), d.parse::<i32>().unwrap());
        let value = if fields[2].ends_with(" 1") && d != 0 {
            n as f32 / d as f32
        } else {
            0.0
        };
        *dumped.entry(fields[0]).or_default() += value;
    }
    let mut read = Vec::new();
    for (name, path) in raws() {
        let expected = dumped
            .get(name.as_str())
            .map_or(0.0, |ev| ev.clamp(-10.0, 10.0));
        // rawler reads neither the GPR nor the 3FR.
        let Some(raw) = metadata(&path) else {
            continue;
        };
        assert_eq!(raw.baseline_exposure, expected, "{name}");
        if expected != 0.0 {
            read.push((name, expected));
        }
    }
    let read: Vec<(&str, f32)> = read.iter().map(|(name, ev)| (name.as_str(), *ev)).collect();
    assert_eq!(
        read,
        [
            (
                "Adobe DNG Converter/Canon EOS 5D Mark III/5G4A9394-compressed-lossless.DNG",
                0.25
            ),
            (
                "Adobe DNG Converter/Canon EOS 5D Mark III/5G4A9394-compressed-lossy.DNG",
                0.25
            ),
            (
                "Apple/iPhone 12 Pro/IMG_1361.DNG",
                -324_502_784.0 / 1_073_741_824.0
            ),
            ("Google/Pixel 4a/PXL_20201121_100251397.dng", 0.9),
            ("Pentax/K-1 Mark II/_IMG2387.DNG", -33153.0 / 65536.0),
        ]
    );
}
