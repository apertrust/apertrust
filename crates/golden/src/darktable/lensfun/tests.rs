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

/// A temporary folder of its own for a test, removed first.
fn folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("apertrust-golden-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// darktable's database must be the build's file for file: an XML file more or fewer,
/// one byte changed or another `timestamp.txt` each refuses it, naming the file; a file
/// that is not XML, which lensfun never reads, does not.
#[test]
fn darktable_s_lensfun_database_must_be_the_build_s_file_for_file() {
    let ours = folder("lensfun-ours");
    let write = |folder: &Path, name: &str, text: &str| {
        std::fs::write(folder.join(name), text).unwrap();
    };
    for (name, text) in [
        ("a.xml", "<a/>"),
        ("b.xml", "<b/>"),
        ("timestamp.txt", "17"),
    ] {
        write(&ours, name, text);
    }
    let names = ["a.xml", "b.xml"];
    let package = |edit: &dyn Fn(&Path)| {
        let package = folder("lensfun-package");
        for name in ["a.xml", "b.xml", "timestamp.txt"] {
            std::fs::copy(ours.join(name), package.join(name)).unwrap();
        }
        edit(&package);
        same_lensfun_database(&package, &ours, names)
    };
    package(&|_| {}).unwrap();
    package(&|folder| write(folder, "README", "not read")).unwrap();
    for (edit, file) in [
        (
            &(|folder: &Path| write(folder, "c.xml", "<c/>")) as &dyn Fn(&Path),
            "c.xml",
        ),
        (
            &|folder: &Path| std::fs::remove_file(folder.join("b.xml")).unwrap(),
            "b.xml",
        ),
        (&|folder: &Path| write(folder, "a.xml", "<A/>"), "a.xml"),
        (
            &|folder: &Path| write(folder, "timestamp.txt", "18"),
            "timestamp.txt",
        ),
    ] {
        let error = package(edit).unwrap_err().to_string();
        assert!(error.contains(file), "{error}");
    }
    // The build's own list: every file it reads, against the repository's copy.
    let data = apertrust_base::folders::resources()
        .unwrap()
        .join("lensfun");
    let all = apertrust_operations::lens::lensfun::FILES
        .iter()
        .map(|&(name, _)| name);
    same_lensfun_database(&data, &data, all).unwrap();
}

/// The package's database is found beside darktable-cli in a macOS app and in an
/// AppImage's or an installer's tree, and its absence names where it was looked for.
#[test]
fn the_lensfun_database_is_found_in_darktable_s_package() {
    let root = folder("lensfun-packages");
    let app = root.join("darktable.app/Contents");
    let linux = root.join("usr");
    for (program, database) in [
        (
            app.join("MacOS"),
            app.join("Resources/share/lensfun/version_1"),
        ),
        (linux.join("bin"), linux.join("share/lensfun/version_1")),
    ] {
        std::fs::create_dir_all(&database).unwrap();
        let cli = program.join("darktable-cli");
        assert_eq!(lensfun_folder(&cli).unwrap(), database);
    }
    let none = root.join("bare/bin/darktable-cli");
    let error = lensfun_folder(&none).unwrap_err().to_string();
    assert!(error.contains("bare"), "{error}");
}

/// `unsandboxed_lensfun` passes a folder that does not exist and, for one that does,
/// fails naming it.
#[test]
fn unsandboxed_lensfun_refuses_a_folder_that_exists() {
    let there = folder("lensfun-system");
    let gone = there.join("missing");
    unsandboxed_lensfun([gone.as_path()]).unwrap();
    let error = unsandboxed_lensfun([gone.as_path(), there.as_path()])
        .unwrap_err()
        .to_string();
    assert!(error.contains(&there.display().to_string()), "{error}");
}

/// The sandbox profile starts by allowing everything and denies reading, by name, each
/// of `LENSFUN_FOLDERS`.
#[test]
fn the_sandbox_profile_names_each_lensfun_folder() {
    let profile = lensfun_sandbox();
    assert!(profile.starts_with("(version 1) (allow default) (deny file-read*"));
    for folder in LENSFUN_FOLDERS {
        assert!(
            profile.contains(&format!("(subpath \"{folder}\")")),
            "{folder}"
        );
    }
}
