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

//! The Viewer's moved frame (decision 181; `docs/gui.md`, The Viewer's states): what a
//! geometry drag's placement of the last frame ([`Moved`]) takes to draw.
//!
//! A placement gives the four corners of the frame, its pixels' rectangle, as points of the
//! step's output image at full resolution. The frame is drawn through the homography
//! between the two ([`Lie`]), so the Viewer knows no geometry: the four-point solve
//! ([`crate::viewport::homography()`]) and the view's own fit ([`viewport::moved_shown`]) are
//! all it needs. Moved, a frame is never a `Frame` of its own: the mirror holds the
//! placement beside the frame it names ([`Frame::moved`]).
//!
//! The layer of the whole photo, the frame at Fit or the overview under a zoomed detail,
//! fills the step's whole output by the placement's outline of the photo ([`layers`]):
//! black outside it, as the exact frame is, and the frame's nearest pixels where the frame
//! does not reach inside it, until the next exact frame lands.

use apertrust_engine::session::Frame;
use apertrust_engine::view::{FramePlace, Moved, Placement};

use crate::viewport::{self, Matrix, Shown, homography, inverse, multiply};

/// Where a frame's pixels lie in the output image at full resolution of the step its
/// placement is for: a map from a frame pixel to a point of that image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lie {
    /// How many commands the step includes, as `Frame::through` counts them.
    pub step: u64,
    /// The step's output image at full resolution, as `Values::extent` is for it.
    pub extent: [u32; 2],
    pub map: Matrix,
}

/// The corners of a rectangle of `size`, its corner at the origin: top left first and
/// clockwise, as a placement gives a frame's.
fn rectangle(size: [u32; 2]) -> [[f64; 2]; 4] {
    let [width, height] = size.map(f64::from);
    [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]
}

/// The corners of a frame of `size` pixels at `place`, in its own step's output image at
/// full resolution, as the engine gives them where a frame has no placement: the whole
/// photo's for a frame of all of it, a detail's region else.
fn own_corners(place: &FramePlace, size: [u32; 2]) -> [[f64; 2]; 4] {
    let whole = rectangle(place.extent);
    if place.origin == [0, 0]
        && viewport::at_scale(place.extent, place.scale) == size.map(f64::from)
    {
        return whole;
    }
    let scale = place.scale.max(f64::MIN_POSITIVE);
    let [x, y] = place.origin.map(|at| f64::from(at) / scale);
    let [width, height] = size.map(|side| f64::from(side) / scale);
    [
        [x, y],
        [x + width, y],
        [x + width, y + height],
        [x, y + height],
    ]
}

impl Lie {
    /// The lie of the pixels of a frame of `size` that `moved` places. `None` where its
    /// corners make no map.
    pub fn placed(moved: &Moved, size: [u32; 2]) -> Option<Lie> {
        Some(Lie {
            step: moved.through,
            extent: moved.extent,
            map: homography(rectangle(size), moved.corners)?,
        })
    }

    /// The lie of `frame` at its own step, where no placement moves it.
    fn own(frame: &Frame) -> Option<Lie> {
        let size = [frame.width, frame.height];
        Some(Lie {
            step: frame.through,
            extent: frame.place.extent,
            map: homography(rectangle(size), own_corners(&frame.place, size))?,
        })
    }

    /// The lie of `frame` at the newest step it is placed for, else at its own.
    pub fn of(frame: &Frame) -> Option<Lie> {
        match &frame.moved {
            Some(moved) => Lie::placed(moved, [frame.width, frame.height]),
            None => Lie::own(frame),
        }
    }

    /// This lie, of an older frame at the step `from` is for, carried to the step `to` is
    /// for, where `from` and `to` are one newer frame's lies at the two steps: the
    /// homography between them takes the output image of the first step to that of the
    /// second, and both frames are images of one plane, so it moves the older frame exactly.
    /// `None` where it has no inverse.
    pub fn carried(&self, from: &Lie, to: &Lie) -> Option<Lie> {
        let between = multiply(&to.map, &inverse(&from.map)?);
        Some(Lie {
            step: to.step,
            extent: to.extent,
            map: multiply(&between, &self.map),
        })
    }

    /// How the lie draws in the view `placement` shows, only where the frame reaches, so
    /// what is under it shows elsewhere.
    pub fn shown(&self, placement: &Placement) -> Option<Shown> {
        viewport::moved_shown(&self.map, self.extent, placement, None)
    }
}

/// What the Viewer draws of `frame` where its placement moves it, in the view `placement`
/// shows: the overview under it, where the frame is a zoomed detail, moved by its own
/// corners, then the frame. The whole photo's layer, the overview or else the frame, fills
/// the step's output by the placement's outline. `None` where the frame has no placement or
/// it makes no map: the frame is then drawn where it lies ([`crate::viewer::photo_layers`]).
pub fn layers(frame: &Frame, placement: &Placement) -> Option<(Option<Shown>, Shown)> {
    let moved = frame.moved.as_ref()?;
    let lie = Lie::placed(moved, [frame.width, frame.height])?;
    // The frame is of the whole photo where the placement gives no overview's corners.
    let whole = moved.overview.is_none().then_some(moved.outline);
    let shown = viewport::moved_shown(&lie.map, lie.extent, placement, whole)?;
    let under = match (&frame.overview, moved.overview) {
        (Some(overview), Some(corners)) => {
            let map = homography(rectangle([overview.width, overview.height]), corners)?;
            let outline = Some(moved.outline);
            Some(viewport::moved_shown(
                &map,
                moved.extent,
                placement,
                outline,
            )?)
        }
        // A detail the session placed with no corners for its overview: as it lies.
        (Some(overview), None) => Some(viewport::overview_shown(
            [overview.width, overview.height],
            placement,
        )),
        (None, _) => None,
    };
    Some((under, shown))
}

#[cfg(test)]
mod tests;
