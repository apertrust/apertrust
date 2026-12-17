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

//! Holds the EXIF a capture time is read from, a raw's first [`EXIF_PREFIX`] bytes
//! ([`read_capture_exif_from`]), to the whole file's over every raw.pixls.us sample, and
//! counts the bytes it reads.
//!
//! Needs the raw corpus (`tools/fetch-raw-corpus.sh`):
//! `cargo test --release -p apertrust-raw -- --ignored`.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use apertrust_raw::{EXIF_PREFIX, Error, Exif, read_capture_exif_from, read_exif};

const LIST: &str = include_str!("corpus/files.sha256");

fn corpus_dir() -> PathBuf {
    std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    )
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

/// A reader that counts the bytes it gives.
struct Counting<R> {
    inner: R,
    read: usize,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read += n;
        Ok(n)
    }
}

/// The EXIF of the raw at `path` as [`read_capture_exif_from`] reads it, and the bytes it
/// read.
fn counted(path: &Path) -> (Result<Exif, Error>, usize) {
    let file = File::open(path).unwrap();
    let len = file.metadata().unwrap().len();
    let mut reader = Counting {
        inner: file,
        read: 0,
    };
    let exif = read_capture_exif_from(&mut reader, len, path);
    (exif, reader.read)
}

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn the_prefix_gives_the_whole_file_s_exif() {
    let mut failed = Vec::new();
    let mut whole = Vec::new();
    for (name, path) in corpus() {
        let (bounded, read) = counted(&path);
        let file = std::fs::read(&path).unwrap();
        let wanted = read_exif(&file);
        match (&bounded, &wanted) {
            (Ok(bounded), Ok(wanted)) if bounded == wanted => {}
            (Err(_), Err(_)) => {}
            _ => failed.push(format!("{name}:\n  prefix {bounded:?}\n  whole {wanted:?}")),
        }
        if read > EXIF_PREFIX {
            whole.push(format!(
                "{name}: {read} bytes{}",
                if wanted.is_err() { ", no EXIF" } else { "" }
            ));
        }
    }
    println!(
        "{} raws needed more than the prefix, {EXIF_PREFIX} bytes:\n{}",
        whole.len(),
        whole.join("\n")
    );
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn a_tiff_based_raw_reads_no_more_than_the_prefix() {
    let tiff_based = ["nef", "cr2", "dng"];
    let mut checked = 0;
    for (name, path) in corpus() {
        let extension = path.extension().unwrap().to_string_lossy().to_lowercase();
        if !tiff_based.contains(&extension.as_str()) {
            continue;
        }
        let (exif, read) = counted(&path);
        assert!(
            exif.is_ok_and(|exif| exif.taken.is_some()),
            "{name}: no capture time"
        );
        let len = std::fs::metadata(&path).unwrap().len() as usize;
        assert!(read < len, "{name}: read whole, {read} bytes");
        // 2 MiB, written out, so a larger prefix fails here.
        assert!(read <= 2 << 20, "{name}: read {read} bytes");
        checked += 1;
    }
    // The corpus's NEFs, CR2s and DNGs.
    assert!(checked >= 3, "{checked} TIFF-based raws");
}
