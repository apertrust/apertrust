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

//! The Viewer's zoom (`docs/gui.md`, The zoom): a mode, Small, Fit or Fill, or a factor,
//! with the view's centre in the photo's coordinates. It is interface state, never the
//! edit's: no history step, nothing in settings, and undo leaves it.
//!
//! A mode is worked out again from the room each frame, so it follows the window; a
//! factor keeps its scale. The session is told the view (`Command::View`, decision 99),
//! and the app places the photo by the same pure function the session does
//! (`apertrust_engine::view::place`), so the two never disagree on a scale or a clamp.
//!
//! A zoom about the pointer, the keys', a wheel's notch, a pinch or middle-click's, keeps
//! the photo's point under it still ([`anchored`]), the centre then kept inside the edges by
//! the same placement. A notch and a gesture stop on Fit, 100% and 200% ([`notch`],
//! [`snapped`]), and never go below Fit.

use std::time::{Duration, Instant};

use apertrust_engine::session::{ControlValue, Values};
use apertrust_engine::view::{self, MAX_FACTOR, Placement, View, ViewScale};
pub use apertrust_engine::view::{Orientation, reoriented};
use apertrust_plugin::ImageContext;
use apertrust_tools::processing::orientation;
use apertrust_ui::components::{ViewerBarAction, Zoom};
use eframe::egui;

/// The Viewer's zoom: interface state, never the edit's (`docs/gui.md`, The zoom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoomed {
    pub scale: Scale,
    /// The view's centre, 0 to 1 across the photo as export renders it, (0, 0) its top
    /// left, as pickers take points; Small and Fit centre the photo.
    pub centre: [f32; 2],
}

/// The zoom's scale: a mode worked out from the room, or a factor that stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    /// Half of Fit.
    Small,
    /// The whole photo in the room, never above 1.
    Fit,
    /// The room covered, what overflows panned.
    Fill,
    /// Physical pixels per photo pixel, 1 being 100%.
    Factor(f32),
}

/// A move of the zoom, as an action or the zoom menu asks for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZoomStep {
    /// The next scale up, and down, in order of scale ([`step`]).
    In,
    Out,
    Fit,
    /// 100%, and from 100% back to Fit, as Z does.
    Hundred,
    /// That scale.
    To(Scale),
}

/// The photo and the room it is shown in, which a mode's scale and the edges follow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// The photo as the edit shows it, at full resolution (`Values::extent`).
    pub extent: [u32; 2],
    /// The room the photo frame leaves it, in physical pixels, as `Command::Resize` takes it.
    pub bounds: (u32, u32),
}

impl Room {
    /// Where `zoom` places the photo in the room, as the session places it.
    pub fn place(&self, zoom: &Zoomed) -> Placement {
        view::place(self.extent, self.bounds, &zoom.view())
    }

    /// Fit's scale and Fill's in this room, physical pixels per photo pixel.
    pub fn modes(&self) -> (f32, f32) {
        let at = |scale| {
            self.place(&Zoomed {
                scale,
                ..Zoomed::FIT
            })
            .shown as f32
        };
        (at(Scale::Fit), at(Scale::Fill))
    }
}

/// Whether the photo overflows the room on either axis where `placement` puts it, so it
/// can move: never at Fit or Small.
pub fn overflows(placement: &Placement) -> bool {
    let [_, _, width, height] = placement.visible;
    width < f64::from(placement.size[0]) || height < f64::from(placement.size[1])
}

impl Zoomed {
    /// The zoom a photo opens at: the whole photo, centred.
    pub const FIT: Zoomed = Zoomed {
        scale: Scale::Fit,
        centre: [0.5, 0.5],
    };

    /// The view the session is asked to render (decision 99).
    pub fn view(&self) -> View {
        let scale = match self.scale {
            Scale::Small => ViewScale::Small,
            Scale::Fit => ViewScale::Fit,
            Scale::Fill => ViewScale::Fill,
            Scale::Factor(factor) => ViewScale::Factor(factor),
        };
        View {
            scale,
            centre: self.centre,
        }
    }

    /// What the viewer bar's button shows in `room`: [`Self::label`], but Fit for a factor
    /// below Fit, which the room shows at Fit (decision 99).
    pub fn label_in(&self, room: Option<&Room>) -> Zoom {
        match (self.scale, room) {
            (Scale::Factor(factor), Some(room)) if factor < room.modes().0 => Zoom::Fit,
            _ => self.label(),
        }
    }

    /// What the viewer bar's button shows: the mode's word, or the factor as a percentage.
    pub fn label(&self) -> Zoom {
        match self.scale {
            Scale::Small => Zoom::Small,
            Scale::Fit => Zoom::Fit,
            Scale::Fill => Zoom::Fill,
            Scale::Factor(factor) => Zoom::Percent(f64::from(factor) * 100.0),
        }
    }

    /// The zoom after `step` in `room` about the view's centre, as the zoom menu's entries
    /// take it ([`Self::step_about`]).
    pub fn step(self, step: ZoomStep, room: &Room) -> Option<Zoomed> {
        self.step_about(step, egui::Vec2::ZERO, room)
    }

    /// The zoom after `step` in `room`, or None where it has nowhere to go: Zoom in at
    /// 1600% and Zoom out at Small. A scale keeps the screen point `about` still, in
    /// physical pixels from the photo area's centre, zero for the view's centre
    /// ([`Self::about`]); Fit and Small centre the photo. Z's step goes to 100%, and from
    /// 100% back to Fit.
    pub fn step_about(self, step: ZoomStep, about: egui::Vec2, room: &Room) -> Option<Zoomed> {
        let (fit, fill) = room.modes();
        let scale = match step {
            // From the scale shown, which a room grown past a factor clamps to Fit.
            ZoomStep::In | ZoomStep::Out => {
                let shown = room.place(&self).shown as f32;
                self::step(shown, step == ZoomStep::In, fit, fill)?
            }
            ZoomStep::Fit => Scale::Fit,
            ZoomStep::Hundred if self.scale == Scale::Factor(1.0) => Scale::Fit,
            ZoomStep::Hundred => Scale::Factor(1.0),
            // A factor below Fit shows at Fit (decision 99): it is Fit.
            ZoomStep::To(Scale::Factor(factor)) if factor < fit => Scale::Fit,
            ZoomStep::To(scale) => scale,
        };
        Some(self.about(scale, about, room))
    }

    /// The zoom at `scale` in `room`, keeping the screen point `about`, in physical pixels
    /// from the photo area's centre, on the same point of the photo ([`anchored`]), its
    /// centre then kept inside the edges as the session keeps it (decision 99). Fit and
    /// Small centre the photo.
    pub fn about(self, scale: Scale, about: egui::Vec2, room: &Room) -> Zoomed {
        let centre = match scale {
            Scale::Small | Scale::Fit => Zoomed::FIT.centre,
            Scale::Fill | Scale::Factor(_) => {
                let placed = room.place(&self);
                let to = room.place(&Zoomed { scale, ..self }).shown as f32;
                let from = placed.shown as f32;
                let centre = anchored(placed.centre, about, room.extent, from, to);
                room.place(&Zoomed { scale, centre }).centre
            }
        };
        Zoomed { scale, centre }
    }

    /// The zoom after the keys moved the view a `fraction` of the part shown in `direction`
    /// in `room` ([`panned`]), its centre kept inside the edges; the same where the photo
    /// does not overflow the room.
    pub fn stepped(self, direction: Direction, fraction: f32, room: &Room) -> Zoomed {
        let placed = room.place(&self);
        if !overflows(&placed) {
            return self;
        }
        self.centred(panned(&placed, direction, fraction), room)
    }

    /// The zoom moved just enough in `room` to show `mark`, in the photo's coordinates
    /// ([`revealed`]), its centre kept inside the edges.
    pub fn revealing(self, mark: egui::Rect, room: &Room) -> Zoomed {
        self.centred(revealed(&room.place(&self), mark), room)
    }

    /// The zoom with its centre at `centre`, kept inside the edges in `room` as the session
    /// keeps it.
    fn centred(self, centre: [f32; 2], room: &Room) -> Zoomed {
        Zoomed {
            centre: room.place(&Zoomed { centre, ..self }).centre,
            ..self
        }
    }

    /// The zoom after the photo moved by `delta` physical pixels in `room`, its centre kept
    /// inside the edges; the same where the photo does not overflow the room, as at Fit.
    pub fn panned(self, delta: egui::Vec2, room: &Room) -> Zoomed {
        let placed = room.place(&self);
        if !overflows(&placed) {
            return self;
        }
        let centre = moved(placed.centre, delta, room.extent, placed.shown as f32);
        self.centred(centre, room)
    }
}

/// A way the keys move a zoomed view (`docs/gui.md`, Panning).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// How far Alt with an arrow moves the view: a fifth of the part shown, darktable's
/// `move horizontal` and `move vertical` (`darkroom.c`, `_action_process_move`).
pub const PAN_STEP: f32 = 0.2;

/// The centre moved a `fraction` of the visible part in `direction` where `placement`
/// places the photo: the view, not the photo, moves that way. Not clamped:
/// [`Room::place`] keeps it inside the edges.
pub fn panned(placement: &Placement, direction: Direction, fraction: f32) -> [f32; 2] {
    let shown = |axis: usize| {
        let side = f64::from(placement.size[axis].max(1));
        (placement.visible[axis + 2] / side) as f32 * fraction
    };
    let [x, y] = placement.centre;
    match direction {
        Direction::Left => [x - shown(0), y],
        Direction::Right => [x + shown(0), y],
        Direction::Up => [x, y - shown(1)],
        Direction::Down => [x, y + shown(1)],
    }
}

/// The part of the photo `placement` shows on each axis, across then down, 0 to 1 across
/// the photo: the whole of it on an axis that fits.
pub fn visible(placement: &Placement) -> [egui::Rangef; 2] {
    [0, 1].map(|axis| {
        let side = f64::from(placement.size[axis].max(1));
        let start = placement.visible[axis];
        let end = start + placement.visible[axis + 2];
        egui::Rangef::new((start / side) as f32, (end / side) as f32)
    })
}

/// The centre that brings `mark`, in the photo's coordinates, inside the part of the photo
/// `placement` shows, moving it the least on each axis: a mark larger than the part shown
/// is centred on it. Not clamped: [`Room::place`] keeps it inside the edges.
pub fn revealed(placement: &Placement, mark: egui::Rect) -> [f32; 2] {
    let shown = visible(placement);
    let marks = [mark.x_range(), mark.y_range()];
    [0, 1].map(|axis| {
        let (part, mark) = (shown[axis], marks[axis]);
        let by = if mark.span() >= part.span() {
            mark.center() - part.center()
        } else if mark.min < part.min {
            mark.min - part.min
        } else if mark.max > part.max {
            mark.max - part.max
        } else {
            0.0
        };
        placement.centre[axis] + by
    })
}

/// The part of the photo `placement` shows on each axis where the photo overflows the room,
/// across then down, as the position marks span it: none on an axis that fits.
pub fn spans(placement: &Placement) -> [Option<egui::Rangef>; 2] {
    let parts = visible(placement);
    [0, 1].map(|axis| {
        let whole = placement.visible[axis + 2] >= f64::from(placement.size[axis]);
        (!whole).then_some(parts[axis])
    })
}

/// The id of the photo's focus stop while it is zoomed past Fit (`docs/gui.md`, The zoom
/// by keyboard and to screen readers), which keeps no keys of its own
/// ([`Focus::of`](crate::actions::Focus::of)).
pub fn photo_view_id() -> egui::Id {
    egui::Id::unique("photo-view")
}

/// When the position marks show (`docs/gui.md`, Where the view is): from a zoom or a move
/// of the view until [`Marks::LINGER`] after the last one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Marks {
    /// The zoom at the last frame.
    seen: Option<Zoomed>,
    /// When they go, in egui's time, seconds.
    until: f64,
}

impl Marks {
    /// How long they stay after the view last changed, in seconds.
    pub const LINGER: f64 = 1.0;

    /// Takes the zoom of the frame at `now`, egui's time in seconds, and returns how long
    /// the marks still show, None once they have gone. A zoom or a move since the frame
    /// before shows them again for [`Self::LINGER`]; the first frame's view shows none.
    pub fn update(&mut self, zoom: Zoomed, now: f64) -> Option<f64> {
        if self.seen.is_some_and(|seen| seen != zoom) {
            self.until = now + Self::LINGER;
        }
        self.seen = Some(zoom);
        (now < self.until).then_some(self.until - now)
    }
}

/// The photo the zoom's retained centre was last seen live on, and the orientation the
/// session last reported for it, its frame's (`docs/gui.md`, The zoom's centre).
#[derive(Clone, Copy, Debug, Default)]
pub struct Reported {
    /// The open that asked for the photo last seen live, and that orientation.
    live: Option<(u64, Orientation)>,
}

impl Reported {
    /// Whether the photo the open numbered `open` has not been seen live yet.
    pub fn unseen(&self, open: u64) -> bool {
        self.live.is_none_or(|(seen, _)| seen != open)
    }

    /// The retained `zoom` once the photo the open numbered `open` is live, the session
    /// reporting it in `orientation`. A turn or a flip reported since it was last seen
    /// maps the centre through the turns not yet applied ([`reoriented`]), so a pan between
    /// two reports stays on its point, and the live photo is drawn turned at once. The
    /// session maps its own view through the same turn with the same function, and clamps
    /// the centre the app then sends. The photo's first sight, and the same orientation,
    /// leave the centre as it was.
    pub fn follow(&mut self, open: u64, orientation: Orientation, zoom: Zoomed) -> Zoomed {
        match self.live.replace((open, orientation)) {
            Some((seen, from)) if seen == open && from != orientation => Zoomed {
                centre: reoriented(zoom.centre, from, orientation),
                ..zoom
            },
            _ => zoom,
        }
    }
}

/// The zoom menu's factors, after its modes.
const FACTORS: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

/// The menu's entries in order of scale for this photo and room, where Fit is `fit` and
/// Fill is `fill`: Small, Fit, Fill and the factors, each with its scale, an entry within 1%
/// of the one before counting once, the one earlier in the menu kept. A factor below Fit
/// is left out, since it shows at Fit (decision 99) and a step to it would change nothing.
pub fn steps(fit: f32, fill: f32) -> Vec<(Scale, f32)> {
    let modes = [
        (Scale::Small, fit / 2.0),
        (Scale::Fit, fit),
        (Scale::Fill, fill),
    ];
    let factors = FACTORS.map(|factor| (Scale::Factor(factor), factor));
    let mut entries: Vec<(usize, Scale, f32)> = (modes.into_iter().chain(factors))
        .enumerate()
        .map(|(at, (scale, value))| (at, scale, value))
        .filter(|(_, scale, value)| !matches!(scale, Scale::Factor(_)) || *value >= fit)
        .collect();
    // Stable, so equal scales keep the menu's order.
    entries.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut kept: Vec<(usize, Scale, f32)> = Vec::new();
    for entry in entries {
        match kept.last_mut() {
            Some(last) if entry.2 <= last.2 * 1.01 => {
                if entry.0 < last.0 {
                    *last = entry;
                }
            }
            _ => kept.push(entry),
        }
    }
    kept.into_iter()
        .map(|(_, scale, value)| (scale, value))
        .collect()
}

/// The scale Zoom in (`up`) or Zoom out goes to from `shown`, if any: the first of the
/// menu's [`steps`] above it, or the last below it, by more than half a percent.
pub fn step(shown: f32, up: bool, fit: f32, fill: f32) -> Option<Scale> {
    let steps = steps(fit, fill);
    let found = if up {
        steps.iter().find(|(_, scale)| *scale > shown * 1.005)
    } else {
        steps.iter().rev().find(|(_, scale)| *scale < shown / 1.005)
    };
    found.map(|(scale, _)| *scale)
}

/// The centre after the photo moved by `delta` physical pixels, the photo `photo` pixels
/// at full resolution shown at `shown`: a move right or down brings the photo's left or top
/// into view. Not clamped: [`Room::place`] keeps it inside the edges.
pub fn moved(centre: [f32; 2], delta: egui::Vec2, photo: [u32; 2], shown: f32) -> [f32; 2] {
    let along = |at: f32, delta: f32, side: u32| at - delta / (side.max(1) as f32 * shown);
    [
        along(centre[0], delta.x, photo[0]),
        along(centre[1], delta.y, photo[1]),
    ]
}

/// How near a smooth zoom or a pinch comes to a snap point to rest on it: 4% of it.
pub const SNAP: f32 = 0.04;

/// How near two scales are to count as one: a scale on a snap point but for rounding is on
/// it.
const SAME: f32 = 1e-4;

/// The snap points where Fit is `fit`: Fit, 100% and 200% (`docs/gui.md`, Zooming).
fn snap_points(fit: f32) -> [f32; 3] {
    [fit, 1.0, 2.0]
}

/// One wheel notch from `scale`, up or down, where Fit is `fit`, as darktable's
/// (`_calculate_new_scroll_zoom_tscale`): by 1.1 under 200% and by 2 from 200%, stopping on
/// Fit, 100% or 200% where it would pass one, never below Fit nor above 1600%. Down from
/// Fit or below it, as from Small, the scale stays.
pub fn notch(scale: f32, up: bool, fit: f32) -> f32 {
    let points = snap_points(fit);
    let near = |p: f32| (scale - p).abs() <= p * SAME;
    let scale = points.into_iter().find(|&p| near(p)).unwrap_or(scale);
    if up {
        let next = if scale < 2.0 {
            scale * 1.1
        } else {
            scale * 2.0
        };
        let passed = points.into_iter().filter(|&p| p > scale && p <= next);
        passed.fold(next, f32::min).clamp(fit, MAX_FACTOR)
    } else if scale <= fit {
        scale
    } else {
        let next = if scale <= 2.0 {
            scale / 1.1
        } else {
            scale / 2.0
        };
        let passed = points.into_iter().filter(|&p| p < scale && p >= next);
        passed.fold(next, f32::max).clamp(fit, MAX_FACTOR)
    }
}

/// The scale a smooth zoom or a pinch shows at its unsnapped scale `raw`, where Fit is
/// `fit`: the snap point within [`SNAP`] of it, the nearest where two are, else `raw`;
/// never below Fit nor above 1600%.
pub fn snapped(raw: f32, fit: f32) -> f32 {
    let distance = |p: f32| (raw - p).abs();
    let near = (snap_points(fit).into_iter())
        .filter(|&p| distance(p) <= p * SNAP)
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    near.unwrap_or(raw).clamp(fit, MAX_FACTOR)
}

/// The centre that keeps the screen point `d`, in physical pixels from the photo area's
/// centre, on the same point of the photo as the zoom goes from `from` to `to`, the photo
/// `photo` pixels at full resolution and the view centred on `centre`: darktable's anchor
/// (`dt_dev_zoom_move`). Not clamped: [`Room::place`] keeps it inside the edges.
pub fn anchored(centre: [f32; 2], d: egui::Vec2, photo: [u32; 2], from: f32, to: f32) -> [f32; 2] {
    let along = |at: f32, d: f32, side: u32| at + d / side.max(1) as f32 * (1.0 / from - 1.0 / to);
    [
        along(centre[0], d.x, photo[0]),
        along(centre[1], d.y, photo[1]),
    ]
}

/// Middle-click's next scale from the scale shown, darktable's cycle: under 100% to 100%,
/// from 100% to 200%, from 200% on to Fit.
pub fn middle_click(scale: f32) -> Scale {
    if scale < 1.0 - SAME {
        Scale::Factor(1.0)
    } else if scale < 2.0 - SAME {
        Scale::Factor(2.0)
    } else {
        Scale::Fit
    }
}

/// The scale a notch or a gesture that stops at `value` sets, where Fit is `fit`: Fit on
/// Fit, so it reads Fit and follows the room, else the factor, 1 reading "100%" and Z going
/// from it back to Fit.
pub fn scale_at(value: f32, fit: f32) -> Scale {
    if (value - fit).abs() <= fit * SAME {
        Scale::Fit
    } else {
        Scale::Factor(value)
    }
}

/// One smooth zoom's or pinch's unsnapped scale (`docs/gui.md`, Zooming): the gesture
/// zooms on from it, so it moves past a snap point it rested on, and it is dropped as the
/// gesture ends, after [`Gesture::IDLE`] with no zoom or at [`Gesture::end`], and where the
/// scale shown is no longer the one it showed, as after a resize changes Fit.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gesture {
    raw: Option<f32>,
    last: Option<Instant>,
    /// The scale it showed last.
    shown: Option<f32>,
}

impl Gesture {
    /// How long a gesture goes without a zoom before it ends.
    pub const IDLE: Duration = Duration::from_millis(100);

    /// The scale shown after `factor` more of the gesture at `now`, where Fit is `fit`, a
    /// gesture starting from the scale `shown`: [`snapped`], within Fit and 1600%. One that
    /// starts below Fit, at Small, and zooms out leaves the scale where it is.
    pub fn zoom(&mut self, shown: f32, factor: f32, fit: f32, now: Instant) -> f32 {
        let idle = (self.last).is_none_or(|last| now.duration_since(last) > Self::IDLE);
        let moved = (self.shown).is_some_and(|showed| (showed - shown).abs() > showed * SAME);
        if idle || moved {
            self.raw = None;
        }
        self.last = Some(now);
        if self.raw.is_none() && shown < fit && factor < 1.0 {
            self.shown = Some(shown);
            return shown;
        }
        let raw = (self.raw.unwrap_or(shown) * factor).clamp(fit, MAX_FACTOR);
        self.raw = Some(raw);
        let showing = snapped(raw, fit);
        self.shown = Some(showing);
        showing
    }

    /// Ends the gesture: its unsnapped scale goes, and the scale shown stays.
    pub fn end(&mut self) {
        *self = Gesture::default();
    }
}

/// The move the viewer bar's zoom menu asks for with `action`, None for its other
/// actions. The 100% entry is Z's, `zoom-100`.
pub fn chosen(action: ViewerBarAction) -> Option<ZoomStep> {
    Some(match action {
        ViewerBarAction::Zoom(Zoom::Small) => ZoomStep::To(Scale::Small),
        ViewerBarAction::Zoom(Zoom::Fit) => ZoomStep::Fit,
        ViewerBarAction::Zoom(Zoom::Fill) => ZoomStep::To(Scale::Fill),
        ViewerBarAction::Zoom(Zoom::Percent(100.0)) => ZoomStep::Hundred,
        ViewerBarAction::Zoom(Zoom::Percent(p)) => ZoomStep::To(Scale::Factor((p / 100.0) as f32)),
        ViewerBarAction::ZoomIn => ZoomStep::In,
        ViewerBarAction::ZoomOut => ZoomStep::Out,
        _ => return None,
    })
}

/// The orientation the live frame shows the photo of `image` in, from its `values`:
/// Orientation's, the photo's own at auto and while `Hide` hides the tool,
/// which then renders as if reset (decision 78), and not turned at all while the tool is
/// off, its operation left out (decision 115). The session maps its view through a change
/// of it with the same [`reoriented`] (decision 99).
pub fn shown(values: &Values, image: &ImageContext) -> Orientation {
    let tool = (values.tools.iter())
        .find(|state| state.tool == orientation::ORIENTATION)
        .filter(|state| !state.hidden);
    if tool.is_some_and(|state| !state.enabled) {
        return Orientation::default();
    }
    let control = tool.and_then(|state| {
        (state.controls.iter()).find(|control| control.control == orientation::TRANSFORM)
    });
    let choice = match control.map(|control| &control.value) {
        Some(ControlValue::Choice(choice)) => *choice,
        _ => 0,
    };
    Orientation::shown(choice, image)
}

#[cfg(test)]
mod tests;
