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

//! Rendered thumbnails of the live photo, made from its saved edit once that has settled
//! and as it stops being live (`docs/engine.md`, Rendered thumbnails of the live photo).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use apertrust_base::cache::THUMBNAILS;
use apertrust_base::settings::Choice;
use apertrust_library::ops::{
    self as library, Identity, LibraryEvent, Origin, Thumbnail, ThumbnailKey,
};
use apertrust_library::sidecar::FIRST_COPY;

use super::Upkeep;
use crate::edit::{self, Edit};
use crate::export_job::Snapshot;
use crate::jobs::{self, Context, JobId, Queue, Tasks};
use crate::pipeline::{self, Pipe, Pipeline, Plan, Sources, Still, StillError};
use crate::session::open::EmbeddedRead;
use crate::session::{Engine, Event, Load, Open, Outbox};
use apertrust_plugin::ImageContext;
use apertrust_tools::processing::dynamic_range::Method;

/// How long after the last successful write of the live photo's sidecar its thumbnail is
/// made.
pub const THUMBNAIL_SETTLE: Duration = Duration::from_secs(1);

/// How long a photo never edited, its edit at the defaults, is shown before its thumbnail
/// is made: one flicked past sooner makes none, so its still never runs beside the next
/// photo's open.
pub const UNEDITED_SETTLE: Duration = Duration::from_millis(300);

/// How long after a failed preparation or write the same saved edit is tried again; a
/// departure tries at once.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// The sizes the client asked of each photo of the current folder, or opened alone, by
/// path, with the number of the open or close they were asked in.
type Asked = Arc<Mutex<BTreeMap<PathBuf, AskedOf>>>;

/// What the client asked of one photo.
struct AskedOf {
    open: u64,
    /// Whether it was asked for as a photo opened alone, its events naming its path.
    alone: bool,
    sizes: BTreeSet<u32>,
}

/// A thumbnail job under way, for the saved edit of `hash`.
struct Running {
    hash: [u8; 32],
    job: JobId,
    /// What its still reads of the live pipe in place.
    sources: Sources,
}

/// What a photo's thumbnail was done with for: its saved edit's hash, the raw's stamp, and
/// the Default tone mapper the photo opened on ([`Live::method`]), so a photo with no edit,
/// whose hash is the same on every method, is not done with when it opens on another.
type Done = ([u8; 32], Option<library::RawStamp>, Method);

/// What the live photo `open`'s thumbnail of its saved edit of `hash` is done with for.
fn done_with(open: &Open, hash: [u8; 32]) -> Done {
    (hash, open.raw.stamp, open.thumbnail.method)
}

/// The live photo's rendered thumbnail: the saved edit it is made of and when it is due,
/// after the write it waits for, or, never edited, after its first live frame.
pub(in crate::session) struct Live {
    /// The hash of the edit's file as its open read it, then of each write handed over;
    /// none where its open read none.
    pub(in crate::session) hash: Option<[u8; 32]>,
    /// When the file as its open read it stood saved, which [`THUMBNAIL_SETTLE`] counts
    /// from; none once a write was handed over, whose acknowledgement it waits for.
    pub(in crate::session) saved_at: Option<Instant>,
    /// The commands the last write handed over includes, which the writer reports it
    /// saved by; none before the first.
    pub(in crate::session) through: Option<u64>,
    /// Whether the edit it opened with renders as a photo with no edit does, told as it
    /// goes live, until a change is handed over to be written: while it is, its thumbnail
    /// is due [`UNEDITED_SETTLE`] after its first live frame published (`shown_at`), none
    /// before, and none is made as it leaves.
    pub(in crate::session) unedited: bool,
    /// When its first live frame was published, once the viewport's size is known.
    pub(in crate::session) shown_at: Option<Instant>,
    /// The Default tone mapper as the photo opened, the method a photo with no edit starts
    /// on (decision 142), whatever the setting says later while it is open.
    pub(in crate::session) method: Method,
}

impl Live {
    /// The thumbnail of a photo that opened on a file of `hash` under the Default tone
    /// mapper `method`, saved now: nothing handed over yet, not yet told unedited, and not
    /// yet shown.
    pub(in crate::session) fn opened(hash: Option<[u8; 32]>, method: Method) -> Live {
        Live {
            hash,
            saved_at: Some(Instant::now()),
            through: None,
            unedited: false,
            shown_at: None,
            method,
        }
    }
}

#[derive(Default)]
pub(crate) struct State {
    asked: Asked,
    /// The saved edit of each photo nothing is left to do for, with the raw's size and
    /// modified time as its open read them and the method it opened on: its thumbnails
    /// written, found in the cache already, or refused. A raw replaced since is done with
    /// for no edit.
    done: Arc<Mutex<BTreeMap<PathBuf, Done>>>,
    running: BTreeMap<PathBuf, Running>,
    /// When the saved edit of each photo may be tried again without a departure: after a
    /// failure, or after a live frame cancelled its still.
    not_before: BTreeMap<PathBuf, ([u8; 32], Instant)>,
    pub(in crate::session) generations: BTreeMap<PathBuf, Arc<AtomicU64>>,
    /// How many stills were prepared, for a test.
    #[cfg(test)]
    pub(in crate::session) stills: usize,
}

impl State {
    /// A different saved edit makes every earlier completion and attempt obsolete.
    pub(in crate::session) fn invalidate(&mut self, path: &Path) {
        if let Some(generation) = self.generations.get(path) {
            generation.fetch_add(1, Ordering::Relaxed);
        }
        self.done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(path);
        self.not_before.remove(path);
    }

    /// The client asked for the thumbnail of `photo` of `folder` at `size`, in the open
    /// numbered `open`.
    pub(crate) fn asked(&mut self, open: u64, folder: &Path, photo: &str, size: u32) {
        if Path::new(photo).file_name() != Some(std::ffi::OsStr::new(photo)) {
            return;
        }
        self.ask(open, folder.join(photo), false, size);
    }

    /// The client asked for the thumbnail of the photo opened alone at `path` at `size`,
    /// the latest open or close numbered `open`.
    pub(crate) fn asked_alone(&mut self, open: u64, path: &Path, size: u32) {
        self.ask(open, path.to_owned(), true, size);
    }

    fn ask(&mut self, open: u64, path: PathBuf, alone: bool, size: u32) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = asked.entry(path).or_insert_with(|| AskedOf {
            open,
            alone,
            sizes: BTreeSet::new(),
        });
        // Asked for again the other way, it is told that way from now on.
        (entry.open, entry.alone) = (open, alone);
        entry.sizes.insert(size);
    }

    /// Before a live frame of the photo at `path` is submitted, its pipeline updated:
    /// cancels its still where the frame writes what the still reads in place. An already
    /// submitted read precedes the frame on the same queue, and no later step runs. It is
    /// tried again once the saved edit has settled after this frame, or as the photo
    /// leaves.
    pub(in crate::session) fn before_frame(
        &mut self,
        path: &Path,
        control: &apertrust_base::jobs::Control,
        pipeline: &Pipeline,
    ) {
        self.before(path, control, |sources| pipeline.writes(sources));
    }

    /// [`Self::before_frame`] for a sample-only render a tool's colour picker runs at
    /// operation `op` of the live pipeline, reading its output too with `output`
    /// (decision 79).
    pub(in crate::session) fn before_sample(
        &mut self,
        path: &Path,
        control: &apertrust_base::jobs::Control,
        pipeline: &Pipeline,
        (op, output): (usize, bool),
    ) {
        self.before(path, control, |sources| {
            pipeline.sample_writes(sources, op, output)
        });
    }

    /// Cancels the still of the photo at `path` where the live render about to be
    /// submitted `writes` what it reads.
    fn before(
        &mut self,
        path: &Path,
        control: &apertrust_base::jobs::Control,
        writes: impl Fn(&Sources) -> bool,
    ) {
        self.forget_ended(control);
        let Some(running) = self.running.get(path) else {
            return;
        };
        if !writes(&running.sources) {
            return;
        }
        control.cancel(running.job);
        if let Some(generation) = self.generations.get(path) {
            generation.fetch_add(1, Ordering::Relaxed);
        }
        let hash = running.hash;
        self.running.remove(path);
        let at = Instant::now() + THUMBNAIL_SETTLE;
        self.not_before.insert(path.to_owned(), (hash, at));
    }

    /// The photo at `path` leaves: its still under way submits what it reads of the live
    /// pipe at once, which nothing live writes any more. The job of that still, to wake
    /// its task where it sleeps.
    pub(in crate::session) fn depart(&self, path: &Path) -> Option<JobId> {
        let running = self.running.get(path)?;
        running.sources.hurry();
        Some(running.job)
    }

    /// Forgets the jobs that have ended, their stills read through or never run.
    fn forget_ended(&mut self, control: &apertrust_base::jobs::Control) {
        self.running.retain(|_, running| {
            matches!(
                control.state(running.job),
                Some(jobs::State::Queued | jobs::State::Running)
            )
        });
    }

    #[cfg(test)]
    pub(in crate::session) fn hurried(&self, path: &Path) -> bool {
        (self.running.get(path)).is_some_and(|running| running.sources.hurried())
    }

    /// Whether the still of the photo at `path` reads nothing of the live pipe any more.
    #[cfg(test)]
    pub(in crate::session) fn released(&self, path: &Path) -> bool {
        (self.running.get(path)).is_some_and(|running| running.sources.released())
    }

    #[cfg(test)]
    pub(in crate::session) fn job(&self, path: &Path) -> Option<JobId> {
        self.running.get(path).map(|running| running.job)
    }

    /// Under another setting, every photo's thumbnail is chosen again.
    pub(in crate::session) fn forget_done(&mut self) {
        self.done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.not_before.clear();
    }

    pub(crate) fn clear_asked(&mut self) {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    pub(crate) fn cancel_all(&mut self, control: &apertrust_base::jobs::Control) {
        for generation in self.generations.values() {
            generation.fetch_add(1, Ordering::Relaxed);
        }
        for running in self.running.values() {
            control.cancel(running.job);
        }
    }

    fn done(&self, path: &Path, done: &Done) -> bool {
        self.done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(path)
            == Some(done)
    }

    /// `path`'s thumbnail due at the next tick, whatever retry it waited for: the raw's
    /// histogram it waited for is counted (decision 87).
    pub(in crate::session) fn due(&mut self, path: &Path) {
        self.not_before.remove(path);
    }

    fn finish(&self, path: &Path, done: Done) {
        self.done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_owned(), done);
    }
}

/// What a photo's thumbnail is made from: the viewport pipe at 1024 pixels on its longer
/// side, its output sRGB; `unaltered` where the edit renders as a photo with no edit does,
/// whose render is kept as [`Origin::Opened`]'s and shown at every size, whatever the
/// setting.
pub(in crate::session) struct ThumbnailPlan {
    pub plan: Box<Plan>,
    pub unaltered: bool,
}

impl Engine {
    /// The live photo's saved edit as a thumbnail sees it: the photo's path, the hash of
    /// its sidecar's bytes, and when its thumbnail is due: [`THUMBNAIL_SETTLE`] after the
    /// writer said it was saved, or after the photo opened for one read then, and
    /// [`UNEDITED_SETTLE`] after the first live frame for one never edited at the defaults.
    /// Before an acknowledgement, only as the photo leaves, by the hash of what was handed
    /// over. `None` while nothing can be made: no cache, the photo opening, viewed only,
    /// with a change not handed over, or a write that failed; and as it leaves never
    /// edited, at the defaults.
    fn thumbnail_saved(&self, leaving: bool) -> Option<(PathBuf, [u8; 32], Option<Instant>)> {
        let open = self.open.as_ref()?;
        if self.cache.is_none()
            || open.raw.input.is_none()
            || open.view_only.is_some()
            || open.sidecar.unsaved
        {
            return None;
        }
        // Zoomed past Fit, nothing until the view is back at Fit or the photo leaves: the
        // detail and its whole-image rounds hold most of the budget, and the fitted pipeline,
        // tiled beside them, lends the still no full-resolution image, so the still makes
        // its own, 2.5 GB on a 61 MP photo, which only a measured ceiling counts. Past Fit as the
        // detail renders it, so a factor below Fit is Fit.
        let zoomed = open.viewport.detail.is_some()
            && (self.size).is_some_and(|bounds| {
                crate::view::zoomed(open.placed.extent, bounds, &self.view.zoom).is_some()
            });
        if zoomed && !leaving {
            return None;
        }
        let path = open.sidecar.path.with_extension("");
        // Never edited, at the defaults: rendered once shown a dwell from its first frame
        // drawn, never before, and none as it leaves.
        let unedited = |path, hash| {
            let due = open.thumbnail.shown_at.map(|at| at + UNEDITED_SETTLE);
            (!leaving).then_some((path, hash, due))
        };
        if let Some((hash, at)) = self
            .writer
            .saved_for(&open.sidecar.path, open.thumbnail.through)
        {
            // A held save, as a cancelled gesture leaves a photo never edited, of the bytes
            // it opened with or of no sidecar: still never edited.
            if open.thumbnail.unedited {
                return unedited(path, hash);
            }
            return Some((path, hash, Some(at + THUMBNAIL_SETTLE)));
        }
        if open.thumbnail.through.is_none() {
            let hash = open.thumbnail.hash.unwrap_or(library::UNALTERED);
            if open.thumbnail.unedited {
                return unedited(path, hash);
            }
            let due = open.thumbnail.saved_at.map(|at| at + THUMBNAIL_SETTLE);
            return Some((path, hash, due));
        }
        // A held save of a photo never edited not yet acknowledged, or failed: nothing, as
        // it leaves too.
        if open.thumbnail.unedited {
            return None;
        }
        let hash = open.thumbnail.hash?;
        // Handed over and not yet acknowledged: the writer's read barrier checks the bytes
        // before the GPU starts.
        (leaving && !self.writer.failed(&open.sidecar.path)).then_some((path, hash, None))
    }

    /// How long the engine thread may wait for commands before the live photo's thumbnail
    /// is due: until its saved edit has settled, or until a failure may be tried again;
    /// `None` where nothing is due until something else happens, a command, the writer's
    /// acknowledgement or a job's end.
    pub(in crate::session) fn thumbnail_wait(&self) -> Option<Duration> {
        let (path, hash, due) = self.thumbnail_saved(false)?;
        let state = &self.thumbnails.rendered;
        if state.done(&path, &done_with(self.open.as_ref()?, hash)) {
            return None;
        }
        let retry = (state.not_before.get(&path))
            .filter(|(tried, _)| *tried == hash)
            .map(|(_, at)| *at);
        // A job under way wakes nothing as it fails: the retry's time is a wake of its own.
        let at = match state.running.get(&path) {
            Some(running) if running.hash == hash && self.thumbnail_running(running.job) => retry?,
            _ => due?.max(retry.unwrap_or(Instant::now())),
        };
        Some(at.saturating_duration_since(Instant::now()))
    }

    fn thumbnail_running(&self, job: JobId) -> bool {
        matches!(
            self.jobs.control.state(job),
            Some(jobs::State::Queued | jobs::State::Running)
        )
    }

    /// Once per turn, or before the live photo leaves (`leaving`): makes its thumbnail
    /// where it is due. The writer's read barrier covers a departure's last gesture: no GPU
    /// work starts until that edit is on disk, and a failed write makes no thumbnail.
    pub(in crate::session) fn thumbnail_tick(&mut self, leaving: bool) {
        self.thumbnails.rendered.forget_ended(&self.jobs.control);
        let Some((path, hash, due)) = self.thumbnail_saved(leaving) else {
            // A photo never edited leaves with nothing started, and nothing to try again; a
            // still of it under way is hurried as it departs.
            if leaving && let Some(open) = &self.open {
                let path = open.sidecar.path.with_extension("");
                self.thumbnails.rendered.not_before.remove(&path);
            }
            return;
        };
        let state = &self.thumbnails.rendered;
        let done = (self.open.as_ref()).map(|open| done_with(open, hash));
        if done.is_some_and(|done| state.done(&path, &done)) {
            return;
        }
        if let Some(running) = state.running.get(&path) {
            if running.hash == hash && self.thumbnail_running(running.job) {
                return;
            }
            self.jobs.control.cancel(running.job);
        }
        if !leaving {
            let settled = due.is_some_and(|at| Instant::now() >= at);
            let waiting = (state.not_before.get(&path))
                .is_some_and(|(tried, at)| *tried == hash && Instant::now() < *at);
            if !settled || waiting {
                return;
            }
        }
        self.start_thumbnail(path, hash);
    }

    /// The most a still of `open` may make of its own: the budget, and where the GPU's
    /// free memory was measured, no more than the ceiling leaves beside the live pipelines
    /// as made, the detail's but the fitted image it reads in place, with its display pair
    /// the results it keeps parked and the last round's buffers it keeps (decision 117). Where the fitted pipeline is tiled, the still makes its own
    /// full-resolution raw stage, 2.5 GB on a 61 MP photo, which the ceiling keeps within
    /// the GPU's free memory beside them.
    pub(in crate::session) fn still_budget(&self, open: &Open) -> u64 {
        let Some(ceiling) = self.view.ceiling else {
            return self.limits.budget;
        };
        let fitted = open.viewport.pipeline.as_ref();
        let source = fitted.and_then(Pipeline::detail_source);
        let detail = open.viewport.detail.as_ref().map_or(0, |detail| {
            let display = 2 * detail.pipeline.output().desc().buffer_size();
            // The fitted image it reads in place, but not one an edit at Fit has moved the
            // fitted pipeline's away from, which the detail then holds alone.
            let shared = (source.as_ref())
                .filter(|(source, _)| detail.pipeline.reads(source))
                .map_or(0, |(source, _)| source.buffer().size());
            let kept = detail.results.parked_bytes() + detail.results.spare_bytes();
            detail.pipeline.bytes() - shared + display + kept
        });
        let held = fitted.map_or(0, Pipeline::bytes) + detail;
        ceiling.saturating_sub(held).min(self.limits.budget)
    }

    /// Whether `instances`, bound from `open`'s edit, render as a photo with no edit does:
    /// the defaults' operations, each at the defaults' parameters, Dynamic range on the
    /// Default tone mapper's method (decision 142).
    fn at_the_defaults(&self, open: &Open, instances: &[pipeline::Instance]) -> bool {
        let unedited = Edit::unedited(self.tone_mapper);
        let defaults = edit::instances_over(
            &unedited,
            self.operations,
            &self.tools,
            &open.image,
            &open.base,
        );
        instances.len() == defaults.instances.len()
            && (instances.iter().zip(&defaults.instances)).all(|(a, b)| {
                let base = a.operation.defaults(&open.image);
                let schema = a.operation.schema();
                a.operation.manifest().id == b.operation.manifest().id
                    && matches!(
                        (schema.resolve_over(&base, &a.params), schema.resolve_over(&base, &b.params)),
                        (Ok(actual), Ok(expected)) if actual == expected
                    )
            })
    }

    /// Whether `open`'s edit as its file holds it renders as a photo with no edit does: no
    /// sidecar, or one at the defaults.
    pub(in crate::session) fn renders_unedited(&self, open: &Open) -> bool {
        if open.thumbnail.hash.is_none() {
            return true;
        }
        let saved = open.saved_edit();
        let bound = edit::instances_over(
            &saved,
            self.operations,
            &self.tools,
            &open.image,
            &open.base,
        );
        bound.failed.is_empty() && self.at_the_defaults(open, &bound.instances)
    }

    /// The plan of the live photo's thumbnail, from its edit as its file holds it, the
    /// tools not applied at the file's end among it ([`Open::saved_edit`]).
    pub(in crate::session) fn thumbnail_plan(&self, open: &Open) -> Result<ThumbnailPlan, String> {
        let saved = open.saved_edit();
        let bound = edit::instances_over(
            &saved,
            self.operations,
            &self.tools,
            &open.image,
            &open.base,
        );
        if let Some((tool, error)) = bound.failed.first() {
            return Err(format!("tool {tool} left out: {error}"));
        }
        // An edit reading the raw's histogram renders none until it is counted, rather
        // than a thumbnail of another exposure that would be kept (decision 87).
        if open.image.raw_histogram.is_none()
            && crate::raw_histogram::read_by(&bound.instances, &open.image)
        {
            return Err("the raw's histogram is not counted yet".to_owned());
        }
        let unchanged = self.at_the_defaults(open, &bound.instances);
        let mut instances = bound.instances;
        // Thumbnails are sRGB, as their JPEG says, whatever the monitor and whatever output
        // profile the edit chose.
        if let Some(output) = instances
            .iter_mut()
            .find(|op| op.operation.manifest().id == "colorout")
        {
            let srgb = match output
                .operation
                .schema()
                .param("type")
                .map(|param| param.kind)
            {
                Some(apertrust_plugin::Kind::Choice { choices, .. }) => {
                    choices.iter().position(|choice| *choice == "srgb")
                }
                _ => None,
            };
            let srgb = srgb.ok_or("colorout has no sRGB profile")?;
            output
                .params
                .set("type", apertrust_plugin::Value::Choice(srgb as u32));
        }
        let pipe = Pipe::Viewport {
            width: 1024,
            height: 1024,
        };
        // Planned on the engine thread, so setup work that may take long is left to a job,
        // which the thumbnail waits for (decision 179).
        let image = ImageContext {
            defer_setup: true,
            ..open.image.clone()
        };
        pipeline::plan(&instances, &image, open.raw.sensor, pipe, &self.limits)
            .map(|plan| ThumbnailPlan {
                plan: Box::new(plan),
                unaltered: unchanged,
            })
            .map_err(|error| error.to_string())
    }

    /// Starts the live photo's thumbnail job for its saved edit of `hash`, unless the cache
    /// holds that render already or it cannot be made.
    #[expect(
        clippy::too_many_lines,
        reason = "starting one thumbnail job, step by step (decision 87)"
    )]
    fn start_thumbnail(&mut self, path: PathBuf, hash: [u8; 32]) {
        let Some(upkeep) = self.cache.clone() else {
            return;
        };
        // The raw's histogram where the saved edit reads it, as the photo leaves with no
        // values report too, and at each retry (decision 87).
        let mut failed = Vec::new();
        self.count_raw_histogram(&mut failed);
        for event in failed {
            tracing::warn!(target: "pipe", "thumbnail: {event:?}");
        }
        let photo = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let Some(open) = self.open.as_ref() else {
            return;
        };
        // Its slots: the fingerprint its open read and the copy its saved edit is of.
        let Some(fingerprint) = open.raw.fingerprint.clone() else {
            tracing::debug!(target: "pipe", "no thumbnail of {photo}: no fingerprint");
            self.thumbnails
                .rendered
                .finish(&path, done_with(open, hash));
            return;
        };
        let copy = saved_copy(open);
        let slot = |size| library::thumbnail_slot(&fingerprint, copy.as_deref(), size);
        let cache = upkeep.cache();
        let version = |size| (cache.version(THUMBNAILS, &slot(size)).ok()).flatten();
        // An edit reading the raw's histogram whose count failed tries again later, never
        // marked done; a count that succeeds plans it at once (decision 87).
        if open.image.raw_histogram.is_none() {
            let saved = edit::instances_over(
                &open.saved_edit(),
                self.operations,
                &self.tools,
                &open.image,
                &open.base,
            );
            if crate::raw_histogram::read_by(&saved.instances, &open.image) {
                tracing::debug!(target: "pipe", "thumbnail of {photo}: waits for the raw's histogram");
                let retry = Instant::now() + RETRY_AFTER;
                self.thumbnails
                    .rendered
                    .not_before
                    .insert(path, (hash, retry));
                return;
            }
        }
        let plan = self.thumbnail_plan(open);
        // What this saved edit made before, in this session or an earlier one: the render
        // at 1024; for a photo with no edit, a render made from the live photo at every
        // size, of the raw the open read, on the Default tone mapper's method (decision
        // 142). A render the rule made, one on another method, or the embedded picture, is
        // replaced.
        let method = self.tone_mapper.id();
        let opened = |version: &[u8]| {
            (open.raw.stamp.as_ref()).is_some_and(|stamp| {
                matches!(
                    library::unaltered_facts(version, stamp, method),
                    Some((_, Origin::Opened))
                )
            })
        };
        let made = match &plan {
            Ok(ThumbnailPlan {
                unaltered: false, ..
            }) => version(1024).is_some_and(|version| library::rendered_matches(&version, &hash)),
            Ok(ThumbnailPlan {
                unaltered: true, ..
            }) => (library::THUMBNAIL_SIZES.iter())
                .all(|&size| version(size).is_some_and(|version| opened(&version))),
            Err(_) => false,
        };
        if made {
            tracing::debug!(target: "perf", "thumbnail of {photo}: cached already");
            self.thumbnails
                .rendered
                .finish(&path, done_with(open, hash));
            return;
        }
        // A plan with setup work left out waits for its jobs, whose ends make it due again:
        // nothing inexact reaches the disk cache (decision 179).
        if let Ok(ThumbnailPlan { plan, .. }) = &plan
            && !plan.deferred.is_empty()
        {
            self.add_setup(&plan.deferred);
            tracing::debug!(target: "pipe", "thumbnail of {photo}: waits for its operations' setup");
            let retry = Instant::now() + RETRY_AFTER;
            self.thumbnails
                .rendered
                .not_before
                .insert(path, (hash, retry));
            return;
        }
        let (plan, unaltered) = match plan {
            Ok(ThumbnailPlan { plan, unaltered }) => (*plan, unaltered),
            Err(error) => {
                tracing::warn!(target: "pipe", "no thumbnail of {photo}: {error}");
                self.thumbnails
                    .rendered
                    .finish(&path, done_with(open, hash));
                return;
            }
        };
        // What darktable's rule reads of the raw, as the open read it, recorded with a
        // render of the photo with no edit: the embedded picture's size only where the open
        // read it.
        let facts = library::RawFacts {
            embedded: match open.raw.embedded {
                EmbeddedRead::Sized(size) => size,
                EmbeddedRead::Present | EmbeddedRead::Unread => None,
            },
            raw: (open.raw.sensor.width, open.raw.sensor.height),
            phase_one: open.raw.phase_one,
        };
        let stamp = open.raw.stamp;
        let done = done_with(open, hash);
        let budget = self.still_budget(open);
        let state = &mut self.thumbnails.rendered;
        let retry = Instant::now() + RETRY_AFTER;
        // None after a failed render: tried again later, never every turn.
        let Some(pipeline) = (self.open.as_mut()).and_then(|o| o.viewport.pipeline.as_mut()) else {
            state.not_before.insert(path, (hash, retry));
            return;
        };
        #[cfg(test)]
        {
            state.stills += 1;
        }
        let prepared = pollster::block_on(pipeline.still(&self.gpu, plan, budget));
        let still = match prepared {
            Ok(still) => Some(still),
            // Past what the ceiling leaves beside the live pipelines, which give memory back
            // as the detail goes or the photo leaves: tried again later, never marked done.
            Err(error @ StillError::PastBudget { .. }) if budget < self.limits.budget => {
                tracing::debug!(target: "pipe", "no thumbnail of {photo} yet: {error}");
                state.not_before.insert(path, (hash, retry));
                return;
            }
            Err(why @ (StillError::Refused(_) | StillError::PastBudget { .. })) => {
                tracing::warn!(target: "pipe", "no thumbnail of {photo}: {why}");
                // A photo with no edit gets its embedded picture in place of a render left
                // from before.
                if !unaltered {
                    state.finish(&path, done);
                    return;
                }
                None
            }
            Err(StillError::Compute(error)) => {
                tracing::warn!(target: "pipe", "cannot prepare thumbnail: {error}");
                state.not_before.insert(path, (hash, retry));
                return;
            }
        };
        let Some(open) = self.open.as_ref() else {
            return;
        };
        state.not_before.insert(path.clone(), (hash, retry));
        let generation = state.generations.entry(path.clone()).or_default().clone();
        let at = generation.fetch_add(1, Ordering::Relaxed) + 1;
        let canonical = library::edit_hash(
            open.xml(self.operations, &self.tools, &self.build)
                .as_bytes(),
        );
        // A person editing goes first.
        let still = still.map(|(mut still, sources)| {
            still.yield_to(Arc::clone(&self.thumbnails.last_change));
            (still, sources)
        });
        let (still, sources) = still.unzip();
        let render = Render {
            photo,
            path: path.clone(),
            fingerprint,
            copy,
            fingerprints: Arc::clone(&self.fingerprints),
            hash,
            canonical,
            snapshots: self.writer.read(vec![open.sidecar.path.clone()]),
            upkeep,
            asked: Arc::clone(&state.asked),
            done: Arc::clone(&state.done),
            outbox: self.jobs.outbox.clone(),
            generation,
            at,
            unaltered,
            facts,
            stamp,
            method,
            opened_on: done.2,
            load: Arc::clone(&self.load),
        };
        let description = format!("rendered thumbnail of {}", render.photo);
        let dedup = [path.as_os_str().as_encoded_bytes(), &hash].concat();
        let job = self.jobs.add(0, Queue::SystemForeground, |tasks| {
            jobs::Job::new("rendered-thumbnail", description, move |context| {
                render.run(context, &tasks, still);
                Ok(())
            })
            .dedup(dedup)
        });
        let sources = sources.unwrap_or_default();
        state.running.insert(path, Running { hash, job, sources });
    }
}

/// A thumbnail job's body: what it renders or reads, writes and tells.
struct Render {
    photo: String,
    path: PathBuf,
    /// The raw's fingerprint as the open read it, and the copy the saved edit is of, which
    /// every slot it writes is keyed by.
    fingerprint: String,
    copy: Option<String>,
    /// The session's memo, which tells whether the raw is still the one the open read.
    fingerprints: Arc<library::Fingerprints>,
    hash: [u8; 32],
    /// The hash of the edit as this build writes it, which a held write's bytes may differ
    /// from.
    canonical: [u8; 32],
    snapshots: mpsc::Receiver<Vec<Snapshot>>,
    upkeep: Upkeep,
    asked: Asked,
    done: Arc<Mutex<BTreeMap<PathBuf, Done>>>,
    outbox: Outbox,
    generation: Arc<AtomicU64>,
    at: u64,
    /// Whether the edit renders as a photo with no edit does: its render is versioned as
    /// [`library::UNALTERED`], made from the live photo ([`Origin::Opened`]).
    unaltered: bool,
    /// What darktable's rule reads of the raw, as the open read it, which that render
    /// records.
    facts: library::RawFacts,
    /// The raw's size and modified time as the open read them: its facts are recorded only
    /// for that raw, never for one replaced since.
    stamp: Option<library::RawStamp>,
    /// The id of the Default tone mapper's method, which a photo with no edit renders on and
    /// its render records.
    method: &'static str,
    /// The Default tone mapper the photo opened on, which its done record holds.
    opened_on: Method,
    /// How the raw is read, for its embedded picture where a photo with no edit's still was
    /// refused.
    load: Load,
}

impl Render {
    /// The slot it writes at `size`.
    fn slot(&self, size: u32) -> Vec<u8> {
        library::thumbnail_slot(&self.fingerprint, self.copy.as_deref(), size)
    }

    /// The raw's stamp where its file is still the one the open read: of the stamp the open
    /// read, and of the open's fingerprint through the memo; `None` for another raw, or one
    /// that cannot be read.
    fn opened_raw(&self) -> Option<library::RawStamp> {
        let now = library::raw_stamp(&self.path).filter(|now| Some(*now) == self.stamp)?;
        // The photo the person opened, read as its open read it (decision 53).
        let asked = library::RawState {
            stamp: Some(now),
            local: true,
        };
        let fingerprint = self.fingerprints.get(&self.path, &asked)?;
        (fingerprint == self.fingerprint).then_some(now)
    }

    /// Waits for the saved edit to be on disk, renders it with `still`, writes every size,
    /// and tells the sizes the client asked for. A photo with no edit whose still was
    /// refused, none given, gets the camera's embedded picture instead.
    fn run(self, context: &Context<'_>, tasks: &Tasks, still: Option<Still>) {
        let current = || !context.cancelled() && self.generation.load(Ordering::Relaxed) == self.at;
        let cancel = || !current();
        let Ok(mut snapshots) = context.wait(&self.snapshots) else {
            return;
        };
        // The edit's bytes, none for a photo never edited, which a render of its defaults
        // stands for.
        let actual = match snapshots.pop().map(|snapshot| snapshot.xml()) {
            Some(Ok(Some(xml))) => library::edit_hash(xml.as_bytes()),
            Some(Ok(None)) if self.hash == library::UNALTERED => library::UNALTERED,
            _ => return,
        };
        if !current() || (actual != self.hash && actual != self.canonical) {
            return;
        }
        let photo = &self.photo;
        // The still first, so a departed photo's hurried reads of the live pipe go first.
        let rendered = match still {
            Some(still) => {
                let started = Instant::now();
                let (size, pixels) = match tasks.run(context, still) {
                    Ok(picture) => picture,
                    Err(error) => {
                        if current() {
                            tracing::warn!(target: "pipe", "cannot render thumbnail: {error}");
                        }
                        return;
                    }
                };
                let ms = started.elapsed().as_secs_f64() * 1e3;
                tracing::debug!(target: "perf", "thumbnail of {photo} at 1024: rendered in {ms:.1} ms");
                Some(rgba(size, &pixels))
            }
            None => None,
        };
        // The raw as the open read it, by its stamp and fingerprint: a render of the photo
        // with no edit records its facts, none for a raw gone or replaced since the open, so
        // a later read looks at the raw again.
        let opened = self.opened_raw();
        // With no render, the camera's embedded picture, read once at the largest size;
        // none that cannot be read.
        let embedded = match &rendered {
            Some(_) => None,
            None => ((self.load)(&self.path).ok()).and_then(|file| file.preview(1024, false).0),
        };
        // The embedded picture is kept under the open raw's slots only where the raw was
        // that one before its read and after it: another raw's is never kept there.
        let embedded_stamp = opened.filter(|_| self.opened_raw() == opened);
        let version = match (self.unaltered, opened) {
            (true, Some(stamp)) => {
                library::unaltered_version(&self.facts, &stamp, Origin::Opened, self.method)
            }
            (true, None) => library::rendered_version(&library::UNALTERED),
            (false, _) => library::rendered_version(&actual),
        };
        let writing = Instant::now();
        let mut all_written = true;
        for size in library::THUMBNAIL_SIZES.into_iter().rev() {
            if !current() {
                return;
            }
            let upkeep = &self.upkeep;
            let image;
            all_written &= match (&rendered, &embedded) {
                (Some(render), _) => {
                    image = Some(average(render, size));
                    let key = ThumbnailKey {
                        slot: self.slot(size),
                        version: version.clone(),
                    };
                    let picture = image.as_ref().expect("a render");
                    super::write_if_current(upkeep, &key, picture, photo, &cancel)
                }
                (None, Some(embedded)) => {
                    image = Some(average(embedded, size));
                    let picture = image.as_ref().expect("an embedded picture");
                    match embedded_stamp {
                        Some(stamp) => {
                            let opened = Identity {
                                stamp,
                                fingerprint: self.fingerprint.clone(),
                                copy: self.copy.clone(),
                            };
                            let key = library::thumbnail_key(&opened, size);
                            super::replace_with_embedded(upkeep, &key, picture, photo, &cancel)
                        }
                        // Nothing of the open raw to keep: its file is another's now.
                        None => {
                            tracing::debug!(target: "pipe", "thumbnail of {photo}: the raw changed since the open, its embedded picture not kept");
                            true
                        }
                    }
                }
                (None, None) => {
                    image = None;
                    super::remove_rendered_if_current(upkeep, &self.slot(size), &cancel)
                }
            };
            super::publish_if_current(&cancel, || {
                let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(of) = asked.get(&self.path)
                    && of.sizes.contains(&size)
                {
                    let open = of.open;
                    let event = match of.alone {
                        true => LibraryEvent::PhotoThumbnail {
                            open,
                            path: self.path.clone(),
                            size,
                            image,
                        },
                        false => LibraryEvent::Thumbnail {
                            open,
                            photo: photo.clone(),
                            size,
                            image,
                        },
                    };
                    self.outbox.send(Event::Library(event));
                }
            });
        }
        let ms = writing.elapsed().as_secs_f64() * 1e3;
        tracing::debug!(target: "perf", "thumbnail of {photo}: JPEG writes in {ms:.1} ms");
        if all_written {
            let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
            if current() {
                done.insert(self.path, (self.hash, self.stamp, self.opened_on));
            }
        }
    }
}

/// The virtual copy the live photo's saved edit is of on the disk, as a grid read finds it
/// ([`library::thumbnail_copy`]): the first copy of its file as read, or, once the session
/// has written the file, the one [`crate::sidecar::log_xml`] writes, [`FIRST_COPY`] for a
/// file read with none; none for a photo never edited, nor for a file read with none and
/// only held since, which nothing has written.
fn saved_copy(open: &Open) -> Option<String> {
    let first = open.sidecar.file.copies.first().map(|copy| copy.id.clone());
    match open.sidecar.written {
        true => Some(first.unwrap_or_else(|| FIRST_COPY.to_owned())),
        false => first,
    }
}

/// The still's pixels as 8-bit sRGB, quantised as an export's JPEG is.
pub(in crate::session) fn rgba([width, height]: [u32; 2], pixels: &[[f32; 4]]) -> Thumbnail {
    let pixels = pixels
        .iter()
        .flat_map(|pixel| {
            [
                apertrust_export::quantise::eight_bit(pixel[0]),
                apertrust_export::quantise::eight_bit(pixel[1]),
                apertrust_export::quantise::eight_bit(pixel[2]),
                255,
            ]
        })
        .collect::<Vec<_>>();
    Thumbnail {
        width,
        height,
        pixels: pixels.into(),
    }
}

/// Box averaging of the 1024 render in encoded sRGB, including partial edge pixels.
pub(in crate::session) fn average(image: &Thumbnail, longest: u32) -> Thumbnail {
    let (width, height) = pipeline::fit((image.width, image.height), (longest, longest));
    if (width, height) == (image.width, image.height) {
        return image.clone();
    }
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (left, right) = (
                x as f64 * image.width as f64 / width as f64,
                (x + 1) as f64 * image.width as f64 / width as f64,
            );
            let (top, bottom) = (
                y as f64 * image.height as f64 / height as f64,
                (y + 1) as f64 * image.height as f64 / height as f64,
            );
            let mut sum = [0.0; 3];
            for sy in top.floor() as u32..(bottom.ceil() as u32).min(image.height) {
                for sx in left.floor() as u32..(right.ceil() as u32).min(image.width) {
                    let weight = (right.min((sx + 1) as f64) - left.max(sx as f64))
                        * (bottom.min((sy + 1) as f64) - top.max(sy as f64));
                    let at = ((sy * image.width + sx) * 4) as usize;
                    for (channel, sum) in sum.iter_mut().enumerate() {
                        *sum += image.pixels[at + channel] as f64 * weight;
                    }
                }
            }
            let area = (right - left) * (bottom - top);
            pixels.extend(sum.map(|value| (value / area).round() as u8));
            pixels.push(255);
        }
    }
    Thumbnail {
        width,
        height,
        pixels: pixels.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_slots_average_all_source_pixels_with_partial_edges() {
        let image = Thumbnail {
            width: 3,
            height: 1,
            pixels: vec![0, 0, 0, 255, 120, 120, 120, 255, 240, 240, 240, 255].into(),
        };
        let two = average(&image, 2);
        assert_eq!((two.width, two.height), (2, 1));
        assert_eq!(&*two.pixels, &[40, 40, 40, 255, 200, 200, 200, 255]);
        assert_eq!(&*average(&image, 1).pixels, &[120, 120, 120, 255]);
        assert_eq!(average(&image, 1024), image);
    }

    #[test]
    fn an_edit_reversal_invalidates_old_completion_and_retry_delay() {
        let mut state = State::default();
        let path = PathBuf::from("photo.ARW");
        let hash = [1; 32];
        let generation = Arc::new(AtomicU64::new(2));
        state
            .generations
            .insert(path.clone(), Arc::clone(&generation));
        state.finish(&path, (hash, None, Method::Agx));
        state
            .not_before
            .insert(path.clone(), (hash, Instant::now()));
        state.invalidate(&path);
        assert_eq!(generation.load(Ordering::Relaxed), 3);
        assert!(!state.done(&path, &(hash, None, Method::Agx)));
        assert!(!state.not_before.contains_key(&path));
    }
}
