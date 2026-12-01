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

//! The Viewer's zoom as the shell moves it (`docs/gui.md`, The zoom; decision 99): by a
//! step about a point, or as the viewer bar's zoom menu chose it, its live region saying
//! the scale reached, and its centre kept in step with the view the session reports. The
//! zoom itself, its modes, steps and anchoring, is [`crate::zoom`]'s.

use apertrust_ui::components::{self, ViewerBarAction};
use eframe::egui;

use crate::mirror::{Mirror, PhotoState};
use crate::{Shell, same_place, zoom};

impl Shell {
    /// Moves the photo's zoom by `step`, where it has somewhere to go, keeping the screen
    /// point `about` still, in physical pixels from the photo area's centre; a gesture
    /// under way ends.
    pub(crate) fn zoom_to(&mut self, step: zoom::ZoomStep, about: egui::Vec2) {
        if let Some(room) = self.room
            && let Some(zoomed) = self.zoom.step_about(step, about, &room)
        {
            self.zoom = zoomed;
            self.gesture.end();
        }
    }

    /// Has the zoom's live region say the scale now shown: after a key, a gesture, a middle
    /// click or a zoom-menu choice that lands elsewhere than its item names.
    pub(crate) fn say_zoom(&mut self, ctx: &egui::Context) {
        let label = self.zoom.label_in(self.room.as_ref());
        self.zoom_said = components::zoom_label(ctx, label);
    }

    /// Moves the zoom as the viewer bar's zoom menu chose it, `action`, about the view's
    /// centre. Where the scale reached is the one its item names, read already, it says
    /// nothing, and what the live region said goes, so a key back to that scale is said
    /// again; Zoom In and Zoom Out, 100% from 100% (to Fit, as Z) and a scale below Fit (to
    /// Fit) say the new scale, as a key does.
    pub(crate) fn choose_zoom(&mut self, ctx: &egui::Context, action: ViewerBarAction) {
        let Some(step) = zoom::chosen(action) else {
            return;
        };
        let before = self.zoom;
        self.zoom_to(step, egui::Vec2::ZERO);
        if self.zoom == before {
            return;
        }
        let shown = self.zoom.label_in(self.room.as_ref());
        match action {
            ViewerBarAction::Zoom(named) if named == shown => self.zoom_said.clear(),
            _ => self.say_zoom(ctx),
        }
    }

    /// Keeps the zoom's retained centre in step with the session (`docs/gui.md`, The zoom's
    /// centre). While no photo is live, and as one is first seen live, it takes the centre
    /// of the view the session last reported (`Event::View`), the one the session renders
    /// and carries to the next photo, once that report answers the view the app last sent,
    /// `asked`, its command's number and the view, and the zoom is still that view; whether
    /// it took it. A report answers it where it includes that command, or where it already
    /// places that view as the session would in its room, the photo's extent and the size
    /// last `sent`, since a view the session clamps to the one it shows is answered with no
    /// report. A turn or a flip the session reports for the live photo, Orientation's, its
    /// undo or `Hide`, maps the centre through it, whatever change of it is
    /// still pending ([`zoom::Reported`]). Nothing else moves it: the clamp to the room
    /// drawn and a size held while the window resizes only place what is drawn.
    pub(crate) fn follow_photo(
        &mut self,
        mirror: &Mirror,
        asked: (u64, apertrust_engine::view::View),
        sent: (u32, u32),
    ) -> bool {
        let live = match &mirror.photo {
            PhotoState::Open(photo) if mirror.live() => Some(photo.open),
            _ => None,
        };
        let answers = |told: &apertrust_engine::session::ViewState| {
            let placed = (told.placement.as_ref()).filter(|_| sent.0 > 0 && sent.1 > 0);
            let extent = mirror.values.extent;
            let at = |placed| {
                same_place(
                    placed,
                    &apertrust_engine::view::place(extent, sent, &asked.1),
                )
            };
            told.through >= asked.0 || placed.is_some_and(at)
        };
        let mut taken = false;
        if live.is_none_or(|open| self.reported.unseen(open))
            && let Some(told) = &mirror.view
            && answers(told)
            && self.zoom.view() == asked.1
        {
            self.zoom.centre = told.view.centre;
            taken = true;
        }
        if let Some(open) = live {
            self.zoom = (self.reported).follow(open, mirror.orientation, self.zoom);
        }
        taken
    }

    /// A way in moved the zoom from `before` to Fit ([`opening::fit_view`](crate::opening::fit_view)): what the zoom's live
    /// region said goes with it, so a zoom back to that scale is said again. A way in that
    /// kept the zoom, its photo staying, keeps it.
    pub(crate) fn fitted_from(&mut self, before: zoom::Zoomed) {
        if self.zoom != before {
            self.zoom_said.clear();
        }
    }

    /// Where `step` takes the photo's zoom in the room the Viewer last gave it; None with no
    /// photo live, or where the step has nowhere to go.
    pub(crate) fn zoom_to_step(&self, step: zoom::ZoomStep) -> Option<zoom::Zoomed> {
        self.zoom.step(step, self.room.as_ref()?)
    }
}
