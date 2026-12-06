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

//! The main window's own parts the frame keeps up (decision 39): its buttons placed in the
//! Toolbar where it is the title bar, its least width, and its shadow on Wayland; a
//! touchpad's pinch on Wayland, which winit does not read, for the Viewer; and the colour of
//! its screen, as the system tells it, for `display.profile = system`.

use apertrust_display::WindowButtons;
use apertrust_ui::components::Toolbar;
use apertrust_ui::theme;
use eframe::egui::{self, os::OperatingSystem};

use crate::App;
use crate::display_colour;
use crate::window::{button_room, window_min, window_shadow};

impl App {
    /// Places the window's buttons in the Toolbar, `height` points tall, where it is the
    /// title bar, and returns the room they take at its start in egui's points: none in
    /// full screen, where the system hides them, nor where it draws the title bar itself.
    /// Every frame, since the system lays them out again as the window changes. Buttons
    /// that cannot be placed keep the Toolbar the title bar, with room for them where
    /// they are, so the window can still be moved: on the Mac, as `ctx` names the
    /// platform, the room AppKit's own title bar gives them, so a test's frame with no
    /// window is the Mac's on any machine. Where the app draws the caption buttons itself
    /// ([`Shell::caption_buttons`], [`CAPTION_BUTTONS`]), at the panel's end, none at its
    /// start, and no title bar where the system draws it ([`Shell::title_bar`]).
    ///
    /// [`Shell::caption_buttons`]: crate::Shell::caption_buttons
    /// [`CAPTION_BUTTONS`]: crate::window::CAPTION_BUTTONS
    /// [`Shell::title_bar`]: crate::Shell::title_bar
    pub(crate) fn window_buttons(
        &mut self,
        frame: &eframe::Frame,
        ctx: &egui::Context,
        height: f32,
    ) -> Option<f32> {
        let full_screen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if self.shell.caption_buttons {
            return self.shell.title_bar(full_screen);
        }
        // The window system's points are egui's times the interface's scale.
        let zoom = ctx.zoom_factor();
        let mut failed = |why: &dyn std::fmt::Display| {
            if !self.buttons_failed {
                tracing::warn!(target: "gpu", "window buttons not placed: {why}");
                self.buttons_failed = true;
            }
        };
        let placed = apertrust_display::place_window_buttons(frame, height * zoom);
        match &placed {
            Ok(WindowButtons::Unplaced(_)) => failed(&"unexpected views"),
            Err(e) => failed(e),
            Ok(_) => {}
        }
        let mac = ctx.os() == OperatingSystem::Mac;
        button_room(placed.ok(), zoom, full_screen, mac)
    }

    /// Keeps the main window at least as wide as what the Toolbar just drawn never folds
    /// ([`window_min`]), set again only as that changes: with the list, the interface size
    /// or the language. A window left narrower is widened to it ([`WindowMin::check`]), as
    /// X11 and Wayland do not do themselves: at once, or, before it shows, while it still has
    /// the start window's size or while it is maximised or full screen, once it no longer
    /// does or is.
    ///
    /// [`WindowMin::check`]: crate::window::WindowMin::check
    pub(crate) fn follow_window_min(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use egui_winit::winit::dpi::LogicalSize;
        let zoom = ctx.zoom_factor();
        let least = window_min(Toolbar::least_width(ctx), zoom);
        let Some(window) = frame.winit_window() else {
            return;
        };
        if self.window_min.set(least) {
            let [width, height] = least.map(f64::from);
            window.set_min_inner_size(Some(LogicalSize::new(width, height)));
        }
        let (inner, whole) = ctx.input(|i| {
            let viewport = i.viewport();
            let whole = viewport.maximized == Some(true) || viewport.fullscreen == Some(true);
            (i.viewport_rect().size() * zoom, whole)
        });
        // Not before it shows, after eframe's first frame, since the configure Mutter sends
        // as it maps the window gives it that frame's size back; nor while it still has the
        // start window's size, until `reshape`'s comes; nor while it is to be maximised.
        let settling = ctx.cumulative_frame_nr() < 1 || self.start.settling.is_some();
        let whole = whole || self.shell.maximise;
        if let Some(size) = self.window_min.check(inner.into(), settling, whole) {
            let points = egui::Vec2::from(size) / zoom;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(points));
        }
    }

    /// Draws or hides the window's shadow on Wayland ([`Shell::shadowed`]), before the frame
    /// is presented, so it changes with the window's next commit, and with it the hairline
    /// inside the window's edge, as a dialog's card has: drawn by egui, so it stays sharp at
    /// a fractional scale.
    ///
    /// [`Shell::shadowed`]: crate::Shell::shadowed
    pub(crate) fn follow_shadow(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else {
            return;
        };
        let t = theme(ctx);
        let viewport = ctx.input(|i| i.viewport().clone());
        let look = (self.shell.shadowed(&viewport)).then(|| window_shadow(&t, ctx.zoom_factor()));
        let size = window.inner_size();
        let size = [size.width, size.height];
        let shown =
            match apertrust_display::window_shadow(&**window, size, window.scale_factor(), look) {
                Ok(shown) => shown,
                Err(e) => {
                    if !self.shadow_failed {
                        tracing::warn!(target: "gpu", "window shadow not drawn: {e}");
                        self.shadow_failed = true;
                    }
                    false
                }
            };
        if shown {
            let edge = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("window edge"));
            ctx.layer_painter(edge).rect_stroke(
                ctx.viewport_rect(),
                0.0,
                egui::Stroke::new(t.shape.hairline, t.colors.border),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// A touchpad's pinch on Wayland, which winit does not read, read by `apertrust-display`
    /// from the window's first frame, its thread waking the app at each step; each frame's
    /// input takes what it zoomed by ([`App::pinch_input`]).
    pub(crate) fn follow_pinch(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if self.pinch_tried {
            return;
        }
        let Some(window) = frame.winit_window() else {
            return;
        };
        self.pinch_tried = true;
        let wake = ctx.clone();
        match apertrust_display::Pinch::start(&**window, move || wake.request_repaint()) {
            Ok(pinch) => {
                let read = if pinch.is_some() {
                    "read"
                } else {
                    "left to winit"
                };
                tracing::debug!(target: "control", "a touchpad's pinch: {read}");
                self.pinch = pinch;
            }
            Err(e) => tracing::warn!(target: "control", "a touchpad's pinch is not read: {e}"),
        }
    }

    /// The colour of the window's screen as the system tells it, followed while
    /// `display.profile` is `system` (decision 26): `apertrust-display` starts following it
    /// at the first frame that asks, its thread waking the app when it changes, and the
    /// display's transform follows each change ([`display_colour::follow_screen`]). Another
    /// profile asked for lets go of it.
    pub(crate) fn follow_screen(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if self.shell.display_profile != display_colour::SYSTEM {
            self.screen = None;
            return;
        }
        if self.screen.is_none() {
            let Some(window) = frame.winit_window() else {
                return;
            };
            let wake = ctx.clone();
            let watch = apertrust_display::ScreenWatch::start(&**window, move || {
                wake.request_repaint();
            });
            self.screen = Some(watch);
        }
        if let Some(colour) = self
            .screen
            .as_ref()
            .and_then(apertrust_display::ScreenWatch::take)
        {
            display_colour::follow_screen(ctx, colour);
        }
    }

    /// The touchpad's pinch since the last frame, added to `input` as egui's own pinch is,
    /// so the Viewer zooms by it (`docs/gui.md`, Zooming): before a modal dialog's filter
    /// ([`crate::window::under_modal`]), which takes it away with the rest, so a pinch
    /// under the dialog zooms nothing, then or once it closes.
    pub(crate) fn pinch_input(&self, input: &mut egui::RawInput) {
        let factor = (self.pinch.as_ref()).map_or(1.0, apertrust_display::Pinch::take);
        if factor != 1.0 {
            input.events.push(egui::Event::Zoom(factor));
        }
    }
}
