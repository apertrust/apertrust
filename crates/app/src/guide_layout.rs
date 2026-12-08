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

//! The Apertrust Guide's screenshot layout (`docs/gui.md`, The default keyboard map):
//! a hidden action ([`ActionId::GUIDE_LAYOUT`]), on Cmd+Option+Shift+L on the Mac and
//! Ctrl+Alt+Shift+L elsewhere, that sets the window to one layout, so the Guide's
//! screenshots come out the same on every machine.
//!
//! A press gives the Tools panel the theme's width and the Browser its place, size and
//! thumbnails as they start, as the person's own change would, so settings follow them, and
//! sets the photo to Fit. The window then leaves full screen, then its maximised state, a
//! frame at a time as the system reports each ([`left_full_screen_and_maximised`]), and
//! takes 1280 × 800 points, asked again each frame until it reports them, as macOS's
//! full-screen exit, still running after the window says it has left, may put back the size
//! it had, then centred on its screen. The theme, the photo, the tools open and whether the
//! Tools panel and the Browser are shown stay as they are. Where the window cannot be
//! sized, on Android, the action rests.
//!
//! [`ActionId::GUIDE_LAYOUT`]: crate::actions::ActionId::GUIDE_LAYOUT

use eframe::egui;

use crate::window::{centred_on, left_full_screen_and_maximised};
use crate::{App, Shell, settings, zoom};

/// The window's inner size, in the window system's points: 2560 × 1600 pixels on a Retina
/// Mac.
pub(crate) const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// The most frames the window's size is asked on before the layout gives up: two and a half
/// seconds at 120 frames a second, five at 60.
pub(crate) const TRIES: u32 = 300;

impl Shell {
    /// Sets the panels to the Guide's screenshot layout and the window to take it
    /// ([`App::follow_guide_layout`]).
    pub(crate) fn guide_layout(&mut self) {
        self.panel_width = None;
        let start = settings::BrowserSettings::default();
        self.browser.position = start.position;
        self.browser.rows = start.rows;
        self.browser.columns = start.columns;
        // The cell, and with it the Browser's height, follows these.
        self.browser.thumbnails = start.thumbnails;
        self.browser.labels = start.labels;
        self.zoom.zoomed = zoom::Zoomed::FIT;
        self.zoom.gesture.end();
        self.guide_layout = Some(0);
    }
}

impl App {
    /// Takes the window, a step a frame, to the Guide's screenshot layout once its action
    /// has asked: out of full screen, then out of its maximised state, then at [`SIZE`],
    /// asked each frame until the window reports it, at most [`TRIES`] times, then centred on
    /// its screen where the platform reports one.
    pub(crate) fn follow_guide_layout(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(tries) = self.shell.guide_layout else {
            return;
        };
        let viewport = ctx.input(|i| i.viewport().clone());
        if !left_full_screen_and_maximised(ctx, &viewport) {
            return;
        }
        // The window system's points are egui's times the interface's scale.
        let inner = SIZE / ctx.zoom_factor();
        // Where the window reports no size, as on Wayland, it is taken as asked.
        let sized = viewport.inner_rect.map_or(tries > 0, |rect| {
            (rect.size() - inner).abs().max_elem() <= 1.0
        });
        if sized {
            if let Some(screen) = self.platform.screen(frame) {
                // Its frame round the inner area included.
                let outer = viewport.outer_rect.map_or(inner, |outer| outer.size());
                let pixels_per_point = ctx.pixels_per_point();
                let at = centred_on(screen, outer, pixels_per_point) / pixels_per_point;
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(at));
            }
            self.shell.guide_layout = None;
        } else if tries < TRIES {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(inner));
            ctx.request_repaint();
            self.shell.guide_layout = Some(tries + 1);
        } else {
            self.shell.guide_layout = None;
        }
    }
}
