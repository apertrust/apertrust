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

//! Android's Font size in the type tokens (decisions 94 and 122): what it makes of each of
//! the built-in themes' type sizes, in sp, is read through JNI
//! (`apertrust_display::android::font_sizes`) and handed to the design system as a table
//! (`apertrust_ui::set_font_sizes`), which draws the type tokens at those sizes, layout
//! sizes staying in dp. Read as the main window is made ([`install`]) and again as
//! Android's configuration changes ([`changed`]), which winit 0.30 reports only as a
//! `ScaleFactorChanged` (`launch::Gated::window_event`, through `platform::Lifecycle`).
//! Interface Size still multiplies everything on top.

use std::sync::OnceLock;

use apertrust_ui::FontSizes;
use eframe::egui;
use egui_winit::winit::platform::android::activity::AndroidApp;

/// The activity and the main window's context, kept for a configuration change.
static MAIN: OnceLock<(AndroidApp, egui::Context)> = OnceLock::new();

/// Makes the main window's context `ctx` follow Font size from now on, read at once.
pub(super) fn install(ctx: &egui::Context, app: AndroidApp) {
    follow(ctx, &app);
    let _ = MAIN.set((app, ctx.clone()));
}

/// Reads Font size again, after Android's configuration changed, and asks for a frame.
pub(crate) fn changed() {
    if let Some((app, ctx)) = MAIN.get() {
        follow(ctx, app);
    }
}

/// Hands `ctx` what Font size makes of the type sizes now, logged under `-d settings`; where
/// they cannot be read, a warning, and the sizes stay as they were.
fn follow(ctx: &egui::Context, app: &AndroidApp) {
    let asked = FontSizes::asked();
    let points = match apertrust_display::android::font_sizes(app, &asked) {
        Ok(points) => points,
        Err(e) => {
            tracing::warn!(target: "settings", "Font size's type sizes not read: {e}");
            return;
        }
    };
    tracing::debug!(target: "settings", "Font size: {asked:?} sp at {points:?} dp");
    apertrust_ui::set_font_sizes(ctx, Some(FontSizes::new(asked.into_iter().zip(points))));
    ctx.request_repaint();
}
