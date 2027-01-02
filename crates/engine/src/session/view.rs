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

//! The view the session holds (decision 99; `docs/engine.md`, The zoomed view): the zoom
//! and its centre, placed on the open photo and told as [`Event::View`], followed through
//! a turn of the photo, and the detail's region within what the GPU binds.

use std::time::Instant;

use apertrust_plugin::ImageDesc;

use super::{Command, Detail, DetailPending, Engine, Event, Frame, SessionError, ViewState};
use crate::pipeline::{Limits, Plan, PlanError};
use crate::view::{Placement, View};

/// The view the session holds (decision 99): the zoom and its centre, what was last told of
/// it, the `View` still to be answered, and the fitted frame that follows the detail.
pub(super) struct State {
    /// The view as asked, normalised: one per session, kept across photos. Its centre
    /// takes the clamp to the photo it is placed on while that photo is live; an opening
    /// photo's placement leaves it as asked ([`Engine::view_event`]).
    pub(super) zoom: View,
    /// `viewer.anticipate_move`: the zoomed view's margin.
    pub(super) anticipate_move: f64,
    /// The most GPU memory both pipelines and a zoomed round, or a still, take together,
    /// measured from the GPU (decision 117; [`ViewOptions::ceiling`]).
    ///
    /// [`ViewOptions::ceiling`]: super::ViewOptions::ceiling
    pub(super) ceiling: Option<u64>,
    /// The view and its placement last told as [`Event::View`], which the next is compared
    /// with; the default view and none before any.
    pub(super) told: (View, Option<Placement>),
    /// Whether that placement is an opening photo's, which the view is told again without
    /// where the photo fails to open or is left while it opens ([`Engine::view_event`]).
    pub(super) told_opening: bool,
    /// Why the last render stayed at Fit where the view asks for the detail, which the
    /// `View` still to be answered is refused with.
    pub(super) zoom_refused: Option<SessionError>,
    /// The number of the last `View` no render has answered yet: one sent while the photo
    /// opens is answered as it goes live ([`Self::answer`]).
    pub(super) asked: Option<u64>,
    /// Since when the fitted frame has followed the detail: a detail frame went out without
    /// its overview, which a turn rendering nothing else renders, the first command it
    /// answers reaching the session then; `None` while none follows.
    pub(super) overview_behind: Option<Instant>,
    /// After the fitted frame that followed failed to render: how many times in a row, and
    /// when it is due again, [`STALE_FRAME_RETRY`] later, at most [`STALE_FRAME_TRIES`]
    /// times; `None` while none failed.
    ///
    /// [`STALE_FRAME_RETRY`]: super::render::STALE_FRAME_RETRY
    /// [`STALE_FRAME_TRIES`]: super::render::STALE_FRAME_TRIES
    pub(super) overview_retry: Option<(u32, Instant)>,
    /// Since when an interim frame has stood in for the detail's exact frame (decision 99),
    /// the first command it answers reaching the session: the engine thread's next turn
    /// with no command waiting renders the exact one (`Engine::round_frame`), still owed
    /// where a command comes meanwhile, and any render before it takes it over; `None`
    /// while none stands in.
    pub(super) round_behind: Option<Instant>,
    /// Whether the render under way is that exact frame's, which runs the detail's rounds,
    /// makes no interim and shows the fitted frame the interim's scopes count already.
    pub(super) exact_round: bool,
}

impl State {
    /// Fit, centred, nothing told yet, with `anticipate_move`'s margin.
    pub(super) fn new(anticipate_move: f64, ceiling: Option<u64>) -> State {
        State {
            zoom: View::default(),
            anticipate_move,
            ceiling,
            told: (View::default(), None),
            told_opening: false,
            zoom_refused: None,
            asked: None,
            overview_behind: None,
            overview_retry: None,
            round_behind: None,
            exact_round: false,
        }
    }

    /// Whether `command` is a `View` of the view held, as a client sends it again where the
    /// photo's extent changed, a geometry drag's step among them: it moves nothing, so the
    /// gesture's batch it comes in is still a drag's step, holding its scale (decision 16)
    /// and leaving a pending detail pending (decision 99).
    pub(super) fn repeats(&self, command: &Command) -> bool {
        repeats(self.zoom, command)
    }

    /// After a render, `rendered`, the `View` still to be answered ([`Self::asked`]):
    /// answered once a render published a frame or found the detail it asks for
    /// refused, the refusal inserted at `facts`, where the render's path ends its
    /// commands' failures and begins its facts (decision 99). A render that had nothing
    /// to show, a photo still opening, leaves it to the next.
    pub(super) fn answer(
        &mut self,
        rendered: &Result<Option<Frame>, SessionError>,
        events: &mut Vec<Event>,
        facts: usize,
    ) {
        let refused = self.zoom_refused.take();
        if refused.is_none() && !matches!(rendered, Ok(Some(_))) {
            return;
        }
        let Some(command) = self.asked.take() else {
            return;
        };
        if let Some(error) = refused {
            let error = Box::new(error);
            let refused = Event::Failed(SessionError::Refused { command, error });
            events.insert(facts.min(events.len()), refused);
        }
    }
}

/// Whether `command` is a `View` of `held`, the view the session holds ([`State::repeats`]).
pub(super) fn repeats(held: View, command: &Command) -> bool {
    matches!(command, Command::View(view) if view.normalized() == held)
}

/// Where the view is placed on the open photo (decision 99): the output image it is
/// placed on, and the orientation it was last placed in.
pub(super) struct Placed {
    /// The output image at full resolution as the live frame shows it, as the last values
    /// reported it ([`Values::extent`](super::Values::extent)), which the view is placed on.
    pub(super) extent: [u32; 2],
    /// The orientation the view was last placed on the photo in, which a turn of it maps
    /// the view from ([`Engine::view_event`]).
    pub(super) oriented: crate::view::Orientation,
}

impl Placed {
    /// A photo's of `extent`, the view not yet placed on it: not turned.
    pub(super) fn new(extent: [u32; 2]) -> Placed {
        Placed {
            extent,
            oriented: crate::view::Orientation::default(),
        }
    }
}

/// What the live viewport of `viewport` bounds, over a raw uploaded as `sensor`, is
/// planned within: `limits`, its budget less the colour pickers' buffers, which the plan's
/// memory counts (decision 79).
pub(super) fn viewport_limits(limits: &Limits, viewport: [u32; 2], sensor: &ImageDesc) -> Limits {
    let reserved = crate::picker::reserved(viewport, [sensor.width, sensor.height]);
    Limits {
        budget: limits.budget.saturating_sub(reserved),
        ..*limits
    }
}

/// The margin the detail's region is grown with (decision 99): `anticipate_move`, the
/// setting's, but none while a geometry drag's hold is in force, `held`, so a held step
/// renders the visible rectangle alone; the release grows it with the margin again
/// (decision 16).
pub(super) fn detail_anticipate(anticipate_move: f64, held: bool) -> f64 {
    if held { 1.0 } else { anticipate_move }
}

/// The region the detail renders at its scale for the view placed as `placed` (decision 99):
/// `kept`'s, the one it rendered last, where that is at the same scale and margin, inside
/// the image and holds the visible rectangle, so a pan inside it, or an edit, keeps it;
/// else the one [`crate::view::rendered`] grows round the visible rectangle by
/// `anticipate_move` within what `limits` bind, of the same size as before at the same
/// scale and bounds, so the detail's plan updates in place. An error where even the visible
/// rectangle passes one binding.
pub(super) fn detail_region(
    kept: Option<&Detail>,
    placed: &Placement,
    anticipate_move: f64,
    limits: &Limits,
) -> Result<[u32; 4], String> {
    if let Some(kept) = kept {
        let [x, y, width, height] = kept.region;
        let inside = x + width <= placed.size[0] && y + height <= placed.size[1];
        let same = kept.scale == placed.render && kept.anticipate == anticipate_move;
        if same && inside && crate::view::covers(kept.region, placed.visible) {
            return Ok(kept.region);
        }
    }
    // The largest RGBA `f32` image the GPU binds.
    let limit_pixels = limits.binding.min(limits.buffer) / 16;
    grown(placed, anticipate_move, limit_pixels)
}

/// The region [`crate::view::rendered`] grows round the visible rectangle of `placed`
/// within `limit_pixels`, or why none fits.
fn grown(placed: &Placement, anticipate_move: f64, limit_pixels: u64) -> Result<[u32; 4], String> {
    crate::view::rendered(placed, anticipate_move, limit_pixels).ok_or_else(|| {
        let [width, height] = [placed.visible[2], placed.visible[3]].map(f64::ceil);
        format!(
            "the visible {width}×{height} at {:.0}% passes the largest image the GPU binds, {limit_pixels} pixels",
            placed.render * 100.0
        )
    })
}

/// How many times a detail's margin shrinks for its plan to bind before the plan is taken
/// as it is.
const SHRINKS: usize = 4;

/// The detail's plan of `region`, [`detail_region`]'s for the view placed as `placed`, by
/// `plan_at`, and the region it plans. Where the plan binds more than `limits` allow at
/// once, as demosaic's images may over a tiled viewport's mosaic grown by its reach, the
/// margin shrinks by as much, the region kept last given up, and the plan is made again,
/// at most [`SHRINKS`] times and down to the visible rectangle, the last taken otherwise,
/// which the pipeline refuses naming the binding (decision 99). An error where the planner
/// refuses.
pub(super) fn bound_detail(
    mut region: [u32; 4],
    placed: &Placement,
    anticipate_move: f64,
    limits: &Limits,
    plan_at: impl Fn([u32; 4]) -> Result<Plan, PlanError>,
) -> Result<([u32; 4], Plan), String> {
    let mut planned = plan_at(region).map_err(|error| error.to_string())?;
    for _ in 0..SHRINKS {
        let Some(ratio) = planned.binding_ratio(limits) else {
            break;
        };
        let pixels = u64::from(region[2]) * u64::from(region[3]);
        let fewer = ((pixels as f64 * ratio) as u64).min(pixels - 1);
        let Ok(smaller) = grown(placed, anticipate_move, fewer) else {
            break;
        };
        region = smaller;
        planned = plan_at(region).map_err(|error| error.to_string())?;
    }
    Ok((region, planned))
}

impl Engine {
    /// The detail's region and scale the view asks of the open photo in the last bounds
    /// (decision 99; [`detail_region`]), placed on its extent as its values last reported
    /// it, or why none binds; `None` where it asks for Fit.
    pub(super) fn zoom_wanted(&self) -> Option<Result<([u32; 4], f64), String>> {
        let (open, bounds) = self.open.as_ref().zip(self.size)?;
        let placed = crate::view::zoomed(open.placed.extent, bounds, &self.view.zoom)?;
        let kept = open.viewport.detail.as_ref();
        let anticipate = detail_anticipate(self.view.anticipate_move, open.viewport.held());
        let region = detail_region(kept, &placed, anticipate, &self.limits);
        Some(region.map(|region| (region, placed.render)))
    }

    /// The detail's region and scale the frame published last shows, the detail's that
    /// memory was freed from among them (decision 122); `None` at Fit.
    pub(super) fn zoom_shown(&self) -> Option<([u32; 4], f64)> {
        let viewport = &self.open.as_ref()?.viewport;
        match &viewport.detail {
            Some(detail) => detail.shown.then_some((detail.region, detail.scale)),
            None => viewport.freed_detail,
        }
    }

    /// Why the frame published last stands in for the detail's exact frame (decision 99):
    /// a gesture's change left it pending, the fitted frame standing in for it, the detail
    /// memory was freed from among them (decision 122), or an interim frame stands in for
    /// it; `None` where nothing does.
    pub(super) fn detail_pending(&self) -> Option<DetailPending> {
        let open = self.open.as_ref()?;
        match &open.viewport.detail {
            Some(detail) => detail.pending,
            None => open.viewport.freed_pending.then_some(DetailPending::Drag),
        }
    }

    /// The view's fact (decision 99), where the view or its placement on the open photo
    /// changed since the last told: a `View`, a `Resize`, a photo of another extent, an edit
    /// that turns the photo. A turn or a flip maps the view the session holds onto the same
    /// point of the scene first. The view told has its centre clamped to the photo as it is
    /// placed. A live photo commits that clamp to the view the session holds, so the photo
    /// after carries the centre it showed; an opening photo's is provisional, so one that
    /// fails to open leaves the view as asked. A live photo closing, which leaves no
    /// placement, tells nothing of its own where it leaves the view as told: the last
    /// placement told stands until a photo's differs, so another photo of the same extent
    /// tells nothing either. A photo that fails to open, or is left while it opens, after
    /// its placement was told, tells the view again with none.
    pub(super) fn view_event(&mut self) -> Option<Event> {
        self.follow_turn();
        let (view, placement) = match self.open.as_ref().zip(self.size) {
            Some((open, bounds)) => {
                let extent = open.placed.extent;
                let clamped = crate::view::place(extent, bounds, &self.view.zoom);
                // Placed again from the centre as held, an `f32`, so the placement told is
                // `place` of the view told and the next batch's, from the same centre, is
                // the same, though the clamp's own centre rounds as it is held.
                let view = View {
                    centre: clamped.centre,
                    ..self.view.zoom
                };
                (view, Some(crate::view::place(extent, bounds, &view)))
            }
            None => (self.view.zoom, None),
        };
        let live = (self.open.as_ref()).is_some_and(|open| open.raw.input.is_some());
        if live {
            self.view.zoom = view;
            self.view.told_opening = false;
        }
        let (told, told_placement) = self.view.told;
        // An opening photo's placement told goes with it, where it fails to open or is
        // left while it opens: the view is told again with none.
        let left = placement.is_none() && self.view.told_opening;
        if view == told && (placement.is_none() || placement == told_placement) && !left {
            return None;
        }
        self.view.told = (view, placement);
        self.view.told_opening = placement.is_some() && !live;
        Some(Event::View(ViewState {
            through: self.applied,
            view,
            placement,
        }))
    }

    /// Maps the view through a turn or a flip of the live photo since the view was last
    /// placed on it, onto the same point of the scene, as a client maps its own centre
    /// ([`crate::view::reoriented`], decision 99): as the view is placed, and as the photo
    /// closes, so a turn in the batch that leaves it is carried too.
    pub(super) fn follow_turn(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        let now = open.orientation();
        // An opening photo's orientation, `Hide` hiding Orientation as it opens, is the one
        // it goes live in: no turn of the view, which a failed open leaves as asked.
        if now != open.placed.oriented && open.raw.input.is_some() {
            let centre = crate::view::reoriented(self.view.zoom.centre, open.placed.oriented, now);
            self.view.zoom = View {
                centre,
                ..self.view.zoom
            }
            .normalized();
        }
        open.placed.oriented = now;
    }
}
