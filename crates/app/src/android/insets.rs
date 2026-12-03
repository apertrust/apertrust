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

//! The window within the system bars (decision 122): Android 15 and later draw every app
//! edge to edge, under the status bar, the navigation bar and the display cutout, so an egui
//! plugin gives egui what covers each edge as its safe area, and the app lays its interface
//! out inside it ([`within_bars`]), the window's ground showing under the bars. The insets
//! are read
//! from the window manager (`apertrust_display::android::insets`) as the app starts, each
//! time the window changes size, as it does when the tablet turns, and otherwise once a
//! second at most while frames are drawn, as bars come and go with no size change: winit
//! 0.30 drops android-activity's own `InsetsChanged`. egui 0.37 gives the root `Ui` the whole window,
//! the safe area left to the app.

use eframe::egui;
use egui_winit::winit::platform::android::activity::AndroidApp;

/// The plugin that keeps egui's safe area on the system bars' insets.
struct SafeArea {
    app: AndroidApp,
    /// The window's size, in points, when the insets were last read, and the input's time.
    read_at: Option<(egui::Rect, f64)>,
    /// The insets last given to egui, in pixels, and the pixels per point they were turned
    /// into points at, which a change of Interface Size changes with the insets unchanged.
    insets: Option<(apertrust_display::android::Insets, f32)>,
}

/// How long the insets last read hold while the window keeps its size, in seconds.
const HOLD: f64 = 1.0;

/// Keeps the main window's context's, `ctx`'s, safe area on `app`'s window's system bars.
pub(crate) fn install(ctx: &egui::Context, app: AndroidApp) {
    ctx.add_plugin(SafeArea {
        app,
        read_at: None,
        insets: None,
    });
}

/// The part of the root `ui` within the safe area, which the interface is laid out in, the
/// window's ground painted under the bars round it.
pub(crate) fn within_bars(ui: &mut egui::Ui) -> egui::Ui {
    let ctx = ui.ctx();
    let ground = apertrust_ui::theme(ctx).colors.panel;
    ui.painter().rect_filled(ctx.viewport_rect(), 0.0, ground);
    ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()))
}

impl egui::plugin::Plugin for SafeArea {
    fn debug_name(&self) -> &'static str {
        "Android safe area"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let Some(screen) = input.screen_rect else {
            return;
        };
        let now = input.time.unwrap_or(0.0);
        if let Some((at, when)) = self.read_at
            && at == screen
            && now - when < HOLD
        {
            return;
        }
        self.read_at = Some((screen, now));
        let insets = match apertrust_display::android::insets(&self.app) {
            Ok(insets) => insets,
            Err(e) => {
                tracing::warn!(target: "gpu", "the system bars' insets not read: {e}");
                return;
            }
        };
        let native = input.viewport().native_pixels_per_point.unwrap_or(1.0);
        let pixels_per_point = native * ctx.zoom_factor();
        // As they were, at the same scale: egui keeps the safe area it has.
        if self.insets == Some((insets, pixels_per_point)) {
            return;
        }
        self.insets = Some((insets, pixels_per_point));
        let points = |pixels: i32| pixels as f32 / pixels_per_point;
        let margin = egui::epaint::MarginF32 {
            left: points(insets.left),
            right: points(insets.right),
            top: points(insets.top),
            bottom: points(insets.bottom),
        };
        let (left, top, right, bottom) = (insets.left, insets.top, insets.right, insets.bottom);
        tracing::debug!(target: "gpu", "system bars' insets: left {left}, top {top}, right {right}, bottom {bottom} px");
        input.safe_area_insets = Some(egui::SafeAreaInsets(margin));
    }
}
