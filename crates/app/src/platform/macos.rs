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

//! The Mac's part of the app's platform module: the menu bar, the Toolbar as the title
//! bar, and the pointer's art.

use std::path::{Path, PathBuf};

use apertrust_ui::components::{CaptionStyle, FileManager};
use egui_winit::winit::event_loop::EventLoopBuilder;
use egui_winit::winit::platform::macos::EventLoopBuilderExtMacOS as _;
use egui_winit::winit::window::{Window, WindowAttributes};

use crate::dialog_host::Form;
use crate::instance::Token;
use crate::pointers::Sharp;

mod menus;

pub(crate) use super::desktop::{
    KIND_UNREAD, Lifecycle, ONE_PROCESS, REPORTS_VOLUMES, SIZES_WINDOW, ask_files, asked,
    command_line, files_allowed, find_folders, give_machine_id, listed_volumes, save_asked,
    say_refused, within_bars,
};
pub(crate) use super::no_hand_off as channel;
#[cfg(test)]
pub(crate) use super::unix::odd_name;
pub(crate) use super::unix::{owner, window_menu};
pub(crate) use menus::NativeMenus;

/// The window is moved where it was once it exists (`window::place`), and only then
/// maximised, since moving resets it, as egui-winit's `WindowSettings` does for eframe's
/// own persistence.
pub(crate) const PLACE_AFTER_CREATION: bool = true;

/// Zoom is not maximising: egui reads it only when the window opens, so settings neither
/// follow nor restore it, and the window opens at its last size.
pub(crate) const MAXIMISES: bool = false;

/// The Toolbar is the window's title bar (decision 39): the content runs to the window's
/// top edge under a title bar that is neither drawn nor titled, and the traffic lights sit
/// in the Toolbar.
pub(crate) const OWN_TITLE_BAR: bool = true;

/// AppKit draws the window's buttons, so the Toolbar draws none.
pub(crate) const CAPTION_BUTTONS: bool = false;

/// The style of the caption buttons the app would draw ([`CAPTION_BUTTONS`]).
pub(crate) const CAPTION_STYLE: CaptionStyle = CaptionStyle::Windows;

/// The file manager is Finder.
pub(crate) const FILE_MANAGER: FileManager = FileManager::Finder;

/// Windows are placed in points, not pixels (`window::on_screen`).
pub(crate) const PLACED_IN_POINTS: bool = true;

/// A window made at about the screen's visible size comes back smaller, so it is given its
/// size again, at most the largest monitor's (`window::size_on_screen`).
pub(crate) const CAPPED_TO_SCREEN: bool = true;

/// The popup service is AppKit's menus, through `apertrust-display` (`popups`).
pub(crate) const NATIVE_POPUPS: bool = true;

/// Dialogs are windows of their own, sheets and modal windows.
pub(crate) const DIALOGS_INSIDE: bool = false;

/// The desktop Linux runs: none on a Mac.
pub(crate) fn linux_desktop() -> Option<String> {
    None
}

/// The system draws the window's shadow.
pub(crate) fn frame_shadow(window: &Window) {
    let _ = window;
}

/// The window's icon as a PNG: on a Mac eframe makes it the Dock icon, so it is the macOS
/// plate, on its night plate in a development build (`nightly`).
pub(crate) fn icon_png(nightly: bool) -> &'static [u8] {
    if nightly {
        include_bytes!("../../assets/icons/png/macos/AppIcon-Nightly.iconset/icon_512x512.png")
    } else {
        include_bytes!("../../assets/icons/png/macos/AppIcon.iconset/icon_512x512.png")
    }
}

/// The program and arguments that open `url` in the system's browser: none, egui's
/// `open_url` opens it.
pub(crate) fn url_command(url: &str) -> Option<(&'static str, Vec<std::ffi::OsString>)> {
    let _ = url;
    None
}

/// Sets the pointer's art, or gives the pointer back to winit (`docs/gui.md`, The Mac's
/// route).
pub(crate) fn sharp_pointer(frame: &eframe::Frame, sharp: &Sharp) {
    use apertrust_display::pointer::{Rep, release, set_cursor};
    let done = match sharp {
        Sharp::Set { one, two } => {
            let reps = [one, two].map(|image| Rep {
                rgba: &image.rgba,
                size: image.size.map(u32::from),
            });
            let points = one.size.map(f64::from);
            let hotspot = one.hotspot.map(f64::from);
            set_cursor(&one.rgba, points, hotspot, &reps)
        }
        Sharp::Release => release(frame),
    };
    if let Err(e) = done {
        tracing::debug!(target: "settings", "pointer art not handed to the system: {e}");
    }
}

/// AppKit's own window, decorations and shadow.
pub(crate) fn frameless(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

/// Nothing more at creation: a modal window's parent is set once it exists ([`made`]).
pub(crate) fn as_modal(attributes: WindowAttributes, main: &Window) -> WindowAttributes {
    let _ = main;
    attributes
}

/// Makes a modal window, a task's, a full-screen auxiliary window
/// (`apertrust_display::full_screen_auxiliary`), so it opens in the main window's Space in
/// full screen, which AppKit decides as it orders the window in. Nothing for a modeless
/// window or a sheet.
pub(crate) fn made(window: &Window, form: Form, parent: &Window) {
    let _ = parent;
    if form == Form::Modal
        && let Err(e) = apertrust_display::full_screen_auxiliary(window)
    {
        tracing::warn!(target: "gpu", "dialog may open on another Space: {e}");
    }
}

/// Nothing: only Windows disables a dialog's owner.
pub(crate) fn set_owner_enabled(owner: &Window, enabled: bool) {
    let _ = (owner, enabled);
}

/// Never Wayland.
pub(crate) fn wayland(window: &Window) -> bool {
    let _ = window;
    false
}

/// The Mac's menu bar is the app's own, built from the registry once the window exists
/// (`menus`), so winit's default menu, whose Quit would skip the app's exit, never comes.
pub(crate) fn event_loop(builder: &mut EventLoopBuilder<eframe::UserEvent>) {
    builder.with_default_menu(false);
}

/// Nothing: the second start's activation token is Wayland's and X11's.
pub(crate) fn activate_with_token(window: Option<&Window>, token: &Token) {
    let _ = (window, token);
}

/// Where the package kind's file is for the executable `exe`: `Contents/Resources/` of the
/// app bundle the executable's `Contents/MacOS` is in (`package`).
pub(crate) fn kind_file(exe: &Path) -> Option<PathBuf> {
    Some(
        exe.parent()?
            .join("../Resources")
            .join(crate::package::FILE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_file_is_in_the_bundle_s_resources() {
        let file = kind_file(Path::new("/x/bin/apertrust-nightly")).unwrap();
        assert!(file.ends_with("bin/../Resources/package-kind"));
    }
}
