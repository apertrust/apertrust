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
use crate::darktable::DarktableCli;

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
/// AppImage's or an installer's tree, and its absence names where it was looked for and
/// the variable that names it.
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
        assert_eq!(lensfun_folder(&cli, None, None).unwrap(), database);
    }
    let none = root.join("bare/bin/darktable-cli");
    let error = lensfun_folder(&none, None, None).unwrap_err().to_string();
    assert!(error.contains("bare"), "{error}");
    assert!(error.contains(LENSFUN_VARIABLE), "{error}");
    assert!(error.contains("APPDIR is not set"), "{error}");
}

/// The database is looked for in a fixed order: the variable's folder, then beside the
/// program, then `APPDIR`'s AppImage tree, then nowhere. A folder that the variable names
/// and is not there is refused, naming the variable, and not passed over for the next.
#[test]
fn the_lensfun_database_lookup_goes_variable_beside_appdir_none() {
    /// What `DARKTABLE_NEXT_LENSFUN` is in a row.
    #[derive(Clone, Copy)]
    enum Variable {
        Unset,
        /// Names the folder of the table's "variable" place.
        Named,
        /// Names a folder that is not there.
        Missing,
    }
    use Variable::{Missing, Named, Unset};
    // Per row: the places that hold a database ("variable", "beside" the program and
    // "appdir"), the variable, whether APPDIR is set, and the place the lookup finds, or
    // None for a refusal.
    let table: [(&[&str], Variable, bool, Option<&str>); 9] = [
        (
            &["variable", "beside", "appdir"],
            Named,
            true,
            Some("variable"),
        ),
        (&["beside", "appdir"], Unset, true, Some("beside")),
        (&["appdir"], Unset, true, Some("appdir")),
        (&["appdir"], Unset, false, None),
        (&["beside"], Unset, false, Some("beside")),
        (&[], Unset, true, None),
        (&[], Unset, false, None),
        (&["beside", "appdir"], Missing, true, None),
        (&["variable"], Named, false, Some("variable")),
    ];
    for (row, (present, variable, appdir, found)) in table.into_iter().enumerate() {
        let root = folder(&format!("lensfun-order-{row}"));
        let database = |place: &str| match place {
            "variable" => root.join("named/version_1"),
            "beside" => root.join("package/usr/share/lensfun/version_1"),
            "appdir" => root.join("mounted/usr/share/lensfun/version_1"),
            other => unreachable!("{other}"),
        };
        for place in present {
            std::fs::create_dir_all(database(place)).unwrap();
        }
        let named = match variable {
            Unset => None,
            Named => Some(database("variable")),
            Missing => Some(root.join("missing")),
        };
        let cli = root.join("package/usr/bin/darktable-cli");
        let result = lensfun_folder(
            &cli,
            named.as_deref(),
            appdir.then(|| root.join("mounted")).as_deref(),
        );
        match found {
            Some(place) => assert_eq!(result.unwrap(), database(place), "row {row}"),
            None => {
                let error = result.unwrap_err().to_string();
                assert!(error.contains(LENSFUN_VARIABLE), "row {row}: {error}");
            }
        }
    }
}

/// The folders compiled into the bundled lensfun cover each platform's package: macOS's
/// Homebrew, a Linux distribution's and the Windows package's MSYS2 prefix.
#[test]
fn the_lensfun_folders_cover_each_platform() {
    for folder in [
        "/opt/homebrew/Cellar/lensfun",
        "/usr/share/lensfun",
        "C:/msys64/ucrt64/share/lensfun",
    ] {
        assert!(LENSFUN_FOLDERS.contains(&folder), "{folder}");
    }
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

/// The next release's package holds the database Apertrust's build reads, and the
/// sandbox is what keeps Homebrew's lensfun 0.3.4 database out: a lens Homebrew's copy
/// of February 2022 holds and darktable 5.8.0's does not, the Carl Zeiss Distagon T*
/// 2,8/21 ZE, corrects the 40D's chart without the sandbox, and with it is not found,
/// so lens copies its input, as with lens off. Needs `DARKTABLE_NEXT_CLI`,
/// `APERTRUST_TEST_IMAGES` and Homebrew's lensfun with its database, on macOS.
#[test]
#[ignore = "needs DARKTABLE_NEXT_CLI, APERTRUST_TEST_IMAGES and Homebrew's lensfun on macOS"]
fn the_sandbox_keeps_homebrew_s_lensfun_database_out() {
    let pinned = DarktableCli::locate_next()
        .unwrap()
        .pinning_lensfun()
        .unwrap();
    assert!(pinned.lensfun_sandbox, "no {SANDBOX_EXEC}");
    let homebrew = Path::new(LENSFUN_FOLDERS[0]);
    assert!(homebrew.is_dir(), "no {}", homebrew.display());
    let unsandboxed = DarktableCli {
        lensfun_sandbox: false,
        ..pinned.clone()
    };
    let case = crate::cases::find("lensfun-tca-override").unwrap();
    let mut xmp = case.xmp.to_owned();
    for operation in case.disable {
        xmp = crate::xmp::disable_operation(&xmp, operation).unwrap();
    }
    let mut bytes = crate::xmp::module_params(&xmp, "lens").unwrap().bytes;
    let lens = b"Carl Zeiss Distagon T* 2,8/21 ZE";
    // Version 10's lens name, after nine words and the camera's 128 bytes.
    let at = 9 * 4 + 128;
    bytes[at..at + 128].fill(0);
    bytes[at..at + lens.len()].copy_from_slice(lens);
    let on = crate::xmp::set_params(&xmp, "lens", &bytes).unwrap();
    let off = crate::xmp::disable_operation(&on, "lens").unwrap();
    let images = crate::render::images_dir().unwrap();
    let image = crate::render::image_file(&images, case.image).unwrap();
    let work = folder("lensfun-sandbox");
    let render = |cli: &DarktableCli, xmp: &str, name: &str| {
        let sidecar = work.join(format!("{name}.xmp"));
        std::fs::write(&sidecar, xmp).unwrap();
        let output = work.join(format!("{name}.pfm"));
        let config = work.join(format!("config-{name}"));
        cli.render(&image, &sidecar, &output, &config, "LIN_REC2020", &[], None)
            .unwrap();
        crate::pfm::Image::read(&output).unwrap()
    };
    let copied = render(&pinned, &off, "off");
    let found = render(&pinned, &on, "pinned");
    let homebrew = render(&unsandboxed, &on, "unsandboxed");
    assert!(
        found.pixels == copied.pixels,
        "the pinned render found the lens"
    );
    assert!(
        homebrew.pixels != copied.pixels,
        "Homebrew's database was not read"
    );
}
