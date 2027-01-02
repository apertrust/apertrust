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

//! The zoomed view (decision 99; `docs/engine.md`, The zoomed view): the zoom and centre a
//! client asks the session to show ([`View`]), where they place the photo in the bounds of
//! the last `Resize` ([`place`]), where a frame lies in the photo ([`FramePlace`]), and
//! where a geometry drag's step places the last frame ([`Moved`], decision 181).
//!
//! [`place`] is pure and the one placement the session and every client use, so they never
//! disagree on a scale, a rounding or a clamp. A client works out a resize at Fill, or the
//! centre a pan reaches, without a round trip.
//!
//! Built: the view, its placement and the frame's place; past Fit, the region the detail
//! pipeline renders at the scale rendered ([`rendered`]), the visible rectangle with its
//! margin, and whether a pan stays inside it ([`covers`]); a centre mapped through a turn
//! or a flip of the photo ([`reoriented`]); a geometry drag's placement of the last frame.

use serde::{Deserialize, Serialize};

use crate::pipeline::{at_scale, fit_scale};

/// The most a view enlarges the photo: 1600%, sixteen physical pixels a photo pixel.
pub const MAX_FACTOR: f32 = 16.0;

/// How far a side of the visible rectangle may fall short of the image's and still count as
/// the whole of it: what rounding leaves where the photo fits the bounds exactly.
const WHOLE: f64 = 1e-6;

/// The zoom a client asks for (decision 99).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ViewScale {
    /// Half of Fit: the fitted frame, which the client draws at half, an exact 2:1 box; the
    /// engine renders nothing more for it.
    Small,
    /// The whole photo in the bounds, never above 100%: `pipeline::fit`'s scale.
    Fit,
    /// The bounds filled: the larger of the bounds' ratios to the photo's sides, so the
    /// photo's other side is cropped; never below Fit nor above [`MAX_FACTOR`].
    Fill,
    /// Physical pixels per photo pixel, 1.0 being 100%: one photo pixel per physical pixel.
    /// Clamped to Fit and [`MAX_FACTOR`]; one not finite or not above 0 is Fit. JSON holds
    /// no factor that is not finite, and one past an `f32`, `1e39`, is refused as it is read.
    #[serde(deserialize_with = "apertrust_base::wire::finite")]
    Factor(f32),
}

/// The zoom and its centre a client asks the session to show
/// ([`crate::session::Command::View`]): one view per session, shared by its clients.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub scale: ViewScale,
    /// The point shown at the bounds' centre, in the photo's coordinates: 0 to 1 across the
    /// photo as export renders it, after every geometry, (0, 0) its top left, x to the right
    /// and y down; the colour pickers' coordinates (decision 79).
    #[serde(deserialize_with = "apertrust_base::wire::finite")]
    pub centre: [f32; 2],
}

impl Default for View {
    /// Fit, centred.
    fn default() -> View {
        View {
            scale: ViewScale::Fit,
            centre: [0.5, 0.5],
        }
    }
}

impl View {
    /// The view as the session holds it and [`place`] reads it: a factor not finite or not
    /// above 0 taken as Fit, one above [`MAX_FACTOR`] as that; each coordinate of the centre
    /// clamped to 0 to 1, one not finite taken as 0.5.
    pub fn normalized(self) -> View {
        let scale = match self.scale {
            ViewScale::Factor(factor) if !(factor.is_finite() && factor > 0.0) => ViewScale::Fit,
            ViewScale::Factor(factor) => ViewScale::Factor(factor.min(MAX_FACTOR)),
            scale => scale,
        };
        let centre = (self.centre).map(|at| {
            if at.is_finite() {
                at.clamp(0.0, 1.0)
            } else {
                0.5
            }
        });
        View { scale, centre }
    }
}

/// Where a view places the photo in the bounds: [`place`]'s answer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// Physical pixels per photo pixel on screen: the fitted scale at Fit, half of it at
    /// Small, the larger ratio at Fill, else the factor; but for Small, clamped to the
    /// fitted scale and [`MAX_FACTOR`].
    pub shown: f64,
    /// The scale the engine renders at: `min(shown, 1)`, and the fitted scale at Fit and
    /// Small. Above 1 the client enlarges the frame.
    pub render: f64,
    /// The output image at `render`: the extent at that scale, each side rounded and at
    /// least 1, as `pipeline::fit` rounds; at Fit, the frame's size.
    pub size: [u32; 2],
    /// The visible rectangle in output pixels at `render`: x, y, width and height. It lies
    /// inside `size`, and is the whole image on an axis where the photo at `shown` fits the
    /// bounds, and at Fit and Small.
    pub visible: [f64; 4],
    /// The view's centre, clamped so `visible` never passes the photo's edges: 0.5 on an
    /// axis where the photo fits the bounds.
    pub centre: [f32; 2],
}

/// Where `view` places the photo whose output image is `extent` at full resolution
/// (`Values::extent`) in `bounds`, the last `Resize`'s physical pixels: the scale shown,
/// the scale rendered, the image at it, the visible rectangle and the centre clamped
/// (decision 99). At Fit it agrees with `Values::viewport_size`.
pub fn place(extent: [u32; 2], bounds: (u32, u32), view: &View) -> Placement {
    let view = view.normalized();
    let extent = extent.map(|side| side.max(1));
    let fitted = fit_scale((extent[0], extent[1]), bounds);
    let shown = match view.scale {
        ViewScale::Small => fitted / 2.0,
        ViewScale::Fit => fitted,
        ViewScale::Fill => {
            let ratio = |bound: u32, side: u32| f64::from(bound) / f64::from(side);
            let fill = ratio(bounds.0, extent[0]).max(ratio(bounds.1, extent[1]));
            fill.clamp(fitted, f64::from(MAX_FACTOR))
        }
        ViewScale::Factor(factor) => f64::from(factor).clamp(fitted, f64::from(MAX_FACTOR)),
    };
    let render = match view.scale {
        ViewScale::Small | ViewScale::Fit => fitted,
        ViewScale::Fill | ViewScale::Factor(_) => shown.min(1.0),
    };
    let size = at_scale(extent, render);
    let mut visible = [0.0, 0.0, f64::from(size[0]), f64::from(size[1])];
    let mut centre = [0.5; 2];
    if matches!(view.scale, ViewScale::Fill | ViewScale::Factor(_)) {
        for (axis, bound) in [bounds.0, bounds.1].into_iter().enumerate() {
            let side = f64::from(size[axis]);
            // The bounds' side in output pixels at `render`: the whole image where the photo
            // fits it, and where empty bounds at Fill leave it not a number.
            let seen = f64::from(bound) / shown * render;
            if seen.is_nan() || seen + WHOLE >= side {
                continue;
            }
            let half = seen / side / 2.0;
            let at = f64::from(view.centre[axis]).clamp(half, 1.0 - half);
            centre[axis] = at as f32;
            visible[axis] = (at * side - seen / 2.0).clamp(0.0, side - seen);
            visible[axis + 2] = seen;
        }
    }
    Placement {
        shown,
        render,
        size,
        visible,
        centre,
    }
}

/// Where a frame lies in the photo (decision 99), so a client draws it in place, pans it
/// and marks a pick on it: `Frame::place`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FramePlace {
    /// The scale the frame was rendered at, at most 1: the output image at it is `extent`
    /// at that scale, each side rounded, as [`Placement::size`] is. The fitted scale,
    /// [`place`]'s `render` at Fit, for a frame of the whole photo; the detail's, the
    /// view's `render`, past Fit; through a geometry drag at Fit, the scale held
    /// (decision 16). Kept in `f64`, as the pipe rounds with it, so a client
    /// rounds to the frame's own size.
    pub scale: f64,
    /// The frame's top-left corner in the output image at `scale`, in pixels: (0, 0) at Fit.
    pub origin: [u32; 2],
    /// The output image at full resolution, as `Values::extent`.
    pub extent: [u32; 2],
}

impl FramePlace {
    /// The place of a frame of the whole photo, its output image `extent` at full
    /// resolution, fitted in `bounds`: [`place`]'s at Fit.
    pub(crate) fn fitted(extent: [u32; 2], bounds: (u32, u32)) -> FramePlace {
        let fitted = place(extent, bounds, &View::default());
        FramePlace {
            scale: fitted.render,
            origin: [0, 0],
            extent,
        }
    }

    /// The place of a frame of the whole photo, its output image `extent` at full
    /// resolution, rendered at `scale`, a geometry drag's held scale (decision 16), which a
    /// client draws resampled to the fitted size.
    pub(crate) fn held(extent: [u32; 2], scale: f64) -> FramePlace {
        FramePlace {
            scale,
            origin: [0, 0],
            extent,
        }
    }

    /// The place of a detail frame of `region`, x, y, width and height of the output
    /// image `extent` at full resolution at `scale`, rendered at that scale.
    pub(crate) fn detail(extent: [u32; 2], region: [u32; 4], scale: f64) -> FramePlace {
        FramePlace {
            scale,
            origin: [region[0], region[1]],
            extent,
        }
    }
}

/// Where a geometry drag's step places the last frame the session published (decision
/// 181): `Event::Moved`, and `Frame::moved` on a frame that lands while a newer step of
/// the drag waits. A client draws that frame moved, as a projective quad, until the exact
/// frame of a later step lands; it is never a frame of its own, and never the view's last
/// word.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Moved {
    /// How many commands the step it answers includes, as `Frame::through` counts them.
    pub through: u64,
    /// The `through` of the published frame it moves: a client ignores a placement of a
    /// frame it does not show.
    pub frame: u64,
    /// The step's output image at full resolution, as `Values::extent` is for it, which a
    /// client fits as it fits any extent.
    pub extent: [u32; 2],
    /// The frame's corners, top left, top right, bottom right and bottom left, as points of
    /// the step's output image at full resolution: not clamped to it, so a rotated frame's
    /// lie outside.
    pub corners: [[f64; 2]; 4],
    /// Zoomed past Fit, the whole photo's corners the same way, where the overview beside
    /// the detail is drawn; `None` at Fit.
    pub overview: Option<[[f64; 2]; 4]>,
    /// Where the photo's own edges land in the step's output image at full resolution,
    /// unclamped: the corners of the input of the step's last run of projective geometries,
    /// top left first, mapped through it. An Orientation turn or mirror in the run changes
    /// where they start and which way they wind. A client draws black outside it, as the
    /// exact frame has it, and the frame's nearest pixels where the frame does not reach
    /// inside it. One for the frame and the overview alike, which share that image.
    pub outline: [[f64; 2]; 4],
    /// While an Adjust photo mode is on, its marks as the step gives them, mapped as
    /// `Event::PhotoMode`'s are, 0 to 1 across the step's output image, so the marks move
    /// with the photo; empty otherwise.
    pub marks: Vec<apertrust_tools::photo_modes::Mark>,
}

/// The placement of `view` of the photo whose output image is `extent` at full resolution
/// in `bounds` where the detail pipeline renders it (decision 99): past Fit, at the scale
/// [`Placement::render`] gives, Fill's, 50% or a pinch's below 100%, 1 from 100% on;
/// `None` where the view renders at Fit: at Fit and Small, at Fill or a factor whose image
/// is the fitted frame's size, and from 100% on where the photo fits the bounds at 100%,
/// whose fitted frame is it at 100% already. Above 100% the engine renders at 1, and the
/// client enlarges the frame.
pub fn zoomed(extent: [u32; 2], bounds: (u32, u32), view: &View) -> Option<Placement> {
    let placed = place(extent, bounds, view);
    let fitted = place(extent, bounds, &View::default());
    // A factor a rounding above Fit, as an `f32` of the fitted scale is, renders the
    // fitted frame's pixels.
    (placed.render > fitted.render && placed.size != fitted.size).then_some(placed)
}

/// darktable's `darkroom/ui/anticipate_move`: how much larger than the visible rectangle,
/// on each side, the detail renders, so a pan inside the margin renders nothing; the
/// default of the setting `viewer.anticipate_move`, which goes from 1.0 to 2.0.
pub const ANTICIPATE_MOVE: f64 = 1.2;

/// The grid, in output pixels at the rendered scale, the rendered region's sides and its
/// corner are snapped to (decision 99).
pub const GRID: u32 = 64;

/// The region the detail renders for `placement` (decision 99): x, y, width and height of
/// the output image at `placement.render`, holding the visible rectangle with a margin, so
/// a pan inside it renders nothing ([`covers`]).
///
/// - Its size on each axis is the visible side times `anticipate` (1.0 to 2.0, else
///   [`ANTICIPATE_MOVE`]), rounded up to a multiple of [`GRID`], but at least the visible
///   side rounded outward from any place, and at most the image's side. It depends on the
///   visible size alone, so every region of a view's size is the same size, and a pan
///   past it updates the detail's plan in place.
/// - It is centred on the visible rectangle, then moved, never shrunk, to lie inside the
///   image, its corner on the grid where the image and the visible rectangle allow.
/// - Where its pixels pass `limit_pixels`, the largest RGBA `f32` image the GPU binds, or
///   fewer where the detail's plan binds more a pixel, as demosaic's images over a mosaic
///   grown by its reach do, `anticipate` shrinks towards 1.0 until they fit; `None` where
///   they pass it even at 1.0, as the fitted viewport is refused above one binding.
pub fn rendered(placement: &Placement, anticipate: f64, limit_pixels: u64) -> Option<[u32; 4]> {
    let anticipate = if anticipate.is_finite() {
        anticipate.clamp(1.0, 2.0)
    } else {
        ANTICIPATE_MOVE
    };
    let grid = f64::from(GRID);
    let sides = |anticipate: f64| {
        [0, 1].map(|axis| {
            let (seen, whole) = (placement.visible[axis + 2], placement.size[axis]);
            let grown = ((seen * anticipate - WHOLE) / grid).ceil() * grid;
            // The visible side rounded outward, wherever its corner lies.
            let least = (seen - WHOLE).ceil() + 1.0;
            (grown.max(least) as u32).min(whole)
        })
    };
    // A hundredth of the margin at a time, down to none.
    let steps = ((anticipate - 1.0) * 100.0).ceil() as u32;
    let [width, height] = (0..=steps)
        .rev()
        .map(|step| sides(1.0 + (anticipate - 1.0) * f64::from(step) / f64::from(steps.max(1))))
        .find(|[width, height]| u64::from(*width) * u64::from(*height) <= limit_pixels)?;
    let corner = |axis: usize, side: u32| {
        let (start, seen) = (placement.visible[axis], placement.visible[axis + 2]);
        let room = f64::from(placement.size[axis] - side);
        let side = f64::from(side);
        // The corners that hold the visible rectangle rounded outward, inside the image.
        let low = ((start + seen - WHOLE).ceil() - side).max(0.0);
        let high = (start + WHOLE).floor().min(room).max(low);
        let centred = start + seen / 2.0 - side / 2.0;
        let [first, last] = [(low / grid).ceil() * grid, (high / grid).floor() * grid];
        let at = if first <= last {
            ((centred / grid).round() * grid).clamp(first, last)
        } else {
            centred.round().clamp(low, high)
        };
        at as u32
    };
    Some([corner(0, width), corner(1, height), width, height])
}

/// Whether `region`, x, y, width and height in output pixels, holds `visible`, a
/// [`Placement::visible`] at the same scale: a pan whose visible rectangle the detail's
/// region holds renders nothing (decision 99).
pub fn covers(region: [u32; 4], visible: [f64; 4]) -> bool {
    let [x, y, width, height] = region.map(f64::from);
    let [left, top, seen_width, seen_height] = visible;
    left + WHOLE >= x
        && top + WHOLE >= y
        && left + seen_width <= x + width + WHOLE
        && top + seen_height <= y + height + WHOLE
}

/// The photo's orientation, as Orientation's settings give it (`apertrust_tools::processing::orientation`):
/// darktable's `dt_image_orientation_t`, flip x, flip y and swap xy, applied to the unturned
/// image in that order (`flip.c`, `distort_transform`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orientation {
    pub flip_x: bool,
    pub flip_y: bool,
    pub swap_xy: bool,
}

impl Orientation {
    /// The orientation of darktable's flip `bits`.
    pub fn from_bits(bits: u8) -> Orientation {
        use apertrust_tools::processing::orientation::{FLIP_X, FLIP_Y, SWAP_XY};
        Orientation {
            flip_x: bits & FLIP_X != 0,
            flip_y: bits & FLIP_Y != 0,
            swap_xy: bits & SWAP_XY != 0,
        }
    }

    /// The orientation Orientation's option `choice` shows the photo of `image` in, the
    /// photo's own at auto (`apertrust_tools::processing::orientation::shown_bits`).
    pub fn shown(choice: u32, image: &apertrust_plugin::ImageContext) -> Orientation {
        Orientation::from_bits(apertrust_tools::processing::orientation::shown_bits(
            choice, image,
        ))
    }

    /// Where this orientation shows the point `at` of the unturned image, 0 to 1 across and
    /// down.
    pub fn forward(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let x = if self.flip_x { 1.0 - x } else { x };
        let y = if self.flip_y { 1.0 - y } else { y };
        if self.swap_xy { [y, x] } else { [x, y] }
    }

    /// The point of the unturned image this orientation shows at `at`: [`Self::forward`]
    /// undone, the axes swapped back, then the flips.
    pub fn backward(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [x, y] = if self.swap_xy { [y, x] } else { [x, y] };
        let x = if self.flip_x { 1.0 - x } else { x };
        let y = if self.flip_y { 1.0 - y } else { y };
        [x, y]
    }
}

/// The centre `c`, in the photo's coordinates as orientation `from` shows it, mapped to
/// orientation `to`, so it stays on the same point of the scene: back to the unturned
/// image through `from`, then forward through `to`. Not clamped: [`place`] keeps it inside
/// the edges. The session maps its view through a turn of the photo with it, and a client
/// its own centre, so the two never disagree (decision 99).
pub fn reoriented(c: [f32; 2], from: Orientation, to: Orientation) -> [f32; 2] {
    to.forward(from.backward(c))
}

#[cfg(test)]
mod tests;
