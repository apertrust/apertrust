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

//! The headless session (decision 108, section 3): a session of the adapter's own, in its
//! process, as `apertrust-cli export` starts one, on a software GPU where there is no
//! hardware one (decision 7), with no disk cache, as the CLI's. [`Headless`] sends it the
//! commands of the MCP tools and waits for what answers them, keeping the open photo's
//! latest values, history and frame.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use apertrust_engine::gpu::GpuContext;
use apertrust_engine::session::{
    CacheCommand, Command, Event, Frame, History, Photo, Session, SessionError, Values,
};
use apertrust_engine::settings as engine;

/// How long one MCP tool call waits for the session: a large raw's first open, its kernels
/// compiled, takes minutes on a software GPU.
const WAIT: Duration = Duration::from_secs(600);

/// The bounds the session renders in before a render asks for others: `render`'s default
/// long edge.
pub const FIRST_BOUNDS: u32 = 1024;

/// What [`Headless::settle`] sends: the disk cache's sizes, which a session with none, as
/// this one, answers at once, in the turn that takes it. It reads nothing of the photo:
/// [`Access::View`](apertrust_engine::session::Access::View).
pub const SETTLE: Command = Command::Cache(CacheCommand::Sizes);

/// What kept the session from answering.
#[derive(Debug)]
pub enum Failure {
    /// It refused the command, or failed it, as the error says.
    Session(SessionError),
    /// It did not answer within [`WAIT`].
    TimedOut,
    /// No photo is open and live.
    NoPhoto,
    /// It rendered no frame of the size asked, as after a failed render.
    NoFrame,
    /// Its frame was still pending on an operation's setup work, running as a job, after
    /// [`WAIT`] (decision 179).
    SetupPending,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Session(error) => write!(f, "{error}"),
            Failure::TimedOut => write!(f, "the engine did not answer within {WAIT:?}"),
            Failure::NoPhoto => write!(f, "no photo is open"),
            Failure::NoFrame => write!(
                f,
                "the engine rendered no frame; change the edit or the long edge and try again"
            ),
            Failure::SetupPending => write!(
                f,
                "an operation's setup was still running after {WAIT:?}, so the frame was not the edit's; render again later"
            ),
        }
    }
}

/// What a change of the edit left: the commands its values include, and whether it
/// changed the history, which saved it beside the photo.
#[derive(Debug, Clone, Copy)]
pub struct Changed {
    pub through: u64,
    pub logged: bool,
}

/// The adapter's own session and what it has told of the open photo.
pub struct Headless {
    session: Session,
    gpu: GpuContext,
    wakes: mpsc::Receiver<()>,
    /// The number of the latest open, whose photo alone the facts below are of.
    opened: u64,
    photo: Option<Photo>,
    values: Option<Values>,
    history: Option<History>,
    frame: Option<Frame>,
    /// The edit as it stood after this many commands is in the file beside the photo.
    saved: u64,
    /// Failures by the number of the command they answer: refusals and a failed open.
    failed: Vec<(u64, SessionError)>,
    /// A write of the edit that failed, by the commands it held.
    unsaved: Option<(u64, SessionError)>,
    /// A render that failed since the frame last published, which a render gives.
    unrendered: Option<SessionError>,
    /// How many times the session has answered [`SETTLE`].
    settled: u64,
    /// The bounds the session renders in: a square, its side the last render's long edge.
    bounds: u32,
}

impl Headless {
    /// Starts a session on the GPU `engine` names, `build` the version its edits record.
    pub fn start(engine: &engine::Options, build: &str) -> anyhow::Result<Headless> {
        // No disk cache, as the CLI keeps none (decision 43).
        let (session, gpu, wakes) = Session::headless(
            engine,
            apertrust_operations::OPERATIONS,
            apertrust_tools::TOOLS,
            build,
            None,
        )?;
        Ok(Headless::new(session, gpu, wakes))
    }

    /// The client of `session`, started on `gpu`, which `wakes` wakes as events arrive.
    pub fn new(session: Session, gpu: GpuContext, wakes: mpsc::Receiver<()>) -> Headless {
        session.send(Command::Resize {
            width: FIRST_BOUNDS,
            height: FIRST_BOUNDS,
        });
        Headless {
            session,
            gpu,
            wakes,
            opened: 0,
            photo: None,
            values: None,
            history: None,
            frame: None,
            saved: 0,
            failed: Vec::new(),
            unsaved: None,
            unrendered: None,
            settled: 0,
            bounds: FIRST_BOUNDS,
        }
    }

    /// The photo open and live, its values and its history, as last told.
    pub fn open_photo(&self) -> Option<(&Photo, &Values, &History)> {
        let values = self.values.as_ref().filter(|values| values.live)?;
        Some((self.photo.as_ref()?, values, self.history.as_ref()?))
    }

    /// Opens the raw at `path`, with the edit saved beside it, closing the photo before
    /// it, and waits until it is live.
    pub fn open(&mut self, path: PathBuf) -> Result<(), Failure> {
        let open = self.session.send(Command::Open(path));
        (
            self.opened,
            self.photo,
            self.values,
            self.history,
            self.frame,
        ) = (open, None, None, None, None);
        self.until(|headless| {
            if let Some(error) = headless.failure(open) {
                return Some(Err(error));
            }
            let live = headless
                .open_photo()
                .is_some_and(|(photo, values, history)| {
                    photo.open == open && values.through >= open && history.through >= open
                });
            live.then_some(Ok(()))
        })
    }

    /// Sends `command`, a change of the open photo's edit, and waits for its values and,
    /// where it changed the history, for its write beside the photo.
    pub fn change(&mut self, command: Command) -> Result<Changed, Failure> {
        let sent = self.session.send(command);
        let through = self.until(|headless| {
            if let Some(error) = headless.failure(sent) {
                return Some(Err(error));
            }
            let values = headless.values.as_ref()?;
            (values.through >= sent).then_some(Ok(values.through))
        })?;
        // A batch's history comes with its values, after them, perhaps in a later look.
        self.settle()?;
        let logged = self.history.as_ref().is_some_and(|h| h.through >= sent);
        if logged {
            self.until(|headless| {
                if let Some((through, _)) = &headless.unsaved
                    && *through >= sent
                {
                    let (_, error) = headless.unsaved.take()?;
                    return Some(Err(Failure::Session(error)));
                }
                (headless.saved >= sent).then_some(Ok(()))
            })?;
        }
        Ok(Changed { through, logged })
    }

    /// The open photo rendered within a square of side `long_edge`, as RGBA rows top to
    /// bottom, the fourth channel the gamut mark: its pixels, width and height. The frame
    /// last published is the edit's once the session has settled, as it publishes none
    /// where a change leaves the image as it was, and once it is not pending on an
    /// operation's setup, whose job's end brings the exact frame with no command (decision
    /// 179); a failed render is the call's.
    pub fn render(&mut self, long_edge: u32) -> Result<(Vec<[f32; 4]>, u32, u32), Failure> {
        let (_, values, _) = self.open_photo().ok_or(Failure::NoPhoto)?;
        let size = values.viewport_size((long_edge, long_edge));
        if self.bounds != long_edge {
            self.bounds = long_edge;
            self.session.send(Command::Resize {
                width: long_edge,
                height: long_edge,
            });
        }
        self.settle()?;
        let exact = self.until(|headless| {
            let pending = (headless.frame.as_ref()).is_some_and(|frame| frame.setup_pending);
            (!pending || headless.unrendered.is_some()).then_some(Ok(()))
        });
        if let Err(Failure::TimedOut) = exact {
            return Err(Failure::SetupPending);
        }
        exact?;
        if let Some(error) = self.unrendered.take() {
            return Err(Failure::Session(error));
        }
        let frame = (self.frame.as_ref())
            .filter(|frame| (frame.width, frame.height) == size)
            .ok_or(Failure::NoFrame)?;
        let pixels = frame
            .download(&self.gpu)
            .map_err(|error| Failure::Session(error.into()))?;
        Ok((pixels, frame.width, frame.height))
    }

    /// Waits until every command sent so far has been taken and what answers it has come:
    /// [`SETTLE`] twice, the second taken in a turn after the one the first was, so its
    /// answer comes after every event of that turn and the turns before it.
    fn settle(&mut self) -> Result<(), Failure> {
        for _ in 0..2 {
            let before = self.settled;
            self.session.send(SETTLE);
            self.until(|headless| (headless.settled > before).then_some(Ok(())))?;
        }
        Ok(())
    }

    /// The failure of the command numbered `command`, taken.
    fn failure(&mut self, command: u64) -> Option<Failure> {
        let at = self
            .failed
            .iter()
            .position(|(number, _)| *number == command)?;
        Some(Failure::Session(self.failed.swap_remove(at).1))
    }

    /// Takes in the session's events until `done` gives an answer, or the session ends
    /// or keeps none for [`WAIT`].
    fn until<T>(
        &mut self,
        mut done: impl FnMut(&mut Self) -> Option<Result<T, Failure>>,
    ) -> Result<T, Failure> {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(answer) = done(self) {
                return answer;
            }
            if Instant::now() >= deadline {
                return Err(Failure::TimedOut);
            }
            // The session wakes this as events arrive; a look now and then besides, should
            // its thread end without a word.
            let _ = self.wakes.recv_timeout(Duration::from_millis(200));
            for event in self.session.events() {
                self.take(event)?;
            }
        }
    }

    /// Keeps what `event` tells of the photo of the latest open.
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each event decided here by name (decision 119)"
    )]
    fn take(&mut self, event: Event) -> Result<(), Failure> {
        match event {
            Event::Opened(photo) => {
                if photo.open >= self.opened {
                    self.photo = Some(photo);
                }
            }
            Event::Values(values) => {
                if values.through >= self.opened {
                    self.values = Some(values);
                }
            }
            Event::History(history) => {
                if history.through >= self.opened {
                    self.history = Some(history);
                }
            }
            Event::Frame(frame) => {
                if frame.through >= self.opened {
                    self.frame = Some(frame);
                    self.unrendered = None;
                }
            }
            Event::Cache(_) => self.settled += 1,
            Event::Saved { through, .. } => self.saved = self.saved.max(through),
            Event::Failed(error) => return self.failed(error),
            // What no MCP tool reads, a geometry drag's placement among it (decision 181).
            Event::OpenPreview(_)
            | Event::Moved(_)
            | Event::Scopes(_)
            | Event::Readout(_)
            | Event::Picker { .. }
            | Event::PhotoMode { .. }
            | Event::Job { .. }
            | Event::Export { .. }
            | Event::ExportPreview { .. }
            | Event::Summary { .. }
            | Event::UpdateDownload { .. }
            | Event::TextChoices { .. }
            | Event::Library(_)
            | Event::Selection(_)
            | Event::View(_)
            | Event::Batch(_)
            | Event::Rating(_)
            | Event::Metadata(_)
            | Event::Rated { .. }
            | Event::Notice { .. } => {}
        }
        Ok(())
    }

    /// Keeps a failure by the command it answers; the session's end is the call's.
    fn failed(&mut self, error: SessionError) -> Result<(), Failure> {
        match error {
            SessionError::Open { open, error } => self.failed.push((open, *error)),
            SessionError::Refused { command, error } => self.failed.push((command, *error)),
            SessionError::Save { through, .. } | SessionError::NotSaved { through, .. } => {
                self.unsaved = Some((through, error));
            }
            SessionError::Stopped | SessionError::DeviceLost(_) | SessionError::Panicked(_) => {
                return Err(Failure::Session(error));
            }
            // A render's, the frame last published no longer the edit's.
            error => {
                tracing::warn!(target: "pipe", "{error}");
                self.frame = None;
                self.unrendered = Some(error);
            }
        }
        Ok(())
    }
}
