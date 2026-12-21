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
//! ([`read_capture_exif_from`]), and the embedded picture read from them and the parts the
//! metadata places it in ([`read_preview_from`]), to the whole file's over every
//! raw.pixls.us sample, and counts the bytes each reads.
//!
//! Needs the raw corpus (`tools/fetch-raw-corpus.sh`):
//! `cargo test --release -p apertrust-raw -- --ignored`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use apertrust_raw::{
    EXIF_PREFIX, Error, Exif, Preview, read_capture_exif_from, read_exif, read_preview,
    read_preview_from,
};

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

impl<R: Seek> Seek for Counting<R> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// The raw at `path` counted as `read` reads it, `read`'s answer and the bytes it read.
fn counted_by<T>(path: &Path, read: impl FnOnce(&mut Counting<File>, u64) -> T) -> (T, usize) {
    let file = File::open(path).unwrap();
    let len = file.metadata().unwrap().len();
    let mut reader = Counting {
        inner: file,
        read: 0,
    };
    let answer = read(&mut reader, len);
    (answer, reader.read)
}

/// The EXIF of the raw at `path` as [`read_capture_exif_from`] reads it, and the bytes it
/// read.
fn counted(path: &Path) -> (Result<Exif, Error>, usize) {
    counted_by(path, |reader, len| {
        read_capture_exif_from(reader, len, path)
    })
}

/// The embedded picture of the raw at `path` at most `longest` on its longer side, as
/// [`read_preview_from`] reads it, and the bytes it read.
fn counted_preview(path: &Path, longest: u32) -> (Result<Option<Preview>, Error>, usize) {
    counted_by(path, |reader, len| {
        read_preview_from(reader, len, path, longest)
    })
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

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn a_raf_s_header_tells_how_much_its_capture_time_reads() {
    let mut checked = 0;
    for (name, path) in corpus() {
        if !name.to_lowercase().ends_with(".raf") {
            continue;
        }
        let file = std::fs::read(&path).unwrap();
        // The metadata block's offset and length, as the header places them.
        let word = |at: usize| u64::from(u32::from_be_bytes(file[at..at + 4].try_into().unwrap()));
        let end = (word(92) + word(96)) as usize;
        let (exif, read) = counted(&path);
        let taken = exif.unwrap().taken;
        assert!(taken.is_some(), "{name}: no capture time");
        assert_eq!(taken, read_exif(&file).unwrap().taken, "{name}");
        // Past the start: read on to the metadata's end at once, never the start first;
        // else only the start.
        let wanted = end.max(EXIF_PREFIX);
        assert_eq!(read, wanted, "{name}");
        checked += 1;
    }
    assert!(checked >= 5, "{checked} RAFs");
}

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn the_parts_read_give_the_whole_file_s_picture() {
    let mut failed = Vec::new();
    let mut whole = Vec::new();
    // The Browser's Medium cell, and a size a DNG's thumbnail is too small for.
    for longest in [256, 2048] {
        for (name, path) in corpus() {
            let (bounded, read) = counted_preview(&path, longest);
            let file = std::fs::read(&path).unwrap();
            let wanted = read_preview(&file, longest);
            match (&bounded, &wanted) {
                (Ok(bounded), Ok(wanted)) if bounded == wanted => {}
                (Err(_), Err(_)) => {}
                _ => failed.push(format!(
                    "{name} at {longest}:\n  parts {bounded:?}\n  whole {wanted:?}"
                )),
            }
            if read >= file.len() {
                whole.push(format!("{name} at {longest}: {read} bytes"));
            } else {
                println!("{name} at {longest}: {read} of {} bytes", file.len());
            }
        }
    }
    println!(
        "{} reads took the whole file:\n{}",
        whole.len(),
        whole.join("\n")
    );
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
#[ignore = "needs the raw corpus: tools/fetch-raw-corpus.sh"]
fn a_tiff_based_raw_s_picture_reads_less_than_the_file() {
    let tiff_based = ["nef", "cr2", "dng"];
    let mut bounded = Vec::new();
    for (name, path) in corpus() {
        let extension = path.extension().unwrap().to_string_lossy().to_lowercase();
        if !tiff_based.contains(&extension.as_str()) {
            continue;
        }
        let (picture, read) = counted_preview(&path, 256);
        assert!(picture.is_ok_and(|p| p.is_some()), "{name}: no picture");
        let len = std::fs::metadata(&path).unwrap().len() as usize;
        // A DNG whose thumbnail is uncompressed is read whole.
        if read >= len {
            assert_eq!(extension, "dng", "{name}: read whole, {read} bytes");
            continue;
        }
        // 8 MiB, written out: the 2 MiB start and the picture, a camera's full-size JPEG,
        // of which the Z 9's reads most past the start, 5.5 MiB; these raws are 6 to 87 MB.
        assert!(read <= 8 << 20, "{name}: read {read} bytes");
        bounded.push(extension);
    }
    // At least a NEF, a CR2 and a DNG.
    for extension in tiff_based {
        assert!(
            bounded.iter().any(|e| e == extension),
            "no {extension} read in part"
        );
    }
}
