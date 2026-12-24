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

//! Windows' part of the app's platform module: the Toolbar as the title bar with its own
//! caption buttons, the shadow of the frameless window, the dialogs' owner, and the second
//! start's named pipe (`channel`).

use std::fs;
use std::path::{Path, PathBuf};

use apertrust_ui::components::{CaptionStyle, FileManager};
use egui_winit::winit::dpi::PhysicalPosition;
use egui_winit::winit::event_loop::EventLoopBuilder;
use egui_winit::winit::platform::windows::{
    WindowAttributesExtWindows as _, WindowExtWindows as _,
};
use egui_winit::winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use egui_winit::winit::window::{Window, WindowAttributes};

use crate::dialog_host::Form;
use crate::instance::Token;
use crate::pointers::Sharp;

pub(crate) mod channel;

pub(crate) use super::desktop::{
    KIND_UNREAD, Lifecycle, ONE_PROCESS, REPORTS_VOLUMES, SIZES_WINDOW, ask_files, asked,
    command_line, files_allowed, find_folders, give_machine_id, listed_volumes, save_asked,
    say_refused, within_bars,
};
pub(crate) use super::drawn_menus::NativeMenus;

/// The window is moved where it was once it exists (`window::place`), and only then
/// maximised, since moving resets it, as egui-winit's `WindowSettings` does for eframe's
/// own persistence.
pub(crate) const PLACE_AFTER_CREATION: bool = true;

/// The window maximises and settings restore it.
pub(crate) const MAXIMISES: bool = true;

/// The Toolbar draws the caption buttons ([`CAPTION_BUTTONS`]), not a title bar of its own.
pub(crate) const OWN_TITLE_BAR: bool = false;

/// The Toolbar is the title bar (decision 39): decorations off, so no system draws one; the
/// Toolbar draws minimise, maximise or restore and close at its end, and the window resizes
/// from bands inside its edges. Moves, resizes and the window menu are the system's: winit
/// keeps the styles Aero Snap and Win+arrows need.
pub(crate) const CAPTION_BUTTONS: bool = true;

/// Windows 11's caption buttons.
pub(crate) const CAPTION_STYLE: CaptionStyle = CaptionStyle::Windows;

/// The file manager is File Explorer.
pub(crate) const FILE_MANAGER: FileManager = FileManager::Explorer;

/// Windows are placed in pixels, kept on the monitor they overlap most.
pub(crate) const PLACED_IN_POINTS: bool = false;

/// The window is made at the size it was saved at.
pub(crate) const CAPPED_TO_SCREEN: bool = false;

/// The popup service stays the design system's, which draws them.
pub(crate) const NATIVE_POPUPS: bool = false;

/// Dialogs are windows of their own.
pub(crate) const DIALOGS_INSIDE: bool = false;

/// The desktop Linux runs: none on Windows.
pub(crate) fn linux_desktop() -> Option<String> {
    None
}

/// Gives the frameless window the system's drop shadow and border, which winit leaves off
/// without decorations; Windows 11 rounds its corners with them.
pub(crate) fn frame_shadow(window: &Window) {
    window.set_undecorated_shadow(true);
}

/// The window's icon as a PNG: Windows', on its night plate in a development build
/// (`nightly`).
pub(crate) fn icon_png(nightly: bool) -> &'static [u8] {
    if nightly {
        include_bytes!("../../assets/icons/png/windows/apertrust-nightly-256.png")
    } else {
        include_bytes!("../../assets/icons/png/windows/apertrust-256.png")
    }
}

/// The program and arguments that open `url` in the system's browser: none, egui's
/// `open_url` opens it.
pub(crate) fn url_command(url: &str) -> Option<(&'static str, Vec<std::ffi::OsString>)> {
    let _ = url;
    None
}

/// Nothing: the pointer's art is the Mac's alone.
pub(crate) fn sharp_pointer(frame: &eframe::Frame, sharp: &Sharp) {
    let _ = (frame, sharp);
}

/// `attributes` without decorations, with the system's undecorated shadow and Windows 11's
/// rounded corners, as the main window's: the host draws the dialog's frame.
pub(crate) fn frameless(attributes: WindowAttributes) -> WindowAttributes {
    attributes
        .with_decorations(false)
        .with_undecorated_shadow(true)
}

/// `attributes` owned by `main`: the window stays above it, is minimised with it and has no
/// taskbar button of its own, and the system gives `main` the activation back as it is
/// destroyed. winit takes the owner's handle as a number, with no `unsafe`.
pub(crate) fn as_modal(attributes: WindowAttributes, main: &Window) -> WindowAttributes {
    match main.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => attributes.with_owner_window(handle.hwnd.get()),
        Ok(_) => attributes,
        Err(e) => {
            tracing::warn!(target: "gpu", "dialog not owned by the main window: {e}");
            attributes
        }
    }
}

/// Nothing: a modal window's owner is set as it is made ([`as_modal`]).
pub(crate) fn made(window: &Window, form: Form, parent: &Window) {
    let _ = (window, form, parent);
}

/// Disables `owner`, or enables it again, with winit's `EnableWindow`, with no `unsafe`.
pub(crate) fn set_owner_enabled(owner: &Window, enabled: bool) {
    owner.set_enable(enabled);
}

/// Nothing: winit builds the window menu itself, with Minimise always enabled and Maximise
/// for a window the person resizes, which a dialog has neither of.
pub(crate) fn window_menu(window: &Window, at: PhysicalPosition<f64>) {
    let _ = (window, at);
}

/// Never Wayland.
pub(crate) fn wayland(window: &Window) -> bool {
    let _ = window;
    false
}

/// No owner: Windows has no user id to compare.
pub(crate) fn owner(_: &fs::Metadata) -> Option<u32> {
    None
}

/// Nothing to give the event loop `builder`.
pub(crate) fn event_loop(builder: &mut EventLoopBuilder<eframe::UserEvent>) {
    let _ = builder;
}

/// Nothing: the second start's activation token is Wayland's and X11's.
pub(crate) fn activate_with_token(window: Option<&Window>, token: &Token) {
    let _ = (window, token);
}

/// Where the package kind's file is for the executable `exe`: beside it (`package`).
pub(crate) fn kind_file(exe: &Path) -> Option<PathBuf> {
    Some(exe.parent()?.join(crate::package::FILE))
}

/// A name beyond ASCII, which Windows keeps as UTF-16.
#[cfg(test)]
pub(crate) fn odd_name() -> std::ffi::OsString {
    "ä".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::{JOIN, Join};
    use crate::launch::{arguments, arguments_in, handed};

    #[test]
    fn the_kind_file_is_beside_the_executable() {
        let file = kind_file(Path::new("/x/bin/apertrust-nightly")).unwrap();
        assert!(file.ends_with("package-kind") && file.starts_with("/x/bin"));
    }

    /// Hand-offs join within [`JOIN`], since Explorer starts the app
    /// once per file.
    #[test]
    fn hand_offs_join_on_windows() {
        assert_eq!(Join::platform(), JOIN);
    }

    /// A drive-relative path is the second start's drive's: handed over absolute, it is
    /// the same wherever the instance's own folder is.
    #[test]
    fn a_drive_relative_path_is_handed_over_on_the_second_start_s_drive() {
        let drive = arguments(["C:IMG_1.ARW".into()]).expect("read");
        let sent = handed(&drive.flags, drive.safe_mode, &drive.paths);
        let taken = arguments_in(sent, Some(Path::new(r"D:\elsewhere"))).expect("read");
        assert_eq!(taken.paths, drive.paths);
        assert!(taken.paths[0].is_absolute(), "{:?}", taken.paths);
    }

    /// The helper run for real: it waits for the app to end, runs the installer and waits for
    /// it, deletes the staging folder and only then starts the app, with the restart's command
    /// line and none of its own variables; the one for a plain Quit runs the installer and
    /// starts nothing.
    #[test]
    fn the_helper_waits_for_the_app_then_runs_the_installer_and_starts_the_app() {
        use std::ffi::OsString;
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        use crate::restart::{self, Relaunch};
        use crate::update::installer::{INSTALLER_ARGUMENTS, Setup, launchers};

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
}
