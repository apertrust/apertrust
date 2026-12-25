// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.
//! The lookup over the database Apertrust ships, `data/lensfun/`, held to lensfun 0.3.4's
//! own answers: `tests/fixtures/lookup.txt` and `names.txt`, written by the development-only
//! helper `tools/lensfun-dump/` from the queries in `tools/lensfun-dump/queries.tsv`
//! (`docs/ports/lens-lensfun.md`, The lookup). Every list must be lensfun's, entry for
//! entry, in its order, with its scores.

use std::path::PathBuf;
use std::sync::LazyLock;

use apertrust_lensfun::{Camera, Database, Found, Lens, MlStr, Search};

/// The database, its XML files read in name order, as the helper reads them.
static DATABASE: LazyLock<Database> = LazyLock::new(|| {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/lensfun");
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
    Database::from_files(
        files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice())),
    )
    .unwrap()
});

/// A fixture's field as the helper escapes it: `\\`, `\t`, `\n` and `\xHH`.
fn unescape(field: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = field.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match rest.next() {
            Some(b't') => bytes.push(b'\t'),
            Some(b'n') => bytes.push(b'\n'),
            Some(b'x') => {
                let hex: Vec<u8> = rest.by_ref().take(2).collect();
                bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap());
            }
            Some(other) => bytes.push(other),
            None => bytes.push(b'\\'),
        }
    }
    String::from_utf8(bytes).unwrap()
}

/// An empty field is no string, as lensfun reads an empty maker or model.
fn given(field: &str) -> Option<&str> {
    (!field.is_empty()).then_some(field)
}

fn flags(field: &str) -> Search {
    Search::from_bits(field.parse().unwrap())
}

fn name(string: Option<&MlStr>) -> &str {
    string.map_or("", MlStr::as_str)
}

/// A camera as the fixture writes it: score, maker, model, variant, mount, crop factor.
fn camera_line(found: &Found<'_, Camera>) -> String {
    let camera = found.entry;
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}",
        found.score,
        name(camera.maker.as_ref()),
        name(camera.model.as_ref()),
        name(camera.variant.as_ref()),
        camera.mount.as_deref().unwrap_or(""),
        camera.crop_factor
    )
}

/// A lens as the fixture writes it: score, maker, model, crop factor.
fn lens_line(found: &Found<'_, Lens>) -> String {
    let lens = found.entry;
    format!(
        "{}\t{}\t{}\t{}",
        found.score,
        name(lens.maker.as_ref()),
        name(lens.model.as_ref()),
        lens.crop_factor
    )
}

/// An answer of the fixture in [`camera_line`]'s or [`lens_line`]'s form, its fields
/// unescaped and its crop factor, the last, read back as the float lensfun holds.
fn expected_line(fields: &[&str]) -> String {
    let (crop, rest) = fields.split_last().unwrap();
    let mut line: Vec<String> = rest.iter().map(|field| unescape(field)).collect();
    line.push(crop.parse::<f32>().unwrap().to_string());
    line.join("\t")
}

/// One query of `lookup.txt` and lensfun's answers to it.
struct Query {
    line: String,
    pattern: Option<Vec<f32>>,
    answers: Vec<String>,
}

fn queries() -> Vec<Query> {
    let text = include_str!("fixtures/lookup.txt");
    let mut queries: Vec<Query> = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields[0] {
            "=" => {
                let query = queries.last_mut().unwrap();
                query.answers.push(expected_line(&fields[1..]));
            }
            "pattern" => {
                let numbers = fields[1..].iter().map(|n| n.parse().unwrap()).collect();
                queries.last_mut().unwrap().pattern = Some(numbers);
            }
            _ => queries.push(Query {
                line: line.to_owned(),
                pattern: None,
                answers: Vec::new(),
            }),
        }
    }
    queries
}

/// The port's answers to a query, in the fixture's form.
fn answer(query: &Query) -> (Option<Vec<f32>>, Vec<String>) {
    let fields: Vec<String> = query.line.split('\t').map(unescape).collect();
    let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
    match fields.as_slice() {
        ["cameras", maker, model, search] => {
            let found = DATABASE.find_cameras_ext(given(maker), given(model), flags(search));
            (None, found.iter().map(camera_line).collect())
        }
        ["lenses", mount, crop, maker, model, search] => {
            let camera = (*mount != "-").then(|| Camera {
                mount: Some((*mount).to_owned()),
                crop_factor: crop.parse().unwrap(),
                ..Camera::default()
            });
            // The pattern FindLenses builds: the model's numbers, by GuessParameters.
            let mut pattern = Lens {
                model: given(model).map(MlStr::new),
                ..Lens::default()
            };
            pattern.guess_parameters();
            let numbers = vec![
                pattern.min_focal,
                pattern.max_focal,
                pattern.min_aperture,
                pattern.max_aperture,
            ];
            let found =
                DATABASE.find_lenses(camera.as_ref(), given(maker), given(model), flags(search));
            (Some(numbers), found.iter().map(lens_line).collect())
        }
        ["chain", maker, model, lens, search] => {
            let cameras = DATABASE.find_cameras_ext(given(maker), given(model), Search::DEFAULT);
            let Some(first) = cameras.first() else {
                return (None, Vec::new());
            };
            let lenses = DATABASE.find_lenses(Some(first.entry), None, given(lens), flags(search));
            let mut lines = vec![camera_line(first)];
            lines.extend(lenses.iter().map(lens_line));
            (None, lines)
        }
        _ => panic!("not a query: {}", query.line),
    }
}

#[test]
fn every_lookup_answers_as_lensfun_does() {
    let queries = queries();
    assert_eq!(queries.len(), 211);
    let mut wrong = Vec::new();
    for query in &queries {
        let (pattern, answers) = answer(query);
        if pattern != query.pattern {
            wrong.push(format!(
                "{}\n  pattern {pattern:?}, lensfun's {:?}",
                query.line, query.pattern
            ));
        }
        if answers != query.answers {
            let at = answers
                .iter()
                .zip(&query.answers)
                .position(|(port, lensfun)| port != lensfun)
                .unwrap_or(answers.len().min(query.answers.len()));
            wrong.push(format!(
                "{}\n  {} answers, lensfun's {}; from {at}: {:?}, lensfun's {:?}",
                query.line,
                answers.len(),
                query.answers.len(),
                answers.get(at),
                query.answers.get(at)
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {}:\n{}",
        wrong.len(),
        queries.len(),
        wrong.join("\n")
    );
}

#[test]
fn every_lens_name_gives_lensfun_s_numbers() {
    // GuessParameters on a lens of the database's model alone, as FindLenses fills its
    // pattern from a searched name.
    let text = include_str!("fixtures/names.txt");
    let expected: Vec<&str> = text.lines().filter(|line| !line.starts_with('#')).collect();
    let lenses = DATABASE.lenses();
    assert_eq!(expected.len(), lenses.len());
    for (line, lens) in expected.iter().zip(lenses) {
        let fields: Vec<&str> = line.split('\t').collect();
        let model = unescape(fields[3]);
        assert_eq!(model, name(lens.model.as_ref()));
        let mut pattern = Lens {
            model: Some(MlStr::new(&model)),
            ..Lens::default()
        };
        pattern.guess_parameters();
        let numbers: Vec<f32> = fields[..3].iter().map(|n| n.parse().unwrap()).collect();
        assert_eq!(
            [pattern.min_focal, pattern.max_focal, pattern.min_aperture],
            numbers.as_slice(),
            "{model}"
        );
    }
}

#[test]
fn a_mount_is_found_by_its_name_as_lensfun_compares_names() {
    let mount = DATABASE.find_mount("  canon   ef ").unwrap();
    assert_eq!(name(mount.name.as_ref()), "Canon EF");
    assert!(DATABASE.find_mount("sonyRX100III").is_none());
    assert!(DATABASE.find_mount("").is_none());
}

#[test]
fn a_search_reads_an_empty_name_as_none() {
    let canon = DATABASE.find_cameras_ext(Some("Canon"), Some("EOS 40D"), Search::DEFAULT);
    let camera = canon[0].entry;
    assert_eq!(name(camera.model.as_ref()), "Canon EOS 40D");
    let none = DATABASE.find_lenses(Some(camera), None, None, Search::DEFAULT);
    let empty = DATABASE.find_lenses(Some(camera), Some(""), Some(""), Search::DEFAULT);
    assert!(!none.is_empty());
    assert_eq!(none, empty);
}
