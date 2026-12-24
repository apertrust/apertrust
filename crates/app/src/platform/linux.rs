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

//! Linux's part of the app's platform module: the Toolbar as the title bar with its own
//! caption buttons, the system's browser, the dialogs' X11 and Wayland parts, and the
//! second start's socket (`channel`).

use std::path::{Path, PathBuf};

use apertrust_ui::components::{CaptionStyle, FileManager};
use egui_winit::winit::event_loop::EventLoopBuilder;
use egui_winit::winit::platform::x11::{WindowAttributesExtX11 as _, WindowType};
use egui_winit::winit::raw_window_handle::{HasDisplayHandle as _, RawDisplayHandle};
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
#[cfg(test)]
pub(crate) use super::unix::odd_name;
pub(crate) use super::unix::{owner, window_menu};

/// The window is placed from the builder, by the window manager.
pub(crate) const PLACE_AFTER_CREATION: bool = false;

/// The window maximises and settings restore it.
pub(crate) const MAXIMISES: bool = true;

/// The Toolbar draws the caption buttons ([`CAPTION_BUTTONS`]), not a title bar of its own.
pub(crate) const OWN_TITLE_BAR: bool = false;

/// The Toolbar is the title bar on X11 and Wayland (decision 39): decorations off, so no
/// system draws one; the Toolbar draws minimise, maximise or restore and close at its end,
/// and the window resizes from bands inside its edges. Moves, resizes and the window menu
/// are the system's.
pub(crate) const CAPTION_BUTTONS: bool = true;

/// libadwaita's round caption buttons, every desktop alike.
pub(crate) const CAPTION_STYLE: CaptionStyle = CaptionStyle::Linux;

/// The desktop's file manager, whatever it is, called Files.
pub(crate) const FILE_MANAGER: FileManager = FileManager::Files;

/// Windows are placed in pixels, kept on the monitor they overlap most.
pub(crate) const PLACED_IN_POINTS: bool = false;

/// The window is made at the size it was saved at.
pub(crate) const CAPPED_TO_SCREEN: bool = false;

/// The popup service stays the design system's, which draws them.
pub(crate) const NATIVE_POPUPS: bool = false;

/// Dialogs are windows of their own.
pub(crate) const DIALOGS_INSIDE: bool = false;

/// The desktop Linux runs, as `XDG_CURRENT_DESKTOP` names it ("KDE", "ubuntu:GNOME"); none
/// where it is not set.
pub(crate) fn linux_desktop() -> Option<String> {
    std::env::var("XDG_CURRENT_DESKTOP").ok()
}

/// Nothing: the compositor draws the shadow.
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

/// `xdg-open` with `url` as one argument, which opens it in the system's browser. egui's
/// `open_url` reaches the `webbrowser` crate, which on Linux splits the browser's desktop
/// entry's `Exec` line on spaces without its quoting rules, so a quoted argument there, as
/// in Vivaldi's snap, reaches the browser as a URL; `xdg-open` follows the desktop's own.
pub(crate) fn url_command(url: &str) -> Option<(&'static str, Vec<std::ffi::OsString>)> {
    Some(("xdg-open", vec![url.into()]))
}

/// Nothing: the pointer's art is the Mac's alone.
pub(crate) fn sharp_pointer(frame: &eframe::Frame, sharp: &Sharp) {
    let _ = (frame, sharp);
}

/// `attributes` without decorations: the host draws the dialog's frame.
pub(crate) fn frameless(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_decorations(false)
}

/// `attributes` of the X11 dialog window type, which Wayland ignores.
pub(crate) fn as_modal(attributes: WindowAttributes, main: &Window) -> WindowAttributes {
    let _ = main;
    attributes.with_x11_window_type(vec![WindowType::Dialog])
}

/// Sets a modal window's parent on Wayland, `xdg_toplevel.set_parent`
/// (`apertrust_display::set_parent`), its modality kept by the app. Nothing for a modeless
/// window.
pub(crate) fn made(window: &Window, form: Form, parent: &Window) {
    if form.modal()
        && let Err(e) = apertrust_display::set_parent(parent, window)
    {
        tracing::warn!(target: "gpu", "Wayland dialog parent not set: {e}");
    }
}

/// Nothing: only Windows disables a dialog's owner.
pub(crate) fn set_owner_enabled(owner: &Window, enabled: bool) {
    let _ = (owner, enabled);
}

/// Whether `window` is on Wayland rather than X11, known only once a window is up: where
/// winit's `focus_window` does nothing and dialogs are shadowed.
pub(crate) fn wayland(window: &Window) -> bool {
    matches!(
        window.display_handle().map(|handle| handle.as_raw()),
        Ok(RawDisplayHandle::Wayland(_))
    )
}

/// Nothing to give the event loop `builder`.
pub(crate) fn event_loop(builder: &mut EventLoopBuilder<eframe::UserEvent>) {
    let _ = builder;
}

/// Activates `window` with the second start's activation token: Wayland's, through
/// `token`, since winit cannot use one for a window it has made. X11's comes with the
/// hand-off too, winit's own request going without it.
pub(crate) fn activate_with_token(window: Option<&Window>, token: &Token) {
    if let (Some(window), Some(token)) = (window, token.wayland.as_deref())
        && let Err(e) = apertrust_display::instance::activate_with_token(window, token)
    {
        tracing::warn!(target: "control", "the window not activated with the second start's token: {e}");
    }
}

/// Where the package kind's file is for the executable `exe`: `share/<name>/package-kind`
/// of the prefix the executable's `bin` is in, the name the executable's own (`package`).
pub(crate) fn kind_file(exe: &Path) -> Option<PathBuf> {
    Some(
        exe.parent()?
            .join("../share")
            .join(exe.file_name()?)
            .join(crate::package::FILE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_file_is_in_the_prefix_s_share_folder() {
        let file = kind_file(Path::new("/x/bin/apertrust-nightly")).unwrap();
        assert!(file.ends_with("bin/../share/apertrust-nightly/package-kind"));
    }

    #[test]
    fn xdg_open_takes_the_url_as_one_argument() {
        let url = "https://guide.apertrust.org/1.0/en/browser/?a=1&b=two words";
        assert_eq!(url_command(url), Some(("xdg-open", vec![url.into()])));
    }
}
