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

//! A client's handle on the session, [`Session`] and its [`Sender`]s, and the engine
//! thread it starts: what reaches the thread, [`Inbox`], and the loop that takes it.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use apertrust_library::ops::LibraryEvent;
use apertrust_plugin::{Operation, WarpInterpolator};
use apertrust_tools::ProcessingTool;
use apertrust_tools::processing::dynamic_range::Method;

use super::cache::{self, CacheOptions, Upkeep};
use super::moved::{Inlet, locked};
use super::open::{self, Load, Stage};
use super::outbox::{self, Drain};
use super::{Command, Engine, Event, Jobs, Writer, batch, library, selection};
use crate::compute::POLL_INTERVAL;
use crate::gpu::{GpuContext, GpuError, SubmitGate};
use crate::jobs::Waiting;
use crate::pipeline;
use crate::settings::Options;
// Named by the docs alone.
#[cfg(doc)]
use {
    super::{Outbox, SessionError, cards, summary},
    apertrust_base::jobs::Control,
    apertrust_tools::check,
};

/// What reaches the engine thread, in the order sent: the client's commands, the GPU
/// tasks its jobs' bodies hand it ([`crate::jobs::Tasks`]), what an open's job read
/// ([`open::Stage`]), a worker's ask for the cache's eviction ([`cache::Upkeep::check`]),
/// and, last, the client's handle dropping.
pub(crate) enum Inbox {
    Command(Instant, Box<Command>),
    Task(Waiting),
    Open(Box<Stage>),
    Evict,
    /// The edit writer saved a file: the live photo's thumbnail may now wait for its
    /// settle.
    Saved,
    /// The edit writer found the live photo's sidecar changed by another program and wrote
    /// nothing: the session takes the newer file in ([`Engine::newer_file`]).
    Newer,
    /// What the reading of a folder found of its photos, a `Listed` chunk or its failure,
    /// which the selection follows ([`selection`]), after the commands sent before it.
    Listing(LibraryEvent),
    /// Edit states and fields of the photos opened alone by the library command numbered
    /// `open`, as their job reads them, each by its path as given
    /// ([`Engine::photos_alone`]), which the selection follows as it follows a listing's
    /// chunks.
    Classified {
        open: u64,
        photos: Vec<selection::Classified>,
    },
    /// A photo of a batch on several photos, as its job's worker built its file, for the
    /// engine thread to route ([`batch`]).
    Route(Box<batch::Route>),
    /// A batch job ended: the engine thread starts the next ([`Engine::start_batches`]).
    BatchEnded,
    /// An operation's setup job ended (decision 179): the engine thread plans the live
    /// frame again where the frame shown waits for one ([`Engine::setup_ended`]).
    SetupDone,
    /// Facts a summary's job read of photos of the collection the library command
    /// numbered `open` opened, each by its path ([`summary::job`]), which the selection
    /// keeps for the next summary.
    Facts {
        open: u64,
        facts: Vec<(PathBuf, Option<Arc<library::Shot>>)>,
    },
    /// A photo's fields as a batch's job wrote them ([`batch`]), which the selection keeps
    /// for the next summary.
    Fields {
        photo: PathBuf,
        fields: Arc<apertrust_library::fields::Fields>,
    },
    /// The cards come in or gone since the read before, as the reading thread of the watch
    /// numbered `watch` found them ([`cards`]).
    Cards {
        watch: u64,
        changes: library::CardChanges,
    },
    Stop,
}

/// Called by the [`Outbox`] when events have arrived that the client may not have seen,
/// from the engine thread, the writer's or a job's.
pub(crate) type Wake = Arc<dyn Fn() + Send + Sync>;

/// How the session renders its photo, from the engine's settings
/// ([`crate::settings::Options::view`]), kept while it runs, so a change applies at the
/// next start, as whether slow drags freeze does; but for the warp interpolator, whether
/// slow drags are lowered, whether geometry drags move the last frame and the method a
/// photo with no edit starts on, which [`Command::WarpInterpolator`],
/// [`Command::LowerSlowDrags`], [`Command::MoveGeometryDrags`] and [`Command::ToneMapper`]
/// change at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewOptions {
    /// The GPU memory a photo is planned within, in bytes (decision 12):
    /// `engine.memory_budget`.
    pub budget: u64,
    /// The most GPU memory the zoomed view's pipelines take together where a whole-image
    /// round finds no tile within the budget, measured from the GPU (decision 117; `None`
    /// where nothing was measured: the round's tiles then fit the budget alone).
    pub ceiling: Option<u64>,
    /// Where both are read from the GPU again before each plan, on Metal, what this
    /// process had allocated on it outside the engine as they were first read
    /// ([`crate::memory::Memory::reread`]); `None` where they are kept as given.
    pub reread: Option<u64>,
    /// How much larger than the visible rectangle, on each side, the zoomed view's detail
    /// renders, 1.0 to 2.0 (decision 99; [`crate::view::rendered`]):
    /// `viewer.anticipate_move`.
    pub anticipate_move: f64,
    /// The interpolator every warp of every plan samples with (decision 123):
    /// `processing.warp_interpolator`.
    pub warp_interpolator: WarpInterpolator,
    /// Whether a slow slider drag at Fit renders at a lower scale (decision 132):
    /// `engine.lower_slow_drags`, [`Command::LowerSlowDrags`] changing it at once.
    pub lower_slow_drags: bool,
    /// Whether a slow slider drag may freeze a heavy operation's whole-image results
    /// (decision 176): `engine.freeze_slow_drags`, kept while the session runs.
    pub freeze_slow_drags: bool,
    /// Whether a geometry drag's steps place the last frame in their geometry, which a
    /// client draws moved while the step's exact frame renders (decision 181):
    /// `engine.move_geometry_drags`, [`Command::MoveGeometryDrags`] changing it at once.
    /// Off by default until the Viewer draws placements.
    pub move_geometry_drags: bool,
    /// The method Dynamic range starts on in a photo with no edit, its default steps
    /// recording it (decision 142): `engine.tone_mapper`, [`Command::ToneMapper`] changing
    /// it for the next such photo.
    pub tone_mapper: Method,
}

impl Default for ViewOptions {
    /// The settings' defaults: [`pipeline::BUDGET`], [`crate::view::ANTICIPATE_MOVE`],
    /// bicubic, slow drags lowered and frozen, geometry drags not moving the last frame
    /// until the Viewer draws it (decision 181), and `engine.tone_mapper`'s, Sigmoid.
    fn default() -> ViewOptions {
        ViewOptions {
            budget: pipeline::BUDGET,
            ceiling: None,
            reread: None,
            anticipate_move: crate::view::ANTICIPATE_MOVE,
            warp_interpolator: WarpInterpolator::default(),
            lower_slow_drags: true,
            freeze_slow_drags: true,
            move_geometry_drags: false,
            tone_mapper: crate::settings::registry::ENGINE_TONE_MAPPER.default(),
        }
    }
}

/// A client's handle on the session; dropping it ends the thread, once the edit is saved.
pub struct Session {
    /// The commands' one counter and the thread's inbox, shared with every [`Sender`].
    counter: Arc<Mutex<Counter>>,
    events: Drain,
    /// Set when the handle drops, so the thread renders nothing more.
    stop: Arc<AtomicBool>,
    /// Set by the thread once it has saved for the device's loss ([`Session::loss_saved`]).
    lost_saved: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The engine's submit gate, released while the thread is joined.
    gate: SubmitGate,
}

impl Session {
    /// Starts the engine thread on `gpu` with `operations`, the pipeline's operations,
    /// and `tools`, what clients edit with. A tool that does not hold against the
    /// operations or the tools before it ([`check::accept`]) is reported
    /// [`SessionError::Tool`] and left out. Every edit the session writes records
    /// `build` as the build that wrote it: the client's version (decision 44). Every photo
    /// is planned within `view.budget` bytes of GPU memory, the engine's memory budget
    /// (decision 12), and the zoomed view's detail rendered with `view.anticipate_move`'s
    /// margin (decision 99), both of which the client reads from its settings
    /// ([`crate::settings::Options::view`]); the session keeps them while it runs, so a
    /// change applies at the next start. Every warp samples with `view.warp_interpolator`
    /// until a [`Command::WarpInterpolator`] changes it (decision 123). `cache` is the disk cache the client opened, with
    /// its limit, which the session tidies, walks and keeps within the limit as background
    /// jobs (decision 76), or none. `wake` is called, from the session's threads, when events have arrived and the client has
    /// not looked since the last call, once for a burst: the client looks at them with
    /// [`Session::events`], a window asking for a repaint, and the next event after that
    /// look wakes it again.
    pub fn start(
        gpu: GpuContext,
        operations: &'static [&'static dyn Operation],
        tools: &'static [&'static dyn ProcessingTool],
        build: &str,
        view: ViewOptions,
        cache: Option<CacheOptions>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Session {
        Self::spawn(
            gpu,
            operations,
            tools,
            build,
            view,
            cache,
            Arc::new(wake),
            open::files(),
        )
    }

    /// Starts a session for a client with no window: opens the GPU `options` names
    /// ([`crate::settings::Options::gpu`]), takes the view from `options`
    /// ([`crate::settings::Options::view`]) and starts as [`Session::start`] does, with
    /// `cache` and a waker that sends on a channel. Returns the session, the GPU it runs on
    /// (a clone of its context) and the channel's receiver, which a client waits on for the
    /// session's events instead of a repaint.
    ///
    /// # Errors
    ///
    /// [`GpuError`] if the GPU cannot be opened.
    pub fn headless(
        options: &Options,
        operations: &'static [&'static dyn Operation],
        tools: &'static [&'static dyn ProcessingTool],
        build: &str,
        cache: Option<CacheOptions>,
    ) -> Result<(Session, GpuContext, mpsc::Receiver<()>), GpuError> {
        let gpu = pollster::block_on(GpuContext::new(&options.gpu))?;
        let view = options.view(&gpu);
        let (woken, wakes) = mpsc::channel();
        let session = Session::start(
            gpu.clone(),
            operations,
            tools,
            build,
            view,
            cache,
            move || {
                let _ = woken.send(());
            },
        );
        Ok((session, gpu, wakes))
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "`start`'s, and the raws a test puts in their place"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "the engine thread's start and its loop over the inbox, one concept"
    )]
    pub(crate) fn spawn(
        gpu: GpuContext,
        operations: &'static [&'static dyn Operation],
        tools: &'static [&'static dyn ProcessingTool],
        build: &str,
        view: ViewOptions,
        cache: Option<CacheOptions>,
        wake: Wake,
        load: Load,
    ) -> Session {
        let build = build.to_owned();
        let (commands, received) = mpsc::channel();
        // The jobs' bodies hand their GPU tasks through the same inbox, so a task wakes
        // the engine thread as a command does.
        let tasks = commands.clone();
        // A worker that finds the cache past its limit asks the engine thread the same way.
        let asks = commands.clone();
        let ask: cache::Ask = Arc::new(move || {
            let _ = asks.send(Inbox::Evict);
        });
        // The edit writer wakes it as it saves, for the live photo's thumbnail.
        let saves = commands.clone();
        let saved: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let _ = saves.send(Inbox::Saved);
        });
        // And as it classifies a sidecar for the selection.
        let classifies = commands.clone();
        let classified: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let _ = classifies.send(Inbox::Saved);
        });
        // And as it finds the live photo's sidecar changed by another program.
        let newer_files = commands.clone();
        let newer: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let _ = newer_files.send(Inbox::Newer);
        });
        let (outbox, events) = outbox::channel(wake);
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let lost_saved = Arc::new(AtomicBool::new(false));
        let saving = Arc::clone(&lost_saved);
        let gate = gpu.gate.clone();
        let thread = std::thread::Builder::new()
            .name("engine".to_owned())
            .spawn(move || {
                let (mut engine, rejected) = Engine::new(
                    gpu,
                    operations,
                    tools,
                    build,
                    view,
                    Writer::start(outbox.clone()),
                    Jobs::start(outbox.clone(), tasks),
                );
                // Dropped before the engine, after a panic too: the tasks on their way
                // go with it, so their bodies hear the engine stopped, and the control's
                // drop, which waits for its workers, never waits for them. Shared with
                // the engine, whose geometry drag reads its waiting steps between a frame's
                // chunks (decision 181).
                let received = Arc::new(Mutex::new(Inlet::new(received)));
                engine.moving.inlet = Arc::downgrade(&received);
                engine.load = load;
                engine.lost_saved = saving;
                engine.writer.on_saved(saved);
                engine.writer.on_newer(newer);
                engine.writer.on_classified(classified);
                engine.cache = cache.map(|options| {
                    let stop = Arc::clone(&stopping);
                    Upkeep::start(options, &engine.jobs.control, ask, stop)
                });
                outbox.send_all(rejected);
                // Once the handle has dropped, an Open still queued, and what follows it,
                // was for a photo that never opens.
                let mut past_open = false;
                // What reached the thread and waits for the next turn, in the order it came,
                // is the inbox's `carried`: a listing's chunk sent after a command of the
                // batch, taken first, what arrived while a zoomed round ran (`arrived`), and
                // what a geometry drag read between a frame's chunks (decision 181).
                loop {
                    // Blocks for the next command, unless something carried waits from the
                    // turn before, then takes every other that has arrived; while a scopes or
                    // picker reading, a readout's, or a GPU task's step is on its way, or a task waits for
                    // one, looks at the GPU between them, as often as `GpuContext::wait`
                    // does.
                    let polling = engine.scopes.reading()
                        || engine.readouts.reading()
                        || engine.pickers.pending()
                        || engine.jobs.background.waiting();
                    // Else until the thumbnail is due, or a task asleep wakes, whichever is
                    // first.
                    let wake = (engine.jobs.background.wakes_at())
                        .map(|at| at.saturating_duration_since(Instant::now()));
                    let wait = if polling {
                        Some(POLL_INTERVAL)
                    } else {
                        // A stale frame's retry too, and at once a fitted frame that follows
                        // or an exact frame after an interim one.
                        [
                            engine.thumbnail_wait(),
                            wake,
                            engine.stale_wait(),
                            engine.overview_wait(),
                            engine.round_wait(),
                            engine.background_wait(),
                        ]
                        .into_iter()
                        .flatten()
                        .min()
                    };
                    // A loss met within a turn, as a reading's poll finds it, is told by the
                    // next, though nothing else is due.
                    let wait = if engine.loss_untold() {
                        Some(Duration::ZERO)
                    } else {
                        wait
                    };
                    let mut first = if !locked(&received).carried.is_empty() {
                        None
                    } else if let Some(wait) = wait.filter(|_| !stopping.load(Ordering::Relaxed)) {
                        let first = locked(&received).received.recv_timeout(wait);
                        match first {
                            Ok(first) => Some(first),
                            Err(mpsc::RecvTimeoutError::Timeout) => None,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    } else {
                        let first = locked(&received).received.recv();
                        match first {
                            Ok(first) => Some(first),
                            Err(mpsc::RecvError) => break,
                        }
                    };
                    let mut batch = Vec::new();
                    let mut stop = false;
                    // What an open's job read, taken after the commands sent before it and
                    // before those after, which wait for the next turn.
                    let mut staged = None;
                    while let Some(item) = taken_next(&mut first, &received) {
                        match item {
                            Inbox::Command(at, command) => batch.push((at, *command)),
                            Inbox::Task(waiting) => engine.jobs.background.add(waiting),
                            Inbox::Open(stage) => {
                                staged = Some(stage);
                                break;
                            }
                            Inbox::Evict => engine.evict_cache(),
                            Inbox::Listing(event) if batch.is_empty() => {
                                engine.selection.listing(&event);
                            }
                            Inbox::Classified { open, photos } if batch.is_empty() => {
                                engine.selection.found(open, &photos);
                            }
                            // Facts a summary read, kept for the next; no change of the
                            // selection, so taken in whenever they come.
                            Inbox::Facts { open, facts } => engine.selection.facts(open, facts),
                            Inbox::Fields { photo, fields } => {
                                engine.selection.set_fields(&photo, fields);
                            }
                            Inbox::Cards { watch, changes } => {
                                engine.cards_changed(watch, changes);
                            }
                            // Sent after the batch's commands, it is applied after them, as
                            // the next turn's first: the selection follows the listing and
                            // the commands in the order they were sent.
                            listing @ (Inbox::Listing(_) | Inbox::Classified { .. }) => {
                                locked(&received).carried.push_front(listing);
                                break;
                            }
                            Inbox::Saved | Inbox::Newer => {}
                            Inbox::Route(route) => engine.batches.routes.push(*route),
                            // The turn starts the next batch job.
                            Inbox::BatchEnded => {}
                            Inbox::SetupDone => engine.setup_ended(),
                            // The handle's last word: the tasks after it are the end's.
                            Inbox::Stop => {
                                stop = true;
                                break;
                            }
                        }
                    }
                    if stop || stopping.load(Ordering::Relaxed) {
                        // The client has gone, but what it changed still counts: its edit
                        // commands apply, with nothing rendered, for the end to save.
                        if !past_open {
                            match catch_unwind(AssertUnwindSafe(|| engine.apply_edits(batch))) {
                                Ok(reached_open) => past_open = reached_open,
                                Err(_) => {
                                    engine.close();
                                    past_open = true;
                                }
                            }
                        }
                        if stop {
                            break;
                        }
                        continue;
                    }
                    // The commands the turn takes, which count as applied should it panic.
                    let taken = engine.applied + batch.len() as u64;
                    let lost = engine.gpu.lost().map(str::to_owned);
                    // An interim's exact frame gives way to a command, an open's stage or the
                    // stop, taken next turn with what came before it (decision 99).
                    let mut waiting = || waits(&received);
                    let work = || match &lost {
                        // Nothing more runs on the device, wgpu panicking at its every call.
                        Some(reason) => engine.device_lost(reason, batch.len(), taken),
                        None => engine.turn(batch, staged, &mut waiting),
                    };
                    let events = match catch_unwind(AssertUnwindSafe(work)) {
                        Ok(events) => events,
                        Err(panic) => engine.recover(panic.as_ref(), taken),
                    };
                    // The batch's events are one burst, one wake.
                    outbox.send_all(events);
                    // Then, the frame sent, one area of the rest of a zoomed round, where
                    // nothing waits that a turn answers first, which gives way as the exact
                    // frame does (decision 99).
                    let carried = locked(&received).carried.iter().any(answered_first);
                    if !carried && engine.gpu.lost().is_none() {
                        let mut waiting = || waits(&received);
                        let work = || engine.background_round(&mut waiting);
                        if let Err(panic) = catch_unwind(AssertUnwindSafe(work)) {
                            outbox.send_all(engine.recover(panic.as_ref(), taken));
                        }
                    }
                    // Then one step of one waiting GPU task, once the last is done.
                    engine.jobs.step(&engine.gpu);
                }
                // The engine holds the inbox weakly alone.
                let received = Arc::into_inner(received).expect("the inbox is the thread's");
                let received = received
                    .into_inner()
                    .unwrap_or_else(PoisonError::into_inner);
                engine.finish(received.received);
            })
            .expect("the engine thread starts");
        Session {
            counter: Arc::new(Mutex::new(Counter {
                sent: 0,
                valued: 0,
                commands: Some(commands),
            })),
            events,
            stop,
            lost_saved,
            thread: Some(thread),
            gate,
        }
    }

    /// Sends `command` and returns its number: 1 for the first, then up by one each,
    /// counted with every [`Sender`]'s.
    pub fn send(&self, command: Command) -> u64 {
        Counter::lock(&self.counter).send(command)
    }

    /// Another handle that sends to this session, for a client that sends from where it
    /// cannot reach this one, as a window drawn outside the app's frame (decision 113). It
    /// numbers on the same counter as [`Session::send`], so the engine thread takes the
    /// commands in the order of their numbers, whichever handle sent them.
    pub fn sender(&self) -> Sender {
        Sender(Arc::clone(&self.counter))
    }

    /// The number of the last command sent, by any handle, that the session reports
    /// [`Event::Values`] after: values reported through it hold every change sent so far.
    pub fn values_due(&self) -> u64 {
        Counter::lock(&self.counter).valued
    }

    /// The events that have arrived, oldest first; never waits. Every event comes once, in
    /// the order its thread sent it; once the thread has ended they end with one
    /// [`SessionError::Stopped`]. The next event after this look wakes the client again.
    pub fn events(&self) -> Vec<Event> {
        self.events.events()
    }

    /// The session's word, readable from any thread, that it has saved for the device's
    /// loss (decision 145): for a client that ends without reading the events, as a
    /// window's panic does.
    pub fn loss_saved(&self) -> LossSaved {
        LossSaved(Arc::clone(&self.lost_saved))
    }
}

/// Whether the session has saved for the device's loss, from [`Session::loss_saved`]: set
/// once the turn that finds the loss has handed the open photo's edit to the writer and
/// waited for its write, as it tells [`SessionError::DeviceLost`]. It says the turn ran,
/// not that the write succeeded, which the events alone tell. Reading it takes no lock.
#[derive(Clone)]
pub struct LossSaved(Arc<AtomicBool>);

impl LossSaved {
    /// Whether the session has saved for the loss.
    pub fn saved(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

impl Drop for Session {
    /// Ends the thread once its current batch is done: the edit commands still queued
    /// apply, up to one that opens another photo or closes this one, a selection's that
    /// leaves it out among them, nothing more renders, and the edit is saved; every batch
    /// on several photos still to end, a style's, a copied edit's, a rating's or the
    /// Metadata fields', is carried out on every photo it names, the end waiting for it,
    /// unless the client cancelled its job or took it back in the commands still queued,
    /// which move it on the open photo as in a turn and stop it on the others. Then the
    /// jobs end, as [`Control::shutdown`] ends them, cancellable ones cancelled and the
    /// rest finished, the thread stepping their GPU tasks until they have. The batch and
    /// the tasks may submit, so the thread is joined with the submit gate free, should the
    /// dropping thread hold it, as a window's toolkit does.
    fn drop(&mut self) {
        // No one will look: the session's threads send nothing more, nor wake.
        self.events.close();
        self.stop.store(true, Ordering::Relaxed);
        // Under the counter's lock, so no sender's command is queued after the last word.
        if let Some(commands) = Counter::lock(&self.counter).commands.take() {
            // The jobs' bodies keep the inbox open, so the thread is told.
            let _ = commands.send(Inbox::Stop);
        }
        if let Some(thread) = self.thread.take()
            && self.gate.released(|| thread.join()).is_err()
        {
            tracing::error!(target: "pipe", "engine thread panicked");
        }
    }
}

/// A handle that sends commands to a session, from [`Session::sender`]: cloned as often as
/// needed and sent to any thread, each numbering on the session's one counter.
#[derive(Clone)]
pub struct Sender(Arc<Mutex<Counter>>);

impl Sender {
    /// Sends `command` and returns its number, as [`Session::send`] does. Once the
    /// session's handle has dropped, the command goes nowhere and still takes its number.
    pub fn send(&self, command: Command) -> u64 {
        Counter::lock(&self.0).send(command)
    }
}

/// Whether something waits that a turn answers before a zoomed round goes on, which the
/// round gives way to (decision 99): one carried already, or one that has reached the
/// thread since. What has reached it is carried, in the order it came, for the next turn,
/// up to the first such item, the rest left in `received`.
pub(super) fn arrived(received: &mpsc::Receiver<Inbox>, carried: &mut VecDeque<Inbox>) -> bool {
    if carried.iter().any(answered_first) {
        return true;
    }
    while let Ok(item) = received.try_recv() {
        let first = answered_first(&item);
        carried.push_back(item);
        if first {
            return true;
        }
    }
    false
}

/// Whether a turn answers `item` before a zoomed round goes on (decision 99): a command,
/// an open's stage or the handle's stop. The rest waits for the round: a task, the edit
/// writer's words, and what the library, the batches and a setup job send.
fn answered_first(item: &Inbox) -> bool {
    match item {
        Inbox::Command(..) | Inbox::Open(_) | Inbox::Stop => true,
        Inbox::Task(_)
        | Inbox::Evict
        | Inbox::Saved
        | Inbox::Newer
        | Inbox::Listing(_)
        | Inbox::Classified { .. }
        | Inbox::Route(_)
        | Inbox::BatchEnded
        | Inbox::SetupDone
        | Inbox::Facts { .. }
        | Inbox::Fields { .. }
        | Inbox::Cards { .. } => false,
    }
}

/// [`arrived`] in the engine thread's inbox.
fn waits(inlet: &Mutex<Inlet>) -> bool {
    let mut inlet = locked(inlet);
    let inlet = &mut *inlet;
    arrived(&inlet.received, &mut inlet.carried)
}

/// [`take_next`] from the engine thread's inbox, its lock held for the take alone.
fn taken_next(first: &mut Option<Inbox>, inlet: &Mutex<Inlet>) -> Option<Inbox> {
    let mut inlet = locked(inlet);
    let inlet = &mut *inlet;
    take_next(first, &mut inlet.carried, &inlet.received)
}

/// The next item a turn takes: `first`, the one the thread waited for, then those
/// `carried`, in the order they came, then those that have reached it since.
fn take_next(
    first: &mut Option<Inbox>,
    carried: &mut VecDeque<Inbox>,
    received: &mpsc::Receiver<Inbox>,
) -> Option<Inbox> {
    (first.take())
        .or_else(|| carried.pop_front())
        .or_else(|| received.try_recv().ok())
}

/// How many commands have been sent and where they go: the number taken and the command
/// queued under one lock, so the inbox holds them in the order of their numbers.
struct Counter {
    sent: u64,
    /// The number of the last command sent that the session reports [`Event::Values`]
    /// after ([`Command::reports_values`]), whichever handle sent it.
    valued: u64,
    /// The engine thread's inbox, taken as the session's handle drops.
    commands: Option<mpsc::Sender<Inbox>>,
}

impl Counter {
    fn lock(counter: &Mutex<Counter>) -> std::sync::MutexGuard<'_, Counter> {
        // Nothing under the lock panics; a poisoned one holds a whole count all the same.
        counter.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&mut self, command: Command) -> u64 {
        let valued = command.reports_values();
        if let Some(commands) = &self.commands {
            // The thread outlives the handle, so this only fails after it panicked,
            // which its join reports.
            let _ = commands.send(Inbox::Command(Instant::now(), Box::new(command)));
        }
        self.sent += 1;
        if valued {
            self.valued = self.sent;
        }
        self.sent
    }
}

#[cfg(test)]
mod tests;
