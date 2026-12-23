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

use std::ffi::OsStr;

use super::*;

const EXE: &str = r"C:\Users\Me\AppData\Local\Programs\Apertrust\apertrust.exe";

/// The installer is downloaded into a staging folder of its own in the temporary folder,
/// named for the app, so Apertrust's and Apertrust Nightly's never meet.
#[test]
fn the_installer_downloads_into_a_staging_folder_of_its_own() {
    let setup = Setup::of(EXE.into(), Path::new(r"C:\Temp"));
    let staging = Path::new(r"C:\Temp").join(format!("{} update", crate::window::APP_NAME));
    assert_eq!(setup.staging(), staging);
    assert_eq!(setup.package(), staging.join("setup.exe"));
    assert_eq!(setup.app(), Path::new(EXE));
}

/// Only a folder this user can write is updated: elsewhere, as a per-machine install's, the
/// download page.
#[test]
fn an_install_this_user_cannot_write_gets_the_download_page() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(writable(&root.path().join("apertrust.exe")), Ok(()));
    let left = std::fs::read_dir(root.path()).unwrap().count();
    assert_eq!(left, 0, "the trial file removed");
    let gone = root.path().join("gone").join("apertrust.exe");
    assert_eq!(writable(&gone), Err(Blocked::NotWritable));
}

/// The helper is Windows PowerShell from the system's folder, its script the fixed one,
/// every value it takes in its environment: the process to wait for, the installer and its
/// arguments, the folder the app runs from last, and, for a restart alone, the app.
#[test]
fn the_helper_takes_every_value_from_its_environment_never_its_script() {
    let setup = Setup::of(EXE.into(), Path::new(r"C:\Temp"));
    let Updated { opens, finishes } = launchers(4242, &setup);
    for (launcher, app) in [(&opens, OsStr::new(EXE)), (&finishes, OsStr::new(""))] {
        assert!(
            launcher.program.ends_with(POWERSHELL),
            "{:?}",
            launcher.program
        );
        let [.., flag, script] = &launcher.first[..] else {
            panic!("{:?}", launcher.first);
        };
        assert_eq!(flag, "-EncodedCommand");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(script.to_str().unwrap())
            .unwrap();
        let units: Vec<u16> = bytes
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), SCRIPT);
        let environment = launcher.environment.as_ref().expect("its environment");
        let value = |name| {
            let found = environment.values.iter().find(|(named, _)| *named == name);
            found.map(|(_, value)| value.as_os_str())
        };
        assert_eq!(value(PID), Some(OsStr::new("4242")));
        assert_eq!(value(INSTALLER), Some(setup.package().as_os_str()));
        // The folder the app runs from, last: on Windows `C:\Users\Me\...\Apertrust`.
        let folder = Path::new(EXE).parent().unwrap().display();
        let arguments = format!("/P /NS /D={folder}");
        assert_eq!(value(INSTALLER_ARGUMENTS), Some(OsStr::new(&arguments)));
        assert_eq!(value(APP), Some(app));
        assert_eq!(environment.arguments, ARGUMENTS);
    }
    for name in [PID, INSTALLER, INSTALLER_ARGUMENTS, APP, ARGUMENTS] {
        assert!(SCRIPT.contains(&format!("$env:{name}")), "{name}");
    }
}
