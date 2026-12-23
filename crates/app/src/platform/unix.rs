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

//! What macOS, Linux and Android share of the app's platform module.

use std::fs;

use egui_winit::winit::dpi::PhysicalPosition;
use egui_winit::winit::window::Window;

/// Opens a hosted window's window menu at `at`, in the window's pixels, for a right-click
/// on the frame the host draws: the system's, the compositor's or window manager's on Linux.
pub(crate) fn window_menu(window: &Window, at: PhysicalPosition<f64>) {
    window.show_window_menu(at);
}

/// The user id that owns the file `meta` describes.
pub(crate) fn owner(meta: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::MetadataExt as _;
    Some(meta.uid())
}

/// A name only Unix's text holds: bytes that are not UTF-8.
#[cfg(test)]
pub(crate) fn odd_name() -> std::ffi::OsString {
    std::os::unix::ffi::OsStringExt::from_vec(vec![b'a', 0xff])
}

#[cfg(test)]
mod tests;
