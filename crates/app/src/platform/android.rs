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

//! Android's part of the app's platform module: one window, with the dialogs and alerts
//! drawn inside it (decision 122).

use std::path::{Path, PathBuf};

use apertrust_ui::components::CaptionStyle;
use eframe::egui;
use egui_winit::winit::window::{Window, WindowAttributes};

use crate::dialog_host::{Form, Parent};
use crate::dialogs::{Answer, Pick};
use crate::pointers::Sharp;

pub(crate) use super::drawn_menus::NativeMenus;
pub(crate) use super::unix::{owner, window_menu};

/// The window is placed from the builder.
pub(crate) const PLACE_AFTER_CREATION: bool = false;

/// The window maximises and settings restore it.
pub(crate) const MAXIMISES: bool = true;

/// The system draws the window's title bar, if any.
pub(crate) const OWN_TITLE_BAR: bool = false;

/// The Toolbar draws no caption buttons.
pub(crate) const CAPTION_BUTTONS: bool = false;

/// The style of the caption buttons the app would draw ([`CAPTION_BUTTONS`]).
pub(crate) const CAPTION_STYLE: CaptionStyle = CaptionStyle::Windows;

/// Windows are placed in pixels, kept on the monitor they overlap most.
pub(crate) const PLACED_IN_POINTS: bool = false;

/// The window is made at the size it was saved at.
pub(crate) const CAPPED_TO_SCREEN: bool = false;

/// The popup service stays the design system's, which draws them.
pub(crate) const NATIVE_POPUPS: bool = false;

/// The dialogs and alerts are drawn inside the main window, which keeps its input for them,
/// their backdrop taking the presses meant for what is under it (decision 122).
pub(crate) const DIALOGS_INSIDE: bool = true;

/// The desktop Linux runs: none on Android.
pub(crate) fn linux_desktop() -> Option<String> {
    None
}

/// Nothing: there is no frameless window to shadow.
pub(crate) fn frame_shadow(window: &Window) {
    let _ = window;
}

/// The window's icon as a PNG: the Linux icon, on its night plate in a development build
/// (`nightly`).
pub(crate) fn icon_png(nightly: bool) -> &'static [u8] {
    if nightly {
        include_bytes!(
            "../../assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.Nightly.png"
        )
    } else {
        include_bytes!(
            "../../assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.png"
        )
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

/// `attributes` as they are: dialogs have no window of their own here.
pub(crate) fn frameless(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

/// `attributes` as they are.
pub(crate) fn as_modal(attributes: WindowAttributes, main: &Window) -> WindowAttributes {
    let _ = main;
    attributes
}

/// Nothing: dialogs have no window of their own here.
pub(crate) fn made(window: &Window, form: Form, parent: &Window) {
    let _ = (window, form, parent);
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

/// The system's picker for `pick` on Android, which starts where it last was (decision
/// 122).
pub(crate) fn asked(
    _: &dyn Parent,
    _: &egui::Context,
    pick: &Pick,
    _: Option<&Path>,
) -> Answer<Vec<PathBuf>> {
    crate::android::documents::asked(pick)
}

/// No save dialog on Android: a cancel, the system's creating a document with no path to
/// write to (decision 122).
pub(crate) fn save_asked(_: &egui::Context, _: &str, _: Option<&Path>) -> Answer<PathBuf> {
    Box::pin(std::future::ready(None))
}
