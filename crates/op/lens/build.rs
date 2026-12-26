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

//! Writes the table of lensfun's database the binary holds, `OUT_DIR/lensfun_files.rs`,
//! which `src/lensfun.rs` includes: each XML file of the repository's `data/lensfun/` by
//! name, in name order, with its SHA-256, and none of their contents (decision 165;
//! `docs/ports/lens-lensfun.md`, Held to the build). A change to the folder reruns it.

use std::fmt::Write as _;
use std::path::Path;

use sha2::{Digest, Sha256};

fn main() {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let folder = Path::new(&manifest).join("../../../data/lensfun");
    println!("cargo:rerun-if-changed={}", folder.display());
    let entries = std::fs::read_dir(&folder)
        .unwrap_or_else(|e| panic!("cannot read lensfun's database {}: {e}", folder.display()));
    let mut names: Vec<String> = entries
        .map(|entry| {
            let entry = entry.expect("an entry of data/lensfun");
            entry
                .file_name()
                .into_string()
                .expect("a file name in UTF-8")
        })
        .filter(|name| name.ends_with(".xml"))
        .collect();
    names.sort();
    let mut table = String::from(
        "/// Each file of lensfun's database the binary reads, by name in name order, with its\n\
         /// SHA-256 in lower-case hex, written by `build.rs` from `data/lensfun/`.\n\
         pub const FILES: &[(&str, &str)] = &[\n",
    );
    for name in &names {
        let bytes = std::fs::read(folder.join(name))
            .unwrap_or_else(|e| panic!("cannot read data/lensfun/{name}: {e}"));
        let mut hex = String::with_capacity(64);
        for byte in Sha256::digest(&bytes) {
            write!(hex, "{byte:02x}").expect("a write to a String");
        }
        writeln!(table, "    ({name:?}, {hex:?}),").expect("a write to a String");
    }
    table.push_str("];\n");
    let out = std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(Path::new(&out).join("lensfun_files.rs"), table)
        .expect("the table written to OUT_DIR");
}
