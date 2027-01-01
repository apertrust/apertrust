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

use apertrust_engine::session::Frame;
use apertrust_engine::view::{Moved, Placement};

use crate::viewport::{self, Matrix, Shown, homography};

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

    /// How the lie draws in the view `placement` shows.
    pub fn shown(&self, placement: &Placement) -> Option<Shown> {
        viewport::moved_shown(&self.map, self.extent, placement)
    }
}

/// What the Viewer draws of `frame` where its placement moves it, in the view `placement`
/// shows: the overview under it, where the frame is a zoomed detail, moved by its own
/// corners, then the frame. `None` where the frame has no placement or it makes no map: the
/// frame is then drawn where it lies ([`crate::viewer::photo_layers`]).
pub fn layers(frame: &Frame, placement: &Placement) -> Option<(Option<Shown>, Shown)> {
    let moved = frame.moved.as_ref()?;
    let shown = Lie::placed(moved, [frame.width, frame.height])?.shown(placement)?;
    let under = match (&frame.overview, moved.overview) {
        (Some(overview), Some(corners)) => {
            let map = homography(rectangle([overview.width, overview.height]), corners)?;
            Some(viewport::moved_shown(&map, moved.extent, placement)?)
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
