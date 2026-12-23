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

//! The Windows installer's updates (decision 149; `docs/packaging.md`, The Windows
//! installer's updates): the install updated by the installer a verified version list
//! names, `<package>-<version>-windows-<arch>-setup.exe`, run once the app has quit.
//!
//! - **Whether the install can be updated** is decided before anything is downloaded
//!   ([`here`]): this user must be able to write the folder the executable is in, as a
//!   per-user install's in `%LOCALAPPDATA%\Programs`. A per-machine install, as one in
//!   Program Files, needs an administrator's rights the installer cannot ask for quietly, so
//!   it gets the download page ([`Blocked::NotWritable`]).
//! - **The download** goes into the staging folder `<temp>\<app name> update` ([`Setup`]).
//! - **The install** is the helper's ([`launchers`]), the restart's last step once everything
//!   is saved: Windows PowerShell waits for this process to end, runs the installer passive
//!   (`/P`: its progress shown, nothing asked, this install's running MCP server and CLI
//!   stopped as every update stops them) with no shortcut made again (`/NS`), into the folder
//!   the app runs from (`/D=`), deletes the staging folder, and, for a restart, starts the
//!   app with the restart's arguments; for a plain Quit, its restart declined, it starts
//!   nothing. Its script is fixed text: every value it takes, paths and arguments among them,
//!   comes from its environment, so none is ever read as code.
//! - **What a helper that never ran left** is removed at the next start ([`clean`]).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use base64::Engine as _;

use super::install::{self, Blocked};
use crate::restart::{Environment, Launcher, Updated};

/// The installer's name in the staging folder.
const SETUP: &str = "setup.exe";

/// Windows PowerShell, under the system's folder, never one found on `PATH`.
const POWERSHELL: &str = r"System32\WindowsPowerShell\v1.0\powershell.exe";

/// The environment variables the helper's script reads.
const PID: &str = "APERTRUST_UPDATE_PID";
const INSTALLER: &str = "APERTRUST_UPDATE_SETUP";
pub(crate) const INSTALLER_ARGUMENTS: &str = "APERTRUST_UPDATE_SETUP_ARGUMENTS";
const APP: &str = "APERTRUST_UPDATE_APP";
const ARGUMENTS: &str = "APERTRUST_UPDATE_ARGUMENTS";

/// The installer's arguments: passive, its progress shown and nothing asked, and no
/// shortcut made again; the folder it installs into follows ([`Setup::arguments`]).
const PASSIVE: &str = "/P /NS";

/// The helper's script: it waits for the process `APERTRUST_UPDATE_PID`, runs the
/// installer `APERTRUST_UPDATE_SETUP` with the command line
/// `APERTRUST_UPDATE_SETUP_ARGUMENTS` and waits for it, deletes its folder, then, where
/// `APERTRUST_UPDATE_APP` names it, starts the app with the command line
/// `APERTRUST_UPDATE_ARGUMENTS`, its own variables cleared first. The app is started
/// whether the installer succeeded or not, so the person is never left with nothing open.
const SCRIPT: &str = r"$ErrorActionPreference = 'SilentlyContinue'
$app = Get-Process -Id $env:APERTRUST_UPDATE_PID
if ($app) { $app.WaitForExit() }
$setup = $env:APERTRUST_UPDATE_SETUP
$run = New-Object System.Diagnostics.ProcessStartInfo
$run.FileName = $setup
$run.Arguments = [string]$env:APERTRUST_UPDATE_SETUP_ARGUMENTS
$run.UseShellExecute = $false
$installer = [System.Diagnostics.Process]::Start($run)
if ($installer) { $installer.WaitForExit() }
Remove-Item -LiteralPath (Split-Path -Parent $setup) -Recurse -Force
$exe = $env:APERTRUST_UPDATE_APP
$arguments = $env:APERTRUST_UPDATE_ARGUMENTS
Remove-Item -Path Env:APERTRUST_UPDATE_*
if ($exe) {
  $run = New-Object System.Diagnostics.ProcessStartInfo
  $run.FileName = $exe
  $run.Arguments = [string]$arguments
  $run.UseShellExecute = $false
  [void][System.Diagnostics.Process]::Start($run)
}
";

/// The Windows installer's install: the app's executable, and the staging folder an update
/// downloads its installer into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    app: PathBuf,
    staging: PathBuf,
}

impl Setup {
    /// The install whose executable is `app`, its staging folder in `temp`.
    pub fn of(app: PathBuf, temp: &Path) -> Setup {
        let staging = temp.join(format!("{} update", crate::window::APP_NAME));
        Setup { app, staging }
    }

    /// The app's executable, which the restart starts once the installer has run.
    pub fn app(&self) -> &Path {
        &self.app
    }

    /// The staging folder, which holds the download alone.
    pub fn staging(&self) -> &Path {
        &self.staging
    }

    /// Where the installer is downloaded to, in the staging folder.
    pub fn package(&self) -> PathBuf {
        self.staging.join(SETUP)
    }

    /// The installer's command line: passive, and `/D=` the folder the app runs from, last
    /// and unquoted as NSIS reads it, so it updates this install, never the one its registry
    /// names.
    fn arguments(&self) -> OsString {
        let mut arguments = OsString::from(PASSIVE);
        if let Some(folder) = self.app.parent() {
            arguments.push(" /D=");
            arguments.push(folder);
        }
        arguments
    }
}

/// The running install, where this user can update it. Blocking: the check's thread's.
pub fn here() -> Result<Setup, Blocked> {
    let app = std::env::current_exe().map_err(|_| Blocked::NotWritable)?;
    writable(&app)?;
    Ok(Setup::of(app, &std::env::temp_dir()))
}

/// Whether this user can write the folder the executable `app` is in: a trial file made in
/// it, and removed, says so.
fn writable(app: &Path) -> Result<(), Blocked> {
    let folder = app.parent().ok_or(Blocked::NotWritable)?;
    let trial = folder.join(format!(".update-probe-{}", std::process::id()));
    install::probe(&trial).map(drop).map_err(|kind| {
        let folder = folder.display();
        tracing::info!(target: "control", "update: {folder} cannot be written: {kind:?}");
        Blocked::NotWritable
    })
}

/// The helpers for the update downloaded for `setup`, run once the process `pid`, this one,
/// has ended: the restart's, which starts the app once the installer has run, and any other
/// end's, which starts nothing.
pub fn launchers(pid: u32, setup: &Setup) -> Updated {
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let powershell = Path::new(&system).join(POWERSHELL);
    Updated {
        opens: launcher_with(&powershell, pid, setup, Some(setup.app())),
        finishes: launcher_with(&powershell, pid, setup, None),
    }
}

/// The helper `powershell` runs: it waits for `pid`, runs `setup`'s installer and starts
/// `app`, or nothing where it is none.
fn launcher_with(powershell: &Path, pid: u32, setup: &Setup, app: Option<&Path>) -> Launcher {
    Launcher {
        program: powershell.to_owned(),
        first: vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-EncodedCommand".into(),
            encoded(SCRIPT).into(),
        ],
        answers: false,
        environment: Some(Environment {
            values: vec![
                (PID, pid.to_string().into()),
                (INSTALLER, setup.package().into()),
                (INSTALLER_ARGUMENTS, setup.arguments()),
                (APP, app.map_or_else(OsString::new, OsString::from)),
            ],
            arguments: ARGUMENTS,
        }),
    }
}

/// `script` as `-EncodedCommand` takes it: its UTF-16 in base64.
fn encoded(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Removes the staging folder a helper that never ran left beside `setup`. Blocking: a
/// thread's at the start. A failure is logged.
pub fn clean(setup: &Setup) {
    if let Err(error) = install::remove(setup.staging()) {
        tracing::warn!(target: "control", "update: not removed: {error}");
    }
}

#[cfg(test)]
mod tests;
