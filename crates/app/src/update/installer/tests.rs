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

/// The helper run for real: it waits for the app to end, runs the installer and waits for
/// it, deletes the staging folder and only then starts the app, with the restart's command
/// line and none of its own variables; the one for a plain Quit runs the installer and
/// starts nothing.
#[cfg(windows)]
#[test]
fn the_helper_waits_for_the_app_then_runs_the_installer_and_starts_the_app() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use crate::restart::{self, Relaunch};

    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    for restarts in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let (started, installed) = (root.path().join("started"), root.path().join("installed"));
        // The app: a batch file that writes one of the helper's variables, empty where it is
        // cleared, its command line, and a line where the installer had not ended, then
        // moves the file into place whole.
        let app = root.path().join("app.cmd");
        let said = format!(
            "@echo [%APERTRUST_UPDATE_PID%] %*> \"{0}.part\"\r\n\
             @if not exist \"{1}\" echo early>> \"{0}.part\"\r\n\
             @move /y \"{0}.part\" \"{0}\" >nul\r\n",
            started.display(),
            installed.display()
        );
        std::fs::write(&app, said).unwrap();
        let setup = Setup::of(app.clone(), root.path());
        std::fs::create_dir_all(setup.staging()).unwrap();
        // An installer that takes a moment, then leaves its mark: `cmd`, given that to do in
        // place of the real installer's arguments.
        std::fs::copy(system.join(r"System32\cmd.exe"), setup.package()).unwrap();
        let installs = format!(
            "/d /c ping -n 2 127.0.0.1 >nul & echo ran> \"{}\"",
            installed.display()
        );

        let mut running = Command::new(system.join(r"System32\PING.EXE"))
            .args(["-n", "3", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let helpers = launchers(running.id(), &setup);
        let mut launcher = if restarts {
            helpers.opens
        } else {
            helpers.finishes
        };
        let environment = launcher.environment.as_mut().unwrap();
        for (name, value) in &mut environment.values {
            if *name == INSTALLER_ARGUMENTS {
                *value = installs.clone().into();
            }
        }
        let arguments: Vec<OsString> = vec![
            "--user-data-dir".into(),
            root.path().join("My data").into(),
            "--reopen-last".into(),
        ];
        let line = restart::command_line(&arguments);
        let relaunch = Relaunch {
            launcher,
            arguments,
        };
        let mut helper = restart::command(&relaunch).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            !installed.exists(),
            "{restarts}: nothing installed while the app runs"
        );
        assert!(
            !started.exists(),
            "{restarts}: nothing started while the app runs"
        );

        running.wait().unwrap();
        assert!(helper.wait().unwrap().success(), "{restarts}");
        assert!(installed.exists(), "{restarts}: the installer run");
        assert!(
            !setup.staging().exists(),
            "{restarts}: the staging folder deleted"
        );
        if restarts {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !started.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
            let said = std::fs::read_to_string(&started).unwrap();
            assert_eq!(said.trim_end(), format!("[] {}", line.to_str().unwrap()));
        } else {
            std::thread::sleep(Duration::from_millis(500));
            assert!(!started.exists(), "nothing started");
        }
    }
}
