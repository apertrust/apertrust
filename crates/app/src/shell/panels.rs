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

//! The Tools panel's and the Browser's edges as the shell keeps them (decision 83;
//! `docs/gui.md`, The Tools panel and The Browser): the panel's width and the Browser's
//! lines the person dragged them to, each panel's egui panel where it lies, and a drag's
//! or a double-click's change kept for this run and the next.

use apertrust_ui::components::{
    BrowserEdge, BrowserEdgeAction, BrowserPosition, PanelEdge, PanelEdgeAction,
    ToolsPanelPosition, ViewerBar, browser_lines, browser_thickness,
};
use apertrust_ui::theme;
use eframe::egui;

use crate::{Shell, panel_widths};

impl Shell {
    /// The Tools panel's edge, for the panel in a window `window` points wide, on the side
    /// towards the Viewer: at the width the user dragged it to, or the theme's, within
    /// [`panel_widths`] from the theme's least, the same at either side; `name` is
    /// `tools-panel-width`'s message, for screen readers.
    pub(crate) fn panel_edge<'a>(
        &self,
        ctx: &egui::Context,
        window: f32,
        name: &'a str,
    ) -> PanelEdge<'a> {
        let sizes = &theme(ctx).sizes;
        let width = self.panel_width.unwrap_or(sizes.tools_panel);
        let widths = panel_widths(window, sizes.tools_panel_least);
        PanelEdge::new(name, width, widths).at_start(self.panel_position.at_start())
    }

    /// The Tools panel's egui panel where the shell keeps it, `width` points wide, laid out
    /// before the Browser so that on the Browser's side it takes the outer place, at the
    /// window's edge (`docs/gui.md`, Its position).
    pub(crate) fn panel_frame(&self, width: f32) -> egui::Panel {
        match self.panel_position {
            ToolsPanelPosition::Left => egui::Panel::left("tools panel"),
            ToolsPanelPosition::Right => egui::Panel::right("tools panel"),
        }
        .exact_size(width)
        .resizable(false)
    }

    /// The Browser's edge, for a window `window` points in size, `room` left to the photo
    /// and the Browser: at the rows or columns the user dragged it to where it is laid out
    /// ([`Shell::browser_at`]), as many as fit in half the window's height at the bottom or
    /// half its width at a side (`docs/gui.md`, Its size), or over a bottom sheet in the
    /// room above it less the viewer bar, which the photo keeps.
    pub(crate) fn browser_edge(
        &self,
        ctx: &egui::Context,
        window: egui::Vec2,
        room: egui::Vec2,
    ) -> BrowserEdge {
        let (size, position) = (self.browser.thumbnails, self.browser_at(window));
        let most = if self.mode.sheet(window) {
            self.browser_room(ctx, window, room).y
        } else if position.is_column() {
            window.x / 2.0
        } else {
            window.y / 2.0
        };
        let labels = self.browser.labels;
        let most = browser_lines(ctx, position, size, labels, most);
        BrowserEdge::new(self.browser.lines(position), most, size)
            .labels(labels)
            .position(position)
    }

    /// The Browser's egui panel where it is laid out ([`Shell::browser_place`]), after the
    /// Tools panel so that on the panel's side it lies between the photo and the Tools
    /// panel: as thick as the lines its edge gives this frame, a drag in progress included,
    /// but never more than `room`, what the window leaves it, over a bottom sheet less the
    /// viewer bar, as while the sheet is being raised ([`Shell::browser_room`]). With it,
    /// the edge, to show after the Viewer, and those lines.
    pub(crate) fn browser_frame(
        &self,
        ctx: &egui::Context,
        room: egui::Vec2,
    ) -> (egui::Panel, BrowserEdge, usize) {
        let (browser, position) = (self.browser, self.browser_place(ctx));
        let window = ctx.content_rect().size();
        let edge = self.browser_edge(ctx, window, room);
        let lines = edge.lines(ctx);
        let room = self.browser_room(ctx, window, room);
        let (panel, room) = match position {
            BrowserPosition::Bottom => (egui::Panel::bottom("browser"), room.y),
            BrowserPosition::Left => (egui::Panel::left("browser"), room.x),
            BrowserPosition::Right => (egui::Panel::right("browser"), room.x),
        };
        let thickness = browser_thickness(ctx, position, browser.thumbnails, browser.labels, lines);
        let panel = panel
            .exact_size(thickness.min(room).max(0.0))
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE);
        (panel, edge, lines)
    }

    /// What of `room`, left to the photo and the Browser in a window `window` points in
    /// size, the Browser may take: all of it, or over a bottom sheet all but the viewer
    /// bar's height, which the photo keeps.
    fn browser_room(
        &self,
        ctx: &egui::Context,
        window: egui::Vec2,
        room: egui::Vec2,
    ) -> egui::Vec2 {
        if self.mode.sheet(window) {
            room - egui::vec2(0.0, ViewerBar::height(ctx))
        } else {
            room
        }
    }

    /// Keeps the rows or columns the Browser's edge was dragged to where it is laid out in
    /// `ctx`'s window, or goes back to one; or, where the edge was dragged across the Viewer
    /// or End was pressed on it, turns Grid on and keeps nothing.
    pub(crate) fn resize_browser(&mut self, ctx: &egui::Context, action: BrowserEdgeAction) {
        let lines = match action {
            BrowserEdgeAction::Resize(lines) => lines,
            BrowserEdgeAction::Reset => 1,
            // Across the Viewer: Grid on, the Browser's lines left as they are.
            BrowserEdgeAction::Grid => {
                self.set_grid(true);
                return;
            }
        };
        let at = self.browser_place(ctx);
        self.browser.keep_lines(at, lines);
    }

    /// Keeps the width the Tools panel's edge was dragged to, for this run and the next, or
    /// goes back to the theme's on a double-click.
    pub(crate) fn resize_panel(&mut self, action: PanelEdgeAction) {
        self.panel_width = match action {
            PanelEdgeAction::Resize(width) => Some(width),
            PanelEdgeAction::Reset => None,
        };
    }
}
