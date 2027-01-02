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

//! An editing session on the engine thread (decision 17): one photo, its edit and the
//! viewport pipe (decision 12). A client sends [`Command`]s and reads [`Event`]s; it
//! never waits for the GPU, a decode or a file.
//!
//! Clients speak tools (decision 28): they set, reset and keep tool controls, and the
//! coordinates of lossless views as controls, and apply the options of preset rows
//! (decision 2), and the session turns the edit into operation parameters through the
//! tools' bindings ([`crate::edit::instances`]). Only parameters no tool owns yet, of
//! operations an unedited photo runs, are set at operation level. A tool whose binding
//! misbehaves is reported and left out of the render; the rest of the edit still renders.
//!
//! The thread takes every command that has arrived, applies them in order and renders
//! only the latest state, so a slider dragged faster than frames render costs one render
//! per frame. Each frame is copied into whichever of two display buffers was not
//! published last, then published: a client draws the latest frame it was sent, and the
//! queue the two threads share orders its drawing after the copy it names.
//!
//! The edit saves itself, beside the photo: after each completed change (a control's
//! `done`, a reset, a keep, a preset's option), and, for a change never completed, when
//! another photo opens and when the session ends, the commands still queued when the
//! client drops its handle included. A command that changes nothing writes nothing. A
//! writer thread of the session's own writes the edit, so a slow disk never delays a
//! frame, and reports each write as [`Event::Saved`] or a failure; a failed write leaves
//! the edit in memory, and the next completed change, or closing the photo, writes it
//! again. Each edit records the build that wrote it, which the client hands the session.
//!
//! A gesture, the run of `done: false` changes on one tool, can be cancelled, as a
//! slider popup's is ([`Command::CancelGesture`], decision 42): the session keeps the
//! edit and the held coordinates as they stood before its first change, puts both back,
//! leaving no history step, and writes nothing while the file holds that edit.
//!
//! Each completed change is a step of the edit's history for each tool it touched,
//! several sharing a batch, kept in memory for the photo open (decision 78,
//! [`crate::history`]), which [`Command::Undo`] and [`Command::Redo`] move through,
//! darktable's undo records first, a batch whole, and [`Command::GoTo`] moves the end of;
//! [`Command::Compress`], [`Command::Truncate`] and [`Command::DiscardHistory`] rewrite it,
//! each an undo record of its own; [`Command::Step`] makes several commands one change of
//! its source and note. The client is
//! told it as [`Event::History`]. What is saved is the log, in the sidecar's version 2, with
//! its end, so reopening the photo brings Undo and Redo back. Before each write the writer
//! compares the file's size and modified time with those the session last read or wrote:
//! where another program wrote it meanwhile, it writes nothing, and the session takes the
//! newer file in, laying its steps not yet saved on it, and writes that.
//!
//! A photo whose edit a newer Apertrust wrote, or part of whose history this build cannot
//! read, opens for viewing only (decisions 43 and 48, [`sidecar::ViewOnly`]): it renders
//! what this build reads, [`Photo::view_only`] says why and which build wrote the edit, no
//! control is reported available, every command that would change the edit is refused,
//! and its file is never written; but where it was for a [`sidecar::Problem`],
//! [`Command::DiscardHistory`] starts its log afresh from the edit as read, which ends it.
//!
//! Once a client asks for the scopes ([`Command::Scopes`], decision 19), each frame is
//! counted on the GPU ([`crate::scopes`]) right after its copy into the display buffer,
//! and its counts are read back through two staging buffers mapped without waiting: the
//! thread looks at the GPU between commands while a reading is on its way, and sends it
//! as [`Event::Scopes`] when it arrives. The totals, what clips, with every count; the
//! histogram and the waveform when asked. A scopes failure never costs a frame: it is
//! reported once, and the session goes on without them.
//!
//! While a colour picker is on ([`Command::PhotoMode`], decision 79; [`crate::picker`]),
//! the frame is measured under it in a submission of its own after the scopes' count, and
//! on the frame shown when its point or area moves, read back the same way and sent as
//! [`Event::Picker`] after the frame it measured. A tool's picker is measured at its
//! operation in the viewport pipe too, in the render's own encoder or, when its area moves
//! with no edit, by a sample-only render, and the session applies its readings through the
//! tool's pick. The pickers are view state, never in the edit; a failure turns them off
//! for the session, never the frame.
//!
//! The session runs background jobs on darktable's control (decision 57,
//! [`apertrust_base::jobs`]), one control per session: a command starts a job, whose
//! body runs on a worker and hands its GPU work to the engine thread ([`crate::jobs`]).
//! After the commands and the live frame, the thread steps one waiting task a turn, so a
//! change waits for one step at most. Jobs with a progress are reported as [`Event::Job`],
//! and [`Command::CancelJob`] cancels one that can be cancelled; one that failed and
//! offers it is tried again by [`Command::RetryJob`], which runs what the job left the
//! session (decision 72). Dropping the handle shuts the control down: cancellable jobs
//! stop, the rest finish, their GPU tasks still stepped until they do.
//!
//! Every thread of the session tells the client through one outbox (decision 59),
//! which wakes it once for each burst of events. Each event is a fact, the whole current
//! state of its topic, superseding the last of that topic, or a notice, something that
//! happened once ([`Event::topic`]); an event that answers commands names them by the
//! numbers [`Session::send`] gives them, a refused command as
//! [`SessionError::Refused`].
//!
//! The view, the zoom and its centre ([`Command::View`], decision 99; [`crate::view`]), is
//! view state, one per session, which every client shares and learns from [`Event::View`];
//! it is kept across photos, its centre clamped to each. Each frame says where it lies in
//! the photo ([`Frame::place`]). Zoomed past Fit the frame is the detail pipeline's, the
//! visible region with its margin at the zoom's scale, at most 1, with the fitted frame
//! beside it ([`Frame::overview`]): a change renders the detail first, a whole-image
//! round's tiles before it, and the fitted frame in a frame of its own after it, or both
//! in one frame, the fitted passes first, where the detail reads what they write; a pan
//! inside the margin renders nothing; at Fit and Small every frame is the whole photo at
//! Fit. Each pipeline's render is cut into submissions of bounded GPU time (decision 112).

mod auto_adjust;
mod batch;
mod cache;
mod cards;
mod computes;
mod drag_freeze;
mod drag_scale;
mod export;
mod fields;
mod folders;
mod handle;
mod history;
mod import;
mod memory;
mod moved;
mod notes;
pub(crate) mod open;
mod outbox;
mod photo_mode;
mod pickers;
mod protocol;
mod readouts;
mod render;
mod samples;
mod save;
mod scopes;
mod seams;
mod selection;
mod setup;
mod styles;
mod summary;
mod text_choices;
mod thumbnail;
mod tool_view;
mod update;
mod values;
mod view;
mod warp;
mod writer;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
#[cfg(test)]
use std::time::Duration;
use std::time::Instant;

pub use apertrust_base::cache::{CacheCommand, CacheEvent};
use apertrust_base::jobs::Control;
pub use apertrust_export::{ExportSettings, Places};
/// The library's commands and events and what they carry (decision 54, layer 4).
pub use apertrust_library::ops as library;
pub use apertrust_library::ops::{LibraryCommand, LibraryEvent};
/// The Metadata tool's summary of several photos (decision 110), as
/// [`Event::Summary`] carries it.
pub use apertrust_library::summary as facts;
use apertrust_plugin::{ImageContext, Operation, PhotoModeView, WarpInterpolator};
pub use apertrust_plugin::{PlaceStats, Value};
use apertrust_tools::processing::dynamic_range::Method;
use apertrust_tools::{Base, Controls, Moment, ProcessingTool};
pub use apertrust_tools::{
    ControlValue, LabelValue, Listed, ListedLabel, Mark, Range, Setting, ToolValues, ValueFormat,
    photo_modes,
};
use apertrust_tools::{check, messages};

#[cfg(test)]
use crate::compute::ComputeError;
use crate::compute::{GpuImage, POLL_INTERVAL};
use crate::detail::Results;
use crate::edit::{self, Edit, EditError, FellBack, Held, panic_message};
use crate::export_job::Numbering;
pub use crate::export_job::{Cause, ExportStatus, Failure, PhotoResult, Summary, Why};
pub use crate::export_preview::ExportPreview;
use crate::gpu::GpuContext;
pub use crate::history::{
    BatchId, Clock, ControlChange, History, HistoryStep, Move, Note, RatingChange, StepId,
    StepSource, ToolChange,
};
use crate::jobs::{self, Background, Message, Queue, Tasks};
pub use crate::jobs::{JobEvent, JobId};
use crate::names::Shot;
pub use crate::picker::{
    FrameReading, ModeReading, PhotoGesture, PhotoModeCommand, PhotoModeKind, PhotoModeOn,
    PhotoModeRef, PickKeys, PickerReading, PlaceReading, Region, Shown, Stats, StepSize,
    ToolReading,
};
use crate::pipeline;
use crate::pipeline::{Kernels, Limits, Pipeline};
pub use crate::scopes::{Graphs, Reading};
use crate::sidecar;
pub use crate::sidecar::{Entry, Parked, ViewOnly, tool_entry, tool_values};
pub use crate::view::{FramePlace, Placement, View, ViewScale};
pub use apertrust_library::Rating;
pub use apertrust_library::fields::FieldValue;
/// The raw's EXIF a `Photo` carries, as `apertrust-raw` reads it, for a client that reads no
/// raw (decision 110).
pub use apertrust_raw::Exif;
use batch::PhotoRoute;
pub use batch::{BatchAction, BatchEvent, Batched, MovedMethod, Skip};
use cache::Upkeep;
pub use cache::{CACHE_READ, CACHE_REMOVE, CacheOptions, size_in_unit};
pub(crate) use handle::{Inbox, Wake};
pub use handle::{LossSaved, Sender, Session, ViewOptions};
use history::{history_move, undo_or_redo};
pub use notes::tool_notes;
pub(crate) use open::Load;
use open::{Decodes, Stage};
pub(crate) use outbox::Outbox;
use protocol::on_edit;
pub use protocol::*;
#[doc(hidden)]
pub use seams::TestCommand;
use selection::Active;
pub use selection::{Selection, SelectionCommand};
pub use values::{for_tool, turned_by_exif};
use writer::Writer;
pub(crate) use writer::{Over, Reads};

/// The tools a command changes: one, by its id; `Some(None)` for every tool, as
/// `Reset` changes them; `None` for none, as a command off the edit, an operation's
/// parameter and `RetrySave`.
#[deny(
    clippy::wildcard_enum_match_arm,
    reason = "each command decided here by name (decision 119)"
)]
fn changed_tool(command: &Command) -> Option<Option<String>> {
    match command {
        Command::SetControl { tool, .. }
        | Command::SetControls { tool, .. }
        | Command::Compute { tool, .. }
        | Command::ResetControl { tool, .. }
        | Command::ResetTool { tool }
        | Command::SetTool { tool, .. }
        | Command::Enable { tool, .. }
        | Command::CancelGesture { tool }
        | Command::Keep { tool, .. }
        | Command::ApplyPreset { tool, .. } => Some(Some(tool.clone())),
        Command::Reset => Some(None),
        Command::Open(_)
        | Command::Close
        | Command::Resize { .. }
        | Command::View(_)
        | Command::FreeMemory
        | Command::Set { .. }
        | Command::Undo
        | Command::Redo
        | Command::Rate { .. }
        | Command::SetMetadata { .. }
        | Command::RenameCopy { .. }
        | Command::GoTo { .. }
        | Command::Compress { .. }
        | Command::Truncate { .. }
        | Command::DiscardHistory
        | Command::Step { .. }
        | Command::ApplyStyle { .. }
        | Command::ApplyEdit { .. }
        | Command::ClearStyle { .. }
        | Command::UndoBatch { .. }
        | Command::Hide { .. }
        | Command::ShowView(_)
        | Command::RetrySave
        | Command::Scopes(_)
        | Command::Readouts(_)
        | Command::WarpInterpolator(_)
        | Command::LowerSlowDrags(_)
        | Command::MoveGeometryDrags(_)
        | Command::ToneMapper(_)
        | Command::PhotoMode(_)
        | Command::AutoAdjust { .. }
        | Command::CancelJob { .. }
        | Command::RetryJob { .. }
        | Command::Export { .. }
        | Command::PreviewExport { .. }
        | Command::Summarise { .. }
        | Command::TextChoices { .. }
        | Command::DownloadUpdate { .. }
        | Command::Library(_)
        | Command::Selection(_)
        | Command::Cache(_)
        | Command::Test(_) => None,
    }
}

/// A photo decoded and uploaded: what an export's photo starts from.
pub(crate) struct Decoded {
    pub(crate) image: ImageContext,
    pub(crate) input: GpuImage,
    /// What an export's variables read of the raw beside its EXIF.
    pub(crate) shot: Shot,
}

/// The engine thread's state.
struct Engine {
    gpu: GpuContext,
    operations: &'static [&'static dyn Operation],
    /// The tools that hold, in order.
    tools: Vec<&'static dyn ProcessingTool>,
    /// The ids of the tools Apertrust has retired, whose values a saved edit loses
    /// without making the photo view-only: `apertrust_tools::RETIRED`.
    retired: &'static [&'static str],
    /// The batches on several photos (decision 109).
    batches: batch::State,
    /// The build every edit written records.
    build: String,
    limits: Limits,
    /// Where the budget and ceiling are read again before each plan, on Metal, what this
    /// process had allocated on the GPU outside the engine as they were first read
    /// (decision 117; [`ViewOptions::reread`]).
    reread: Option<u64>,
    load: Load,
    size: Option<(u32, u32)>,
    /// The view and its zoom (decision 99): one per session, kept across photos.
    view: view::State,
    /// What the live frame waits for of the operations' setup work, run as jobs (decision
    /// 179).
    setup: setup::Setup,
    /// The interpolator every warp samples with, `processing.warp_interpolator` (decision
    /// 123), which each photo's image context takes as it arrives, and an export's
    /// ([`Command::WarpInterpolator`]).
    warp_interpolator: WarpInterpolator,
    /// Whether the device's loss has been told, and its photo closed (decision 145).
    lost_told: bool,
    /// Set once the turn that tells the loss has saved the photo's edit and waited for its
    /// write: shared with the handle, for a client that ends without reading the events
    /// ([`Session::loss_saved`]).
    lost_saved: Arc<AtomicBool>,
    /// Whether a slow slider drag at Fit renders at a lower scale, `engine.lower_slow_drags`
    /// (decision 132), as the client last gave it ([`Command::LowerSlowDrags`]).
    lower_slow_drags: bool,
    /// Whether a geometry drag's steps place the last frame, `engine.move_geometry_drags`
    /// (decision 181), as the client last gave it ([`Command::MoveGeometryDrags`]).
    move_geometry_drags: bool,
    /// The frames the client was sent, which a geometry drag's steps place, and the reading
    /// of the drag's waiting steps while a frame renders (decision 181).
    moving: moved::Moving,
    /// Whether a slow slider drag may freeze a heavy operation's whole-image results,
    /// `engine.freeze_slow_drags` (decision 176), as the session started with it: it has
    /// no page in Settings, so no command changes it.
    freeze_slow_drags: bool,
    /// The method Dynamic range starts on in a photo with no edit, `engine.tone_mapper`
    /// (decision 142), as the client last gave it ([`Command::ToneMapper`]).
    tone_mapper: Method,
    /// The open under way, from its `Open` until its photo is live or it fails (decision
    /// 77), while every command on the edit is refused.
    opening: Option<Opening>,
    /// The session's one decode slot (decision 77).
    decodes: Arc<Decodes>,
    /// The kernels compiled for every photo so far, which the next photo's pipeline takes
    /// (decisions 37 and 77); the open photo's pipeline holds them while it lives.
    kernels: Kernels,
    open: Option<Open>,
    /// Whether a live frame shares the GPU with the export jobs, a photo open and the
    /// viewport's size given: beside one, a job's operations before the tiles take a step
    /// per pass, in row strips; with none, as in the CLI's session, one step.
    live_frame: Arc<AtomicBool>,
    /// The two display buffers and the one published last.
    display: Option<Display>,
    /// How many commands have been applied.
    applied: u64,
    writer: Writer,
    /// The scopes (decision 19): what they count of each frame, and their count.
    scopes: scopes::Scopes,
    /// The readouts asked for (decision 19), their counts and readings.
    readouts: readouts::Readouts,
    /// The colour pickers (decision 79): view state, never in the edit.
    pickers: pickers::Pickers,
    /// The photo mode on beyond the pickers', an Adjust one, and the one last told
    /// (decision 124).
    photo_modes: photo_mode::PhotoModes,
    /// The session's jobs and the GPU tasks they hand it (decision 57).
    jobs: Jobs,
    /// The disk cache the client handed the session, kept within its limit (decision 76).
    cache: Option<Upkeep>,
    /// The latest export preview's job, which the next one cancels.
    preview: Option<JobId>,
    /// The latest [`Command::Summarise`]'s job, which the next one cancels.
    summarising: Option<JobId>,
    /// The folder open, or the photos opened alone, and the jobs listing them (decisions 46
    /// and 54).
    folders: folders::State,
    /// The thumbnails' jobs and the live photo's rendered thumbnail (decisions 53 and 76).
    thumbnails: thumbnail::State,
    /// The photos' fingerprints read this session, which the thumbnails' slots are keyed by
    /// (decision 53), shared by the thumbnail jobs, the open's job and the live photo's
    /// renders.
    fingerprints: Arc<library::Fingerprints>,
    /// Import's source, its listing, the volumes and cards, and the import's preview
    /// (decision 85).
    import: import::Sources,
    /// The selection, of the folder open's photos, and the active photo (decision 37).
    selection: selection::State,
    /// The notices of the command being applied, a tool's fallback taken (decision 126),
    /// which its turn sends after that command's own events ([`Engine::fell_back`]).
    notices: Vec<Event>,
    /// The tests' seams: the holds their own commands set, the faults they inject and what
    /// they count.
    #[cfg(test)]
    seams: seams::Seams,
}

/// When a test makes a render raise a GPU error.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Poison {
    /// Every render.
    Always,
    /// A render with a colour picker's reduction in its submission.
    WithReduction,
    /// A render with a readout's count in its submission, the readouts' sample-only
    /// render's among them.
    WithCount,
}

/// The session's jobs (decision 57): its control, and the GPU tasks their bodies hand
/// the engine thread.
struct Jobs {
    /// Before the control, so that, dropped after a panic, the tasks go first and their
    /// bodies hear the engine stopped before the control's drop waits for them.
    background: Background,
    control: Control,
    /// The engine thread's inbox, which each job's [`Tasks`] hands its tasks to.
    inbox: mpsc::Sender<Inbox>,
    /// The client's outbox, for what a job's body reports itself, as an export's photos.
    outbox: Outbox,
    /// The number of the command whose job is being added, for its `Added`; 0 between.
    starting: Arc<AtomicU64>,
    /// The jobs shown, those with a progress, from their `Added` to their end, and
    /// whether each can be cancelled.
    shown: Arc<Mutex<BTreeMap<JobId, bool>>>,
    /// What the jobs that offer Try again left to run for it (decision 72).
    retries: Retries,
    /// Makes [`Jobs::finish`]'s stepping panic, for the test of what follows.
    #[cfg(test)]
    panic_in_finish: bool,
}

impl Jobs {
    /// Starts the control, its events going to the client through `outbox` as
    /// [`Event::Job`], and the tasks its jobs hand going into `inbox`.
    fn start(outbox: Outbox, inbox: mpsc::Sender<Inbox>) -> Jobs {
        let starting = Arc::new(AtomicU64::new(0));
        let shown: Arc<Mutex<BTreeMap<JobId, bool>>> = Arc::default();
        let observer = {
            let (starting, shown) = (Arc::clone(&starting), Arc::clone(&shown));
            let outbox = outbox.clone();
            // Under the control's lock, so quick: a map's entry and a channel's send.
            move |event: JobEvent| {
                let mut jobs = shown.lock().unwrap_or_else(PoisonError::into_inner);
                let command = match &event {
                    JobEvent::Added {
                        job, cancellable, ..
                    } => {
                        jobs.insert(*job, *cancellable);
                        // Added on the engine thread, inside `Jobs::add`.
                        Some(starting.load(Ordering::Relaxed)).filter(|&command| command != 0)
                    }
                    JobEvent::Ended { job, .. } => {
                        jobs.remove(job);
                        None
                    }
                    _ => None,
                };
                drop(jobs);
                outbox.send(Event::Job { event, command });
            }
        };
        Jobs {
            background: Background::default(),
            control: Control::start(observer),
            inbox,
            outbox,
            starting,
            shown,
            retries: Retries::default(),
            #[cfg(test)]
            panic_in_finish: false,
        }
    }

    /// Adds the job `job` makes with its way to the engine thread, to `queue`, for the
    /// command numbered `command`, which its `Added` names.
    fn add(&mut self, command: u64, queue: Queue, job: impl FnOnce(Tasks) -> jobs::Job) -> JobId {
        let job = job(Tasks::new(self.inbox.clone(), queue));
        self.starting.store(command, Ordering::Relaxed);
        let id = self.control.add(queue, job);
        self.starting.store(0, Ordering::Relaxed);
        id
    }

    /// [`Command::CancelJob`]: a job shown that can be cancelled is; one that cannot is
    /// refused; one not shown, ended or never with a progress, changes nothing.
    fn cancel(&self, job: JobId) -> Result<bool, SessionError> {
        // Looked up first: the control tells the observer, which takes the map.
        let cancellable = self
            .shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&job)
            .copied();
        match cancellable {
            Some(true) => Ok(self.control.cancel(job)),
            Some(false) => Err(SessionError::NotCancellable { job }),
            None => Ok(false),
        }
    }

    /// One step of one waiting GPU task, after the live frame.
    fn step(&mut self, gpu: &GpuContext) {
        self.background.step(gpu, &self.control);
    }

    /// Shuts the control down (difference J9): queued jobs discarded, cancellable ones
    /// cancelled, the rest finished, the tasks they hand meanwhile stepped until every
    /// worker has ended, so a body waiting for the engine thread never holds up the
    /// session's end. Should that stepping panic, the inbox and the tasks go at once, so
    /// their bodies hear the engine stopped and the workers end, and the panic goes on
    /// once they have.
    fn finish(&mut self, gpu: &GpuContext, inbox: mpsc::Receiver<Inbox>) {
        #[cfg(test)]
        let panics = self.panic_in_finish;
        let Jobs {
            background,
            control,
            ..
        } = self;
        let control = &*control;
        let panicked = std::thread::scope(|scope| {
            // `shutdown` joins the workers, so it waits on a thread of its own while this
            // one steps what they hand it.
            let stopping = std::thread::Builder::new()
                .name("jobs shutdown".to_owned())
                .spawn_scoped(scope, || control.shutdown())
                .expect("the jobs shutdown thread starts");
            let served = catch_unwind(AssertUnwindSafe(|| {
                while !stopping.is_finished() {
                    #[cfg(test)]
                    assert!(!panics, "the jobs' end panicked, as a test asked");
                    // The session sends nothing after its `Stop`; the tasks still come,
                    // and a worker's `Inbox::Evict` may too, which is dropped: no job is
                    // added once the session ends.
                    if let Ok(Inbox::Task(waiting)) = inbox.recv_timeout(POLL_INTERVAL) {
                        background.add(waiting);
                    }
                    for item in inbox.try_iter() {
                        if let Inbox::Task(waiting) = item {
                            background.add(waiting);
                        }
                    }
                    background.step(gpu, control);
                }
            }));
            // Before the scope waits for the shutdown, which waits for the workers.
            drop(inbox);
            served
                .err()
                .inspect(|_| *background = Background::default())
        });
        if let Some(panic) = panicked {
            std::panic::resume_unwind(panic);
        }
    }
}

/// How many retries the session keeps: the latest jobs' that offered Try again, for its
/// life (decision 72).
pub const RETRIES_KEPT: usize = 64;

/// What the session's jobs leave it to run for Try again (decision 72): each job that
/// offers [`jobs::Offer::Retry`] keeps, before its body returns, the command its retry
/// runs, with an export's photos' numbering, so the command is kept before its `Ended`
/// reaches a client. The latest [`RETRIES_KEPT`], for the session's life;
/// [`Command::RetryJob`] takes one, so each is used once.
#[derive(Clone, Default)]
pub(crate) struct Retries(Arc<Mutex<VecDeque<(JobId, Command, Numbering)>>>);

impl Retries {
    /// Keeps `command`, its photos numbered as `numbering` says, as what trying `job`
    /// again runs, the oldest kept dropped past [`RETRIES_KEPT`].
    pub(crate) fn keep(&self, job: JobId, command: Command, numbering: Numbering) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() == RETRIES_KEPT
            && let Some((old, ..)) = kept.pop_front()
        {
            tracing::debug!(target: "control", "dropped the retry of job {old}, past {RETRIES_KEPT}");
        }
        kept.push_back((job, command, numbering));
        tracing::debug!(target: "control", "kept the retry of job {job}");
    }

    /// What trying `job` again runs, taken: none where none is kept.
    fn take(&self, job: JobId) -> Option<(Command, Numbering)> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept.iter().position(|(own, ..)| *own == job)?;
        kept.remove(at)
            .map(|(_, command, numbering)| (command, numbering))
    }
}

/// The open under way (decision 77): its number, its job, which a newer open cancels,
/// and when it reached the session, which each stage's time counts from.
struct Opening {
    open: u64,
    path: PathBuf,
    job: JobId,
    started: Instant,
}

struct Open {
    /// The edit's file beside the photo, and what is still to write of it.
    sidecar: save::Sidecar,
    /// Its rendered thumbnail: the saved edit it is made of, and when it is due.
    thumbnail: thumbnail::rendered::Live,
    image: ImageContext,
    /// Every operation's defaults for the photo on `image`, built once a photo and again
    /// where its decode's context replaces the metadata's, which every tool's defaults
    /// read (decision 173).
    base: Base,
    /// The raw as its open read and decoded it.
    raw: open::Raw,
    /// Where the view is placed on it.
    placed: view::Placed,
    /// The live frame's pipelines.
    viewport: render::Viewport,
    edit: Edit,
    /// Set when a newer Apertrust wrote the edit, or part of its history cannot be read: no
    /// change applies, and nothing is ever written.
    view_only: Option<ViewOnly>,
    /// What `Opened` said of it, sent again should it turn view-only.
    photo: Photo,
    /// The tools whose code failed as the values were reported, each warned of once for
    /// the photo.
    failed: values::Failed,
    /// The notes the log has warned of for the photo, each once (decision 171).
    noted: notes::Logged,
    /// What its off tools' field lists are cut to, read as if each were on, kept by the
    /// tool's own values.
    off_lists: values::OffLists,
    /// The options each choice lists on the photo, by tool and control, computed once as
    /// it opened (decision 30).
    options: BTreeMap<(&'static str, &'static str), Vec<&'static str>>,
    /// What the photo shows of each control's row, by tool and control, computed once as
    /// it opened (decision 88): whether it shows and a value after its label.
    rows: BTreeMap<(&'static str, &'static str), edit::PhotoRow>,
    /// The coordinates of lossless views held through gestures (decision 2).
    held: Held,
    /// The gesture under way, which [`Command::CancelGesture`] puts back (decision 42).
    gesture: Option<Gesture>,
    /// The edit's history in memory, and its undo records (decision 78).
    history: history::PhotoHistory,
    /// Each tool's memory of the photo, as darktable's panel keeps one, which no edit
    /// stores (`ProcessingTool::remember`, decision 27): White balance's user-modified
    /// coefficients. Gone with the photo.
    memories: BTreeMap<&'static str, Controls>,
    /// The tools `Hide` hides from the live frame ([`Command::Hide`]):
    /// view state, never in the edit, gone with the photo.
    hidden: BTreeSet<&'static str>,
    /// The Adjust photo mode on's operation and view, which the live frame's plans alone
    /// are given ([`Open::live_image`], decision 124); none where none is on.
    photo_mode: Option<PhotoModeView>,
    /// The View on ([`Command::ShowView`], decision 107), which the live frame's plans
    /// alone are given ([`Open::live_image`]): view state, never in the edit, gone with
    /// the photo.
    view: Option<tool_view::ViewOn>,
    /// The raw's histogram's failure, and the stale frame it leaves (decision 87).
    histogram: render::Histogram,
}

/// A gesture under way (decision 42): the run of `SetControl { done: false }` on one
/// tool, and what its cancel puts back, the photo's edit as it stood before its first
/// change. The whole edit, so whatever a change writes beside its own control, follow
/// writes and clamps, and a switched tool's on or off (decision 32), comes back with it.
struct Gesture {
    tool: String,
    /// The source and note of its step: those of the change that began it (decision 78).
    source: StepSource,
    note: Option<Note>,
    edit: Edit,
    held: Held,
    /// Whether `edit` differs from the edit handed to the writer last, so that putting it
    /// back leaves something to write.
    unsaved: bool,
    /// The tools' memories before it (decision 27), which a move's remembering changed.
    memories: BTreeMap<&'static str, Controls>,
}

/// `memories`, the tools' memories while the edit is `edit` on `image`, its operations'
/// defaults `base`, after `moment`
/// ([`ProcessingTool::remember`]), every tool's, or `only`'s. A tool whose code panics keeps
/// the memory it had.
fn remember(
    memories: &mut BTreeMap<&'static str, Controls>,
    edit: &Edit,
    (image, base): (&ImageContext, &Base),
    tools: &[&dyn ProcessingTool],
    moment: Moment<'_>,
    only: Option<&str>,
) {
    for &tool in tools {
        let id = tool.definition().tool.id;
        if only.is_some_and(|only| only != id) {
            continue;
        }
        let memory = memories.get(id).cloned().unwrap_or_default();
        let remembered = catch_unwind(AssertUnwindSafe(|| {
            tool.remember(moment, &memory, &edit.every(tool, image, base), image)
        }));
        match remembered {
            Ok(next) if next.is_empty() => {
                memories.remove(id);
            }
            Ok(next) => {
                memories.insert(id, next);
            }
            Err(_) => {}
        }
    }
}

struct Display {
    buffers: [wgpu::Buffer; 2],
    /// The frames' width and height: a client draws a buffer with the size of the frame
    /// it was sent, so a buffer holds frames of one size only.
    size: (u32, u32),
    published: usize,
    /// The commands the published frame includes.
    through: u64,
    /// Where the frame published at Fit is in the photo, the fitted scale of the bounds
    /// it was rendered for: bounds of another scale give a frame of the same size, its
    /// plan the same, its place not. `None` until one is.
    place: Option<FramePlace>,
}

impl Display {
    /// `old` where it holds frames of `size`, else a new pair of `bytes` each, with
    /// whether it is new, holding no frame yet.
    fn for_frames(
        gpu: &GpuContext,
        old: Option<Display>,
        size: (u32, u32),
        bytes: u64,
    ) -> (Display, bool) {
        match old {
            Some(display) if display.size == size => (display, false),
            old => {
                drop(old);
                let buffer = |label| {
                    gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some(label),
                        size: bytes,
                        usage: wgpu::BufferUsages::STORAGE
                            | wgpu::BufferUsages::COPY_DST
                            | wgpu::BufferUsages::COPY_SRC,
                        mapped_at_creation: false,
                    })
                };
                let display = Display {
                    buffers: [buffer("display 0"), buffer("display 1")],
                    size,
                    published: 1,
                    through: 0,
                    place: None,
                };
                (display, true)
            }
        }
    }
}

/// The zoomed view's detail pipeline (decision 99; `docs/engine.md`, The zoomed view):
/// built on the first frame zoomed past Fit, kept while its photo is open, not rendered at
/// Fit, the first to go there where it would take the fitted pipeline past the budget, the
/// last round's buffers and the results it keeps parked before it, and dropped with the
/// photo.
struct Detail {
    /// Its plan's, `Pipe::Detail`, reading the fitted pipeline's demosaic image in place,
    /// or in a tiled viewport the raw stage's output it keeps.
    pipeline: Pipeline,
    /// The whole-image results it binds, held across its renders under keys with no
    /// region in them, and the kernels its pipelines compiled.
    results: Results,
    /// Its own pair of display buffers, sized to its region.
    display: Display,
    /// The output image's region it last rendered, at `scale`.
    region: [u32; 4],
    scale: f64,
    /// The margin `region` was grown with ([`view::detail_anticipate`]): a region of
    /// another is grown again (decision 99).
    anticipate: f64,
    /// Whether the frame published last is its.
    shown: bool,
    /// Why the frame published last stands in for its exact frame, its rounds due
    /// (decision 99); `None` where it does not.
    pending: Option<DetailPending>,
}

/// Why a zoomed detail's exact frame is pending (decision 99; `docs/engine.md`, The zoomed
/// view).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetailPending {
    /// A gesture's change left the detail as it was, the fitted frame standing in for it:
    /// the next batch that is not the gesture's changes alone renders it.
    Drag,
    /// An interim frame stands in for it, the fitted pipeline's results resampled: the
    /// engine thread's next turn with no command waiting renders it
    /// (`Engine::round_frame`).
    Interim,
}

impl Detail {
    /// The memory it takes of its own (decision 99): its plan's buffers but the fitted
    /// image it reads in place, with its display pair, the results it keeps parked and the
    /// last round's buffers it keeps.
    fn bytes(&self) -> u64 {
        crate::pipeline::detail_bytes(self.pipeline.plan())
            + self.results.parked_bytes()
            + self.results.spare_bytes()
    }
}

/// What an edit command did: whether the image may have changed, whether it completes a
/// change, which saves the edit, and whether it is a cancel, which the writer reports
/// saved, without writing, where the file holds the edit.
#[derive(Debug, Default)]
struct Effect {
    render: bool,
    save: bool,
    cancelled: bool,
    /// A `Step`'s: what those of its commands that changed the edit wrote, in order.
    wrote: Vec<crate::history::Wrote>,
}

/// What a turn's commands leave to its end ([`Engine::apply_batch`]): the open photo as the
/// turn began, which its facts are told against, and what the commands asked of the end.
#[derive(Debug)]
struct Turn {
    /// The open photo's rating as the turn began, which a `Rated` is told against.
    rating: Option<(PathBuf, Rating)>,
    /// What the open photo's `Metadata` told as the turn began.
    beside: Option<MetadataState>,
    /// Whether the values are reported: after every change asked for, failed or not, so a
    /// client's own value is replaced by the engine's either way.
    values: bool,
    /// Whether the image may have changed: the frame is rendered.
    render: bool,
    /// Whether a change completed: the edit is saved.
    save: bool,
    /// Whether a cancel put the edit back or left it as it was.
    cancelled: bool,
    /// Whether a command owed an answer, a tool picker's or a field's, has nothing to
    /// write.
    answer: bool,
    /// Whether the scopes now count a graph the published frame was not counted for.
    recount: bool,
    /// Whether the active colour picker's region changed, to be measured on the frame.
    resample: bool,
    /// The turn's last `View`, by its number: its refusal is told where the frame stays at
    /// Fit (decision 99).
    viewed: Option<u64>,
    /// Whether every command is a change of a gesture, as a drag sends them, `FreeMemory`,
    /// which leaves a gesture as it is, or a `View` of the view held, which moves nothing
    /// (decisions 16, 99 and 122).
    gesture_only: bool,
    /// Whether every command is `FreeMemory`, which renders nothing of its own (decision
    /// 122).
    free_only: bool,
    /// Whether the turn published a frame, which the colour picker measured as it did.
    published: bool,
}

impl Turn {
    /// A turn beginning on the open photo whose rating and `Metadata` are `rating` and
    /// `beside`.
    fn new(rating: Option<(PathBuf, Rating)>, beside: Option<MetadataState>) -> Self {
        Turn {
            rating,
            beside,
            values: false,
            render: false,
            save: false,
            cancelled: false,
            answer: false,
            recount: false,
            resample: false,
            viewed: None,
            gesture_only: true,
            free_only: true,
            published: false,
        }
    }

    /// What a command did to the open photo's edit, taken in.
    fn merge(&mut self, effect: Effect) {
        self.render |= effect.render;
        self.save |= effect.save;
        self.cancelled |= effect.cancelled;
    }

    /// What a picker's command did, taken in.
    fn merge_picker(&mut self, effect: &pickers::PickerEffect) {
        self.resample |= effect.moved;
        self.values |= effect.values;
        self.render |= effect.render;
        self.save |= effect.save;
        self.answer |= effect.answer;
    }

    /// A field's command on the active photo done: saved where it `changed` a field, else
    /// answered as written, so a client waiting for its write stops waiting.
    fn fields_set(&mut self, changed: bool) {
        match changed {
            true => self.save = true,
            false => self.answer = true,
        }
    }

    /// The active photo changed: what the turn's commands asked of the photo before it is
    /// dropped with it.
    fn photo_changed(&mut self) {
        (self.values, self.render, self.save, self.cancelled) = (false, false, false, false);
        self.answer = false;
        self.resample = false;
    }
}

impl Engine {
    /// The engine, planning within `view`'s budget, and an event for each tool it
    /// leaves out.
    fn new(
        gpu: GpuContext,
        operations: &'static [&'static dyn Operation],
        tools: &'static [&'static dyn ProcessingTool],
        build: String,
        view: ViewOptions,
        writer: Writer,
        jobs: Jobs,
    ) -> (Self, Vec<Event>) {
        let limits = Limits {
            budget: view.budget,
            ..Limits::of(&gpu)
        };
        let (tools, rejected) = check::accept(tools, operations);
        let rejected = rejected
            .into_iter()
            .map(|rejected| {
                tracing::error!(target: "pipe", "tool {} left out: {}", rejected.tool, rejected.error);
                Event::Failed(SessionError::Tool {
                    tool: rejected.tool,
                    source: rejected.error,
                })
            })
            .collect();
        let engine = Engine {
            lost_told: false,
            lost_saved: Arc::default(),
            gpu,
            operations,
            tools,
            retired: apertrust_tools::RETIRED,
            batches: batch::State::default(),
            build,
            limits,
            reread: view.reread,
            load: open::files(),
            size: None,
            view: view::State::new(view.anticipate_move, view.ceiling),
            setup: setup::Setup::default(),
            warp_interpolator: view.warp_interpolator,
            lower_slow_drags: view.lower_slow_drags,
            move_geometry_drags: view.move_geometry_drags,
            moving: moved::Moving::default(),
            freeze_slow_drags: view.freeze_slow_drags,
            tone_mapper: view.tone_mapper,
            opening: None,
            decodes: Arc::default(),
            kernels: Kernels::default(),
            open: None,
            live_frame: Arc::new(AtomicBool::new(false)),
            display: None,
            applied: 0,
            writer,
            pickers: Default::default(),
            photo_modes: Default::default(),
            scopes: scopes::Scopes::default(),
            readouts: readouts::Readouts::default(),
            jobs,
            cache: None,
            preview: None,
            summarising: None,
            folders: folders::State::default(),
            thumbnails: thumbnail::State::default(),
            fingerprints: Arc::default(),
            import: import::Sources::default(),
            selection: selection::State::default(),
            notices: Vec::new(),
            #[cfg(test)]
            seams: seams::Seams::default(),
        };
        (engine, rejected)
    }

    /// Raises the GPU error [`seams::Seams::poison`] asks for, a buffer usage WebGPU
    /// refuses, in a render that `reduced` at a colour picker's operation or not, and
    /// `counted` a readout or not.
    #[cfg(test)]
    fn poison(poison: Option<&Poison>, gpu: &GpuContext, reduced: bool, counted: bool) {
        let raise = match poison {
            Some(Poison::Always) => true,
            Some(Poison::WithReduction) => reduced,
            Some(Poison::WithCount) => counted,
            None => false,
        };
        if raise {
            let _ = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("poison"),
                size: 4,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE,
                mapped_at_creation: false,
            });
        }
    }

    /// The budget and ceiling read from the GPU again, where they are before each plan, on
    /// Metal, whose GPU shares the computer's memory with every other program (decision
    /// 117; [`crate::memory::reread`]); kept as they are where the reading fails.
    fn reread_memory(&mut self) {
        let Some(outside) = self.reread else {
            return;
        };
        if let Some(memory) = crate::memory::reread(&self.gpu, outside) {
            self.take_memory(memory);
        }
    }

    /// `memory`, read again, in use where its budget moved past the dead band from the
    /// budget in use, its ceiling with it; else both kept, so no plan flips at its
    /// threshold as the memory available drifts ([`crate::memory::DEAD_BAND`]).
    fn take_memory(&mut self, memory: crate::memory::Memory) {
        if crate::memory::moved(self.limits.budget, memory.budget) {
            self.limits.budget = memory.budget;
            self.view.ceiling = memory.ceiling;
        }
    }

    /// One turn of the engine thread, a batch of commands or none, as after a timer's
    /// wake: the batch, what an open's job read, a newer sidecar, the scopes' and the
    /// pickers' readings, the thumbnail due, and the frame again where the raw's histogram
    /// was counted outside a batch since a failure (decision 87). An interim's exact frame
    /// gives way where `waiting` says a command waits (decision 99).
    fn turn(
        &mut self,
        batch: Vec<(Instant, Command)>,
        staged: Option<Box<Stage>>,
        waiting: &mut dyn FnMut() -> bool,
    ) -> Vec<Event> {
        // Before any plan of the turn's, as other programs take or free memory.
        self.reread_memory();
        // The fitted frame owed before the turn (decision 99).
        let pending = self.view.overview_behind;
        // Memory freed last, after every frame the turn owes (decision 122).
        let freeing = (batch.iter()).any(|(_, command)| *command == Command::FreeMemory);
        // What the writer has classified for the selection since.
        self.take_classified(false);
        let mut events = if batch.is_empty() {
            Vec::new()
        } else {
            self.apply(batch)
        };
        if let Some(stage) = staged {
            events.extend(self.stage(*stage));
        }
        // A newer sidecar the writer found, taken in.
        events.extend(self.newer_file(false));
        // The photos of batches on several photos their jobs handed over, and the next
        // batch job where one ended.
        events.extend(self.take_routes());
        events.extend(self.start_batches());
        // What arrived meanwhile, during the batch's render included.
        events.extend(self.scopes());
        events.extend(self.readout_readings());
        // A scroll on the photo waiting for its place's reading, applied as it arrives.
        events.extend(self.scroll_read());
        events.extend(self.picked());
        // An auto adjust's compute whose readings are in, and the tools after it.
        self.auto_adjust_computed(&mut events);
        self.thumbnail_tick(false);
        // A histogram counted after a failure, by a batch, a newer sidecar or the tick: the
        // values and the frame again, last in the turn, so that only a frame of its own
        // published proves the frame shown applies it, whatever the turn rendered before.
        if self.stale() {
            let refreshed = self.guarded(|engine| engine.stale_frame());
            self.settle_stale_frame(&refreshed);
            events.extend(refreshed);
        }
        // The live frame planned again where a setup job ended and the frame shown waits
        // for one (decision 179), in a turn that published no frame: one it published was
        // planned with what the job kept.
        let published = events.iter().any(|e| matches!(e, Event::Frame(_)));
        if self.setup_due() && !published {
            let exact = self.guarded(|engine| engine.setup_frame());
            events.extend(exact);
        }
        self.setup.ended = false;
        // The fitted frame a detail frame went out without, in a turn that rendered nothing
        // else: the detail's frame is with the client by then (decision 99). Before memory
        // is freed, in the same turn, so the frame shown is the edit's.
        let published = events.iter().any(|e| matches!(e, Event::Frame(_)));
        if published {
            self.view.overview_retry = None;
        } else if self.view.overview_behind.is_none() && self.open.is_some() {
            // A render of the batch's that failed owes the fitted frame still.
            self.view.overview_behind = pending;
        }
        let due = (self.view.overview_retry).is_none_or(|(_, at)| Instant::now() >= at);
        if let Some(since) = self.view.overview_behind
            && (freeing || !published && due)
        {
            let followed = self.guarded(|engine| engine.overview_frame());
            self.settle_overview(since, &followed);
            events.extend(followed);
        }
        // The exact frame an interim frame stood in for, in a turn that rendered nothing
        // else, so the interim is with the client by then (decision 99), giving way to a
        // command waiting; before memory is freed, in the same turn, so the frame shown is
        // exact, then never giving way.
        let published = events.iter().any(|e| matches!(e, Event::Frame(_)));
        if self.view.round_behind.is_some() && (freeing || !published) {
            let mut never = || false;
            let waiting: &mut dyn FnMut() -> bool = if freeing { &mut never } else { waiting };
            let exact = self.guarded(|engine| engine.round_frame(waiting));
            events.extend(exact);
        }
        if freeing {
            self.free_memory();
        }
        // A picker a reading, a render or a failure turned off since its command.
        self.tell_photo_mode(&mut events);
        // The selection, last, as the turn's commands, open and listing left it.
        if let Some(selection) = self.selection_event(&events) {
            events.push(selection);
        }
        events
    }

    /// Applies a batch of commands, then renders once if any of them changed the image.
    fn apply(&mut self, batch: Vec<(Instant, Command)>) -> Vec<Event> {
        self.guarded(|engine| engine.apply_batch(batch))
    }

    /// Takes in what an open's job read (decision 77), rendering the photo's first live
    /// frame once its mosaic is uploaded.
    fn stage(&mut self, stage: Stage) -> Vec<Event> {
        self.guarded(|engine| engine.take_stage(stage))
    }

    /// Runs `work`, the GPU's errors on this thread becoming events rather than the
    /// panics wgpu makes of them.
    fn guarded(&mut self, work: impl FnOnce(&mut Self) -> Vec<Event>) -> Vec<Event> {
        let (mut events, error) = self.caught(work);
        if let Some(error) = error {
            // A frame rendered under the error is not shown, nor counted; the next render
            // starts over.
            events.retain(|event| !matches!(event, Event::Frame(_)));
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
            events.push(Event::Failed(SessionError::Gpu(error)));
        }
        // The photo is shown from its first frame published.
        if events.iter().any(|event| matches!(event, Event::Frame(_)))
            && let Some(open) = &mut self.open
            && open.thumbnail.shown_at.is_none()
        {
            open.thumbnail.shown_at = Some(Instant::now());
        }
        events
    }

    /// Runs `work` inside error scopes of its own, and returns what it returned and the
    /// first GPU error it caused, rather than the panic wgpu makes of one.
    fn caught<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> (T, Option<String>) {
        let memory = self
            .gpu
            .device
            .push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self
            .gpu
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let result = work(self);
        let errors = [validation.pop(), memory.pop()].map(pollster::block_on);
        let error = errors.into_iter().flatten().next();
        (result, error.map(|error| error.to_string()))
    }

    /// Drops the photo and everything rendered from it, unsaved, with the readings of its
    /// frames still on their way, and cancels the open under way, whose events from then
    /// on are dropped. The kernels its pipeline compiled are kept for the next photo.
    fn close(&mut self) {
        // A turn since the view was last placed goes with the view to the next photo.
        self.follow_turn();
        // What was handed over of the photo is written, after a panic too, before the writer
        // forgets its file; a batch's writes of other photos go on meanwhile.
        if let Some(open) = &self.open {
            self.writer.flush(Some(&open.sidecar.path));
        }
        // The selection reads the photo as its sidecar now holds it.
        self.settle_closed();
        if let Some(opening) = self.opening.take() {
            self.jobs.control.cancel(opening.job);
        }
        self.writer.watch(None);
        // A still of it asleep, yielding to the editing now over, wakes to hurry.
        if let Some(open) = &self.open
            && let Some(job) =
                (self.thumbnails.rendered).depart(&open.sidecar.path.with_extension(""))
        {
            self.jobs.background.wake_job(job);
        }
        if let Some(pipeline) = self.open.take().and_then(|open| open.viewport.pipeline) {
            self.kernels = pipeline.into_kernels();
        }
        self.tell_live_frame();
        self.display = None;
        if let Some(meter) = &mut self.scopes.meter {
            meter.discard();
        }
        self.pickers.clear();
        self.readouts.forget();
    }

    /// After a turn that panicked: whatever it was doing may be half done, so the session
    /// starts again empty, without saving what may be half an edit, the colour picker off,
    /// and says so, with the view the session holds, which the turn may have told in
    /// events now lost, and the selection as the photo's close left it. The turn's commands
    /// it never reached count as applied, up to the first `taken`, so a later fact's
    /// `through` includes every command the client sent before.
    fn recover(&mut self, panic: &(dyn std::any::Any + Send), taken: u64) -> Vec<Event> {
        self.applied = self.applied.max(taken);
        let picking = self.pickers.on();
        // Its edit is dropped unsaved: the selection reads its sidecar as listed.
        self.close();
        let message = panic_message(panic);
        self.start_again(SessionError::Panicked(message), picking)
    }

    /// A turn whose device is lost (`reason`; decision 145): nothing more computes or
    /// draws, so the first such turn saves the photo's edit, which no GPU holds, closes
    /// the photo and tells it once, and every command of the turns after is refused with
    /// it. `taken` counts the turn's commands as applied, after the save.
    fn device_lost(&mut self, reason: &str, commands: usize, taken: u64) -> Vec<Event> {
        let refused: Vec<Event> = (taken - commands as u64 + 1..=taken)
            .map(|command| {
                Event::Failed(SessionError::Refused {
                    command,
                    error: Box::new(SessionError::DeviceLost(reason.to_owned())),
                })
            })
            .collect();
        let mut events = Vec::new();
        if !std::mem::replace(&mut self.lost_told, true) {
            let picking = self.pickers.on();
            // What the edit holds is written, though the photo can no longer be drawn. The
            // write answers the commands before the turn's, never the ones it refuses.
            events = self.save_unsaved();
            self.applied = self.applied.max(taken);
            self.close();
            // A fitted frame owed to a detail one is owed to no photo now: its wait would
            // never end, the loop finding it due at every turn.
            self.view.overview_behind = None;
            self.view.overview_retry = None;
            self.view.round_behind = None;
            events.extend(self.start_again(SessionError::DeviceLost(reason.to_owned()), picking));
            // The close has waited for the edit's write: a client ending without the events
            // may go now.
            self.lost_saved.store(true, Ordering::Release);
        }
        self.applied = self.applied.max(taken);
        events.extend(refused);
        // The photos a batch's job hands over meanwhile, which no live photo takes now: handed
        // to the writer, so the job goes on to its end.
        events.extend(self.take_routes());
        events.extend(self.start_batches());
        events
    }

    /// Whether the device is lost and the session has not yet said so: its next turn is
    /// the one that does, though no command is waiting for it.
    fn loss_untold(&self) -> bool {
        self.gpu.lost().is_some() && !self.lost_told
    }

    /// The session empty again after `failure` ended the photo: the failure told, the
    /// colour picker off, the view the session holds, which the turn may have told in
    /// events now lost, and the selection as the photo's close left it.
    fn start_again(&mut self, failure: SessionError, picking: bool) -> Vec<Event> {
        let through = self.applied;
        let mut events = vec![Event::Failed(failure)];
        if picking {
            events.push(Event::Picker {
                through,
                reading: None,
            });
        }
        // Told again, with no photo, so the next photo's placement is told too.
        self.view.told = (self.view.zoom, None);
        self.view.told_opening = false;
        events.push(Event::View(ViewState {
            through,
            view: self.view.zoom,
            placement: None,
        }));
        // The photo mode on told again, the picker's off, since the turn's own telling
        // went with its events.
        self.photo_mode_told_again(&mut events);
        events.extend(self.selection_event(&events));
        events
    }

    /// Tells the export jobs whether a live frame now shares the GPU with them
    /// ([`Self::live_frame`]), after the photo or the viewport's size changes: a photo open
    /// or opening, and the viewport's size given.
    fn tell_live_frame(&self) {
        let photo = self.open.is_some() || self.opening.is_some();
        self.live_frame
            .store(photo && self.size.is_some(), Ordering::Relaxed);
    }

    /// A worker's ask for the cache's eviction ([`Inbox::Evict`]): one added, unless one is
    /// queued or running already.
    fn evict_cache(&self) {
        if let Some(cache) = &self.cache {
            cache.evict(&self.jobs.control);
        }
    }

    /// Saves what the photo's edit still needs, then drops the photo; what its last save
    /// found, a newer sidecar it cannot write over, is told in what this returns.
    fn close_saving(&mut self) -> Vec<Event> {
        let events = self.save_unsaved();
        // The detail goes before the still of a photo leaving zoomed makes its buffers: it
        // reads nothing of it, and the detail's rounds hold most of the budget.
        if let Some(open) = &mut self.open {
            open.viewport.detail = None;
        }
        self.thumbnail_tick(true);
        self.close();
        events
    }

    /// The session's end: saves a change never completed, carries out the batches on
    /// several photos still to end ([`Self::carry_out_batches`]), then ends the jobs,
    /// stepping the GPU tasks that still come through `inbox` until they have ended, and
    /// waits for the writer. A panic saving the edit still ends the jobs first, `inbox`
    /// going before the control waits for its workers, and goes on once they have.
    fn finish(mut self, inbox: mpsc::Receiver<Inbox>) {
        let saved = catch_unwind(AssertUnwindSafe(|| {
            // A take-back of fields still queued reaches the open photo before it is saved.
            let _ = self.catch_up_field_moves(&mut Vec::new());
            self.save_unsaved();
            self.thumbnails.rendered.cancel_all(&self.jobs.control);
            self.close();
            // The batches still to end, every photo written; the moves' photos handed
            // over and not routed dropped (decision 109).
            self.carry_out_batches(&inbox);
            // Every write handed over, every photo's, before the jobs end.
            self.writer.flush(None);
        }));
        // After a panic above, the photos handed over and not routed are dropped too, so
        // their workers hear the engine stopped and the jobs' end waits for none.
        self.batches.routes.clear();
        // The tree's walk is cancelled first: the shutdown would too, but a walk is never
        // what the session waits for.
        if let Some(walk) = self.folders.walk.take() {
            self.jobs.control.cancel(walk);
        }
        self.jobs.finish(&self.gpu, inbox);
        if let Err(panic) = saved {
            std::panic::resume_unwind(panic);
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one turn of the engine: an arm per command on its `Turn`, the classifier kept whole, then the turn's end"
    )]
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each command decided here by name (decision 119)"
    )]
    fn apply_batch(&mut self, batch: Vec<(Instant, Command)>) -> Vec<Event> {
        let Some(&(since, _)) = batch.first() else {
            return Vec::new();
        };
        let began = Instant::now();
        let mut events = Vec::new();
        let mut turn = Turn::new(self.open_rating(), self.open_beside());
        // The frame the turn before made is with the client now (decision 181).
        self.moving.turn_begins();
        // Whether the batch is a geometry drag's step, which the turn places the last frame
        // for before it renders (decision 181).
        let mut step = moved::BatchStep::default();
        for (at, command) in batch {
            self.applied += 1;
            // A compute is the `SetControls` of what it works out from here on, so the
            // history and every classifier see that change (decision 107).
            let command = match self.computed(command, turn.values) {
                Ok(command) => command,
                Err(error) => {
                    events.push(Event::Failed(SessionError::Refused {
                        command: self.applied,
                        error: Box::new(error),
                    }));
                    continue;
                }
            };
            let freeing = command == Command::FreeMemory;
            // A `View` of the view held moves nothing: a drag's step it comes in stays one; nor
            // does a test's own command, which acts on nothing a client sees.
            let repeated = self.view.repeats(&command);
            let testing = matches!(command, Command::Test(_));
            turn.gesture_only &=
                freeing || repeated || testing || history::gesture_of(&command).is_some();
            // The gesture under way before it, and the Adjust photo mode on, by their tools.
            let under_way = (self.open.as_ref())
                .and_then(|open| open.gesture.as_ref())
                .map(|gesture| gesture.tool.as_str());
            let mode = self.adjust_now().map(|on| on.id);
            let still = freeing || repeated || testing;
            step.take(&command, under_way, mode, still, at);
            turn.free_only &= freeing;
            turn.values |= on_edit(&command);
            // The tools a command changes, a `Step`'s each of its commands': a tool's
            // colour picker on turns off as its tool changes.
            #[expect(
                clippy::wildcard_enum_match_arm,
                reason = "every other command's tool is changed_tool's, which names each"
            )]
            let changes: Vec<_> = match &command {
                Command::Step { commands, .. } => {
                    commands.iter().filter_map(changed_tool).collect()
                }
                Command::ClearStyle { name, file } => self.style_tools(name, file),
                command => changed_tool(command).into_iter().collect(),
            };
            // A tool's picker on, and its tool's state, before a move through the history,
            // a rewrite of it or a style or copied edit applied: one that changes the tool
            // turns its picker off, one that leaves it, or skips the photo, does not.
            let applies = matches!(
                command,
                Command::ApplyStyle { .. } | Command::ApplyEdit { .. }
            );
            let moved_from = (history_move(&command).is_some() || applies)
                .then(|| self.picker_tool_state())
                .flatten();
            let result = match command {
                Command::Open(path) => {
                    // Its number, which its `Opened` or its failure carries.
                    let active = self.active().map(Path::to_owned);
                    self.leave_photo(&mut turn, &mut events);
                    // Selected alone, unless it is selected already.
                    self.selection.opening(&path, active.as_deref());
                    events.extend(self.open(path, self.applied, at));
                    Ok(())
                }
                // Its edit is saved and the photo dropped: nothing more is said of it but
                // its picker turning off and a rating the turn changed.
                Command::Close => {
                    self.leave_photo(&mut turn, &mut events);
                    events.extend(self.close_saving());
                    Ok(())
                }
                Command::Resize { width, height } => {
                    turn.render |= self.size != Some((width, height));
                    self.size = Some((width, height));
                    self.tell_live_frame();
                    Ok(())
                }
                // The view, the last of the batch's winning; told after the batch's values,
                // and rendered after the loop where it moves the frame (decision 99). Its
                // centre is in the photo's coordinates as the edit shows it now, a turn
                // earlier in the batch taken in first.
                Command::View(view) => {
                    self.follow_turn();
                    self.view.zoom = view.normalized();
                    turn.viewed = Some(self.applied);
                    self.view.asked = Some(self.applied);
                    Ok(())
                }
                // Freed at the turn's end, after its frames (`Engine::turn`).
                Command::FreeMemory => Ok(()),
                Command::Readouts(asked) => self.ask_readouts(asked),
                Command::Scopes(graphs) => {
                    turn.recount |= match (graphs, self.scopes.graphs) {
                        (Some(asked), Some(counted)) => asked.adds_to(counted),
                        (asked, _) => asked.is_some(),
                    };
                    self.scopes.graphs = graphs;
                    Ok(())
                }
                // A setting: the frame renders again where it changed.
                Command::WarpInterpolator(choice) => {
                    turn.render |= self.set_warp_interpolator(choice);
                    Ok(())
                }
                // A setting: the next drag takes it, nothing renders.
                Command::LowerSlowDrags(on) => {
                    self.set_lower_slow_drags(on);
                    Ok(())
                }
                Command::MoveGeometryDrags(on) => {
                    self.set_move_geometry_drags(on);
                    Ok(())
                }
                // A setting: the next photo with no edit takes it, nothing renders.
                Command::ToneMapper(method) => {
                    self.tone_mapper = method;
                    Ok(())
                }
                // View state: its values say so, and the frame shows it.
                Command::Hide { tool, hidden } => self.hide(&tool, hidden).map(|changed| {
                    turn.values |= changed;
                    turn.render |= changed;
                }),
                Command::ShowView(view) => self.show_view(view).map(|changed| {
                    turn.values |= changed;
                    turn.render |= changed;
                }),
                // A gesture writes the edit through its tool, as a change on it: an earlier
                // batch still to reach the active photo applied to it first, and the values
                // reported, failed or not.
                Command::PhotoMode(PhotoModeCommand::Gesture { gesture, done }) => {
                    turn.values = true;
                    let caught = self.catch_up(None, &mut events);
                    turn.merge(caught);
                    let applied = self.photo_mode_gesture(gesture, done, at);
                    applied.map(|effect| turn.merge(effect))
                }
                Command::PhotoMode(command) => {
                    self.photo_mode(command, &mut events).map(|effect| {
                        turn.merge_picker(&effect);
                        // What a picker wrote, saved: a step of source Auto, as the log the
                        // writer is handed holds only steps.
                        if effect.save {
                            self.step(StepSource::Auto, None);
                        }
                    })
                }
                // Each tool's auto adjust, its steps made as its last pick is handled.
                Command::AutoAdjust { tools } => self
                    .auto_adjust(tools, &mut events)
                    .map(|effect| turn.merge_picker(&effect)),
                Command::CancelJob { job } => self.cancel_job(job),
                Command::RetryJob { job } => self.retry(job),
                Command::Export {
                    photos,
                    settings,
                    places,
                } => {
                    self.export(photos, settings, places, None);
                    Ok(())
                }
                // A batch on several photos taken back from any photo (decision 109).
                Command::UndoBatch { batch } => {
                    let undone = self.undo_batch(batch, &mut events);
                    undone.map(|effect| turn.merge(effect))
                }
                // A style, or a copied edit, on several photos (decision 109): an earlier
                // batch still to reach the active photo applied to it first.
                Command::ApplyStyle {
                    name,
                    file,
                    mode,
                    tools,
                    photos,
                } if !photos.is_empty() => {
                    let style = (styles::Applied::Style { name, file, mode }, tools);
                    let applied = self.style_batch(style, photos, &mut events);
                    applied.map(|effect| turn.merge(effect))
                }
                Command::ApplyEdit {
                    from,
                    tools,
                    photos,
                } if !photos.is_empty() => {
                    let edit = (styles::Applied::Copied { from }, tools);
                    let applied = self.style_batch(edit, photos, &mut events);
                    applied.map(|effect| turn.merge(effect))
                }
                Command::PreviewExport {
                    photos,
                    settings,
                    places,
                } => {
                    self.preview_export(photos, settings, places);
                    Ok(())
                }
                Command::Summarise { photos } => {
                    self.summarise(self.applied, photos);
                    Ok(())
                }
                Command::TextChoices {
                    tool,
                    control,
                    typed,
                } => (self.text_choices(&tool, &control, typed.as_deref()))
                    .map(|event| events.push(event)),
                Command::DownloadUpdate {
                    url,
                    size,
                    sha256,
                    destination,
                } => {
                    self.download_update(url, size, sha256, destination);
                    Ok(())
                }
                Command::Library(command) => {
                    self.library(command, &mut events);
                    Ok(())
                }
                Command::Selection(command) => {
                    // Unedited reads the open photo's edit as the batch has left it so far.
                    if command == SelectionCommand::Unedited {
                        self.settle_edited();
                        self.take_classified(true);
                    }
                    let active = self.active().map(Path::to_owned);
                    match self.selection.command(command, active.as_deref()) {
                        // Left out of the selection, the active photo closes, as by `Close`;
                        // the previous selection's opens as by `Open`, numbered so.
                        Ok(change @ (Active::Closes | Active::Opens(_))) => {
                            self.leave_photo(&mut turn, &mut events);
                            if let Active::Opens(path) = change {
                                events.extend(self.open(path, self.applied, at));
                            } else {
                                events.extend(self.close_saving());
                            }
                            Ok(())
                        }
                        Ok(Active::Stays) => Ok(()),
                        Err(error) => Err(error),
                    }
                }
                Command::Cache(command) => self.cache(command, &mut events),
                Command::Rate { photos, change } => {
                    // Earlier batches still to come on the active photo first, in the
                    // order sent (decision 109).
                    let caught = self.catch_up(None, &mut events);
                    turn.merge(caught);
                    let rated_now = match self.route_photos(&photos) {
                        PhotoRoute::Unnamed | PhotoRoute::Active => {
                            self.rate(change, at).map(|_| Effect {
                                save: true,
                                ..Effect::default()
                            })
                        }
                        PhotoRoute::Batch { .. } => {
                            self.batch_to(batch::Change::Rate(change), photos, &mut events)
                        }
                    };
                    rated_now.map(|effect| turn.merge(effect))
                }
                Command::SetMetadata {
                    photos,
                    fields,
                    values,
                } => {
                    let set = fields::MetadataSet { fields, values };
                    // Earlier batches still to come on the active photo first, as a
                    // rating's.
                    let caught = self.catch_up(None, &mut events);
                    turn.merge(caught);
                    match self.route_photos(&photos) {
                        // One that changes nothing is answered as written, so a client
                        // waiting for its write stops waiting.
                        PhotoRoute::Unnamed | PhotoRoute::Active => self
                            .set_metadata(&set, at)
                            .map(|changed| turn.fields_set(changed)),
                        // Refused whole before any photo is changed.
                        PhotoRoute::Batch { .. } => fields::wanted(None, &set).and_then(|_| {
                            let change = batch::Change::Metadata(set);
                            self.batch_to(change, photos, &mut events).map(|effect| {
                                // The open photo left as it was is answered as written,
                                // as above: the client waits for its write.
                                turn.answer |= !effect.save;
                                turn.merge(effect);
                            })
                        }),
                    }
                }
                Command::RenameCopy { name } => {
                    let caught = self.catch_up(None, &mut events);
                    turn.merge(caught);
                    self.rename_copy(&name, at)
                        .map(|changed| turn.fields_set(changed))
                }
                Command::Test(command) => {
                    self.test_command(command);
                    Ok(())
                }
                // The edit's own commands, a style or a copied edit on the active photo alone
                // among them.
                command @ (Command::SetControl { .. }
                | Command::SetControls { .. }
                | Command::Compute { .. }
                | Command::ResetControl { .. }
                | Command::ResetTool { .. }
                | Command::SetTool { .. }
                | Command::Enable { .. }
                | Command::CancelGesture { .. }
                | Command::Keep { .. }
                | Command::ApplyPreset { .. }
                | Command::Set { .. }
                | Command::Reset
                | Command::Undo
                | Command::Redo
                | Command::GoTo { .. }
                | Command::Compress { .. }
                | Command::Truncate { .. }
                | Command::DiscardHistory
                | Command::Step { .. }
                | Command::ApplyStyle { .. }
                | Command::ApplyEdit { .. }
                | Command::ClearStyle { .. }
                | Command::RetrySave) => {
                    // A move through the history, or a rewrite of it, ends a one-shot pick
                    // still waiting.
                    if history_move(&command).is_some() {
                        self.once_off(&mut events);
                    }
                    let viewing = self.open.as_ref().is_some_and(|o| o.view_only.is_some());
                    // An earlier batch still to reach the active photo applied to it first,
                    // so each photo's batches and changes land in the order sent (decision
                    // 109).
                    if on_edit(&command) {
                        let caught = self.catch_up(None, &mut events);
                        turn.merge(caught);
                    }
                    // Undo or Redo moving over a remembered batch on several photos moves it
                    // on its other photos too (decision 109).
                    let crossing = self.batch_crossing(undo_or_redo(&command));
                    let applied = self
                        .apply_edit(command, at)
                        .map(|effect| turn.merge(effect));
                    if let (Some((batch, redo)), Ok(())) = (crossing, &applied) {
                        self.batch_crossed(batch, redo, &mut events);
                    }
                    // Discard History started a view-only edit's log afresh: `Opened` again,
                    // editable, before its values.
                    if let Some(open) = &self.open
                        && viewing
                        && open.view_only.is_none()
                    {
                        events.push(Event::Opened(open.photo.clone()));
                    }
                    applied
                }
            };
            match result {
                Ok(()) => {
                    for tool in changes {
                        self.picker_tool_changed(tool.as_deref(), &mut events);
                    }
                    if let Some((tool, before)) = moved_from
                        && self
                            .picker_tool_state()
                            .is_some_and(|(_, now)| now != before)
                    {
                        self.picker_tool_changed(Some(tool), &mut events);
                    }
                    self.picker_unavailable_off(&mut events);
                }
                // An open's failure names its open already.
                Err(error @ SessionError::Open { .. }) => events.push(Event::Failed(error)),
                Err(error) => events.push(Event::Failed(SessionError::Refused {
                    command: self.applied,
                    error: Box::new(error),
                })),
            }
            events.append(&mut self.notices);
            self.tell_photo_mode(&mut events);
        }
        // A View whose tool the batch turned off, reset or hid ends with it (decision 107).
        if self.view_ended() {
            turn.values = true;
            turn.render = true;
        }
        let applied = began.elapsed();
        // Where the batch's commands' failures end and its facts begin: a `View`'s refusal,
        // which only its render finds, goes there.
        let facts = events.len();
        if turn.values {
            self.count_raw_histogram(&mut events);
        }
        if let Some(open) = &mut self.open
            && turn.values
        {
            events.push(Event::Values(open.values(
                self.operations,
                &self.tools,
                self.applied,
            )));
        }
        // The rating's facts first, so a client that takes the history through a rating it
        // sent as answering it already holds the rating (decision 110).
        events.extend(self.rating_events(turn.rating));
        // Once a batch, after its values and before its frame: a rating's, or a batch on
        // several photos whose count changed, with none.
        events.extend(self.history_event());
        // Where the batch changed the view or its placement, after its values and history
        // and before its frame.
        events.extend(self.view_event());
        let needs_save = self.needs_save();
        if turn.save && needs_save {
            self.save();
        } else if turn.cancelled && !needs_save || turn.answer && !self.unsaved() {
            // The writer has the edit a cancel put back or left as it was, or a pick's
            // completed command left as it was, and reports it saved without writing it,
            // unless its last write has failed by then, when it writes it again.
            self.save_held();
        }
        // After the write, which copies darktable's fields in with their clocks.
        events.extend(self.metadata_events(turn.beside));
        // A view that moves the frame renders: to or from the detail, or the detail's
        // region elsewhere (decision 99). One the session cannot render past Fit renders
        // the fitted frame, and is refused.
        turn.render |= turn.viewed.is_some() && self.zoom_wanted() != self.zoom_shown().map(Ok);
        // A batch of a gesture's changes alone, a `View` of the view held among them, the
        // gesture still under way, renders the fitted frame alone where its change would
        // rerun a whole-image round of the detail; any other batch renders a detail a drag
        // left pending: the gesture's end, its cancel or any other command (decision 99),
        // but `FreeMemory` alone, which would drop it as soon as rendered (decision 122).
        // An interim's exact frame follows at a turn with no command waiting instead
        // (`Engine::round_frame`).
        let dragging = self.dragging(turn.gesture_only);
        let drag_pending = self.detail_pending() == Some(DetailPending::Drag);
        turn.render |= !dragging && !turn.free_only && drag_pending;
        // Any other batch ends a geometry drag's hold, rendering at the fitted scale
        // (decision 16).
        turn.render |= !dragging && !turn.free_only && self.holds();
        // A `View` of the frame shown, on a live photo, is answered as it is: nothing is
        // left for a later render to refuse it for.
        if turn.viewed.is_some()
            && !turn.render
            && (self.open.as_ref()).is_some_and(|o| o.raw.input.is_some())
        {
            self.view.asked = None;
        }
        // A geometry drag's step places the last frame sent before it renders, and reads the
        // drag's steps that arrive meanwhile between its chunks (decision 181).
        self.moving.reading = self.place_step(step);
        if turn.render {
            // Its CPU time before the render, for its frame's line under `-d perf`.
            if let Some(open) = &mut self.open {
                open.viewport.cpu = render::StepCpu {
                    applying: Some(applied),
                    events: Some(began.elapsed() - applied),
                    ..render::StepCpu::default()
                };
            }
            let rendered = self.render(since, dragging, &mut events);
            self.view.answer(&rendered, &mut events, facts);
            match rendered {
                Ok(Some(frame)) => {
                    turn.published = true;
                    events.push(Event::Frame(frame));
                }
                Ok(None) => {}
                Err(error) => events.push(Event::Failed(error)),
            }
        }
        self.moving.reading = None;
        // Where the fitted frame follows the detail, its own frame counts it.
        if turn.recount
            && !turn.published
            && self.view.overview_behind.is_none()
            && let Some(display) = &self.display
        {
            // The frame shown, where no new frame was, counted again for what it was not
            // counted for; while a view is on, the edit's beside it (decision 107).
            let buffer = display.buffers[display.published].clone();
            let (size, through) = ([display.size.0, display.size.1], display.through);
            if let Some((read, size)) = self.frame_read(&buffer, size) {
                self.count(&read, size, through, &mut events);
            }
        }
        // Where the fitted frame follows the detail, its own frame samples it.
        if turn.resample
            && !turn.published
            && self.view.overview_behind.is_none()
            && let Some(display) = &self.display
        {
            // The frame shown, measured under the picker's new region, where no new frame
            // was: none rendered, or the render failed or had nothing to show; while a
            // view is on, the edit's beside it (decision 107).
            let buffer = display.buffers[display.published].clone();
            let size = [display.size.0, display.size.1];
            if let Some((read, size)) = self.frame_read(&buffer, size) {
                self.sample(&read, size, &mut events);
            }
        }
        // A tool's picker at its operation, where the batch's render did not measure it:
        // a sample-only render after the frame.
        self.probe_alone(&mut events);
        // A readout asked at its operation, where no render counted it.
        self.read_out_alone(&mut events);
        events
    }

    /// The active photo changes in `turn`, by `Open`, `Close` or a selection that leaves it
    /// out: its picker off, what was asked of the pickers for it forgotten, a rating the
    /// turn changed told, and what the turn's commands asked of it dropped.
    fn leave_photo(&mut self, turn: &mut Turn, events: &mut Vec<Event>) {
        self.picker_off(events);
        self.forget_drag();
        self.forget_places();
        self.pickers.forget_photo();
        self.readouts.forget();
        // Its frames are no geometry drag's to place (decision 181).
        self.moving.forget();
        events.extend(self.rated_closing(&turn.rating));
        turn.photo_changed();
    }

    /// Whether the live frame shows other than the edit, `Hide` hiding any tool of the open
    /// photo (decision 78) or a View on (decision 107), while which a tool's picker measures
    /// and applies nothing.
    fn hiding(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| !open.hidden.is_empty() || open.view.is_some())
    }

    /// [`Command::Hide`] on `tool`: whether the open photo's hidden tools changed; none
    /// with no photo open. A tool the session lacks is
    /// refused.
    fn hide(&mut self, tool: &str, hidden: bool) -> Result<bool, SessionError> {
        let id = edit::tool(&self.tools, tool)?.definition().tool.id;
        let Some(open) = &mut self.open else {
            return Ok(false);
        };
        Ok(if hidden {
            open.hidden.insert(id)
        } else {
            open.hidden.remove(id)
        })
    }

    /// Applies the edit commands of a batch that arrived after the client dropped its
    /// handle, rendering nothing, up to one that opens another photo or closes this one;
    /// whether it reached one.
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each command decided here by name (decision 119)"
    )]
    fn apply_edits(&mut self, batch: Vec<(Instant, Command)>) -> bool {
        for (at, command) in batch {
            if matches!(command, Command::Open(_) | Command::Close) {
                return true;
            }
            // A folder opened or closed changes the collection a later selection command
            // reads; nothing is read of it now.
            if let Command::Library(LibraryCommand::Open(library::Source::Folder(path))) = &command
            {
                self.applied += 1;
                self.selection.folder_opened(self.applied, path);
                continue;
            }
            if let Command::Library(LibraryCommand::Close) = &command {
                self.applied += 1;
                self.selection.folder_closed();
                continue;
            }
            if let Command::Library(LibraryCommand::Open(library::Source::Photos(paths))) = &command
            {
                self.applied += 1;
                self.selection.photos_alone(self.applied, paths);
                continue;
            }
            // So does a folder's reading cancelled, as in a turn.
            if let Command::CancelJob { job } = command {
                self.applied += 1;
                let _ = self.cancel_job(job);
                continue;
            }
            // A selection that leaves the active photo out closes it, as `Close` does, and
            // the previous selection's other active photo opens, as `Open` does.
            if let Command::Selection(command) = command {
                if command == SelectionCommand::Unedited {
                    self.settle_edited();
                    self.take_classified(true);
                }
                let active = self.active().map(Path::to_owned);
                let change = self.selection.command(command, active.as_deref());
                if matches!(change, Ok(Active::Closes | Active::Opens(_))) {
                    return true;
                }
                self.applied += 1;
                continue;
            }
            self.applied += 1;
            // A refused change is refused as it would have been; no one is told.
            // The rating, the Metadata fields and the copy's name are no command on the
            // edit: set as a turn sets them, for the end to save. A command naming photos
            // takes its route as in a turn: a batch where a rating or the fields name other
            // photos, or a style or a copied edit names any, refused whole while the photo
            // opens (`may_batch`), which the end carries out before it ends
            // (`Engine::carry_out_batches`).
            let names_others = |engine: &Self, photos: &[PathBuf]| {
                matches!(engine.route_photos(photos), PhotoRoute::Batch { .. })
            };
            // Earlier batches still to come on the active photo first, as in a turn, so the
            // end never carries one out over a change made after it (decision 109); an
            // `UndoBatch` catches them up itself, its own batch skipped, as in a turn.
            if (on_edit(&command) && !matches!(command, Command::UndoBatch { .. }))
                || matches!(
                    command,
                    Command::Rate { .. } | Command::SetMetadata { .. } | Command::RenameCopy { .. }
                )
            {
                let _ = self.catch_up(None, &mut Vec::new());
            }
            let _ = match command {
                Command::Rate { photos, change } if names_others(self, &photos) => self
                    .batch_to(batch::Change::Rate(change), photos, &mut Vec::new())
                    .map(drop),
                Command::Rate { change, .. } => self.rate(change, at).map(drop),
                Command::SetMetadata {
                    photos,
                    fields,
                    values,
                } => {
                    let set = fields::MetadataSet { fields, values };
                    match names_others(self, &photos) {
                        // Refused whole before any photo is changed, as in a turn.
                        true => fields::wanted(None, &set).and_then(|_| {
                            self.batch_to(batch::Change::Metadata(set), photos, &mut Vec::new())
                                .map(drop)
                        }),
                        false => self.set_metadata(&set, at).map(drop),
                    }
                }
                Command::RenameCopy { name } => self.rename_copy(&name, at).map(drop),
                // A take-back sent as the session ends, which starts no move of a batch: the
                // batch taken back on the active photo and stopped on the others (decision
                // 109).
                Command::UndoBatch { batch } => self.undo_batch_ending(batch).map(drop),
                Command::ApplyStyle {
                    name,
                    file,
                    mode,
                    tools,
                    photos,
                } if !photos.is_empty() => {
                    let style = (styles::Applied::Style { name, file, mode }, tools);
                    self.style_batch(style, photos, &mut Vec::new()).map(drop)
                }
                Command::ApplyEdit {
                    from,
                    tools,
                    photos,
                } if !photos.is_empty() => {
                    let edit = (styles::Applied::Copied { from }, tools);
                    self.style_batch(edit, photos, &mut Vec::new()).map(drop)
                }
                // Every other through `apply_edit`: the edit's commands, and the rest, which
                // have nothing to do here; those taken above never reach here. An Undo or Redo
                // moving over a batch on several photos stops it on the others, as the end
                // starts no move of it (decision 109).
                command @ (Command::Open(_)
                | Command::Close
                | Command::Resize { .. }
                | Command::View(_)
                | Command::FreeMemory
                | Command::SetControl { .. }
                | Command::SetControls { .. }
                | Command::Compute { .. }
                | Command::ResetControl { .. }
                | Command::ResetTool { .. }
                | Command::SetTool { .. }
                | Command::Enable { .. }
                | Command::CancelGesture { .. }
                | Command::Keep { .. }
                | Command::ApplyPreset { .. }
                | Command::Set { .. }
                | Command::Reset
                | Command::Undo
                | Command::Redo
                | Command::GoTo { .. }
                | Command::Compress { .. }
                | Command::Truncate { .. }
                | Command::DiscardHistory
                | Command::Step { .. }
                | Command::ApplyStyle { .. }
                | Command::ApplyEdit { .. }
                | Command::ClearStyle { .. }
                | Command::Hide { .. }
                | Command::ShowView(_)
                | Command::RetrySave
                | Command::Scopes(_)
                | Command::Readouts(_)
                | Command::WarpInterpolator(_)
                | Command::LowerSlowDrags(_)
                | Command::MoveGeometryDrags(_)
                | Command::ToneMapper(_)
                | Command::PhotoMode(_)
                | Command::AutoAdjust { .. }
                | Command::CancelJob { .. }
                | Command::RetryJob { .. }
                | Command::Export { .. }
                | Command::PreviewExport { .. }
                | Command::Summarise { .. }
                | Command::TextChoices { .. }
                | Command::DownloadUpdate { .. }
                | Command::Library(_)
                | Command::Selection(_)
                | Command::Cache(_)
                | Command::Test(_)) => {
                    let crossing = self.batch_crossing(undo_or_redo(&command));
                    let applied = self.apply_edit(command, at).map(drop);
                    if let (Some((batch, _)), Ok(())) = (crossing, &applied) {
                        self.stop_batch(batch);
                    }
                    applied
                }
            };
        }
        false
    }

    /// Applies one command that changes the edit, its steps left to [`Self::apply_edit`];
    /// on a photo still opening, or open for viewing only, refuses it.
    fn edit_command(&mut self, command: Command) -> Result<Effect, SessionError> {
        let edits = on_edit(&command);
        // Refused, never held (decision 77), so `through` still counts what a report
        // includes, and a newer `Open` never waits behind it.
        if self.opening.is_some() && edits {
            return Err(SessionError::NotLive);
        }
        // Discard History is taken on an edit part of whose history cannot be read, never
        // on one a newer Apertrust wrote (decision 78).
        if let Some(view_only) = self.open.as_ref().and_then(|open| open.view_only.as_ref())
            && edits
            && !(command == Command::DiscardHistory
                && matches!(view_only.reason, sidecar::Reason::Unreadable(_)))
        {
            return Err(SessionError::ViewOnly(view_only.clone()));
        }
        if let Some(open) = &mut self.open
            && edits
        {
            open.gesture_through(&command);
        }
        self.apply_command(command)
    }

    /// Applies one command to the open photo's edit as it stands, once
    /// [`Self::edit_command`] has let it through and followed the gesture through it.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per edit command: the session's classifier, kept whole"
    )]
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each command decided here by name (decision 119)"
    )]
    fn apply_command(&mut self, command: Command) -> Result<Effect, SessionError> {
        let (changed, completes) = match command {
            Command::SetControl {
                tool,
                control,
                value,
                done,
            } => {
                let mut fell = FellBack::new();
                let changed =
                    self.change_holding(|edit, held, tools, operations, photo, base| {
                        let setting = (tool.as_str(), control.as_str(), value);
                        fell = set_control(edit, held, (tools, operations, photo, base), setting)?;
                        Ok(())
                    })?;
                self.remember_moved(&tool, &control, changed);
                self.fell_back(&tool, fell);
                (changed, done)
            }
            // Worked out into its `SetControls` as its batch takes it, so never here.
            Command::Compute { tool, compute } => {
                return Err(SessionError::NotComputed { tool, compute });
            }
            Command::SetControls { tool, values } => {
                // Every control written first, then the follow writes once over them all.
                let mut fell = FellBack::new();
                let changed = self.change(|edit, tools, operations, image, base| {
                    let working = (tools, operations, image, base);
                    fell = set_together(edit, working, (&tool, &values))?;
                    Ok(())
                })?;
                for (control, _) in &values {
                    self.remember_moved(&tool, control, changed);
                }
                self.fell_back(&tool, fell);
                (changed, true)
            }
            Command::ResetControl { tool, control } => {
                // A reset is a change to the default, with its follow writes.
                let mut fell = FellBack::new();
                let changed =
                    self.change_holding(|edit, held, tools, operations, image, base| {
                        let tool = edit::tool(tools, &tool)?;
                        let image = &values::for_tool(tool, edit, tools, operations, image, base);
                        let before = edit.clone();
                        if tool.definition().coordinate(&control).is_some() {
                            edit.reset_coordinate(held, tool, &control, image, base)?;
                        } else {
                            edit.reset_control(tool, &control)?;
                        }
                        let written = edit::written(tool, &control);
                        fell = edit.follow(&before, tool, written, image, base)?;
                        Ok(())
                    })?;
                self.remember_moved(&tool, &control, changed);
                self.fell_back(&tool, fell);
                (changed, true)
            }
            Command::ResetTool { tool } => {
                let changed = self.change(|edit, tools, _, _, _| {
                    edit.reset_tool(edit::tool(tools, &tool)?);
                    Ok(())
                })?;
                self.remember_reset(&tool);
                (changed, true)
            }
            Command::SetTool { tool, values } => {
                let changed = self.change(|edit, tools, _, image, base| {
                    styles::set_tool(edit, (tools, image, base), &tool, &values)
                })?;
                // darktable's preset runs `gui_update` once its parameters are written.
                self.remember_redrawn(Some(&tool), changed);
                (changed, true)
            }
            Command::Enable { tool, on } => {
                let changed =
                    self.change(|edit, tools, _, _, _| edit.enable(edit::tool(tools, &tool)?, on))?;
                (changed, true)
            }
            Command::Keep {
                tool,
                control,
                kept,
            } => {
                self.change(|edit, tools, _, _, _| {
                    let tool = edit::tool(tools, &tool)?;
                    if tool.definition().coordinate(&control).is_some() {
                        edit.keep_coordinate(tool, &control, kept)
                    } else {
                        edit.keep(tool, &control, kept)
                    }
                })?;
                // A mark changes no pixel.
                return Ok(Effect {
                    render: false,
                    save: true,
                    cancelled: false,
                    wrote: Vec::new(),
                });
            }
            Command::CancelGesture { tool } => {
                // An Adjust photo mode's drag given up is over: the next press begins one.
                self.forget_drag();
                let open = self.open.as_mut();
                let Some(changed) = open.and_then(|open| open.cancel(&tool)) else {
                    // No gesture under way on it: nothing to put back, nor to save.
                    return Ok(Effect {
                        render: false,
                        save: false,
                        cancelled: true,
                        wrote: Vec::new(),
                    });
                };
                // No history step: the edit is as it was before the gesture.
                return Ok(Effect {
                    render: changed,
                    save: true,
                    cancelled: true,
                    wrote: Vec::new(),
                });
            }
            Command::ApplyPreset {
                tool,
                preset,
                option,
            } => {
                // An option's values are the tool's own, every control it describes,
                // so they take no follow writes, but on a row that declares
                // `PresetRow::follows`, as darktable's `_preset_tune_callback` writes
                // its parameters without `gui_changed`.
                // An option the tool's memory gives writes it back, as user modified does.
                let memory = (self.open.as_ref())
                    .and_then(|open| open.memories.get(tool.as_str()).cloned())
                    .unwrap_or_default();
                let mut fell = FellBack::new();
                let changed = self.change(|edit, tools, operations, image, base| {
                    let found = edit::tool(tools, &tool)?;
                    let image = &values::for_tool(found, edit, tools, operations, image, base);
                    fell =
                        edit.apply_preset_recalling(found, &preset, &option, &memory, image, base)?;
                    Ok(())
                })?;
                self.fell_back(&tool, fell);
                (changed, true)
            }
            Command::Set {
                operation,
                param,
                value,
                instance,
            } => {
                let changed = self.change(|edit, tools, operations, _, _| {
                    edit.set_param(operations, tools, (&operation, instance), &param, value)
                })?;
                (changed, false)
            }
            Command::RetrySave => {
                // Only an edit whose last write failed is written again.
                let failed =
                    (self.open.as_ref()).is_some_and(|open| self.writer.failed(&open.sidecar.path));
                return Ok(Effect {
                    render: false,
                    save: failed,
                    cancelled: false,
                    wrote: Vec::new(),
                });
            }
            Command::Reset => {
                let defaults = self.defaults();
                let changed = self.change(|edit, _, _, _, _| styles::reset(edit, &defaults))?;
                self.remember_redrawn(None, changed);
                (changed, true)
            }
            Command::Undo => return self.undo(false),
            Command::Redo => return self.undo(true),
            Command::GoTo { step } => return self.go_to(step),
            Command::Compress { up_to } => return self.rewrite(history::Rewrite::Compress(up_to)),
            Command::Truncate { after } => return self.rewrite(history::Rewrite::Truncate(after)),
            Command::DiscardHistory => return self.rewrite(history::Rewrite::Discard),
            Command::Step { commands, .. } => return self.apply_step(commands),
            // One naming photos is a batch, in a turn and as the session ends, which reaches
            // here naming none for the active photo alone (decision 109).
            Command::ApplyStyle {
                name,
                file,
                mode,
                tools,
                ..
            } => {
                let applied = styles::Applied::Style { name, file, mode };
                return self.apply_style(styles::Style {
                    applied: &applied,
                    tools: &tools,
                });
            }
            Command::ApplyEdit { from, tools, .. } => return self.apply_copied(from, &tools),
            Command::ClearStyle { name, file } => return self.clear_style(&name, &file),
            Command::Open(_)
            | Command::Close
            | Command::Resize { .. }
            | Command::View(_)
            | Command::FreeMemory
            | Command::Scopes(_)
            | Command::Readouts(_)
            | Command::WarpInterpolator(_)
            | Command::LowerSlowDrags(_)
            | Command::MoveGeometryDrags(_)
            | Command::ToneMapper(_)
            | Command::Hide { .. }
            | Command::ShowView(_)
            | Command::PhotoMode(_)
            | Command::AutoAdjust { .. }
            | Command::CancelJob { .. }
            | Command::RetryJob { .. }
            | Command::Export { .. }
            | Command::PreviewExport { .. }
            | Command::Summarise { .. }
            | Command::TextChoices { .. }
            | Command::DownloadUpdate { .. }
            | Command::Library(_)
            | Command::Selection(_)
            | Command::UndoBatch { .. }
            | Command::Rate { .. }
            | Command::SetMetadata { .. }
            | Command::RenameCopy { .. }
            | Command::Cache(_)
            | Command::Test(_) => {
                return Ok(Effect::default());
            }
        };
        Ok(Effect {
            render: changed,
            save: completes,
            cancelled: false,
            wrote: Vec::new(),
        })
    }

    /// A control or a coordinate of `tool` that a command set or reset, moved where
    /// `changed`: the tool's memory after it ([`Open::remember`]), as darktable's
    /// `gui_changed` runs only when a slider's value changes.
    fn remember_moved(&mut self, tool: &str, control: &str, changed: bool) {
        if let Some(open) = &mut self.open
            && changed
        {
            open.remember(&self.tools, Moment::Moved(control), Some(tool));
        }
    }

    /// The controls of `tool` a change's follow writes set to their declared fallback, the
    /// change made (decision 126): each one notice, its message the tool's
    /// ([`messages::fallback`]), which the turn sends after the command's own events, as
    /// darktable's `do_crop` logs "automatic cropping failed" once a failed fit sets its
    /// crop mode off.
    fn fell_back(&mut self, tool: &str, fell: FellBack) {
        self.notices
            .extend(fell.into_iter().map(|control| Event::Notice {
                message: Message::new(messages::fallback(tool, control)),
            }));
    }

    /// The tools a command that `changed` the edit redrew, `only` or every tool: their
    /// memories as darktable's `gui_update` leaves them, which it runs once a preset or a
    /// reset of the edit has written the parameters, as it does after Undo.
    fn remember_redrawn(&mut self, only: Option<&str>, changed: bool) {
        if let Some(open) = &mut self.open
            && changed
        {
            open.remember(&self.tools, Moment::Redrawn, only);
        }
    }

    /// `tool` reset by its header's reset: its memory forgotten, then redrawn, as
    /// darktable's reset runs the module's `gui_reset`, which forgets White balance's
    /// (`temperature.c`'s `_forget_user_modified_wb` at the commit decision 27 names),
    /// then `gui_update`, whatever the reset changes.
    fn remember_reset(&mut self, tool: &str) {
        if let Some(open) = &mut self.open {
            open.remember(&self.tools, Moment::Reset, Some(tool));
            open.remember(&self.tools, Moment::Redrawn, Some(tool));
        }
    }

    /// Changes the open photo's edit, given its image context, and says whether it
    /// changed; `false`, changing nothing, when no photo is open; refused on a photo open
    /// for viewing only.
    fn change(
        &mut self,
        change: impl FnOnce(
            &mut Edit,
            &[&dyn ProcessingTool],
            &[&dyn Operation],
            &ImageContext,
            &Base,
        ) -> Result<(), EditError>,
    ) -> Result<bool, SessionError> {
        if let Some(view_only) = self.open.as_ref().and_then(|open| open.view_only.as_ref()) {
            return Err(SessionError::ViewOnly(view_only.clone()));
        }
        self.change_holding(|edit, _, tools, operations, image, base| {
            change(edit, tools, operations, image, base)
        })
    }

    /// [`Self::change`], given the coordinates held through gestures on lossless views
    /// too. Whatever the change, the coordinates of a view whose controls it changed but
    /// through the view are dropped: its gesture is over.
    fn change_holding(
        &mut self,
        change: impl FnOnce(
            &mut Edit,
            &mut Held,
            &[&dyn ProcessingTool],
            &[&dyn Operation],
            &ImageContext,
            &Base,
        ) -> Result<(), EditError>,
    ) -> Result<bool, SessionError> {
        let Some(open) = &mut self.open else {
            return Ok(false);
        };
        let before = open.edit.clone();
        let changed = change(
            &mut open.edit,
            &mut open.held,
            &self.tools,
            self.operations,
            &open.image,
            &open.base,
        );
        // A number a moved range leaves outside comes back inside, in the same change
        // (decision 30).
        let changed = changed.and_then(|()| {
            open.edit
                .clamp(&before, &self.tools, &open.image, &open.base)
        });
        open.held.prune(&open.edit);
        changed?;
        let changed = open.edit != before;
        open.sidecar.unsaved |= changed;
        Ok(changed)
    }

    /// [`Command::CancelJob`]: the job cancelled where it can
    /// be; the folder's reading, queued or running, cancelled then, not one that had ended,
    /// leaves the folder with no photo, as one that failed, and the selection takes it so.
    /// One that had sent its last chunk or its failure already, which the client has or
    /// will have, changes nothing: that word reaches the selection after the cancel.
    fn cancel_job(&mut self, job: JobId) -> Result<(), SessionError> {
        let accepted = self.jobs.cancel(job)?;
        // A batch on several photos it runs reaches no more photos (decision 109).
        if accepted {
            self.batch_cancelled(job);
        }
        if accepted
            && let Some((reading, ended)) = &self.folders.reading
            && *reading == job
            && let Some((open, _)) = &self.folders.shown
            && !ended.swap(true, std::sync::atomic::Ordering::AcqRel)
        {
            self.selection.cancelled(*open);
        }
        Ok(())
    }

    /// [`Command::RetryJob`], the command numbered [`Self::applied`]: the command `job`
    /// left, taken, so it runs once, and run as if it were sent now; refused where none is
    /// kept.
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each command decided here by name (decision 119)"
    )]
    fn retry(&mut self, job: JobId) -> Result<(), SessionError> {
        match self.jobs.retries.take(job) {
            Some((
                Command::Export {
                    photos,
                    settings,
                    places,
                },
                numbering,
            )) => {
                let count = photos.len();
                tracing::debug!(target: "control", "trying job {job} again: {count} photos");
                self.export(photos, settings, places, Some((job, numbering)));
                Ok(())
            }
            Some((Command::Library(LibraryCommand::Import { photos, settings }), _)) => {
                let count = photos.files.len();
                tracing::debug!(target: "control", "trying job {job} again: {count} photos");
                self.import(photos, settings, Some(job));
                Ok(())
            }
            // Only an export and an import leave a retry.
            None
            | Some((
                Command::Open(_)
                | Command::Close
                | Command::Resize { .. }
                | Command::View(_)
                | Command::FreeMemory
                | Command::Scopes(_)
                | Command::Readouts(_)
                | Command::WarpInterpolator(_)
                | Command::LowerSlowDrags(_)
                | Command::MoveGeometryDrags(_)
                | Command::ToneMapper(_)
                | Command::Hide { .. }
                | Command::ShowView(_)
                | Command::PhotoMode(_)
                | Command::AutoAdjust { .. }
                | Command::CancelJob { .. }
                | Command::RetryJob { .. }
                | Command::PreviewExport { .. }
                | Command::Summarise { .. }
                | Command::TextChoices { .. }
                | Command::DownloadUpdate { .. }
                | Command::Library(_)
                | Command::Selection(_)
                | Command::Rate { .. }
                | Command::SetMetadata { .. }
                | Command::RenameCopy { .. }
                | Command::Cache(_)
                | Command::Test(_)
                | Command::SetControl { .. }
                | Command::SetControls { .. }
                | Command::Compute { .. }
                | Command::ResetControl { .. }
                | Command::ResetTool { .. }
                | Command::SetTool { .. }
                | Command::Enable { .. }
                | Command::CancelGesture { .. }
                | Command::Keep { .. }
                | Command::ApplyPreset { .. }
                | Command::Set { .. }
                | Command::Reset
                | Command::Undo
                | Command::Redo
                | Command::GoTo { .. }
                | Command::Compress { .. }
                | Command::Truncate { .. }
                | Command::DiscardHistory
                | Command::Step { .. }
                | Command::ApplyStyle { .. }
                | Command::ApplyEdit { .. }
                | Command::ClearStyle { .. }
                | Command::UndoBatch { .. }
                | Command::RetrySave,
                _,
            )) => Err(SessionError::NotRetryable { job }),
        }
    }
}

impl Open {
    /// The orientation the live frame shows the photo in: Orientation's option in its edit,
    /// a tool `Hide` hides as if reset, the photo's own at auto (decision 99); not turned
    /// at all while the tool is off, its operation left out (decision 115).
    fn orientation(&self) -> crate::view::Orientation {
        use apertrust_tools::processing::orientation::{ORIENTATION, Orientation, TRANSFORM};
        let shown = self.shown();
        if !shown.is_on(&Orientation) {
            return crate::view::Orientation::default();
        }
        let choice = shown
            .tool(ORIENTATION)
            .and_then(|tool| tool.choice(TRANSFORM));
        crate::view::Orientation::shown(choice.unwrap_or(0), &self.image)
    }

    /// Each tool's memory of the photo after `moment` ([`ProcessingTool::remember`]), every
    /// tool's, or `only`'s. A tool whose code panics keeps the memory it had.
    fn remember(&mut self, tools: &[&dyn ProcessingTool], moment: Moment<'_>, only: Option<&str>) {
        remember(
            &mut self.memories,
            &self.edit,
            (&self.image, &self.base),
            tools,
            moment,
            only,
        );
    }

    /// The edit as its file holds it, which thumbnails and exports render, as every reader
    /// of the file folds it from the log at its saved end, the tools not applied among
    /// it: the edit, but for a log of default steps never written, which the file lacks,
    /// every tool applied (decision 78).
    fn saved_edit(&self) -> Edit {
        let mut edit = self.edit.clone();
        if self.history.unwritten() {
            edit.unapplied.clear();
        }
        edit
    }

    /// The edit as the live frame shows it: each tool `Hide` hides as if
    /// it were reset, off where switched and at its defaults where every photo runs it, its
    /// operation still planned (decision 78); the edit itself where none is hidden.
    fn shown(&self) -> Cow<'_, Edit> {
        shown(&self.edit, &self.hidden)
    }

    /// The sidecar as `build` writes it: the log and its end, with the copy's clock vector,
    /// laid on the file as read ([`sidecar::log_xml`]); no step for default steps alone not
    /// yet written.
    fn xml(
        &self,
        operations: &[&'static dyn Operation],
        tools: &[&'static dyn ProcessingTool],
        build: &str,
    ) -> String {
        let (log, clocks) = (self.history.written(), self.history.clocks());
        sidecar::log_xml(&self.sidecar.file, &log, clocks, (operations, tools), build)
    }

    /// Follows the gesture under way through `command`, a change to the edit about to
    /// apply (decision 42): a `SetControl { done: false }`, or a `Step` of such changes
    /// alone, goes on with the gesture on its tool of its source and note, or begins one
    /// there from the edit and the held coordinates as they stand; any other change ends it
    /// as completed. A cancel is left to [`Self::cancel`].
    fn gesture_through(&mut self, command: &Command) {
        if let Some((tool, source, note)) = history::gesture_of(command) {
            let other =
                |g: &Gesture| g.tool != tool || g.source != source || g.note.as_ref() != note;
            if self.gesture.as_ref().is_none_or(other) {
                // Another gesture decides its scale and its freeze afresh (decisions 132
                // and 176).
                self.viewport.lowering = pipeline::Lowering::default();
                self.gesture = Some(Gesture {
                    tool: tool.to_owned(),
                    source,
                    note: note.cloned(),
                    edit: self.edit.clone(),
                    held: self.held.clone(),
                    unsaved: self.sidecar.unsaved,
                    memories: self.memories.clone(),
                });
            }
        } else if !history::keeps_gesture(command) {
            self.gesture = None;
        }
    }

    /// Puts the edit, the held coordinates, whether the writer has that edit and the tools'
    /// memories back as they stood before the gesture under way on `tool`, and says whether
    /// the edit
    /// changed; `None`, changing nothing, where no gesture is under way on it.
    fn cancel(&mut self, tool: &str) -> Option<bool> {
        let gesture = self.gesture.take_if(|gesture| gesture.tool == tool)?;
        let changed = self.edit != gesture.edit;
        (self.edit, self.held, self.sidecar.unsaved) =
            (gesture.edit, gesture.held, gesture.unsaved);
        self.memories = gesture.memories;
        Some(changed)
    }
}

/// What the open photo's edits are worked out with: the session's tools and operations,
/// the photo's image context and its operations' defaults.
type Working<'a> = (
    &'a [&'a dyn ProcessingTool],
    &'a [&'a dyn Operation],
    &'a ImageContext,
    &'a Base,
);

/// [`Command::SetControl`]'s change of `edit` with `held`, the coordinates held through
/// gestures on lossless views, `(tool, control, value)` as the command gives them: the
/// control, or the coordinate, set; a name chosen's writes (decision 171); then the follow
/// writes, whose fallbacks it returns. The session's change and a geometry drag's waiting
/// step, applied to a copy (decision 181), alike.
fn set_control(
    edit: &mut Edit,
    held: &mut Held,
    (tools, operations, photo, base): Working<'_>,
    (tool, control, value): (&str, &str, ControlValue),
) -> Result<FellBack, EditError> {
    let tool = edit::tool(tools, tool)?;
    let image = &values::for_tool(tool, edit, tools, operations, photo, base);
    let before = edit.clone();
    if tool.definition().coordinate(control).is_some() {
        edit.set_coordinate(held, tool, control, value, image, base)?;
    } else {
        edit.set_control(tool, control, value, image, base)?;
        // A name chosen writes what its operation gives for it (decision 171).
        let photo = (photo, &**image, base);
        text_choices::chosen(edit, (tool, control), tools, operations, photo)?;
    }
    let written = edit::written(tool, control);
    edit.follow(&before, tool, written, image, base)
}

/// [`Command::SetControls`]'s change of `edit`, `(tool, values)` as the command gives them:
/// every control set together, then the follow writes once over them all, whose fallbacks it
/// returns. The session's change and an Adjust photo mode's gesture's writes in a geometry
/// drag's waiting step, applied to a copy (decision 181), alike.
fn set_together(
    edit: &mut Edit,
    (tools, operations, photo, base): Working<'_>,
    (tool, values): (&str, &[(String, ControlValue)]),
) -> Result<FellBack, EditError> {
    let tool = edit::tool(tools, tool)?;
    let image = &values::for_tool(tool, edit, tools, operations, photo, base);
    let before = edit.clone();
    edit.set_controls(tool, values, image, base)?;
    let set: Vec<&str> = values.iter().map(|(control, _)| control.as_str()).collect();
    edit.follow_together(&before, tool, &set, image, base)
}

/// `edit` as the live frame shows it, with `hidden` the tools `Hide` hides: each as if it
/// were reset ([`Open::shown`]); `edit` itself where none is hidden.
fn shown<'a>(edit: &'a Edit, hidden: &BTreeSet<&'static str>) -> Cow<'a, Edit> {
    if hidden.is_empty() {
        return Cow::Borrowed(edit);
    }
    let mut edit = edit.clone();
    for tool in hidden {
        edit.tools.remove(*tool);
    }
    Cow::Owned(edit)
}

/// A session whose raws are synthetic, for the tests of its clients (the `testing`
/// feature), so a client's test runs a real session on the test's GPU with no raw on disk.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;

    mod deferring;

    pub use deferring::{Deferring, Holding, KEY};

    /// Starts a session as [`Session::start`] does, within the engine's default budget and
    /// with no disk cache, whose every raw is the tools crate's synthetic photo, 96 × 72
    /// photosites, whatever its path; one called `embedded.ARW` holds an embedded
    /// picture. The edit beside each path is read and written as any.
    pub fn start(
        gpu: GpuContext,
        operations: &'static [&'static dyn Operation],
        tools: &'static [&'static dyn ProcessingTool],
        build: &str,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Session {
        Session::spawn(
            gpu,
            operations,
            tools,
            build,
            ViewOptions::default(),
            None,
            Arc::new(wake),
            open::testing::loading(synthetic),
        )
    }

    fn synthetic(_: &Path) -> Result<(open::Metadata, open::Mosaic), SessionError> {
        use apertrust_tools::testing::{image, mosaic};
        Ok(open::testing::photo(image(), [96, 72], mosaic()))
    }
}

/// How long a test waits for any one thing a session does: on WARP, which compiles every
/// kernel through FXC on a CPU the tests running beside it share, one step can take
/// minutes.
#[cfg(test)]
pub(crate) const TEST_WAIT: Duration = Duration::from_secs(600);

#[cfg(test)]
mod tests;
