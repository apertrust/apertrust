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

//! A style on several photos (decision 109, `docs/history.md`, A batch on several photos):
//! one [`Command::ApplyStyle`] naming them, one batch id on every step of every photo it
//! changes. The active photo changes at once in the command's turn; the others by one
//! `apply-style` job, which reads each one's metadata and sidecar on its worker, applies the
//! style to its log by [`style_log`], the function the active photo's change goes through,
//! and hands the engine thread the file's XML, which alone knows which photo is open. An
//! edit copied from another photo, one [`Command::ApplyEdit`] naming them, is a batch the
//! same way, by an `apply-edit` job.
//!
//! A rating on several photos (decision 110), one [`Command::Rate`] naming them, is a batch
//! the same way, by a `rate` job reading no raw: each photo's fields set with a clock of the
//! batch's, darktable's copied in first where it has no sidecar, its log left as it is. It
//! is no step, so each photo's [`FieldRecord`] is kept with the batch, which takes it back,
//! but where the field changed since. The Metadata tool's fields on several photos, one
//! [`Command::SetMetadata`] naming them, are a batch the same way, by a `set-metadata` job.
//! Every photo is routed alike:
//!
//! - **open and live,** the result dropped and the style applied there as to the active
//!   photo ([`Engine::reach`]);
//! - **opening,** the job waiting, then reading the file again;
//! - **any other,** written over the file as read ([`super::Writer::write_over`]), read
//!   again where it changed since, twice more, then named as changing.
//!
//! A command on the edit while an earlier batch still has the active photo to come has that
//! batch applied to it first ([`Engine::catch_up`]), so each photo's batches land in the
//! order sent. One batch job runs at a time, the next waiting for the one before.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use apertrust_base::fs::file_name;
use apertrust_library::clock::wall_clock;
use apertrust_library::fields::{self as library_fields, FieldChange, Fields};
use apertrust_library::listing;
use apertrust_library::sidecar::VirtualCopy;
use apertrust_plugin::Operation;
use apertrust_tools::{Base, ProcessingTool, ToolValues};
use serde::{Deserialize, Serialize};

use super::fields::{self, Changed, FieldRecord};
use super::history::PhotoHistory;
use super::styles::{Applied, Batch, Moved, Style, style_log};
use super::{
    Command, Effect, Engine, Event, Inbox, Load, Open, Outbox, Over, Rating, RatingChange, Reads,
    SessionError, library,
};
use crate::history::{BatchId, Clock, Defaults, Log};
use crate::jobs::{self, Context, Failure, Interrupted, Job, Message};
use crate::sidecar::{self, Edits};

/// What a batch on several photos does to each, as its `Ended` names it: a style applied,
/// by its name (decision 109), an edit copied from another photo applied, by that photo's
/// file name, a rating set, or the Metadata tool's fields written, by their properties
/// (decision 110).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Batched {
    Style(String),
    Edit(String),
    Rating(RatingChange),
    Metadata(Vec<String>),
}

/// What a batch on several photos tells (decision 109): notices, apart from the session's
/// batches of commands, naming the batch by its id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum BatchEvent {
    /// A photo's change landed: the active photo's in the command's turn, another's as its
    /// write lands. `edit` is its edit's state after it, so a client marks the Browser's
    /// pencil and asks for its thumbnail again.
    Changed {
        batch: BatchId,
        photo: PathBuf,
        edit: library::EditState,
    },
    /// The batch ended, in the turn of the command numbered `command` where there was no
    /// job: how many photos it named, those it changed, those it skipped with why, and
    /// whether it was cancelled, which left the rest.
    Ended {
        command: u64,
        batch: BatchId,
        action: BatchAction,
        what: Batched,
        named: usize,
        changed: Vec<PathBuf>,
        skipped: Vec<(PathBuf, Skip)>,
        cancelled: bool,
        /// For a style applied in Replace mode that sets no Dynamic range, the photos it
        /// changed whose method the reset moved to the Default tone mapper's (decision
        /// 142); none otherwise.
        #[serde(default)]
        moved: Vec<MovedMethod>,
    },
}

/// A photo whose Dynamic range method a Replace's reset moved to the Default tone mapper's
/// (decision 142), each method by its id, as the Method row's options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovedMethod {
    pub photo: PathBuf,
    pub from: String,
    pub to: String,
}

/// What a batch did to its photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatchAction {
    /// The style applied.
    Applied,
    /// The batch taken back, by Undo.
    TakenBack,
    /// The batch put back, by Redo.
    PutBack,
}

/// Why a batch left a photo as it was, which a client names (decision 109).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Skip {
    /// Its raw is not on the disk, a cloud placeholder: no batch downloads it.
    NotOnDisk,
    /// Its raw, or its sidecar, cannot be read, or the raw is no 16-bit mosaic.
    Unreadable(String),
    /// Its edit opens for viewing only: a newer Apertrust's, one part of whose history
    /// cannot be read, or one on a camera card.
    ViewOnly(sidecar::ViewOnly),
    /// It refuses a value of the style, as an option it does not list.
    Refused(String),
    /// Its file kept changing between its read and its write.
    KeptChanging,
    /// Its write failed.
    Failed(String),
    /// Its history moved since the batch: its end is no longer on the batch's last step, for
    /// Undo, or its next step is not the batch's first, for Redo; the batch stays under its
    /// own steps (decision 109).
    ChangedSince,
}

/// A style, or a copied edit, as a batch keeps it while its job runs: what
/// [`Command::ApplyStyle`] or [`Command::ApplyEdit`] named.
#[derive(Debug, Clone)]
pub(super) struct Owned {
    pub(super) applied: Applied,
    pub(super) tools: Vec<(String, ToolValues)>,
}

impl Owned {
    fn style(&self) -> Style<'_> {
        Style {
            applied: &self.applied,
            tools: &self.tools,
        }
    }

    /// The command that applies it to the open photo alone, as the batch's.
    fn command(&self) -> Command {
        let tools = self.tools.clone();
        match &self.applied {
            Applied::Style { name, file, mode } => Command::ApplyStyle {
                name: name.clone(),
                file: file.clone(),
                mode: *mode,
                tools,
                photos: Vec::new(),
            },
            Applied::Copied { from } => Command::ApplyEdit {
                from: from.clone(),
                tools,
                photos: Vec::new(),
            },
        }
    }

    /// What its `Ended` names: the style by its name, a copied edit by its photo's file name.
    fn batched(&self) -> Batched {
        match &self.applied {
            Applied::Style { name, .. } => Batched::Style(name.clone()),
            Applied::Copied { from } => Batched::Edit(file_name(from).into_owned()),
        }
    }

    /// Whether it is an edit copied from another photo.
    fn copied(&self) -> bool {
        matches!(self.applied, Applied::Copied { .. })
    }
}

/// What a batch does to each of its photos: a style or a copied edit applied, a rating set,
/// or the Metadata tool's fields set, each by its property with what was typed, as
/// [`Command::SetMetadata`] names them.
#[derive(Debug, Clone)]
pub(super) enum Change {
    Style(Owned),
    Rate(RatingChange),
    Metadata(fields::MetadataSet),
}

impl Change {
    fn batched(&self) -> Batched {
        match self {
            Change::Style(style) => style.batched(),
            Change::Rate(change) => Batched::Rating(*change),
            Change::Metadata(set) => Batched::Metadata(set.properties()),
        }
    }

    /// Whether it sets fields, a rating's or the Metadata tool's, never a step: each
    /// photo's [`FieldRecord`] is kept with the batch, which moves it.
    fn sets_fields(&self) -> bool {
        matches!(self, Change::Rate(_) | Change::Metadata(_))
    }
}

/// Which photos a command naming photos reaches, as [`Engine::route_photos`] reads its
/// list against the open photo (decision 109). What each command does on each route is
/// its own: `Rate` and `SetMetadata` set the active photo directly on [`Self::Unnamed`]
/// and [`Self::Active`], `ApplyStyle` and `ApplyEdit` make even the active photo alone
/// named a batch; as the session ends, each takes its route as in a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PhotoRoute {
    /// None named: the active photo's own command.
    Unnamed,
    /// The active photo alone named, once or more.
    Active,
    /// Others named, the active photo among them (`active`) or not, or any named while none
    /// is open: a batch on the photos named.
    Batch { active: bool },
}

/// A batch on several photos while it lasts: its id and clock, what it does, the photos it
/// has still to reach, and what it did to those it reached.
pub(super) struct Pending {
    pub(super) batch: Batch,
    pub(super) change: Change,
    /// What it does to its photos: applies the style, or takes it back or puts it back.
    action: BatchAction,
    /// The number of the command that started it.
    command: u64,
    /// How many photos it names.
    count: usize,
    state: Mutex<Reached>,
}

/// What a batch has reached of its photos.
#[derive(Default)]
struct Reached {
    /// Not yet reached, in the order named.
    to_come: Vec<PathBuf>,
    changed: Vec<PathBuf>,
    skipped: Vec<(PathBuf, Skip)>,
    /// For a style applied in Replace mode, each photo whose method its reset moved to the
    /// Default tone mapper's, changed or not yet known to be.
    moved: Vec<(PathBuf, Moved)>,
    /// Its job, once the engine thread started it, which a take-back cancels while it runs:
    /// one batch job runs at a time.
    job: Option<jobs::JobId>,
    /// For the batch applying a style, its latest take-back or put-back, whose photos the
    /// next one moves.
    latest: Option<Arc<Pending>>,
    /// For a take-back or a put-back, the move before it, whose photos changed it moves,
    /// read again as it starts, after that one's job; let go as it starts or ends, so it
    /// holds no cycle with the batch's `latest`.
    from: Option<Arc<Pending>>,
    /// Set as its job ends, cancelled or not, or as it ends with no job: the photos not
    /// reached are left.
    ended: bool,
    /// Set as its job is cancelled: no photo is reached from then on but those whose write
    /// was handed over already.
    cancelled: bool,
    /// For a batch setting fields, each photo it set fields on, with the record that takes
    /// them back, or puts them back, and the photo's rating it left.
    rated: Vec<(PathBuf, FieldRecord, Rating)>,
    /// For a take-back or put-back of fields, each photo the engine thread handed the writer,
    /// with the length and hash of the bytes handed over, which tell a photo that opened on
    /// that write once it landed.
    handed: Vec<(PathBuf, u64, [u8; 32])>,
}

/// How a photo of a batch was reached.
enum Outcome {
    Changed,
    /// Left as it was: it held the batch already, or the style changes nothing.
    Unchanged,
    Skipped(Skip),
}

impl Pending {
    fn new(
        (batch, change, action): (Batch, Change, BatchAction),
        command: u64,
        photos: Vec<PathBuf>,
    ) -> Pending {
        let mut to_come: Vec<PathBuf> = Vec::new();
        for photo in photos {
            if !to_come.contains(&photo) {
                to_come.push(photo);
            }
        }
        Pending {
            batch,
            change,
            action,
            command,
            count: to_come.len(),
            state: Mutex::new(Reached {
                to_come,
                ..Reached::default()
            }),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Reached> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether it has `sidecar`'s photo still to reach, its job neither ended nor cancelled.
    fn to_come(&self, sidecar: &Path) -> Option<PathBuf> {
        let state = self.state();
        if state.ended || state.cancelled {
            return None;
        }
        (state.to_come.iter())
            .find(|photo| sidecar::path_for(photo) == sidecar)
            .cloned()
    }

    /// Whether it has ended.
    fn has_ended(&self) -> bool {
        self.state().ended
    }

    /// Its job is cancelled: it reaches no more photos, live or caught up.
    fn cancel(&self) {
        self.state().cancelled = true;
    }

    /// Its job, once started.
    #[cfg(test)]
    pub(super) fn job(&self) -> Option<jobs::JobId> {
        self.state().job
    }

    /// A take-back's or a put-back's photos, those the move before it changed, as it starts,
    /// that move's job having ended ([`Self::join`]).
    fn take_from(&self) {
        let Some(from) = self.state().from.take() else {
            return;
        };
        self.join(&from, None);
    }

    /// A take-back's or a put-back's photo of `sidecar`, where the move before it changed it
    /// and this one has not reached it, to come before it starts, with a rating's record of
    /// it: as [`Self::take_from`] takes it, without letting that move go, whose job may
    /// still be writing its other photos.
    fn inherit(&self, sidecar: &Path) {
        let Some(from) = self.state().from.clone() else {
            return;
        };
        self.join(&from, Some(sidecar));
    }

    /// The photos of `from`, the move before this take-back or put-back, that this one
    /// moves, those of `sidecar` alone where given, with a rating's records of them: each
    /// `from` changed and, where `from` moved the batch the same way, each whose write failed
    /// or kept changing, tried again, and, once it has ended, each a cancel left it short of
    /// (decision 109). Where it moved the same way, those it changed are left as this one
    /// would leave them, so they count as reached. A photo this one has reached or has to
    /// come already is left as it is.
    fn join(&self, from: &Pending, sidecar: Option<&Path>) {
        let same = from.action == self.action;
        let ours = |photo: &Path| sidecar.is_none_or(|sidecar| sidecar::path_for(photo) == sidecar);
        let (changed, retried, rated) = {
            let from = from.state();
            let changed: Vec<PathBuf> = (from.changed.iter())
                .filter(|photo| ours(photo))
                .cloned()
                .collect();
            let retried: Vec<PathBuf> = (from.skipped.iter())
                .filter(|(photo, skip)| {
                    same && ours(photo) && matches!(skip, Skip::Failed(_) | Skip::KeptChanging)
                })
                .map(|(photo, _)| photo.clone())
                .chain(
                    (from.to_come.iter())
                        .filter(|photo| same && from.ended && ours(photo))
                        .cloned(),
                )
                .collect();
            let rated: Vec<_> = (from.rated.iter())
                .filter(|(photo, ..)| ours(photo))
                .cloned()
                .collect();
            (changed, retried, rated)
        };
        let mut state = self.state();
        for kept in rated {
            if !state.rated.iter().any(|(photo, ..)| *photo == kept.0) {
                state.rated.push(kept);
            }
        }
        let photos = (changed.into_iter().map(|photo| (photo, same)))
            .chain(retried.into_iter().map(|photo| (photo, false)));
        for (photo, left) in photos {
            let known = state.changed.contains(&photo)
                || state.skipped.iter().any(|(skipped, _)| *skipped == photo)
                || state.to_come.contains(&photo);
            match (known, left) {
                (true, _) => {}
                (false, true) => state.changed.push(photo),
                (false, false) => state.to_come.push(photo),
            }
        }
    }

    /// Keeps the method a Replace's reset moved `photo`'s Dynamic range to, in place of one
    /// kept before.
    fn keep_moved(&self, photo: &Path, moved: Moved) {
        let mut state = self.state();
        state.moved.retain(|(kept, _)| kept != photo);
        state.moved.push((photo.to_owned(), moved));
    }

    /// Keeps `record`, a rating's on `photo`, and the rating it left, `rating`, for the
    /// batch's moves on it, in place of one kept before.
    fn keep_rated(&self, photo: &Path, record: FieldRecord, rating: Rating) {
        let mut state = self.state();
        state.rated.retain(|(kept, ..)| kept != photo);
        state.rated.push((photo.to_owned(), record, rating));
    }

    /// The record this rating's batch keeps for `photo` put on its fields, `entries`: each
    /// field as it was before the batch, or with `redo` as the batch left it, at `clock`,
    /// where it still holds the value and the clock the batch left (decision 110). The record and the
    /// rating as it left them, which the caller keeps once they are the photo's; none where
    /// the batch keeps no record of the photo or every field changed since.
    fn put_rated(
        &self,
        photo: &Path,
        copy: &mut VirtualCopy,
        redo: bool,
        clock: Clock,
    ) -> Option<(FieldRecord, Rating)> {
        let mut record = self.rated(photo)?;
        (record.put(copy, (!redo, true), clock)).then(|| (record, Rating::of(&copy.fields)))
    }

    /// The record a rating's batch keeps for `photo`, if any.
    fn rated(&self, photo: &Path) -> Option<FieldRecord> {
        let state = self.state();
        (state.rated.iter()).find_map(|(kept, record, _)| (kept == photo).then(|| record.clone()))
    }

    /// Keeps the length and hash of `xml`, handed to the writer for `photo`, in place of
    /// those kept before.
    fn keep_handed(&self, photo: &Path, xml: &str) {
        let hash = apertrust_library::index::hash(xml.as_bytes());
        let mut state = self.state();
        state.handed.retain(|(kept, ..)| kept != photo);
        state
            .handed
            .push((photo.to_owned(), xml.len() as u64, hash));
    }

    /// The length and hash of the bytes last handed to the writer for `photo`, if any.
    fn handed(&self, photo: &Path) -> Option<(u64, [u8; 32])> {
        let state = self.state();
        (state.handed.iter()).find_map(|(kept, len, hash)| (kept == photo).then_some((*len, *hash)))
    }

    /// The rating a rating's batch left on `photo`, if any.
    fn rating_of(&self, photo: &Path) -> Option<Rating> {
        if !matches!(self.change, Change::Rate(_)) {
            return None;
        }
        let state = self.state();
        (state.rated.iter()).find_map(|(kept, _, rating)| (kept == photo).then_some(*rating))
    }

    /// Records `photo` reached, `outcome` how, once: whether it was still to come.
    fn reach(&self, photo: &Path, outcome: Outcome) -> bool {
        let mut state = self.state();
        let Some(at) = state.to_come.iter().position(|kept| kept == photo) else {
            return false;
        };
        state.to_come.remove(at);
        match outcome {
            Outcome::Changed => state.changed.push(photo.to_owned()),
            Outcome::Unchanged => {}
            Outcome::Skipped(skip) => state.skipped.push((photo.to_owned(), skip)),
        }
        true
    }

    /// It ends, cancelled or not, the photos not reached left: its `Ended`, once, `None`
    /// where it has ended already.
    fn end(&self, cancelled: bool) -> Option<Event> {
        let mut state = self.state();
        if state.ended {
            return None;
        }
        state.ended = true;
        state.from = None;
        // Those the batch changed, which a skipped photo is not.
        let moved = (state.moved.iter())
            .filter(|(photo, _)| state.changed.contains(photo))
            .map(|(photo, moved)| MovedMethod {
                photo: photo.clone(),
                from: moved.from.to_owned(),
                to: moved.to.to_owned(),
            })
            .collect();
        Some(Event::Batch(BatchEvent::Ended {
            command: self.command,
            batch: self.batch.id,
            action: self.action,
            what: self.change.batched(),
            named: self.count,
            changed: state.changed.clone(),
            skipped: state.skipped.clone(),
            cancelled,
            moved,
        }))
    }
}

/// What a job's worker hands the engine thread for a photo of its batch: the file's XML it
/// built from the file it read, and that file's stamp.
pub(crate) struct Route {
    pending: Arc<Pending>,
    photo: PathBuf,
    xml: String,
    read: Option<sidecar::FileStamp>,
    answer: mpsc::Sender<Routed>,
}

#[cfg(test)]
impl Route {
    /// The photo it hands over.
    pub(super) fn photo(&self) -> &Path {
        &self.photo
    }

    /// The file's XML it would write.
    pub(super) fn xml(&self) -> &str {
        &self.xml
    }
}

/// How the engine thread routed a photo of a batch.
enum Routed {
    /// It is open and live: the batch applied there, or not, and recorded.
    Live,
    /// It is opening: the job reads it again once it is live or its open has ended.
    Opening,
    /// Handed to the edit writer, over the file as read.
    Handed(mpsc::Receiver<Over>),
}

/// How many batches on several photos the session remembers for their Undo across photos,
/// the latest (decision 109).
const REMEMBERED: usize = 64;

/// How long a job waits before it looks again at a photo that is opening.
const OPENING_WAIT: Duration = Duration::from_millis(20);

/// How many times a photo's file is read before it is named as changing: once, and twice
/// more after a write found it changed (decision 109).
const TRIES: usize = 3;

/// The batches on several photos the session holds: those whose jobs have not ended, the
/// latest remembered for their Undo, the photos their jobs handed over, and the batch the
/// active photo's change is part of while one is applied.
#[derive(Default)]
pub(super) struct State {
    /// The batch a style on several photos gives the active photo's change, while it is
    /// applied.
    pub(super) batching: Option<Batch>,
    /// The method the style the active photo's change applied moved its Dynamic range to,
    /// read once the change is made.
    pub(super) moved: Option<Moved>,
    /// The batches on several photos whose jobs have not ended, in the order sent.
    pub(super) pending: Vec<Arc<Pending>>,
    /// The latest batches applied on several photos, for their Undo across photos.
    pub(super) remembered: VecDeque<Arc<Pending>>,
    /// The batches' photos their jobs handed the engine thread, to route.
    pub(super) routes: Vec<Route>,
}

impl Engine {
    /// [`Command::ApplyStyle`], [`Command::ApplyEdit`] or [`Command::Rate`] naming `photos`,
    /// `change` what it does, the command numbered [`Self::applied`]: one batch drawn, its
    /// clock the wall clock now; the active photo, where named, changed at once, a refusal
    /// skipping it rather than the command; the others by one `apply-style`, `apply-edit` or
    /// `rate` job; the batch's `Ended` now where there is no job. Refused whole while the
    /// active photo opens ([`Self::may_batch`]); a gesture under way ends first.
    pub(super) fn batch_to(
        &mut self,
        change: Change,
        photos: Vec<PathBuf>,
        events: &mut Vec<Event>,
    ) -> Result<Effect, SessionError> {
        self.may_batch()?;
        let id = (self.open.as_ref()).map_or_else(
            || Log::default().new_batch(),
            |open| open.history.new_batch(),
        );
        let batch = Batch {
            id,
            wall: wall_clock(),
        };
        let what = (batch, change, BatchAction::Applied);
        let pending = Arc::new(Pending::new(what, self.applied, photos));
        // Remembered for its Undo across photos, the latest kept.
        let forgotten = match self.batches.remembered.len() == REMEMBERED {
            true => self
                .batches
                .remembered
                .pop_front()
                .map(|forgotten| forgotten.batch.id),
            false => None,
        };
        self.batches.remembered.push_back(Arc::clone(&pending));
        let active = self.open.as_ref().map(|open| open.sidecar.path.clone());
        let mut effect = Effect::default();
        match active.as_deref().and_then(|active| pending.to_come(active)) {
            Some(photo) => effect = self.reach(&pending, &photo, events),
            None => self.end_gesture(),
        }
        if pending.state().to_come.is_empty() {
            events.extend(pending.end(false));
        } else {
            self.batches.pending.push(pending);
            events.extend(self.start_waiting());
        }
        // Undo or Redo over the batch forgotten names one photo now: told after the turn's
        // values.
        self.tell_again_over(forgotten.as_slice());
        Ok(effect)
    }

    /// The batches still to end as the session ends, so a Metadata draft or a style sent
    /// as the app quits reaches every photo it names (decisions 109 and 110): each applying
    /// its change, a style, a copied edit, a rating or the Metadata tool's fields, whose job
    /// the client did not cancel, carried out, whether a turn started it or the end did
    /// (`Engine::apply_edits`, which stops one taken back then, [`Self::stop_batch`]), each
    /// photo its job hands over routed as a turn routes it, written over its file as read,
    /// no photo open by now; a batch's move, its take-back or put-back, cancelled first, as
    /// the jobs' end cancels any job it can. The photos handed over and not routed then are
    /// dropped, their workers hearing the engine stopped (decision 109).
    pub(super) fn carry_out_batches(&mut self, inbox: &mpsc::Receiver<Inbox>) {
        let carried = |pending: &Pending| {
            pending.action == BatchAction::Applied && !pending.state().cancelled
        };
        for pending in self.batches.pending.clone() {
            if carried(&pending) {
                continue;
            }
            // One not yet started ends here, as a cancel while queued ends it.
            let job = pending.state().job;
            match job {
                Some(job) => {
                    let _ = self.cancel_job(job);
                }
                None => {
                    let _ = pending.end(true);
                }
            }
        }
        while self.batches.pending.iter().any(|pending| carried(pending)) {
            match inbox.recv_timeout(crate::compute::POLL_INTERVAL) {
                Ok(Inbox::Route(route)) => self.batches.routes.push(*route),
                Ok(Inbox::Task(waiting)) => self.jobs.background.add(waiting),
                _ => {}
            }
            // What they tell goes nowhere: the client has gone.
            self.take_routes();
            self.start_waiting();
            self.jobs.step(&self.gpu);
        }
        self.batches.routes.clear();
    }

    /// [`Command::ApplyStyle`] or [`Command::ApplyEdit`] naming `photos`, in a turn or as
    /// the session ends, `applied` and `tools` what it applies: an earlier batch still to
    /// reach the active photo applied to it first ([`Self::catch_up`]), then the batch
    /// ([`Self::batch_to`]), what both did to it.
    pub(super) fn style_batch(
        &mut self,
        (applied, tools): (Applied, Vec<(String, ToolValues)>),
        photos: Vec<PathBuf>,
        events: &mut Vec<Event>,
    ) -> Result<Effect, SessionError> {
        let caught = self.catch_up(None, events);
        let style = Owned { applied, tools };
        let mut effect = self.batch_to(Change::Style(style), photos, events)?;
        effect.render |= caught.render;
        effect.save |= caught.save;
        Ok(effect)
    }

    /// Which photos a command naming `photos` reaches (decision 109): none named, the
    /// active photo alone, or a batch, the open photo among its photos or not. A photo is
    /// the open one where its sidecar is the open photo's.
    pub(super) fn route_photos(&self, photos: &[PathBuf]) -> PhotoRoute {
        let open = self.open.as_ref().map(|open| &open.sidecar.path);
        let active = |photo: &PathBuf| Some(&sidecar::path_for(photo)) == open;
        if photos.is_empty() {
            PhotoRoute::Unnamed
        } else if photos.iter().all(active) {
            PhotoRoute::Active
        } else {
            let active = photos.iter().any(active);
            PhotoRoute::Batch { active }
        }
    }

    /// Whether a batch on several photos may start: refused whole while the active photo
    /// opens ([`SessionError::NotLive`]), as any command on the edit.
    pub(super) fn may_batch(&self) -> Result<(), SessionError> {
        match self.opening {
            Some(_) => Err(SessionError::NotLive),
            None => Ok(()),
        }
    }

    /// Every earlier batch that still has the active photo to come applied to it, in the
    /// order sent, before a command on its edit (decision 109), but those of the batch `but`,
    /// which the command takes back; what they did to it. A take-back or a put-back not yet
    /// started has the photo to come where the move before it changed it, as it will once
    /// it starts ([`Pending::inherit`]), so a move made while that one's job still wrote the
    /// photo lands before the command too.
    pub(super) fn catch_up(&mut self, but: Option<BatchId>, events: &mut Vec<Event>) -> Effect {
        self.catch_up_where(|pending| Some(pending.batch.id) != but, events)
    }

    /// As the session ends, before the open photo is saved and closed: a take-back or
    /// put-back of fields (a rating or the Metadata tool's) still queued behind another
    /// job, which the end cancels, taken on the open photo from the record the batch kept,
    /// as its job's route would take it live. Left to the job, the open photo would keep
    /// the value the batch moved. Every other batch is carried out by its job, written over
    /// the file once the photo is closed ([`Self::carry_out_batches`]).
    pub(super) fn catch_up_field_moves(&mut self, events: &mut Vec<Event>) -> Effect {
        self.catch_up_where(
            |pending| pending.action != BatchAction::Applied && pending.change.sets_fields(),
            events,
        )
    }

    /// [`Self::catch_up`] for the batches `wanted` names.
    fn catch_up_where(
        &mut self,
        wanted: impl Fn(&Pending) -> bool,
        events: &mut Vec<Event>,
    ) -> Effect {
        let mut effect = Effect::default();
        if self.opening.is_some() {
            return effect;
        }
        let Some(active) = self.open.as_ref().map(|open| open.sidecar.path.clone()) else {
            return effect;
        };
        for pending in self.batches.pending.clone() {
            if !wanted(&pending) {
                continue;
            }
            pending.inherit(&active);
            if let Some(photo) = pending.to_come(&active) {
                let reached = self.reach_live(&pending, &photo, events);
                effect.render |= reached.render;
                effect.save |= reached.save;
            }
        }
        effect
    }

    /// The batch `pending` reached on the open photo, `photo`, as its action says: applied,
    /// or taken back or put back.
    fn reach_live(
        &mut self,
        pending: &Arc<Pending>,
        photo: &Path,
        events: &mut Vec<Event>,
    ) -> Effect {
        match pending.action {
            BatchAction::Applied => self.reach(pending, photo, events),
            BatchAction::TakenBack => self.move_live(pending, photo, false, events),
            BatchAction::PutBack => self.move_live(pending, photo, true, events),
        }
    }

    /// The batch `pending` applied to the open photo, `photo`, as the active photo's change
    /// is, and recorded.
    fn reach(&mut self, pending: &Arc<Pending>, photo: &Path, events: &mut Vec<Event>) -> Effect {
        match &pending.change {
            Change::Style(style) => self.reach_style(pending, style, photo, events),
            Change::Rate(change) => self.reach_fields(pending, photo, events, |engine| {
                engine.rate(*change, Instant::now())
            }),
            Change::Metadata(set) => self.reach_fields(pending, photo, events, |engine| {
                engine.set_metadata(set, Instant::now())
            }),
        }
    }

    /// The style `style` of the batch `pending` applied to the open photo, `photo`: left as
    /// it is where its log holds the batch already, skipped and named where it is open for
    /// viewing only or refuses a value of the style.
    fn reach_style(
        &mut self,
        pending: &Arc<Pending>,
        style: &Owned,
        photo: &Path,
        events: &mut Vec<Event>,
    ) -> Effect {
        let holds = (self.open.as_ref()).is_some_and(|open| {
            let steps = open.history.log().steps();
            steps
                .iter()
                .any(|step| step.batch == Some(pending.batch.id))
        });
        // Only this batch writes its id: it changed the photo already.
        if holds {
            if pending.reach(photo, Outcome::Changed) {
                events.push(Event::Batch(BatchEvent::Changed {
                    batch: pending.batch.id,
                    photo: photo.to_owned(),
                    edit: library::EditState::Edited,
                }));
            }
            return Effect::default();
        }
        // The picker's tool before, turned off below only where the style changes it.
        let picker_before = self.picker_tool_state();
        self.batches.batching = Some(pending.batch);
        self.batches.moved = None;
        let applied = self.apply_edit(style.command(), Instant::now());
        self.batches.batching = None;
        let moved = self.batches.moved.take();
        let (outcome, effect) = match applied {
            Ok(effect) => {
                let changed = (self.open.as_ref()).is_some_and(|open| {
                    let steps = open.history.log().steps();
                    steps
                        .iter()
                        .any(|step| step.batch == Some(pending.batch.id))
                });
                match changed {
                    true => (Outcome::Changed, effect),
                    false => (Outcome::Unchanged, effect),
                }
            }
            Err(SessionError::ViewOnly(view_only)) => (
                Outcome::Skipped(Skip::ViewOnly(view_only)),
                Effect::default(),
            ),
            Err(error) => {
                let refused = Skip::Refused(error.to_string());
                (Outcome::Skipped(refused), Effect::default())
            }
        };
        if matches!(outcome, Outcome::Changed) {
            if let Some(moved) = moved {
                pending.keep_moved(photo, moved);
            }
            events.push(Event::Batch(BatchEvent::Changed {
                batch: pending.batch.id,
                photo: photo.to_owned(),
                edit: library::EditState::Edited,
            }));
            if let Some((tool, before)) = picker_before
                && self
                    .picker_tool_state()
                    .is_some_and(|(_, now)| now != before)
            {
                self.picker_tool_changed(Some(tool), events);
            }
        }
        pending.reach(photo, outcome);
        effect
    }

    /// The fields of the batch `pending` set on the open photo, `photo`, by `set`, as
    /// [`Command::Rate`] or [`Command::SetMetadata`] sets them, its record in the batch,
    /// which keeps a copy for the photo's moves once it has closed: left as it is where it
    /// holds the batch's record already, skipped and named where it is open for viewing
    /// only.
    fn reach_fields(
        &mut self,
        pending: &Arc<Pending>,
        photo: &Path,
        events: &mut Vec<Event>,
        set: impl FnOnce(&mut Engine) -> Result<bool, SessionError>,
    ) -> Effect {
        let id = pending.batch.id;
        let holds =
            (self.open.as_ref()).is_some_and(|open| open.history.field_record(id).is_some());
        if !holds {
            self.batches.batching = Some(pending.batch);
            let rated = set(self);
            self.batches.batching = None;
            let skipped = match rated {
                Ok(true) => None,
                Ok(false) => Some(Outcome::Unchanged),
                Err(SessionError::ViewOnly(view_only)) => {
                    Some(Outcome::Skipped(Skip::ViewOnly(view_only)))
                }
                Err(error) => Some(Outcome::Skipped(Skip::Refused(error.to_string()))),
            };
            if let Some(outcome) = skipped {
                pending.reach(photo, outcome);
                return Effect::default();
            }
        }
        if !self.keep_open_record(pending, photo) {
            return Effect::default();
        }
        if pending.reach(photo, Outcome::Changed) {
            events.push(self.moved_event(pending, photo));
        }
        Effect {
            save: true,
            ..Effect::default()
        }
    }

    /// Keeps the open photo's record of `pending`'s batch, as its reach or its own Undo or
    /// Redo left it, and its rating, for the batch's moves on it, `photo`, once it has
    /// closed: whether it holds one.
    fn keep_open_record(&self, pending: &Pending, photo: &Path) -> bool {
        let open = self.open.as_ref();
        let held = open.and_then(|open| {
            let record = open.history.field_record(pending.batch.id)?;
            Some((record, open.rating()))
        });
        let Some((record, rating)) = held else {
            return false;
        };
        pending.keep_rated(photo, record, rating);
        true
    }

    /// The job `job` cancelled: the batch it runs, if any, reaches no more photos.
    pub(super) fn batch_cancelled(&mut self, job: jobs::JobId) {
        for pending in &self.batches.pending {
            if pending.state().job == Some(job) {
                pending.cancel();
            }
        }
    }

    /// The batches waiting, started one at a time in the order sent, by the engine thread so
    /// none holds a job's worker while it waits (decision 109): the ended ones let go, and
    /// where none runs the first waiting started, a take-back's photos read as it starts, or
    /// ended at once where none is left to reach. Its `Ended` where it ends so, and the
    /// history told again where a batch ended, its Undo naming how many photos it changed.
    /// Outside a turn's commands: within them, [`Self::start_waiting`].
    pub(super) fn start_batches(&mut self) -> Vec<Event> {
        let mut events = self.start_waiting();
        events.extend(self.history_event());
        events
    }

    /// [`Self::start_batches`] within a turn's commands: the history marked to be told
    /// again, which the turn tells after its values.
    fn start_waiting(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        // The batches that ended, by id, as they are let go.
        let mut ended: Vec<BatchId> = Vec::new();
        self.batches.pending.retain(|pending| {
            let gone = pending.has_ended();
            if gone {
                ended.push(pending.batch.id);
            }
            !gone
        });
        while let Some(first) = self.batches.pending.first().cloned() {
            let job = first.state().job;
            if let Some(job) = job {
                // Gone without its end, cancelled while queued or its body panicking: ended
                // here, so the batches after it start.
                if self.jobs.control.state(job).is_none() {
                    events.extend(first.end(true));
                    ended.push(first.batch.id);
                    self.batches.pending.remove(0);
                    continue;
                }
                break;
            }
            first.take_from();
            if first.state().to_come.is_empty() {
                events.extend(first.end(false));
                ended.push(first.batch.id);
                self.batches.pending.remove(0);
                continue;
            }
            self.batch_job(first);
            break;
        }
        // Undo or Redo over one that ended names another count of photos.
        self.tell_again_over(&ended);
        events
    }

    /// The history marked to be told again where the open photo's Undo or Redo moves over
    /// one of `batches`, whose count of photos changed: one that ended, or one no longer
    /// remembered.
    fn tell_again_over(&mut self, batches: &[BatchId]) {
        let moving = |open: &Open| {
            let over = [
                open.history.batch_moving(false),
                open.history.batch_moving(true),
            ];
            over.into_iter()
                .flatten()
                .any(|batch| batches.contains(&batch))
        };
        if let Some(open) = &mut self.open
            && moving(open)
        {
            open.history.tell_again();
        }
    }

    /// The batch's job, `apply-style`, `apply-edit` or `undo-batch` on `UserForeground`,
    /// cancellable and quiet.
    fn batch_job(&mut self, pending: Arc<Pending>) {
        let run = Run {
            pending: Arc::clone(&pending),
            load: Arc::clone(&self.load),
            operations: self.operations,
            tools: self.tools.clone(),
            retired: self.retired,
            defaults: self.defaults(),
            build: self.build.clone(),
            reads: self.writer.reads(),
            inbox: self.jobs.inbox.clone(),
            outbox: self.jobs.outbox.clone(),
        };
        let job = (self.jobs).add(run.pending.command, jobs::Queue::UserForeground, |_| {
            job(run)
        });
        pending.state().job = Some(job);
    }

    /// How many photos Undo, or Redo where `redo`, would move the remembered batch `batch`
    /// on, for the `History` fact's `Move::Steps::photos`: those its latest move left it on,
    /// a put-back's for Undo or a take-back's for Redo, else those applying it changed;
    /// while that runs, those it changed and those still to come, once ended those it
    /// changed. `None` for one the session does not remember.
    pub(super) fn batch_photos(&self, batch: BatchId, redo: bool) -> Option<usize> {
        let pending = (self.batches.remembered.iter()).find(|pending| pending.batch.id == batch)?;
        let wanted = match redo {
            true => BatchAction::TakenBack,
            false => BatchAction::PutBack,
        };
        let latest = (pending.state().latest.clone()).filter(|latest| latest.action == wanted);
        let source = latest.unwrap_or_else(|| Arc::clone(pending));
        let state = source.state();
        Some(match state.ended {
            true => state.changed.len(),
            false => state.changed.len() + state.to_come.len(),
        })
    }

    /// The remembered batch `batch`, none for one the session does not remember.
    fn remembered_batch(&self, batch: BatchId) -> Option<Arc<Pending>> {
        (self.batches.remembered.iter())
            .find(|pending| pending.batch.id == batch)
            .cloned()
    }

    /// The batch on several photos the open photo's Undo, or Redo where `redo` is
    /// `Some(true)`, moves over, and whether it is Redo; none for another command, `redo`
    /// `None`, or where it moves over none. A change not yet a step, a gesture's among
    /// them, made one first, as the move would, so what it moves over is read as it will
    /// move (decision 109).
    pub(super) fn batch_crossing(&mut self, redo: Option<bool>) -> Option<(BatchId, bool)> {
        let redo = redo?;
        if !self.batches.remembered.is_empty() {
            self.step_pending();
        }
        let open = self.open.as_ref()?;
        Some((open.history.batch_moving(redo)?, redo))
    }

    /// After the open photo's Undo, or Redo where `redo`, moved over the batch `batch`: one
    /// the session remembers moved on its other photos too (decision 109).
    pub(super) fn batch_crossed(&mut self, batch: BatchId, redo: bool, events: &mut Vec<Event>) {
        let Some(pending) = self.remembered_batch(batch) else {
            return;
        };
        let active = self.open.as_ref().map(|open| open.sidecar.path.clone());
        let active = active.as_deref().map(|active| (active, true));
        self.move_others(&pending, redo, active, events);
    }

    /// As the session ends, which starts no move of a batch: the remembered batch `batch`,
    /// which the open photo's Undo or Redo moved over, stopped on its other photos as a
    /// move in a turn stops it first ([`Self::stop_latest`]), so the end carries it out on
    /// no photo it has not reached (decision 109).
    pub(super) fn stop_batch(&mut self, batch: BatchId) {
        if let Some(pending) = self.remembered_batch(batch) {
            self.stop_latest(&pending, &mut Vec::new());
        }
    }

    /// [`Command::UndoBatch`] in a turn: the remembered batch `batch` taken back on the
    /// active photo ([`Self::undo_batch_active`]), then on its other photos still on it by
    /// an `undo-batch` job, an active photo still opening among them, routed once live; one
    /// the session does not remember refused.
    pub(super) fn undo_batch(
        &mut self,
        batch: BatchId,
        events: &mut Vec<Event>,
    ) -> Result<Effect, SessionError> {
        let pending = (self.remembered_batch(batch)).ok_or(SessionError::UnknownBatch { batch })?;
        let (effect, done) = self.undo_batch_active(&pending, events)?;
        let done = (done.as_ref()).map(|(active, moved)| (active.as_path(), *moved));
        self.move_others(&pending, false, done, events);
        Ok(effect)
    }

    /// [`Command::UndoBatch`] sent as the session ends, which starts no move of a batch:
    /// the remembered batch `batch` taken back on the active photo as in a turn, then
    /// stopped on its other photos ([`Self::stop_latest`]), so the end carries it out on no
    /// photo it has not reached (decision 109); a batch of fields its own Undo no longer
    /// moves on the active photo taken back there from the record the batch kept, as the
    /// job's route takes it live ([`Self::move_live`]), and the take-back ended; one the
    /// session does not remember refused.
    pub(super) fn undo_batch_ending(&mut self, batch: BatchId) -> Result<Effect, SessionError> {
        let pending = (self.remembered_batch(batch)).ok_or(SessionError::UnknownBatch { batch })?;
        let events = &mut Vec::new();
        let (mut effect, done) = self.undo_batch_active(&pending, events)?;
        let moving = self.next_move(&pending, false, events);
        // A photo of fields its own Undo did not move, changed since in its edit: taken back
        // here, as no job will.
        if let Some((active, false)) = &done
            && pending.change.sets_fields()
            && let Some(photo) = moving.to_come(active)
        {
            let moved = self.move_live(&moving, &photo, false, events);
            effect.render |= moved.render;
            effect.save |= moved.save;
        }
        events.extend(moving.end(true));
        Ok(effect)
    }

    /// The batch `pending` taken back on the active photo: any other batch still to reach
    /// it applied to it first, then, once live, its own Undo where that would take it back
    /// and it is not open for viewing only; what that did, and the active photo's sidecar
    /// where the batch changed it, with whether its Undo moved over the batch.
    fn undo_batch_active(
        &mut self,
        pending: &Arc<Pending>,
        events: &mut Vec<Event>,
    ) -> Result<(Effect, Option<(PathBuf, bool)>), SessionError> {
        let batch = pending.batch.id;
        // Any other batch still to reach the active photo applied to it first, never this one.
        let caught = self.catch_up(Some(batch), events);
        // Still opening, it is the job's: no command on the edit is taken before it is live.
        let live = self.open.as_ref().filter(|_| self.opening.is_none());
        let active = live.map(|open| open.sidecar.path.clone());
        let on_active = (active.as_deref()).is_some_and(|active| {
            let state = pending.state();
            (state.changed.iter()).any(|photo| sidecar::path_for(photo) == active)
        });
        if on_active {
            self.step_pending();
        }
        // A view-only photo refuses its Undo: skipped and named, as the job names others.
        let moves = on_active
            && (self.open.as_ref())
                .is_some_and(|o| o.view_only.is_none() && o.history.moves_batch(batch, false));
        let mut effect = match moves {
            true => self.apply_edit(Command::Undo, Instant::now())?,
            false => Effect::default(),
        };
        effect.render |= caught.render;
        effect.save |= caught.save;
        let done = active.filter(|_| on_active).map(|active| (active, moves));
        Ok((effect, done))
    }

    /// The remembered batch `pending` taken back, or put back where `redo`, on its photos
    /// but `active`, the active photo's sidecar where it is among them and whether its own
    /// move moved over the batch, one that did not skipped as open for viewing only or as
    /// changed since: its `apply-style` job cancelled first where it still runs, then an
    /// `undo-batch` job, after it, over the photos it changed, the batch's `Ended` naming
    /// the active photo among them. With no other photo, the `Ended` comes now.
    pub(super) fn move_others(
        &mut self,
        pending: &Arc<Pending>,
        redo: bool,
        active: Option<(&Path, bool)>,
        events: &mut Vec<Event>,
    ) {
        let moving = self.next_move(pending, redo, events);
        // A photo of fields its own move did not move, opened since in a session of its own
        // or changed since in its edit: left to the job, whose route reaches it live from the
        // record the batch kept.
        let rating = pending.change.sets_fields();
        if let Some((active, moved)) = active
            && let Some(photo) = moving.to_come(active)
        {
            let view_only = self.open.as_ref().and_then(|open| open.view_only.clone());
            let outcome = match (moved, view_only) {
                (true, _) => Some(Outcome::Changed),
                (false, Some(view_only)) => Some(Outcome::Skipped(Skip::ViewOnly(view_only))),
                (false, None) if rating => None,
                (false, None) => Some(Outcome::Skipped(Skip::ChangedSince)),
            };
            if let Some(outcome) = outcome {
                moving.reach(&photo, outcome);
            }
            if moved {
                // A rating's record as the photo's own Undo or Redo left it.
                self.keep_open_record(&moving, &photo);
                events.push(self.moved_event(&moving, &photo));
            }
        }
        // Started by the engine thread once the batches before it end, its batch's job among
        // them.
        self.batches.pending.push(moving);
        events.extend(self.start_waiting());
    }

    /// The batch `pending`'s next move, a take-back, or a put-back where `redo`, its latest
    /// stopped first ([`Self::stop_latest`]): to come on the photos that one changed, with a
    /// rating's records of them, as [`Pending::join`] takes them, and the batch's latest
    /// from now; not yet started.
    fn next_move(
        &mut self,
        pending: &Arc<Pending>,
        redo: bool,
        events: &mut Vec<Event>,
    ) -> Arc<Pending> {
        // The batch's latest move, whose changed photos this one moves, and where it moved
        // the batch the same way those whose write failed or kept changing: a photo an Undo
        // skipped is none Redo puts back.
        let source = self.stop_latest(pending, events);
        let action = match redo {
            true => BatchAction::PutBack,
            false => BatchAction::TakenBack,
        };
        // The photos it reached so far, with a rating's records, which it moves; a running
        // job's are read again as this one's job starts, after it.
        let what = (pending.batch, pending.change.clone(), action);
        let mut moving = Pending::new(what, self.applied, Vec::new());
        moving.count = pending.count;
        moving.join(&source, None);
        moving.state().from = Some(source);
        let moving = Arc::new(moving);
        pending.state().latest = Some(Arc::clone(&moving));
        moving
    }

    /// The batch `pending`'s latest move, its applying or a take-back or put-back since,
    /// stopped where it has not ended, as a move of the batch stops it first: its job
    /// cancelled where it runs, and one still waiting ended, so it never starts; that move.
    fn stop_latest(&mut self, pending: &Arc<Pending>, events: &mut Vec<Event>) -> Arc<Pending> {
        let source = (pending.state().latest.clone()).unwrap_or_else(|| Arc::clone(pending));
        let (job, ended) = {
            let state = source.state();
            (state.job, state.ended)
        };
        match job {
            Some(job) if !ended => {
                self.jobs.control.cancel(job);
                source.cancel();
            }
            // Still waiting: it never starts.
            None if !ended => events.extend(source.end(true)),
            _ => {}
        }
        source
    }

    /// The `Changed` of the open photo, `photo`, a move of the batch `pending` reached: its
    /// edit's state as the move left it.
    fn moved_event(&self, pending: &Pending, photo: &Path) -> Event {
        let edited = (self.open.as_ref()).is_some_and(|open| !open.edit.is_empty());
        Event::Batch(BatchEvent::Changed {
            batch: pending.batch.id,
            photo: photo.to_owned(),
            edit: match edited {
                true => library::EditState::Edited,
                false => library::EditState::None,
            },
        })
    }

    /// The batch `pending` taken back, or put back where `redo`, on the open photo, `photo`,
    /// by its own Undo or Redo where that would move over it, and recorded; skipped and
    /// named as open for viewing only, before its history is read, or as changed since where
    /// the move has not left it so already.
    fn move_live(
        &mut self,
        pending: &Arc<Pending>,
        photo: &Path,
        redo: bool,
        events: &mut Vec<Event>,
    ) -> Effect {
        if let Some(view_only) = self.open.as_ref().and_then(|open| open.view_only.clone()) {
            pending.reach(photo, Outcome::Skipped(Skip::ViewOnly(view_only)));
            return Effect::default();
        }
        let batch = pending.batch.id;
        // A change not yet a step, a gesture's among them, is a later change: made one first.
        self.step_pending();
        let moves = (self.open.as_ref()).is_some_and(|open| open.history.moves_batch(batch, redo));
        if !moves && pending.change.sets_fields() {
            // Opened on the move's own write, as one that landed as it opened: reached.
            if self.landed_as_opened(pending, photo) {
                if pending.reach(photo, Outcome::Changed) {
                    events.push(self.moved_event(pending, photo));
                }
                return Effect::default();
            }
            return self.put_rated_live(pending, photo, redo, events);
        }
        if !moves {
            // Where the move leaves it already, as the job's write that landed as it opened
            // left it: reached, not changed since.
            let left = (self.open.as_ref()).is_some_and(|o| o.history.moves_batch(batch, !redo));
            let outcome = match left {
                true => Outcome::Changed,
                false => Outcome::Skipped(Skip::ChangedSince),
            };
            if pending.reach(photo, outcome) && left {
                events.push(self.moved_event(pending, photo));
            }
            return Effect::default();
        }
        let command = match redo {
            true => Command::Redo,
            false => Command::Undo,
        };
        match self.apply_edit(command, Instant::now()) {
            Ok(effect) => {
                // A rating's record as the move left it, for the batch's next move.
                self.keep_open_record(pending, photo);
                pending.reach(photo, Outcome::Changed);
                events.push(self.moved_event(pending, photo));
                effect
            }
            Err(error) => {
                pending.reach(photo, Outcome::Skipped(Skip::Refused(error.to_string())));
                Effect::default()
            }
        }
    }

    /// Whether the open photo, `photo`, opened on the bytes the rating's move `pending`
    /// handed the writer for it, by their length and hash, and its fields are as it read
    /// them: the move's write landed as it opened, so it is where the move leaves it, where a
    /// rating set back to the same value since, by hand or by another program, is not.
    fn landed_as_opened(&self, pending: &Pending, photo: &Path) -> bool {
        let Some((read, fields)) = self.open.as_ref().and_then(|open| {
            let (stamp, fields) = open.sidecar.opened.as_ref()?;
            Some(((stamp.len, stamp.hash), open.fields() == fields.as_slice()))
        }) else {
            return false;
        };
        fields && pending.handed(photo) == Some(read)
    }

    /// A rating's batch `pending` taken back, or put back where `redo`, on the open photo,
    /// `photo`, whose own Undo or Redo would not move it, opened since in a session of its
    /// own or changed since in its edit: from the record the batch kept, as its job does for
    /// a photo not open ([`Pending::put_rated`]); skipped and named as changed since.
    fn put_rated_live(
        &mut self,
        pending: &Arc<Pending>,
        photo: &Path,
        redo: bool,
        events: &mut Vec<Event>,
    ) -> Effect {
        let Some(open) = &mut self.open else {
            return Effect::default();
        };
        let clock = open.history.stamp();
        let copy = fields::copy_mut(&mut open.sidecar.file);
        let Some((record, rating)) = pending.put_rated(photo, copy, redo, clock) else {
            pending.reach(photo, Outcome::Skipped(Skip::ChangedSince));
            return Effect::default();
        };
        pending.keep_rated(photo, record, rating);
        open.sidecar.fields_changed();
        pending.reach(photo, Outcome::Changed);
        events.push(self.moved_event(pending, photo));
        Effect {
            save: true,
            ..Effect::default()
        }
    }

    /// The batches' photos the job workers handed the engine thread since, each routed:
    /// open and live, the batch applied there; opening, told so; any other, handed to the
    /// writer over the file as read. What the live photo's change says.
    pub(super) fn take_routes(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        let (mut changed, mut render) = (false, false);
        // The open photo's rating and fields before, which a batch of fields reaching it live
        // changes.
        let rating = self.open_rating();
        let beside = self.open_beside();
        for route in std::mem::take(&mut self.batches.routes) {
            let sidecar = sidecar::path_for(&route.photo);
            let opening =
                (self.opening.as_ref()).is_some_and(|o| sidecar::path_for(&o.path) == sidecar);
            let live = (self.open.as_ref()).is_some_and(|open| open.sidecar.path == sidecar);
            let routed = if opening {
                Routed::Opening
            } else if route.pending.to_come(&sidecar).is_none() {
                // Reached already, live, as a command caught it up: left as it is.
                Routed::Live
            } else if live {
                let effect = self.reach_live(&route.pending, &route.photo, &mut events);
                changed |= effect.render || effect.save;
                render |= effect.render;
                Routed::Live
            } else {
                // A rating's move: the bytes handed over, which tell its photo opening on them
                // once they land, before the job hears of it.
                if route.pending.change.sets_fields()
                    && route.pending.action != BatchAction::Applied
                {
                    route.pending.keep_handed(&route.photo, &route.xml);
                }
                Routed::Handed(self.writer.write_over(sidecar, route.xml, route.read))
            };
            // A job that has gone hears nothing.
            let _ = route.answer.send(routed);
        }
        // The rating first, before the history that covers it, as a turn tells them.
        events.extend(self.rating_events(rating));
        // A rating's route saves and tells; only a style's renders.
        if changed {
            self.edited_events(&mut events, render, false);
        }
        events.extend(self.metadata_events(beside));
        events
    }
}

/// What a batch job runs with, owned, so its body borrows nothing of the engine thread's.
struct Run {
    pending: Arc<Pending>,
    load: Load,
    operations: &'static [&'static dyn Operation],
    tools: Vec<&'static dyn ProcessingTool>,
    retired: &'static [&'static str],
    defaults: Defaults,
    build: String,
    reads: Reads,
    inbox: mpsc::Sender<Inbox>,
    outbox: Outbox,
}

/// The job of a batch on its photos but the active one: `apply-style` or `apply-edit`,
/// applying it, or `undo-batch`, taking it back or putting it back.
fn job(run: Run) -> Job {
    let pending = &run.pending;
    let total = pending.state().to_come.len() as u64;
    let (kind, message, _) = words(pending);
    let title = named(Message::new(message), pending).with("count", pending.count as u64);
    let description = match &pending.change {
        Change::Style(style) => match &style.applied {
            Applied::Style { name, .. } => format!("{kind} {name}"),
            Applied::Copied { from } => format!("{kind} {}", file_name(from)),
        },
        Change::Rate(change) => format!("{kind} {change:?}"),
        Change::Metadata(set) => format!("{kind} {}", set.properties().join(", ")),
    };
    Job::new(kind, description, move |context| body(&run, context))
        .progress(title, true)
        .total(total)
        .quiet()
}

/// A batch job's kind and the messages of its title and its outcome, by what its batch
/// does and how: `apply-style`, `apply-edit`, `rate` or `set-metadata`, or `undo-batch`
/// taking any of them back or putting it back.
fn words(pending: &Pending) -> (&'static str, &'static str, &'static str) {
    match (&pending.change, pending.action) {
        (Change::Style(edit), BatchAction::Applied) if edit.copied() => {
            ("apply-edit", "job-apply-edit", "job-apply-edit-outcome")
        }
        (Change::Style(edit), BatchAction::TakenBack) if edit.copied() => {
            ("undo-batch", "job-undo-edit", "job-undo-edit-outcome")
        }
        (Change::Style(edit), BatchAction::PutBack) if edit.copied() => {
            ("undo-batch", "job-redo-edit", "job-redo-edit-outcome")
        }
        (Change::Style(_), BatchAction::Applied) => {
            ("apply-style", "job-apply-style", "job-apply-style-outcome")
        }
        (Change::Style(_), BatchAction::TakenBack) => {
            ("undo-batch", "job-undo-batch", "job-undo-batch-outcome")
        }
        (Change::Style(_), BatchAction::PutBack) => {
            ("undo-batch", "job-redo-batch", "job-redo-batch-outcome")
        }
        (Change::Rate(_), BatchAction::Applied) => ("rate", "job-rate", "job-rate-outcome"),
        (Change::Rate(_), BatchAction::TakenBack) => {
            ("undo-batch", "job-undo-rate", "job-undo-rate-outcome")
        }
        (Change::Rate(_), BatchAction::PutBack) => {
            ("undo-batch", "job-redo-rate", "job-redo-rate-outcome")
        }
        (Change::Metadata(_), BatchAction::Applied) => (
            "set-metadata",
            "job-set-metadata",
            "job-set-metadata-outcome",
        ),
        (Change::Metadata(_), BatchAction::TakenBack) => (
            "undo-batch",
            "job-undo-metadata",
            "job-undo-metadata-outcome",
        ),
        (Change::Metadata(_), BatchAction::PutBack) => (
            "undo-batch",
            "job-redo-metadata",
            "job-redo-metadata-outcome",
        ),
    }
}

/// `message` naming the style a batch applies, as `style`, the photo a copied edit came
/// from, by its file name, as `photo`, or the field it writes, by its property, as `field`,
/// empty for several, which the client words by its label; a rating's words name none.
fn named(message: Message, pending: &Pending) -> Message {
    match &pending.change {
        Change::Style(style) => match &style.applied {
            Applied::Style { name, .. } => message.with("style", name.as_str()),
            Applied::Copied { from } => message.with("photo", file_name(from).into_owned()),
        },
        Change::Rate(_) => message,
        Change::Metadata(set) => match &set.properties()[..] {
            [field] => message.with("field", field.as_str()),
            _ => message.with("field", ""),
        },
    }
}

/// The job's body: each photo still to come reached in order until it is cancelled, then
/// the batch's `Ended`, and the engine thread woken to start the next; it ends failed with
/// the first failed write.
fn body(run: &Run, context: &Context<'_>) -> Result<(), Failure> {
    let pending = &run.pending;
    let photos = pending.state().to_come.clone();
    let total = photos.len() as u64;
    let mut failure = None;
    for (done, photo) in photos.iter().enumerate() {
        context.set_progress(done as u64, Some(total));
        if context.cancelled() {
            break;
        }
        // The engine thread reached it first, live.
        if pending.to_come(&sidecar::path_for(photo)).is_none() {
            continue;
        }
        let name = file_name(photo).into_owned();
        context.set_detail(Some(
            Message::new("job-apply-style-now")
                .with("done", done as u64)
                .with("total", total)
                .with("photo", name.as_str()),
        ));
        let reached = match pending.action {
            BatchAction::Applied => reach(run, context, photo),
            BatchAction::TakenBack => moved(run, context, photo, false),
            BatchAction::PutBack => moved(run, context, photo, true),
        };
        let outcome = match reached {
            Ok(Some(outcome)) => outcome,
            // Live, the engine thread recorded it.
            Ok(None) => continue,
            Err(Interrupted::Cancelled) => break,
            Err(Interrupted::Disconnected) => {
                Outcome::Skipped(Skip::Failed("the engine stopped".to_owned()))
            }
        };
        if let Outcome::Skipped(Skip::Failed(reason)) = &outcome {
            failure.get_or_insert_with(|| Failure::new("write", reason.clone()).item(photo));
        }
        let changed = matches!(outcome, Outcome::Changed);
        if pending.reach(photo, outcome) && changed {
            run.outbox.send(Event::Batch(BatchEvent::Changed {
                batch: pending.batch.id,
                photo: photo.clone(),
                edit: library::sidecar_state(&sidecar::path_for(photo)),
            }));
            // A rating's photo, whose cell follows it (decision 110).
            if let Some(rating) = pending.rating_of(photo) {
                run.outbox.send(Event::Rated {
                    photo: photo.clone(),
                    rating,
                });
            }
        }
    }
    let cancelled = context.cancelled();
    let ended = pending.end(cancelled);
    // The photos it reached: those it named but those it skipped, a photo that held what it
    // sets already among them; those it changed where a cancel left the rest.
    let changed = {
        let state = pending.state();
        match cancelled {
            true => state.changed.len(),
            false => pending.count.saturating_sub(state.skipped.len()),
        }
    } as u64;
    let (.., outcome) = words(pending);
    context.set_outcome(
        named(Message::new(outcome), pending)
            .with("changed", changed)
            .with("count", pending.count as u64),
    );
    if let Some(ended) = ended {
        run.outbox.send(ended);
    }
    // The next batch job, which the engine thread starts as it wakes.
    let _ = run.inbox.send(Inbox::BatchEnded);
    failure.map_or(Ok(()), Err)
}

/// A photo's sidecar as read: the file as text, its log, its copy's clock vector, and the
/// stamp read.
type Read = (Edits, Log, Vec<Clock>, Option<sidecar::FileStamp>);

/// A photo's sidecar read through the edit writer after the writes handed over before, or
/// why it is skipped: unreadable, or open for viewing only, as one on a camera card is,
/// whose sidecar is not read (decision 85). A photo with none has the fields of
/// darktable's `.xmp` beside it, if any, which its first write copies in (decision 51).
fn read(run: &Run, context: &Context<'_>, photo: &Path) -> Result<Result<Read, Skip>, Interrupted> {
    if let Some(card) = sidecar::ViewOnly::on_card(photo) {
        return Ok(Err(Skip::ViewOnly(card)));
    }
    let path = sidecar::path_for(photo);
    let snapshot = context.wait(&run.reads.read(vec![path]))?.pop();
    let Some(snapshot) = snapshot else {
        return Err(Interrupted::Disconnected);
    };
    let (modified, stamp) = (snapshot.changed(), snapshot.file_stamp());
    Ok(match snapshot.xml() {
        Err(error) => Err(Skip::Unreadable(error.to_string())),
        Ok(None) => {
            let mut file = Edits::new("");
            // A darktable sidecar that cannot be read leaves the fields out.
            let _ = apertrust_library::darktable::copy_in(photo, &mut file);
            Ok((file, Log::default(), Vec::new(), stamp))
        }
        Ok(Some(xml)) => {
            let (operations, tools) = (run.operations, &run.tools[..]);
            match sidecar::from_xml_at(&xml, modified, operations, tools, run.retired) {
                Err(error) => Err(Skip::Unreadable(error.to_string())),
                Ok(loaded) => match loaded.view_only() {
                    Some(view_only) => Err(Skip::ViewOnly(view_only)),
                    None => {
                        let clocks = loaded.clocks().to_vec();
                        Ok((loaded.file, loaded.log, clocks, stamp))
                    }
                },
            }
        }
    })
}

/// How a photo's file handed to the engine thread ended.
enum Handed {
    /// The engine thread reached it live and recorded it.
    Live,
    /// It is opening, or its write found the file changed: read again.
    Again,
    Written,
    Changed,
    Failed(String),
}

/// `log` with its vector `clocks`, laid on `file`, handed to the engine thread to route,
/// over the file as read, `read` its stamp, again where its photo opened since.
fn hand_over(
    run: &Run,
    context: &Context<'_>,
    photo: &Path,
    (mut file, log, clocks): (Edits, Log, Vec<Clock>),
    read: Option<sidecar::FileStamp>,
) -> Result<Handed, Interrupted> {
    // What the file names the photo by, as `apertrust-cli edit` writes it.
    file.photo = Some(file_name(photo).into_owned());
    if let Ok(fingerprint) = sidecar::read_fingerprint(photo) {
        file.fingerprint = Some(fingerprint);
    }
    let (operations, tools) = (run.operations, &run.tools[..]);
    let xml = sidecar::log_xml(&file, &log, &clocks, (operations, tools), &run.build);
    loop {
        let (answer, routed) = mpsc::channel();
        let route = Route {
            pending: Arc::clone(&run.pending),
            photo: photo.to_owned(),
            xml: xml.clone(),
            read,
            answer,
        };
        if run.inbox.send(Inbox::Route(Box::new(route))).is_err() {
            return Err(Interrupted::Disconnected);
        }
        // Handed over, it completes, cancelled or not (decision 109): the engine thread
        // answers at once, and the writer once the writes before it are done.
        let gone = |_| Interrupted::Disconnected;
        return match routed.recv().map_err(gone)? {
            Routed::Live => Ok(Handed::Live),
            // Read again once it is live, or its open has ended.
            Routed::Opening => {
                std::thread::sleep(OPENING_WAIT);
                if context.cancelled() {
                    return Err(Interrupted::Cancelled);
                }
                Ok(Handed::Again)
            }
            Routed::Handed(over) => match over.recv().map_err(gone)? {
                Over::Written => Ok(Handed::Written),
                Over::Changed => Ok(Handed::Changed),
                // Its photo opened meanwhile: routed again.
                Over::Dropped => continue,
                Over::Failed(error) => Ok(Handed::Failed(error.to_string())),
            },
        };
    }
}

/// One photo `change` makes a change of, read and handed over, read again where its file
/// changed since, twice more, then named as changing; `None` where the engine thread
/// reached it live. `change` gives the log and vector to write, the file's fields set where
/// it sets any, or why it is left: as it is, or skipped.
fn change_photo(
    run: &Run,
    context: &Context<'_>,
    photo: &Path,
    change: impl Fn(&mut Edits, Log, Vec<Clock>) -> Result<(Log, Vec<Clock>), Outcome>,
) -> Result<Option<Outcome>, Interrupted> {
    let mut tries = 0;
    while tries < TRIES {
        let (mut file, log, clocks, stamp) = match read(run, context, photo)? {
            Ok(read) => read,
            Err(skip) => return Ok(Some(Outcome::Skipped(skip))),
        };
        let (log, clocks) = match change(&mut file, log, clocks) {
            Ok(changed) => changed,
            Err(outcome) => return Ok(Some(outcome)),
        };
        let (log, clocks) = stamp_copied(&mut file, (log, clocks));
        let fields = Arc::new(Fields::of(&file.copies));
        match hand_over(run, context, photo, (file, log, clocks), stamp)? {
            Handed::Live => return Ok(None),
            Handed::Again => {}
            Handed::Written => {
                // The photo's fields as written, which the selection keeps for the next
                // summary of several photos.
                let photo = photo.to_owned();
                let _ = run.inbox.send(Inbox::Fields { photo, fields });
                return Ok(Some(Outcome::Changed));
            }
            Handed::Changed => tries += 1,
            Handed::Failed(reason) => return Ok(Some(Outcome::Skipped(Skip::Failed(reason)))),
        }
    }
    Ok(Some(Outcome::Skipped(Skip::KeptChanging)))
}

/// One photo of the batch to apply, not live as the job began it: on the disk, then its
/// metadata's image context and the style applied to its log, or fields set with no raw
/// read ([`set_fields`]) ([`change_photo`]).
fn reach(run: &Run, context: &Context<'_>, photo: &Path) -> Result<Option<Outcome>, Interrupted> {
    let skipped = |skip| Ok(Some(Outcome::Skipped(skip)));
    match std::fs::metadata(photo) {
        Ok(metadata) if !listing::is_local(&metadata) => return skipped(Skip::NotOnDisk),
        Ok(_) => {}
        Err(error) => return skipped(Skip::Unreadable(error.to_string())),
    }
    let pending = &run.pending;
    let style = match &pending.change {
        Change::Style(style) => style,
        Change::Rate(change) => {
            let rated = Changed::Rating(*change);
            return set_fields(run, context, photo, rated, |copy, clock| {
                Ok(change.apply(&mut copy.fields, clock))
            });
        }
        Change::Metadata(set) => {
            let written = Changed::Metadata(Vec::new());
            return set_fields(run, context, photo, written, |copy, clock| {
                let wanted = fields::wanted(Some(copy), set)?;
                Ok(fields::set_wanted(copy, wanted, clock))
            });
        }
    };
    let image = match (run.load)(photo).and_then(|file| file.metadata()) {
        Ok(metadata) => metadata.image,
        Err(error) => return skipped(Skip::Unreadable(error.to_string())),
    };
    let base = Base::new(run.operations, &image);
    // The method the reset moved, kept once the write lands, as a rating's record is.
    let moved = std::cell::Cell::new(None);
    let reached = change_photo(run, context, photo, |_, log, clocks| {
        moved.set(None);
        let style = style.style();
        match style_log(
            (log, clocks),
            &run.defaults,
            style,
            (&run.tools, &image, &base),
            pending.batch,
        ) {
            Ok(Some((log, clocks, shifted))) => {
                moved.set(shifted);
                Ok((log, clocks))
            }
            Ok(None) => Err(Outcome::Unchanged),
            Err(error) => Err(Outcome::Skipped(Skip::Refused(error.to_string()))),
        }
    })?;
    if let (Some(Outcome::Changed), Some(moved)) = (&reached, moved.get()) {
        pending.keep_moved(photo, moved);
    }
    Ok(reached)
}

/// The fields `file` was read with from darktable's `.xmp`, which have no clock yet, given
/// one of their own as they are first written, the copy's vector advanced with it
/// (decision 51): `log` and its vector as they are to be written.
fn stamp_copied(file: &mut Edits, (log, clocks): (Log, Vec<Clock>)) -> (Log, Vec<Clock>) {
    let copied = (file.copies.first()).is_some_and(|copy| {
        let unstamped = |entry: &apertrust_library::fields::FieldEntry| entry.clock.is_none();
        copy.fields.iter().any(unstamped)
    });
    if !copied {
        return (log, clocks);
    }
    let mut history = PhotoHistory::read_at(log, clocks, &Defaults::default(), wall_clock());
    fields::stamp_darktable(file, || history.stamp());
    history.into_log()
}

/// The fields `set` sets on one photo of its batch's first copy, a rating's or the Metadata
/// tool's, its log left as it is (decision 110): each field it changes taking a clock of the
/// batch's after the photo's latest, and its record of `change` kept with the batch
/// ([`change_photo`]); a value the photo refuses skips it. A change of the Metadata tool's
/// fields is named by those it changed.
fn set_fields(
    run: &Run,
    context: &Context<'_>,
    photo: &Path,
    change: Changed,
    set: impl Fn(&mut VirtualCopy, Clock) -> Result<Vec<FieldChange>, SessionError>,
) -> Result<Option<Outcome>, Interrupted> {
    let pending = &run.pending;
    // The record kept once its write lands: where the photo is reached live instead, the
    // engine thread keeps the live photo's.
    let rated = std::cell::RefCell::new(None);
    let reached = change_photo(run, context, photo, |file, log, clocks| {
        let mut history =
            PhotoHistory::read_at(log, clocks, &Defaults::default(), pending.batch.wall);
        let clock = history.stamp_at(pending.batch.wall);
        let changes = set(fields::copy_mut(file), clock)
            .map_err(|error| Outcome::Skipped(Skip::Refused(error.to_string())))?;
        if changes.is_empty() {
            return Err(Outcome::Unchanged);
        }
        let change = match &change {
            Changed::Metadata(_) => {
                let set = (changes.iter())
                    .filter_map(|change| library_fields::field(&change.field))
                    .map(|def| def.property);
                Changed::Metadata(set.collect())
            }
            change => change.clone(),
        };
        let record = FieldRecord::new(change, changes, clock, Some(pending.batch.id));
        *rated.borrow_mut() = Some((record, Rating::of(fields::first_mut(file))));
        Ok(history.into_log())
    })?;
    if let (Some(Outcome::Changed), Some((record, rating))) = (&reached, rated.into_inner()) {
        pending.keep_rated(photo, record, rating);
    }
    Ok(reached)
}

/// One photo of the batch to take back, or put back where `redo`, by its end's move
/// ([`moved_log`]), or a batch of fields' by its record ([`moved_rating`]): no raw read.
fn moved(
    run: &Run,
    context: &Context<'_>,
    photo: &Path,
    redo: bool,
) -> Result<Option<Outcome>, Interrupted> {
    if run.pending.change.sets_fields() {
        return moved_rating(run, context, photo, redo);
    }
    let batch = run.pending.batch.id;
    change_photo(run, context, photo, |_, log, clocks| {
        moved_log((log, clocks), batch, redo).map_err(Outcome::Skipped)
    })
}

/// One photo of a batch of fields, a rating's or the Metadata tool's, to take back, or put
/// back where `redo`: each field the batch's record set put as it was before the batch, or as the batch left it, at a clock of
/// its own, but where it changed since (decision 110); [`Skip::ChangedSince`] where every
/// one did, or where the batch keeps no record of the photo.
fn moved_rating(
    run: &Run,
    context: &Context<'_>,
    photo: &Path,
    redo: bool,
) -> Result<Option<Outcome>, Interrupted> {
    let pending = &run.pending;
    // The record as this put leaves it, kept once its write lands: where the photo is open
    // the engine thread puts it there instead, from the record as it was.
    let put = std::cell::RefCell::new(None);
    let reached = change_photo(run, context, photo, |file, log, clocks| {
        let mut history = PhotoHistory::read_at(log, clocks, &Defaults::default(), wall_clock());
        let clock = history.stamp();
        let Some(kept) = pending.put_rated(photo, fields::copy_mut(file), redo, clock) else {
            return Err(Outcome::Skipped(Skip::ChangedSince));
        };
        *put.borrow_mut() = Some(kept);
        Ok(history.into_log())
    })?;
    if let (Some(Outcome::Changed), Some((record, rating))) = (&reached, put.into_inner()) {
        pending.keep_rated(photo, record, rating);
    }
    Ok(reached)
}

/// A photo's log, as its sidecar holds it, with its end moved back over the batch `batch`,
/// or forward over it where `redo`, as Undo's and Redo's fallback move it with no undo
/// record, the copy's clock vector advanced (decision 109): the log and vector to write;
/// [`Skip::ChangedSince`] where its end is no longer on the batch's last step, or its next
/// step after the end is not the batch's first.
pub(super) fn moved_log(
    (log, clocks): (Log, Vec<Clock>),
    batch: BatchId,
    redo: bool,
) -> Result<(Log, Vec<Clock>), Skip> {
    let mut history = PhotoHistory::read(log, clocks, &Defaults::default());
    if !history.moves_batch(batch, redo) {
        return Err(Skip::ChangedSince);
    }
    let edit = history.stepped().clone();
    match redo {
        true => history.redo(&edit),
        false => history.undo(&edit),
    };
    Ok(history.into_log())
}
