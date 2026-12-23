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
//! Toolbar where it is the title bar, its least width, its shadow on Wayland, and on Windows
//! the hit map the system answers for its title bar from, with the maximise button's
//! pointer it hands back; a touchpad's pinch on Wayland, which winit does not read, for the
//! Viewer; and the colour of its screen, as the system tells it, for
//! `display.profile = system`.

use apertrust_display::{CaptionEvent, WindowButtons};
use apertrust_ui::components::{HitAreas, Toolbar};
use apertrust_ui::{popup, theme};
use eframe::egui::{self, os::OperatingSystem};

use crate::App;
use crate::display_colour;
use crate::window::{button_room, hit_map, resizable, window_min, window_shadow};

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
    /// [`CAPTION_BUTTONS`]: crate::platform::CAPTION_BUTTONS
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

    /// The width of the bands inside the window's edges that egui's input resizes it from
    /// ([`Shell::resize_band`]): none for the start window, which is never resized, nor
    /// where the system's hit testing answers for the edges ([`App::publish_hit_map`]).
    ///
    /// [`Shell::resize_band`]: crate::Shell::resize_band
    pub(crate) fn egui_resize_band(&self) -> Option<f32> {
        let system = self.platform.hit_testing();
        (self.shell.resize_band()).filter(|_| !self.start.shown && !system)
    }

    /// Tells Windows where the title bar drawn this frame is, for its hit testing
    /// (`apertrust-display`, decision 39): the Toolbar's or the start window's strip, as
    /// they keep it ([`HitAreas`]), and the bands inside the window's edges that resize it,
    /// at the scale the frame was drawn at, and keeps where the maximise button stands, for
    /// its pointer ([`App::caption_input`]). Nothing while a popup is open, so a press on
    /// the bar under it is the popup's, nor under a modal window, an alert, About or a file
    /// chooser, which keep the main window's input as `raw_input_hook` does, nor in full screen or where the
    /// system draws the frame; no band for the start window, nor while the window is
    /// maximised.
    pub(crate) fn publish_hit_map(&mut self, ctx: &egui::Context) {
        let viewport = ctx.input(|i| i.viewport().clone());
        let full_screen = viewport.fullscreen.unwrap_or(false);
        let modal = self.dialogs.shown().is_some_and(|shown| shown.modal())
            || self.dialogs.window_modal()
            || self.alerts.pending().is_some()
            || self.shell.about.is_open()
            || self.platform.asking();
        let drawn = self.shell.draws_frame() && !full_screen && !popup::any_open(ctx) && !modal;
        let areas = drawn.then(|| HitAreas::drawn(ctx)).flatten();
        let band = (self.shell.resize_band())
            .filter(|_| drawn && !self.start.shown && resizable(&viewport));
        self.caption.at = (areas.as_ref())
            .and_then(|areas| areas.maximise)
            .map(|button| button.center());
        let map = hit_map(areas.as_ref(), band, ctx.pixels_per_point());
        self.platform.hit_map(map);
    }

    /// Adds to `input` what the system sent the window's maximise button and caption since
    /// the last frame, as egui's own pointer ([`CaptionPointer::input`]), at the scale of
    /// the last frame, whose map Windows answered from.
    ///
    /// [`CaptionPointer::input`]: crate::window::CaptionPointer::input
    pub(crate) fn caption_input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let events = self.platform.caption_events();
        if events.is_empty() {
            return;
        }
        // Whether the frame's last word of the button is the pointer leaving it.
        let left = (events.iter().rev()).find_map(|event| match event {
            CaptionEvent::Hover(over) => Some(!over),
            _ => None,
        }) == Some(true);
        let ppp = ctx.pixels_per_point();
        let caption = self.caption.input(events, ppp, ctx.input(|i| i.modifiers));
        // The pointer leaving the maximise button for the app's own area in the same frame:
        // the app's last move says where it is, so it comes last again, after the leave's
        // `PointerGone` and a press there let go of away from it. Come onto the button
        // last, the button's move stays last.
        let moved = (input.events.iter().rev())
            .find(|event| matches!(event, egui::Event::PointerMoved(_)))
            .cloned()
            .filter(|_| left);
        input.events.extend(caption);
        input.events.extend(moved);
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
