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

use apertrust_plugin::PlaceStats;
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
        /// How near a frame's corner or edge a press grabs it, across and down, in the
        /// photo's shares at the zoom it was pressed at: darktable's 30 points
        /// (`crop.c:1688`, `1914`), the same a client's pointer reads ([`frame_grab`]).
        /// None where a client leaves it out.
        #[serde(default, deserialize_with = "apertrust_base::wire::finite")]
        border: [f32; 2],
    },
    /// A scroll for a reading Adjust photo mode that takes it ([`AdjustDef::scroll`],
    /// decision 139): `steps` notches, positive raising, each of `size`, at the pointer
    /// `at`, which moves the pointer's place there too, or with `None` at the fixed place.
    /// The wheel's or the trackpad's notches over the photo, or ↑ ↓ on the fixed place's
    /// mark. Each is one completed change, whatever its `done`.
    Scroll {
        #[serde(default, deserialize_with = "apertrust_base::wire::finite")]
        at: Option<[f32; 2]>,
        steps: i32,
        #[serde(default)]
        size: StepSize,
    },
}

/// How far one notch of a scroll on the photo moves, as the client's modifiers say (decision
/// 139): each tool that takes the scroll gives each size its own step, the Tone equalizer's
/// darktable's 0.25, 1 and 0.1 EV. A client maps its own keys onto it, so no tool reads a
/// platform's keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepSize {
    /// The plain scroll.
    #[default]
    Normal,
    /// Shift held, darktable's coarse step.
    Coarse,
    /// The sliders' fine key held, darktable's fine step.
    Fine,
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

/// Which part of a frame a press grabs, darktable's `_grab_region_t` (`crop.c:72-86`): an
/// edge, a corner of two, both edges of an axis, all four, which moves it, its centre, or
/// nothing, outside it ([`frame_grab`]). Also which edges a change moved, as crop's frame
/// maths read it (`processing::crop::frame`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameGrab(u8);

impl FrameGrab {
    /// Inside, off its edges: the move, darktable's `GRAB_CENTER`.
    pub const CENTRE: FrameGrab = FrameGrab(0);
    pub const LEFT: FrameGrab = FrameGrab(1);
    pub const TOP: FrameGrab = FrameGrab(2);
    pub const RIGHT: FrameGrab = FrameGrab(4);
    pub const BOTTOM: FrameGrab = FrameGrab(8);
    pub const TOP_LEFT: FrameGrab = FrameGrab(3);
    pub const TOP_RIGHT: FrameGrab = FrameGrab(6);
    pub const BOTTOM_RIGHT: FrameGrab = FrameGrab(12);
    pub const BOTTOM_LEFT: FrameGrab = FrameGrab(9);
    /// The left or the right edge: darktable's `GRAB_HORIZONTAL`.
    pub const HORIZONTAL: FrameGrab = FrameGrab(5);
    /// The top or the bottom edge: darktable's `GRAB_VERTICAL`.
    pub const VERTICAL: FrameGrab = FrameGrab(10);
    /// Every edge, a move under way: darktable's `GRAB_ALL`.
    pub const ALL: FrameGrab = FrameGrab(15);
    /// Outside the frame: darktable's `GRAB_NONE`.
    pub const NONE: FrameGrab = FrameGrab(16);

    /// Whether it holds any of `other`'s edges, darktable's `grab & other`.
    pub const fn holds(self, other: FrameGrab) -> bool {
        self.0 & other.0 != 0
    }

    /// Whether it is a corner or an edge, which a drag resizes from.
    pub const fn resizes(self) -> bool {
        self.0 != Self::CENTRE.0 && self.0 != Self::ALL.0 && self.0 != Self::NONE.0
    }
}

/// What a press at `point` grabs of the frame through `outline`'s corners, its box, darktable's
/// `_gui_get_grab` (`crop.c:1468-1500`): nothing outside it; inside, a corner or an edge
/// within `border` of it, across and down, an edge only nearer than half the frame, and
/// 0.45 of the frame each way while it is the whole photo, so its corners are easy to
/// reach; elsewhere inside, its centre. A client's pointer and its tool's drag read it
/// alike, so the two never disagree.
pub fn frame_grab(outline: &[[f32; 2]], [x, y]: [f32; 2], border: [f32; 2]) -> FrameGrab {
    let along = |axis: usize| outline.iter().map(move |corner| corner[axis]);
    let low = [0, 1].map(|axis| along(axis).fold(f32::INFINITY, f32::min));
    let high = [0, 1].map(|axis| along(axis).fold(f32::NEG_INFINITY, f32::max));
    let [clip_x, clip_y] = low;
    let [clip_w, clip_h] = [high[0] - low[0], high[1] - low[1]];
    if !(x >= clip_x && x <= clip_x + clip_w && y >= clip_y && y <= clip_y + clip_h) {
        return FrameGrab::NONE;
    }
    let whole = low == [0.0, 0.0] && [clip_w, clip_h] == [1.0, 1.0];
    let [h_border, v_border] = if whole { [0.45; 2] } else { border };
    let mut grab = 0;
    if x < clip_x + h_border && x - clip_x < 0.5 * clip_w {
        grab |= FrameGrab::LEFT.0;
    } else if x > clip_x + clip_w - h_border {
        grab |= FrameGrab::RIGHT.0;
    }
    if y < clip_y + v_border && y - clip_y < 0.5 * clip_h {
        grab |= FrameGrab::TOP.0;
    } else if y > clip_y + clip_h - v_border {
        grab |= FrameGrab::BOTTOM.0;
    }
    FrameGrab(grab)
}

/// For a client: a drag that draws a line ([`AdjustDef::draws_line`]), as Straighten's
/// right-drag, is sent at its release as a drag of no length, its end at its press, where
/// it is shorter than this on the screen, so it changes nothing; its steps before are sent
/// as they are.
pub use apertrust_color::perspective::LEAST_LINE;

impl AdjustDef {
    /// Whether it takes `gesture`, as its declaration lists the gestures of each press: a
    /// drag where the press's list holds [`Gesture::Area`] or [`Gesture::Shape`], and a
    /// scroll where it takes the scroll ([`Self::scroll`]). A mode that reads
    /// ([`Self::reads`]) takes no drag: its presses are its places, which a client sends as
    /// the pickers' `Point` and `Area` (decision 139).
    pub fn takes(&self, gesture: &PhotoGesture) -> bool {
        match gesture {
            PhotoGesture::Drag { secondary, .. } => {
                self.reads.is_none()
                    && (self.listed(*secondary).iter())
                        .any(|taken| matches!(taken, Gesture::Area | Gesture::Shape))
            }
            PhotoGesture::Scroll { .. } => self.scroll,
        }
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
    /// those held at the press, `border` the press's [`PhotoGesture::Drag`]'s in shares of
    /// the operation's input, as many of its pixels as of the photo's.
    Drag {
        from: At,
        pressed: At,
        to: At,
        secondary: bool,
        keys: Keys,
        border: [f32; 2],
        done: bool,
    },
    /// A scroll on a reading Adjust photo mode (decision 139): `steps` notches, positive
    /// raising, each of `size`, at the place whose newest reading is `reading`, the zone the
    /// tool sees there and no point. Each is one completed change.
    Scroll {
        reading: PlaceStats,
        steps: i32,
        size: StepSize,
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
    /// Words it shows centred in its outline, as Crop's frame its size over its aspect;
    /// none where a client leaves them out.
    #[serde(default)]
    pub label: Option<MarkLabel>,
    /// The tones it shows, as a reading Adjust photo mode's `Tone` and `Pin` read them
    /// (decision 139); none with no reading, and for every other mark.
    #[serde(default)]
    pub tones: Option<Tones>,
}

/// A tone a mark shows, in EV (decision 139): `before`, the zone at the place as it is,
/// and `after`, that zone with the tool's correction there. The overlay draws each as
/// darktable's cursor does, a grey of `(2^EV)^(1/2.2)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tones {
    pub before: f32,
    pub after: f32,
}

/// One place of a reading Adjust photo mode and what was read there, as
/// [`crate::ProcessingTool::marks`] reads it (decision 139).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceRead {
    pub place: Placed,
    /// `None` until read at this place, while the tool is off, or where the place misses
    /// the image.
    pub stats: Option<PlaceStats>,
}

/// Where a reading Adjust photo mode's place is, in its operation's output, 0 to 1 across
/// it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placed {
    /// The pointer's, over the photo: a client draws its mark at the live pointer
    /// ([`Shape::Pointer`]), so it needs no point.
    Pointer,
    /// A point a click fixed.
    Point([f32; 2]),
    /// An area a drag fixed, its corners clockwise from the top left as the photo shows
    /// it.
    Area([[f32; 2]; 4]),
}

/// A mark's words, a line each, top to bottom: each a message id a client translates and
/// its arguments, as `tool-crop-frame-size` with the frame's width and height.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkLabel {
    pub lines: Vec<MarkWords>,
}

/// One line of a [`MarkLabel`]: a message id and its numbers by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkWords {
    pub id: String,
    pub args: Vec<(String, f32)>,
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
    /// At the pointer while it is over the photo, drawn by a client where the pointer is
    /// now, so it never lags a round trip, the system pointer hidden (decision 139).
    Pointer,
    /// One point, as a fixed tone's.
    Point([f32; 2]),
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
    /// darktable's exposure cursor (`toneequal.c`, `gui_post_expose`), at a `Pointer`:
    /// the tone as it is and after the change from its [`Mark::tones`], the change as an
    /// arc, the zone its label (decision 139).
    Tone,
    /// A fixed tone, at a `Point`: its ring in the tone's grey and its label.
    Pin,
    /// A fixed range, an `Outline`: the pickers' area, dashed, its darkest to brightest
    /// zones its label.
    Range,
}

#[cfg(test)]
mod tests;
