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

//! What the tests over the shipped database share: its files, read as the development-only
//! helper `tools/lensfun-dump/` reads them, and the fixtures' text as the helper writes it.
//! Each test binary uses part of it.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::LazyLock;

use apertrust_lensfun::Database;

/// Each XML file of `data/lensfun/`, by name, in name order, with its bytes: the order the
/// helper reads them in.
pub fn files() -> Vec<(String, Vec<u8>)> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/lensfun");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".xml"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| (name.clone(), std::fs::read(folder.join(&name)).unwrap()))
        .collect()
}

/// The database `files` make, read in their order.
pub fn read(files: &[(String, Vec<u8>)]) -> Database {
    Database::from_files(
        files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice())),
    )
    .unwrap()
}

/// The shipped database, read once.
pub static DATABASE: LazyLock<Database> = LazyLock::new(|| read(&files()));

/// The shipped database with `tests/fixtures/synthetic.xml` read after it, as the helper's
/// `interpolate` and `modifier` read them: lenses of no real maker for what the database
/// lacks.
pub static WITH_SYNTHETIC: LazyLock<Database> = LazyLock::new(|| {
    let mut files = files();
    files.push((
        "synthetic.xml".to_owned(),
        include_bytes!("../fixtures/synthetic.xml").to_vec(),
    ));
    read(&files)
});

/// A fixture's field as the helper escapes it: `\\`, `\t`, `\n` and `\xHH`.
pub fn unescape(field: &str) -> String {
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

/// A number as the helper writes it, `%.9g` or `%.17g`, NaN as `nan` and the infinities as
/// `inf` and `-inf`.
pub fn number(field: &str) -> f64 {
    match field {
        "nan" => f64::NAN,
        _ => field
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {field}")),
    }
}

/// A float as the helper writes it, `%.9g`, which reads back as the same float.
pub fn float(field: &str) -> f32 {
    number(field) as f32
}

/// A fixture's lines, its comments left out, each split at its tabs.
pub fn lines(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
}
