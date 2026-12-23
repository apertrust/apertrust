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

//! The main window as the shell follows it (decision 39; `docs/gui.md`, The window frame
//! and menus): its placement kept for the next start, maximised once it shows where
//! settings say it was, and whether the app draws its frame, the Toolbar then its title bar
//! with the caption buttons and bands that resize it. The window's size, place and frame
//! themselves are [`crate::window`](mod@crate::window)'s.

use eframe::egui;

use crate::platform::MAXIMISES;
use crate::window::{RESIZE_BAND, resizable};
use crate::{Shell, settings};

impl Shell {
    /// Follows the window's placement as the next start will place it: its inner size in
    /// logical pixels, its outer position in physical ones with the display's scale factor,
    /// and whether it is maximised. While it is maximised, full screen or minimised, its
    /// last normal size and position stay; on macOS, where egui does not follow the zoom,
    /// whether it is maximised stays as read.
    pub(crate) fn track_window(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        let maximise = self.maximise;
        let window = &mut self.window;
        ctx.input(|input| {
            let viewport = input.viewport();
            let full_screen = viewport.fullscreen.unwrap_or(false);
            if full_screen || viewport.minimized.unwrap_or(false) {
                return;
            }
            let maximized = MAXIMISES && viewport.maximized.unwrap_or(false);
            // Until it shows, a window to be maximised may not be yet.
            if MAXIMISES && !maximise {
                window.maximized = maximized;
            }
            if maximized {
                return;
            }
            let size = input.viewport_rect().size() * zoom;
            window.size = Some([size.x.round(), size.y.round()]);
            if let (Some(outer), Some(native)) =
                (viewport.outer_rect, viewport.native_pixels_per_point)
            {
                let pixels = outer.min * (zoom * native);
                window.position = Some(settings::Position {
                    pixels: [pixels.x.round(), pixels.y.round()],
                    scale_factor: native,
                });
            }
        });
    }

    /// Maximises the window once it shows, if settings say it was: X11 window managers
    /// ignore maximising a window before it shows, and eframe shows it after its first
    /// frame.
    pub(crate) fn maximise(&mut self, ctx: &egui::Context) {
        if !self.maximise || ctx.cumulative_frame_nr() < 1 {
            return;
        }
        self.maximise = false;
        if ctx.input(|i| i.viewport().maximized) == Some(false) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
    }

    /// Whether the app draws the window's frame now: on Windows and Linux
    /// (`caption_buttons`) while Use the system's title bar is off
    /// (`window.system_title_bar`; decision 39). The Toolbar is then the title bar, the
    /// caption buttons at its end, and the bands inside the window's edges resize it.
    pub(crate) fn draws_frame(&self) -> bool {
        self.caption_buttons && !self.system_title_bar
    }

    /// Whether the system draws the window's frame where the app would draw its own: on
    /// Windows and Linux with Use the system's title bar on.
    pub(crate) fn system_frame(&self) -> bool {
        self.caption_buttons && self.system_title_bar
    }

    /// The room the Toolbar keeps at its start for the window's buttons where the app draws
    /// the frame ([`Shell::draws_frame`]): none, the caption buttons being at its end, the
    /// Toolbar the title bar. Not the title bar (`None`) in full screen, where the frame
    /// is gone, nor where the system draws it.
    pub(crate) fn title_bar(&self, full_screen: bool) -> Option<f32> {
        (self.draws_frame() && !full_screen).then_some(0.0)
    }

    /// Whether the Toolbar draws the caption buttons, as the window is `maximised` or not,
    /// where it is the title bar (`title_bar`) of the frame the app draws: none on the Mac,
    /// in full screen or with the system's title bar.
    pub(crate) fn caption(&self, title_bar: Option<f32>, maximised: bool) -> Option<bool> {
        (self.draws_frame() && title_bar.is_some()).then_some(maximised)
    }

    /// The width of the bands inside the window's edges that resize it, where the app draws
    /// the frame ([`RESIZE_BAND`]); none where the system's frame resizes it.
    pub(crate) fn resize_band(&self) -> Option<f32> {
        self.draws_frame().then_some(RESIZE_BAND)
    }

    /// Whether the window, as `viewport` describes it, is to have the dialogs' shadow round
    /// it and their hairline inside its edge, which `apertrust-display` draws on Wayland
    /// alone (decision 39): where the app draws the frame ([`Shell::draws_frame`]), neither
    /// maximised nor in full screen. It stays while tiled, which winit 0.30 does not report.
    pub(crate) fn shadowed(&self, viewport: &egui::ViewportInfo) -> bool {
        self.draws_frame() && resizable(viewport)
    }
}
