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

//! The Scopes section as the shell keeps it (decision 19; `docs/gui.md`, The scopes):
//! whether the Tools panel shows it, what it asked for kept for this run and the next, and
//! what the session is to count of each frame for it, and the photo's clipping overlays
//! its view holds, which Clipping Warnings' actions turn on and off too. The section itself
//! is [`crate::scopes`]'s.

use apertrust_engine::session::Graphs;
use apertrust_ui::components::HistogramAction;
use eframe::egui;

use crate::actions::ClipWarning;
use crate::{Shell, scopes};

impl Shell {
    /// Whether the Scopes section measures the photo: the Tools panel is drawn in `ctx`'s
    /// window ([`Shell::panel_drawn`]) and the tab shown holds it, pinned in the Complete
    /// workspace's editing tabs; and the Viewer shows, so there is a photo to measure. Grid
    /// asks for no scopes, the section still drawn with its last graph.
    fn scopes_shown(&self, ctx: &egui::Context) -> bool {
        let shown = self.shown_tab().is_some_and(|tab| tab.holds(scopes::ID));
        self.panel_drawn(ctx) && !self.grid.on && shown
    }

    /// Applies what the Scopes section asked for, for this run and the next.
    pub(crate) fn scopes_change(&mut self, change: scopes::Change) {
        match change {
            scopes::Change::Toggle => self.toggle_section(&scopes::declared().tool, false),
            scopes::Change::View(action) => self.scopes.apply(action),
        }
    }

    /// Turns the photo's clipping overlays on or off as Clipping Warnings or one of its three
    /// alone asks: all three on, or all three off where all three are on; or one flipped.
    /// Applied as the Scopes' corner toggles' changes are, so they are kept alike, whether
    /// the section is shown or not.
    pub(crate) fn warn_clipping(&mut self, which: ClipWarning) {
        let view = self.scopes;
        let (highlights, shadows, gamut) = (
            view.highlight_clipping,
            view.shadow_clipping,
            view.gamut_clipping,
        );
        let (highlights, shadows, gamut) = match which {
            ClipWarning::All => {
                let on = !(highlights && shadows && gamut);
                (on, on, on)
            }
            ClipWarning::Highlights => (!highlights, shadows, gamut),
            ClipWarning::Shadows => (highlights, !shadows, gamut),
            ClipWarning::Gamut => (highlights, shadows, !gamut),
        };
        for action in [
            HistogramAction::HighlightClipping(highlights),
            HistogramAction::ShadowClipping(shadows),
            HistogramAction::GamutClipping(gamut),
        ] {
            self.scopes_change(scopes::Change::View(action));
        }
    }

    /// Shows or hides the graph's clipping marks, as the Scopes' ⋯ item Show Clipping Marks
    /// asks, kept with the rest of the view. The photo's overlays are not touched.
    pub(crate) fn toggle_clipping_marks(&mut self) {
        self.scopes.clipping_marks = !self.scopes.clipping_marks;
    }

    /// What the session is to count of each frame for the Scopes section as it stands in
    /// `ctx`'s window ([`scopes::wanted`]); asked whether a photo is open or not, so a
    /// photo's first frame is counted as it renders.
    pub(crate) fn scopes_wanted(&self, ctx: &egui::Context) -> Option<Graphs> {
        let open = self.section_open(&scopes::declared().tool);
        scopes::wanted(self.scopes_shown(ctx), open, self.scopes)
    }
}
