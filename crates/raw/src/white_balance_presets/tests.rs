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

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use super::*;

/// The presets of the camera the file names `make` and `model`.
fn listed(make: &str, model: &str) -> &'static [WhiteBalancePreset] {
    of(make, model, model)
}

/// The names of `presets`, each once, in the order they first come.
fn names(presets: &[WhiteBalancePreset]) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for preset in presets {
        if !names.contains(&preset.name.as_str()) {
            names.push(&preset.name);
        }
    }
    names
}

/// The file is darktable's at the commit White balance's processing follows (decision 27),
/// unchanged (decision 45): another commit's file is a deliberate change.
#[test]
fn the_file_is_darktables_at_the_master_commit() {
    assert_eq!(FILE.len(), 4_582_230);
    let digest: String = Sha256::digest(FILE.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        digest,
        "e869cc4369bb7f6d16f9bb7a66f91085395e57272dcb35aa6190e59df7cf9681"
    );
}

/// Every maker, model and entry of the file is read: the models and entries counted in its
/// text as well as by the reader.
#[test]
fn the_whole_file_is_read() {
    let models = models();
    assert_eq!(models.len(), 486);
    assert_eq!(models.len(), FILE.matches("\"model\":").count());
    let makers: Vec<&str> = models.iter().fold(Vec::new(), |mut makers, model| {
        if makers.last() != Some(&model.make.as_str()) {
            makers.push(&model.make);
        }
        makers
    });
    assert_eq!(makers.len(), 16);
    assert_eq!(makers.len(), FILE.matches("\"maker\":").count());
    let entries: Vec<&WhiteBalancePreset> =
        models.iter().flat_map(|model| &model.presets).collect();
    assert_eq!(entries.len(), 20_345);
    assert_eq!(entries.len(), FILE.matches("\"channels\":").count());
    let every: BTreeSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(every.len(), 90);
    // darktable lists at most 50 names a camera; the Coolpix P1000 has the most.
    let most = models.iter().map(|model| names(&model.presets).len()).max();
    assert_eq!(most, Some(44));
    assert_eq!(names(listed("Nikon", "Coolpix P1000")).len(), 44);
}

/// The X-T5's entries by hand: each name lowercased, the untuned entry, which the file
/// gives no `tuning`, at 0, the four channels as the file gives them, in its order.
#[test]
fn the_x_t5_s_presets_are_the_file_s() {
    let x_t5 = listed("Fujifilm", "X-T5");
    assert_eq!(x_t5.len(), 21);
    let daylight: Vec<(&str, i32, [f64; 4])> = x_t5[..3]
        .iter()
        .map(|entry| (entry.name.as_str(), entry.tuning, entry.channels))
        .collect();
    assert_eq!(
        daylight,
        [
            ("daylight", -9, [1.884106, 1.0, 1.039735, 0.0]),
            ("daylight", 0, [1.884106, 1.0, 1.811258, 0.0]),
            ("daylight", 9, [1.884106, 1.0, 2.711921, 0.0]),
        ]
    );
    assert_eq!(
        names(x_t5),
        [
            "daylight",
            "cloudy",
            "incandescent",
            "day white fluorescent",
            "daylight fluorescent",
            "white fluorescent",
            "underwater",
        ]
    );
    let tunings: Vec<i32> = x_t5.iter().map(|entry| entry.tuning).collect();
    assert_eq!(tunings, [-9, 0, 9].repeat(7));
}

/// darktable's reading rules on a file of its shape: names lowercased, a missing tuning
/// 0, the channels and the order as given; a version newer than darktable's refused.
#[test]
fn the_file_is_read_by_darktables_rules() {
    let file = r#"{
        "version": 1,
        "wb_presets": [
            { "maker": "Maker", "models": [
                { "model": "One", "presets": [
                    { "name": "Daylight", "tuning": -3, "channels": [2, 1, 1.5, 0] },
                    { "name": "Daylight", "channels": [2.5, 1, 1.25, 0] },
                    { "name": "Flash (Auto Mode)", "channels": [1, 0.9, 2, 0] }
                ] },
                { "model": "Two", "presets": [
                    { "name": "5000K", "channels": [1.5, 1, 1.75, 1] }
                ] }
            ] }
        ]
    }"#;
    let models = read(file).unwrap();
    let read: Vec<(&str, &str, &str, i32, [f64; 4])> = models
        .iter()
        .flat_map(|model| {
            model.presets.iter().map(|entry| {
                let (make, name) = (model.make.as_str(), model.model.as_str());
                (
                    make,
                    name,
                    entry.name.as_str(),
                    entry.tuning,
                    entry.channels,
                )
            })
        })
        .collect();
    assert_eq!(
        read,
        [
            ("Maker", "One", "daylight", -3, [2.0, 1.0, 1.5, 0.0]),
            ("Maker", "One", "daylight", 0, [2.5, 1.0, 1.25, 0.0]),
            ("Maker", "One", "flash (auto mode)", 0, [1.0, 0.9, 2.0, 0.0]),
            ("Maker", "Two", "5000k", 0, [1.5, 1.0, 1.75, 1.0]),
        ]
    );
    assert!(read_version(1).is_ok());
    assert!(read_version(2).is_err());
}

fn read_version(version: u32) -> Result<Vec<Model>, String> {
    read(&format!(r#"{{ "version": {version}, "wb_presets": [] }}"#))
}

/// Every name in the file is lowercase, as the reader leaves it.
#[test]
fn every_name_is_lowercase() {
    let entries = models().iter().flat_map(|model| &model.presets);
    for entry in entries {
        assert_eq!(entry.name, entry.name.to_lowercase());
    }
}

/// Each name's entries follow one another within a model, so a camera's list is one
/// option per run (darktable's `_generate_preset_combo`).
#[test]
fn each_names_entries_are_contiguous_within_a_model() {
    for model in models() {
        let runs = model
            .presets
            .chunk_by(|a, b| a.name == b.name)
            .map(|run| run[0].name.as_str());
        let mut seen = BTreeSet::new();
        for name in runs {
            assert!(
                seen.insert(name),
                "{} {}: {name} comes twice",
                model.make,
                model.model
            );
        }
    }
}

/// A camera is found by its alias first, then its model, by exact names.
#[test]
fn a_camera_is_found_by_its_alias_then_its_model() {
    // Two cameras the file lists with other presets, one named as the other's alias.
    let x_t5 = listed("Fujifilm", "X-T5");
    let x_h2s = listed("Fujifilm", "X-H2S");
    assert!(!x_t5.is_empty() && !x_h2s.is_empty());
    assert_ne!(x_t5, x_h2s);
    assert_eq!(of("Fujifilm", "X-T5", "X-H2S"), x_t5);
    // An alias the file does not list falls back to the model.
    assert_eq!(of("Fujifilm", "X-T5 Unlisted", "X-H2S"), x_h2s);
    // Exactly: no other case, no trimming, no other maker.
    assert!(of("FUJIFILM", "X-T5", "X-T5").is_empty());
    assert!(of("Fujifilm", "X-T5 ", "X-T5 ").is_empty());
    assert!(of("Canon", "X-T5", "X-T5").is_empty());
    assert!(of("", "", "").is_empty());
}

/// Each camera of the raw.pixls.us corpus rawler decodes, by the names it decodes to
/// (`tests/corpus/expected.txt`), with the entries the file lists for it, the OM-1 Mark
/// II's maker darktable's `OM System`.
const CORPUS: [(&str, &str, usize); 32] = [
    ("Apple", "iPhone 12 Pro", 0),
    ("Canon", "EOS 5D Mark II", 114),
    ("Canon", "EOS 5D Mark III", 114),
    ("Canon", "EOS 5D Mark IV", 6),
    ("Canon", "EOS 7D Mark II", 6),
    ("Canon", "EOS 90D", 6),
    ("Canon", "EOS M50", 114),
    ("Canon", "EOS R5", 114),
    ("Canon", "EOS R6 Mark II", 114),
    ("Fujifilm", "GFX 50S", 0),
    ("Fujifilm", "X-E4", 132),
    ("Fujifilm", "X-H2S", 133),
    ("Fujifilm", "X-T5", 21),
    ("Fujifilm", "X100VI", 0),
    ("Google", "Pixel 4a", 0),
    ("Leica", "M Monochrom (Typ 246)", 0),
    ("Leica", "Q2", 5),
    ("Nikon", "D5100", 156),
    ("Nikon", "D850", 300),
    ("Nikon", "Z 6", 156),
    ("Nikon", "Z 9", 200),
    ("OM System", "OM-1 Mark II", 105),
    ("Olympus", "E-M1MarkIII", 7),
    ("Panasonic", "DC-GH6", 0),
    ("Panasonic", "DC-S5M2", 0),
    ("Pentax", "K-1 Mark II", 120),
    ("Pentax", "K-3 Mark III", 0),
    ("Phase One", "IQ3 100MP", 0),
    ("Samsung", "NX1", 105),
    ("Sony", "ILCE-1", 0),
    ("Sony", "ILCE-6400", 14),
    ("Sony", "ILCE-7RM5", 0),
];

#[test]
fn every_corpus_camera_the_file_lists_is_found() {
    for (make, model, entries) in CORPUS {
        assert_eq!(listed(make, model).len(), entries, "{make} {model}");
    }
    let found = CORPUS.iter().filter(|(.., entries)| *entries > 0).count();
    assert_eq!(found, 21);
}

/// Over rawler's whole camera list, by the names it decodes a camera to: its clean make,
/// the alias's clean name and the camera's clean model. Four aliases the file lists as
/// cameras of their own are found by the alias, and rawler's names, spelled as darktable
/// spells them (`docs/plugins.md`, The camera's names), reach 450 of the file's 486
/// models, rawler knowing none of the other 36.
#[test]
fn rawler_s_cameras_are_found_by_their_names() {
    let cameras: toml::Table = rawler::decoders::CAMERAS_TOML.parse().unwrap();
    let mut reached = BTreeSet::new();
    let mut by_alias = BTreeSet::new();
    let list = cameras["cameras"].as_array().unwrap();
    for camera in list.iter().filter_map(toml::Value::as_table) {
        let text = |key: &str| camera.get(key).and_then(toml::Value::as_str);
        let (Some(make), Some(model)) = (text("clean_make"), text("clean_model")) else {
            continue;
        };
        // Each alias is the name its files give and its clean name.
        let aliases = camera
            .get("model_aliases")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|alias| alias.as_array()?.get(1)?.as_str());
        for alias in std::iter::once(model).chain(aliases) {
            let found = of(
                crate::identity::darktable_make(make),
                crate::identity::darktable_model(make, alias),
                crate::identity::darktable_model(make, model),
            );
            let entry = models()
                .iter()
                .find(|entry| std::ptr::eq(entry.presets.as_slice(), found));
            if let Some(entry) = entry {
                reached.insert((entry.make.as_str(), entry.model.as_str()));
                if alias != model && entry.model == alias {
                    by_alias.insert(format!("{make} {alias}"));
                }
            }
        }
    }
    assert_eq!(reached.len(), 450);
    let by_alias: Vec<&str> = by_alias.iter().map(String::as_str).collect();
    assert_eq!(
        by_alias,
        [
            "Fujifilm FinePix S6000fd",
            "Nikon D800E",
            "Panasonic DC-TZ96",
            "Panasonic DMC-GX85",
        ]
    );
}
