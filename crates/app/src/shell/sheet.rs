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

//! The Tools panel as a bottom sheet (decision 94; `docs/gui.md`, Touch mode's layout): in
//! Touch mode, with the window taller than wide, the panel lies under the photo and the
//! Browser, the window's width, its handle in place of its edge, resting collapsed to its
//! tab bar, at half the window, or at full height under the Toolbar, over the photo. The
//! Browser lies along the bottom over it, wherever its place is kept, so the photo has the
//! window's width. In landscape and in Standard both stay where they are kept.

use apertrust_ui::components::{
    BrowserPosition, PanelEdge, SheetHandle, SheetHeights, SheetRest, TabBar,
};
use apertrust_ui::theme;
use eframe::egui;

use crate::{Shell, hide_from_readers};

/// Where the Tools panel is laid out this frame, with what moves its edge.
pub(crate) enum PanelPlace<'a> {
    /// At the window's side, its edge towards the photo.
    Side(PanelEdge<'a>),
    /// A bottom sheet with its handle, `collapsed` its height down to its tab bar and `full`
    /// up to the Toolbar.
    Sheet {
        handle: SheetHandle<'a>,
        collapsed: f32,
        full: f32,
    },
}

impl PanelPlace<'_> {
    /// The panel's egui panel, laid out at the width its edge gives or the height its
    /// handle gives, a drag in progress included, with that size.
    pub(crate) fn frame(&self, shell: &Shell, ctx: &egui::Context) -> (egui::Panel, f32) {
        match self {
            PanelPlace::Side(edge) => {
                let width = edge.width(ctx);
                (shell.panel_frame(width), width)
            }
            PanelPlace::Sheet { handle, .. } => {
                let height = handle.height(ctx);
                let panel = egui::Panel::bottom("tools panel")
                    .exact_size(height)
                    .resizable(false)
                    // The handle draws the separator.
                    .show_separator_line(false);
                (panel, height)
            }
        }
    }

    /// Whether the panel, `size` points across its edge, covers all under the Toolbar: a
    /// sheet at full height, with no room left for the photo and the Browser.
    pub(crate) fn covers(&self, size: f32) -> bool {
        matches!(self, PanelPlace::Sheet { full, .. } if size >= *full)
    }

    /// Draws what the panel holds with `contents` in `ui`, the panel's: at the side as it
    /// is; in a sheet under its handle, which is drawn first, its drag reaching over the tab
    /// bar laid out right under it, the tabs' names shown where `names` holds, all of it cut
    /// to the sheet ([`PanelPlace::cut`]). `contents` is told whether to draw the tab's page
    /// under the tab bar: not in a sheet laid out collapsed, which has no room for it, so
    /// none of the page's controls takes the focus or is found by screen readers there.
    /// Returns what `contents` did, with the rest the handle moved the sheet to.
    pub(crate) fn show_inside<R>(
        &self,
        ui: &mut egui::Ui,
        names: bool,
        contents: impl FnOnce(&mut egui::Ui, bool) -> R,
    ) -> (R, Option<SheetRest>) {
        let PanelPlace::Sheet {
            handle, collapsed, ..
        } = self
        else {
            return (contents(ui, true), None);
        };
        // As high as `frame` laid the sheet out, a drag in progress included.
        let page = handle.height(ui.ctx()) > *collapsed;
        self.cut(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let under = TabBar::height(ui.ctx(), names);
            let rest = handle.show(ui, under);
            (contents(ui, page), rest)
        })
    }

    /// Draws `contents` in `ui`, a bottom panel's, the sheet's or the Browser's over it,
    /// where the panel is a sheet: in a part of `ui` cut to its room, which never reports
    /// more, since a bottom panel holding more than its height takes its place from its
    /// foot, past the window's, and leaves the rest under it to the photo. At the side as
    /// it is.
    pub(crate) fn cut<R>(&self, ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if !matches!(self, PanelPlace::Sheet { .. }) {
            return contents(ui);
        }
        let rect = ui.max_rect();
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        ui.shrink_clip_rect(rect);
        contents(&mut ui)
    }
}

impl Shell {
    /// Whether the Tools panel is a bottom sheet in `ctx`'s window
    /// ([`apertrust_ui::Mode::sheet`]).
    pub(crate) fn sheet_shown(&self, ctx: &egui::Context) -> bool {
        self.mode.sheet(ctx.content_rect().size())
    }

    /// Where the Browser is laid out in a window `window` points large: where it is kept,
    /// or along the bottom over the Tools panel as a bottom sheet, its place kept.
    pub(crate) fn browser_at(&self, window: egui::Vec2) -> BrowserPosition {
        if self.mode.sheet(window) {
            BrowserPosition::Bottom
        } else {
            self.browser.position
        }
    }

    /// [`Shell::browser_at`] in `ctx`'s window.
    pub(crate) fn browser_place(&self, ctx: &egui::Context) -> BrowserPosition {
        self.browser_at(ctx.content_rect().size())
    }

    /// Where the Tools panel goes in `ui`, the window's, under a Toolbar `toolbar` points
    /// high: a bottom sheet where the mode makes it one ([`Shell::sheet_shown`]),
    /// resting where it was left, else at the side, at its width ([`Shell::panel_edge`]).
    /// `names` are `tools-panel-width`'s and `tools-panel-height`'s messages, for screen
    /// readers.
    pub(crate) fn panel_place<'a>(
        &self,
        ui: &egui::Ui,
        toolbar: f32,
        names: &'a [String; 2],
    ) -> PanelPlace<'a> {
        let ctx = ui.ctx();
        if !self.sheet_shown(ctx) {
            return PanelPlace::Side(self.panel_edge(ctx, ui.available_width(), &names[0]));
        }
        let window = ui.max_rect().size();
        let t = theme(ctx);
        let collapsed = SheetHandle::strip(&t) + TabBar::height(ctx, self.tab_names_shown());
        let full = window.y - toolbar;
        let heights = SheetHeights::new(collapsed, (window.y / 2.0).round(), full);
        let handle = SheetHandle::new(&names[1], self.sheet, heights);
        PanelPlace::Sheet {
            handle,
            collapsed: heights.of(SheetRest::Collapsed),
            full: heights.of(SheetRest::Full),
        }
    }
}

/// [`hide_from_readers`] where `covered`, and where a bottom sheet at full height lies over
/// `ui`, the Viewer's, `under_sheet`, its widgets made invisible too, so none takes F6 or
/// Tab.
pub(crate) fn hidden_under(ui: &mut egui::Ui, covered: bool, under_sheet: bool) {
    hide_from_readers(ui, covered || under_sheet);
    if under_sheet {
        ui.set_invisible();
    }
}
