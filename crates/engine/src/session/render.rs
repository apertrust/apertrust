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

//! The live frame (decision 12; `docs/engine.md`): the open photo rendered by the viewport
//! pipe, in submissions of bounded GPU time (decision 112), into the display buffers, with
//! the scopes' count and the colour pickers' reductions; the raw's histogram counted where
//! the edit reads it, and the frame rendered again where it went out stale (decision 87);
//! the fitted frame that follows the detail, and the exact frame that follows an interim
//! one (decision 99).

use std::collections::BTreeSet;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

#[cfg(test)]
use super::Poison;
use super::view::{bound_detail, detail_anticipate, detail_region, viewport_limits};
use super::{
    Detail, DetailPending, Display, Engine, Event, Frame, Overview, SessionError, drag_freeze,
    moved, photo_mode, pickers, readouts, tool_view,
};
#[cfg(test)]
use crate::compute::ComputeError;
use crate::compute::Timings;
use crate::detail::{Background, Results};
use crate::edit;
use crate::gpu::Submissions;
use crate::picker::Geometries;
use crate::pipeline::{self, Pipe, Pipeline, Plan, Trimmed};
use crate::raw_histogram;
use crate::view::FramePlace;

/// How many turns try to render a frame left at manual mode's exposure, once the raw's
/// histogram is counted after a failure, before it is left as it is (decision 87).
pub(super) const STALE_FRAME_TRIES: u32 = 3;

/// How long the engine thread waits before it tries a stale frame again (decision 87).
pub(super) const STALE_FRAME_RETRY: Duration = Duration::from_millis(100);

/// How long the fitted frame may follow the detail while commands keep coming, as a drag
/// sends them, before a frame renders both again (decision 99): the scopes, the Colour
/// picker and the overview follow a drag at 100% about ten times a second.
pub(super) const OVERVIEW_LAG: Duration = Duration::from_millis(100);

/// A live frame's CPU work before its submissions, for its line under `-d perf` (#1868):
/// its batch's commands applied; the events it gives before its frame, its values, history
/// and view among them, and any save it asks; its plans made, up to the fitted pipeline
/// taking its plan; and that taking. Each is `None` where the frame's turn did not
/// do it: a render that no batch asked, or one that made no fitted plan.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct StepCpu {
    pub(super) applying: Option<Duration>,
    pub(super) events: Option<Duration>,
    pub(super) planning: Option<Duration>,
    pub(super) taking: Option<Duration>,
}

impl StepCpu {
    /// `, CPU: applying 0.6 ms, …`, the parts it has, or nothing where it has none.
    fn line(self) -> String {
        let parts: Vec<String> = [
            ("applying", self.applying),
            ("events", self.events),
            ("planning", self.planning),
            ("taking the plan", self.taking),
        ]
        .into_iter()
        .filter_map(|(name, time)| {
            time.map(|time| format!("{name} {:.2} ms", time.as_secs_f64() * 1e3))
        })
        .collect();
        if parts.is_empty() {
            String::new()
        } else {
            format!(", CPU: {}", parts.join(", "))
        }
    }
}

/// The perf domain's line for a live frame that took `wall` from the render's start to its
/// publication and `latency_ms` from the first command it answers (decision 112's
/// measurement): its scale, of its place, and the share of the fitted scale it was
/// `lowered` to, where a slider drag lowered it (decision 132); the operations it
/// `froze`, a frozen step's (decision 176); its passes' GPU time from `timings`, left out
/// where NaN, without timestamp queries; its `cpu` before its submissions; and its
/// `submissions`.
#[expect(clippy::too_many_arguments, reason = "each part of one perf line")]
pub(super) fn frame_line(
    wall: Duration,
    latency_ms: f64,
    scale: f64,
    lowered: Option<f64>,
    froze: &[&str],
    cpu: StepCpu,
    timings: &Timings,
    submissions: Submissions,
) -> String {
    let gpu_ms: f64 = timings.passes.iter().map(|(_, ms)| ms).sum();
    let gpu = if gpu_ms.is_nan() {
        String::new()
    } else {
        format!(", GPU: {gpu_ms:.1} ms")
    };
    let lowered = lowered.map_or_else(String::new, |lowered| {
        format!(
            ", lowered to {} of the fitted",
            pipeline::scale_name(lowered)
        )
    });
    let froze = if froze.is_empty() {
        String::new()
    } else {
        format!(", frozen: {}", froze.join(", "))
    };
    let Submissions { count, waited } = submissions;
    format!(
        "live frame in {:.1} ms, latency {latency_ms:.1} ms, scale {scale:.4}{lowered}{froze}{}{gpu}, {count} {}, gate wait: {:.1} ms",
        wall.as_secs_f64() * 1e3,
        cpu.line(),
        if count == 1 {
            "submission"
        } else {
            "submissions"
        },
        waited.as_secs_f64() * 1e3
    )
}

/// The open photo's live frame: its pipelines, and the tools its last render left out.
#[derive(Default)]
pub(super) struct Viewport {
    /// The fitted pipeline, the viewport pipe's.
    pub(super) pipeline: Option<Pipeline>,
    /// What the fitted pipeline kept as memory was freed, in its place until the next
    /// render builds it again (`Command::FreeMemory`, decision 122).
    pub(super) trimmed: Option<Trimmed>,
    /// The zoomed view's detail pipeline, from the first frame zoomed past Fit (decision
    /// 99).
    pub(super) detail: Option<Detail>,
    /// The region and scale of the detail's frame shown as memory was freed, which the
    /// detail went with, until the next frame is published (decision 122).
    pub(super) freed_detail: Option<([u32; 4], f64)>,
    /// Whether the detail memory was freed from was pending, a drag having left it, its
    /// render still owed until the next frame is published (decision 122).
    pub(super) freed_pending: bool,
    /// The most memory both pipelines' buffers have taken while zoomed, logged as it grows.
    pub(super) zoom_peak: u64,
    /// The tools whose binding failed at the last render, each reported once.
    pub(super) failing: BTreeSet<&'static str>,
    /// The fitted viewport's scale held through a geometry drag (decision 16).
    pub(super) holding: pipeline::Holding,
    /// The detail's, its scale the zoom's, through a geometry drag past Fit (decision 16).
    pub(super) detail_holding: pipeline::Holding,
    /// The scale a slider drag at Fit renders at and whether it freezes, chosen once for
    /// its gesture, a lower scale kept only where its trial pays (decisions 132 and 176).
    pub(super) lowering: pipeline::Lowering,
    /// The CPU work of the render under way, for its frame's line under `-d perf`.
    pub(super) cpu: StepCpu,
    /// What the trials of the photo's drags found, for each tool's next drags while the
    /// edit's operations and the viewport's bounds hold (decision 132).
    pub(super) drag_memory: pipeline::DragMemory,
    /// The limits the fitted pipeline's plan was made within: the viewport's, or zoomed the
    /// smaller ones that tile it beside the detail (decision 99), which the edit's frame
    /// beside a view is planned within too.
    pub(super) fitted_limits: Option<pipeline::Limits>,
    /// The edit's own frame while a view is on, which the scopes and the Colour picker
    /// read in place of the view's (decision 107).
    pub(super) edit_frame: Option<tool_view::EditFrame>,
    /// A byte less than the buffers of the untiled fitted plan the GPU last had no memory
    /// for, which the photo's plans are made within from then on, every one of them tiled,
    /// so demosaic's full-resolution image goes first and its tiles fit what the GPU had
    /// (decision 14); `None` while every such build succeeded.
    pub(super) short_of_memory: Option<u64>,
}

impl Viewport {
    /// Whether a geometry drag's hold is in force, the fitted viewport's or its detail's
    /// (decision 16).
    pub(super) fn held(&self) -> bool {
        self.holding.scale().is_some() || self.detail_holding.scale().is_some()
    }
}

/// The open photo's raw histogram's failure, and the stale frame it leaves (decision 87):
/// counted after a failure where the edit as shown reads it, the frame shown renders
/// automatic mode as manual mode until a frame goes out.
#[derive(Default)]
pub(super) struct Histogram {
    /// Whether counting the raw's histogram failed, reported once for the photo.
    pub(super) failed: bool,
    /// Whether the frame shown renders automatic mode as manual mode, the histogram
    /// counted since after a failure.
    pub(super) stale_frame: bool,
    /// The turns that tried to render a stale frame and published none.
    pub(super) stale_tries: u32,
}

impl Histogram {
    /// After a refresh's `events`, as published: a stale frame is fresh once the refresh's
    /// frame went out, and stays stale for the next turn where none did, as after a GPU
    /// error the guard dropped it, at most [`STALE_FRAME_TRIES`] turns, then left as it is,
    /// said once.
    fn settle(&mut self, events: &[Event]) {
        if !self.stale_frame {
            return;
        }
        if events.iter().any(|event| matches!(event, Event::Frame(_))) {
            self.stale_frame = false;
            self.stale_tries = 0;
            return;
        }
        self.stale_tries += 1;
        if self.stale_tries >= STALE_FRAME_TRIES {
            tracing::error!(target: "pipe", "the frame stays at manual mode's exposure: rendering it with the raw's histogram failed {STALE_FRAME_TRIES} times");
            self.stale_frame = false;
            self.stale_tries = 0;
        }
    }
}

/// When a frame published now is, which the history's merging times from: in the tests the
/// time the seam `published_at` hands in, where one does. A function of the seams
/// alone, as its callers hold the open photo and the display borrowed.
fn publish_time(#[cfg(test)] seams: &super::seams::Seams) -> Instant {
    #[cfg(test)]
    if let Some(at) = seams.published_at {
        return at;
    }
    Instant::now()
}

/// Whether a pipeline's frame is to be rendered: where its display pair is `fresh`, holding
/// no frame yet, or its plan is not the one it rendered last ([`Pipeline::rendered`]).
fn due(pipeline: &Pipeline, fresh: bool) -> bool {
    fresh || !pipeline.rendered()
}

impl Engine {
    /// How long the engine thread may wait before a stale frame is tried again, while one
    /// is (decision 87); `None` otherwise.
    pub(super) fn stale_wait(&self) -> Option<Duration> {
        self.stale().then_some(STALE_FRAME_RETRY)
    }

    /// No wait while the fitted frame follows the detail (decision 99): the engine thread
    /// takes what has arrived, and renders it where nothing has; after a failure to render
    /// it, until it is due again; `None` otherwise.
    pub(super) fn overview_wait(&self) -> Option<Duration> {
        let due = |(_, at): (u32, Instant)| at.saturating_duration_since(Instant::now());
        let wait = self.view.overview_retry.map_or(Duration::ZERO, due);
        self.view.overview_behind.map(|_| wait)
    }

    /// The fitted frame a detail frame went out without (decision 99): the fitted
    /// pipeline's passes alone, the detail published again beside them, so the frame's
    /// overview, its scopes' count and the Colour picker's sample are of the edit the
    /// detail shows. Its latency counts from the first command the detail answered.
    pub(super) fn overview_frame(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(since) = self.view.overview_behind else {
            return events;
        };
        // As the drag's step it follows, while the gesture is under way.
        let rendered = self.render(since, self.dragging(true), &mut events);
        self.view.answer(&rendered, &mut events, 0);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        events
    }

    /// No wait while an interim frame stands in for the detail's exact frame (decision 99):
    /// the engine thread takes what has arrived, and renders it where nothing has; `None`
    /// otherwise.
    pub(super) fn round_wait(&self) -> Option<Duration> {
        self.view.round_behind.map(|_| Duration::ZERO)
    }

    /// The exact frame an interim one stood in for (decision 99): the detail's rounds, tile
    /// by tile, then its passes, beside the fitted frame the interim went out with, which
    /// the frame carries again and the scopes and the Colour picker have read already. Its
    /// latency counts from the first command the interim answered. A render that fails
    /// leaves the exact frame to the next command's. Where `waiting` says a command, an
    /// open's stage or the stop has arrived, before the render or before a round's next
    /// chunk, it gives way: nothing is published and the exact frame is still owed, its
    /// rounds run again from their first tile at a later idle turn, the areas done of a
    /// round area by area kept. Anything else that arrives waits for it.
    pub(super) fn round_frame(&mut self, waiting: &mut dyn FnMut() -> bool) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(since) = self.view.round_behind else {
            return events;
        };
        if waiting() {
            tracing::debug!(target: "pipe", "zoom: the exact round gave way to a command, an open or the stop");
            return events;
        }
        self.view.exact_round = true;
        let rendered = self.render_giving_way(since, false, &mut events, Some(waiting));
        self.view.exact_round = false;
        // Only a render that gave way leaves the exact frame owed: any other takes it over.
        if self.view.round_behind.is_some() {
            tracing::debug!(target: "pipe", "zoom: the exact round gave way to a command, an open or the stop");
        }
        self.view.answer(&rendered, &mut events, 0);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        events
    }

    /// Whether the rest of a zoomed round run area by area is due at an idle turn (decision
    /// 99): areas not done, the frame shown the detail's exact one, no fitted frame owed
    /// after it and no gesture under way. At Fit the detail is kept but not shown, and a
    /// change there plans it no more, so its pass waits for the next zoom's plan.
    pub(super) fn background_due(&self) -> bool {
        if self.view.round_behind.is_some() || self.view.overview_behind.is_some() {
            return false;
        }
        self.open.as_ref().is_some_and(|open| {
            open.gesture.is_none()
                && (open.viewport.detail.as_ref()).is_some_and(|detail| {
                    detail.shown && detail.pending.is_none() && detail.results.background_due()
                })
        })
    }

    /// No wait while the rest of a zoomed round is due: the engine thread takes what has
    /// arrived, and runs an area where nothing has; `None` otherwise.
    pub(super) fn background_wait(&self) -> Option<Duration> {
        self.background_due().then_some(Duration::ZERO)
    }

    /// One area of the rest of a zoomed round, nearest the view first, in chunks as the
    /// detail's frame is, giving way before each where `waiting` says a command waits, the
    /// area then run again from its start at a later idle turn (decision 99). Its buffers
    /// are made under a scope of their own: a failure ends the pass, logged, and the next
    /// frame's plan starts it again from the areas not done; one on the GPU lets the
    /// detail's own results go, their rounds run again.
    pub(super) fn background_round(&mut self, waiting: &mut dyn FnMut() -> bool) {
        if !self.background_due() {
            return;
        }
        let chunking = pipeline::Chunking::Bounded(pipeline::CHUNK_BOUND);
        #[cfg(test)]
        let chunking = self.seams.chunking.unwrap_or(chunking);
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let Some(detail) = open.viewport.detail.as_mut() else {
            return;
        };
        let Some((source, key)) =
            (open.viewport.pipeline.as_ref()).and_then(Pipeline::detail_source)
        else {
            // Nothing to run from: the pass ends, so the thread never turns on it.
            detail.results.end_background();
            return;
        };
        let memory = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::Validation);
        let ran = detail
            .results
            .background(&self.gpu, &source, key, chunking, waiting);
        let ran = pollster::block_on(ran);
        let validation = pollster::block_on(validation.pop());
        let failed = pollster::block_on(memory.pop()).or(validation);
        match (ran, failed) {
            (Ok(Background::Ran { .. }), None) => {
                #[cfg(test)]
                {
                    self.seams.areas.ran += 1;
                }
            }
            (Ok(Background::GaveWay), None) => {
                tracing::debug!(target: "pipe", "zoom: the rest of the round gave way to a command, an open or the stop");
                #[cfg(test)]
                {
                    self.seams.areas.gave_way += 1;
                }
            }
            // Nothing it can run with the source as it is, as after a change at Fit: the
            // pass ends, so the thread never turns on it, and the next plan starts it again.
            (Ok(Background::Idle), None) => detail.results.end_background(),
            (Err(error), _) => {
                tracing::error!(target: "pipe", "zoom: the rest of the round stops: {error}");
            }
            // What the area wrote cannot be trusted, nor the areas it marked done: the
            // detail's own results go, and the next plan runs their rounds again.
            (Ok(_), Some(error)) => {
                tracing::error!(target: "pipe", "zoom: the rest of the round stops: on the GPU: {error}");
                detail.results.forget_own();
            }
        }
    }

    /// After [`Self::overview_frame`]'s `events`, as published, for the fitted frame that
    /// followed the detail since `since`: done once a frame went out; else, where a GPU error
    /// or a failed render published none, due again after a stale frame's wait, at most
    /// [`STALE_FRAME_TRIES`] turns in a row, then left to the next command's frame, said once.
    pub(super) fn settle_overview(&mut self, since: Instant, events: &[Event]) {
        let published = events.iter().any(|event| matches!(event, Event::Frame(_)));
        if published || self.open.is_none() {
            self.view.overview_retry = None;
            return;
        }
        // Whatever the failed render left due, it is due again after a stale frame's wait.
        let tries = self.view.overview_retry.map_or(0, |(tries, _)| tries) + 1;
        if tries < STALE_FRAME_TRIES {
            self.view.overview_behind = Some(self.view.overview_behind.unwrap_or(since));
            self.view.overview_retry = Some((tries, Instant::now() + STALE_FRAME_RETRY));
        } else {
            self.view.overview_behind = None;
            self.view.overview_retry = None;
            tracing::error!(target: "pipe", "zoom: the fitted frame stays behind the detail until the next change: rendering it failed {STALE_FRAME_TRIES} times");
        }
    }

    /// Renders the photo at the viewport's size and publishes it, once both are known. A
    /// tool whose binding fails is left out of it and reported in `events`, once until
    /// it binds again. A tool's colour picker on is measured at its operation in the
    /// render's own submission; a reduction there the GPU refuses turns the pickers off,
    /// and the frame is rendered again without it. `dragging` where it answers a batch of
    /// a gesture's changes alone, the gesture still under way: zoomed past Fit, a change
    /// that would rerun a whole-image round of the detail then leaves the detail pending
    /// and renders the fitted frame alone (decision 99). Where the frame shown is the one it
    /// would render, the fitted pipeline's of its plan and, zoomed, the detail's of its own,
    /// as a change its view plans out leaves it, nothing is rendered or published
    /// ([`Self::shown_current`]), but while a tool's view is on, the edit's frame beside it
    /// for the scopes and the Colour picker ([`Self::edit_reread`]).
    ///
    /// Under `-d perf`, a frame's line follows its pipelines': its time, its passes' GPU
    /// time, its submissions and their summed wait for the submit gate (decision 112's
    /// measurement).
    pub(super) fn render(
        &mut self,
        since: Instant,
        dragging: bool,
        events: &mut Vec<Event>,
    ) -> Result<Option<Frame>, SessionError> {
        self.render_giving_way(since, dragging, events, None)
    }

    /// [`Self::render`], the detail's rounds giving way before each chunk where `waiting`
    /// says a command waits, as the exact frame's do ([`Self::round_frame`]): no frame is
    /// then made, the detail is kept as it was shown and the exact frame still owed.
    fn render_giving_way(
        &mut self,
        since: Instant,
        dragging: bool,
        events: &mut Vec<Event>,
        waiting: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<Option<Frame>, SessionError> {
        let timed = tracing::enabled!(target: "perf", tracing::Level::DEBUG)
            .then(|| (Instant::now(), Submissions::so_far()));
        let mut rendered = self.render_retrying(since, dragging, events, waiting);
        // Kept for a geometry drag's placements, and placed at the newest step its reading
        // took meanwhile (decision 181).
        let reading = self.moving.reading.take();
        if let Ok(Some(frame)) = &mut rendered {
            self.frame_made(frame, reading);
        }
        // The jobs of the setup work its plans left out, and since when the frame shown
        // waits for them (decision 179).
        let planned = std::mem::take(&mut self.setup.planned);
        self.add_setup(&planned);
        if let Ok(Some(frame)) = &rendered {
            let behind = self.setup.behind.unwrap_or(since);
            self.setup.behind = frame.setup_pending.then_some(behind);
        }
        // The readouts it counted, read back after it (decision 19).
        if let Ok(Some(frame)) = &rendered {
            self.read_back_readouts(frame.through, events);
        }
        // A frame published shows no longer the detail's that memory was freed from, nor
        // owes its render.
        if let (Ok(Some(_)), Some(open)) = (&rendered, &mut self.open) {
            open.viewport.freed_detail = None;
            open.viewport.freed_pending = false;
        }
        // Taken, so the next render starts with none.
        let cpu = (self.open.as_mut()).map_or_else(StepCpu::default, |open| {
            std::mem::take(&mut open.viewport.cpu)
        });
        if let (Some((start, before)), Ok(Some(frame))) = (timed, &rendered) {
            let submissions = Submissions::so_far().since(before);
            let viewport = (self.open.as_ref()).map(|open| &open.viewport);
            let lowered = viewport.and_then(|viewport| viewport.lowering.scale());
            // A frozen step's plan, the frozen layout's (decision 176).
            let froze = (viewport.and_then(|viewport| viewport.pipeline.as_ref()))
                .map(|pipeline| pipeline::frozen_operations(pipeline.plan()))
                .unwrap_or_default();
            let line = frame_line(
                start.elapsed(),
                frame.latency_ms,
                frame.place.scale,
                lowered,
                &froze,
                cpu,
                &frame.timings,
                submissions,
            );
            tracing::debug!(target: "perf", "{line}");
        }
        rendered
    }

    /// [`Self::render`]'s frame: rendered again without the reduction where a tool's picker
    /// in its submission failed it, and without the readouts where a count in it did
    /// (decision 19).
    fn render_retrying(
        &mut self,
        since: Instant,
        dragging: bool,
        events: &mut Vec<Event>,
        mut waiting: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<Option<Frame>, SessionError> {
        let mut reduced = false;
        // A tool's picker measures nothing while `Hide` hides a tool (decision 78).
        let probe = self.pickers.probing() && !self.hiding();
        if !probe && self.readouts.counting().is_empty() {
            return self.render_frame(since, dragging, events, false, &mut reduced, waiting);
        }
        self.readouts.recording = false;
        let (rendered, error) = self.caught(|engine| {
            let waiting = waiting.as_mut().map(|waiting| &mut **waiting as _);
            engine.render_frame(since, dragging, events, probe, &mut reduced, waiting)
        });
        let Some(error) = error else {
            return rendered;
        };
        let (counted, probed) = (std::mem::take(&mut self.readouts.recording), reduced);
        self.start_over();
        // With no reduction and no count in the submission, the error is the frame's.
        if !probed && !counted {
            return Err(SessionError::Gpu(error));
        }
        // Without them: only where that one renders were they to blame, and they go off;
        // where it fails too, or errs of its own, the error is the frame's.
        let (again, retry_error) = self.without_readouts(|engine| {
            engine.caught(|engine| {
                engine.render_frame(since, dragging, events, false, &mut reduced, waiting)
            })
        });
        if let Some(retry_error) = retry_error {
            self.start_over();
            return Err(SessionError::Gpu(retry_error));
        }
        let frame = again?;
        if counted {
            self.readouts.fail(error.clone(), events);
        }
        if probed {
            self.pickers_fail(error, events);
        }
        Ok(frame)
    }

    /// Drops what a failed submission or build left, which is not to be trusted, so the
    /// next frame starts from scratch, as after any GPU error: the open photo's pipelines,
    /// the display buffers, the scopes' meter, the pickers' and the readouts' work.
    pub(super) fn start_over(&mut self) {
        if let Some(open) = &mut self.open {
            open.viewport.pipeline = None;
            open.viewport.detail = None;
        }
        self.display = None;
        if let Some(meter) = &mut self.scopes.meter {
            meter.discard();
        }
        self.pickers.discard();
        self.readouts.forget();
    }

    /// Counts the raw's histogram of the live photo where its edit reads it, as the frame
    /// shows it or as its file holds it, which its rendered thumbnail renders, and its image
    /// context holds none (decision 87): once per photo, on the GPU, waiting for its
    /// counts, before the values that report its computed value and the frame that applies
    /// it, and before its rendered thumbnail. Nothing while no instance reads it, so a
    /// photo in manual mode costs nothing. A failure is reported once for the photo; the
    /// frame then renders automatic mode as manual mode, and the next values report or
    /// thumbnail tries again. Counted after a failure where the shown edit reads it, the
    /// frame shown no longer renders the edit, which [`Self::stale`] tells the
    /// next batch; its rendered thumbnail is due again at once.
    pub(super) fn count_raw_histogram(&mut self, events: &mut Vec<Event>) {
        let Some(open) = &self.open else {
            return;
        };
        if open.raw.input.is_none()
            || open.image.raw_histogram.is_some()
            || open.image.camera.is_none()
        {
            return;
        }
        let shown = edit::instances_over(
            &open.shown(),
            self.operations,
            &self.tools,
            &open.image,
            &open.base,
        );
        let saved = edit::instances_over(
            &open.saved_edit(),
            self.operations,
            &self.tools,
            &open.image,
            &open.base,
        );
        let shown_reads = raw_histogram::read_by(&shown.instances, &open.image);
        let either: Vec<pipeline::Instance> = (shown.instances.into_iter())
            .chain(saved.instances)
            .collect();
        // In error scopes of its own: a GPU error is no histogram, never a panic, whether
        // a batch's guard is round it or not.
        let (counted, gpu_error) = self.caught(|engine| {
            #[cfg(test)]
            if engine.seams.fail_histogram {
                return Err(ComputeError::Binding {
                    operation: raw_histogram::KERNEL.name,
                    pass: "main",
                    bytes: 0,
                    limit: 0,
                });
            }
            let Some(open) = &engine.open else {
                return Ok(None);
            };
            let Some(input) = &open.raw.input else {
                return Ok(None);
            };
            let counted = raw_histogram::for_instances(&engine.gpu, &either, &open.image, input);
            pollster::block_on(counted)
        });
        let Some(open) = &mut self.open else {
            return;
        };
        let error = match (counted, gpu_error) {
            (Ok(Some(histogram)), None) => {
                open.image.raw_histogram = Some(histogram);
                let failed = std::mem::take(&mut open.histogram.failed);
                open.histogram.stale_frame |= failed && shown_reads;
                // A thumbnail that waited for it is planned at the next tick.
                let path = open.sidecar.path.with_extension("");
                self.thumbnails.rendered.due(&path);
                return;
            }
            (Ok(None), None) => return,
            (_, Some(error)) => SessionError::Gpu(error),
            (Err(error), None) => error.into(),
        };
        if open.histogram.failed {
            tracing::debug!(target: "pipe", "the raw's histogram, again: {error}");
        } else {
            tracing::error!(target: "pipe", "the raw's histogram: {error}");
            open.histogram.failed = true;
            events.push(Event::Failed(error));
        }
    }

    /// The values and the frame again where the frame shown renders automatic mode as
    /// manual mode, the raw's histogram counted since a failure (decision 87); nothing
    /// otherwise.
    pub(super) fn stale_frame(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        if !self.stale() {
            return events;
        }
        #[cfg(test)]
        if self.seams.poison_refresh {
            Self::poison(Some(&Poison::Always), &self.gpu, false, false);
        }
        if let Some(open) = &mut self.open {
            events.push(Event::Values(open.values(
                self.operations,
                &self.tools,
                self.applied,
            )));
            // Rendered whatever the fitted pipeline rendered last: only a frame of its own
            // proves the frame shown applies the histogram.
            if let Some(pipeline) = &mut open.viewport.pipeline {
                pipeline.forget_render();
            }
        }
        events.extend(self.view_event());
        let rendered = self.render(Instant::now(), false, &mut events);
        self.view.answer(&rendered, &mut events, 0);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        events
    }

    /// Whether the frame shown renders automatic mode as manual mode, the raw's histogram
    /// counted since after a failure (decision 87): the turn renders it again.
    pub(super) fn stale(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| open.histogram.stale_frame)
    }

    /// Whether a render answering a batch, `gesture_only` where it held a gesture's changes
    /// alone, answers a drag's step: the gesture still under way. Zoomed, a change that would
    /// rerun a whole-image round then leaves the detail pending (decision 99), and a geometry
    /// drag holds its scale (decision 16). The fitted frame a detail went out without
    /// follows such a batch's render.
    pub(super) fn dragging(&self, gesture_only: bool) -> bool {
        gesture_only && (self.open.as_ref()).is_some_and(|open| open.gesture.is_some())
    }

    /// Whether a geometry drag's hold (decision 16), a slider drag's lower scale (decision
    /// 132) or its freeze (decision 176) is under way: a batch that is not the gesture's
    /// changes alone then renders, so the release renders sharp at the fitted scale and
    /// exactly though it changes nothing, as at the last step's value.
    pub(super) fn holds(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| {
            let viewport = &open.viewport;
            viewport.held() || viewport.lowering.approximate()
        })
    }

    /// After a refresh's `events`, as published, the open photo's stale frame settled
    /// ([`Histogram::settle`], decision 87).
    pub(super) fn settle_stale_frame(&mut self, events: &[Event]) {
        if let Some(open) = &mut self.open {
            open.histogram.settle(events);
        }
    }

    /// Where the frame shown is the one a render would publish, the fitted frame of the
    /// plan its pipeline rendered last (decision 12) and, zoomed, the detail's of its own
    /// beside it (decision 99): what a frame published settles, with none. It includes every
    /// change so far, which the history's merging times from and the scopes count it as
    /// again; and it answers a `View` the render did not refuse (decision 99). A stale frame is
    /// no such frame: [`Self::stale_frame`] renders it again whatever (decision 87).
    fn shown_current(&mut self) {
        let published = publish_time(
            #[cfg(test)]
            &self.seams,
        );
        if let Some(display) = &mut self.display {
            display.through = self.applied;
        }
        if let Some(open) = &mut self.open {
            open.history.published(published);
        }
        if self.view.zoom_refused.is_none() {
            self.view.asked = None;
        }
    }

    /// [`Self::render`]'s one try, measuring at the tool picker's operation with
    /// `probe`; `reduced` says whether a reduction there went into its submission; its
    /// rounds giving way where `waiting` says a command waits ([`Self::render_giving_way`]).
    #[expect(clippy::too_many_lines, reason = "one try at a frame, step by step")]
    fn render_frame(
        &mut self,
        since: Instant,
        dragging: bool,
        events: &mut Vec<Event>,
        probe: bool,
        reduced: &mut bool,
        waiting: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<Option<Frame>, SessionError> {
        let started = Instant::now();
        self.view.zoom_refused = None;
        // What the frame published last shows: the detail's region and scale, or the
        // fitted frame, and whether a gesture left the detail pending behind it.
        let shown = (self.zoom_shown(), self.detail_pending());
        // Since when the fitted frame has followed the detail, should it still: any render
        // but a detail's first renders it.
        let behind = self.view.overview_behind.take();
        // Since when an interim frame has stood in for the detail's exact one, which this
        // render answers too; and whether it is the exact frame (`Self::round_frame`).
        let round_behind = self.view.round_behind.take();
        let exact = self.view.exact_round;
        // Any render but a drag's step ends a geometry drag's hold and a slider drag's lower
        // scale or freeze before anything can fail, so one that fails leaves none of them
        // for every later batch to render again (decisions 16, 132 and 176).
        if !dragging && let Some(open) = &mut self.open {
            open.viewport.holding = pipeline::Holding::default();
            open.viewport.detail_holding = pipeline::Holding::default();
            open.viewport.lowering = pipeline::Lowering::default();
        }
        let (Some(open), Some((width, height))) = (&mut self.open, self.size) else {
            return Ok(None);
        };
        // A photo still opening has nothing to render yet.
        let Some(input) = open.raw.input.clone() else {
            return Ok(None);
        };
        let pipe = Pipe::Viewport { width, height };
        // The edit as shown, the tools `Hide` hides as if reset, planned with the Adjust
        // photo mode on's view (decision 124) and the View on (decision 107).
        let live = photo_mode::live(&open.image, open.photo_mode.as_ref(), open.view.as_ref());
        let shown_edit = open.shown();
        let bound =
            edit::instances_over(&shown_edit, self.operations, &self.tools, &live, &open.base);
        // The tools whose readouts the plan hosts where their operation would run, which
        // no instance planned counts (decision 150).
        let reading = readouts::reading(&shown_edit, &self.tools);
        let failing: BTreeSet<&'static str> = bound.failed.iter().map(|(id, _)| *id).collect();
        for (tool, source) in bound.failed {
            if !open.viewport.failing.contains(tool) {
                tracing::error!(target: "pipe", "tool {tool} left out: {source}");
                events.push(Event::Failed(SessionError::Tool { tool, source }));
            }
        }
        open.viewport.failing = failing;
        let limits = viewport_limits(&self.limits, [width, height], &open.raw.sensor);
        // Tiled, within a byte less than the untiled plan the GPU had no memory for, where
        // it had none, so no plan of the photo, a smaller one included, runs demosaic's
        // full-resolution image again (decision 14).
        let limits = pipeline::Limits {
            budget: (open.viewport.short_of_memory).map_or(limits.budget, |b| b.min(limits.budget)),
            tile_viewport: open.viewport.short_of_memory.is_some(),
            ..limits
        };
        // The limits the fitted plan is made within: these, or zoomed the smaller ones
        // that tile it beside the detail.
        let mut fitted_limits = limits;
        let sensor = open.raw.sensor;
        #[cfg(test)]
        let fitted_plans = std::cell::Cell::new(0);
        // The fitted plan: the viewport's bounds, in the ordinary layout.
        let plan_fitted = || {
            #[cfg(test)]
            fitted_plans.set(fitted_plans.get() + 1);
            pipeline::plan(&bound.instances, &live, sensor, pipe, &limits)
        };
        // A lowered or frozen gesture's step plans at its own scale and in its layout alone,
        // as an ordinary drag's step plans once: the fitted plan only where the step falls
        // back to it (decisions 132 and 176). Every other render plans the fitted plan first.
        let keeps = dragging && open.gesture.is_some() && open.viewport.lowering.approximate();
        #[cfg(test)]
        let keeps = keeps && !self.seams.plans_fitted;
        let fitted = (!keeps).then(plan_fitted).transpose()?;
        // The trials' verdicts hold while the fitted plan's operations and bounds do; a kept
        // step leaves them as its gesture's first step, which planned it, checked them.
        if let Some(fitted) = &fitted {
            open.viewport.drag_memory.within(fitted);
        }
        // The photo's extent at full resolution, the same in a lowered or frozen plan, which
        // places the view.
        let fitted_extent = fitted.as_ref().map(Plan::extent);
        let zoomed_at = |extent| crate::view::zoomed(extent, (width, height), &self.view.zoom);
        // A geometry drag's step holds the fitted scale and pads the first region, at Fit
        // and zoomed; any other render ends the hold (decision 16). The plan it holds is
        // kept for a detail beside it to fall back to, a kept step's made where it does.
        let unheld = fitted.as_ref().filter(|_| dragging).cloned();
        let previous = open.viewport.pipeline.as_ref();
        // Whether the fitted plan tiles, or for a kept step, which plans none, the step
        // before it did: a lowered or frozen step then tiles too, though its smaller
        // buffers would fit, so it never runs demosaic's scratch at full resolution
        // (decision 14).
        let fitted_tiles = match &fitted {
            Some(fitted) => fitted.tiled.is_some(),
            None => previous.is_some_and(|previous| previous.plan().tiled.is_some()),
        };
        // A geometry drag never freezes (decision 176), its hold under way or not.
        let tool =
            (open.gesture.as_ref()).and_then(|gesture| edit::tool(&self.tools, &gesture.tool).ok());
        let moves = open.viewport.holding.scale().is_some()
            || tool.is_some_and(|tool| drag_freeze::moves_pixels(tool, &bound.instances, &live));
        let holding = &mut open.viewport.holding;
        let mut hold = |plan: Plan| {
            // At the plan's own bounds, a lowered drag's too, in its layout.
            let pipe = plan.pipe;
            let frozen = !pipeline::frozen_operations(&plan).is_empty();
            let plan_at = |hold| {
                let frozen_image = frozen.then(|| drag_freeze::frozen_image(&live));
                let image = frozen_image.as_ref().unwrap_or(&live);
                pipeline::plan_held(&bound.instances, image, sensor, pipe, &limits, hold)
            };
            holding.plan(
                dragging,
                previous.map(Pipeline::plan),
                plan,
                &limits,
                plan_at,
            )
        };
        // A slider drag's step renders as its gesture chose once its passes had times, and
        // its trial, or the tool's last drag's, kept: at Fit at a lower scale (decision
        // 132), and at Fit or zoomed frozen (decision 176).
        // The fitted pipeline beside the detail is never lowered.
        // A geometry drag's step is held at its own padded plan (decision 16).
        let slider_step = dragging && !moves;
        let mut plan = match (open.gesture.as_ref()).filter(|_| dragging) {
            Some(gesture) => {
                let at = |scale: Option<f64>, frozen: bool| {
                    let frozen_image = frozen.then(|| drag_freeze::frozen_image(&live));
                    let image = frozen_image.as_ref().unwrap_or(&live);
                    let bounds = scale.map_or((width, height), |scale| {
                        pipeline::lowered((width, height), scale)
                    });
                    let (width, height) = bounds;
                    let pipe = Pipe::Viewport { width, height };
                    let limits = pipeline::Limits {
                        tile_viewport: limits.tile_viewport || fitted_tiles,
                        ..limits
                    };
                    pipeline::plan(&bound.instances, image, sensor, pipe, &limits)
                };
                // A test's drag lowers or freezes only with the budget it sets, whatever
                // the GPU's times, so a slow software GPU's drags stay exact in every other
                // test.
                #[cfg(test)]
                let budget = self.seams.drag_budget;
                #[cfg(not(test))]
                let budget = Some([pipeline::DRAG_BUDGET, pipeline::DRAG_TARGET]);
                let choice = pipeline::DragChoice {
                    zoomed: fitted_extent.and_then(zoomed_at).is_some(),
                    freezes: self.freeze_slow_drags && !moves,
                    // A geometry drag whose frames move is never lowered (decision 181).
                    lowers: self.lower_slow_drags
                        && !moved::moves_frames(
                            self.move_geometry_drags,
                            &self.moving,
                            &gesture.tool,
                        ),
                    budget,
                    memory: limits.budget,
                };
                // Of the plan as it renders, its readouts hosted, as the previous
                // pipeline's are.
                let hosted = |held: &Plan| {
                    let mut hosted = held.clone();
                    readouts::host(&mut hosted, &reading, self.operations, &bound.order);
                    hosted
                };
                let choose = |held: &Plan| {
                    let from = super::drag_scale::from(held, tool?)?;
                    let frozen = || at(None, true).ok();
                    choice.of(previous, held, from, || hosted(held), frozen)
                };
                // A step's cost on trial by the times its last step left, its frozen passes
                // left out, as `preview --change` takes it.
                let cost = |held: &Plan| {
                    let from = super::drag_scale::from(held, tool?)?;
                    let frozen = pipeline::frozen_after(held, from);
                    previous?.drag_cost(&hosted(held), from, &frozen)
                };
                // A test's trial pays or not as it says, whatever the GPU's times.
                let keep = |fitted_ms, lowered_ms| {
                    #[cfg(test)]
                    if self.seams.drag_budget.is_some() {
                        return !self.seams.trials_fail;
                    }
                    pipeline::pays(fitted_ms, lowered_ms)
                };
                let trials = open.viewport.drag_memory.of(&gesture.tool);
                let judge = pipeline::DragJudge::new(cost, keep, trials);
                let fitted = || fitted.map_or_else(plan_fitted, Ok);
                (open.viewport.lowering).plan(fitted, hold, at, choose, judge)?
            }
            None => hold(fitted.map_or_else(plan_fitted, Ok)?),
        };
        let extent = fitted_extent.unwrap_or_else(|| plan.extent());
        let placed = zoomed_at(extent);
        // Zoomed past Fit, the detail's plan of the region the view shows at the scale it
        // renders, over the fitted pipeline's demosaic image, or in a tiled viewport the raw
        // stage's output it keeps (decision 99). Where it cannot render yet, with an
        // operation it refuses, the frame stays at Fit, and why is kept for the batch's
        // `View` to be refused with.
        let refuse = |why: String| {
            tracing::debug!(target: "pipe", "zoom: stays at Fit: {why}");
            Some(SessionError::Zoom(why))
        };
        let kept = open.viewport.detail.as_ref();
        // Told what White balance applied, as the fitted plan is (decision 27).
        let after_white_balance = pipeline::detail_image(&live, &plan);
        // The detail's margin, none while a geometry drag's hold is in force, the fitted
        // plan's just decided (decisions 16 and 99).
        let anticipate = detail_anticipate(self.view.anticipate_move, open.viewport.held());
        let (image, device) = (&after_white_balance, &self.limits);
        let instances = &bound.instances;
        let plan_detail = |fitted: &Plan| -> Result<Option<([u32; 4], f64, Plan)>, String> {
            let Some(placed) = &placed else {
                return Ok(None);
            };
            let region = detail_region(kept, placed, anticipate, device)?;
            let source = (fitted.cached.first())
                .map(|&op| fitted.operations[op].output_desc)
                .ok_or_else(|| "the viewport keeps no image a detail reads".to_owned())?;
            // The instances the detail runs over that source: from a mosaic, demosaic and
            // every later one, as an export's tiles run them.
            let after = pipeline::detail_instances(instances, fitted);
            let scale = placed.render;
            let plan_at = |region| {
                let detail = Pipe::Detail { region, scale };
                pipeline::plan(&after, image, source, detail, &limits)
            };
            let (region, planned) = bound_detail(region, placed, anticipate, device, plan_at)?;
            Ok(Some((region, scale, planned)))
        };
        let mut detail = plan_detail(&plan);
        // What the fitted pipeline counts the detail at with nothing parked: its plan over
        // the untiled plan's source, before a tiled one takes the raw stage's output.
        let counted = match &detail {
            Ok(Some((_, _, planned))) => Some(pipeline::detail_bytes(planned)),
            _ => None,
        };
        // One budget for both pipelines (decision 99): where the detail takes them past it,
        // the fitted pipeline gives up demosaic's full-resolution image first, its plan
        // tiled within the budget less the detail, and the detail starts from the raw
        // stage's output it keeps; what passes the budget still is logged.
        if let Ok(Some((_, _, planned))) = &detail {
            // With the results its detail keeps parked, the tools turned off, at least as it
            // was counted with them on.
            let own = (open.viewport.detail.as_ref()).map_or_else(
                || pipeline::detail_bytes(planned),
                |d| d.results.counted_beside(planned),
            );
            // A held plan the detail takes past the budget, where the plan it holds stays
            // within it, gives way to that one, tiled or not: a hold never tiles the
            // viewport nor passes the budget beside the detail (decision 16).
            let over = |fitted: &Plan| fitted.bytes() + own > limits.budget;
            // A kept step's fitted plan, made where its own passes the budget beside the
            // detail.
            let unheld = match unheld {
                None if dragging && over(&plan) => Some(plan_fitted()?),
                unheld => unheld,
            };
            // A frozen plan the detail takes past the budget gives way to the plan of the
            // ordinary layout, and the gesture no longer freezes, so the frozen layout's
            // scratch never takes the memory the detail needs (decision 176).
            if (open.viewport.lowering).frozen()
                && over(&plan)
                && let Some(unfrozen) = &unheld
            {
                tracing::debug!(target: "memory", "drag: does not freeze: with the detail's {:.0} MiB its frozen layout, {:.0} MiB, passes the {:.0} MiB budget", pipeline::mebibytes(own), pipeline::mebibytes(plan.bytes()), pipeline::mebibytes(limits.budget));
                open.viewport.lowering = pipeline::Lowering::Fitted;
                plan = unfrozen.clone();
            }
            if let Some(unheld) = unheld.filter(|unheld| over(&plan) && !over(unheld)) {
                tracing::debug!(target: "pipe", "hold: falls back to the fitted plan: with the detail's {:.0} MiB it passes the budget", pipeline::mebibytes(own));
                open.viewport.holding = pipeline::Holding::default();
                plan = unheld;
            }
            let beside = pipeline::fitted_beside(&plan, own, &limits);
            let tiled = beside.and_then(|within| {
                pipeline::plan(instances, image, open.raw.sensor, pipe, &within).ok()
            });
            if let Some((tiled, within)) = tiled.zip(beside).filter(|(t, _)| t.tiled.is_some()) {
                tracing::debug!(
                    target: "memory",
                    "zoom: the fitted pipeline tiles, giving up demosaic's full-resolution image: {:.0} MiB with the detail's {:.0} MiB passes the {:.0} MiB budget",
                    pipeline::mebibytes(plan.bytes()),
                    pipeline::mebibytes(own),
                    pipeline::mebibytes(limits.budget)
                );
                // Held as the untiled plan was, within what the detail leaves.
                let previous = open.viewport.pipeline.as_ref().map(Pipeline::plan);
                let plan_at = |hold| {
                    pipeline::plan_held(instances, image, open.raw.sensor, pipe, &within, hold)
                };
                plan = (open.viewport.holding).plan(dragging, previous, tiled, &within, plan_at);
                fitted_limits = within;
                detail = plan_detail(&plan);
            }
        }
        #[cfg(test)]
        {
            self.seams.fitted_plans += fitted_plans.get();
        }
        // The fitted scale held through a geometry drag, which the frame carries.
        let held = (plan.fitting).and_then(|fitting| fitting.held.then_some(fitting.scale));
        // The bounds the plan fits the photo in: a lowered drag's, else the viewport's.
        let bounds = pipeline::viewport_bounds(plan.pipe).unwrap_or((width, height));
        let detail = match detail {
            Ok(detail) => detail,
            Err(why) => {
                self.view.zoom_refused = refuse(why);
                None
            }
        };
        // The instances the detail runs over its source, for its whole-image results.
        let after = pipeline::detail_instances(&bound.instances, &plan);
        // Through a geometry drag the detail holds its stages at the zoom's scale itself,
        // which the rounding of their sizes would move at each step below 100%, and pads its
        // first region, so its copy or downscale stays, and its region, placed at that scale,
        // lies inside them at the photo's edges; any other render ends the hold (decision
        // 16). It holds within what the budget leaves it beside the fitted plan, so both
        // holds' headroom counts in decision 99's one budget.
        let detail = detail.map(|(region, scale, planned)| {
            let within = pipeline::detail_within(&plan, &planned, &limits);
            let source = planned.input;
            let detail = Pipe::Detail { region, scale };
            let plan_at = |hold: pipeline::Hold| {
                let hold = pipeline::Hold { scale, ..hold };
                pipeline::plan_held(&after, image, source, detail, &limits, hold)
            };
            let previous = (open.viewport.detail.as_ref()).map(|kept| kept.pipeline.plan());
            let holding = &mut open.viewport.detail_holding;
            (
                region,
                scale,
                holding.plan(dragging, previous, planned, &within, plan_at),
            )
        });
        if detail.is_none() {
            open.viewport.detail_holding = pipeline::Holding::default();
        }
        // The last round's buffers the detail keeps go first where it and the fitted pipeline
        // would pass the budget, zoomed or at Fit, before the fitted pipeline makes its
        // buffers beside them.
        if let Some(kept) = &mut open.viewport.detail
            && kept.results.spare_bytes() > 0
            && plan.bytes() + kept.bytes() > limits.budget
        {
            tracing::debug!(
                target: "memory",
                "zoom: the last round's {:.0} MiB of buffers the detail kept, let go",
                pipeline::mebibytes(kept.results.spare_bytes())
            );
            kept.results.let_spare_go();
        }
        // At Fit, the detail kept is the first to go where it takes the fitted pipeline past
        // the budget, the results it keeps parked before it; going back past Fit builds it
        // again.
        if placed.is_none()
            && let Some(kept) = &mut open.viewport.detail
            && plan.bytes() <= limits.budget
        {
            let parked = kept.results.parked_bytes();
            if parked > 0 && plan.bytes() + kept.bytes() > limits.budget {
                tracing::debug!(
                    target: "memory",
                    "zoom: the results the detail kept at Fit keeps parked, {:.0} MiB, let go",
                    pipeline::mebibytes(parked)
                );
                kept.results.let_parked_go();
            }
            let own = kept.bytes();
            if plan.bytes() + own > limits.budget {
                tracing::debug!(
                    target: "memory",
                    "zoom: the detail pipeline kept at Fit, {:.0} MiB, freed: with the fitted pipeline's {:.0} MiB it passes the {:.0} MiB budget",
                    pipeline::mebibytes(own),
                    pipeline::mebibytes(plan.bytes()),
                    pipeline::mebibytes(limits.budget)
                );
                open.viewport.detail = None;
            }
        }
        // A tool's picker measures nothing in a lowered or frozen render, its reading the
        // last exact render's until the settle's measures again (decisions 132 and 176).
        let approximate = open.viewport.lowering.approximate();
        let probing = (probe && !approximate)
            .then(|| {
                let image = &live;
                pickers::probing(
                    &mut self.pickers,
                    &plan,
                    &bound.instances,
                    &bound.order,
                    image,
                    self.applied,
                )
            })
            .flatten();
        // The setup work the fitted plan left out, which the frame at Fit waits for, and
        // with the detail's the frame zoomed; their jobs are added once the render has
        // planned (decision 179).
        let fitted_deferred = !plan.deferred.is_empty();
        self.setup.planned = plan.deferred.clone();
        if let Some((_, _, planned)) = &detail {
            self.setup.planned.extend(planned.deferred.iter().cloned());
        }
        // The readouts of `reading`, hosted where their operation would run.
        readouts::host(&mut plan, &reading, self.operations, &bound.order);
        open.viewport.fitted_limits = Some(fitted_limits);
        let taking = Instant::now();
        open.viewport.cpu.planning = Some(taking - started);
        // Its buffers made under scopes of their own: where the GPU has no memory for an
        // untiled plan, demosaic's full-resolution image goes first, the detail kept with it.
        // The photo's plans are made from then on tiled, within a byte less than that plan's
        // buffers (decision 14), and the frame is rendered again: the same frame, but with
        // haze removal on, whose estimate moves to the viewport's scale until the next photo
        // (decision 15).
        let (untiled, bytes) = (plan.tiled.is_none(), plan.bytes());
        let memory = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::Validation);
        #[cfg(test)]
        (self.seams.fitted_beside_detail).push(open.viewport.detail.is_some());
        let built = match (open.viewport.pipeline.take(), open.viewport.trimmed.take()) {
            // A slider drag's step keeps the larger buffers its release wants again.
            (Some(pipeline), _) if slider_step => {
                pollster::block_on(pipeline.update_for_drag(&self.gpu, plan))
            }
            (Some(pipeline), _) => pollster::block_on(pipeline.update(&self.gpu, plan)),
            (None, trimmed) => {
                let built = match trimmed {
                    // After memory was freed, from what it kept: its kernels and the raw
                    // stage's output (decision 122).
                    Some(trimmed) => {
                        let built = Pipeline::from_trimmed(&self.gpu, plan, input, trimmed);
                        pollster::block_on(built)
                    }
                    // The photo's first, taking the kernels earlier photos compiled; the
                    // session keeps its own, so a build that fails loses none of them.
                    None => {
                        let kernels = self.kernels.clone();
                        let built = Pipeline::with_kernels(&self.gpu, plan, input, kernels);
                        pollster::block_on(built)
                    }
                };
                #[cfg(test)]
                if let Ok(pipeline) = &built {
                    self.seams.compiled += pipeline.compiled();
                }
                built
            }
        };
        let validation = pollster::block_on(validation.pop()).map(|error| error.to_string());
        let out_of_memory = pollster::block_on(memory.pop()).map(|error| error.to_string());
        #[cfg(test)]
        let out_of_memory = out_of_memory.or_else(|| {
            std::mem::take(&mut self.seams.fitted_out_of_memory)
                .then(|| "a test's allocation failed".to_owned())
        });
        if let Some(error) = &out_of_memory
            && untiled
            && bytes <= limits.budget
        {
            tracing::warn!(
                target: "memory",
                "the fitted pipeline: out of memory for its {:.0} MiB: planned again in tiles, demosaic's full-resolution image going first: {error}",
                pipeline::mebibytes(bytes)
            );
            // The detail with it, which reads that image as its source; the render that
            // follows builds it again.
            drop(built);
            open.viewport.detail = None;
            open.viewport.short_of_memory = Some(bytes - 1);
            // Taken above for this render, which starts again.
            self.view.overview_behind = behind;
            self.view.round_behind = round_behind;
            return self.render_frame(since, dragging, events, probe, reduced, waiting);
        }
        // The scopes' errors first, which a build that failed may have caused.
        if let Some(error) = out_of_memory.or(validation) {
            drop(built);
            self.start_over();
            return Err(SessionError::Gpu(error));
        }
        let pipeline = built?;
        open.viewport.cpu.taking = Some(taking.elapsed());
        let pipeline = open.viewport.pipeline.insert(pipeline);
        // The readouts asked, counted after their operation's last pass (decision 19), the
        // reading photo mode's at its places as this plan holds them (decision 139), the
        // pointer's mapped back through this edit's geometries.
        let places = (self.photo_modes)
            .places(|at| Some(Geometries::of(&bound.instances, &live).ok()?.back(at)));
        (self.readouts).place_mode(places, pipeline.plan(), &bound.instances, &live);
        self.readouts.ask_pipeline(&self.gpu, pipeline, approximate);
        #[cfg(test)]
        if let Some(chunking) = self.seams.chunking {
            pipeline.set_chunking(chunking);
        }
        // A thumbnail reading what this frame writes stops before it, and the others wait
        // for the editing to pause.
        let path = open.sidecar.path.with_extension("");
        (self.thumbnails.rendered).before_frame(&path, &self.jobs.control, pipeline);
        *self
            .thumbnails
            .last_change
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        let output = pipeline.output();
        let desc = output.desc();
        let bytes = desc.buffer_size();

        // Into the display buffer the client was not sent last, copied in the render's
        // last chunk (decision 112).
        let size = (desc.width, desc.height);
        let (display, fresh) = Display::for_frames(&self.gpu, self.display.take(), size, bytes);
        let display = self.display.insert(display);
        let next = 1 - display.published;
        // Whether the display holds this plan's fitted frame already, taken before a zoomed
        // render that stays at Fit may have rendered the fitted pipeline unpublished.
        let fitted_current = !due(pipeline, fresh);
        // A tool's colour picker measured at its operation while what it reads changes,
        // in the same chunk, right after the operation's last pass.
        let mut recorded = None;
        // Whether a gesture's change leaves the detail pending, the fitted frame standing
        // in for it (decision 99).
        let mut detail_pending = false;
        'detail: {
            let Some((region, scale, planned)) = detail else {
                break 'detail;
            };
            // The fitted frame, rendered where the edit or the size changed it; else the
            // one published, which the overview shows again.
            let fitted_due = !fitted_current;
            let (source, key) = (pipeline.detail_source()).expect("a viewport's first cache point");
            // What the frame shown last is, kept should this render not publish one.
            let was_shown = (open.viewport.detail.as_ref())
                .map_or((region, scale, anticipate, false, None), |d| {
                    (d.region, d.scale, d.anticipate, d.shown, d.pending)
                });
            let (old, old_display, mut results) = match open.viewport.detail.take() {
                Some(old) => (Some(old.pipeline), Some(old.display), old.results),
                None => (None, None, Results::with_kernels(pipeline.shared_kernels())),
            };
            #[cfg(test)]
            if let Some(edge) = self.seams.areas.edge {
                results = results.with_area_edge(edge);
            }
            // Keyed on that image, its whole-image passes left out where their results are
            // held, and the rounds that compute those whose key changed, haze removal's
            // estimate borrowed from the fitted pipeline (decision 99). One the GPU cannot
            // bind, as an export's, leaves the frame at Fit. Its rounds' tiles are sized within
            // what the fitted pipeline and the detail's own buffers, made before them, leave of
            // the budget first, the source they read counted as theirs, as an export's tiles
            // count their input; where the fitted pipeline passes the budget alone, tiled
            // still, within the budget, and never past the ceiling below.
            let instances = &after;
            // As made: a plan taken in place may use less of its buffers than they hold.
            let fitted_bytes = pipeline.bytes();
            // What the fitted pipeline leaves, its source the detail's too; the detail's own
            // buffers come off it in `Results::plan`, once its whole-image scratch is at the
            // size it keeps.
            let left = if fitted_bytes <= limits.budget {
                (limits.budget).saturating_sub(fitted_bytes - source.buffer().size())
            } else {
                limits.budget
            };
            // Where no round tile fits what they leave, the budget, but never past the
            // ceiling the GPU's free memory sets for both pipelines and the round together
            // (decision 117): at 77% on a 61 MP photo the whole budget beside the untiled
            // fitted pipeline came to 8.3 GB of the Radeon 780M's 8.5. What it leaves beside
            // the fitted pipeline; the detail comes off it as off `left`.
            let taken = fitted_bytes - source.buffer().size();
            let ceiling = (self.view.ceiling).map(|ceiling| ceiling.saturating_sub(taken));
            let planned = results.plan(
                planned,
                key,
                instances,
                &live,
                &limits,
                left,
                ceiling,
                Some(pipeline),
                old.as_ref().filter(|old| old.reads(&source)),
            );
            let (planned, rounds) = match planned {
                Ok(planned) => planned,
                Err(error) => {
                    self.view.zoom_refused = refuse(error.to_string());
                    break 'detail;
                }
            };
            if let Some(counted) = counted {
                results.count_beside(scale, counted);
            }
            self.setup.planned.extend(rounds.deferred().cloned());
            // During a gesture, a change that would rerun a whole-image round leaves the
            // detail as it is, pending, and the frame is the fitted one, as at Fit (decision
            // 99): the drag runs no round, and the detail, its rounds run, follows the
            // gesture's end. A detail not built yet renders.
            let (old, old_display) = match (old, old_display) {
                (Some(kept), Some(display)) if dragging && !rounds.is_empty() => {
                    let (region, scale, anticipate, ..) = was_shown;
                    open.viewport.detail = Some(Detail {
                        pipeline: kept,
                        results,
                        display,
                        region,
                        scale,
                        anticipate,
                        shown: false,
                        pending: Some(DetailPending::Drag),
                    });
                    detail_pending = true;
                    break 'detail;
                }
                old => old,
            };
            let round_bytes = rounds.bytes();
            #[cfg(test)]
            let had = old
                .as_ref()
                .map_or_else(|| pipeline.kernels(), Pipeline::kernels);
            // Its buffers and its display pair made under a scope of their own: a detail the
            // GPU has no memory for, or refuses, leaves the frame at Fit, as a refused one
            // does, rather than failing the frame and the fitted pipeline with it. The detail
            // pipeline is rebuilt where the fitted pipeline holds its source in another
            // buffer, or describes it otherwise, as a new white balance does.
            let memory = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let validation = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::Validation);
            let built = results.pipeline(&self.gpu, planned, source.clone(), old);
            let built = pollster::block_on(built);
            let built = built.map(|built| {
                let output = built.output().desc();
                let size = (output.width, output.height);
                let bytes = output.buffer_size();
                let (display, fresh) = Display::for_frames(&self.gpu, old_display, size, bytes);
                (built, display, fresh)
            });
            let validation = pollster::block_on(validation.pop());
            let out_of_memory = pollster::block_on(memory.pop()).or(validation);
            // Nothing of the fitted pipeline's is recorded yet, so the frame stays at Fit;
            // the next render that wants the detail builds it afresh.
            let (built, mut detail_display, detail_fresh) = match (built, out_of_memory) {
                (Ok(built), None) => built,
                (Err(error), _) => {
                    tracing::error!(target: "pipe", "zoom: stays at Fit: the detail pipeline: {error}");
                    self.view.zoom_refused = Some(SessionError::Zoom(error.to_string()));
                    break 'detail;
                }
                (Ok(_), Some(error)) => {
                    tracing::error!(target: "pipe", "zoom: stays at Fit: the detail on the GPU: {error}");
                    self.view.zoom_refused = Some(SessionError::Zoom(error.to_string()));
                    break 'detail;
                }
            };
            #[cfg(test)]
            {
                self.seams.compiled += built.kernels() - had;
            }
            let mut detail = built;
            // In chunks as the fitted frame is, and so is each tile of its rounds (decision
            // 112).
            let chunking = pipeline::Chunking::Bounded(pipeline::CHUNK_BOUND);
            #[cfg(test)]
            let chunking = self.seams.chunking.unwrap_or(chunking);
            detail.set_chunking(chunking);
            // Both pipelines' buffers as made, the detail's but the source it reads in place and
            // with its display pair and the results it keeps parked, but where the round lets
            // them go first, and the largest round tile's while it runs, or the last round's
            // buffers the detail kept, which that tile takes, where they are more.
            let display_pair = 2 * detail.output().desc().buffer_size();
            let parked = if rounds.takes_parked {
                0
            } else {
                results.parked_bytes()
            };
            let own = detail.bytes() - source.buffer().size() + display_pair + parked;
            let peak = fitted_bytes + own + round_bytes.max(results.spare_bytes());
            let detail_output = detail.output();
            let detail_desc = detail_output.desc();
            let detail_bytes = detail_desc.buffer_size();
            // The detail, rendered where the edit, its region or its scale changed it;
            // else the one published, shown again.
            let detail_due = due(&detail, detail_fresh);
            // Where its rounds are due, outside a drag's step and but for the exact frame
            // after one, the interim first (decision 99): the detail rendered from the fitted
            // pipeline's results of this edit, resampled into the buffers the rounds write,
            // the rounds left to that exact frame. Planned here, run once the fitted chunks
            // are submitted, should the fitted pipeline then hold each result.
            let no_interim = exact;
            #[cfg(test)]
            let no_interim = no_interim || self.seams.no_interim;
            let interim = if dragging || no_interim || rounds.is_empty() {
                None
            } else {
                let planned = results.interim(&self.gpu, &rounds, pipeline);
                pollster::block_on(planned).unwrap_or_else(|error| {
                    tracing::error!(target: "pipe", "zoom: no interim frame: its kernel: {error}");
                    None
                })
            };
            let detail_due = detail_due || interim.is_some();
            // The frame shown is this one already: the detail of this very plan at this region
            // and scale, not pending, beside the fitted frame of its pipeline's plan, which went
            // out as its overview, with no round to run and nothing for a tool's picker to
            // measure, as a change the view plans out leaves it. Nothing is rendered or
            // published, as at Fit, but while a tool's view is on, the edit's frame beside it
            // is read for the scopes and the Colour picker (decision 107). The fitted
            // pipeline beside the detail never renders a slider drag's lower scale (decision
            // 132), and a lowered frame shown is a fitted one, so the zoom shown differs and
            // renders.
            if !fitted_due
                && !detail_due
                && rounds.is_empty()
                && probing.is_none()
                && behind.is_none()
                && shown == (Some((region, scale)), None)
            {
                open.viewport.detail = Some(Detail {
                    pipeline: detail,
                    results,
                    display: detail_display,
                    region,
                    scale,
                    anticipate,
                    shown: true,
                    pending: None,
                });
                self.shown_current();
                self.edit_reread(events);
                return Ok(None);
            }
            let detail_next = if detail_due {
                1 - detail_display.published
            } else {
                detail_display.published
            };
            // The detail first (decision 99): where both are due and the detail reads
            // nothing the fitted passes write, its source and any result it borrows
            // current, the fitted frame follows in a frame of its own, once no command
            // waits, or with this frame's passes once it has waited `OVERVIEW_LAG`. A
            // tool's picker, measuring in the fitted passes, keeps them together. So does
            // a new size beside a plan already rendered, which leaves the frame that
            // follows nothing due to fill its display with; one whose plan is due, as a
            // held geometry step's (decision 16), follows as any other. So does an interim,
            // which reads the fitted results.
            let overdue = behind.is_some_and(|since| since.elapsed() >= OVERVIEW_LAG);
            let deferred = fitted_due
                && detail_due
                && !(fresh && pipeline.rendered())
                && !overdue
                && probing.is_none()
                && interim.is_none()
                && pipeline.lends_current();
            let fitted_due = fitted_due && !deferred;
            // One frame of bounded turns (decisions 99 and 112): the fitted pipeline's
            // chunks where due, its copy in the last, then an interim's passes, then the
            // detail's, its copy in its last, at most two chunks in flight across them all.
            let start = Instant::now();
            let mut flight = moved::in_flight(self.moving.reading.as_ref());
            let fitted = if fitted_due {
                let probe = Self::probe(
                    self.pickers.probe_mut(),
                    &self.gpu,
                    probing.as_ref(),
                    &mut recorded,
                );
                let into = &display.buffers[next];
                let copy = |encoder: &mut wgpu::CommandEncoder| {
                    encoder.copy_buffer_to_buffer(output.buffer(), 0, into, 0, bytes);
                };
                pipeline
                    .submit_chunks(&self.gpu, &mut flight, probe, copy)
                    .map(Some)
            } else {
                Ok(None)
            };
            // The rounds that must run, after the fitted pipeline's chunks, which may write
            // the source they read: each tile in its own chunks, waited for before the next
            // (decisions 99 and 112). Their buffers are made under a scope of their
            // own: a round the GPU cannot build or hold leaves the frame at Fit, as a detail
            // it cannot hold does, the fitted frame rendered there, and the next render that
            // wants the detail builds it afresh.
            // An interim's passes instead, once the fitted pipeline holds every result they
            // read, in a submission of their own among the frame's chunks, the rounds left
            // to the exact frame; else every fitted chunk done first, so a tile's chunks,
            // outside the two in flight, never make a third.
            let interim = interim.filter(|passes| fitted.is_ok() && passes.holds(pipeline));
            let fitted = match (fitted, &interim) {
                (Ok(fitted), Some(passes)) => {
                    passes.submit(&self.gpu, &mut flight).map(|()| fitted)
                }
                (Ok(fitted), None) if !rounds.is_empty() => {
                    flight.drain(&self.gpu).map(|()| fitted)
                }
                (fitted, _) => fitted,
            };
            // They give way to a command waiting only where this frame renders no fitted
            // chunk, as the exact frame after an interim does (`Self::round_frame`).
            let waiting = waiting.filter(|_| !fitted_due);
            let rounds = if rounds.is_empty() || fitted.is_err() || interim.is_some() {
                (Ok(Some(Timings::default())), None)
            } else {
                #[cfg(test)]
                self.seams.in_flight_at_rounds.push(flight.len());
                #[cfg(test)]
                self.seams.rounds_ran.push(rounds.operations());
                #[cfg(test)]
                {
                    self.seams.round_tiles.push(rounds.tiles());
                    self.seams.round_bytes.push(rounds.bytes());
                }
                let memory = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::OutOfMemory);
                let validation = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::Validation);
                let ran = match waiting {
                    Some(waiting) => pollster::block_on(
                        results.run_giving_way(&self.gpu, rounds, &source, chunking, waiting),
                    ),
                    None => pollster::block_on(results.run(&self.gpu, rounds, &source, chunking))
                        .map(Some),
                };
                let validation = pollster::block_on(validation.pop());
                (ran, pollster::block_on(memory.pop()).or(validation))
            };
            let rounds = match rounds {
                (Ok(Some(rounds)), None) => rounds,
                // A command waits: no frame, the detail kept as it was shown, the fitted
                // frame and the exact one still owed as they were (decision 99).
                (Ok(None), None) => {
                    let (region, scale, anticipate, shown, pending) = was_shown;
                    open.viewport.detail = Some(Detail {
                        pipeline: detail,
                        results,
                        display: detail_display,
                        region,
                        scale,
                        anticipate,
                        shown,
                        pending,
                    });
                    self.view.overview_behind = behind;
                    self.view.round_behind = round_behind;
                    return Ok(None);
                }
                (Err(error), _) => {
                    tracing::error!(target: "pipe", "zoom: stays at Fit: a round: {error}");
                    self.view.zoom_refused = Some(SessionError::Zoom(error.to_string()));
                    break 'detail;
                }
                (Ok(_), Some(error)) => {
                    tracing::error!(target: "pipe", "zoom: stays at Fit: a round on the GPU: {error}");
                    self.view.zoom_refused = Some(SessionError::Zoom(error.to_string()));
                    break 'detail;
                }
            };
            let recording = match &fitted {
                Ok(_) if detail_due => {
                    let into = &detail_display.buffers[detail_next];
                    let copy = |encoder: &mut wgpu::CommandEncoder| {
                        let from = detail_output.buffer();
                        encoder.copy_buffer_to_buffer(from, 0, into, 0, detail_bytes);
                    };
                    detail
                        .submit_chunks(&self.gpu, &mut flight, None, copy)
                        .map(Some)
                }
                _ => Ok(None),
            };
            *reduced = recorded.is_some();
            #[cfg(test)]
            Self::poison(
                self.seams.poison.as_ref(),
                &self.gpu,
                *reduced,
                self.readouts.recording,
            );
            let probed = matches!(fitted, Ok(Some((_, true))));
            let probing = probing.filter(|probing| probing.missed() || probed);
            let (rendered_fitted, rendered_detail) = (fitted_due, detail_due);
            // Both pipelines' passes, the fitted one's first, timed once both are done.
            let read = fitted.and_then(|fitted| {
                let recording = recording?;
                flight.drain(&self.gpu)?;
                let mut timings = match fitted {
                    Some((fitted, _)) => pipeline.timings(&self.gpu, fitted)?,
                    None => Timings::default(),
                };
                timings.passes.extend(rounds.passes);
                if let Some((recording, _)) = recording {
                    let detail_timings = detail.timings(&self.gpu, recording)?;
                    timings.passes.extend(detail_timings.passes);
                }
                Ok(timings)
            });
            // A frame whose chunks' end was not seen publishes neither frame: each pipeline,
            // taken as rendered once its last chunk is submitted, renders again into its
            // display, and the detail is kept, the frame shown still the one published last.
            let mut timings = match read {
                Ok(timings) => timings,
                Err(error) => {
                    if rendered_fitted {
                        pipeline.forget_render();
                    }
                    if rendered_detail {
                        detail.forget_render();
                    }
                    let (region, scale, anticipate, shown, pending) = was_shown;
                    open.viewport.detail = Some(Detail {
                        pipeline: detail,
                        results,
                        display: detail_display,
                        region,
                        scale,
                        anticipate,
                        shown,
                        pending,
                    });
                    return Err(error.into());
                }
            };
            timings.wall_ms = start.elapsed().as_secs_f64() * 1e3;
            // The fitted frame published renders the edit as it is, rendered now or not,
            // but where it follows: this frame then has no overview, so nothing shows the
            // fitted frame of an earlier edit beside the detail.
            if rendered_fitted {
                display.published = next;
            }
            if !deferred {
                display.through = self.applied;
            }
            detail_display.published = detail_next;
            detail_display.through = self.applied;
            let overview = (!deferred).then(|| Overview {
                buffer: display.buffers[display.published].clone(),
                width: desc.width,
                height: desc.height,
            });
            if deferred {
                self.view.overview_behind = Some(behind.unwrap_or(since));
            }
            // An interim stands in for the exact frame, which renders the detail again from
            // the operations it stood in for, with the same keys, once the rounds have run.
            let pending = interim.as_ref().map(|passes| {
                results.interim_ran(passes);
                detail.forget_from(passes.operations());
                self.view.round_behind = Some(round_behind.unwrap_or(since));
                DetailPending::Interim
            });
            let buffer = detail_display.buffers[detail_next].clone();
            open.viewport.detail = Some(Detail {
                pipeline: detail,
                results,
                display: detail_display,
                region,
                scale,
                anticipate,
                shown: true,
                pending,
            });
            if peak > open.viewport.zoom_peak {
                open.viewport.zoom_peak = peak;
                tracing::debug!(
                    target: "perf",
                    "zoom: peak {:.0} MiB for both pipelines' buffers, {:.0} MiB of them the fitted pipeline's, against the {:.0} MiB budget",
                    pipeline::mebibytes(peak),
                    pipeline::mebibytes(fitted_bytes),
                    pipeline::mebibytes(limits.budget)
                );
            }
            let published = publish_time(
                #[cfg(test)]
                &self.seams,
            );
            open.history.published(published);
            // The scopes and the Colour picker read the fitted frame, so they give the
            // same values at every zoom (decisions 19, 79 and 99): where it follows, as
            // it does; while a view is on, the edit's beside it (decision 107). The exact
            // frame after an interim carries the interim's again, read once.
            self.probed(probing, recorded, events);
            let whole = [desc.width, desc.height];
            let counted = exact && !rendered_fitted;
            let overview_read = overview.as_ref().filter(|_| !counted);
            let read = overview_read.and_then(|o| self.frame_read(&o.buffer, whole));
            if let Some((read, size)) = read {
                self.count(&read, size, self.applied, events);
                self.sample(&read, size, events);
            }
            return Ok(Some(Frame {
                buffer,
                width: detail_desc.width,
                height: detail_desc.height,
                through: self.applied,
                timings,
                latency_ms: since.elapsed().as_secs_f64() * 1e3,
                place: FramePlace::detail(extent, region, scale),
                overview,
                detail_pending: pending.is_some(),
                setup_pending: !self.setup.planned.is_empty(),
                moved: None,
            }));
        }
        // At Fit the detail pipeline is kept, not rendered; past it, a gesture's change
        // leaves it pending, the fitted frame standing in for it.
        if let Some(detail) = &mut open.viewport.detail {
            detail.shown = false;
            detail.pending = detail_pending.then_some(DetailPending::Drag);
        }
        // A lowered drag's frame at its own bounds' scale, which a client draws resampled to
        // the fitted size, as a held one (decision 132).
        let place = match held {
            Some(scale) => FramePlace::held(extent, scale),
            None => FramePlace::fitted(extent, bounds),
        };
        // The frame shown is this one already: the fitted frame, its pipeline's of this very
        // plan in the display at this place, with nothing for a tool's picker to measure, as
        // a change the view plans out leaves it (Crop's margins while its photo mode shows
        // the photo uncropped). Nothing is rendered or published, so the turn's facts go out
        // at once, but while a tool's view is on, the edit's frame beside it is read for the
        // scopes and the Colour picker, which a change the view plans out moves (decision
        // 107).
        if fitted_current
            && display.place == Some(place)
            && probing.is_none()
            && shown == (None, detail_pending.then_some(DetailPending::Drag))
        {
            self.shown_current();
            self.edit_reread(events);
            return Ok(None);
        }
        let probe = Self::probe(
            self.pickers.probe_mut(),
            &self.gpu,
            probing.as_ref(),
            &mut recorded,
        );
        #[cfg(test)]
        if let Some(hold) = self.seams.chunks.take() {
            pipeline.hold_chunks(move || hold.wait());
        }
        // In chunks of bounded GPU time, each a turn at the submit gate, the copy into the
        // display buffer in the last (decision 112); no command is taken between them, but a
        // geometry drag's waiting steps are read for their placements (decision 181).
        let flight = moved::in_flight(self.moving.reading.as_ref());
        let rendered = pipeline.render_probing(&self.gpu, probe, flight, |encoder| {
            encoder.copy_buffer_to_buffer(output.buffer(), 0, &display.buffers[next], 0, bytes);
        });
        *reduced = recorded.is_some();
        #[cfg(test)]
        Self::poison(
            self.seams.poison.as_ref(),
            &self.gpu,
            *reduced,
            self.readouts.recording,
        );
        let probing =
            probing.filter(|probing| probing.missed() || matches!(rendered, Ok((_, true))));
        // A render whose end was not seen leaves the display as it was: the plan is rendered
        // again, never taken as the frame shown.
        let (timings, _) = rendered.inspect_err(|_| pipeline.forget_render())?;
        let display = self.display.as_mut().expect("the display just used");
        display.published = next;
        display.through = self.applied;
        display.place = Some(place);
        // The frame includes every change so far, which the history's merging times from.
        let published = publish_time(
            #[cfg(test)]
            &self.seams,
        );
        open.history.published(published);
        let buffer = display.buffers[next].clone();
        // The reading at the operation on its way; then counted after the copy, if a
        // client asks, then measured under the colour picker on, while a view is on the
        // edit's frame beside it (decision 107); the readings come later.
        self.probed(probing, recorded, events);
        if let Some((read, size)) = self.frame_read(&buffer, [desc.width, desc.height]) {
            self.count(&read, size, self.applied, events);
            self.sample(&read, size, events);
        }
        Ok(Some(Frame {
            buffer,
            width: desc.width,
            height: desc.height,
            through: self.applied,
            timings,
            latency_ms: since.elapsed().as_secs_f64() * 1e3,
            place,
            overview: None,
            detail_pending,
            setup_pending: fitted_deferred,
            moved: None,
        }))
    }
}
