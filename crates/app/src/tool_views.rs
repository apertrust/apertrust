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

//! The View on in the app (decision 107, rule 6; `docs/gui.md`, Line rows and end items):
//! which the session reports on (`ToolState::view`), and the label that names it on the
//! photo while it is on. Its eye at a line's end sends `Command::ShowView`
//! (`tool_panel::line_rows`), and Esc, Select's key, turns it off (`Ask::ViewOff`); the
//! session turns it off as the photo changes and as its tool stops rendering.

use apertrust_engine::session::{Command, Values, ViewRef};
use apertrust_plugin::Checkerboard;
use apertrust_tools::messages;
use apertrust_ui::overlay::Overlay;
use apertrust_ui::{Theme, Translator, theme};
use eframe::egui::{self, Align2, Pos2, vec2};

use crate::App;

/// A View asked for, with the open it was asked on ([`PhotoState::open`](crate::mirror::PhotoState::open)): the session
/// ends a view as the photo changes, so one asked on another photo is not sent again.
pub(crate) struct ViewAsked {
    open: Option<u64>,
    view: ViewRef,
}

impl App {
    /// The View `view` of `tool` turned on, with the theme's checkerboard at the screen's
    /// scale ([`checkerboard`]), or with `None` the one on turned off: view state, never
    /// the edit's, which the session shows and reports.
    pub(crate) fn show_view(&mut self, tool: &str, view: Option<&str>, ctx: &egui::Context) {
        let view = view.map(|view| ViewRef {
            tool: tool.to_owned(),
            view: view.to_owned(),
            checkerboard: checkerboard(ctx),
        });
        self.view_asked = view.clone().map(|view| ViewAsked {
            open: self.mirror.photo.open(),
            view,
        });
        self.session.send(Command::ShowView(view));
    }

    /// The View last asked for sent again where the theme or the screen's scale has changed
    /// its checkerboard since, while the session reports a view on, which it otherwise
    /// keeps. It is the view asked, not the one reported, which a switch not yet reported
    /// leaves at the eye before, and only on the photo it was asked on: another photo
    /// asked for ends it, the session's values still the photo left's until its own come.
    pub(crate) fn follow_checkerboard(&mut self, ctx: &egui::Context) {
        let Some(asked) = &self.view_asked else {
            return;
        };
        if asked.open != self.mirror.photo.open() {
            self.view_asked = None;
            return;
        }
        let asked = &asked.view;
        if on(&self.mirror.values).is_none() || asked.checkerboard == checkerboard(ctx) {
            return;
        }
        let (tool, view) = (asked.tool.clone(), asked.view.clone());
        self.show_view(&tool, Some(&view), ctx);
    }

    /// Esc's, Select's key: the View on turned off, where one is, with nothing kept to
    /// send again before the session reports it off.
    pub(crate) fn view_off(&mut self) {
        self.view_asked = None;
        if on(&self.mirror.values).is_some() {
            self.session.send(Command::ShowView(None));
        }
    }
}

/// The checkerboard a view lays the photo over where what it shows does not reach, as
/// Colour Balance's Show eyes do (decision 138): the theme's two colours and its squares'
/// side in points made the screen's pixels, as darktable's `DT_PIXEL_APPLY_DPI` makes its
/// setting's, fixed with no settings (decision 107, rule 10).
pub fn checkerboard(ctx: &egui::Context) -> Checkerboard {
    checkerboard_of(&theme(ctx), ctx.pixels_per_point())
}

/// [`checkerboard`] of the theme `look` at `pixels_per_point`.
fn checkerboard_of(look: &Theme, pixels_per_point: f32) -> Checkerboard {
    let srgb = |colour: egui::Color32| [colour.r(), colour.g(), colour.b()];
    let pixels = (look.overlay.checkerboard * pixels_per_point).round();
    Checkerboard {
        light: srgb(look.colors.checkerboard_light),
        dark: srgb(look.colors.checkerboard_dark),
        // At least 2, as darktable's, which the cast's saturation keeps a whole number.
        size: (pixels as u32).max(2),
    }
}

/// The View on, by its tool and its id, as the session last reported it; none while none
/// is.
pub fn on(values: &Values) -> Option<(&'static str, &'static str)> {
    (values.tools.iter()).find_map(|state| state.view.map(|view| (state.tool, view)))
}

/// The label naming the View on, `tool-<tool>-view-<view>-shown`, inside the top-left
/// corner of the part of the photo shown, `area` of the whole photo's rectangle on screen
/// `photo`, as a picker's area names its tool (decision 107).
pub fn label(painter: &egui::Painter, area: egui::Rect, photo: egui::Rect, text: &str) {
    let shown = area.intersect(photo);
    if !shown.is_positive() {
        return;
    }
    let corner = Pos2::new(
        (shown.min.x - photo.min.x) / photo.width().max(1.0),
        (shown.min.y - photo.min.y) / photo.height().max(1.0),
    );
    Overlay::new(painter, photo, 1.0).label(corner, vec2(8.0, 8.0), Align2::LEFT_TOP, text);
}

/// The words of the label of the View `view` of `tool`.
pub fn words(words: &Translator, tool: &str, view: &str) -> String {
    let [.., shown] = messages::view(tool, view);
    words.text(&shown)
}

#[cfg(test)]
mod tests {
    use apertrust_ui::Builtin;

    use super::*;

    /// darktable's checkerboard in every built-in theme, its 8 points the screen's pixels,
    /// never under darktable's 2.
    #[test]
    fn the_checkerboard_is_the_theme_s_at_the_screen_s_scale() {
        for which in Builtin::ALL {
            let look = Theme::builtin(which);
            for (scale, size) in [(1.0, 8), (1.5, 12), (2.0, 16), (0.1, 2)] {
                assert_eq!(
                    checkerboard_of(&look, scale),
                    Checkerboard {
                        size,
                        ..Checkerboard::default()
                    },
                    "{} at {scale}",
                    which.id()
                );
            }
        }
    }
}
