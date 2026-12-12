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
use apertrust_ui::Translator;
use apertrust_ui::overlay::Overlay;
use eframe::egui::{self, Align2, Pos2, vec2};

use crate::App;

impl App {
    /// The View `view` of `tool` turned on, or with `None` the one on turned off: view
    /// state, never the edit's, which the session shows and reports.
    pub(crate) fn show_view(&mut self, tool: &str, view: Option<&str>) {
        let view = view.map(|view| ViewRef {
            tool: tool.to_owned(),
            view: view.to_owned(),
            checkerboard: Checkerboard::default(),
        });
        self.session.send(Command::ShowView(view));
    }

    /// Esc's, Select's key: the View on turned off, where one is.
    pub(crate) fn view_off(&mut self) {
        if on(&self.mirror.values).is_some() {
            self.session.send(Command::ShowView(None));
        }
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
