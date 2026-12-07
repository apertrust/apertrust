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

//! An Adjust photo mode's gestures and marks (decision 124; `docs/cursors.md`, Photo
//! modes): a press on the photo a client sends to the photo mode on, where its tool reads
//! it, and the tool's controls on the photo, which a client draws. The engine's session
//! maps the points between the photo as the viewport shows it and the photo mode's
//! operation, and calls the tool's pure [`crate::ProcessingTool::gesture`] and
//! [`crate::ProcessingTool::marks`]; plain data, so they move into the protocol unchanged.

use serde::{Deserialize, Serialize};

use crate::definition::{AdjustDef, Gesture};

/// A gesture on the photo for the Adjust photo mode on, as a client sends it: its points 0
/// to 1 across the photo as the viewport shows it with the photo mode on, uncropped while
/// Straighten is, at every zoom, (0, 0) its top left; outside 0 to 1 over the Viewer around
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum PhotoGesture {
    /// A drag from the press, `from`, to the pointer now, `to`: each step of it while held,
    /// and its release. `secondary` for the secondary press: the right press, Control and
    /// the press on the Mac, a long press on touch. `keys` the keys held at the press,
    /// sent with each step; the session keeps the press's for the whole drag.
    Drag {
        #[serde(deserialize_with = "apertrust_base::wire::finite")]
        from: [f32; 2],
        #[serde(deserialize_with = "apertrust_base::wire::finite")]
        to: [f32; 2],
        secondary: bool,
        #[serde(default)]
        keys: Keys,
    },
}

/// The keys held as a drag was pressed, which its tool reads for the whole drag whatever
/// they do after, as darktable's `button_pressed` sets `shift_hold` and `ctrl_hold` and
/// `button_released` clears them (`crop.c:1909-1910`, `1861-1862`): Shift, and `command`,
/// Ctrl, or Cmd on the Mac (decision 105), where a Control-press is the secondary one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    pub shift: bool,
    pub command: bool,
}

/// For a client: a drag that draws a line ([`AdjustDef::draws_line`]), as Straighten's
/// right-drag, is sent at its release as a drag of no length, its end at its press, where
/// it is shorter than this on the screen, so it changes nothing; its steps before are sent
/// as they are.
pub use apertrust_color::perspective::LEAST_LINE;

impl AdjustDef {
    /// Whether it takes `gesture`, as its declaration lists the gestures of each press: a
    /// drag where the press's list holds [`Gesture::Area`] or [`Gesture::Shape`].
    pub fn takes(&self, gesture: &PhotoGesture) -> bool {
        let PhotoGesture::Drag { secondary, .. } = gesture;
        (self.listed(*secondary).iter())
            .any(|taken| matches!(taken, Gesture::Area | Gesture::Shape))
    }

    /// Whether a drag of the press, the secondary one where `secondary` says, draws a
    /// line, its list holding [`Gesture::Shape`] and no [`Gesture::Area`]: a line shorter
    /// than [`LEAST_LINE`] changes nothing.
    pub fn draws_line(&self, secondary: bool) -> bool {
        let listed = self.listed(secondary);
        listed.contains(&Gesture::Shape) && !listed.contains(&Gesture::Area)
    }

    /// The gestures of the press, the secondary one where `secondary` says.
    fn listed(&self, secondary: bool) -> &'static [Gesture] {
        if secondary {
            self.secondary
        } else {
            self.gestures
        }
    }
}

/// A point of a gesture at the photo mode's operation, as the live frame plans it: 0 to 1
/// across its input and across its output, each at full resolution, mapped back from the
/// photo through every geometry after the operation and then through its own. A point no
/// geometry has a place for stays where the one before left it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct At {
    pub input: [f32; 2],
    pub output: [f32; 2],
}

/// A gesture as its tool reads it ([`crate::ProcessingTool::gesture`]): a [`PhotoGesture`]
/// with its points at the photo mode's operation, its press mapped once as it began, so
/// a step that changes the geometry leaves it where it was pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OperationGesture {
    /// A drag from the press to the pointer now, `secondary` for the secondary press,
    /// `done` for its release. `from` is the press measured in the operation as it is now,
    /// at the same distance in pixels from its centre as it was pressed; `pressed` the
    /// press as it was mapped then, which the values as the drag began describe, for what
    /// a tool decides once for the whole drag, as whether it moves a crop area. `keys` are
    /// those held at the press.
    Drag {
        from: At,
        pressed: At,
        to: At,
        secondary: bool,
        keys: Keys,
        done: bool,
    },
}

/// The photo mode's operation's input and output at full resolution, in pixels, as the
/// live frame plans them: what a tool measures a gesture's angles and lengths in, the
/// points of [`At`] being shares of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    pub input: [u32; 2],
    pub output: [u32; 2],
}

/// One of a tool's controls on the photo, as its [`crate::ProcessingTool::marks`] gives
/// it, 0 to 1 across its operation's output, and as the session sends it, mapped forward
/// through every geometry after the operation, 0 to 1 across the photo as the viewport
/// shows it with the photo mode on. A client draws every photo mode's marks with the
/// on-photo overlay, running no tool code (`docs/gui.md`, On-photo overlays).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub shape: Shape,
    pub style: Style,
    /// Whether a press on it grabs it: the move pointer over it.
    pub grabs: bool,
}

/// What a mark draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Shape {
    /// A straight line from one end to the other, with a circle at each, as Straighten's
    /// line while it is drawn.
    Line([[f32; 2]; 2]),
    /// A closed outline through its corners in order, as a crop area's.
    Outline(Vec<[f32; 2]>),
}

/// How a mark is drawn: the overlay's closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// The overlay's line, at its normal weight.
    Normal,
    /// A crop area: its outline the overlay's line, the photo outside it darkened, as
    /// darktable's `gui_post_expose` draws rotate and perspective's (`ashift.c:4130-4198`).
    Crop,
    /// A frame a press resizes by its corners and edges and moves from inside, as Crop's:
    /// its outline drawn as [`Style::Crop`]'s, the photo outside it darkened, with a handle
    /// at each corner and on each edge, as darktable's crop darkens and outlines its own
    /// (`crop.c:1528-1548`).
    Frame,
}

#[cfg(test)]
mod tests;
