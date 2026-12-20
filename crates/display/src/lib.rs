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

//! The window's platform code: tags the window surface's colour space where wgpu does
//! not (`docs/gui.md`, Display colour), and does for the window's
//! frame what winit cannot (`docs/gui.md`, The window frame and menus; decision 39).
//!
//! On macOS, wgpu 30 leaves the Metal layer of an sRGB surface without a colour space,
//! and resets it to none whenever it configures the surface. macOS shows an untagged
//! layer without colour management, so on a wide-gamut display every colour, the UI's
//! included, comes out oversaturated (the viewport spike). [`tag_window`] gives
//! the layer its colour space back. Other platforms need nothing yet.
//!
//! For `display.profile = system`, [`ScreenWatch`] follows the colour of the screen a window
//! shows on, as the system tells it: the system converting the window itself, the screen's
//! ICC profile, or not known ([`ScreenColour`]), waking the app when it changes. On
//! Wayland it reads the colour-management protocol, `wp_color_management_v1`, never
//! describing a window's surface, whose colour-management object the Vulkan driver takes
//! for its swapchain. On X11 it reads colord's profile for the window's RandR output, else
//! the root window's `_ICC_PROFILE` atoms, over a connection of its own; under XWayland it
//! answers not known.
//!
//! On macOS the app's Toolbar is the window's title bar: [`place_window_buttons`] centres
//! the traffic lights in it, [`content_never_moves_window`] and [`start_window_drag`]
//! leave moving the window to the app, [`title_bar_double_click`] reads what a
//! double-click on it should do, and [`zoom_window`] zooms.
//! On Windows, where the app draws the frame, [`hit_test()`] subclasses the window's
//! procedure to answer `WM_NCHITTEST` from the [`HitMap`] the app publishes each frame, so
//! the Toolbar's empty areas are the system's caption, its maximise button the system's,
//! with Windows 11's snap layouts flyout, and the bands inside the edges its sizing border;
//! the maximise button's non-client hover, press and release, and a right-click on the
//! caption, come back to the app as [`CaptionEvent`]s. Linux's frame is the app's alone.
//!
//! On macOS the menu bar is muda's, and for what muda cannot do
//! [`no_system_full_screen_item`] keeps AppKit's own full-screen item out of it and
//! [`handling_key_repeat`] tells a menu item chosen by a key's repeat.
//!
//! On macOS a dialog's window can be a sheet on the main window (decision 41):
//! [`begin_sheet`] and [`end_sheet`] present it and take it away from the run loop, and
//! [`keep_out_of_tabs`] keeps a dialog's own window from opening as a tab, and
//! [`full_screen_auxiliary`] opens a modal one in the main window's full-screen Space. A
//! confirmation is the system's alert, on the Mac an `NSAlert` as a sheet ([`begin_alert`]);
//! Linux's is drawn by the app's dialog host instead.
//!
//! On Wayland a modal dialog's window takes the window it rises from as its parent,
//! `xdg_toplevel.set_parent`, which winit 0.30 does not offer: `set_parent` sends it
//! through wayland-client over winit's own display and toplevels, the app keeping the
//! dialog modal.
//!
//! On Wayland, where the app draws the window's frame, [`window_shadow`] draws the main
//! window's shadow in subsurfaces outside it, which no compositor draws round a window that
//! decorates itself (decision 39), let go of as the event loop ends
//! ([`end_window_shadow`]).
//!
//! On macOS the popup service's plain lists are AppKit's menus (decision 40):
//! [`pop_up_menu`] shows one from the run loop and answers with the item chosen.
//!
//! On macOS the files Finder opens with the app, by a double-click, Open With or a drop on
//! the Dock icon, come as an open-documents event that winit 0.30 does not deliver:
//! [`receive_opened_files`] receives them and [`take_opened_files`] hands them to the app;
//! a click on the Dock icon of the running app likewise, through [`receive_reopen`] and
//! [`take_reopened`].
//!
//! On Wayland a touchpad's pinch, which winit 0.30 reads on macOS alone, is read over
//! winit's display by [`Pinch`], for the app to zoom by as by egui's own pinch.
//!
//! [`pointer::system`] reads the system's pointer, its size, its arrow's colours and
//! Windows' shadow, which the app's own pointers are drawn from (decision 130).
//!
//! [`reduce_motion`] reads the system's preference for less motion: on macOS and Windows,
//! not on Linux.
//!
//! On Android, `android` reads what the app needs of the activity (decision 122), through
//! JNI but the device's memory for the check at start, which it reads from `/proc/meminfo`:
//! the intent's `args` extra, its command line, the system bars' insets, Font size's type
//! sizes, the no-backup folder the cache is kept in, `ANDROID_ID`, which the machine id is
//! worked out from, All files access, the system's pickers and the storage volumes; and the
//! URI another app asks the app to open, whose path the app gives back as an opened file
//! (`give_opened_files`). Its module doc lists each. The desktop's calls do nothing there, or
//! are left out.
//!
//! On Windows the app is a windowed program, with no console of its own:
//! [`attach_to_terminal`] attaches it to the terminal it was started from, so what it
//! prints shows there.
//!
//! The single-instance hand-off (decision 89) asks the system what the standard library
//! does not say: on Linux the user a process runs as and the one at a Unix socket's other
//! end, on Windows the named pipe, its server's user and the right to come forward handed
//! to the instance, and on Wayland a window activated with another process's token
//! (`instance`), let go of as the event loop ends (`instance::end_activation`).

#![allow(
    unsafe_code,
    reason = "Objective-C calls to tag the window's Metal layer, place its buttons and start its moves, make and set a pointer of Apertrust's art, register a default for the menu bar, present sheets and popup menus from the run loop, and methods given to AppKit's and winit's classes, the open-documents and reopen events' among them; on Windows, the console calls that attach the app to its terminal, the reading of its animation setting and of the system pointer's size, arrow and shadow, the subclass that answers the window's hit tests and hands the maximise button's pointer to the app, the instance's named pipe, its server's user and the foreground right, and the monitor's colour: its display configuration, profile and a hidden window and event hook to follow it; on Linux, the C library's calls for a process's user and a socket peer's; on Wayland, wayland-client's views of winit's display, toplevels and surfaces, to set a dialog's parent, activate a window with a token and draw the main window's shadow round its surface and read its screen's colour; on Android, the activity's reference borrowed for JNI and its native method registered"
)]

mod alert;
#[cfg(target_os = "android")]
pub mod android;
mod console;
mod dialog;
mod hit_test;
pub mod instance;
#[cfg(any(target_os = "android", test))]
mod meminfo;
mod menu_bar;
mod motion;
mod opened;
mod pinch;
pub mod pointer;
mod popup_menu;
mod screen_colour;
mod shadow;
mod title_bar;
#[cfg(target_os = "linux")]
mod wayland_colour;
#[cfg(windows)]
mod windows_colour;
#[cfg(target_os = "linux")]
mod x11_colour;

pub use alert::{AlertButton, ButtonRole, begin_alert};
pub use console::attach_to_terminal;
#[cfg(target_os = "linux")]
pub use dialog::set_parent;
pub use dialog::{
    begin_sheet, end_sheet, full_screen_auxiliary, keep_out_of_tabs, show_without_focus,
};
pub use hit_test::{CaptionEvent, Edge, Hit, HitMap, HitTesting, PixelRect, hit, hit_test};
pub use menu_bar::{handling_key_repeat, no_system_full_screen_item};
pub use motion::reduce_motion;
#[cfg(target_os = "android")]
pub use opened::give_opened_files;
pub use opened::{
    on_opened_files, on_reopen, receive_opened_files, receive_reopen, take_opened_files,
    take_reopened,
};
pub use pinch::Pinch;
pub use popup_menu::{
    Appearance, KeyEquivalent, MenuEntry, MenuImage, MenuItem, PopUpMenu, pop_up_menu,
};
pub use screen_colour::{ScreenColour, ScreenWatch};
pub use shadow::{Shadow, end_window_shadow, window_shadow};
pub use title_bar::{
    DoubleClick, DragEvent, DragStart, WindowButtons, content_never_moves_window,
    place_window_buttons, start_window_drag, title_bar_double_click, zoom_window,
};

use raw_window_handle::{HandleError, HasWindowHandle};

/// The colour space the window's contents are encoded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb,
    DisplayP3,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no window handle: {0}")]
    Handle(#[from] HandleError),
    #[cfg(target_os = "linux")]
    #[error("Wayland object: {0}")]
    WaylandObject(#[from] wayland_client::backend::InvalidId),
    #[cfg(target_os = "linux")]
    #[error("Wayland connection: {0}")]
    WaylandConnection(#[from] wayland_client::backend::WaylandError),
    #[cfg(target_os = "linux")]
    #[error("Wayland globals: {0}")]
    WaylandGlobals(#[from] wayland_client::globals::GlobalError),
    #[cfg(target_os = "linux")]
    #[error("Wayland events: {0}")]
    WaylandDispatch(#[from] wayland_client::DispatchError),
    #[cfg(target_os = "linux")]
    #[error("no thread: {0}")]
    Thread(std::io::Error),
    #[cfg(target_os = "linux")]
    #[error("the window's shadow's memory: {0}")]
    ShadowMemory(#[from] std::io::Error),
    #[error("no Metal layer")]
    NoMetalLayer,
    #[error("the view is in no window")]
    NoWindow,
    #[error("a pointer image whose pixels are not its size's")]
    PointerImage,
    #[error("off the main thread, where AppKit cannot be used")]
    NotMainThread,
    #[error("the content still moves the window")]
    ContentMovesWindow,
    #[error("the content is not winit's view")]
    UnknownView,
    #[error("no mouse event to start the drag with")]
    NoEvent,
    #[error("winit's class has its own {0}, so winit decides")]
    OwnMethod(&'static str),
    #[error("the application has no delegate")]
    NoDelegate,
    #[error("the application's delegate is not winit's")]
    UnknownDelegate,
    #[cfg(windows)]
    #[error("the window's procedure could not be subclassed")]
    Subclass,
}

/// Tags the window's surface as holding `space`, so the system colour-manages it to the
/// display. wgpu clears the tag whenever it configures the surface, on every resize
/// too, so call this every frame; it changes nothing while the tag is right, and does
/// nothing on platforms that need no tag.
pub fn tag_window(window: &impl HasWindowHandle, space: ColorSpace) -> Result<(), Error> {
    let handle = window.window_handle()?;
    #[cfg(target_os = "macos")]
    if let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw() {
        return macos::tag(handle, space);
    }
    let _ = (handle, space);
    Ok(())
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::rc::Retained;
    use objc2_app_kit::NSView;
    use objc2_core_foundation::CFString;
    use objc2_core_graphics::{CGColorSpace, kCGColorSpaceDisplayP3, kCGColorSpaceSRGB};
    use objc2_quartz_core::{CALayer, CAMetalLayer};
    use raw_window_handle::AppKitWindowHandle;

    use super::{ColorSpace, Error};

    pub(super) fn tag(handle: AppKitWindowHandle, space: ColorSpace) -> Result<(), Error> {
        // SAFETY: the handle comes from a live window, and eframe calls the app on the
        // main thread, where AppKit objects may be used.
        let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        let layer = metal_layer(view).ok_or(Error::NoMetalLayer)?;
        // SAFETY: the colour space names are constants CoreGraphics defines.
        let name: &CFString = unsafe {
            match space {
                ColorSpace::Srgb => kCGColorSpaceSRGB,
                ColorSpace::DisplayP3 => kCGColorSpaceDisplayP3,
            }
        };
        let current = layer
            .colorspace()
            .and_then(|current| CGColorSpace::name(Some(&current)));
        if current.as_deref() != Some(name) {
            let colorspace = CGColorSpace::with_name(Some(name));
            layer.setColorspace(colorspace.as_deref());
        }
        Ok(())
    }

    /// The Metal layer wgpu draws into: the view's own layer, or, as wgpu attaches it,
    /// one of its sublayers.
    fn metal_layer(view: &NSView) -> Option<Retained<CAMetalLayer>> {
        let layer: Retained<CALayer> = view.layer()?;
        if let Ok(metal) = layer.clone().downcast::<CAMetalLayer>() {
            return Some(metal);
        }
        // SAFETY: reading a live layer's sublayers on the main thread.
        let sublayers = unsafe { layer.sublayers() }?;
        sublayers
            .iter()
            .find_map(|sublayer| sublayer.downcast::<CAMetalLayer>().ok())
    }
}
