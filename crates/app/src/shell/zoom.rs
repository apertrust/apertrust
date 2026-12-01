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

/// The photo's zoom as the shell keeps it (decision 99; `docs/gui.md`, The zoom): the
/// zoom and its retained centre, the room the Viewer gave the photo, the gesture under way,
/// the orientation last reported, where the pointer was, the position marks, and what its
/// live region says. None of it is kept in settings.
pub(crate) struct ZoomView {
    /// The photo's zoom and its retained centre (`docs/gui.md`, The zoom's centre): Fit as
    /// the app starts and on a way in
    /// ([`opening::fit_view`](crate::opening::fit_view)), carried to another photo as the
    /// session reports it ([`Shell::follow_photo`]), never kept in settings. What is drawn
    /// is placed from it, never stored back.
    pub(crate) zoomed: zoom::Zoomed,
    /// The live photo and the room the Viewer gave it at the last frame, which the zoom's
    /// steps and edges follow; None with no photo live.
    pub(crate) room: Option<zoom::Room>,
    /// The smooth zoom or pinch under way: its unsnapped scale.
    pub(crate) gesture: zoom::Gesture,
    /// The photo last seen live and its orientation as last reported, which a turn maps
    /// the retained centre from ([`Shell::follow_photo`]).
    pub(crate) reported: zoom::Reported,
    /// The photo area, in points, where the pointer was over it at the last frame: the
    /// zoom's keys zoom about the pointer there (`docs/gui.md`, Zooming).
    pub(crate) pointed: Option<egui::Rect>,
    /// When the position marks show (`docs/gui.md`, Where the view is).
    pub(crate) marks: zoom::Marks,
    /// What the zoom's live region says: the scale after the last key, gesture or middle
    /// click that zoomed (`docs/gui.md`, The zoom by keyboard and to screen readers).
    pub(crate) said: String,
}

impl Default for ZoomView {
    /// Fit, with no photo live and nothing said.
    fn default() -> ZoomView {
        ZoomView {
            zoomed: zoom::Zoomed::FIT,
            room: None,
            gesture: zoom::Gesture::default(),
            reported: zoom::Reported::default(),
            pointed: None,
            marks: zoom::Marks::default(),
            said: String::new(),
        }
    }
}

impl Shell {
    /// Moves the photo's zoom by `step`, where it has somewhere to go, keeping the screen
    /// point `about` still, in physical pixels from the photo area's centre; a gesture
    /// under way ends.
    pub(crate) fn zoom_to(&mut self, step: zoom::ZoomStep, about: egui::Vec2) {
        if let Some(room) = self.zoom.room
            && let Some(zoomed) = self.zoom.zoomed.step_about(step, about, &room)
        {
            self.zoom.zoomed = zoomed;
            self.zoom.gesture.end();
        }
    }

    /// Has the zoom's live region say the scale now shown: after a key, a gesture, a middle
    /// click or a zoom-menu choice that lands elsewhere than its item names.
    pub(crate) fn say_zoom(&mut self, ctx: &egui::Context) {
        let label = self.zoom.zoomed.label_in(self.zoom.room.as_ref());
        self.zoom.said = components::zoom_label(ctx, label);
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
        let before = self.zoom.zoomed;
        self.zoom_to(step, egui::Vec2::ZERO);
        if self.zoom.zoomed == before {
            return;
        }
        let shown = self.zoom.zoomed.label_in(self.zoom.room.as_ref());
        match action {
            ViewerBarAction::Zoom(named) if named == shown => self.zoom.said.clear(),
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
        if live.is_none_or(|open| self.zoom.reported.unseen(open))
            && let Some(told) = &mirror.view
            && answers(told)
            && self.zoom.zoomed.view() == asked.1
        {
            self.zoom.zoomed.centre = told.view.centre;
            taken = true;
        }
        if let Some(open) = live {
            self.zoom.zoomed =
                (self.zoom.reported).follow(open, mirror.orientation, self.zoom.zoomed);
        }
        taken
    }

    /// A way in moved the zoom from `before` to Fit ([`opening::fit_view`](crate::opening::fit_view)): what the zoom's live
    /// region said goes with it, so a zoom back to that scale is said again. A way in that
    /// kept the zoom, its photo staying, keeps it.
    pub(crate) fn fitted_from(&mut self, before: zoom::Zoomed) {
        if self.zoom.zoomed != before {
            self.zoom.said.clear();
        }
    }

    /// Where `step` takes the photo's zoom in the room the Viewer last gave it; None with no
    /// photo live, or where the step has nowhere to go.
    pub(crate) fn zoom_to_step(&self, step: zoom::ZoomStep) -> Option<zoom::Zoomed> {
        self.zoom.zoomed.step(step, self.zoom.room.as_ref()?)
    }
}
