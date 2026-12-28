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

use super::*;

/// The repository's `data/`.
fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data")
}

/// A copy of the database's listed files in a folder of the test's own.
fn copy() -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    for (file, _) in FILES {
        std::fs::copy(data().join(FOLDER).join(file), copy.path().join(file)).unwrap();
    }
    copy
}

/// `data/README.md`'s rows for `lensfun/`: each file's name, bytes and SHA-256.
fn readme_rows() -> (String, Vec<(String, u64, String)>) {
    let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/README.md");
    let readme = std::fs::read_to_string(readme).unwrap();
    let section = readme
        .split("## lensfun's database")
        .nth(1)
        .expect("data/README.md's section on lensfun's database")
        .to_owned();
    let rows = section
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let [file, bytes, sha256] = cells[..] else {
                return None;
            };
            let file = file.strip_prefix('`')?.strip_suffix('`')?;
            Some((file.to_owned(), bytes.parse().ok()?, sha256.to_owned()))
        })
        .collect();
    (section, rows)
}

#[test]
fn the_build_lists_the_database_s_56_xml_files_in_name_order() {
    assert_eq!(FILES.len(), 56);
    assert!(FILES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert!(FILES.iter().all(|(file, _)| file.ends_with(".xml")));
}

#[test]
fn the_build_s_hashes_are_the_files_and_data_readme_s() {
    let folder = data().join(FOLDER);
    for (file, expected) in FILES {
        let bytes = std::fs::read(folder.join(file)).unwrap();
        assert_eq!(sha256(&bytes), *expected, "{file}");
    }
    let (section, rows) = readme_rows();
    // Every row is its file, by size and SHA-256, and every file of the folder but the
    // legal code and a file a file manager hides there (`.DS_Store`) has its row.
    let mut on_disk: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|file| file != "COPYING" && !file.starts_with('.'))
        .collect();
    on_disk.sort();
    let named: Vec<&str> = rows.iter().map(|(file, ..)| file.as_str()).collect();
    assert_eq!(named, on_disk);
    for (file, size, expected) in &rows {
        let bytes = std::fs::read(folder.join(file)).unwrap();
        assert_eq!(bytes.len() as u64, *size, "{file}");
        assert_eq!(sha256(&bytes), *expected, "{file}");
    }
    // The build's table is the README's XML rows.
    let xml: Vec<(&str, &str)> = rows
        .iter()
        .filter(|(file, ..)| file.ends_with(".xml"))
        .map(|(file, _, sha256)| (file.as_str(), sha256.as_str()))
        .collect();
    assert_eq!(xml, FILES);
    // The paragraph's totals: the XML files' bytes and their SHA-256 over them
    // concatenated in name order, and the legal code's.
    let mut all = Vec::new();
    for (file, _) in FILES {
        all.extend(std::fs::read(folder.join(file)).unwrap());
    }
    assert!(section.contains(&format!("together are {} bytes", group(all.len()))));
    assert!(section.contains(&sha256(&all)), "the concatenated SHA-256");
    let copying = std::fs::read(folder.join("COPYING")).unwrap();
    assert!(section.contains(&format!(
        "is {} bytes, SHA-256 {}",
        group(copying.len()),
        sha256(&copying)
    )));
}

/// `n` with a comma between each group of three digits, as the README writes it.
fn group(n: usize) -> String {
    let digits = n.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[test]
fn the_database_is_read_once_from_the_repository_s_data_and_shared() {
    let first = database().unwrap();
    assert_eq!(first.mounts().len(), 52);
    assert_eq!(first.cameras().len(), 1_062);
    assert_eq!(first.lenses().len(), 1_582);
    assert!(std::ptr::eq(first, database().unwrap()), "parsed once");
}

#[test]
fn a_missing_file_makes_the_database_unavailable_naming_it() {
    let copy = copy();
    std::fs::remove_file(copy.path().join("slr-canon.xml")).unwrap();
    let error = read(copy.path(), FILES).unwrap_err();
    assert!(matches!(error, Unavailable::Missing { .. }), "{error:?}");
    assert_eq!(error.file(), Some("slr-canon.xml"));
    assert!(error.to_string().contains("slr-canon.xml"), "{error}");
}

#[test]
fn a_changed_file_makes_the_database_unavailable_naming_it() {
    let copy = copy();
    // A file cut short by one byte, which the reader alone would take.
    let file = copy.path().join("mil-sony.xml");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.pop();
    std::fs::write(&file, bytes).unwrap();
    let error = read(copy.path(), FILES).unwrap_err();
    assert!(matches!(error, Unavailable::Changed { .. }), "{error:?}");
    assert_eq!(error.file(), Some("mil-sony.xml"));
    let message = error.to_string();
    assert!(
        message.contains("mil-sony.xml") && message.contains("has changed"),
        "{message}"
    );
}

#[test]
fn a_file_the_build_does_not_list_is_never_read() {
    let folder = tempfile::tempdir().unwrap();
    let listed = br#"<lensdatabase version="1"><mount><name>M</name></mount></lensdatabase>"#;
    std::fs::write(folder.path().join("listed.xml"), listed).unwrap();
    // Refused by the reader, were it read.
    std::fs::write(
        folder.path().join("unlisted.xml"),
        b"<lensdatabase version=\"9\">",
    )
    .unwrap();
    let hash: &'static str = Box::leak(sha256(listed).into_boxed_str());
    let database = read(folder.path(), &[("listed.xml", hash)]).unwrap();
    assert_eq!(database.mounts().len(), 1);
}
