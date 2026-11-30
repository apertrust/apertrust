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
//! While a colour picker is on ([`Command::Picker`], decision 79; [`crate::picker`]), the
//! frame is measured under it in a submission of its own after the scopes' count, and on
//! the frame shown when its point or area moves, read back the same way and sent as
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
//!
//! These types stand in for the session protocol's until `apertrust-protocol` exists.
//! Each derives serde in decision 59's JSON shape, `Frame` excepted, and `tests/protocol.rs`
//! round-trips every variant.

mod batch;
mod cache;
mod cards;
mod fields;
mod history;
mod import;
pub(crate) mod open;
mod outbox;
mod pickers;
mod selection;
mod styles;
mod summary;
mod thumbnail;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub use apertrust_base::cache::{CacheCommand, CacheEvent};
use apertrust_base::cache::{Kind, Policy};
use apertrust_base::jobs::Control;
use apertrust_base::wire::Id;
pub use apertrust_export::{ExportSettings, Places};
/// The library's commands and events and what they carry (decision 54, layer 4).
pub use apertrust_library::ops as library;
pub use apertrust_library::ops::{LibraryCommand, LibraryEvent};
/// The Metadata tool's summary of several photos (decision 110), as
/// [`Event::Summary`] carries it.
pub use apertrust_library::summary as facts;
pub use apertrust_plugin::Value;
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ParamValues};
use apertrust_tools::check::{self, ToolError};
use apertrust_tools::{Base, ControlKind, Controls, Moment, ProcessingTool};
pub use apertrust_tools::{
    ControlValue, LabelValue, Mark, Range, Setting, ToolValues, ValueFormat,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::compute::{ComputeError, GpuImage, POLL_INTERVAL, Timings};
use crate::detail::Results;
use crate::edit::{self, Edit, EditError, Held, panic_message};
use crate::export_job::{self, Live, Numbering, Snapshot, Stamp};
pub use crate::export_job::{Cause, ExportStatus, Failure, PhotoResult, Summary, Why};
use crate::export_preview;
pub use crate::export_preview::ExportPreview;
use crate::gpu::{GpuContext, Submissions, SubmitGate};
pub use crate::history::{
    BatchId, Clock, ControlChange, History, HistoryStep, Move, Note, RatingChange, StepId,
    StepSource, ToolChange,
};
use crate::jobs::{self, Background, Queue, Tasks, Waiting};
pub use crate::jobs::{JobEvent, JobId};
use crate::names::Shot;
pub use crate::picker::{
    FrameReading, PickKeys, PickerCommand, PickerReading, PickerRef, Region, Shown, Stats,
    ToolReading,
};
use crate::pipeline::{self, Kernels, Limits, Pipe, Pipeline, Plan, PlanError};
use crate::raw_histogram;
use crate::scopes::Meter;
pub use crate::scopes::{Graphs, Reading};
use crate::sidecar;
pub use crate::sidecar::{Entry, Parked, ViewOnly, tool_entry, tool_values};
pub use crate::view::{FramePlace, Placement, View, ViewScale};
pub use apertrust_library::Rating;
pub use apertrust_library::fields::FieldValue;
/// The raw's EXIF a `Photo` carries, as `apertrust-raw` reads it, for a client that reads no
/// raw (decision 110).
pub use apertrust_raw::Exif;
pub use batch::{BatchAction, BatchEvent, Batched, Skip};
use cache::Upkeep;
pub use cache::{CACHE_READ, CACHE_REMOVE, CacheOptions, size_in_unit};
pub(crate) use open::Load;
use open::{Decodes, Stage};
use outbox::Drain;
pub(crate) use outbox::Outbox;
use selection::Active;
pub use selection::{Selection, SelectionCommand};
use thumbnail::Tally;

/// What a client asks of the session. Plain data, so it can move into the protocol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Command {
    /// Open a raw, with the edit saved beside it or none, in three stages (decision 77):
    /// its picture, [`Event::OpenPreview`]; [`Event::Opened`] and its values, not yet live,
    /// before the decode; then, the raw decoded on a job worker and uploaded, the values
    /// live with the first frame. It saves and closes the photo before it and cancels the
    /// open before it, whose events a client drops by their number. From it until the
    /// values are live, every command on the edit is refused ([`SessionError::NotLive`]).
    Open(PathBuf),
    /// Close the photo open, as File › Close does, and cancel the open under way, whose
    /// events a client drops by their number: its edit saved first where anything in it is
    /// not on disk yet, reported [`Event::Saved`] or failed as any write is, and nothing
    /// else sent of it but [`Event::Rated`] where a command before it in the turn changed
    /// its rating. With none open, nothing.
    Close,
    /// The most physical pixels the photo may be shown in.
    Resize { width: u32, height: u32 },
    /// The zoom and its centre (decision 99; [`crate::view`]). View state, as
    /// [`Command::Resize`] is, never a command on the edit: it ends no gesture, makes no
    /// history step, writes nothing and sends no values, and is taken while the photo opens
    /// and while it is open for viewing only. One view per session, which every client
    /// shares: the last `View` any client sends wins, within a batch too. It is kept across
    /// photos, another photo taking the same view, its centre clamped to it
    /// ([`crate::view::place`]), the clamp kept once that photo is live, and mapped onto the
    /// same point of the scene through a turn of it ([`crate::view::reoriented`]). A factor
    /// not finite or not above 0 is Fit, one above 16 is 16 ([`View::normalized`]).
    /// Answered by [`Event::View`] where the view or its placement changed. Past Fit it
    /// renders the visible region with its margin through the detail pipeline at the scale
    /// [`crate::view::Placement::render`] gives ([`crate::view::rendered`]): a view at that
    /// region's scale whose visible rectangle the region rendered last holds renders nothing
    /// and sends no frame, and one past it, or at another scale, renders the detail alone,
    /// its region moved. A tiled viewport's detail starts from the raw stage's output it
    /// keeps. Where the detail cannot render yet, with an operation it refuses, the view is
    /// still the session's, its frame stays at Fit, and the command is refused with
    /// [`SessionError::Zoom`].
    View(View),
    /// Set a tool's control, which keeps it. `done` on the last change of a gesture (a
    /// drag released, a click, a typed value), which saves the edit.
    ///
    /// `control` may name a coordinate of one of the tool's lossless views (decision
    /// 2): the view's controls then take the values that give it `value` while the view's
    /// other coordinates hold, each kept, as one change. Its other coordinates are held
    /// from the gesture's start for as long as the controls hold what the session wrote,
    /// so a drag leaves them exactly where they were. A value outside the coordinate's
    /// range, or one that would put a control outside its own, is refused.
    SetControl {
        tool: String,
        control: String,
        value: ControlValue,
        done: bool,
    },
    /// A control back to its default for the photo, no longer kept. A view's coordinate
    /// goes back to its value at the tool's defaults, holding the others; once all are
    /// there, the view's controls are reset exactly.
    ResetControl { tool: String, control: String },
    /// Every control of a tool back to its default: the header's reset.
    ResetTool { tool: String },
    /// A tool's values become exactly `values` as one change, as a preset, a style or an
    /// applied edit sets them (decision 106; [`sidecar::tool_values`] reads them from a
    /// file's entry): each control `values` holds takes its value and its mark, every other
    /// goes back to its default, unmarked, and a tool that is not always on is on or off as
    /// `values` says, off holding its values and marks (decisions 32 and 115). A tool the
    /// session lacks, a control
    /// it lacks, a value of another kind and a choice's option the photo does not list are
    /// refused, as [`Command::SetControl`] refuses them; a number outside its range is
    /// brought inside, as a saved edit's is as it is read. Its values are the tool's own,
    /// so they take no follow writes, as [`Command::ApplyPreset`]'s take none; the tool is
    /// redrawn, as darktable's `gui_update` runs after a preset. It completes a change,
    /// one step of the tool, which saves the edit.
    SetTool { tool: String, values: ToolValues },
    /// Turn a tool on, with the values it kept and darktable's defaults for every control
    /// it holds none for, or off, keeping its values and marks, so a switched tool renders
    /// nothing and one on by default leaves its operations out of the plan (decisions 32
    /// and 115). One step of the tool, which saves the edit; toggles of one tool in a row
    /// merge into one, dropped where it ends where it began (`docs/history.md`, Merging
    /// consecutive changes). A tool already so, as [`ToolState::enabled`] reports it,
    /// changes nothing and makes no step: so off changes nothing on a tool on by default
    /// the history leaves not applied, and on there is a change as any other, one step of
    /// the tool, which applies it. A tool the session lacks is refused
    /// ([`EditError::UnknownTool`]), and so is an always-on tool ([`EditError::AlwaysOn`]).
    /// It turns its tool's colour picker off, as every command on the tool does.
    Enable { tool: String, on: bool },
    /// Cancel the gesture under way on a tool, as a slider popup's cancel does
    /// (decision 42). A gesture is a run of `SetControl { done: false }` on one tool;
    /// any other command on the edit, refused or not, ends it as completed, while a
    /// resize, the scopes and a cancel naming another tool leave it under way. The
    /// tool goes back exactly as it was before the gesture's first change: every
    /// control's value and mark, follow writes and clamps included, and the coordinates
    /// its views held. It is no history step, and nothing is written while the file holds
    /// that edit, though the writer reports it [`Event::Saved`] with the cancel's number.
    /// Naming a tool no gesture is under way on, it changes nothing, and is reported
    /// saved alike while the file holds the edit.
    CancelGesture { tool: String },
    /// Keep a control, or release it, leaving its value; a view's coordinate keeps or
    /// releases the view's controls.
    Keep {
        tool: String,
        control: String,
        kept: bool,
    },
    /// Apply an option of a tool's preset row (decision 2), as White balance's Mode:
    /// the controls it writes take its values for the photo as one change, each kept, and
    /// the tool's other controls stay as they are. An option the photo cannot have
    /// ([`PresetState::available`]), or one the row lacks, is refused. It completes a
    /// change, which saves the edit.
    ApplyPreset {
        tool: String,
        preset: String,
        option: String,
    },
    /// Set a parameter no tool owns yet, of an operation an unedited photo runs; any
    /// other is refused. It leaves the protocol before the first release, and is saved
    /// with the next completed change.
    Set {
        operation: String,
        param: String,
        value: Value,
    },
    /// The whole edit back to nothing, as one history step noted `history-reset`
    /// ([`Note::reset`]) holding every tool it reset: each back to its defaults, a
    /// switched one off (decision 32) and one on by default on (decision 115), which Undo
    /// brings back.
    Reset,
    /// Takes back the newest change to the history this photo's session made, as
    /// darktable's undo does (decision 78): one change's steps added, a batch's whole, leave
    /// the log, and the steps they dropped after the end come back. With none, as after
    /// reopening the photo, the end moves back over the step before it and its batch, which
    /// the next Redo reverses; with nothing to undo, nothing. A
    /// change not yet a step, a gesture under way or a `Set`, is made one first, so Undo
    /// during a drag takes back the drag. The edit then saves as a completed change does.
    Undo,
    /// Puts back the newest change Undo took back; with none, moves the end forward over
    /// the next step and its batch, which the next Undo reverses; with nothing to redo,
    /// nothing. Any new step
    /// clears what Undo took back.
    Redo,
    /// Sets the rating, the reject or a colour label of `photos` (decision 110), each the
    /// photo's current value with its clock in its `.apxmp`, never a history step:
    /// `change` is the value given, never a toggle. `photos` empty, or naming the active
    /// photo alone, for the active photo: Undo takes it back, a quick repeat of one key
    /// merged; refused on a photo open for viewing only, allowed before it is live. Naming
    /// another, one batch on every photo named (decision 109): the active photo at once,
    /// skipped and named where it is open for viewing only, the others by a `rate` job
    /// reading no raw, `Event::Batch` telling each and the end, `UndoBatch` or Undo on the
    /// active photo taking it back on all; refused whole while the active photo opens. No
    /// command on the edit: it ends no gesture and sends no `Values`, but `Rating` and
    /// `Rated` where it changed the rating, `Rated` for each other photo as its write
    /// lands, and `History` for Undo's words.
    Rate {
        photos: Vec<PathBuf>,
        change: RatingChange,
    },
    /// Sets the Metadata tool's fields of `photos`' open copies (decision 110), each the
    /// photo's current value with its clock in its `.apxmp`, never a history step: `fields`
    /// names each by its property's qualified name (`dc:title`,
    /// `apertrust_library::fields::FIELDS`) with what was typed, made a value by the field's
    /// kind (`FieldValue::from_typed`: trimmed, a list split at `;`, an XMP date), `None` or
    /// empty clearing it. Several fields are one change, one Undo. Refused whole for a field
    /// none of `FIELDS` is, or the rating's ([`SessionError::UnknownField`]), and for a value
    /// its field cannot hold ([`SessionError::FieldValue`]). `photos` empty, or naming the
    /// active photo alone, for the active photo: a quick commit of the same fields again
    /// merges into it; refused on a photo open for viewing only, allowed before it is live.
    /// Naming another, each by its absolute path as `Selection::photos` names it, one batch
    /// on every photo named, as [`Command::Rate`]'s (decision 109): the active photo at
    /// once, skipped and named where it is open for viewing only, the others by a
    /// `set-metadata` job reading no raw, a photo with no sidecar given one, `Event::Batch`
    /// telling each and the end, `UndoBatch` or Undo on the active photo taking it back on
    /// all; refused whole while the active photo opens. No command on the edit: it ends no
    /// gesture and sends no `Values`, but `Metadata` where it changed a field of the active
    /// photo and `History` for Undo's words. The log stays as the file holds it, so a photo
    /// only titled stays unedited.
    SetMetadata {
        photos: Vec<PathBuf>,
        fields: Vec<(String, Option<String>)>,
        /// Fields set to a value as it is, never typed again, as one chosen from the values
        /// several photos hold, a list's item holding "; " kept whole.
        #[serde(default)]
        values: Vec<(String, FieldValue)>,
    },
    /// Renames the active photo's open copy (decision 110), `name` on one line and trimmed,
    /// an empty one clearing it, as [`Command::SetMetadata`] sets a field: its `apertrust:name` with its
    /// clock, one Undo, no step.
    RenameCopy { name: String },
    /// Moves the end of the history just after `step`, one inside a batch among them, or to
    /// Original with `None`, as a click on a step in the History tab does (decision 78): the steps after it stay, and
    /// the next change drops them. Undo takes it back, and after it a change, bringing back
    /// the steps the change dropped. A change not yet a step is made one first. A step not
    /// in the log is refused ([`SessionError::UnknownStep`]); the end where it is already
    /// changes nothing. The edit then saves as a completed change does.
    GoTo { step: Option<StepId> },
    /// Compress History, darktable's compress history stack (decision 78): every default
    /// step kept; among the person's steps up to the end, each tool's last kept with its
    /// id, clock, source, note and batch, one whose entry is empty dropped, Reset's among
    /// them; their steps after the end dropped. It makes no step, the end is then the last
    /// step kept up to it, and the photo shows what it showed, at the end and at Original.
    /// At end 0 every step goes, and the log, with no step, is given the default steps
    /// again, as a new photo is, the file written with none. A change not
    /// yet a step is made one first. Undo puts the log back as it was, Redo compresses it
    /// again; one that leaves the log as it is changes nothing. The edit then saves as a
    /// completed change does.
    ///
    /// With `up_to`, a History step's Compress up to Here (decision 91): the end first just
    /// after that step, as [`Command::GoTo`] puts it, then compressed there, one undo record
    /// that one Undo takes back, log and end together. A step not in the log is refused
    /// ([`SessionError::UnknownStep`]), as `GoTo`'s is, once a change not yet a step is made
    /// one, the rewrite changing nothing more; `None` compresses at the end.
    Compress { up_to: Option<StepId> },
    /// Truncate History, darktable's Ctrl-click on compress: the person's steps after the end
    /// dropped, every step up to it and the default steps after it kept as they are, all of
    /// them at end 0, as [`Command::Compress`] otherwise; with `after`, a History step's
    /// Truncate after Here, the end first just after that step, as `up_to` is.
    Truncate { after: Option<StepId> },
    /// Discard History, darktable's discard: the history cleared and the edit reset, as
    /// going to Original and then [`Command::Compress`] does, one undo record that Undo
    /// takes back while the photo is open. The photo, with no history, is given its default
    /// steps again, as a new photo is, the file written with no step until the first
    /// change. On a photo open for viewing only because of a [`sidecar::Problem`]
    /// ([`sidecar::Reason::Unreadable`]), the one command on the edit taken: the log
    /// starts afresh, a new photo's default steps, then a step of each tool the edit
    /// holds as far as it was read, sharing a batch, source You, noted `history-discard`
    /// ([`Note::discard`]), the end the last, a tool not applied left so; the photo is
    /// then editable, `Opened` sent again, and the file written with the fresh log, what it
    /// held that could not be read dropped with it. Refused on one a newer Apertrust wrote
    /// ([`SessionError::ViewOnly`]).
    DiscardHistory,
    /// Several commands on the edit as one change of `source` with `note` (decision 78), a
    /// history step of each tool they write, in the order written, sharing a batch where
    /// there are several, as the app sends its changes of several commands and an assistant
    /// one request. A `Reset` inside is one step noted `history-reset`, not with `note`.
    /// It holds only `SetControl`, `ResetControl`, `ResetTool`, `SetTool`, `Enable`, `Keep`,
    /// `ApplyPreset`, `Set` and `Reset`, applied in order, all or none: one refused refuses
    /// the whole, which changes nothing, naming its index ([`SessionError::InStep`]), and any
    /// other command inside is refused so ([`SessionError::NotInStep`]). [`StepSource::Default`]
    /// is the session's alone, refused ([`SessionError::DefaultSource`]), and so is a `Step`
    /// holding nothing ([`SessionError::EmptyStep`]), both before the gesture under way is
    /// touched.
    ///
    /// One source per gesture: a `Step` takes in the gesture under way where its commands
    /// write the gesture's tool and its source and note are the gesture's, so a drag's
    /// changes and a `Step` releasing it are one change; otherwise the gesture is a change of
    /// its own first. One holding `SetControl { done: false }` changes alone is a gesture's
    /// change, of its source and note, continued by the next of the same on the tool and
    /// completed as any gesture is. A `Step` refused begins no gesture.
    Step {
        source: StepSource,
        note: Option<Note>,
        commands: Vec<Command>,
    },
    /// Apply the style `name`, from the file named `file` in the styles folder, as one change
    /// of source Style noted `history-style` with its name (decision 106; `docs/history.md`,
    /// The styles applied): with [`StyleMode::Replace`], the whole edit reset first, as
    /// [`Command::Reset`] does; then each of `tools` set as [`Command::SetTool`] sets it,
    /// checked and refused alike, all or none, a step of each tool it changes, each in the
    /// command's batch, one step's too (decision 109). The client reads the `.apstyle` and
    /// turns each entry into values with
    /// [`sidecar::tool_values`], leaving a parked one out. The style goes to the top of the
    /// styles applied, [`Values::styles`], any item of the same style taken out first, by
    /// its file where either is a built-in's, `builtin:<id>`, else by its name, with each
    /// tool's state before and after it: before, its state in the edit just before the
    /// change, its reset state after a Replace's reset, or, applied again, the earlier
    /// item's state before it where the tool still held what that set; the earlier item's
    /// tools it does not set kept as they were. The change's last step holds the list; one
    /// that moves the list and no tool is a step holding the list alone; one that moves
    /// neither makes none. Refused inside a [`Command::Step`] ([`SessionError::NotInStep`]).
    ///
    /// `photos` empty, it is the active photo's alone, refused as above. Otherwise it is the
    /// style on each photo `photos` names, each once, in the order given, as `Export` names
    /// them (decision 109): one batch, every step of every photo it changes in it; the
    /// active photo, where named, changed at once; the others by one `apply-style` job,
    /// cancellable and quiet, one such job at a time; a photo that cannot take the style
    /// skipped and named, never refusing the command, the active one among them. Refused
    /// whole while the active photo opens ([`SessionError::NotLive`]). Told by
    /// [`Event::Batch`].
    ApplyStyle {
        name: String,
        file: String,
        mode: StyleMode,
        tools: Vec<(String, ToolValues)>,
        photos: Vec<PathBuf>,
    },
    /// Apply an edit copied from the photo `from`, the app's Apply Edit (decisions 106 and
    /// 109; `docs/history.md`, A batch on several photos), as one change of source Style
    /// noted `history-applied-from` with `from`'s file name ([`Note::applied_from`]): each
    /// of `tools` set as [`Command::SetTool`] sets it, checked and refused alike, all or
    /// none, a step of each tool it changes, each in the command's batch, one step's too, as
    /// [`Command::ApplyStyle`] in [`StyleMode::Append`] sets them. A copied edit has no name,
    /// no file and no mode: the styles applied, [`Values::styles`], and every step's list
    /// stay as they were. One that changes nothing makes no step. Refused inside a
    /// [`Command::Step`] ([`SessionError::NotInStep`]).
    ///
    /// `photos` as [`Command::ApplyStyle`]'s: empty, the active photo's alone, refused as
    /// above; otherwise one batch on each photo named, the active photo, where named,
    /// changed at once, the others by one `apply-edit` job, a photo that cannot take the edit
    /// skipped and named. Told by [`Event::Batch`], its `what` [`Batched::Edit`].
    ApplyEdit {
        from: PathBuf,
        tools: Vec<(String, ToolValues)>,
        photos: Vec<PathBuf>,
    },
    /// Clear the style `name` from `file`, the item of the styles applied that is that style,
    /// by its file for a built-in's, `builtin:<id>`, else by its name (decisions 106 and 109):
    /// each tool it set whose state is still the one
    /// the style left goes back to its state before the style, and the style leaves the
    /// styles applied, as one change of source Style noted `history-clear-style` with its
    /// name, a step of each tool put back sharing a batch, the last holding the list; a tool
    /// changed since keeps its value; with none put back, a step holding the list alone.
    /// One Undo takes it back, the list included. Refused where no item of the list is that
    /// style ([`SessionError::UnknownStyle`]), and so is a `ClearStyle` inside a [`Command::Step`]
    /// ([`SessionError::NotInStep`]).
    ClearStyle { name: String, file: String },
    /// Take back the batch `batch`, a style on several photos, from any photo (decision 109),
    /// the notice's Undo: on each of its photos what Undo would do there for it, the active
    /// one by its own Undo where that would take it back, the others by an `undo-batch` job,
    /// quiet and cancellable, a photo changed since keeping it and named; a batch whose job
    /// still runs cancelled first. Told by [`Event::Batch`]. A batch the session does not
    /// remember, of the latest 64, refused ([`SessionError::UnknownBatch`]).
    UndoBatch { batch: BatchId },
    /// A view-only peek, for H's planned peek (decision 78; the History tab's rocker sends
    /// [`Command::Enable`]): the live frame shows the tool as if it were reset while `hidden`, off for a switched tool and at its defaults for one
    /// every photo runs, whose operation is never skipped; with `hidden` false, as the edit
    /// has it again. View state, as [`Command::Resize`] is, never a command on the edit: no
    /// history step, nothing written, no export, still or thumbnail changed, a gesture
    /// under way left under way, and taken on a photo opening or open for viewing only.
    /// It ends as the photo closes or another opens. Reported as [`ToolState::hidden`];
    /// a tool the session lacks is refused ([`EditError::UnknownTool`]); with no photo
    /// open, nothing. A tool's colour picker, which would read the view and write the
    /// edit, measures nothing and applies no reading while any tool is hidden, its reading
    /// due waiting until all are shown, and none turns on meanwhile
    /// ([`SessionError::Hidden`]); the Colour picker's, which reads the frame shown and
    /// writes nothing, is untouched.
    Hide { tool: String, hidden: bool },
    /// Write the open photo's edit again after its last write failed, as a client's Try
    /// again does; otherwise nothing. It changes no value and leaves a gesture under way,
    /// and is reported [`Event::Saved`] or failed as any write is.
    RetrySave,
    /// Count each frame for the scopes, the totals and these graphs, or, with `None`, as
    /// until a client first asks, count nothing. Asking for what the frame shown was not
    /// counted for counts that frame again, without rendering.
    Scopes(Option<Graphs>),
    /// The active colour picker (decision 79; `docs/pickers.md`): turned on, its point or
    /// area moved, switched between them, reset or turned off, a tool's or the Colour
    /// picker's, and a tool's pickers' settings and channel. View state,
    /// never a command on the edit, though a tool's picker writes the edit: its tool
    /// turned on with it, and its readings applied through the tool's pick, the first
    /// after it turns on and each after its region moves, a drag's one gesture. Answered by
    /// [`Event::Picker`]; `On` refused before the photo is live ([`SessionError::NotLive`]),
    /// for a tool's picker on a photo open for viewing only ([`SessionError::ViewOnly`]) or
    /// while `Hide` hides a tool ([`SessionError::Hidden`]),
    /// and for a picker no tool declares ([`SessionError::UnknownPicker`]); a point, an
    /// area, a switch or a reset with no picker on ([`SessionError::NoPicker`]); a
    /// switch, a point for an area picker or an area for a point picker, of a tool's
    /// picker that takes one kind ([`SessionError::OneKind`]); a setting no picker of the
    /// tool reads ([`SessionError::UnknownSetting`]).
    Picker(PickerCommand),
    /// Cancel a job, as its progress's cancel does (decision 57): a queued job never
    /// runs, and a running one stops at its body's next check, its GPU task dropped
    /// before its next step. Refused for a job that cannot be cancelled
    /// ([`SessionError::NotCancellable`]); one that has ended changes nothing.
    CancelJob { job: JobId },
    /// Try a failed job again, as its row's Try again does (decision 72): runs the command
    /// the job left the session as it offered [`jobs::Offer::Retry`], as if it were sent
    /// now, so an export takes each photo's edit as it is at this moment (D12). Its job's
    /// `Added` names this command and `retries: Some(job)`. A retry is used once; one not
    /// kept, used already or older than the latest [`RETRIES_KEPT`], is refused
    /// ([`SessionError::NotRetryable`]).
    RetryJob { job: JobId },
    /// Export `photos` with `settings` (decision 56): a job, darktable's "export images",
    /// one at a time, a later one queued behind it, its `Added` naming this command. Each
    /// photo's edit is taken as this command is handled (D12): the open photo's as the
    /// session holds it, every other's from its sidecar once the edits handed to the
    /// writer before are written, so a change sent after Export is absent from its file.
    /// Its progress comes as [`Event::Job`], each photo's start and result and the job's
    /// counts as [`Event::Export`]; [`Command::CancelJob`] cancels it.
    Export {
        photos: Vec<PathBuf>,
        settings: ExportSettings,
        /// The person's folders and name, which the variables give; the client's, since the
        /// engine reads no platform folder (decision 43).
        places: Places,
    },
    /// What the Export dialog shows under its rows for these `photos` and `settings`,
    /// answered as [`Event::ExportPreview`] (decision 56): a `UserForeground` job with
    /// no progress, on a job worker, that writes and makes nothing. The preview before it
    /// is cancelled and sends nothing, so the answer to the latest command is the one a
    /// client keeps. `places` are the person's folders and name, as for
    /// [`Command::Export`].
    PreviewExport {
        photos: Vec<PathBuf>,
        settings: ExportSettings,
        places: Places,
    },
    /// What the Metadata tool shows of these `photos`, any of the collection's, as
    /// [`SelectionCommand`]'s photos name them (decision 110): answered as
    /// [`Event::Summary`] by a job with no progress, on a job worker, which a later
    /// `Summarise` cancels. The job reads the facts the session does not have yet, each
    /// photo's once, kept for the next summary, a cancel keeping those read; while it reads
    /// them it answers again, with the same `through`, at most every 250 ms, the rows not
    /// read yet `Waiting`. A photo the collection lacks counts as one with no facts. Not a
    /// command on the edit: it ends no gesture.
    Summarise { photos: Vec<PathBuf> },
    /// A library command (decision 54): opening a folder, closing it, or asking for its
    /// photos' thumbnails, or those of photos opened alone. An open is a cancellable job on darktable's `UserBackground`
    /// queue, its progress as [`Event::Job`], its `Added` naming this command, and what it
    /// finds as [`Event::Library`], each naming this command's number; it cancels the
    /// reading before it. A close cancels it and answers [`LibraryEvent::Closed`]. Opening a
    /// folder opens no photo: [`Command::Open`] does.
    ///
    /// Each thumbnail asked for is a job on darktable's `SystemForeground` queue, as
    /// darktable's thumbnail loads: a stack, the newest asked first, deduplicated by photo
    /// and size, so one asked for again while queued moves to the top and one being read is
    /// not read twice; past 30 the oldest is dropped, and a client asks again for a photo
    /// still on screen. It has no progress, and its picture comes as
    /// [`LibraryEvent::Thumbnail`], naming the open of its folder. A new open or a close
    /// cancels those not yet sent; with no folder open nothing is read. A photo opened
    /// alone's, asked for by its path ([`LibraryCommand::PhotoThumbnails`]), is read the
    /// same way from its own file, whatever is open, and comes as
    /// [`LibraryEvent::PhotoThumbnail`], naming the latest open or close.
    Library(LibraryCommand),
    /// A command on the selection (decision 37; [`SelectionCommand`]): the photos set, one
    /// added or removed, a range, all, none, the selection inverted, the unedited photos,
    /// or the previous selection, answered by [`Event::Selection`] where it changed. View
    /// state, never a command on the edit; one that leaves the active photo out closes it,
    /// as [`Command::Close`] does, and the previous selection opens its active photo as
    /// [`Command::Open`] does. A photo named by `Set`, `Add` or `Range`'s `to` that is
    /// neither one of the collection's, the folder open's as listed, nor the active photo
    /// is refused ([`SessionError::NotInCollection`]); one `Remove` or `Range`'s `order`
    /// names is passed over. `Previous` with no earlier selection is refused
    /// ([`SessionError::NoPreviousSelection`]).
    Selection(SelectionCommand),
    /// A command of the disk cache's (decision 76).
    ///
    /// - [`CacheCommand::Limit`], the limit as `cache.limited` and `cache.limit` now give
    ///   it ([`crate::settings::cache_limit`]), for settings that apply at once: lowered or
    ///   turned on, an eviction, a `SystemBackground` job with no progress, unless one is
    ///   queued already; one running, the start's walk among them, takes it in and runs
    ///   once more. Raised, the same or turned off, none. With no cache, nothing.
    /// - [`CacheCommand::Sizes`], answered as [`Event::Cache`]: at once with the sizes the
    ///   handle counts where a walk has run, then by a `SystemBackground` walk, one at a
    ///   time, with what other processes did meanwhile. With no cache,
    ///   [`CacheEvent::NoCache`].
    /// - [`CacheCommand::Clear`], a limited kind's entries removed by a cancellable job on
    ///   darktable's `UserBackground` queue, its progress as [`Event::Job`], its `Added`
    ///   naming this command, the sizes answered again as it ends. Refused for a kept
    ///   kind ([`SessionError::CacheKept`]), for a kind a Clear is clearing already
    ///   ([`SessionError::CacheClearing`]) and with no cache ([`SessionError::NoCache`]).
    Cache(CacheCommand),
    /// A test's synthetic GPU job, started as a command starts a job.
    #[cfg(test)]
    #[serde(skip)]
    Synthetic(crate::jobs::testing::Synthetic),
    /// Holds the first render step of each photo of the next export for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldExport(export_job::testing::Hold),
    /// Holds the next export preview before it looks, for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldPreview(export_job::testing::Hold),
    /// Holds the next summary before it is built, for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldSummary(export_job::testing::Hold),
    /// Holds the next folder's reading before it begins, or the job of the next photos opened
    /// alone once it has sent their edit states, for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldFolder(export_job::testing::Hold),
    /// Holds the next tree's walk once its root is listed, before it walks, for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldWalk(export_job::testing::Hold),
    /// Holds each thumbnail the next [`LibraryCommand::Thumbnails`] or
    /// [`LibraryCommand::PhotoThumbnails`] asks for before it is read, for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldThumbnails(export_job::testing::Hold),
    /// Holds the next open's decode, the decode slot taken, for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldDecode(export_job::testing::Hold),
    /// Cuts the next live frame at Fit before each pass and holds it once its first chunk
    /// is submitted, before the next, for a test (decision 112).
    #[cfg(test)]
    #[serde(skip)]
    HoldChunks(export_job::testing::Hold),
    /// Holds the next [`CacheCommand::Clear`] at each progress it tells, before each
    /// removal, for a test.
    #[cfg(test)]
    #[serde(skip)]
    HoldClear(export_job::testing::Hold),
}

/// What a client must be granted to send a command (decision 108): five scopes, each
/// including those before it, and `Person`, the person's own client's alone, never
/// granted to an agent; a client granted `granted` may send `command` exactly when
/// `granted >= command.access()`. Nothing checks it yet; the session will, per
/// connection, once agents join it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Access {
    /// Reads: the values, the history, the photo's metadata, renders, thumbnails, the
    /// selection.
    View,
    /// Changes to the open photo's edit, and Undo and Redo.
    EditOpenPhoto,
    /// What is open and shown: a photo opened or closed, a folder, the selection; and
    /// edits of photos that are not open.
    Photos,
    /// Files written from the photos: an export, and its preview.
    Export,
    /// Changes beyond the photos shown: the person's settings, the disk cache, and later
    /// Move to…, Copy to…, Rename and Delete.
    Organise,
    /// The person's own: the shared view and the live picker, and the history's rewrites,
    /// which an agent is never granted (decision 108): its renders and scopes are its own,
    /// its picks one-shot, and its undo only of its own newest change.
    Person,
}

/// How [`Command::ApplyStyle`] applies a style (decision 106), as the person chooses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StyleMode {
    /// Sets the style's tools alone.
    #[default]
    Append,
    /// Resets the whole edit first, as [`Command::Reset`] does, then sets them.
    Replace,
}

/// The mode is kept as the Styles tool's setting `styles.mode`, by its id, darktable's
/// append and overwrite.
impl apertrust_base::settings::Choice for StyleMode {
    const OPTIONS: &'static [(StyleMode, &'static str)] = &[
        (StyleMode::Append, "append"),
        (StyleMode::Replace, "replace"),
    ];
}

/// Whether `command` acts on the open photo's edit, as every command does but these: the
/// values are reported after every command on the edit, and such a command ends a
/// gesture under way, but a `Step` refused as `DefaultSource` or `EmptyStep`, and is
/// refused on a photo open for viewing only, and on a photo not yet live.
fn on_edit(command: &Command) -> bool {
    match command {
        Command::Open(_)
        | Command::Close
        | Command::Resize { .. }
        | Command::View(_)
        | Command::Scopes(_)
        | Command::Hide { .. }
        | Command::Picker(_)
        | Command::CancelJob { .. }
        | Command::RetryJob { .. }
        | Command::Export { .. }
        | Command::PreviewExport { .. }
        | Command::Summarise { .. }
        | Command::Library(_)
        | Command::Selection(_)
        | Command::Rate { .. }
        | Command::SetMetadata { .. }
        | Command::RenameCopy { .. }
        | Command::Cache(_) => false,
        #[cfg(test)]
        Command::Synthetic(_)
        | Command::HoldExport(_)
        | Command::HoldPreview(_)
        | Command::HoldSummary(_)
        | Command::HoldFolder(_)
        | Command::HoldWalk(_)
        | Command::HoldThumbnails(_)
        | Command::HoldDecode(_)
        | Command::HoldChunks(_)
        | Command::HoldClear(_) => false,
        _ => true,
    }
}

impl Command {
    /// Whether the session reports [`Event::Values`] after this command, as it does after
    /// every command on the edit (`on_edit`), refused or not: a client waiting for the
    /// values through a command it sent waits only for one this holds for.
    pub fn reports_values(&self) -> bool {
        on_edit(self)
    }

    /// The scope a client needs to send this command (decision 108), from the command
    /// alone: where what a command does depends on the session's state (the active
    /// picker's moves, a job's cancel or retry), the most it can do. Every command on the
    /// edit (`on_edit`) needs at least [`Access::EditOpenPhoto`], and a [`Command::Step`]
    /// the most any of its commands needs, each checked against its own, so one holding
    /// [`Command::Reset`] needs [`Access::Person`]. A command naming photos, which can
    /// reach photos that are not open, needs [`Access::Photos`].
    pub fn access(&self) -> Access {
        match self {
            Command::Open(_) | Command::Close => Access::Photos,
            Command::Resize { .. } | Command::View(_) => Access::Person,
            Command::SetControl { .. }
            | Command::ResetControl { .. }
            | Command::ResetTool { .. }
            | Command::SetTool { .. }
            | Command::Enable { .. }
            | Command::CancelGesture { .. }
            | Command::Keep { .. }
            | Command::ApplyPreset { .. }
            | Command::Set { .. }
            | Command::RenameCopy { .. }
            | Command::ClearStyle { .. }
            | Command::RetrySave => Access::EditOpenPhoto,
            // Crossing a remembered batch, they move it on its other photos too (decision 109).
            Command::Undo | Command::Redo => Access::Photos,
            Command::Rate { photos, .. }
            | Command::SetMetadata { photos, .. }
            | Command::ApplyStyle { photos, .. }
            | Command::ApplyEdit { photos, .. } => {
                if photos.is_empty() {
                    Access::EditOpenPhoto
                } else {
                    Access::Photos
                }
            }
            Command::Reset
            | Command::GoTo { .. }
            | Command::Compress { .. }
            | Command::Truncate { .. }
            | Command::DiscardHistory => Access::Person,
            Command::Step { commands, .. } => commands
                .iter()
                .map(Command::access)
                .fold(Access::EditOpenPhoto, Access::max),
            Command::UndoBatch { .. } => Access::Photos,
            Command::Hide { .. } | Command::Scopes(_) => Access::Person,
            Command::Picker(picker) => match picker {
                PickerCommand::On {
                    picker: PickerRef::ColourPicker | PickerRef::Tool { .. },
                    ..
                }
                | PickerCommand::Point { .. }
                | PickerCommand::Area { .. }
                | PickerCommand::Switch
                | PickerCommand::Reset
                | PickerCommand::Settings { .. }
                | PickerCommand::Channel { .. }
                | PickerCommand::Off => Access::Person,
                PickerCommand::Once { .. } => Access::EditOpenPhoto,
            },
            // It can stop, or run again, an export, a folder's open or a cache's Clear.
            Command::CancelJob { .. } | Command::RetryJob { .. } => Access::Organise,
            Command::Export { .. } | Command::PreviewExport { .. } => Access::Export,
            Command::Summarise { .. } => Access::View,
            Command::Library(command) => match command {
                LibraryCommand::Open(library::Source::Folder(_) | library::Source::Photos(_))
                | LibraryCommand::Close => Access::Photos,
                // Import's reading of a source and its preview, any folder as the library's `Open`.
                LibraryCommand::ListSource { .. }
                | LibraryCommand::CancelListing { .. }
                | LibraryCommand::CheckSource { .. }
                | LibraryCommand::SourceThumbnails { .. }
                | LibraryCommand::ListVolumes
                | LibraryCommand::WatchCards { .. }
                | LibraryCommand::StopWatchingCards
                | LibraryCommand::SourceSubfolders { .. }
                | LibraryCommand::PreviewImport { .. } => Access::Photos,
                LibraryCommand::Thumbnails { .. }
                | LibraryCommand::PhotoThumbnails { .. }
                | LibraryCommand::Subfolders { .. } => Access::View,
                // The person's setting `library.raw_thumbnails_from`.
                LibraryCommand::RawThumbnails(_) => Access::Organise,
                // It copies photos into the person's folders.
                LibraryCommand::Import { .. } => Access::Organise,
            },
            Command::Selection(selection) => match selection {
                SelectionCommand::Set(_)
                | SelectionCommand::Add(_)
                | SelectionCommand::Remove(_)
                | SelectionCommand::Range { .. }
                | SelectionCommand::All
                | SelectionCommand::Clear
                | SelectionCommand::Invert
                | SelectionCommand::Unedited
                | SelectionCommand::Previous => Access::Photos,
            },
            Command::Cache(cache) => match cache {
                CacheCommand::Sizes => Access::View,
                CacheCommand::Limit(_) | CacheCommand::Clear { .. } => Access::Organise,
            },
            // The tests' own start jobs; the top scope, so never the loosest case.
            #[cfg(test)]
            Command::Synthetic(_)
            | Command::HoldExport(_)
            | Command::HoldPreview(_)
            | Command::HoldSummary(_)
            | Command::HoldFolder(_)
            | Command::HoldWalk(_)
            | Command::HoldThumbnails(_)
            | Command::HoldDecode(_)
            | Command::HoldChunks(_)
            | Command::HoldClear(_) => Access::Organise,
        }
    }
}

/// What the live viewport of `viewport` bounds, over a raw uploaded as `sensor`, is
/// planned within: `limits`, its budget less the colour pickers' buffers, which the plan's
/// memory counts (decision 79).
fn viewport_limits(limits: &Limits, viewport: [u32; 2], sensor: &ImageDesc) -> Limits {
    let reserved = crate::picker::reserved(viewport, [sensor.width, sensor.height]);
    Limits {
        budget: limits.budget.saturating_sub(reserved),
        ..*limits
    }
}

/// The region the detail renders at its scale for the view placed as `placed` (decision 99):
/// `kept`'s, the one it rendered last, where that is at the same scale, inside the image
/// and holds the visible rectangle, so a pan inside it, or an edit, keeps it; else the one
/// [`crate::view::rendered`] grows round the visible rectangle within what `limits` bind,
/// of the same size as before at the same scale and bounds, so the detail's plan updates in
/// place. An error where even the visible rectangle passes one binding.
fn detail_region(
    kept: Option<&Detail>,
    placed: &Placement,
    anticipate_move: f64,
    limits: &Limits,
) -> Result<[u32; 4], String> {
    if let Some(kept) = kept {
        let [x, y, width, height] = kept.region;
        let inside = x + width <= placed.size[0] && y + height <= placed.size[1];
        if kept.scale == placed.render && inside && crate::view::covers(kept.region, placed.visible)
        {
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
fn bound_detail(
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

/// The tools a command changes: one, by its id; `Some(None)` for every tool, as
/// `Reset` changes them; `None` for none, as a command off the edit, an operation's
/// parameter and `RetrySave`.
fn changed_tool(command: &Command) -> Option<Option<String>> {
    match command {
        Command::SetControl { tool, .. }
        | Command::ResetControl { tool, .. }
        | Command::ResetTool { tool }
        | Command::SetTool { tool, .. }
        | Command::Enable { tool, .. }
        | Command::CancelGesture { tool }
        | Command::Keep { tool, .. }
        | Command::ApplyPreset { tool, .. } => Some(Some(tool.clone())),
        Command::Reset => Some(None),
        _ => None,
    }
}

/// Whether `command` moves through the history or rewrites it: Undo, Redo, `GoTo`,
/// Compress, Truncate or Discard History.
fn history_move(command: &Command) -> bool {
    matches!(
        command,
        Command::Undo
            | Command::Redo
            | Command::GoTo { .. }
            | Command::Compress { .. }
            | Command::Truncate { .. }
            | Command::DiscardHistory
    )
}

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

/// The extensions of the files [`Command::Open`] can decode, upper case and without the
/// dot: what a client's open dialog offers.
pub fn raw_extensions() -> &'static [&'static str] {
    apertrust_raw::extensions()
}

/// What the session tells its client.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Event {
    /// The opening photo's picture until its first live frame (decision 77): from its
    /// open's job, so only its number orders it against the engine thread's events.
    OpenPreview(OpenPreview),
    /// The photo an open opened, from its raw's metadata and its sidecar, before the
    /// decode (decision 77); its values follow, not yet live. Sent again, with the same
    /// open's number, where the photo turns view-only as a newer sidecar is taken in
    /// (`docs/history.md`, Behaviour), its values following.
    Opened(Photo),
    /// Every tool's controls and the unowned parameters, after an open or a change.
    Values(Values),
    /// A new frame to show.
    ///
    /// The one event with no data form, as it holds a GPU buffer: serializing it is
    /// serde's error, and deserializing never gives it. The remote protocol sends a frame
    /// as a binary message (decision 59; `docs/session-protocol.md`, Where it lives).
    #[serde(skip)]
    Frame(Frame),
    /// What a frame holds, counted for the scopes, about a frame after it; `through`
    /// names the frame by the commands it includes.
    Scopes(Reading),
    /// The active colour picker's reading (decision 79), after the frame it measured, as
    /// it turns on and whenever its region or the frame's colour under it changes; `None`
    /// as it turns off. `through` is the reading's, or with none every command the session
    /// had applied as the picker turned off, so a client knows which of its commands the
    /// picker's end answers.
    Picker {
        through: u64,
        reading: Option<PickerReading>,
    },
    /// `path` holds the edit as it stood after the first `through` commands
    /// ([`Session::send`] numbers them): written, or, where the file held it already,
    /// reported with no write, as after a cancel or a tool picker's completed command
    /// whose pick wrote nothing; never proof of a new write.
    Saved {
        path: PathBuf,
        through: u64,
    },
    /// What a job with a progress did (decision 57), everything its row shows (decision
    /// 72), in order for each job: added, with its queue, title, whether it can be
    /// cancelled and the rest of its row as it starts; then its states, progress, title,
    /// detail and destination, each a fact by job; then its end, with its outcome,
    /// failure and offers. `command`, on `Added`, is the number [`Session::send`] gave the
    /// command that started the job, so a client knows its own; `None` on the rest.
    Job {
        event: JobEvent,
        command: Option<u64>,
    },
    /// What an export job (decision 56) did with its photos, in order: each photo's start
    /// and result, then the job's counts. `job` is the job its `Event::Job` names.
    Export {
        job: JobId,
        status: ExportStatus,
    },
    /// The Export dialog's feedback for [`Command::PreviewExport`], the command numbered
    /// `through`. A client keeps the answer with the highest `through`: a preview
    /// cancelled in time sends nothing, but one that had finished sends its answer.
    ExportPreview {
        through: u64,
        preview: Box<ExportPreview>,
    },
    /// The Metadata tool's summary of the photos [`Command::Summarise`] named, the command
    /// numbered `through` (decision 110). A client keeps the answer with the highest
    /// `through`; one built again as facts arrive has the same.
    Summary {
        through: u64,
        summary: Arc<facts::Summary>,
    },
    /// What a [`Command::Library`] found or did, each naming the command it answers: a
    /// client keeps the number of its latest open or close and drops the rest.
    Library(LibraryEvent),
    /// The disk cache's sizes, each kind's, the limited kinds' together and the limit, or
    /// that the session has none (decision 76): a fact, the whole cache, answering
    /// [`CacheCommand::Sizes`] and sent again as a [`CacheCommand::Clear`] ends.
    Cache(CacheEvent),
    /// The open photo's history (decision 78): its steps, its end and what Undo and Redo
    /// would do, after its values not yet live as it opens, and once in each batch whose
    /// commands changed the log, its end or the undo records, after the batch's values and
    /// before its frame; a gesture's `done: false` changes send none.
    History(History),
    /// The selection and the active photo (decision 37): once a turn in which either
    /// changed, or whether there is an earlier selection ([`Selection::previous`]), after its
    /// other events. One may change `previous` alone, its photos and active photo as the last
    /// told, and a `Previous` is always answered by one, though it tells what the last did:
    /// a client applies each as it applies any.
    Selection(Selection),
    /// The session's one view and where it places the open photo (decision 99), once in
    /// each batch whose commands changed either, after the batch's values and before its
    /// frame, and as a photo opens or turns live where its placement differs.
    View(ViewState),
    /// A style on several photos (decision 109): each photo's change as it lands, and the
    /// batch's end, notices.
    Batch(BatchEvent),
    /// The open photo's rating, reject and colour labels (decision 110): after its history
    /// as it opens, before the decode, and once in each turn that changed them, a
    /// [`Command::Rate`], its Undo or Redo, or a newer file taken in.
    Rating(RatingState),
    /// The open photo's Metadata fields, its copy's name and place (decision 110): after its
    /// rating as it opens, and once in each turn that changed them, a
    /// [`Command::SetMetadata`], a [`Command::RenameCopy`], a rating, their Undo or Redo, or
    /// a newer file taken in.
    Metadata(MetadataState),
    /// A photo's rating changed, as its write was handed over, so a client's cell follows:
    /// the open photo's in the turn that changed it, after its `Rating`, or as the turn
    /// closes it.
    Rated {
        photo: PathBuf,
        rating: Rating,
    },
    Failed(SessionError),
}

/// The open photo's rating: [`Event::Rating`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatingState {
    /// How many commands it includes, as [`Values::through`] counts them.
    pub through: u64,
    pub photo: PathBuf,
    pub rating: Rating,
}

/// What an event is about (decision 59, `docs/engine.md`, Events): a fact, the whole
/// current state of its topic, which supersedes the last fact of the same topic, so the
/// latest is enough; or a notice, something that happened once, which a client takes in
/// every time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Topic {
    Fact(Fact),
    Notice,
}

/// The topic a fact states the whole of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fact {
    /// The opening photo's picture: [`Event::OpenPreview`].
    OpenPreview,
    /// Every tool's controls: [`Event::Values`].
    Values,
    /// The frame to show: [`Event::Frame`].
    Frame,
    /// What the frame shown holds: [`Event::Scopes`].
    Scopes,
    /// The active colour picker's reading: [`Event::Picker`].
    Picker,
    /// The Export dialog's feedback: [`Event::ExportPreview`], the latest answer kept.
    ExportPreview,
    /// The Metadata tool's summary: [`Event::Summary`], the latest answer kept.
    Summary,
    /// A job's progress, by job.
    Progress(JobId),
    /// A job's title, darktable's message, by job.
    Title(JobId),
    /// The line under a job's bar, by job.
    Detail(JobId),
    /// Where a job's results go, by job.
    Destination(JobId),
    /// A job's state while it lives, by job.
    State(JobId),
    /// The disk cache's sizes: [`Event::Cache`].
    Cache,
    /// The open photo's history: [`Event::History`].
    History,
    /// The selection and the active photo: [`Event::Selection`].
    Selection,
    /// The session's view and its placement: [`Event::View`].
    View,
    /// The open photo's rating: [`Event::Rating`].
    Rating,
    /// The open photo's Metadata fields: [`Event::Metadata`].
    Metadata,
}

impl Event {
    /// Whether this is a fact, and of which topic, or a notice.
    pub fn topic(&self) -> Topic {
        let fact = match self {
            Event::OpenPreview(_) => Fact::OpenPreview,
            Event::Values(_) => Fact::Values,
            Event::Frame(_) => Fact::Frame,
            Event::Scopes(_) => Fact::Scopes,
            Event::Picker { .. } => Fact::Picker,
            Event::ExportPreview { .. } => Fact::ExportPreview,
            Event::Summary { .. } => Fact::Summary,
            Event::Cache(_) => Fact::Cache,
            Event::History(_) => Fact::History,
            Event::Selection(_) => Fact::Selection,
            Event::View(_) => Fact::View,
            Event::Rating(_) => Fact::Rating,
            Event::Metadata(_) => Fact::Metadata,
            // Each of a job's values is a topic of its own, since each event carries only
            // its own (decision 72); its adding and its end each happen once.
            Event::Job { event, .. } => match *event {
                JobEvent::Progress { job, .. } => Fact::Progress(job),
                JobEvent::Title { job, .. } => Fact::Title(job),
                JobEvent::Detail { job, .. } => Fact::Detail(job),
                JobEvent::Destination { job, .. } => Fact::Destination(job),
                JobEvent::State { job, .. } => Fact::State(job),
                JobEvent::Added { .. } | JobEvent::Ended { .. } => return Topic::Notice,
            },
            // The library's events are about one open, and each comes once: a folder's
            // opening and closing, its subfolders as they were read, a chunk of its
            // photos, which is part of them, its failure, its photos' capture times, and a
            // photo's thumbnail, which answers one ask.
            Event::Opened(_)
            | Event::Saved { .. }
            | Event::Export { .. }
            | Event::Library(_)
            | Event::Batch(_)
            | Event::Rated { .. }
            | Event::Failed(_) => {
                return Topic::Notice;
            }
        };
        Topic::Fact(fact)
    }
}

/// The opening photo's picture (decision 77), the open photo's until its first live
/// frame: a client takes it only for its latest open and before that open's live frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenPreview {
    /// The number of the [`Command::Open`] it is the picture of.
    pub open: u64,
    /// 8-bit RGBA, upright, at most the last [`Command::Resize`]'s longer side, never
    /// larger than the picture itself; none where the photo has neither a rendered
    /// thumbnail nor an embedded picture.
    pub picture: Option<library::Thumbnail>,
    /// Where it came from; with no picture, the camera's, which the raw lacks.
    pub source: PreviewSource,
}

/// Where an opening photo's picture comes from (decision 77).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreviewSource {
    /// The largest of the photo's rendered thumbnails the cache holds, stale or not.
    Rendered,
    /// The camera's embedded picture.
    Embedded,
}

/// The photo the session opened, from its raw's metadata and its sidecar, before its
/// decode (decision 77).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub path: PathBuf,
    /// The number [`Session::send`] gave the [`Command::Open`] that opened it, so a client
    /// tells it from an earlier open's.
    pub open: u64,
    /// The make and model, as the decoder names them.
    pub camera: String,
    /// The developed image at full resolution.
    pub width: u32,
    pub height: u32,
    /// Set when a newer Apertrust wrote the photo's edit: the photo is open for viewing
    /// only, and this says which build wrote it.
    pub view_only: Option<ViewOnly>,
    /// The shooting data the raw's EXIF records, for the caption under the photo: the
    /// exposure time in seconds, the f-number and the focal length in mm; `None` where it
    /// records none or could not be read. The ISO is in `image`'s camera.
    pub exposure_time: Option<f32>,
    pub aperture: Option<f32>,
    pub focal_length: Option<f32>,
    /// The raw's EXIF as the open read it (decision 110), what the Metadata tool shows: the
    /// open's one parse of its metadata, kept; every field `None` where none could be read.
    /// Boxed, as it is large and the caption needs none of it.
    pub exif: Box<apertrust_raw::Exif>,
    /// The file's format as its decoder names it, "DNG", "ARW", "CR3".
    pub format: String,
    /// The raw's size on disk in bytes, as the open read it.
    pub file_size: u64,
    /// The raw's full readout in photosites, its masked borders included, which may be
    /// larger than the developed `width` and `height`.
    pub sensor: [u32; 2],
    /// The photo's image context at full resolution, the one every binding sees, so a
    /// client shows a tool's view and availability of its pending values as the session
    /// will (decision 27): White balance's temperature and tint read the camera's matrix.
    /// Boxed, as the largest part of the photo the session opened.
    pub image: Box<ImageContext>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Values {
    /// Every tool's controls, in the tools' order.
    pub tools: Vec<ToolState>,
    /// Every parameter no tool owns, of the operations an unedited photo runs: the
    /// edit's values over the photo's defaults.
    pub settings: Vec<Setting>,
    /// Whether anything differs from its default for the photo: a control off its default,
    /// the tool on or off, a switched tool that is on, and a tool on by default turned off
    /// (decisions 32 and 115).
    pub edited: bool,
    /// How many commands had been applied: every one [`Session::send`] numbered up to
    /// this, so a client knows which of its changes the values include.
    pub through: u64,
    /// The photo as the edit shows it in the live frame, at full resolution: the developed
    /// image, turned and mirrored where its orientation says (decision 16), unless the
    /// `Hide` hides Orientation, which the viewport fits.
    pub extent: [u32; 2],
    /// Whether the photo is live (decision 77): false from its `Opened` until its raw is
    /// decoded and uploaded, while every command on the edit is refused
    /// ([`SessionError::NotLive`]), and true from the batch of its first live frame.
    pub live: bool,
    /// The styles applied to the photo, newest first, as its history holds them at its end
    /// (decision 106), which the Styles tool lists and [`Command::ClearStyle`] takes off.
    pub styles: Vec<StyleState>,
}

/// A style applied to the photo, as a client lists it (decision 106).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleState {
    /// Its name as applied.
    pub name: String,
    /// Its file name in the styles folder as applied, though it may be renamed or deleted
    /// since.
    pub file: String,
    /// The ids of the tools it set, in the order it set them.
    pub tools: Vec<String>,
}

impl Values {
    /// The size, in pixels, of the frame the viewport renders the photo at for `bounds`,
    /// as `Command::Resize` gives them: the largest with the aspect of the photo as the
    /// edit shows it that fits, never larger than the photo. A client shows a frame
    /// rendered for other bounds at this size until the next arrives.
    pub fn viewport_size(&self, bounds: (u32, u32)) -> (u32, u32) {
        crate::pipeline::fit((self.extent[0], self.extent[1]), bounds)
    }
}

/// One tool's controls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub tool: Id,
    /// Whether the tool is always on for the photo (decision 115): its definition's
    /// [`apertrust_tools::ProcessingDefinition::always_on`], darktable's no on/off button,
    /// a tool [`Command::Enable`] refuses. Every other tool, switched or on by default,
    /// [`Command::Enable`] turns on and off.
    pub always_on: bool,
    /// Whether the edit holds the tool off (decision 115): a switched tool not on, one on
    /// by default turned off. Apart from the history: a tool on by default the history's
    /// end leaves not applied is not `enabled` but not `off`, so a preset, a style or Copy
    /// Edit taken there leaves it as it is.
    pub off: bool,
    /// Whether the tool renders (decisions 32 and 115): a switched tool while it is on; one
    /// on by default but while it is turned off, or the history's end lies before its
    /// default step and darktable leaves it off until its workflow applies it (decision
    /// 78); an always-on tool always. A tool off adds nothing of its own, its controls at
    /// darktable's defaults or at the values it kept.
    pub enabled: bool,
    /// Whether a control differs from its default for the photo, the tool on or off
    /// (decision 115): a tool turned off holding the person's changes is not
    /// `always_on`, not `enabled`, and `edited`; one on at its defaults is not `edited`.
    pub edited: bool,
    /// Whether `Hide` hides it from the view ([`Command::Hide`]): the live
    /// frame shows it as if it were reset, while its controls, `enabled` and `edited` stay
    /// the edit's.
    pub hidden: bool,
    /// Every control, in the definition's order.
    pub controls: Vec<ControlState>,
    /// Every preset row, in the definition's order.
    pub presets: Vec<PresetState>,
    /// Every coordinate of every lossless view, in the definition's order.
    pub views: Vec<CoordinateState>,
    /// Every computed value, in the definition's order (decision 87).
    pub computed: Vec<ComputedState>,
    /// Every readout of its lines of pickers, in the definition's order: Colour
    /// calibration's CCT and the light's colour.
    pub readouts: Vec<ReadoutState>,
    /// Every action at its rows' ends, a menu button's and its menu's among them, in the
    /// page's order, with whether it can run (decision 107).
    pub actions: Vec<ActionState>,
    /// Every warning at its sliders' ends, in the page's order, with whether it shows
    /// (decision 107).
    pub warnings: Vec<WarningState>,
}

/// A warning at a slider's end ([`apertrust_tools::End::Warning`]): whether it shows on
/// the values reported, by the tool's `warning` check on the photo's image context; off
/// where the check panics (decision 107).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarningState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub on: bool,
}

/// An action at a row's end ([`apertrust_tools::ActionEnd`]): whether it can run on the
/// values reported, by the tool's `available` rule asked with its id on the photo's image
/// context, as a control's availability is (decision 107). Never while the photo is open
/// for viewing only, nor for an action not ported; available where the tool's rule panics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub available: bool,
}

/// A readout at a line of pickers' start ([`apertrust_tools::ReadoutDef`]): what the tool
/// gives for the values reported ([`ProcessingTool::readout`]), on the photo's image
/// context, as its preset rows' matching is; `None` where it gives none, or panics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadoutState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub readout: Option<apertrust_tools::pick::Readout>,
}

/// A computed value ([`apertrust_tools::Row::Computed`]): the number its operation
/// computes from the photo as the edit renders it, as `prepare` computes it
/// (`Operation::computed`), asked only while the tool's controls show the row; `None`
/// while hidden, and while the operation computes none, as without a raw's histogram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComputedState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub value: Option<f32>,
}

/// One coordinate of a lossless view (decision 2), which a client sets, resets and keeps
/// as a control, and shows as the session reports it, computing nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoordinateState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub view: Id,
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub coordinate: Id,
    /// The coordinate held through a gesture, else the tool's view of the controls'
    /// values; it may lie outside its range, where the controls put it.
    pub value: f32,
    /// Its value at the tool's defaults for the photo, which a reset goes back to.
    pub default: f32,
    /// The mark its view's controls share, `None` where they differ: marks belong to the
    /// stored controls, which views and presets set together.
    pub mark: Option<Mark>,
    /// Whether it can change the photo: some control it moves can, and the tool says the
    /// coordinate itself can, as White balance's temperature and tint cannot without the
    /// camera's matrix (decision 30). Never on a photo open for viewing only.
    pub available: bool,
}

/// A preset row's state (decision 2): which of its options the controls hold, and
/// which the photo can have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub preset: Id,
    /// The option whose values the controls hold (`ProcessingTool::matching`); `None` for
    /// Custom.
    #[serde(default, deserialize_with = "apertrust_base::wire::id::option")]
    pub matching: Option<Id>,
    /// The options this photo can have, in the row's order, none while it is open for
    /// viewing only; a panel draws the others disabled, and [`Command::ApplyPreset`]
    /// refuses them. An option that turns a picker on (`PresetRow::pickers`) is listed
    /// wherever the photo can be edited, as a picker can start there: a client sends
    /// `PickerCommand::On` for it, and `ApplyPreset` refuses it.
    #[serde(deserialize_with = "apertrust_base::wire::id::vec")]
    pub available: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub control: Id,
    pub value: ControlValue,
    /// Its untouched value for the photo, which a reset goes back to.
    pub default: ControlValue,
    pub mark: Option<Mark>,
    /// Whether it can change anything on this photo while the tool's controls hold the
    /// values reported with it (`ProcessingTool::available`, asked again after every
    /// change, so a control another's value disables follows it; decision 30), never for a
    /// control not ported (`Control::unported`) nor on a photo open for viewing only
    /// ([`Photo::view_only`]), nor for a choice whose photo lists only the option it holds
    /// (decision 30); a panel draws one that cannot as disabled, its value kept.
    pub available: bool,
    /// For a choice, the options this photo lists, by id, in the definition's order
    /// (`ProcessingTool::options`, decision 30), computed once as the photo opened: every
    /// option where the tool's code panics or gives a list that does not hold together. The
    /// session refuses any other; `value` may still hold one, from another photo's edit.
    /// Empty for a control that is no choice.
    #[serde(deserialize_with = "apertrust_base::wire::id::vec")]
    pub options: Vec<&'static str>,
    /// For a number, its range while the tool's controls hold the values reported with
    /// it (`ProcessingTool::range`, decision 30): what a value may hold, what the track
    /// spans at rest and what a key moves, asked again after every change, so a range
    /// another control moves follows it; the definition's where the tool's code panics or
    /// gives one that does not hold, warned of once for the photo. The session refuses a
    /// value outside it, and clamps one a change leaves outside. `None` for a control that
    /// is no number.
    pub range: Option<Range>,
    /// Whether its row shows on this photo at all (`ProcessingTool::visible`, decision 88),
    /// computed once as the photo opened, from its metadata alone: false only for
    /// Exposure's two camera rows where the photo gives them nothing to do. A hidden
    /// control keeps its value and its binding. True where the tool's code panics, warned
    /// of once for the photo.
    pub visible: bool,
    /// A value of the photo's that its row shows after its label
    /// (`ProcessingTool::label_value`, decision 88), as Exposure's camera bias, computed
    /// once as the photo opened; `None` for a row with none, and where the tool's code
    /// panics.
    pub label_value: Option<LabelValue>,
}

/// A rendered frame: RGBA `f32` in the output profile's encoding, rows top to bottom,
/// in a storage buffer the session never writes again while it is the latest frame.
#[derive(Debug, Clone)]
pub struct Frame {
    pub buffer: wgpu::Buffer,
    pub width: u32,
    pub height: u32,
    /// How many commands it includes, as [`Values::through`] counts them; its scopes'
    /// reading names it so.
    pub through: u64,
    pub timings: Timings,
    /// From the first command it answers reaching the session to its publication.
    pub latency_ms: f64,
    /// Where it lies in the photo (decision 99): at Fit, the whole photo at the fitted scale
    /// for the bounds it was rendered for, its origin (0, 0); zoomed past Fit, the detail's
    /// region at the scale rendered, its origin the region's corner, but while the detail
    /// is pending ([`Self::detail_pending`]), the fitted frame's as at Fit.
    pub place: FramePlace,
    /// Zoomed past Fit, the fitted viewport's frame, the whole photo at the fitted scale,
    /// which a client draws, enlarged to the zoom, wherever the detail does not reach,
    /// and which the scopes count and the Colour picker samples (decision 99); `None` at
    /// Fit and while the detail is pending, where the frame is that, and in a detail
    /// frame whose fitted frame follows.
    pub overview: Option<Overview>,
    /// Zoomed past Fit, whether the detail is pending (decision 99): during a gesture
    /// whose change would rerun a whole-image round of the detail, the frame is the fitted
    /// pipeline's, placed as at Fit, which a client draws enlarged where the detail would
    /// be; the detail, its rounds run, follows the gesture's end, its cancel or any other
    /// command that keeps the photo open. `false` otherwise.
    pub detail_pending: bool,
}

/// The fitted viewport's frame beside a zoomed one ([`Frame::overview`]): RGBA `f32`, as a
/// frame is, in a storage buffer the session never writes again while it is the latest
/// frame's overview.
#[derive(Debug, Clone)]
pub struct Overview {
    pub buffer: wgpu::Buffer,
    pub width: u32,
    pub height: u32,
}

impl Frame {
    /// Its pixels, read back, which waits for the GPU: rows top to bottom.
    pub fn download(&self, gpu: &GpuContext) -> Result<Vec<[f32; 4]>, ComputeError> {
        let bytes = u64::from(self.width) * u64::from(self.height) * 16;
        let read = crate::compute::read_buffer(gpu, &self.buffer, bytes)?;
        Ok(bytemuck::pod_collect_to_vec(&read))
    }
}

/// The session's one view, as every client of it shares it (decision 99): [`Event::View`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewState {
    /// How many commands it includes, as [`Values::through`] counts them.
    pub through: u64,
    /// The view as the session places it, its centre clamped to the open photo; with no
    /// photo, as the session holds it. A live photo's clamp is the session's own; an
    /// opening photo's is provisional, so one that fails to open leaves the view as asked.
    pub view: View,
    /// [`crate::view::place`] of it for the open photo and the last bounds; `None` with no
    /// photo or no bounds as it is told. A live photo closing tells nothing where it leaves
    /// the view as told, so the latest fact keeps the closed photo's placement until another
    /// photo's differs or the view changes; a photo that fails to open, or is left while it
    /// opens, after its placement was told, tells the view again with none.
    pub placement: Option<Placement>,
}

/// A picker's kind in [`SessionError::OneKind`]'s words.
fn kind_words(kind: &apertrust_tools::PickerKind) -> &'static str {
    match kind {
        apertrust_tools::PickerKind::Area => "an area",
        apertrust_tools::PickerKind::Point => "a point",
        apertrust_tools::PickerKind::PointArea => "a point or an area",
    }
}

#[derive(Debug, Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum SessionError {
    /// The [`Command::Open`] that [`Session::send`] numbered `open` failed, as `error`
    /// says: the photo before it is closed, its edit saved, and none is open.
    #[error("{error}")]
    Open { open: u64, error: Box<SessionError> },
    /// The command that [`Session::send`] numbered `command` was refused, as `error` says,
    /// and changed nothing: an edit refused, a change on a photo open for viewing only, a
    /// job that cannot be cancelled.
    #[error("{error}")]
    Refused {
        command: u64,
        error: Box<SessionError>,
    },
    #[error(transparent)]
    Decode(#[from] apertrust_raw::Error),
    #[error("only 16-bit mosaics can be developed so far")]
    NotAMosaic,
    #[error("reading the edit: {0}")]
    Sidecar(#[from] sidecar::SidecarError),
    /// A change refused: out of range, of another kind, unknown, or a parameter a tool
    /// owns.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// A change refused because the photo is open for viewing only: a newer Apertrust
    /// wrote its edit ([`Photo::view_only`]).
    #[error(transparent)]
    ViewOnly(#[from] ViewOnly),
    /// A command on the edit refused because the photo is still opening (decision 77):
    /// from its `Open` until its values are live.
    #[error("the photo is still opening")]
    NotLive,
    /// The command numbered `index`, counting from 0, of a [`Command::Step`] was refused,
    /// as `error` says: the whole `Step` is refused and changes nothing.
    #[error("command {index} of the step: {error}")]
    InStep {
        index: usize,
        error: Box<SessionError>,
    },
    /// A command a [`Command::Step`] cannot hold: one not on the edit, `Undo`, `Redo`,
    /// `GoTo`, a cancel or another `Step`.
    #[error("a step holds only changes to the edit's values")]
    NotInStep,
    /// A [`Command::Step`] of [`StepSource::Default`], which the session alone writes.
    #[error("only the session makes a step of the source Default")]
    DefaultSource,
    /// A [`Command::Step`] holding no command.
    #[error("a step holds no command")]
    EmptyStep,
    /// [`Command::GoTo`], or [`Command::Compress`] or [`Command::Truncate`] with a step,
    /// named a step not in the open photo's history.
    #[error("the history has no step {step}")]
    UnknownStep { step: StepId },
    /// A tool that does not hold, left out of the session; or one whose binding failed,
    /// left out of the render until it binds again.
    #[error("the tool {tool} is left out: {source}")]
    Tool {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        source: ToolError,
    },
    /// The edit as it stood after the first `through` commands could not be written to
    /// `path`; it stays in memory, and the next completed change, or closing the photo,
    /// writes it again.
    #[error("saving the edit to {}: {source}", path.display())]
    Save {
        path: PathBuf,
        through: u64,
        #[serde(with = "apertrust_base::wire::io_error")]
        source: io::Error,
    },
    /// Another program changed the live photo's sidecar at `path`, and the session cannot
    /// write over it, as `error` says: a file it cannot read, which it reads again at the
    /// next write, or one now open for viewing only, whose steps not yet saved are not
    /// written (`docs/history.md`, Behaviour).
    /// `through` counts the commands sent when it was found, which the client's save
    /// state, waiting for a write, takes as that write's failure.
    #[error("the edit was not saved to {}: {error}", path.display())]
    NotSaved {
        path: PathBuf,
        through: u64,
        error: Box<SessionError>,
    },
    /// Another program moved the end of the history of the live photo's sidecar at `path`
    /// or dropped part of it, so the session's Undo, Redo or Go to since its last save is
    /// not kept: the other's end stands (`docs/history.md`, Behaviour). So is a Compress,
    /// a Truncate or a Discard History not yet saved: the other's log keeps what it took
    /// out.
    #[error("another program changed the history in {}: the last Undo, Redo, Go to, Compress, Truncate or Discard History was not kept", path.display())]
    MoveNotKept { path: PathBuf },
    /// Another program kept changing the live photo's sidecar while the photo closed, each
    /// write the session made finding it changed again: the edit's steps since its last save
    /// are not written, as [`SessionError::NotSaved`] tells.
    #[error("another program kept changing the file")]
    StillChanging,
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error(transparent)]
    Compute(#[from] ComputeError),
    /// The GPU ran out of memory or refused a command; the frame is not shown.
    #[error("the GPU: {0}")]
    Gpu(String),
    /// The scopes could not be counted or read back; the frames go on without them for
    /// the rest of the session.
    #[error("the scopes are off: {0}")]
    Scopes(String),
    /// A [`Command::View`] past Fit that the session cannot render yet, as the reason
    /// says: an operation or a region the detail's plan refuses, a
    /// visible rectangle larger than the GPU binds, or a detail pipeline the GPU cannot
    /// build. The view is the session's all the same, and
    /// its frames stay at Fit, as [`Frame::place`] says (decision 99).
    #[error("the photo stays at Fit: {0}")]
    Zoom(String),
    /// [`PickerCommand::On`] or [`PickerCommand::Once`] named a picker no tool declares,
    /// or one whose operation the plan lacks once its tool is on; `Once`, the Colour
    /// picker's too.
    #[error("no tool has that colour picker")]
    UnknownPicker,
    /// [`PickerCommand::On`], [`PickerCommand::Once`] or [`PickerCommand::Settings`] named
    /// a setting none of the tool's pickers reads.
    #[error("no colour picker of the tool reads the setting {0}")]
    UnknownSetting(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A colour picker's point, area, switch or reset with no picker on, or with only a
    /// one-shot pick's ([`PickerCommand::Once`]), which takes no moves.
    #[error("no colour picker is on")]
    NoPicker,
    /// A tool's picker that takes one kind, `takes`, was asked for the other (decision
    /// 105): a [`PickerCommand::Switch`], a [`PickerCommand::Point`] for an area picker or
    /// a [`PickerCommand::Area`] for a point picker. The picker stays at its kind and place,
    /// a drag under way going on.
    #[error("the colour picker takes only {}", kind_words(.takes))]
    OneKind { takes: apertrust_tools::PickerKind },
    /// [`PickerCommand::On`] or [`PickerCommand::Once`] named a tool's picker while the
    /// `Hide` hides a tool ([`Command::Hide`]): its reading would be the view's,
    /// not the edit's, and what it wrote would reach the edit and its exports (decision 78).
    #[error("a tool is hidden in the view")]
    Hidden,
    /// [`PickerCommand::On`] or [`PickerCommand::Once`] named a tool's picker that cannot
    /// start with the settings it carries ([`apertrust_tools::ProcessingTool::picker_ready`],
    /// decision 88), as Exposure's toward a reference with none set, so a script cannot pick
    /// toward nothing.
    #[error("the colour picker cannot start with these settings")]
    NotReady,
    /// The colour pickers could not be measured or read back; they are off for the rest
    /// of the session, and the frames go on without them.
    #[error("the colour pickers are off: {0}")]
    Pickers(String),
    /// A [`Command::Selection`] named a photo that is neither one of the collection's, the
    /// folder open's as listed, nor the active photo: the selection is as it was.
    #[error("{} is not among the photos shown", photo.display())]
    NotInCollection { photo: PathBuf },
    /// [`SelectionCommand::Previous`] with no earlier selection to go back to: the selection
    /// is as it was.
    #[error("there is no earlier selection to go back to")]
    NoPreviousSelection,
    /// [`Command::ClearStyle`] named a style the open photo's styles applied do not list
    /// ([`Values::styles`]): nothing changes.
    #[error("the style {name} is not applied to the photo")]
    UnknownStyle { name: String },
    /// [`Command::UndoBatch`] named a batch the session does not remember, of the latest 64
    /// it applied on several photos (decision 109): nothing changes.
    #[error("batch {batch} is not remembered")]
    UnknownBatch { batch: BatchId },
    /// [`Command::CancelJob`] named a job that cannot be cancelled: it goes on.
    #[error("job {job} cannot be cancelled")]
    NotCancellable { job: JobId },
    /// [`Command::RetryJob`] named a job with no retry kept: one that offered none, whose
    /// retry was used already, or one older than the latest [`RETRIES_KEPT`].
    #[error("job {job} cannot be tried again")]
    NotRetryable { job: JobId },
    /// [`CacheCommand::Clear`] named a kept kind, which only its owner's rule or the
    /// person's Remove takes away (decision 76): nothing is removed.
    #[error("the cache's {} are kept, never cleared: Clear takes a limited kind", kind.id())]
    CacheKept { kind: Kind },
    /// [`CacheCommand::Clear`] named a kind a Clear is clearing already: that one goes on.
    #[error("the cache's {} are being cleared already", kind.id())]
    CacheClearing { kind: Kind },
    /// [`CacheCommand::Clear`] with no disk cache: the client handed the session none.
    #[error("there is no disk cache")]
    NoCache,
    /// The walk for the [`CacheCommand::Sizes`] numbered `command` failed: the cache's
    /// folder, or a kind's, cannot be listed.
    #[error("the cache cannot be walked: {source}")]
    CacheWalk {
        command: u64,
        #[serde(with = "apertrust_base::wire::io_error")]
        source: io::Error,
    },
    /// A bug in the engine: what it was doing is dropped, the photo with it.
    #[error("the engine failed: {0}")]
    Panicked(String),
    /// The engine thread has ended, so nothing more will render.
    #[error("the engine stopped")]
    Stopped,
    /// A [`Command::Rate`], [`Command::SetMetadata`] or [`Command::RenameCopy`] with no
    /// photo open or opening.
    #[error("no photo is open")]
    NoPhoto,
    /// A [`Command::SetMetadata`] naming a field none of
    /// `apertrust_library::fields::FIELDS` is, or one of the rating's, which
    /// [`Command::Rate`] sets: it changed nothing.
    #[error("there is no field {field}")]
    UnknownField { field: String },
    /// A [`Command::SetMetadata`] giving `field` what it cannot hold, as `reason` says: it
    /// changed nothing.
    #[error("{field} cannot hold that value: {reason}")]
    FieldValue {
        field: String,
        reason: apertrust_library::fields::TypedError,
    },
}

/// The open photo's Metadata fields: [`Event::Metadata`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataState {
    /// How many commands it includes, as [`Values::through`] counts them.
    pub through: u64,
    pub photo: PathBuf,
    /// Each field the open copy holds but the rating's, by its property, in the order of
    /// the properties, `None` for one cleared; a field unset is not listed.
    pub fields: Vec<(String, Option<FieldValue>)>,
    /// The open copy: its name, place and how many the photo has.
    pub copy: CopyState,
    /// The sidecar's `xmpMM:PreservedFileName`, read-only.
    pub preserved_file_name: Option<String>,
    /// Whether any of it is darktable's, read from its `.xmp`, not yet copied into the
    /// `.apxmp`, which the photo's first write does.
    pub darktable: bool,
}

/// The open virtual copy: its name, empty for none, its number counting from 1, and how
/// many copies the photo has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyState {
    pub name: String,
    pub number: usize,
    pub count: usize,
}

/// Called by the [`Outbox`] when events have arrived that the client may not have seen,
/// from the engine thread, the writer's or a job's.
pub(crate) type Wake = Arc<dyn Fn() + Send + Sync>;

/// A photo decoded and uploaded: what an export's photo starts from.
pub(crate) struct Decoded {
    pub(crate) image: ImageContext,
    pub(crate) input: GpuImage,
    /// What an export's variables read of the raw beside its EXIF.
    pub(crate) shot: Shot,
}

/// What `computed`'s operation computes from the photo as `instances` render it
/// (`Operation::computed`, decision 87): its parameters over its defaults on its input as
/// an export plans the operations up to it, so on the levels rawprepare leaves. `None`
/// where the edit plans no instance of the operation, or the plan fails.
fn computed(
    instances: &[pipeline::Instance],
    image: &ImageContext,
    sensor: ImageDesc,
    computed: &apertrust_tools::Computed,
) -> Option<f32> {
    let target = instances
        .iter()
        .find(|instance| instance.operation.manifest().id == computed.operation)?;
    let slot = &target.operation.manifest().slot;
    let before: Vec<pipeline::Instance> = instances
        .iter()
        .filter(|instance| {
            instance
                .operation
                .manifest()
                .slot
                .pipeline_order(slot)
                .is_le()
        })
        .cloned()
        .collect();
    let start = Instant::now();
    let plan = pipeline::plan(&before, image, sensor, Pipe::Export, &Limits::NONE).ok()?;
    let ms = start.elapsed().as_secs_f64() * 1e3;
    tracing::trace!(target: "perf", "computed {}: planned to {} in {ms:.2} ms", computed.id, computed.operation);
    let at = plan
        .operations
        .iter()
        .position(|operation| operation.id == computed.operation)?;
    let input = match at {
        0 => plan.input,
        _ => plan.operations[at - 1].output_desc,
    };
    let operation = target.operation;
    let params = operation
        .schema()
        .resolve_over(&operation.defaults(image), &target.params)
        .ok()?;
    operation.computed(computed.id, &params, image, &input)
}

/// The options each choice of `tools` lists on `image`, by tool and control
/// (decision 30): [`edit::listed`], every option where a tool's code panics or gives a
/// list that does not hold together, warned of once for the photo.
fn listed_options(
    tools: &[&'static dyn ProcessingTool],
    image: &ImageContext,
) -> BTreeMap<(&'static str, &'static str), Vec<&'static str>> {
    let mut lists = BTreeMap::new();
    for &tool in tools {
        let id = tool.definition().tool.id;
        let choices = tool.definition().controls.iter();
        for control in choices.filter(|c| matches!(c.kind, ControlKind::Choice { .. })) {
            let (listed, failed) = edit::listed(tool, control, image);
            if let Some(message) = failed {
                let control = control.id;
                tracing::warn!(target: "pipe", "tool {id}'s {control} lists every option: {message}");
            }
            lists.insert((id, control.id), listed);
        }
    }
    lists
}

/// What `image` shows of each control's row of `tools`, by tool and control
/// (decision 88): [`edit::photo_rows`], every row shown with no value where a tool's code
/// panics, warned of once for the photo.
fn photo_rows(
    tools: &[&'static dyn ProcessingTool],
    image: &ImageContext,
) -> BTreeMap<(&'static str, &'static str), edit::PhotoRow> {
    let mut shown = BTreeMap::new();
    for &tool in tools {
        let definition = tool.definition();
        let (rows, failed) = edit::photo_rows(tool, image);
        if let Some(message) = failed {
            let id = definition.tool.id;
            tracing::warn!(target: "pipe", "tool {id}'s rows all shown, no values: {message}");
        }
        for (control, row) in definition.controls.iter().zip(rows) {
            shown.insert((definition.tool.id, control.id), row);
        }
    }
    shown
}

/// How the session renders its photo, from the engine's settings
/// ([`crate::settings::Options::view`]), kept while it runs, so a change applies at the
/// next start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewOptions {
    /// The GPU memory a photo is planned within, in bytes (decision 12):
    /// `engine.memory_budget`.
    pub budget: u64,
    /// How much larger than the visible rectangle, on each side, the zoomed view's detail
    /// renders, 1.0 to 2.0 (decision 99; [`crate::view::rendered`]):
    /// `viewer.anticipate_move`.
    pub anticipate_move: f64,
}

impl Default for ViewOptions {
    /// The settings' defaults: [`pipeline::BUDGET`] and [`crate::view::ANTICIPATE_MOVE`].
    fn default() -> ViewOptions {
        ViewOptions {
            budget: pipeline::BUDGET,
            anticipate_move: crate::view::ANTICIPATE_MOVE,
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
    /// change applies at the next start. `cache` is the disk cache the client opened, with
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

    #[allow(
        clippy::too_many_arguments,
        reason = "`start`'s, and the raws a test puts in their place"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "the session thread and its loop; #876 moves it into session/handle.rs"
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
                // drop, which waits for its workers, never waits for them.
                let received = received;
                engine.load = load;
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
                // A listing's chunk sent after a command of the batch, taken first next turn.
                let mut carried = None;
                loop {
                    // Blocks for the next command, unless a chunk waits from the turn
                    // before, then takes every other that has arrived; while a scopes or
                    // picker reading or a GPU task's step is on its way, or a task waits for
                    // one, looks at the GPU between them, as often as `GpuContext::wait`
                    // does.
                    let polling = engine.reading()
                        || engine.pickers.pending()
                        || engine.jobs.background.waiting();
                    // Else until the thumbnail is due, or a task asleep wakes, whichever is
                    // first.
                    let wake = (engine.jobs.background.wakes_at())
                        .map(|at| at.saturating_duration_since(Instant::now()));
                    let wait = if polling {
                        Some(POLL_INTERVAL)
                    } else {
                        // A stale frame's retry too, and at once a fitted frame that follows.
                        [
                            engine.thumbnail_wait(),
                            wake,
                            engine.stale_wait(),
                            engine.overview_wait(),
                        ]
                        .into_iter()
                        .flatten()
                        .min()
                    };
                    let first = if carried.is_some() {
                        carried.take()
                    } else if let Some(wait) = wait.filter(|_| !stopping.load(Ordering::Relaxed)) {
                        match received.recv_timeout(wait) {
                            Ok(first) => Some(first),
                            Err(mpsc::RecvTimeoutError::Timeout) => None,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    } else {
                        match received.recv() {
                            Ok(first) => Some(first),
                            Err(mpsc::RecvError) => break,
                        }
                    };
                    let mut batch = Vec::new();
                    let mut stop = false;
                    // What an open's job read, taken after the commands sent before it and
                    // before those after, which wait for the next turn.
                    let mut staged = None;
                    for item in first.into_iter().chain(received.try_iter()) {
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
                                carried = Some(listing);
                                break;
                            }
                            Inbox::Saved | Inbox::Newer => {}
                            Inbox::Route(route) => engine.routes.push(*route),
                            // The turn starts the next batch job.
                            Inbox::BatchEnded => {}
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
                    let work = || engine.turn(batch, staged);
                    let events = match catch_unwind(AssertUnwindSafe(work)) {
                        Ok(events) => events,
                        Err(panic) => engine.recover(panic.as_ref(), taken),
                    };
                    // The batch's events are one burst, one wake.
                    outbox.send_all(events);
                    // Then, the frame sent, one step of one waiting GPU task, once the
                    // last is done.
                    engine.jobs.step(&engine.gpu);
                }
                engine.finish(received);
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
}

impl Drop for Session {
    /// Ends the thread once its current batch is done: the edit commands still queued
    /// apply, up to one that opens another photo or closes this one, a selection's that
    /// leaves it out among them, nothing more renders, and the edit is saved. Then the jobs end, as [`Control::shutdown`] ends them, cancellable ones
    /// cancelled and the rest finished, the thread stepping their GPU tasks until they
    /// have. The batch and the tasks may submit, so the thread is joined with the submit
    /// gate free, should the dropping thread hold it, as a window's toolkit does.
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

/// Writes edits off the engine thread: only the latest of each file it has been handed,
/// each through a temporary file renamed into place, then tells the client. It keeps, per
/// file, how many edits are still to write and whether the last write failed, so the
/// engine can wait for one file and write a failed one again. It also reads sidecars for an
/// export's snapshot (D12), in order with the writes: every edit handed over before the
/// read is written first.
///
/// Before it writes the live photo's sidecar, it compares the file's size and modified
/// time with those the session last read or it last wrote (`docs/history.md`, Behaviour):
/// where they differ, another program wrote it, so it writes nothing, keeps the newer file
/// as it reads it for the engine ([`Writer::take_newer`]) and wakes it. A photo that is not
/// live is written over its sidecar as read, by size, modified time and hash, as
/// `apertrust-cli edit` writes ([`Writer::write_over`], decision 109). Each file keeps its own
/// generation, so a write is dropped only for its own file's sake.
struct Writer {
    jobs: Option<mpsc::Sender<Order>>,
    state: Arc<(Mutex<Writes>, Condvar)>,
    /// The live photo's sidecar as last read or written, apart from `state`, which a write
    /// takes only once it is done.
    files: Arc<Mutex<Files>>,
    thread: Option<JoinHandle<()>>,
}

/// The sidecars' reading through the edit writer, after the writes handed over before, for
/// a job's worker ([`Writer::reads`]).
#[derive(Clone)]
pub(crate) struct Reads(Option<mpsc::Sender<Order>>);

impl Reads {
    /// Reads the sidecars at `paths`, once every edit handed over before is written; what
    /// this returns hears them in their order, or that the writer has gone.
    pub(crate) fn read(&self, paths: Vec<PathBuf>) -> mpsc::Receiver<Vec<Snapshot>> {
        let (answer, answered) = mpsc::channel();
        if let Some(jobs) = &self.0 {
            let _ = jobs.send(Order::Read { paths, answer });
        }
        answered
    }
}

/// What the writer is asked, in order.
enum Order {
    Write(Job),
    /// Write a photo that is not live over its sidecar as read, once the writes before are
    /// done.
    WriteOver(WriteOver),
    /// Read these sidecars, once the writes before are done, and answer with them.
    Read {
        paths: Vec<PathBuf>,
        answer: mpsc::Sender<Vec<Snapshot>>,
    },
    /// Classify the sidecar of `photo` as a listing does, once the writes before are done,
    /// for the selection, tagged with the folder's open `open` (decision 37).
    Classify {
        photo: PathBuf,
        open: u64,
    },
    /// Write nothing more until the permit's sender drops, for a test.
    #[cfg(test)]
    Hold(mpsc::Receiver<()>),
}

/// One edit to write: its file, its XMP, and how many commands it includes.
struct Job {
    path: PathBuf,
    xml: String,
    through: u64,
    /// Whether the file holds it already, as the edit a cancelled gesture puts back
    /// (decision 42): reported saved, and written only after a failed write.
    held: bool,
    /// Its file's generation as it was handed over ([`Files::generation`]): one handed
    /// before a newer file of it was taken in, or before its photo was watched or left, is
    /// dropped unwritten.
    generation: u64,
    /// What the file holds once it is written, which a newer file is then compared with.
    base: Arc<history::Base>,
}

#[derive(Default)]
struct Writes {
    /// Edits handed over and not yet written, by file.
    pending: BTreeMap<PathBuf, usize>,
    /// The hash of the live photo's sidecar's bytes as last saved, when, and the handover
    /// it answers, for its thumbnail: only `live`'s.
    saved: BTreeMap<PathBuf, ([u8; 32], Instant, u64)>,
    /// The live photo's sidecar, whose saves `saved` keeps.
    live: Option<PathBuf>,
    /// Files whose last write failed.
    failed: BTreeSet<PathBuf>,
    /// Told after each successful write.
    on_saved: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Sidecars asked to be classified and not answered yet.
    classifying: usize,
    /// Each classified, with the folder's open it was asked in, the photo and its state,
    /// for the engine to take.
    classified: Vec<(u64, PathBuf, library::EditState)>,
    /// Told as each is classified.
    on_classified: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// What the writer knows of the live photo's sidecar, which it compares before it writes.
#[derive(Default)]
struct Files {
    /// Its size and modified time as the session last read it or the writer last wrote it,
    /// `None` where there was no file: a write finding another first writes nothing. Held
    /// as it was until the session takes a newer file in, so a newer file it could not read
    /// is never written over.
    known: Option<(PathBuf, Option<Stamp>)>,
    /// What it holds as the session last read it or the writer last wrote it.
    base: Arc<history::Base>,
    /// Each file's generation, kept by file (decision 109), raised as its photo is watched
    /// or left and as a newer file of it is taken: a write of that file handed over before
    /// is dropped unwritten, and no other file's.
    generations: BTreeMap<PathBuf, u64>,
    /// The file as read where a write found it changed, for the engine.
    newer: Option<(PathBuf, Snapshot)>,
    /// Told when a write finds it changed.
    on_newer: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Files {
    /// The file at `path`'s generation, 0 for one never raised.
    fn generation(&self, path: &Path) -> u64 {
        self.generations.get(path).copied().unwrap_or_default()
    }

    /// Raises the file at `path`'s generation: its writes handed over before are dropped.
    fn raise(&mut self, path: &Path) {
        *self.generations.entry(path.to_owned()).or_default() += 1;
    }
}

/// A write over a sidecar as it was read (decision 109), of a photo that is not live: made
/// only where the file still has the stamp `read`, `None` for no file, answered on `answer`.
struct WriteOver {
    path: PathBuf,
    xml: String,
    read: Option<sidecar::FileStamp>,
    /// Its file's generation as it was handed over: raised since, as its photo opened, the
    /// write is dropped.
    generation: u64,
    answer: mpsc::Sender<Over>,
}

/// How a write over a sidecar as it was read ended ([`Writer::write_over`]).
#[derive(Debug)]
pub(crate) enum Over {
    /// Written.
    Written,
    /// The file changed since it was read: nothing written, for the caller to read again.
    Changed,
    /// Its photo was watched, or a newer file of it taken, since it was handed over: nothing
    /// written.
    Dropped,
    /// The file could not be looked at or written.
    Failed(io::Error),
}

impl Writer {
    fn start(outbox: Outbox) -> Writer {
        let (jobs, received) = mpsc::channel::<Order>();
        let state = Arc::new((Mutex::new(Writes::default()), Condvar::new()));
        let shared = Arc::clone(&state);
        let files = Arc::new(Mutex::new(Files::default()));
        let known = Arc::clone(&files);
        let thread = std::thread::Builder::new()
            .name("edit writer".to_owned())
            .spawn(move || {
                while let Ok(first) = received.recv() {
                    // The latest edit of each file, and how many it stands for, since the
                    // last read.
                    let mut writes: Vec<(Job, usize)> = Vec::new();
                    for order in std::iter::once(first).chain(received.try_iter()) {
                        let (paths, answer) = match order {
                            Order::Classify { photo, open } => {
                                // After the edits handed over before, its last among them.
                                let pending = std::mem::take(&mut writes);
                                write_edits(pending, &shared, &known, &outbox);
                                let state = library::sidecar_state(&sidecar::path_for(&photo));
                                let told = {
                                    let (lock, changed) = &*shared;
                                    let mut writes =
                                        lock.lock().unwrap_or_else(PoisonError::into_inner);
                                    writes.classifying = writes.classifying.saturating_sub(1);
                                    writes.classified.push((open, photo, state));
                                    changed.notify_all();
                                    writes.on_classified.clone()
                                };
                                if let Some(told) = told {
                                    told();
                                }
                                continue;
                            }
                            Order::Write(job) => {
                                let queued = writes.iter_mut().find(|(q, _)| q.path == job.path);
                                match queued {
                                    Some((queued, count)) => {
                                        // A held edit in place of one still to write is
                                        // written.
                                        let held = queued.held && job.held;
                                        *queued = Job { held, ..job };
                                        *count += 1;
                                    }
                                    None => writes.push((job, 1)),
                                }
                                continue;
                            }
                            Order::WriteOver(over) => {
                                // After the edits handed over before.
                                let pending = std::mem::take(&mut writes);
                                write_edits(pending, &shared, &known, &outbox);
                                write_over(over, &shared, &known);
                                continue;
                            }
                            Order::Read { paths, answer } => (paths, answer),
                            #[cfg(test)]
                            Order::Hold(permit) => {
                                let _ = permit.recv();
                                continue;
                            }
                        };
                        // Every edit handed over before the read is on disk first (D12).
                        write_edits(std::mem::take(&mut writes), &shared, &known, &outbox);
                        let read = paths.iter().map(|path| Snapshot::read(path)).collect();
                        // A job that has gone hears nothing.
                        let _ = answer.send(read);
                    }
                    write_edits(writes, &shared, &known, &outbox);
                }
            })
            .expect("the edit writer starts");
        Writer {
            jobs: Some(jobs),
            state,
            files,
            thread: Some(thread),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Writes> {
        self.state.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands over the edit to write to `path`, which `xml` holds, as it stood after the
    /// first `through` commands; `held` where the file holds it already, as the edit a
    /// cancelled gesture puts back, reported saved and written only should the last write
    /// of `path` have failed by then.
    fn write(&self, path: PathBuf, xml: String, through: u64, held: bool, base: history::Base) {
        let Some(jobs) = &self.jobs else {
            return;
        };
        let generation = self.files().generation(&path);
        *self.lock().pending.entry(path.clone()).or_default() += 1;
        let _ = jobs.send(Order::Write(Job {
            path,
            xml,
            through,
            held,
            generation,
            base: Arc::new(base),
        }));
    }

    /// Hands over the edit of a photo that is not live, `xml`, to write to `path` over the
    /// file as it was read, `read` its stamp, `None` for no file (decision 109): once the
    /// edits handed over before are written, it is written only where the file still has
    /// that stamp, its size, modified time and hash, through the safe write. Never coalesced
    /// with another write of the file, and dropped where the file's generation rises before
    /// it is written, as its photo opens. What this returns hears how it ended, or that the
    /// writer has gone.
    fn write_over(
        &self,
        path: PathBuf,
        xml: String,
        read: Option<sidecar::FileStamp>,
    ) -> mpsc::Receiver<Over> {
        let (answer, answered) = mpsc::channel();
        let Some(jobs) = &self.jobs else {
            return answered;
        };
        let generation = self.files().generation(&path);
        *self.lock().pending.entry(path.clone()).or_default() += 1;
        let over = WriteOver {
            path,
            xml,
            read,
            generation,
            answer,
        };
        let _ = jobs.send(Order::WriteOver(over));
        answered
    }

    /// What a job reads sidecars through, as [`Writer::read`] reads them: an apply-style
    /// job's photos (decision 109).
    fn reads(&self) -> Reads {
        Reads(self.jobs.clone())
    }

    /// Reads the sidecars at `paths` for an export's snapshot, once every edit handed over
    /// before is written (D12); what this returns hears them in their order, or that the
    /// writer has gone.
    fn read(&self, paths: Vec<PathBuf>) -> mpsc::Receiver<Vec<Snapshot>> {
        self.reads().read(paths)
    }

    /// Asks for the sidecar of `photo` to be classified as a listing classifies it, once
    /// every edit handed over before is written or has failed, off the engine thread, for
    /// the selection, tagged with the folder's open `open`: taken by
    /// [`Writer::take_classified`].
    fn classify(&self, photo: PathBuf, open: u64) {
        let Some(jobs) = &self.jobs else {
            return;
        };
        self.lock().classifying += 1;
        if jobs.send(Order::Classify { photo, open }).is_err() {
            self.lock().classifying -= 1;
        }
    }

    /// The sidecars classified since the last take, oldest first; with `wait`, once every
    /// one asked for is answered.
    fn take_classified(&self, wait: bool) -> Vec<(u64, PathBuf, library::EditState)> {
        let mut state = self.lock();
        while wait && state.classifying > 0 {
            state = (self.state.1)
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        std::mem::take(&mut state.classified)
    }

    /// Calls `classified` as each sidecar asked for is classified.
    fn on_classified(&self, classified: Arc<dyn Fn() + Send + Sync>) {
        self.lock().on_classified = Some(classified);
    }

    /// Holds the writer, for a test: no edit handed over after this is written until the
    /// permit it returns drops.
    #[cfg(test)]
    fn hold(&self) -> mpsc::Sender<()> {
        let (permit, permits) = mpsc::channel();
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Order::Hold(permits));
        }
        permit
    }

    /// Waits until every edit of `path` handed over is written or has failed; or, with
    /// `None`, every edit of every file.
    fn flush(&self, path: Option<&Path>) {
        let mut state = self.lock();
        let waiting = |state: &Writes| match path {
            Some(path) => state.pending.contains_key(path),
            None => !state.pending.is_empty(),
        };
        while waiting(&state) {
            // A writer that has ended writes nothing more.
            if self.thread.as_ref().is_none_or(JoinHandle::is_finished) {
                return;
            }
            state = self
                .state
                .1
                .wait_timeout(state, Duration::from_millis(50))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// The exact bytes acknowledged for this handover, after a real write or a held
    /// packet. Older acknowledgements cannot identify a newer pending edit.
    fn saved_for(&self, path: &Path, through: Option<u64>) -> Option<([u8; 32], Instant)> {
        let through = through?;
        self.lock()
            .saved
            .get(path)
            .filter(|(_, _, saved)| *saved == through)
            .map(|(hash, at, _)| (*hash, *at))
    }

    /// Whether the last write of `path` failed.
    fn failed(&self, path: &Path) -> bool {
        self.lock().failed.contains(path)
    }

    /// Calls `saved` after each successful write.
    fn on_saved(&self, saved: Arc<dyn Fn() + Send + Sync>) {
        self.lock().on_saved = Some(saved);
    }

    /// What the writer knows of the live photo's sidecar.
    fn files(&self) -> std::sync::MutexGuard<'_, Files> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a write found the live photo's sidecar at `path` changed and left it for the
    /// engine, not yet taken.
    fn has_newer(&self, path: &Path) -> bool {
        (self.files().newer.as_ref()).is_some_and(|(at, _)| at == path)
    }

    /// Calls `newer` when a write finds the live photo's sidecar changed.
    fn on_newer(&self, newer: Arc<dyn Fn() + Send + Sync>) {
        self.files().on_newer = Some(newer);
    }

    /// Keeps the saved hash of `live`'s writes alone from now on, the live photo's sidecar,
    /// or of none as a photo closes; `stamp` is its size and modified time as the session
    /// read it, which the next write compares, and `base` what it holds. The writes handed
    /// over before of the sidecar it leaves and of the one it watches are dropped, and no
    /// other file's (decision 109).
    fn watch(&self, live: Option<(&Path, Option<Stamp>, history::Base)>) {
        let path = live.as_ref().map(|(path, ..)| path.to_path_buf());
        {
            let mut files = self.files();
            let left = files.known.as_ref().map(|(left, _)| left.clone());
            for raised in left.iter().chain(&path) {
                files.raise(raised);
            }
            files.newer = None;
            files.known = None;
            files.base = Arc::default();
            if let Some((path, stamp, base)) = live {
                files.known = Some((path.to_owned(), stamp));
                files.base = Arc::new(base);
            }
        }
        let mut writes = self.lock();
        writes.live = path;
        let Writes { saved, live, .. } = &mut *writes;
        saved.retain(|path, _| live.as_ref() == Some(path));
    }

    /// The live photo's sidecar, at `path`, as a write that found it changed read it, once.
    /// Every write of it handed over before is dropped unwritten, and no other file's; the
    /// stamp the writer compares stays as it was until the session takes the file in
    /// ([`Writer::adopt`]).
    fn take_newer(&self, path: &Path) -> Option<Snapshot> {
        let mut files = self.files();
        if files.newer.as_ref().is_none_or(|(at, _)| at != path) {
            return None;
        }
        files.raise(path);
        files.newer.take().map(|(_, snapshot)| snapshot)
    }

    /// The live photo's sidecar at `path` as the session took it in: its `stamp`, which
    /// the next write compares, and `base`, what it holds.
    fn adopt(&self, path: &Path, stamp: Option<Stamp>, base: history::Base) {
        let mut files = self.files();
        files.known = Some((path.to_owned(), stamp));
        files.base = Arc::new(base);
    }

    /// What the live photo's sidecar holds as the session last read it or the writer last
    /// wrote it.
    fn base(&self) -> Arc<history::Base> {
        Arc::clone(&self.files().base)
    }
}

/// Counts `count` edits of `path` as done, and tells the engine, which may wait for them.
fn done(shared: &(Mutex<Writes>, Condvar), path: &Path, count: usize) {
    let (lock, written) = shared;
    let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(left) = state.pending.get_mut(path) {
        *left = left.saturating_sub(count);
        if *left == 0 {
            state.pending.remove(path);
        }
    }
    written.notify_all();
}

/// Writes a photo that is not live over its sidecar as read (decision 109), and answers how
/// it ended: dropped where its file's generation rose since it was handed over, as its photo
/// opened; else written through the safe write only where the file still has the stamp
/// read, its size, modified time and hash, as `apertrust-cli edit` writes, the stamp read
/// again just before the rename ([`apertrust_base::fs::write_if`]), so another program's
/// write can slip in only between that and the rename. No file is read, looked at or
/// written while a lock is held.
fn write_over(over: WriteOver, shared: &(Mutex<Writes>, Condvar), files: &Mutex<Files>) {
    let WriteOver {
        path,
        xml,
        read,
        generation,
        answer,
    } = over;
    let name = sidecar::file_name(&path);
    let current = (files.lock().unwrap_or_else(PoisonError::into_inner)).generation(&path);
    let still = || -> io::Result<bool> { Ok(sidecar::FileStamp::read(&path)? == read) };
    let changed = || {
        tracing::debug!(target: "pipe", "{name} changed since it was read: not written");
        Over::Changed
    };
    let over = if generation < current {
        tracing::debug!(target: "pipe", "{name}: a write handed over before its photo opened, dropped");
        Over::Dropped
    } else {
        match still() {
            Err(error) => Over::Failed(error),
            Ok(false) => changed(),
            Ok(true) => match apertrust_base::fs::write_if(&path, xml.as_bytes(), still) {
                Ok(Some(_)) => Over::Written,
                Ok(None) => changed(),
                Err(error) => Over::Failed(error),
            },
        }
    };
    if let Over::Failed(error) = &over {
        tracing::warn!(target: "pipe", "cannot save {}: {error}", path.display());
    }
    // A caller that has gone hears nothing.
    let _ = answer.send(over);
    done(shared, &path, 1);
}

/// Writes the latest edit of each file in `writes`, with how many edits each stands for,
/// telling the client of each and the engine, which may wait for one, once it is done. A
/// job handed over before the live photo's sidecar was taken in, or before its photo was
/// watched or left, is dropped, and no other file's; one that finds the file changed since
/// the session read it or this wrote it, held or not, writes nothing and leaves the file for
/// the engine. No file is read, looked at or written while a lock is held.
fn write_edits(
    writes: Vec<(Job, usize)>,
    shared: &(Mutex<Writes>, Condvar),
    files: &Mutex<Files>,
    outbox: &Outbox,
) {
    let lock_files = || files.lock().unwrap_or_else(PoisonError::into_inner);
    let done = |path: &Path, count: usize| done(shared, path, count);
    for (
        Job {
            path,
            xml,
            through,
            held,
            generation,
            base,
        },
        count,
    ) in writes
    {
        let start = Instant::now();
        let name = sidecar::file_name(&path);
        let (current, known) = {
            let files = lock_files();
            let known =
                (files.known.as_ref()).and_then(|(at, stamp)| (*at == path).then_some(*stamp));
            (files.generation(&path), known)
        };
        if generation < current {
            tracing::debug!(target: "pipe", "{name}: a write handed over before the file was taken in, dropped");
            done(&path, count);
            continue;
        }
        // An edit the file holds already is written only after a failure.
        let write = !held
            || shared
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .failed
                .contains(&path);
        // The live photo's sidecar changed since the session read it or this wrote it:
        // another program's write, which the engine takes in. Nothing is written or told.
        if let Some(known) = known
            && Stamp::of(&path) != known
        {
            tracing::debug!(target: "pipe", "{name} changed since it was read: taken in first");
            let snapshot = Snapshot::read(&path);
            let told = {
                let mut files = lock_files();
                (files.generation(&path) == generation).then(|| {
                    files.newer = Some((path.clone(), snapshot));
                    files.on_newer.clone()
                })
            };
            done(&path, count);
            if let Some(newer) = told.flatten() {
                newer();
            }
            continue;
        }
        // The stamp of the file this wrote, from the file itself after its rename, so no
        // other program's write after it is taken for it; `None` where nothing was written.
        let result = if write {
            apertrust_base::fs::write_metadata(&path, xml.as_bytes())
                .map(|(_, metadata)| metadata.map(|metadata| Stamp::from_metadata(&metadata)))
        } else {
            Ok(None)
        };
        let failed = result.is_err();
        // A held acknowledgement preserves the original packet, including its build
        // and formatting. Its thumbnail identity must describe those actual bytes, or
        // `UNALTERED` where there is no file, as a cancelled gesture on a photo never
        // edited leaves it.
        let saved_hash = if failed {
            None
        } else if write {
            Some(library::edit_hash(xml.as_bytes()))
        } else {
            match std::fs::read(&path) {
                Ok(bytes) => Some(library::edit_hash(&bytes)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Some(library::UNALTERED),
                Err(_) => None,
            }
        };
        let (event, stamp) = match result {
            Ok(stamp) => {
                if write {
                    let ms = start.elapsed().as_secs_f64() * 1e3;
                    tracing::debug!(target: "pipe", "saved {name} in {ms:.1} ms");
                } else {
                    tracing::debug!(target: "pipe", "{name} holds the edit");
                }
                let event = Event::Saved {
                    path: path.clone(),
                    through,
                };
                (event, stamp)
            }
            Err(source) => {
                tracing::warn!(target: "pipe", "cannot save {}: {source}", path.display());
                let event = Event::Failed(SessionError::Save {
                    path: path.clone(),
                    through,
                    source,
                });
                (event, None)
            }
        };
        // What this wrote is what the next write compares, and what a newer file is
        // compared with; a file that held the bytes or the edit already is as it was.
        if write && !failed {
            // Looked at before the lock, which the engine takes too: a slow mount must not
            // hold it up.
            let stamp = written_stamp(&path, stamp);
            let mut files = lock_files();
            if files.generation(&path) == generation
                && let Some((at, known)) = &mut files.known
                && *at == path
            {
                if let Some(stamp) = stamp {
                    *known = Some(stamp);
                }
                files.base = base;
            }
        }
        // Told before the engine stops waiting, so what it waited for has been reported.
        outbox.send(event);
        let (lock, written) = shared;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(left) = state.pending.get_mut(&path) {
            *left = left.saturating_sub(count);
            if *left == 0 {
                state.pending.remove(&path);
            }
        }
        let mut told = None;
        if failed {
            state.failed.insert(path);
        } else {
            state.failed.remove(&path);
            match saved_hash {
                Some(hash) if state.live.as_ref() == Some(&path) => {
                    let saved = (hash, Instant::now(), through);
                    state.saved.insert(path.clone(), saved);
                }
                _ => {
                    state.saved.remove(&path);
                }
            }
            told = state.on_saved.clone();
        }
        written.notify_all();
        drop(state);
        if let Some(saved) = told {
            saved();
        }
    }
}

/// The stamp of the file this wrote at `path`: `read`, from the file itself after its
/// rename, or where there is none, the file's as it is now, so the next save never takes
/// this one's write for another program's and skips itself. There is none where the file
/// held the bytes already and was not renamed (`Written::Unchanged`), or where its
/// metadata could not be read after the rename. Read again from the path, another
/// program's file put there in that instant would be taken for this one's: a window of
/// the same kind as the one around the rename (`docs/library.md`, Comparing two copies).
fn written_stamp(path: &Path, read: Option<Stamp>) -> Option<Stamp> {
    read.or_else(|| {
        #[cfg(test)]
        slow_stamp(path);
        Stamp::of(path)
    })
}

/// The sidecars a test makes slow to look at for a stamp, as on a slow mount: each with
/// whom to tell once the writer is looking, and what the writer waits for until then.
#[cfg(test)]
type SlowStamp = (PathBuf, mpsc::Sender<()>, mpsc::Receiver<()>);
#[cfg(test)]
static SLOW_STAMPS: Mutex<Vec<SlowStamp>> = Mutex::new(Vec::new());

/// Holds the writer as it looks at `path` for its stamp, where a test asked it to, until
/// the test lets it go.
#[cfg(test)]
fn slow_stamp(path: &Path) {
    let mut slow = SLOW_STAMPS.lock().unwrap_or_else(PoisonError::into_inner);
    let at = slow.iter().position(|(slow, ..)| slow == path);
    if let Some((_, looking, go)) = at.map(|at| slow.remove(at)) {
        drop(slow);
        let _ = looking.send(());
        let _ = go.recv();
    }
}

impl Drop for Writer {
    /// Writes what it still has, then ends.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!(target: "pipe", "edit writer panicked");
        }
    }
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
    /// The batch a style on several photos gives the active photo's change, while it is
    /// applied (decision 109).
    batching: Option<styles::Batch>,
    /// The batches on several photos whose jobs have not ended, in the order sent.
    batches: Vec<Arc<batch::Pending>>,
    /// The latest batches applied on several photos, for their Undo across photos.
    remembered: VecDeque<Arc<batch::Pending>>,
    /// The batches' photos their jobs handed the engine thread, to route.
    routes: Vec<batch::Route>,
    /// The build every edit written records.
    build: String,
    limits: Limits,
    /// `viewer.anticipate_move`: the zoomed view's margin (decision 99).
    anticipate_move: f64,
    load: Load,
    size: Option<(u32, u32)>,
    /// The view as asked (decision 99), normalised: one per session, kept across photos.
    /// Its centre takes the clamp to the photo it is placed on while that photo is live;
    /// an opening photo's placement leaves it as asked ([`Self::view_event`]).
    view: View,
    /// The view and its placement last told as [`Event::View`], which the next is compared
    /// with; the default view and none before any.
    view_told: (View, Option<Placement>),
    /// Whether that placement is an opening photo's, which the view is told again without
    /// where the photo fails to open or is left while it opens ([`Self::view_event`]).
    view_told_opening: bool,
    /// Why the last render stayed at Fit where the view asks for the detail (decision 99),
    /// which the `View` still to be answered is refused with.
    zoom_refused: Option<SessionError>,
    /// Since when the fitted frame has followed the detail (decision 99): a detail frame
    /// went out without its overview, which a turn rendering nothing else renders, the
    /// first command it answers reaching the session then; `None` while none follows.
    overview_behind: Option<Instant>,
    /// After the fitted frame that followed failed to render: how many times in a row, and
    /// when it is due again, [`STALE_FRAME_RETRY`] later, at most [`STALE_FRAME_TRIES`]
    /// times; `None` while none failed.
    overview_retry: Option<(u32, Instant)>,
    /// The number of the last `View` no render has answered yet: one sent while the photo
    /// opens is answered as it goes live ([`Self::answer_view`]).
    view_asked: Option<u64>,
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
    /// What the scopes count of each frame: nothing, or the totals and these graphs.
    graphs: Option<Graphs>,
    /// The scopes' count and readback, made with the first frame counted.
    meter: Option<Meter>,
    /// Whether the scopes failed, which turns them off for the session.
    scopes_failed: bool,
    /// The colour pickers (decision 79): view state, never in the edit.
    pickers: pickers::Pickers,
    /// The session's jobs and the GPU tasks they hand it (decision 57).
    jobs: Jobs,
    /// The disk cache the client handed the session, kept within its limit (decision 76).
    cache: Option<Upkeep>,
    /// The latest export preview's job, which the next one cancels.
    preview: Option<JobId>,
    /// The latest [`Command::Summarise`]'s job, which the next one cancels.
    summarising: Option<JobId>,
    /// The job reading the folder last opened, which the next open or a close cancels, and
    /// whether its last chunk or its failure, or a cancel, came first: whichever does
    /// stands ([`Engine::cancel_job`]).
    folder: Option<(JobId, Arc<AtomicBool>)>,
    /// The folder last opened, with its open's number, whose thumbnails are asked for.
    shown: Option<(u64, PathBuf)>,
    /// The number of the latest open or close, which the thumbnails of photos opened alone
    /// name; 0 before any.
    latest_library: u64,
    /// The thumbnail jobs asked for of that folder, or of photos alone, that may not have
    /// ended, which the next open or a close cancels.
    thumbnails: Vec<JobId>,
    rendered_thumbnails: thumbnail::rendered::State,
    /// The photos' fingerprints read this session, which the thumbnails' slots are keyed by
    /// (decision 53), shared by the thumbnail jobs, the open's job and the live photo's
    /// renders.
    fingerprints: Arc<library::Fingerprints>,
    /// When the live photo last rendered a frame, which a thumbnail's still yields to
    /// (`pipeline::EDITING_QUIET`).
    last_change: pipeline::LastChange,
    /// From which size a photo with no edit shows a render of its raw: the client's
    /// setting, `LibraryCommand::RawThumbnails`.
    raw_thumbnails: library::RawThumbnails,
    /// The jobs listing subfolders inside that folder's tree, which the next open or a close
    /// cancels.
    subfolders: Vec<JobId>,
    /// The root of the tree whose subfolders are listed: the first folder opened, kept
    /// while each later open lies inside it, as Collections shows a folder inside its tree,
    /// so the siblings of the folder last opened can be listed; a close forgets it.
    tree: Option<PathBuf>,
    /// The job walking that tree for each folder's raw count ([`library::walk`]), which a
    /// new root or a close cancels, and an open inside the tree leaves running.
    walk: Option<JobId>,
    /// The job reading the edit states of the photos opened alone, which the next open or
    /// close cancels.
    alone: Option<JobId>,
    /// The latest listing of Import's source, its jobs and its checks, which the next
    /// `ListSource` or a `CancelListing` naming it cancels; opens and closes leave it.
    source: Option<import::SourceListing>,
    /// The job listing the volumes mounted, which the next `ListVolumes` cancels.
    volumes: Option<JobId>,
    /// The watch of the cards coming in, which the next `WatchCards` or a
    /// `StopWatchingCards` ends.
    cards: Option<cards::Watch>,
    /// How a watch reads the volumes: the system's, or a test's.
    card_reader: cards::Reader,
    /// The job previewing an import, which the next `PreviewImport` cancels.
    import_preview: Option<JobId>,
    /// The jobs listing a place's subfolders for the Import tool's Folders tree, each with
    /// its folder, which a second ask for the folder or a `CancelListing` cancels.
    source_subfolders: Vec<(PathBuf, JobId)>,
    /// The selection, of the folder open's photos, and the active photo (decision 37).
    selection: selection::State,
    /// When a frame is published, for a test of the history's merging; else when it is.
    #[cfg(test)]
    published_at: Option<Instant>,
    /// Holds the next export's renders for a test.
    #[cfg(test)]
    export_hold: Option<export_job::testing::Hold>,
    /// Holds the next export preview for a test.
    #[cfg(test)]
    preview_hold: Option<export_job::testing::Hold>,
    #[cfg(test)]
    summary_hold: Option<export_job::testing::Hold>,
    /// Holds the next folder's reading for a test.
    #[cfg(test)]
    folder_hold: Option<export_job::testing::Hold>,
    /// Holds the next tree's walk for a test.
    #[cfg(test)]
    walk_hold: Option<export_job::testing::Hold>,
    /// Holds the next thumbnails asked for, for a test.
    #[cfg(test)]
    thumbnails_hold: Option<export_job::testing::Hold>,
    /// Holds the next open's decode, for a test.
    #[cfg(test)]
    decode_hold: Option<export_job::testing::Hold>,
    /// Holds the next live frame at Fit after its first chunk, for a test.
    #[cfg(test)]
    chunks_hold: Option<export_job::testing::Hold>,
    /// How every live render, the fitted pipeline's and the detail's, is cut into chunks
    /// in place of their own, for a test (decision 112).
    #[cfg(test)]
    chunking: Option<pipeline::Chunking>,
    /// The live frame's chunks still tracked as a zoomed frame's rounds began, one entry a
    /// frame that ran them, for a test (decision 112).
    #[cfg(test)]
    in_flight_at_rounds: Vec<usize>,
    /// The opens whose decode began, and those whose mosaic was uploaded, in order, for a
    /// test.
    #[cfg(test)]
    decoding: Vec<u64>,
    #[cfg(test)]
    uploaded: Vec<u64>,
    /// How many kernels the session has compiled, for a test.
    #[cfg(test)]
    compiled: usize,
    /// How many edits the session has handed the writer, for a test: the writer writes
    /// only the latest of those still waiting, so its saves count fewer.
    #[cfg(test)]
    handed: usize,
    /// Called as a newer sidecar is taken, for a test: another program's write landing
    /// between the take and the write that follows it, at a set point, whatever the timing.
    #[cfg(test)]
    taking: Option<Box<dyn FnMut() + Send>>,
    /// Holds the next Clear of the cache, for a test.
    #[cfg(test)]
    clear_hold: Option<export_job::testing::Hold>,
    /// A GPU error each render raises, for a test.
    #[cfg(test)]
    poison: Option<Poison>,
    /// Whether counting the raw's histogram fails, for a test.
    #[cfg(test)]
    fail_histogram: bool,
    /// Whether a stale frame's refresh raises a GPU error, for a test.
    #[cfg(test)]
    poison_refresh: bool,
}

/// How many turns try to render a frame left at manual mode's exposure, once the raw's
/// histogram is counted after a failure, before it is left as it is (decision 87).
const STALE_FRAME_TRIES: u32 = 3;

/// How long the engine thread waits before it tries a stale frame again (decision 87).
const STALE_FRAME_RETRY: Duration = Duration::from_millis(100);

/// How long the fitted frame may follow the detail while commands keep coming, as a drag
/// sends them, before a frame renders both again (decision 99): the scopes, the Colour
/// picker and the overview follow a drag at 100% about ten times a second.
const OVERVIEW_LAG: Duration = Duration::from_millis(100);

/// When a test makes a render raise a GPU error.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Poison {
    /// Every render.
    Always,
    /// A render with a colour picker's reduction in its submission.
    WithReduction,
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

/// An import's ended row's title: what became of its photos, cancelled, failed, or
/// finished, "214 photos imported".
fn import_outcome(end: &library::ImportEnd) -> jobs::Message {
    let id = if end.cancelled {
        "job-import-cancelled"
    } else if end.refused.is_some() || end.failure.is_some() {
        "job-import-failed-outcome"
    } else {
        "job-import-finished"
    };
    jobs::Message::new(id)
        .with("copied", end.copied)
        .with("skipped", end.there + end.diverged)
        .with("failed", end.failed)
        .with("total", end.total)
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
    /// The edit's file, beside the photo.
    sidecar: PathBuf,
    /// The file as text, which a write lays the log on: the photo's name and fingerprint,
    /// and its copies, the first the log's (version 2, decision 47).
    file: sidecar::Edits,
    /// Whether the session has handed the writer a write of the file since it was read,
    /// which [`sidecar::log_xml`] gives a first copy where the file as read had none; a
    /// held save writes nothing.
    written: bool,
    thumbnail_hash: Option<[u8; 32]>,
    thumbnail_saved_at: Option<Instant>,
    thumbnail_through: Option<u64>,
    /// Whether the edit it opened with renders as a photo with no edit does, told as it
    /// goes live, until a change is handed over to be written: while it is, its thumbnail
    /// is due [`thumbnail::rendered::UNEDITED_SETTLE`] after its first live frame
    /// published (`shown_at`), none before, and none is made as it leaves.
    unedited: bool,
    /// When its first live frame was published, once the viewport's size is known.
    shown_at: Option<Instant>,
    /// Whether Phase One made the raw, whose embedded picture darktable never takes.
    phase_one: bool,
    /// What its open read of the raw's embedded picture, for darktable's raw-thumbnail
    /// rule.
    embedded: open::EmbeddedRead,
    /// The raw's size and modified time as its open read them, which a render of it with
    /// no edit records.
    stamp: Option<library::RawStamp>,
    /// The raw's fingerprint as its open read it, which its rendered thumbnails' slots are
    /// keyed by (decision 53); none where it could not be read, and nothing is rendered.
    fingerprint: Option<String>,
    image: ImageContext,
    /// The raw's mosaic, once decoded and uploaded: the photo is live from then on
    /// (decision 77).
    input: Option<GpuImage>,
    /// The mosaic, from the raw's metadata until it is uploaded.
    sensor: ImageDesc,
    /// The output image at full resolution as the live frame shows it, as the last values
    /// reported it ([`Values::extent`]), which the view is placed on.
    extent: [u32; 2],
    /// The orientation the view was last placed on the photo in, which a turn of it maps
    /// the view from ([`Engine::view_event`]).
    oriented: crate::view::Orientation,
    /// What an export's variables read of the raw, so that its export needs no decode.
    shot: Shot,
    edit: Edit,
    /// Set when a newer Apertrust wrote the edit, or part of its history cannot be read: no
    /// change applies, and nothing is ever written.
    view_only: Option<ViewOnly>,
    /// What `Opened` said of it, sent again should it turn view-only.
    photo: Photo,
    /// The stamp of a newer sidecar that could not be read, logged once; each write it
    /// drops is told.
    unreadable: Option<Option<Stamp>>,
    /// The sidecar's stamp, its size, modified time and hash, as its open read it, and the
    /// first copy's fields then: a rating's move whose write landed as the photo opened
    /// handed over the bytes read, and no field has changed since where they are the same
    /// ([`Engine::landed_as_opened`]).
    opened: Option<(
        sidecar::FileStamp,
        Vec<apertrust_library::fields::FieldEntry>,
    )>,
    /// Whether the edit has changed since it was last handed to the writer.
    unsaved: bool,
    /// Whether its fields changed since they were last handed to the writer, which writes
    /// the file though its log of default steps alone is not yet written (decision 110).
    fields_unsaved: bool,
    /// The tools whose binding failed at the last render, each reported once.
    failing: BTreeSet<&'static str>,
    /// The tools whose preset rows panicked as the values were reported, each warned
    /// of once for the photo.
    presets_failed: BTreeSet<&'static str>,
    /// The tools whose readouts panicked as the values were reported, each warned of
    /// once for the photo.
    readouts_failed: BTreeSet<&'static str>,
    /// The tools whose actions' availability panicked as the values were reported, each
    /// warned of once for the photo (decision 107).
    actions_failed: BTreeSet<&'static str>,
    /// The tools whose warnings' check panicked as the values were reported, each warned
    /// of once for the photo (decision 107).
    warnings_failed: BTreeSet<&'static str>,
    /// The tools whose availability panicked as the values were reported, each warned
    /// of once for the photo (decision 30).
    available_failed: BTreeSet<&'static str>,
    /// The tools whose ranges failed as the values were reported, each warned of once
    /// for the photo (decision 30).
    ranges_failed: BTreeSet<&'static str>,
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
    /// The tools whose views failed as the values were reported, each warned of once
    /// for the photo.
    views_failed: BTreeSet<&'static str>,
    pipeline: Option<Pipeline>,
    /// The zoomed view's detail pipeline, from the first frame zoomed past Fit (decision
    /// 99).
    detail: Option<Detail>,
    /// The most memory both pipelines' buffers have taken while zoomed, logged as it grows.
    zoom_peak: u64,
    /// The edit's history in memory, and its undo records (decision 78).
    history: history::PhotoHistory,
    /// Each tool's memory of the photo, as darktable's panel keeps one, which no edit
    /// stores (`ProcessingTool::remember`, decision 27): White balance's user-modified
    /// coefficients. Gone with the photo.
    memories: BTreeMap<&'static str, Controls>,
    /// The tools `Hide` hides from the live frame ([`Command::Hide`]):
    /// view state, never in the edit, gone with the photo.
    hidden: BTreeSet<&'static str>,
    /// Whether counting the raw's histogram failed, reported once for the photo
    /// (decision 87).
    histogram_failed: bool,
    /// Whether the frame shown renders automatic mode as manual mode, the histogram
    /// counted since after a failure (decision 87).
    stale_frame: bool,
    /// The turns that tried to render a stale frame and published none.
    stale_tries: u32,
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

/// `memories`, the tools' memories while the edit is `edit` on `image`, after `moment`
/// ([`ProcessingTool::remember`]), every tool's, or `only`'s. A tool whose code panics keeps
/// the memory it had.
fn remember(
    memories: &mut BTreeMap<&'static str, Controls>,
    edit: &Edit,
    image: &ImageContext,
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
            tool.remember(moment, &memory, &edit.every(tool, image), image)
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
                };
                (display, true)
            }
        }
    }
}

/// The zoomed view's detail pipeline (decision 99; `docs/engine.md`, The zoomed view):
/// built on the first frame zoomed past Fit, kept while its photo is open, not rendered at
/// Fit, freed there first where it would take the fitted pipeline past the budget, and
/// dropped with the photo.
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
    /// Whether the frame published last is its.
    shown: bool,
    /// Whether a gesture's change left it as it was, its rounds due, the frame published
    /// last the fitted one standing in for it (decision 99): the next batch that is not
    /// the gesture's changes alone renders it.
    pending: bool,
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
            gpu,
            operations,
            tools,
            retired: apertrust_tools::RETIRED,
            batching: None,
            batches: Vec::new(),
            remembered: VecDeque::new(),
            routes: Vec::new(),
            build,
            limits,
            anticipate_move: view.anticipate_move,
            load: open::files(),
            size: None,
            view: View::default(),
            view_told: (View::default(), None),
            view_told_opening: false,
            zoom_refused: None,
            overview_behind: None,
            overview_retry: None,
            view_asked: None,
            opening: None,
            decodes: Arc::default(),
            kernels: Kernels::default(),
            open: None,
            live_frame: Arc::new(AtomicBool::new(false)),
            display: None,
            applied: 0,
            writer,
            graphs: None,
            meter: None,
            pickers: Default::default(),
            scopes_failed: false,
            jobs,
            cache: None,
            preview: None,
            summarising: None,
            folder: None,
            shown: None,
            latest_library: 0,
            thumbnails: Vec::new(),
            rendered_thumbnails: thumbnail::rendered::State::default(),
            fingerprints: Arc::default(),
            last_change: pipeline::LastChange::default(),
            raw_thumbnails: library::RawThumbnails::default(),
            subfolders: Vec::new(),
            tree: None,
            walk: None,
            alone: None,
            source: None,
            volumes: None,
            cards: None,
            card_reader: cards::Reader::default(),
            import_preview: None,
            source_subfolders: Vec::new(),
            selection: selection::State::default(),
            #[cfg(test)]
            published_at: None,
            #[cfg(test)]
            export_hold: None,
            #[cfg(test)]
            preview_hold: None,
            #[cfg(test)]
            summary_hold: None,
            #[cfg(test)]
            folder_hold: None,
            #[cfg(test)]
            walk_hold: None,
            #[cfg(test)]
            thumbnails_hold: None,
            #[cfg(test)]
            decode_hold: None,
            #[cfg(test)]
            chunks_hold: None,
            #[cfg(test)]
            chunking: None,
            #[cfg(test)]
            in_flight_at_rounds: Vec::new(),
            #[cfg(test)]
            decoding: Vec::new(),
            #[cfg(test)]
            uploaded: Vec::new(),
            #[cfg(test)]
            compiled: 0,
            #[cfg(test)]
            handed: 0,
            #[cfg(test)]
            taking: None,
            #[cfg(test)]
            clear_hold: None,
            #[cfg(test)]
            poison: None,
            #[cfg(test)]
            fail_histogram: false,
            #[cfg(test)]
            poison_refresh: false,
        };
        (engine, rejected)
    }

    /// Raises the GPU error [`Self::poison`] asks for, a buffer usage WebGPU refuses, in a
    /// render that `reduced` at a colour picker's operation or not.
    #[cfg(test)]
    fn poison(poison: Option<&Poison>, gpu: &GpuContext, reduced: bool) {
        let raise = match poison {
            Some(Poison::Always) => true,
            Some(Poison::WithReduction) => reduced,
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

    /// One turn of the engine thread, a batch of commands or none, as after a timer's
    /// wake: the batch, what an open's job read, a newer sidecar, the scopes' and the
    /// pickers' readings, the thumbnail due, and the frame again where the raw's histogram
    /// was counted outside a batch since a failure (decision 87).
    fn turn(&mut self, batch: Vec<(Instant, Command)>, staged: Option<Box<Stage>>) -> Vec<Event> {
        // The fitted frame owed before the turn (decision 99).
        let pending = self.overview_behind;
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
        events.extend(self.picked());
        self.thumbnail_tick(false);
        // A histogram counted after a failure, by a batch, a newer sidecar or the tick: the
        // values and the frame again, last in the turn, so that only a frame of its own
        // published proves the frame shown applies it, whatever the turn rendered before.
        if self.stale() {
            let refreshed = self.guarded(|engine| engine.stale_frame());
            self.settle_stale_frame(&refreshed);
            events.extend(refreshed);
        }
        // The fitted frame a detail frame went out without, in a turn that rendered nothing
        // else: the detail's frame is with the client by then (decision 99).
        let published = events.iter().any(|e| matches!(e, Event::Frame(_)));
        if published {
            self.overview_retry = None;
        } else if self.overview_behind.is_none() && self.open.is_some() {
            // A render of the batch's that failed owes the fitted frame still.
            self.overview_behind = pending;
        }
        let due = (self.overview_retry).is_none_or(|(_, at)| Instant::now() >= at);
        if let Some(since) = self.overview_behind
            && !published
            && due
        {
            let followed = self.guarded(|engine| engine.overview_frame());
            self.settle_overview(since, &followed);
            events.extend(followed);
        }
        // The selection, last, as the turn's commands, open and listing left it.
        if let Some(selection) = self.selection_event(&events) {
            events.push(selection);
        }
        events
    }

    /// How long the engine thread may wait before a stale frame is tried again, while one
    /// is (decision 87); `None` otherwise.
    fn stale_wait(&self) -> Option<Duration> {
        self.stale().then_some(STALE_FRAME_RETRY)
    }

    /// No wait while the fitted frame follows the detail (decision 99): the engine thread
    /// takes what has arrived, and renders it where nothing has; after a failure to render
    /// it, until it is due again; `None` otherwise.
    fn overview_wait(&self) -> Option<Duration> {
        let due = |(_, at): (u32, Instant)| at.saturating_duration_since(Instant::now());
        let wait = self.overview_retry.map_or(Duration::ZERO, due);
        self.overview_behind.map(|_| wait)
    }

    /// The fitted frame a detail frame went out without (decision 99): the fitted
    /// pipeline's passes alone, the detail published again beside them, so the frame's
    /// overview, its scopes' count and the Colour picker's sample are of the edit the
    /// detail shows. Its latency counts from the first command the detail answered.
    fn overview_frame(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(since) = self.overview_behind else {
            return events;
        };
        let rendered = self.render(since, false, &mut events);
        self.answer_view(&rendered, &mut events, 0);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        events
    }

    /// After [`Self::overview_frame`]'s `events`, as published, for the fitted frame that
    /// followed the detail since `since`: done once a frame went out; else, where a GPU error
    /// or a failed render published none, due again after a stale frame's wait, at most
    /// [`STALE_FRAME_TRIES`] turns in a row, then left to the next command's frame, said once.
    fn settle_overview(&mut self, since: Instant, events: &[Event]) {
        let published = events.iter().any(|event| matches!(event, Event::Frame(_)));
        if published || self.open.is_none() {
            self.overview_retry = None;
            return;
        }
        // Whatever the failed render left due, it is due again after a stale frame's wait.
        let tries = self.overview_retry.map_or(0, |(tries, _)| tries) + 1;
        if tries < STALE_FRAME_TRIES {
            self.overview_behind = Some(self.overview_behind.unwrap_or(since));
            self.overview_retry = Some((tries, Instant::now() + STALE_FRAME_RETRY));
        } else {
            self.overview_behind = None;
            self.overview_retry = None;
            tracing::error!(target: "pipe", "zoom: the fitted frame stays behind the detail until the next change: rendering it failed {STALE_FRAME_TRIES} times");
        }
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

    /// The scopes' readings that have arrived, never waiting.
    fn scopes(&mut self) -> Vec<Event> {
        if !self.reading() {
            return Vec::new();
        }
        let mut readings = Vec::new();
        let (polled, error) = self.caught(|engine| match &mut engine.meter {
            Some(meter) => meter.poll(&engine.gpu, &mut readings),
            None => Ok(()),
        });
        let mut events: Vec<Event> = readings.into_iter().map(Event::Scopes).collect();
        if let Some(error) = polled.err().map(|e| e.to_string()).or(error) {
            self.scopes_fail(error, &mut events);
        }
        events
    }

    /// Whether a scopes reading is on its way, so the thread looks at the GPU between
    /// commands.
    fn reading(&self) -> bool {
        self.meter.as_ref().is_some_and(Meter::pending)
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
                open.pipeline = None;
                open.detail = None;
            }
            self.display = None;
            if let Some(meter) = &mut self.meter {
                meter.discard();
            }
            self.pickers.discard();
            events.push(Event::Failed(SessionError::Gpu(error)));
        }
        // The photo is shown from its first frame published.
        if events.iter().any(|event| matches!(event, Event::Frame(_)))
            && let Some(open) = &mut self.open
            && open.shown_at.is_none()
        {
            open.shown_at = Some(Instant::now());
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

    /// Counts the frame in `buffer`, of `size` pixels, for the scopes, if a client asks
    /// for them, in a submission of its own after the frame's copy. A meter that cannot be
    /// made, or a count the GPU refuses, turns the scopes off, never the frame.
    fn count(
        &mut self,
        buffer: &wgpu::Buffer,
        size: [u32; 2],
        through: u64,
        events: &mut Vec<Event>,
    ) {
        let (Some(graphs), false) = (self.graphs, self.scopes_failed) else {
            return;
        };
        let (counted, error) = self.caught(|engine| -> Result<(), ComputeError> {
            if engine.meter.is_none() {
                engine.meter = Some(pollster::block_on(Meter::new(&engine.gpu))?);
            }
            if let Some(meter) = &mut engine.meter {
                meter.measure_buffer(&engine.gpu, buffer, size, graphs, through);
            }
            Ok(())
        });
        if let Some(error) = counted.err().map(|e| e.to_string()).or(error) {
            self.scopes_fail(error, events);
        }
    }

    /// Turns the scopes off for the rest of the session, reporting why once: the frames go
    /// on without them.
    fn scopes_fail(&mut self, error: String, events: &mut Vec<Event>) {
        tracing::error!(target: "pipe", "scopes off: {error}");
        self.meter = None;
        self.scopes_failed = true;
        events.push(Event::Failed(SessionError::Scopes(error)));
    }

    /// Drops the photo and everything rendered from it, unsaved, with the readings of its
    /// frames still on their way, and cancels the open under way, whose events from then
    /// on are dropped. The kernels its pipeline compiled are kept for the next photo.
    fn close(&mut self) {
        // A turn since the view was last placed goes with the view to the next photo.
        self.follow_turn();
        // What was handed over is written, after a panic too, before the writer forgets the
        // photo's file.
        self.writer.flush(None);
        // The selection reads the photo as its sidecar now holds it.
        self.settle_closed();
        if let Some(opening) = self.opening.take() {
            self.jobs.control.cancel(opening.job);
        }
        self.writer.watch(None);
        // A still of it asleep, yielding to the editing now over, wakes to hurry.
        if let Some(open) = &self.open
            && let Some(job) = (self.rendered_thumbnails).depart(&open.sidecar.with_extension(""))
        {
            self.jobs.background.wake_job(job);
        }
        if let Some(pipeline) = self.open.take().and_then(|open| open.pipeline) {
            self.kernels = pipeline.into_kernels();
        }
        self.tell_live_frame();
        self.display = None;
        if let Some(meter) = &mut self.meter {
            meter.discard();
        }
        self.pickers.clear();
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
        let through = self.applied;
        // Its edit is dropped unsaved: the selection reads its sidecar as listed.
        self.close();
        let message = panic_message(panic);
        let mut events = vec![Event::Failed(SessionError::Panicked(message))];
        if picking {
            events.push(Event::Picker {
                through,
                reading: None,
            });
        }
        // Told again, with no photo, so the next photo's placement is told too.
        self.view_told = (self.view, None);
        self.view_told_opening = false;
        events.push(Event::View(ViewState {
            through,
            view: self.view,
            placement: None,
        }));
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
        self.thumbnail_tick(true);
        self.close();
        events
    }

    /// The session's end: saves a change never completed, then ends the jobs, stepping
    /// the GPU tasks that still come through `inbox` until they have ended, and waits for
    /// the writer. A panic saving the edit still ends the jobs first, `inbox` going before
    /// the control waits for its workers, and goes on once they have.
    fn finish(mut self, inbox: mpsc::Receiver<Inbox>) {
        // A batch job's photos handed over and not routed: dropped, their workers hearing
        // the engine stopped, so the jobs' end waits for none (decision 109).
        self.routes.clear();
        let saved = catch_unwind(AssertUnwindSafe(|| {
            self.save_unsaved();
            self.rendered_thumbnails.cancel_all(&self.jobs.control);
            self.close();
        }));
        // The tree's walk is cancelled first: the shutdown would too, but a walk is never
        // what the session waits for.
        if let Some(walk) = self.walk.take() {
            self.jobs.control.cancel(walk);
        }
        self.jobs.finish(&self.gpu, inbox);
        if let Err(panic) = saved {
            std::panic::resume_unwind(panic);
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one turn of the engine; #891 gives it one rule for the photos a command reaches and a turn accumulator"
    )]
    fn apply_batch(&mut self, batch: Vec<(Instant, Command)>) -> Vec<Event> {
        let Some(&(since, _)) = batch.first() else {
            return Vec::new();
        };
        let mut events = Vec::new();
        let (mut values, mut render, mut save, mut cancelled) = (false, false, false, false);
        // The open photo's rating as the batch began, and whether a `Rate` changed the
        // undo records, which a `History` then tells.
        let rating = self.open_rating();
        let beside = self.open_beside();
        let mut rated = false;
        // Whether a tool picker's command owed an answer has nothing to write.
        let mut answer = false;
        // Whether the scopes now count a graph the published frame was not counted for.
        let mut recount = false;
        // Whether the active colour picker's region changed, to be measured on the frame.
        let mut resample = false;
        // The batch's last `View`, by its number: its refusal is told where the frame
        // stays at Fit (decision 99).
        let mut viewed = None;
        // Whether every command is a change of a gesture, as a drag sends them (decision
        // 99).
        let mut gesture_only = true;
        for (at, command) in batch {
            self.applied += 1;
            gesture_only &= history::gesture_of(&command).is_some();
            // Values follow every change asked for, failed or not, so a client's own
            // value is replaced by the engine's either way.
            values |= on_edit(&command);
            // The tools a command changes, a `Step`'s each of its commands': a tool's
            // colour picker on turns off as its tool changes.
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
            let moved_from = (history_move(&command) || applies)
                .then(|| self.picker_tool_state())
                .flatten();
            let result = match command {
                Command::Open(path) => {
                    // Its number, which its `Opened` or its failure carries. What was
                    // asked for the photo before it is gone with it, its picker turned
                    // off.
                    self.picker_off(&mut events);
                    self.pickers.forget_photo();
                    // Selected alone, unless it is selected already.
                    let active = self.active().map(Path::to_owned);
                    self.selection.opening(&path, active.as_deref());
                    events.extend(self.rated_closing(&rating));
                    events.extend(self.open(path, self.applied, at));
                    (values, render, save, cancelled) = (false, false, false, false);
                    answer = false;
                    resample = false;
                    Ok(())
                }
                // Its edit is saved and the photo dropped: nothing more is said of it but
                // its picker turning off and a rating the turn changed.
                Command::Close => {
                    self.picker_off(&mut events);
                    self.pickers.forget_photo();
                    events.extend(self.rated_closing(&rating));
                    events.extend(self.close_saving());
                    (values, render, save, cancelled) = (false, false, false, false);
                    answer = false;
                    resample = false;
                    Ok(())
                }
                Command::Resize { width, height } => {
                    render |= self.size != Some((width, height));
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
                    self.view = view.normalized();
                    viewed = Some(self.applied);
                    self.view_asked = Some(self.applied);
                    Ok(())
                }
                Command::Scopes(graphs) => {
                    recount |= match (graphs, self.graphs) {
                        (Some(asked), Some(counted)) => asked.adds_to(counted),
                        (asked, _) => asked.is_some(),
                    };
                    self.graphs = graphs;
                    Ok(())
                }
                // View state: its values say so, and the frame shows it.
                Command::Hide { tool, hidden } => self.hide(&tool, hidden).map(|changed| {
                    values |= changed;
                    render |= changed;
                }),
                Command::Picker(command) => self.picker(command, &mut events).map(|effect| {
                    resample |= effect.moved;
                    values |= effect.values;
                    render |= effect.render;
                    save |= effect.save;
                    answer |= effect.answer;
                    // What a picker wrote, saved: a step of source Auto, as the log the
                    // writer is handed holds only steps.
                    if effect.save {
                        self.step(StepSource::Auto, None);
                    }
                }),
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
                Command::UndoBatch { batch } => self.undo_batch(batch, &mut events).map(|effect| {
                    render |= effect.render;
                    save |= effect.save;
                }),
                // A style, or a copied edit, on several photos (decision 109): an earlier
                // batch still to reach the active photo applied to it first.
                Command::ApplyStyle {
                    name,
                    file,
                    mode,
                    tools,
                    photos,
                } if !photos.is_empty() => {
                    let style = batch::Owned {
                        applied: styles::Applied::Style { name, file, mode },
                        tools,
                    };
                    self.style_batch(style, photos, &mut events).map(|effect| {
                        render |= effect.render;
                        save |= effect.save;
                    })
                }
                Command::ApplyEdit {
                    from,
                    tools,
                    photos,
                } if !photos.is_empty() => {
                    let edit = batch::Owned {
                        applied: styles::Applied::Copied { from },
                        tools,
                    };
                    self.style_batch(edit, photos, &mut events).map(|effect| {
                        render |= effect.render;
                        save |= effect.save;
                    })
                }
                #[cfg(test)]
                Command::Synthetic(synthetic) => {
                    let command = self.applied;
                    self.jobs
                        .add(command, synthetic.queue, |tasks| synthetic.job(tasks));
                    Ok(())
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
                            self.picker_off(&mut events);
                            self.pickers.forget_photo();
                            events.extend(self.rated_closing(&rating));
                            match change {
                                Active::Opens(path) => {
                                    events.extend(self.open(path, self.applied, at));
                                }
                                _ => events.extend(self.close_saving()),
                            }
                            (values, render, save, cancelled) = (false, false, false, false);
                            answer = false;
                            resample = false;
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
                    render |= caught.render;
                    save |= caught.save;
                    let active = |photo: &PathBuf| {
                        (self.open.as_ref())
                            .is_some_and(|open| sidecar::path_for(photo) == open.sidecar)
                    };
                    let rated_now = match photos.iter().all(active) {
                        true => self.rate(change, at).map(|_| Effect {
                            save: true,
                            ..Effect::default()
                        }),
                        false => self.batch_to(batch::Change::Rate(change), photos, &mut events),
                    };
                    rated_now.map(|effect| {
                        rated = true;
                        render |= effect.render;
                        save |= effect.save;
                    })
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
                    (render, save) = (render | caught.render, save | caught.save);
                    let active = |photo: &PathBuf| {
                        (self.open.as_ref())
                            .is_some_and(|open| sidecar::path_for(photo) == open.sidecar)
                    };
                    if photos.iter().all(active) {
                        // One that changes nothing is answered as written, so a client
                        // waiting for its write stops waiting.
                        self.set_metadata(&set, at).map(|changed| match changed {
                            true => save = true,
                            false => answer = true,
                        })
                    } else {
                        // Refused whole before any photo is changed.
                        fields::wanted(None, &set).and_then(|_| {
                            let change = batch::Change::Metadata(set);
                            self.batch_to(change, photos, &mut events).map(|effect| {
                                render |= effect.render;
                                save |= effect.save;
                                // The open photo left as it was is answered as written,
                                // as above: the client waits for its write.
                                answer |= !effect.save;
                            })
                        })
                    }
                }
                Command::RenameCopy { name } => {
                    let caught = self.catch_up(None, &mut events);
                    (render, save) = (render | caught.render, save | caught.save);
                    self.rename_copy(&name, at).map(|changed| match changed {
                        true => save = true,
                        false => answer = true,
                    })
                }
                #[cfg(test)]
                Command::HoldExport(hold) => {
                    self.export_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldPreview(hold) => {
                    self.preview_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldSummary(hold) => {
                    self.summary_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldFolder(hold) => {
                    self.folder_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldWalk(hold) => {
                    self.walk_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldThumbnails(hold) => {
                    self.thumbnails_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldDecode(hold) => {
                    self.decode_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldChunks(hold) => {
                    self.chunks_hold = Some(hold);
                    Ok(())
                }
                #[cfg(test)]
                Command::HoldClear(hold) => {
                    self.clear_hold = Some(hold);
                    Ok(())
                }
                command => {
                    // A move through the history, or a rewrite of it, ends a one-shot pick
                    // still waiting.
                    if history_move(&command) {
                        self.once_off(&mut events);
                    }
                    let viewing = self.open.as_ref().is_some_and(|o| o.view_only.is_some());
                    // An earlier batch still to reach the active photo applied to it first,
                    // so each photo's batches and changes land in the order sent (decision
                    // 109).
                    if on_edit(&command) {
                        let caught = self.catch_up(None, &mut events);
                        render |= caught.render;
                        save |= caught.save;
                    }
                    // Undo or Redo moving over a remembered batch on several photos moves it
                    // on its other photos too (decision 109).
                    let redo = match command {
                        Command::Undo => Some(false),
                        Command::Redo => Some(true),
                        _ => None,
                    };
                    // A change not yet a step, a gesture's among them, made one first, as
                    // the move would, so what it moves over is read as it will move.
                    if redo.is_some() && !self.remembered.is_empty() {
                        self.step_pending();
                    }
                    let crossing = (self.open.as_ref())
                        .zip(redo)
                        .and_then(|(open, redo)| Some((open.history.batch_moving(redo)?, redo)));
                    let applied = self.apply_edit(command, at).map(|effect| {
                        render |= effect.render;
                        save |= effect.save;
                        cancelled |= effect.cancelled;
                    });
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
                }
                // An open's failure names its open already.
                Err(error @ SessionError::Open { .. }) => events.push(Event::Failed(error)),
                Err(error) => events.push(Event::Failed(SessionError::Refused {
                    command: self.applied,
                    error: Box::new(error),
                })),
            }
        }
        // Where the batch's commands' failures end and its facts begin: a `View`'s refusal,
        // which only its render finds, goes there.
        let facts = events.len();
        if values {
            self.count_raw_histogram(&mut events);
        }
        if let Some(open) = &mut self.open
            && values
        {
            events.push(Event::Values(open.values(
                self.operations,
                &self.tools,
                self.applied,
            )));
        }
        // The rating's facts first, so a client that takes the history through a rating it
        // sent as answering it already holds the rating (decision 110).
        events.extend(self.rating_events(rating));
        // Once a batch, after its values and before its frame: a rating's, or a batch on
        // several photos whose count changed, with none.
        events.extend(self.history_event());
        // Where the batch changed the view or its placement, after its values and history
        // and before its frame.
        events.extend(self.view_event());
        let needs_save = self.needs_save();
        if save && needs_save {
            self.save();
        } else if cancelled && !needs_save || answer && !self.unsaved() {
            // The writer has the edit a cancel put back or left as it was, or a pick's
            // completed command left as it was, and reports it saved without writing it,
            // unless its last write has failed by then, when it writes it again.
            self.save_held();
        }
        // After the write, which copies darktable's fields in with their clocks.
        events.extend(self.metadata_events(beside));
        // Whether the batch published a frame, which the colour picker measured as it did.
        let mut published = false;
        // A view that moves the frame renders: to or from the detail, or the detail's
        // region elsewhere (decision 99). One the session cannot render past Fit renders
        // the fitted frame, and is refused.
        render |= viewed.is_some() && self.zoom_wanted() != self.zoom_shown().map(Ok);
        // A batch of a gesture's changes alone, the gesture still under way, renders the
        // fitted frame alone where its change would rerun a whole-image round of the detail;
        // any other batch renders a detail a drag left pending: the gesture's end, its
        // cancel or any other command (decision 99).
        let dragging = gesture_only && (self.open.as_ref()).is_some_and(|o| o.gesture.is_some());
        render |= !dragging && self.detail_pending();
        // A `View` of the frame shown, on a live photo, is answered as it is: nothing is
        // left for a later render to refuse it for.
        if viewed.is_some() && !render && (self.open.as_ref()).is_some_and(|o| o.input.is_some()) {
            self.view_asked = None;
        }
        if render {
            let rendered = self.render(since, dragging, &mut events);
            self.answer_view(&rendered, &mut events, facts);
            match rendered {
                Ok(Some(frame)) => {
                    published = true;
                    events.push(Event::Frame(frame));
                }
                Ok(None) => {}
                Err(error) => events.push(Event::Failed(error)),
            }
        } else if recount && let Some(display) = &self.display {
            // The frame shown, counted again for what it was not counted for.
            let buffer = display.buffers[display.published].clone();
            let (size, through) = ([display.size.0, display.size.1], display.through);
            self.count(&buffer, size, through, &mut events);
        }
        // Where the fitted frame follows the detail, its own frame samples it.
        if resample
            && !published
            && self.overview_behind.is_none()
            && let Some(display) = &self.display
        {
            // The frame shown, measured under the picker's new region, where no new frame
            // was: none rendered, or the render failed or had nothing to show.
            let buffer = display.buffers[display.published].clone();
            let size = [display.size.0, display.size.1];
            self.sample(&buffer, size, &mut events);
        }
        // A tool's picker at its operation, where the batch's render did not measure it:
        // a sample-only render after the frame.
        self.probe_alone(&mut events);
        events
    }

    /// After a render, `rendered`, the `View` still to be answered ([`Self::view_asked`]):
    /// answered once a render published a frame or found the detail it asks for
    /// refused, the refusal inserted at `facts`, where the render's path ends its
    /// commands' failures and begins its facts (decision 99). A render that had nothing
    /// to show, a photo still opening, leaves it to the next.
    fn answer_view(
        &mut self,
        rendered: &Result<Option<Frame>, SessionError>,
        events: &mut Vec<Event>,
        facts: usize,
    ) {
        let refused = self.zoom_refused.take();
        if refused.is_none() && !matches!(rendered, Ok(Some(_))) {
            return;
        }
        let Some(command) = self.view_asked.take() else {
            return;
        };
        if let Some(error) = refused {
            let error = Box::new(error);
            let refused = Event::Failed(SessionError::Refused { command, error });
            events.insert(facts.min(events.len()), refused);
        }
    }

    /// The detail's region and scale the view asks of the open photo in the last bounds
    /// (decision 99; [`detail_region`]), placed on its extent as its values last reported
    /// it, or why none binds; `None` where it asks for Fit.
    fn zoom_wanted(&self) -> Option<Result<([u32; 4], f64), String>> {
        let (open, bounds) = self.open.as_ref().zip(self.size)?;
        let placed = crate::view::zoomed(open.extent, bounds, &self.view)?;
        let kept = open.detail.as_ref();
        let region = detail_region(kept, &placed, self.anticipate_move, &self.limits);
        Some(region.map(|region| (region, placed.render)))
    }

    /// The detail's region and scale the frame published last shows; `None` at Fit.
    fn zoom_shown(&self) -> Option<([u32; 4], f64)> {
        let detail = self.open.as_ref()?.detail.as_ref()?;
        detail.shown.then_some((detail.region, detail.scale))
    }

    /// Whether a gesture's change left the detail pending, the fitted frame standing in for
    /// it (decision 99).
    fn detail_pending(&self) -> bool {
        (self.open.as_ref())
            .and_then(|open| open.detail.as_ref())
            .is_some_and(|detail| detail.pending)
    }

    /// Whether `Hide` hides any tool of the open photo, while which a tool's picker measures
    /// and applies nothing (decision 78).
    fn hiding(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| !open.hidden.is_empty())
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
    fn view_event(&mut self) -> Option<Event> {
        self.follow_turn();
        let (view, placement) = match self.open.as_ref().zip(self.size) {
            Some((open, bounds)) => {
                let clamped = crate::view::place(open.extent, bounds, &self.view);
                // Placed again from the centre as held, an `f32`, so the placement told is
                // `place` of the view told and the next batch's, from the same centre, is
                // the same, though the clamp's own centre rounds as it is held.
                let view = View {
                    centre: clamped.centre,
                    ..self.view
                };
                (view, Some(crate::view::place(open.extent, bounds, &view)))
            }
            None => (self.view, None),
        };
        let live = (self.open.as_ref()).is_some_and(|open| open.input.is_some());
        if live {
            self.view = view;
            self.view_told_opening = false;
        }
        let (told, told_placement) = self.view_told;
        // An opening photo's placement told goes with it, where it fails to open or is
        // left while it opens: the view is told again with none.
        let left = placement.is_none() && self.view_told_opening;
        if view == told && (placement.is_none() || placement == told_placement) && !left {
            return None;
        }
        self.view_told = (view, placement);
        self.view_told_opening = placement.is_some() && !live;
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
    fn follow_turn(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        let now = open.orientation();
        // An opening photo's orientation, `Hide` hiding Orientation as it opens, is the one
        // it goes live in: no turn of the view, which a failed open leaves as asked.
        if now != open.oriented && open.input.is_some() {
            let centre = crate::view::reoriented(self.view.centre, open.oriented, now);
            self.view = View {
                centre,
                ..self.view
            }
            .normalized();
        }
        open.oriented = now;
    }

    /// Applies the edit commands of a batch that arrived after the client dropped its
    /// handle, rendering nothing, up to one that opens another photo or closes this one;
    /// whether it reached one.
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
            // edit: set as a turn sets them, for the end to save, the open photo's alone,
            // which no job started now outlives. A batch naming others is refused whole
            // while the photo opens, as `batch_to` refuses it in a turn.
            let sets_open = |engine: &Self, photos: &[PathBuf]| {
                let open = engine.open.as_ref().map(|open| &open.sidecar);
                let alone = photos
                    .iter()
                    .all(|photo| Some(&sidecar::path_for(photo)) == open);
                engine.reaches_open(photos) && (alone || engine.opening.is_none())
            };
            let _ = match command {
                Command::Rate { photos, change } if sets_open(self, &photos) => {
                    self.rate(change, at).map(drop)
                }
                Command::SetMetadata {
                    photos,
                    fields,
                    values,
                } if sets_open(self, &photos) => {
                    let set = fields::MetadataSet { fields, values };
                    self.set_metadata(&set, at).map(drop)
                }
                Command::Rate { .. } | Command::SetMetadata { .. } => Ok(()),
                Command::RenameCopy { name } => self.rename_copy(&name, at).map(drop),
                command => self.apply_edit(command, at).map(drop),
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
    fn apply_command(&mut self, command: Command) -> Result<Effect, SessionError> {
        let (changed, completes) = match command {
            Command::SetControl {
                tool,
                control,
                value,
                done,
            } => {
                let changed = self.change_holding(|edit, held, tools, _, image| {
                    let tool = edit::tool(tools, &tool)?;
                    let before = edit.clone();
                    if tool.definition().coordinate(&control).is_some() {
                        edit.set_coordinate(held, tool, &control, value, image)?;
                    } else {
                        edit.set_control(tool, &control, value, image)?;
                    }
                    edit.follow(&before, tool, edit::written(tool, &control), image)
                })?;
                self.remember_moved(&tool, &control, changed);
                (changed, done)
            }
            Command::ResetControl { tool, control } => {
                // A reset is a change to the default, with its follow writes.
                let changed = self.change_holding(|edit, held, tools, _, image| {
                    let tool = edit::tool(tools, &tool)?;
                    let before = edit.clone();
                    if tool.definition().coordinate(&control).is_some() {
                        edit.reset_coordinate(held, tool, &control, image)?;
                    } else {
                        edit.reset_control(tool, &control)?;
                    }
                    edit.follow(&before, tool, edit::written(tool, &control), image)
                })?;
                self.remember_moved(&tool, &control, changed);
                (changed, true)
            }
            Command::ResetTool { tool } => {
                let changed = self.change(|edit, tools, _, _| {
                    edit.reset_tool(edit::tool(tools, &tool)?);
                    Ok(())
                })?;
                // darktable's reset runs `reload_defaults`, then `gui_update`.
                self.remember_redrawn(Some(&tool), changed);
                (changed, true)
            }
            Command::SetTool { tool, values } => {
                let changed = self.change(|edit, tools, _, image| {
                    styles::set_tool(edit, (tools, image), &tool, &values)
                })?;
                // darktable's preset runs `gui_update` once its parameters are written.
                self.remember_redrawn(Some(&tool), changed);
                (changed, true)
            }
            Command::Enable { tool, on } => {
                let changed =
                    self.change(|edit, tools, _, _| edit.enable(edit::tool(tools, &tool)?, on))?;
                (changed, true)
            }
            Command::Keep {
                tool,
                control,
                kept,
            } => {
                self.change(|edit, tools, _, _| {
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
                // so they take no follow writes, as darktable's `_preset_tune_callback`
                // writes its parameters without `gui_changed`.
                // An option the tool's memory gives writes it back, as user modified does.
                let memory = (self.open.as_ref())
                    .and_then(|open| open.memories.get(tool.as_str()).cloned())
                    .unwrap_or_default();
                let changed = self.change(|edit, tools, _, image| {
                    let found = edit::tool(tools, &tool)?;
                    edit.apply_preset_recalling(found, &preset, &option, &memory, image)
                })?;
                (changed, true)
            }
            Command::Set {
                operation,
                param,
                value,
            } => {
                let changed = self.change(|edit, tools, operations, _| {
                    edit.set_param(operations, tools, &operation, &param, value)
                })?;
                (changed, false)
            }
            Command::RetrySave => {
                // Only an edit whose last write failed is written again.
                let failed =
                    (self.open.as_ref()).is_some_and(|open| self.writer.failed(&open.sidecar));
                return Ok(Effect {
                    render: false,
                    save: failed,
                    cancelled: false,
                    wrote: Vec::new(),
                });
            }
            Command::Reset => {
                let changed = self.change(|edit, _, _, _| styles::reset(edit))?;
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
            // Naming photos but not this one, as the session ending applies its last
            // commands: nothing here (decision 109).
            Command::ApplyStyle { photos, .. } | Command::ApplyEdit { photos, .. }
                if !self.reaches_open(&photos) =>
            {
                return Ok(Effect::default());
            }
            // `photos` named, it reaches here for the active photo alone, as a batch's.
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
            | Command::Scopes(_)
            | Command::Hide { .. }
            | Command::Picker(_)
            | Command::CancelJob { .. }
            | Command::RetryJob { .. }
            | Command::Export { .. }
            | Command::PreviewExport { .. }
            | Command::Summarise { .. }
            | Command::Library(_)
            | Command::Selection(_)
            | Command::UndoBatch { .. }
            | Command::Rate { .. }
            | Command::SetMetadata { .. }
            | Command::RenameCopy { .. }
            | Command::Cache(_) => {
                return Ok(Effect::default());
            }
            #[cfg(test)]
            Command::Synthetic(_)
            | Command::HoldExport(_)
            | Command::HoldPreview(_)
            | Command::HoldSummary(_)
            | Command::HoldFolder(_)
            | Command::HoldWalk(_)
            | Command::HoldThumbnails(_)
            | Command::HoldDecode(_)
            | Command::HoldChunks(_)
            | Command::HoldClear(_) => {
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

    /// The tools reset by a command that `changed` the edit, `only`'s or every tool's:
    /// their memories as darktable's reset leaves them, its `reload_defaults` then
    /// `gui_update` (`imageop.c:2329-2336`), which a redraw gives, the coefficients
    /// `reload_defaults` writes being those the reset leaves.
    fn remember_redrawn(&mut self, only: Option<&str>, changed: bool) {
        if let Some(open) = &mut self.open
            && changed
        {
            open.remember(&self.tools, Moment::Redrawn, only);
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
        ) -> Result<(), EditError>,
    ) -> Result<bool, SessionError> {
        if let Some(view_only) = self.open.as_ref().and_then(|open| open.view_only.as_ref()) {
            return Err(SessionError::ViewOnly(view_only.clone()));
        }
        self.change_holding(|edit, _, tools, operations, image| {
            change(edit, tools, operations, image)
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
        );
        // A number a moved range leaves outside comes back inside, in the same change
        // (decision 30).
        let changed = changed.and_then(|()| open.edit.clamp(&before, &self.tools, &open.image));
        open.held.prune(&open.edit);
        changed?;
        let changed = open.edit != before;
        open.unsaved |= changed;
        Ok(changed)
    }

    /// Whether the open photo's edit differs from what was last written: changed since,
    /// its last write failed, or its file was found changed and could not be read, so a
    /// write finds it again and takes it in once it reads. Never for an edit a newer
    /// Apertrust wrote, whose file stays as it was.
    fn needs_save(&self) -> bool {
        self.open.as_ref().is_some_and(|open| {
            let again = open.unreadable.is_some() || self.writer.failed(&open.sidecar);
            open.view_only.is_none() && (open.unsaved || again)
        })
    }

    /// Whether the open photo's edit holds a change not yet handed to the writer, as a
    /// gesture's under way: unlike [`Self::needs_save`], not an edit whose last write failed.
    fn unsaved(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| open.view_only.is_none() && open.unsaved)
    }

    /// Hands the open photo's edit to the writer, unless a newer Apertrust wrote it.
    fn save(&mut self) {
        self.hand_over(false);
    }

    /// Hands the open photo's edit to the writer as one the file holds already, as after a
    /// cancel that leaves the edit handed over last: reported saved, and written only
    /// should that write have failed.
    fn save_held(&mut self) {
        self.hand_over(true);
    }

    fn hand_over(&mut self, held: bool) {
        // Every command before it is answered by this write, but one whose pick is still
        // to come.
        let through = self.pickers.owed_through(self.applied);
        if let Some(open) = &mut self.open
            && open.view_only.is_none()
        {
            // A log of default steps alone, never in the file, waits for the first change
            // (decision 78): handed over as one the file holds, answered and not written,
            // wherever its end; but written with no step where it took the place of steps
            // the file may hold, by Compress, Truncate or Discard History.
            // A change of its fields alone writes the file with no step all the same
            // (decision 110), and leaves the photo unedited.
            let log_held = open.history.unwritten() && !open.history.cleared();
            let fields = std::mem::take(&mut open.fields_unsaved);
            let held = if log_held && !fields {
                true
            } else {
                open.history.handed();
                held
            };
            // A change handed over to be written edits the photo: it leaves the path of one
            // never edited for good, whatever it holds.
            if !held && !log_held {
                open.unedited = false;
            }
            // darktable's fields go into the first write, each with its clock.
            if !held {
                fields::stamp_darktable(&mut open.file, || open.history.stamp());
            }
            let xml = open.xml(self.operations, &self.tools, &self.build);
            if !held || self.writer.failed(&open.sidecar) {
                // The edit's hash, the fields left out: a rating renders nothing anew.
                if !log_held {
                    let hash = library::edit_hash(xml.as_bytes());
                    if open.thumbnail_hash != Some(hash) {
                        self.rendered_thumbnails
                            .invalidate(&open.sidecar.with_extension(""));
                    }
                    open.thumbnail_hash = Some(hash);
                    open.thumbnail_saved_at = None;
                }
                open.written = true;
            }
            // The thumbnail waits for the write by the number the writer reports.
            open.thumbnail_through = Some(through);
            let base = open.history.base();
            self.writer
                .write(open.sidecar.clone(), xml, through, held, base);
            #[cfg(test)]
            {
                self.handed += 1;
            }
            // The file holds the log, whose fold is the edit but for a change not yet a
            // step, as a gesture a batch began after completing a change: that is still to
            // write, and so is the edit before a gesture where it is not the log's fold. A
            // clamp or a redraw of the fold alone is never a step, and nothing to write.
            open.unsaved = !history::as_read_only(open);
            if let Some(gesture) = &mut open.gesture {
                gesture.unsaved = !open.history.holds(&gesture.edit);
            }
        }
    }

    /// Before the photo closes: saves a change never completed, which becomes a history
    /// step, and writes again an edit whose last write failed, once any write still under
    /// way is done.
    fn save_unsaved(&mut self) -> Vec<Event> {
        self.step_pending();
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let sidecar = open.sidecar.clone();
        self.writer.flush(Some(&sidecar));
        if self.needs_save() {
            self.save();
            // Written before the photo goes, as the next photo's open would wait for it
            // anyway, so a newer file the write finds is taken in.
            self.writer.flush(Some(&sidecar));
        }
        // A newer file a write found is taken in and its log written; one it cannot write
        // over is told, as the photo's last word.
        let mut events = self.newer_file(true);
        self.writer.flush(Some(&sidecar));
        // Another program may write again between the take-in and its write: taken in again,
        // twice more, then told, so the photo never closes on a conflict left unread.
        for _ in 0..2 {
            if !self.writer.has_newer(&sidecar) {
                break;
            }
            events.extend(self.newer_file(true));
            self.writer.flush(Some(&sidecar));
        }
        if self.writer.has_newer(&sidecar) {
            tracing::warn!(target: "pipe", "{} kept changing as the photo closed: not saved", sidecar.display());
            events.push(Event::Failed(SessionError::NotSaved {
                path: sidecar.clone(),
                through: self.applied,
                error: Box::new(SessionError::StillChanging),
            }));
        }
        events
            .into_iter()
            .filter(|event| matches!(event, Event::Failed(_)))
            .collect()
    }

    /// The live photo's sidecar as the writer found it, changed by another program, taken
    /// in (`docs/history.md`, Behaviour), compared with what the session last read or the
    /// writer last wrote ([`history::Base`]):
    ///
    /// - one holding nothing newer by its clock vector, every machine's clock at or below
    ///   the base's, as an older copy put back or one removed, is not taken in: the
    ///   session's log is written over it, with nothing to tell;
    /// - one a newer Apertrust wrote, or with a [`sidecar::Problem`], is shown as it reads,
    ///   for viewing only: `Opened` again with its reason, its values and history, the
    ///   steps not yet saved reported unwritten, and a tool's picker turned off;
    /// - one that cannot be read is reported once, and nothing is written over it: each
    ///   later write finds it again, until it reads;
    /// - any other is taken in: the steps not yet saved laid on its log after its end, the
    ///   change not yet a step, a gesture under way among them, kept on top, then written,
    ///   with `Values`, `History` and a frame where the edit changed, none of it rendered
    ///   while the photo `closing`;
    ///
    /// and `Rating` and `Rated` where taking it in changed the open photo's rating, and
    /// `Metadata` where it changed its fields or its copy's name.
    fn newer_file(&mut self, closing: bool) -> Vec<Event> {
        let rating = self.open_rating();
        let beside = self.open_beside();
        let mut events = self.take_newer_file(closing);
        events.extend(self.rating_events(rating));
        events.extend(self.metadata_events(beside));
        events
    }

    /// [`Self::newer_file`] but for its rating's events.
    fn take_newer_file(&mut self, closing: bool) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(open) = &mut self.open else {
            return events;
        };
        let Some(snapshot) = self.writer.take_newer(&open.sidecar) else {
            return events;
        };
        #[cfg(test)]
        if let Some(taking) = &mut self.taking {
            taking();
        }
        let name = sidecar::file_name(&open.sidecar).into_owned();
        let (modified, stamp) = (snapshot.changed(), snapshot.stamp());
        let existed = stamp.is_some();
        let loaded = match snapshot.xml() {
            Ok(Some(xml)) => {
                let loaded = sidecar::from_xml_at(
                    &xml,
                    modified,
                    self.operations,
                    &self.tools,
                    self.retired,
                );
                loaded.map_err(SessionError::Sidecar)
            }
            // Removed: no clock past the base's, so the session's log is written over it.
            Ok(None) => Ok(sidecar::Loaded {
                edit: Edit::default(),
                log: crate::history::Log::default(),
                version: sidecar::COPIES_VERSION,
                build: None,
                newer: None,
                problems: Vec::new(),
                warnings: Vec::new(),
                file: sidecar::Edits::new(""),
            }),
            Err(error) => Err(SessionError::Sidecar(sidecar::SidecarError::Io(error))),
        };
        let loaded = match loaded {
            Ok(loaded) => loaded,
            Err(error) => {
                // The writer keeps the stamp it had, so it never writes over this file. Each
                // write it dropped is answered, so a client waiting for one stops waiting;
                // the log says it once a file.
                if open.unreadable != Some(stamp) {
                    tracing::warn!(target: "pipe", "{name} changed and cannot be read, so it is not written over: {error}");
                    open.unreadable = Some(stamp);
                }
                // Through what a write handed over now answers: a command whose pick is
                // still to come is answered by a later one (decision 79).
                let through = self.pickers.owed_through(self.applied);
                events.push(Event::Failed(SessionError::NotSaved {
                    path: open.sidecar.clone(),
                    through,
                    error: Box::new(error),
                }));
                return events;
            }
        };
        open.unreadable = None;
        let base = self.writer.base();
        let path = open.sidecar.clone();
        if base.covers(loaded.clocks()) && loaded.view_only().is_none() {
            tracing::debug!(target: "pipe", "{name} changed, holding nothing newer: written over");
            self.writer.adopt(&path, stamp, (*base).clone());
            // What else the file holds is kept: other tools' properties, as a rating, and
            // the other virtual copies, whatever another program changed of them.
            if existed {
                open.take_file(loaded.file);
            }
            open.unsaved = true;
            self.save();
            return events;
        }
        let before = open.edit.clone();
        if let Some(view_only) = loaded.view_only() {
            tracing::warn!(target: "pipe", "{name} changed, now for viewing only: {view_only}");
            let unsaved = (open.history.base() != *base
                && (!open.history.unwritten() || open.history.cleared()))
                || !history::as_read_only(open);
            if unsaved {
                events.push(Event::Failed(SessionError::NotSaved {
                    path: path.clone(),
                    through: self.applied,
                    error: Box::new(SessionError::ViewOnly(view_only.clone())),
                }));
            }
            let clocks = loaded.clocks().to_vec();
            // Part of its history cannot be read: the file the writer compares from now on,
            // and lays Discard History's fresh log on, the only write it takes while
            // view-only. A newer build's is never written, so the stamp before it stays.
            if matches!(view_only.reason, sidecar::Reason::Unreadable(_)) {
                self.writer
                    .adopt(&path, stamp, history::Base::of(&loaded.log, &clocks));
                open.take_file(loaded.file);
            }
            open.history = history::PhotoHistory::read(loaded.log, clocks, &[]);
            open.history.set_reader(&self.tools, &open.image);
            open.edit = loaded.edit;
            // Shown as read, redrawn but not clamped, in the session alone: it is never
            // written.
            open.edit.redraw(&self.tools, &open.image);
            open.remember(&self.tools, Moment::Redrawn, None);
            open.view_only = Some(view_only.clone());
            open.gesture = None;
            open.unsaved = false;
            open.photo.view_only = Some(view_only);
            *open.photo.image = open.image.clone();
            let photo = open.photo.clone();
            events.insert(0, Event::Opened(photo));
            // A tool's picker writes the edit, which no longer takes a change.
            self.tool_picker_off(&mut events);
        } else {
            tracing::debug!(target: "pipe", "{name} changed: its steps taken in");
            for warning in &loaded.warnings {
                tracing::warn!(target: "pipe", "{name}: {warning}");
            }
            let clocks = loaded.clocks().to_vec();
            self.writer
                .adopt(&path, stamp, history::Base::of(&loaded.log, &clocks));
            open.take_file(loaded.file);
            // What the changes not yet a step are measured from: the old fold, but for a
            // tool the edit holds as the fold as read, so that neither a clamp nor a redraw,
            // nor a pick's value the redraw would change, is laid over the newer file's tool.
            let from = open.history.baseline(&open.edit);
            let gesture_from = (open.gesture.as_ref()).map(|g| open.history.baseline(&g.edit));
            let (_, kept) = open.history.take_in(loaded.log, clocks, &base);
            if !kept {
                tracing::warn!(target: "pipe", "{name}: another program moved the end of its history, so the session's move since its last save is not kept");
                events.push(Event::Failed(SessionError::MoveNotKept {
                    path: path.clone(),
                }));
            }
            // The changes not yet a step laid on the newer fold, then read in turn.
            let now = open.history.stepped().clone();
            if let (Some(gesture), Some(from)) = (&mut open.gesture, gesture_from) {
                let rebased = crate::history::rebase(&gesture.edit, &from, &now);
                gesture.edit = open.history.read_of(&rebased);
                // Its memories follow the edit a cancel puts back, as the open ones do.
                let (memories, image) = (&mut gesture.memories, &open.image);
                remember(
                    memories,
                    &gesture.edit,
                    image,
                    &self.tools,
                    Moment::Redrawn,
                    None,
                );
            }
            open.edit = crate::history::rebase(&open.edit, &from, &now);
            history::as_read(&mut open.edit, &self.tools, &open.image);
            open.remember(&self.tools, Moment::Redrawn, None);
            open.held.prune(&open.edit);
            open.unsaved = true;
        }
        let changed = self.open.as_ref().is_some_and(|open| open.edit != before);
        self.edited_events(&mut events, changed, closing);
        events
    }

    /// What follows a change of the open photo's edit made outside a batch of commands, a
    /// newer file taken in or a batch on several photos reaching it live, after `events`:
    /// its values and history, its view, its save, and where the edit `changed`, its frame;
    /// as it closes, its view and frame not told.
    fn edited_events(&mut self, events: &mut Vec<Event>, changed: bool, closing: bool) {
        let facts = events.len();
        self.count_raw_histogram(events);
        let Some(open) = &mut self.open else {
            return;
        };
        events.push(Event::Values(open.values(
            self.operations,
            &self.tools,
            self.applied,
        )));
        events.extend(self.history_event());
        // An edit taken in may turn the photo; as it closes, its events but failures are
        // dropped, so nothing is told, nor taken as told.
        if !closing {
            events.extend(self.view_event());
        }
        if self.needs_save() {
            self.save();
        }
        if changed && !closing && self.open.as_ref().is_some_and(|open| open.input.is_some()) {
            let rendered = self.render(Instant::now(), false, events);
            self.answer_view(&rendered, events, facts);
            match rendered {
                Ok(Some(frame)) => events.push(Event::Frame(frame)),
                Ok(None) => {}
                Err(error) => events.push(Event::Failed(error)),
            }
        }
    }

    /// [`Command::Open`], numbered `open`, which reached the session `at` (decision 77): the
    /// photo before it saved and closed, the open before it cancelled, and this one's job
    /// added, which reads the photo on a worker and hands the engine thread what it read
    /// ([`Self::take_stage`]).
    fn open(&mut self, path: PathBuf, open: u64, at: Instant) -> Vec<Event> {
        // The old photo's edit is saved, and its buffers go before the new one's arrive.
        let events = self.close_saving();
        let job = self.open_job(&path, open, at);
        self.opening = Some(Opening {
            open,
            path,
            job,
            started: at,
        });
        self.tell_live_frame();
        events
    }

    /// Adds the job that opens `path` for the open numbered `open`, which reached the
    /// session at `started`: an `open` on `SystemForeground`, with no progress.
    fn open_job(&mut self, path: &Path, open: u64, started: Instant) -> JobId {
        let run = open::Run {
            open,
            path: path.to_owned(),
            started,
            room: self.size,
            raw: self.raw_thumbnails,
            load: Arc::clone(&self.load),
            cache: self.cache.clone(),
            fingerprints: Arc::clone(&self.fingerprints),
            operations: self.operations,
            tools: self.tools.clone(),
            retired: self.retired,
            // Read once the writer has written the edits handed to it, the photo
            // before's among them.
            snapshot: self.writer.read(vec![sidecar::path_for(path)]),
            decodes: Arc::clone(&self.decodes),
            inbox: self.jobs.inbox.clone(),
            outbox: self.jobs.outbox.clone(),
            #[cfg(test)]
            hold: self.decode_hold.take(),
        };
        self.jobs
            .add(open, Queue::SystemForeground, |_| open::job(run))
    }

    /// What an open's job read (decision 77), for the open under way alone: an older
    /// open's, and one whose photo has closed, is dropped. Its metadata and sidecar install
    /// the photo, not yet live, and send `Opened` and its values; the decode's start
    /// compiles its kernels; its mosaic is uploaded, and the values, live, and the first
    /// frame follow. A failure closes the photo and fails the open.
    fn take_stage(&mut self, stage: Stage) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(opening) = (self.opening.as_ref()).filter(|o| o.open == stage.open()) else {
            return events;
        };
        let (open, started, path) = (opening.open, opening.started, opening.path.clone());
        let name = sidecar::file_name(&path);
        let failure = match stage {
            Stage::Read { read: Ok(read), .. } => {
                let photo = self.install(*read, open);
                let values = (self.open.as_mut())
                    .map(|photo| photo.values(self.operations, &self.tools, self.applied));
                events.push(Event::Opened(photo));
                events.extend(values.map(Event::Values));
                events.extend(self.history_event());
                events.extend(self.rating_fact());
                events.extend(self.metadata_fact());
                // The view placed on the photo, where its extent or the bounds since the
                // last photo differ.
                events.extend(self.view_event());
                let ms = started.elapsed().as_secs_f64() * 1e3;
                tracing::debug!(target: "perf", "open {name}: values, at {ms:.0} ms");
                None
            }
            Stage::Decoding {
                embedded,
                stamp,
                fingerprint,
                ..
            } => {
                if let Some(photo) = &mut self.open {
                    photo.embedded = embedded;
                    photo.stamp = stamp;
                    photo.fingerprint = fingerprint;
                }
                #[cfg(test)]
                self.decoding.push(open);
                self.compile(&name);
                None
            }
            Stage::Decoded {
                decoded: Ok(decoded),
                ..
            } => {
                #[cfg(test)]
                self.uploaded.push(open);
                (self.go_live(*decoded, started, &name, &mut events)).err()
            }
            // Dropped from the stack before it ran: added again.
            Stage::Gone { began: false, .. } => {
                tracing::debug!(target: "control", "open {name}: its job was dropped, added again");
                let job = self.open_job(&path, open, started);
                if let Some(opening) = &mut self.opening {
                    opening.job = job;
                }
                None
            }
            Stage::Read {
                read: Err(error), ..
            }
            | Stage::Decoded {
                decoded: Err(error),
                ..
            } => Some(error),
            Stage::Gone { began: true, .. } => Some(SessionError::Panicked(
                "the photo's open ended before its decode".to_owned(),
            )),
        };
        if let Some(error) = failure {
            tracing::error!(target: "pipe", "open {name}: {error}");
            self.selection.open_failed(&path);
            self.close();
            events.push(Event::Failed(SessionError::Open {
                open,
                error: Box::new(error),
            }));
            // The view as asked again, with no placement, where the photo's metadata placed it.
            events.extend(self.view_event());
        }
        events
    }

    /// Installs the photo `read` gives for the open numbered `open`, not yet live: its
    /// edit, its image context and the options its choices list. Returns what `Opened`
    /// says of it.
    fn install(&mut self, read: open::Read, open: u64) -> Photo {
        let open::Read {
            metadata,
            hash,
            edit,
            view_only,
            log,
            clocks,
            file,
            stamp,
            file_stamp,
        } = read;
        let fields = (file.copies.first()).map_or_else(Vec::new, |copy| copy.fields.clone());
        let opened = file_stamp.map(|stamp| (stamp, fields));
        // What the file holds, which the first write compares: the default steps a photo
        // with no history is given are not in it until the first change writes them.
        let base = history::Base::of(&log, &clocks);
        // A photo open for viewing only takes no change, so it is given no default steps.
        let defaults = match view_only {
            None => crate::history::default_tools(&self.tools, self.operations),
            Some(_) => Vec::new(),
        };
        let mut history = history::PhotoHistory::read(log, clocks, &defaults);
        history.set_reader(&self.tools, &metadata.image);
        let path = (self.opening.as_ref())
            .map(|opening| opening.path.clone())
            .unwrap_or_default();
        let image = metadata.image;
        let phase_one = library::RawFacts::phase_one(&metadata.camera);
        let photo = Photo {
            path: path.clone(),
            open,
            camera: metadata.camera,
            width: image.width,
            height: image.height,
            view_only: view_only.clone(),
            exposure_time: metadata.shot.exposure_time,
            aperture: metadata.shot.aperture,
            focal_length: metadata.shot.focal_length,
            exif: metadata.exif,
            format: metadata.format,
            file_size: metadata.file_size,
            sensor: [metadata.sensor.width, metadata.sensor.height],
            image: Box::new(image.clone()),
        };
        let options = listed_options(&self.tools, &image);
        let rows = photo_rows(&self.tools, &image);
        // Its saves are the ones its thumbnail waits for, and the file as read is what the
        // first compares.
        self.writer
            .watch(Some((&sidecar::path_for(&path), stamp, base)));
        self.open = Some(Open {
            sidecar: sidecar::path_for(&path),
            file,
            written: false,
            thumbnail_hash: hash,
            thumbnail_saved_at: Some(Instant::now()),
            thumbnail_through: None,
            unedited: false,
            shown_at: None,
            phase_one,
            embedded: open::EmbeddedRead::Unread,
            stamp: None,
            fingerprint: None,
            image,
            input: None,
            sensor: metadata.sensor,
            extent: [photo.width, photo.height],
            oriented: crate::view::Orientation::default(),
            shot: metadata.shot,
            edit,
            view_only,
            photo: photo.clone(),
            unreadable: None,
            opened,
            unsaved: false,
            fields_unsaved: false,
            failing: BTreeSet::new(),
            presets_failed: BTreeSet::new(),
            readouts_failed: BTreeSet::new(),
            actions_failed: BTreeSet::new(),
            warnings_failed: BTreeSet::new(),
            available_failed: BTreeSet::new(),
            ranges_failed: BTreeSet::new(),
            options,
            rows,
            held: Held::default(),
            gesture: None,
            views_failed: BTreeSet::new(),
            pipeline: None,
            detail: None,
            zoom_peak: 0,
            history,
            memories: BTreeMap::new(),
            hidden: BTreeSet::new(),
            histogram_failed: false,
            stale_frame: false,
            stale_tries: 0,
        });
        // darktable's panel memory as the photo loads, then as it is first drawn.
        if let Some(open) = &mut self.open {
            open.remember(&self.tools, Moment::Opened, None);
            open.remember(&self.tools, Moment::Redrawn, None);
            // The view carried in is placed as it is: a photo shown in another orientation
            // than the one before is no turn.
            open.oriented = open.orientation();
        }
        photo
    }

    /// As an open's decode begins: plans the photo's pipeline at the viewport's size and
    /// compiles its kernels, so they are ready when the raw arrives. Nothing before the
    /// viewport's size is given; a plan or a kernel that fails here fails the first render,
    /// which reports it.
    fn compile(&mut self, name: &str) {
        let (Some(open), Some((width, height))) = (&self.open, self.size) else {
            return;
        };
        let start = Instant::now();
        let bound = edit::instances(&open.shown(), self.operations, &self.tools, &open.image);
        let pipe = Pipe::Viewport { width, height };
        let limits = viewport_limits(&self.limits, [width, height], &open.sensor);
        let planned = pipeline::plan(&bound.instances, &open.image, open.sensor, pipe, &limits);
        let Ok(plan) = planned else {
            return;
        };
        let compiled = pollster::block_on(pipeline::compile(&self.gpu, &plan, &mut self.kernels));
        let ms = start.elapsed().as_secs_f64() * 1e3;
        match compiled {
            Ok(count) => {
                #[cfg(test)]
                {
                    self.compiled += count;
                }
                tracing::debug!(target: "perf", "open {name}: compiled {count} kernels as it decodes, {ms:.0} ms");
            }
            Err(error) => tracing::debug!(target: "pipe", "open {name}: not compiled: {error}"),
        }
    }

    /// Uploads the decoded mosaic of the open under way, which reached the session at
    /// `started`, makes the photo live and renders its first frame: the values, live, then
    /// the frame or the render's failure, in `events`. The decode's image context is taken
    /// where it differs from the metadata's, said under `-d raw`. A failed upload is the
    /// open's failure.
    fn go_live(
        &mut self,
        decoded: (open::Metadata, open::Mosaic),
        started: Instant,
        name: &str,
        events: &mut Vec<Event>,
    ) -> Result<(), SessionError> {
        let (metadata, mosaic) = decoded;
        let start = Instant::now();
        let input = mosaic.upload(&self.gpu)?;
        drop(mosaic);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let at = started.elapsed().as_secs_f64() * 1e3;
        tracing::debug!(target: "perf", "open {name}: upload, {ms:.0} ms, at {at:.0} ms");
        // Its metadata installed it, which came first from the same job.
        let Some(photo) = &mut self.open else {
            let error = "the photo's raw arrived before its metadata";
            return Err(SessionError::Panicked(error.to_owned()));
        };
        if metadata.image != photo.image {
            tracing::debug!(target: "raw", "{name}: the decode's image context differs from the metadata's, taken");
            // An edit holding nothing but what reading the fold made of it is read again
            // from the fold on the decode's context, as the history will read it.
            if history::as_read_only(photo) {
                photo.edit = photo.history.stepped().clone();
            }
            photo.options = listed_options(&self.tools, &metadata.image);
            photo.rows = photo_rows(&self.tools, &metadata.image);
            photo.image = metadata.image;
            photo.photo.width = photo.image.width;
            photo.photo.height = photo.image.height;
            *photo.photo.image = photo.image.clone();
            // Clamped again to the ranges the decode's context gives and redrawn, as an
            // opened edit is; one open for viewing only redrawn alone.
            photo.history.set_reader(&self.tools, &photo.image);
            if photo.view_only.is_none() {
                history::as_read(&mut photo.edit, &self.tools, &photo.image);
            } else {
                photo.edit.redraw(&self.tools, &photo.image);
            }
            // darktable's panel memory as the photo loads on the decode's context, then
            // as it is drawn, so a memory not set takes the decode's defaults.
            photo.remember(&self.tools, Moment::Opened, None);
            photo.remember(&self.tools, Moment::Redrawn, None);
            // Its steps described on the new context; a value clamped is a change not yet a
            // step.
            photo.history.describe_anew();
            events.push(Event::Opened(photo.photo.clone()));
        }
        photo.sensor = input.desc();
        photo.shot = metadata.shot;
        // The orientation it goes live in, the decode's own where it differs: no turn.
        photo.oriented = photo.orientation();
        photo.input = Some(input);
        self.opening = None;
        self.count_raw_histogram(events);
        let Some(photo) = &mut self.open else {
            return Ok(());
        };
        let values = photo.values(self.operations, &self.tools, self.applied);
        let facts = events.len();
        events.push(Event::Values(values));
        events.extend(self.history_event());
        // The decode's image context may size the photo otherwise than its metadata.
        events.extend(self.view_event());
        // A `View` sent while the photo opened is answered by its first frame.
        let rendered = self.render(started, false, events);
        self.answer_view(&rendered, events, facts);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        // A photo opened with no edit: its thumbnail waits for a dwell from its first frame
        // drawn, this one or the first after a `Resize`.
        let unedited = (self.open.as_ref())
            .is_some_and(|open| open.thumbnail_through.is_none() && self.renders_unedited(open));
        if let Some(open) = &mut self.open {
            open.unedited = unedited;
        }
        let at = started.elapsed().as_secs_f64() * 1e3;
        tracing::debug!(target: "perf", "open {name}: live, at {at:.0} ms");
        Ok(())
    }

    /// [`Command::Export`], the command numbered [`Self::applied`]: a `UserExport` job of
    /// the session's control. Where it is a retry, `retry` names the job it tries again,
    /// which its `Added` names, and its photos' numbering in the export first asked for;
    /// otherwise they are numbered from 1. Each photo's edit is taken now (D12): the open
    /// photo's from memory, and every other's read by the edit writer after the writes
    /// handed to it so far, the job waiting for them on its worker, so nothing here waits
    /// for a disk.
    fn export(
        &mut self,
        photos: Vec<PathBuf>,
        settings: ExportSettings,
        places: Places,
        retry: Option<(JobId, Numbering)>,
    ) {
        let live = self.live_among(&photos);
        let (retries, numbering) = match retry {
            Some((old, numbering)) => (Some(old), numbering),
            None => (None, Numbering::of(photos.len())),
        };
        let sidecars = photos.iter().map(|path| sidecar::path_for(path)).collect();
        let run = export_job::Run {
            gpu: self.gpu.clone(),
            operations: self.operations,
            tools: self.tools.clone(),
            retired: self.retired,
            limits: self.limits,
            load: Arc::clone(&self.load),
            photos,
            numbering,
            settings,
            places,
            now: crate::names::now(),
            build: self.build.clone(),
            live,
            live_frame: Arc::clone(&self.live_frame),
            snapshot: self.writer.read(sidecars),
            outbox: self.jobs.outbox.clone(),
            retries: self.jobs.retries.clone(),
            #[cfg(test)]
            hold: self.export_hold.take(),
        };
        let command = self.applied;
        self.jobs.add(command, Queue::UserExport, |tasks| {
            let job = export_job::job(run, tasks);
            match retries {
                Some(old) => job.retries(old),
                None => job,
            }
        });
    }

    /// [`Command::RetryJob`], the command numbered [`Self::applied`]: the command `job`
    /// left, taken, so it runs once, and run as if it were sent now; refused where none is
    /// kept.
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
            _ => Err(SessionError::NotRetryable { job }),
        }
    }

    /// The open photo as an export of `photos` takes it, if it is one of them and live: the
    /// raw is held only for an export of it. One still opening has no change its file
    /// lacks, so its export reads the file.
    fn live_among(&self, photos: &[PathBuf]) -> Option<Live> {
        let open = self.open.as_ref()?;
        let input = open.input.clone()?;
        let exported = photos.iter().any(|p| sidecar::path_for(p) == open.sidecar);
        exported.then(|| Live {
            sidecar: open.sidecar.clone(),
            edit: open.saved_edit(),
            newer: open.view_only.is_some(),
            image: open.image.clone(),
            input,
            shot: open.shot.clone(),
            copy: crate::names::CopyFields::of(&open.file),
            unsaved: open.unsaved,
        })
    }

    /// [`Command::PreviewExport`], the command numbered [`Self::applied`]: the preview
    /// before it is cancelled and this one's job added, to `UserForeground`.
    fn preview_export(&mut self, photos: Vec<PathBuf>, settings: ExportSettings, places: Places) {
        if let Some(older) = self.preview.take() {
            self.jobs.control.cancel(older);
        }
        let run = export_preview::Run {
            operations: self.operations,
            tools: self.tools.clone(),
            limits: self.limits,
            active: self
                .live_among(&photos)
                .as_ref()
                .map(export_preview::Active::of),
            photos,
            settings,
            places,
            now: crate::names::now(),
            build: self.build.clone(),
            through: self.applied,
            outbox: self.jobs.outbox.clone(),
            #[cfg(test)]
            hold: self.preview_hold.take(),
        };
        let command = self.applied;
        let job = self
            .jobs
            .add(command, Queue::UserForeground, |_| export_preview::job(run));
        self.preview = Some(job);
    }

    /// [`Command::Summarise`], the command numbered `through`: what the collection knows of
    /// `photos` summarised by a job, which reads the facts it lacks ([`summary::job`]), the
    /// summary before it cancelled.
    fn summarise(&mut self, through: u64, photos: Vec<PathBuf>) {
        if let Some(older) = self.summarising.take() {
            self.jobs.control.cancel(older);
        }
        // The open photo's edit as the batch has left it so far, as Unedited reads it.
        self.settle_edited();
        let (open, mut known) = self.selection.known(&photos);
        // The open photo's fields as the session holds them, a change not yet written among
        // them.
        if let Some(live) = &self.open {
            let fields = Arc::new(apertrust_library::fields::Fields::of(&live.file.copies));
            for photo in known.iter_mut() {
                if sidecar::path_for(&photo.path) == live.sidecar {
                    photo.fields = Arc::clone(&fields);
                }
            }
        }
        let run = summary::Run {
            through,
            open,
            outbox: self.jobs.outbox.clone(),
            inbox: self.jobs.inbox.clone(),
            #[cfg(test)]
            hold: self.summary_hold.take(),
        };
        let job = (self.jobs).add(through, Queue::UserForeground, |_| summary::job(run, known));
        self.summarising = Some(job);
    }

    /// [`Command::Library`], the command numbered [`Self::applied`]. An open cancels the
    /// folder's reading before it and reads the new one as a job on darktable's
    /// `UserBackground` queue, a folder's reading as darktable's film import (decision 57),
    /// cancellable, its events going out as [`Event::Library`]. A close cancels the reading
    /// and answers at once; photos opened alone close it too, answered by nothing, and are
    /// the selection's collection ([`Self::photos_alone`]). Each cancels the thumbnails and
    /// subfolders asked for before it. An open outside [`Self::tree`] becomes the tree's
    /// root, whose whole tree is walked ([`Self::walk_tree`]); the root opened again is
    /// walked again; a folder inside it keeps the tree and its walk.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per library command; #887 moves it into session/library.rs"
    )]
    fn library(&mut self, command: LibraryCommand, events: &mut Vec<Event>) {
        let source = match command {
            LibraryCommand::Thumbnails { photos, size } => {
                self.thumbnails(photos, size);
                return;
            }
            LibraryCommand::PhotoThumbnails { paths, size } => {
                self.photo_thumbnails(paths, size);
                return;
            }
            LibraryCommand::Subfolders { folder } => {
                self.subfolders(folder);
                return;
            }
            LibraryCommand::ListSource {
                source,
                include_subfolders,
                base_folder,
                default_folder,
                places,
            } => {
                let trees = library::Trees {
                    base_folder,
                    default_folder,
                    places,
                };
                self.list_source(source, include_subfolders, trees);
                return;
            }
            // The sheet closing: its listing, the volumes' and every place's subfolders it
            // asked for.
            LibraryCommand::CancelListing { listing } => {
                if (self.source.as_ref()).is_some_and(|source| source.listing == listing) {
                    self.drop_listing();
                }
                if let Some(volumes) = self.volumes.take() {
                    self.jobs.control.cancel(volumes);
                }
                for (_, job) in self.source_subfolders.drain(..) {
                    self.jobs.control.cancel(job);
                }
                return;
            }
            LibraryCommand::CheckSource {
                listing,
                base_folder,
                default_folder,
                places,
            } => {
                let trees = library::Trees {
                    base_folder,
                    default_folder,
                    places,
                };
                self.check_source(listing, trees);
                return;
            }
            LibraryCommand::SourceThumbnails {
                listing,
                photos,
                size,
            } => {
                self.source_thumbnails(listing, photos, size);
                return;
            }
            LibraryCommand::ListVolumes => {
                self.list_volumes();
                return;
            }
            LibraryCommand::WatchCards {
                base_folder,
                default_folder,
                places,
            } => {
                let trees = library::Trees {
                    base_folder,
                    default_folder,
                    places,
                };
                self.watch_cards(trees);
                return;
            }
            LibraryCommand::StopWatchingCards => {
                self.stop_watching_cards();
                return;
            }
            LibraryCommand::SourceSubfolders { folder } => {
                self.source_subfolders(folder);
                return;
            }
            LibraryCommand::PreviewImport { photos, settings } => {
                self.preview_import(photos, settings);
                return;
            }
            LibraryCommand::Import { photos, settings } => {
                self.import(photos, settings, None);
                return;
            }
            // The live photo's thumbnail is chosen again under it.
            LibraryCommand::RawThumbnails(raw) => {
                self.raw_thumbnails = raw;
                self.rendered_thumbnails.forget_done();
                return;
            }
            LibraryCommand::Open(source) => Some(source),
            LibraryCommand::Close => None,
        };
        self.rendered_thumbnails.clear_asked();
        if let Some((older, _)) = self.folder.take() {
            self.jobs.control.cancel(older);
        }
        if let Some(older) = self.alone.take() {
            self.jobs.control.cancel(older);
        }
        for job in self.thumbnails.drain(..).chain(self.subfolders.drain(..)) {
            self.jobs.control.cancel(job);
        }
        let open = self.applied;
        self.latest_library = open;
        let folder = match source {
            Some(library::Source::Folder(folder)) => folder,
            closing => {
                self.shown = None;
                self.tree = None;
                if let Some(walk) = self.walk.take() {
                    self.jobs.control.cancel(walk);
                }
                if let Some(library::Source::Photos(paths)) = closing {
                    self.photos_alone(open, &paths);
                } else {
                    self.selection.folder_closed();
                    events.push(Event::Library(LibraryEvent::Closed { open }));
                }
                return;
            }
        };
        let path = &folder;
        self.shown = Some((open, path.clone()));
        self.selection.folder_opened(open, path);
        // A new root's walk starts once its own photos are listed, or its reading ends
        // otherwise, when the sender goes.
        let (listed, walk) = mpsc::channel::<()>();
        let new_root = !(self.tree.as_deref()).is_some_and(|root| library::inside(root, path));
        // The root opened again, as a recent or Open Folder… opens it, is walked again,
        // so its counts are fresh; a folder inside it keeps the walk.
        let again = self.tree.as_deref() == Some(path.as_path());
        if new_root || again {
            self.tree = Some(path.clone());
            self.walk_tree(open, path.clone(), walk);
        }
        let message = jobs::Message::new("job-folder").with("folder", path.as_path());
        let description = format!("reading {}", path.display());
        let source = library::Source::Folder(folder.clone());
        let outbox = self.jobs.outbox.clone();
        // The engine thread follows the photos listed, for the selection.
        let inbox = self.jobs.inbox.clone();
        let ended = Arc::new(AtomicBool::new(false));
        let ending = Arc::clone(&ended);
        #[cfg(test)]
        let hold = self.folder_hold.take();
        let job = self.jobs.add(open, Queue::UserBackground, |_| {
            jobs::Job::new("folder", description, move |context| {
                // Held for a test until let go, or cancelled.
                #[cfg(test)]
                if let Some(hold) = hold.as_ref().filter(|hold| !hold.holds_last_chunk())
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                let tell = |event| {
                    let last = matches!(
                        event,
                        LibraryEvent::Listed { done: true, .. } | LibraryEvent::Failed { .. }
                    );
                    // The last word or a cancel, whichever comes first, stands: one taken
                    // first drops it, so the selection and the client both see the reading
                    // cancelled ([`Engine::cancel_job`]).
                    if last && ending.swap(true, Ordering::AcqRel) {
                        return;
                    }
                    // Held for a test with the last word claimed, before it is sent.
                    #[cfg(test)]
                    if last && let Some(hold) = hold.as_ref().filter(|hold| hold.holds_last_chunk())
                    {
                        hold.wait();
                    }
                    if matches!(
                        event,
                        LibraryEvent::Listed { .. } | LibraryEvent::Failed { .. }
                    ) {
                        // Gone with the engine thread, which then needs it no more.
                        let _ = inbox.send(Inbox::Listing(event.clone()));
                    }
                    outbox.send(Event::Library(event));
                    if last {
                        // The walk may have ended already: nothing waits then.
                        let _ = listed.send(());
                    }
                };
                library::open(open, &source, &tell, &|| context.cancelled());
                Ok(())
            })
            .progress(message, true)
        });
        self.folder = Some((job, ended));
    }

    /// The whole tree under `root`, made the tree's root by the open numbered `open`, walked
    /// by a job on darktable's `SystemBackground` queue, as its background thumbnail job
    /// (backthumbs) runs, with no progress, so the jobs window never shows it, its batches
    /// going out as
    /// [`Event::Library`] in that open's number; the walk before it cancelled. It starts once
    /// `listed` says the root's own photos are listed, or its reading has ended.
    fn walk_tree(&mut self, open: u64, root: PathBuf, listed: mpsc::Receiver<()>) {
        if let Some(older) = self.walk.take() {
            self.jobs.control.cancel(older);
        }
        let outbox = self.jobs.outbox.clone();
        let description = format!("walking the tree of {}", root.display());
        #[cfg(test)]
        let hold = self.walk_hold.take();
        let job = self.jobs.add(open, Queue::SystemBackground, |_| {
            jobs::Job::new("walk", description, move |context| {
                // Listed, or the reading gone: either way the walk goes on; cancelled, not.
                if let Err(jobs::Interrupted::Cancelled) = context.wait(&listed) {
                    return Ok(());
                }
                #[cfg(test)]
                if let Some(hold) = &hold
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                // The folders are read on the library's own thread, so a share that hangs
                // holds that thread alone, never this worker.
                let tell = |event| outbox.send(Event::Library(event));
                library::walk(open, &root, &tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.walk = Some(job);
    }

    /// [`LibraryCommand::Subfolders`]: `folder`'s subfolders listed by a job on darktable's
    /// `UserBackground` queue, as the open folder's reading is, cancellable, answered as
    /// [`Event::Library`] in the open folder's number; the library refuses a folder outside
    /// [`Self::tree`], the tree of the folder first opened. Nothing with no folder open.
    fn subfolders(&mut self, folder: PathBuf) {
        let (Some((open, _)), Some(root)) = (&self.shown, self.tree.clone()) else {
            return;
        };
        let open = *open;
        let control = &self.jobs.control;
        self.subfolders.retain(|&job| control.state(job).is_some());
        let outbox = self.jobs.outbox.clone();
        let description = format!("listing the subfolders of {}", folder.display());
        // A test holds it with the folder's hold, which no reading has taken.
        #[cfg(test)]
        let hold = self.folder_hold.take();
        let job = self.jobs.add(self.applied, Queue::UserBackground, |_| {
            jobs::Job::new("subfolders", description, move |context| {
                #[cfg(test)]
                if let Some(hold) = &hold {
                    hold.wait();
                }
                let tell = |event| outbox.send(Event::Library(event));
                library::subfolders(open, &root, &folder, &tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.subfolders.push(job);
    }

    /// [`LibraryCommand::ListSource`], the command numbered [`Self::applied`] (decision
    /// 85): Import's source listed by a job of kind `import-source` on darktable's
    /// `UserBackground` queue, beside a folder's reading, cancellable, with no progress, so
    /// it shows in the Import sheet alone, never in the spinner or the jobs window; its
    /// events go out as [`Event::Library`] in this command's number. As it ends it checks
    /// the listing against `trees`, or those of a [`LibraryCommand::CheckSource`] that came
    /// meanwhile ([`import::Checks`]), its fingerprints through the session's memo.
    /// Whatever folder is open, or none; it cancels the listing before it.
    fn list_source(&mut self, source: PathBuf, include_subfolders: bool, trees: library::Trees) {
        self.drop_listing();
        let listing = self.applied;
        let checks = Arc::new(import::Checks::new(trees));
        let outbox = self.jobs.outbox.clone();
        let fingerprints = Arc::clone(&self.fingerprints);
        let description = format!("listing the import source {}", source.display());
        // A test holds it with the folder's hold, which no reading has taken.
        #[cfg(test)]
        let hold = self.folder_hold.take();
        let shared = Arc::clone(&checks);
        let job = self.jobs.add(listing, Queue::UserBackground, |_| {
            jobs::Job::new("import-source", description, move |context| {
                #[cfg(test)]
                if let Some(hold) = &hold
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                // The folders are read on the library's own thread, so a card or a share
                // that hangs holds that thread alone, never this worker. The folder listed
                // is noted before its first chunk goes, for its photos' thumbnails.
                let tell = |event: LibraryEvent| {
                    if let LibraryEvent::SourceListed { folder, .. } = &event {
                        shared.found(folder);
                    }
                    outbox.send(Event::Library(event));
                };
                let cancel = || context.cancelled();
                let listed =
                    library::list_source(listing, &source, include_subfolders, &tell, &cancel);
                let Some(listed) = listed.map(Arc::new) else {
                    return Ok(());
                };
                let (check, trees) = shared.listed(Arc::clone(&listed));
                let cancel = || context.cancelled() || !shared.latest(check);
                library::check_source(
                    listing,
                    check,
                    &listed,
                    &trees,
                    &fingerprints,
                    &tell,
                    &cancel,
                );
                Ok(())
            })
        });
        self.source = Some(import::SourceListing {
            listing,
            job,
            check: None,
            thumbnails: Vec::new(),
            checks,
        });
    }

    /// [`LibraryCommand::CheckSource`], for the latest listing of Import's source alone: its
    /// next check against `trees`, the check before it cancelled. Once the listing is done,
    /// a job of kind `import-source` on darktable's `UserBackground` queue with no progress,
    /// as the listing's, its events in the listing's number; while it is listed, the check
    /// its job runs as it ends.
    fn check_source(&mut self, listing: u64, trees: library::Trees) {
        let Some(source) = self
            .source
            .as_mut()
            .filter(|source| source.listing == listing)
        else {
            return;
        };
        if let Some(older) = source.check.take() {
            self.jobs.control.cancel(older);
        }
        let (check, listed) = source.checks.ask(trees.clone());
        let Some(listed) = listed else {
            return;
        };
        let checks = Arc::clone(&source.checks);
        let outbox = self.jobs.outbox.clone();
        let fingerprints = Arc::clone(&self.fingerprints);
        let description = format!("checking the import source {}", listed.folder.display());
        let job = self.jobs.add(self.applied, Queue::UserBackground, |_| {
            jobs::Job::new("import-source", description, move |context| {
                let tell = |event| outbox.send(Event::Library(event));
                let cancel = || context.cancelled() || !checks.latest(check);
                library::check_source(
                    listing,
                    check,
                    &listed,
                    &trees,
                    &fingerprints,
                    &tell,
                    &cancel,
                );
                Ok(())
            })
        });
        if let Some(source) = self.source.as_mut() {
            source.check = Some(job);
        }
    }

    /// [`LibraryCommand::SourceThumbnails`], for the latest listing of Import's source alone,
    /// once its first chunk has named the folder listed: each of `photos`, by its path
    /// relative to that folder, a job of kind `thumbnail` on darktable's `SystemForeground`
    /// queue as a folder's photo's ([`Self::thumbnails`]), from the cache by its fingerprint
    /// or its own file, whatever folder is open, its event naming the path asked in the
    /// listing's number. A path that is absolute or holds a `..` is refused and read
    /// nothing.
    fn source_thumbnails(&mut self, listing: u64, photos: Vec<PathBuf>, size: u32) {
        let Some(source) = self
            .source
            .as_ref()
            .filter(|source| source.listing == listing)
        else {
            return;
        };
        let Some(root) = source.checks.folder() else {
            return;
        };
        let (inside, refused): (Vec<PathBuf>, Vec<PathBuf>) = photos
            .into_iter()
            .partition(|photo| library::relative_inside(photo));
        for photo in &refused {
            tracing::warn!("{}: not inside the source; no thumbnail", photo.display());
        }
        let wanted = inside.into_iter().map(|photo| {
            let path = root.join(&photo);
            thumbnail::Wanted {
                folder: path.parent().unwrap_or(&root).to_owned(),
                photo: (path.file_name().unwrap_or_default().to_string_lossy()).into_owned(),
                named: thumbnail::Named::Source(photo),
            }
        });
        let jobs = self.thumbnail_jobs(listing, wanted.collect(), size);
        if let Some(source) = self.source.as_mut() {
            let control = &self.jobs.control;
            source
                .thumbnails
                .retain(|&job| control.state(job).is_some());
            source.thumbnails.extend(jobs);
        }
    }

    /// [`LibraryCommand::ListVolumes`]: the cards and drives mounted, listed by a job of kind
    /// `volumes` on darktable's `UserBackground` queue with no progress, the one before it
    /// cancelled, as a `CancelListing` cancels it, answered by [`LibraryEvent::Volumes`],
    /// which carries no number.
    fn list_volumes(&mut self) {
        if let Some(older) = self.volumes.take() {
            self.jobs.control.cancel(older);
        }
        let outbox = self.jobs.outbox.clone();
        let job = self.jobs.add(self.applied, Queue::UserBackground, |_| {
            jobs::Job::new("volumes", "listing the volumes", move |context| {
                // The mounts are read on the library's own thread, so a share that hangs
                // holds that thread alone, never this worker.
                let tell = |event| outbox.send(Event::Library(event));
                library::volumes(&tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.volumes = Some(job);
    }

    /// [`LibraryCommand::WatchCards`], the command numbered [`Self::applied`] (decision 85,
    /// A card coming in): the watch before it ended, the volumes read every few seconds on
    /// a thread of the watch's own and each card in counted against `trees`
    /// ([`cards::Watch`]), whatever folder is open, or none; a card the watch before knew
    /// that is gone by the new one's first read told out.
    fn watch_cards(&mut self, trees: library::Trees) {
        let was_in = (self.cards.as_ref()).map_or_else(Vec::new, cards::Watch::cards_in);
        self.stop_watching_cards();
        let (inbox, reader) = (self.jobs.inbox.clone(), &self.card_reader);
        self.cards = cards::Watch::start(self.applied, trees, reader, inbox, was_in);
    }

    /// [`LibraryCommand::StopWatchingCards`]: the watch ended, its counts cancelled.
    fn stop_watching_cards(&mut self) {
        if let Some(watch) = self.cards.take() {
            watch.end(&self.jobs);
        }
    }

    /// [`Inbox::Cards`]: the cards the watch numbered `watch` found come in or gone, for
    /// the watch now alone ([`cards::Watch::changed`]).
    fn cards_changed(&mut self, watch: u64, changes: library::CardChanges) {
        if let Some(cards) = self.cards.as_mut() {
            cards.changed(watch, changes, &mut self.jobs, &self.fingerprints);
        }
    }

    /// [`LibraryCommand::PreviewImport`], the command numbered [`Self::applied`] (decision
    /// 85): where each checked photo would go and what stands in the way, worked out by a
    /// job of kind `import preview` on darktable's `UserForeground` queue with no progress,
    /// as Export's preview, the one before cancelled, answered by
    /// [`LibraryEvent::ImportPreview`] in this command's number; the import's time is now,
    /// and the check for the photos imported before reads its fingerprints through the
    /// session's memo. Whatever folder is open, or none.
    fn preview_import(&mut self, photos: library::ImportPhotos, settings: library::ImportSettings) {
        if let Some(older) = self.import_preview.take() {
            self.jobs.control.cancel(older);
        }
        let preview = self.applied;
        let outbox = self.jobs.outbox.clone();
        let fingerprints = Arc::clone(&self.fingerprints);
        let now = crate::names::now();
        let description = format!("previewing an import from {}", photos.folder.display());
        let job = self.jobs.add(preview, Queue::UserForeground, |_| {
            jobs::Job::new("import preview", description, move |context| {
                let tell = |event| outbox.send(Event::Library(event));
                library::preview_import(
                    preview,
                    &photos,
                    &settings,
                    now,
                    &fingerprints,
                    &tell,
                    &|| context.cancelled(),
                );
                Ok(())
            })
        });
        self.import_preview = Some(job);
    }

    /// [`LibraryCommand::Import`], the command numbered [`Self::applied`] (decision 85): the
    /// photos copied by a job of kind `import` on darktable's `UserForeground` queue, as
    /// `dt_control_import`, cancellable, its title "Importing 214 photos", its progress the
    /// photos done of all, its detail the photo under way and its destination the folder the
    /// photos go to, the deepest common one; each photo as it ends in
    /// [`LibraryEvent::Imported`] chunks in this command's number. As it ends, its outcome
    /// counts what landed; one stopped by the source or the destination failing fails with
    /// that, else with its first photo's failure; and one that had photos fail or not
    /// reached, but not cancelled nor refused, offers Try again, which copies those with the
    /// same settings. Where it is a retry, `retry` names the job it tries again. Whatever
    /// folder is open, or none.
    fn import(
        &mut self,
        photos: library::ImportPhotos,
        settings: library::ImportSettings,
        retry: Option<JobId>,
    ) {
        let import = self.applied;
        let outbox = self.jobs.outbox.clone();
        let retries = self.jobs.retries.clone();
        let build = self.build.clone();
        let now = crate::names::now();
        let total = photos.in_order().len();
        let description = format!("import {total} images from {}", photos.folder.display());
        let title = jobs::Message::new("job-import").with("count", total);
        self.jobs.add(import, Queue::UserForeground, |_| {
            let job = jobs::Job::new("import", description, move |context| {
                let tell = |event| outbox.send(Event::Library(event));
                let step = |step: library::ImportStep<'_>| match step {
                    library::ImportStep::Destination(folder) => {
                        context.set_destination(jobs::Destination::Folder(folder.to_owned()));
                    }
                    library::ImportStep::Photo { name, .. } => {
                        let now = jobs::Message::new("job-import-now").with("photo", name);
                        context.set_detail(Some(now));
                    }
                    library::ImportStep::Done { done, total } => {
                        context.set_progress(done as u64, Some(total as u64));
                    }
                };
                let cancel = || context.cancelled();
                let end = library::run_import(
                    import, &photos, &settings, now, &build, &tell, &step, &cancel,
                );
                context.set_outcome(import_outcome(&end));
                // Its retry is kept before the body returns, so before the offer reaches a
                // client.
                if !end.cancelled && end.refused.is_none() && !end.left.is_empty() {
                    context.offer(jobs::Offer::Retry {
                        items: end.left.len() as u64,
                    });
                    let left = library::ImportPhotos {
                        folder: photos.folder.clone(),
                        files: end.left.clone(),
                    };
                    let again = Command::Library(LibraryCommand::Import {
                        photos: left,
                        settings: settings.clone(),
                    });
                    retries.keep(context.job(), again, Numbering::of(end.left.len()));
                }
                match end.refused.or(end.failure) {
                    Some(failure) => {
                        let ended = jobs::Failure::new(failure.cause.id(), failure.reason);
                        Err(match failure.photo {
                            Some(photo) => ended.item(photos.folder.join(photo)),
                            None => ended,
                        })
                    }
                    None => Ok(()),
                }
            })
            .progress(title, true)
            .total(total as u64);
            match retry {
                Some(old) => job.retries(old),
                None => job,
            }
        });
    }

    /// [`LibraryCommand::SourceSubfolders`], the command numbered [`Self::applied`]: a
    /// place's subfolders for the Import tool's Folders tree, listed by a job of kind
    /// `subfolders` on darktable's `UserBackground` queue with no progress, as
    /// [`Self::subfolders`] lists the open folder's, but whatever folder is open, or none,
    /// answered in this command's own number; the library refuses a relative folder or one
    /// with a `..`. A second ask for the same folder cancels the first.
    fn source_subfolders(&mut self, folder: PathBuf) {
        let control = &self.jobs.control;
        self.source_subfolders.retain(|(asked, job)| {
            let running = control.state(*job).is_some();
            if running && *asked == folder {
                control.cancel(*job);
            }
            running && *asked != folder
        });
        let open = self.applied;
        let outbox = self.jobs.outbox.clone();
        let description = format!("listing the subfolders of {}", folder.display());
        let place = folder.clone();
        // A test holds it with the folder's hold, which no reading has taken.
        #[cfg(test)]
        let hold = self.folder_hold.take();
        let job = self.jobs.add(open, Queue::UserBackground, |_| {
            jobs::Job::new("subfolders", description, move |context| {
                #[cfg(test)]
                if let Some(hold) = &hold
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                let tell = |event| outbox.send(Event::Library(event));
                library::source_subfolders(open, &place, &tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.source_subfolders.push((folder, job));
    }

    /// Cancels the latest listing of Import's source, its check and its photos'
    /// thumbnails, which then send nothing more.
    fn drop_listing(&mut self) {
        if let Some(source) = self.source.take() {
            let jobs = [source.job].into_iter().chain(source.check);
            for job in jobs.chain(source.thumbnails) {
                self.jobs.control.cancel(job);
            }
        }
    }

    /// [`Command::Cache`], the command numbered [`Self::applied`] (decision 76): the limit
    /// applied; the sizes told at once where the handle counts them, then walked again; a
    /// limited kind cleared by a cancellable `UserBackground` job, as darktable's Rebuild
    /// Cache runs. With no cache, a limit is nothing, the sizes say so in `events` and a
    /// Clear is refused.
    fn cache(
        &mut self,
        command: CacheCommand,
        events: &mut Vec<Event>,
    ) -> Result<(), SessionError> {
        let Some(upkeep) = &self.cache else {
            return match command {
                CacheCommand::Limit(_) => Ok(()),
                CacheCommand::Sizes => {
                    events.push(Event::Cache(CacheEvent::NoCache));
                    Ok(())
                }
                CacheCommand::Clear { .. } => Err(SessionError::NoCache),
            };
        };
        let outbox = self.jobs.outbox.clone();
        let tell: cache::Tell = Arc::new(move |event| outbox.send(event));
        match command {
            CacheCommand::Limit(limit) => upkeep.set_limit(limit, &self.jobs.control),
            CacheCommand::Sizes => {
                // Sent before the walk is added, so its answer never comes first.
                upkeep.tell_counted(&tell);
                upkeep.walk_for_sizes(self.applied, &self.jobs.control, tell);
            }
            CacheCommand::Clear { kind } => {
                if kind.policy() == Policy::Kept {
                    return Err(SessionError::CacheKept { kind });
                }
                if upkeep.clearing(kind, &self.jobs.control) {
                    return Err(SessionError::CacheClearing { kind });
                }
                let job = upkeep.clear_job(
                    kind,
                    tell,
                    #[cfg(test)]
                    self.clear_hold.take(),
                );
                let job = self.jobs.add(self.applied, Queue::UserBackground, |_| job);
                upkeep.clears(kind, job);
            }
        }
        Ok(())
    }

    /// [`LibraryCommand::Thumbnails`]: each of the folder's `photos` a job on darktable's
    /// `SystemForeground` queue, as darktable's thumbnail loads (decision 57), with no
    /// progress, deduplicated by the open, the photo and the size; added from the last, so
    /// the first, on the stack's top, is read first. Its picture goes out as
    /// [`Event::Library`], from the disk cache where it holds it, and one read is kept
    /// there ([`thumbnail`], decision 76). Nothing with no folder open.
    fn thumbnails(&mut self, photos: Vec<String>, size: u32) {
        let Some((open, folder)) = self.shown.clone() else {
            return;
        };
        let wanted = photos.into_iter().map(|photo| thumbnail::Wanted {
            folder: folder.clone(),
            photo,
            named: thumbnail::Named::Folder,
        });
        let jobs = self.thumbnail_jobs(open, wanted.collect(), size);
        let control = &self.jobs.control;
        self.thumbnails.retain(|&job| control.state(job).is_some());
        self.thumbnails.extend(jobs);
    }

    /// [`LibraryCommand::PhotoThumbnails`]: each of the photos opened alone at `paths` read
    /// as a folder's photo is ([`Self::thumbnails`]), from its own file, its folder never
    /// listed, whatever is open. Each goes out as [`LibraryEvent::PhotoThumbnail`], naming
    /// its path and the latest open or close; the next open or close cancels those not yet
    /// sent.
    fn photo_thumbnails(&mut self, paths: Vec<PathBuf>, size: u32) {
        let wanted = paths.into_iter().map(|path| thumbnail::Wanted {
            folder: path.parent().unwrap_or(Path::new("")).to_owned(),
            photo: (path.file_name().unwrap_or_default().to_string_lossy()).into_owned(),
            named: thumbnail::Named::Alone(path),
        });
        let jobs = self.thumbnail_jobs(self.latest_library, wanted.collect(), size);
        let control = &self.jobs.control;
        self.thumbnails.retain(|&job| control.state(job).is_some());
        self.thumbnails.extend(jobs);
    }

    /// The jobs of [`Self::thumbnails`], [`Self::photo_thumbnails`] and
    /// [`Self::source_thumbnails`], each thumbnail `wanted` at `size` named by the command
    /// numbered `open`, the first read first.
    fn thumbnail_jobs(
        &mut self,
        open: u64,
        wanted: Vec<thumbnail::Wanted>,
        size: u32,
    ) -> Vec<JobId> {
        let mut jobs = Vec::new();
        #[cfg(test)]
        let hold = self.thumbnails_hold.take();
        // The command's jobs share one tally, logged once the last has ended.
        let cached = (self.cache.clone()).map(|upkeep| (upkeep, Arc::new(Tally::new(size))));
        let raw = self.raw_thumbnails;
        let fingerprints = &self.fingerprints;
        for thumbnail::Wanted {
            folder,
            photo,
            named,
        } in wanted.into_iter().rev()
        {
            // A folder's photo is told apart by its name, a photo alone and a source's by
            // their paths; a source's photo has no render, nor an edit the session follows.
            let key = match &named {
                thumbnail::Named::Alone(path) => {
                    self.rendered_thumbnails.asked_alone(open, path, size);
                    let path = path.as_os_str().as_encoded_bytes();
                    [format!("alone/{open}/{size}/").as_bytes(), path].concat()
                }
                thumbnail::Named::Source(path) => {
                    let path = path.as_os_str().as_encoded_bytes();
                    [format!("source/{open}/{size}/").as_bytes(), path].concat()
                }
                thumbnail::Named::Folder => {
                    self.rendered_thumbnails.asked(open, &folder, &photo, size);
                    format!("{open}/{size}/{photo}").into_bytes()
                }
            };
            let description = format!("thumbnail of {photo} at {size}");
            let outbox = self.jobs.outbox.clone();
            let cached = cached.clone();
            let fingerprints = Arc::clone(fingerprints);
            #[cfg(test)]
            let hold = hold.clone();
            let job = self.jobs.add(self.applied, Queue::SystemForeground, |_| {
                jobs::Job::new("thumbnail", description, move |context| {
                    #[cfg(test)]
                    if let Some(hold) = &hold {
                        hold.wait();
                    }
                    let tell = |event| outbox.send(Event::Library(thumbnail::named(event, &named)));
                    let asked = thumbnail::Asked {
                        open,
                        folder: &folder,
                        photo: &photo,
                        size,
                        raw,
                        // A card's file is no edited photo's, whatever its fingerprint.
                        embedded_only: matches!(named, thumbnail::Named::Source(_)),
                    };
                    let cached =
                        (cached.as_ref()).map(|(upkeep, tally)| (upkeep, &**tally, &*fingerprints));
                    let cancel = || context.cancelled();
                    let (read, facts) = (library::thumbnail, thumbnail::raw_facts);
                    thumbnail::serve(cached, &asked, &tell, &cancel, read, facts);
                    Ok(())
                })
                .dedup(key)
            });
            jobs.push(job);
        }
        jobs
    }

    /// Renders the photo at the viewport's size and publishes it, once both are known. A
    /// tool whose binding fails is left out of it and reported in `events`, once until
    /// it binds again. A tool's colour picker on is measured at its operation in the
    /// render's own submission; a reduction there the GPU refuses turns the pickers off,
    /// and the frame is rendered again without it. `dragging` where it answers a batch of
    /// a gesture's changes alone, the gesture still under way: zoomed past Fit, a change
    /// that would rerun a whole-image round of the detail then leaves the detail pending
    /// and renders the fitted frame alone (decision 99).
    ///
    /// Under `-d perf`, a frame's line follows its pipelines': its time, its passes' GPU
    /// time, its submissions and their summed wait for the submit gate (decision 112's
    /// measurement).
    fn render(
        &mut self,
        since: Instant,
        dragging: bool,
        events: &mut Vec<Event>,
    ) -> Result<Option<Frame>, SessionError> {
        let timed = tracing::enabled!(target: "perf", tracing::Level::DEBUG)
            .then(|| (Instant::now(), Submissions::so_far()));
        let rendered = self.render_retrying(since, dragging, events);
        if let (Some((start, before)), Ok(Some(frame))) = (timed, &rendered) {
            let submissions = Submissions::so_far().since(before);
            let line = frame_line(start.elapsed(), &frame.timings, submissions);
            tracing::debug!(target: "perf", "{line}");
        }
        rendered
    }

    /// [`Self::render`]'s frame: rendered again without the reduction where a tool's picker
    /// in its submission failed it.
    fn render_retrying(
        &mut self,
        since: Instant,
        dragging: bool,
        events: &mut Vec<Event>,
    ) -> Result<Option<Frame>, SessionError> {
        let mut reduced = false;
        // A tool's picker measures nothing while `Hide` hides a tool (decision 78).
        if !self.pickers.probing() || self.hiding() {
            return self.render_frame(since, dragging, events, false, &mut reduced);
        }
        let (rendered, error) =
            self.caught(|engine| engine.render_frame(since, dragging, events, true, &mut reduced));
        let Some(error) = error else {
            return rendered;
        };
        // What the failed submission left is not to be trusted: the frame from scratch, as
        // after any GPU error.
        let start_over = |engine: &mut Self| {
            if let Some(open) = &mut engine.open {
                open.pipeline = None;
                open.detail = None;
            }
            engine.display = None;
            if let Some(meter) = &mut engine.meter {
                meter.discard();
            }
            engine.pickers.discard();
        };
        start_over(self);
        // With no reduction in the submission, the error is the frame's.
        if !reduced {
            return Err(SessionError::Gpu(error));
        }
        // Without the reduction: only where that one renders was the reduction to blame,
        // and the pickers go off; where it fails too, the error is the frame's.
        let (again, retry_error) =
            self.caught(|engine| engine.render_frame(since, dragging, events, false, &mut reduced));
        if let Some(retry_error) = retry_error {
            start_over(self);
            return Err(SessionError::Gpu(retry_error));
        }
        self.pickers_fail(error, events);
        again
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
    fn count_raw_histogram(&mut self, events: &mut Vec<Event>) {
        let Some(open) = &self.open else {
            return;
        };
        if open.input.is_none() || open.image.raw_histogram.is_some() || open.image.camera.is_none()
        {
            return;
        }
        let shown = edit::instances(&open.shown(), self.operations, &self.tools, &open.image);
        let saved = edit::instances(
            &open.saved_edit(),
            self.operations,
            &self.tools,
            &open.image,
        );
        let shown_reads = raw_histogram::read_by(&shown.instances, &open.image);
        let either: Vec<pipeline::Instance> = (shown.instances.into_iter())
            .chain(saved.instances)
            .collect();
        // In error scopes of its own: a GPU error is no histogram, never a panic, whether
        // a batch's guard is round it or not.
        let (counted, gpu_error) = self.caught(|engine| {
            #[cfg(test)]
            if engine.fail_histogram {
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
            let Some(input) = &open.input else {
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
                let failed = std::mem::take(&mut open.histogram_failed);
                open.stale_frame |= failed && shown_reads;
                // A thumbnail that waited for it is planned at the next tick.
                let path = open.sidecar.with_extension("");
                self.rendered_thumbnails.due(&path);
                return;
            }
            (Ok(None), None) => return,
            (_, Some(error)) => SessionError::Gpu(error),
            (Err(error), None) => error.into(),
        };
        if open.histogram_failed {
            tracing::debug!(target: "pipe", "the raw's histogram, again: {error}");
        } else {
            tracing::error!(target: "pipe", "the raw's histogram: {error}");
            open.histogram_failed = true;
            events.push(Event::Failed(error));
        }
    }

    /// The values and the frame again where the frame shown renders automatic mode as
    /// manual mode, the raw's histogram counted since a failure (decision 87); nothing
    /// otherwise.
    fn stale_frame(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        if !self.stale() {
            return events;
        }
        #[cfg(test)]
        if self.poison_refresh {
            Self::poison(Some(&Poison::Always), &self.gpu, false);
        }
        if let Some(open) = &mut self.open {
            events.push(Event::Values(open.values(
                self.operations,
                &self.tools,
                self.applied,
            )));
        }
        events.extend(self.view_event());
        let rendered = self.render(Instant::now(), false, &mut events);
        self.answer_view(&rendered, &mut events, 0);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        events
    }

    /// Whether the frame shown renders automatic mode as manual mode, the raw's histogram
    /// counted since after a failure (decision 87): the turn renders it again.
    fn stale(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.stale_frame)
    }

    /// After a refresh's `events`, as published: a stale frame is fresh once the refresh's
    /// frame went out, and stays stale for the next turn where none did, as after a GPU
    /// error the guard dropped it, at most [`STALE_FRAME_TRIES`] turns, then left as it is,
    /// said once (decision 87).
    fn settle_stale_frame(&mut self, events: &[Event]) {
        let Some(open) = &mut self.open else {
            return;
        };
        if !open.stale_frame {
            return;
        }
        if events.iter().any(|event| matches!(event, Event::Frame(_))) {
            open.stale_frame = false;
            open.stale_tries = 0;
            return;
        }
        open.stale_tries += 1;
        if open.stale_tries >= STALE_FRAME_TRIES {
            tracing::error!(target: "pipe", "the frame stays at manual mode's exposure: rendering it with the raw's histogram failed {STALE_FRAME_TRIES} times");
            open.stale_frame = false;
            open.stale_tries = 0;
        }
    }

    /// [`Self::render`]'s one try, measuring at the tool picker's operation with
    /// `probe`; `reduced` says whether a reduction there went into its submission.
    #[expect(
        clippy::too_many_lines,
        reason = "one try at a frame, step by step; #887 moves it into session/render.rs"
    )]
    fn render_frame(
        &mut self,
        since: Instant,
        dragging: bool,
        events: &mut Vec<Event>,
        probe: bool,
        reduced: &mut bool,
    ) -> Result<Option<Frame>, SessionError> {
        self.zoom_refused = None;
        // Since when the fitted frame has followed the detail, should it still: any render
        // but a detail's first renders it.
        let behind = self.overview_behind.take();
        let (Some(open), Some((width, height))) = (&mut self.open, self.size) else {
            return Ok(None);
        };
        // A photo still opening has nothing to render yet.
        let Some(input) = open.input.clone() else {
            return Ok(None);
        };
        let pipe = Pipe::Viewport { width, height };
        // The edit as shown, the tools `Hide` hides as if reset.
        let bound = edit::instances(&open.shown(), self.operations, &self.tools, &open.image);
        let failing: BTreeSet<&'static str> = bound.failed.iter().map(|(id, _)| *id).collect();
        for (tool, source) in bound.failed {
            if !open.failing.contains(tool) {
                tracing::error!(target: "pipe", "tool {tool} left out: {source}");
                events.push(Event::Failed(SessionError::Tool { tool, source }));
            }
        }
        open.failing = failing;
        let limits = viewport_limits(&self.limits, [width, height], &open.sensor);
        let mut plan = pipeline::plan(&bound.instances, &open.image, open.sensor, pipe, &limits)?;
        let extent = plan.extent();
        // Zoomed past Fit, the detail's plan of the region the view shows at the scale it
        // renders, over the fitted pipeline's demosaic image, or in a tiled viewport the raw
        // stage's output it keeps (decision 99). Where it cannot render yet, with an
        // operation it refuses, the frame stays at Fit, and why is kept for the batch's
        // `View` to be refused with.
        let refuse = |why: String| {
            tracing::debug!(target: "pipe", "zoom: stays at Fit: {why}");
            Some(SessionError::Zoom(why))
        };
        let placed = crate::view::zoomed(extent, (width, height), &self.view);
        let kept = open.detail.as_ref();
        let (image, anticipate, device) = (&open.image, self.anticipate_move, &self.limits);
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
        // One budget for both pipelines (decision 99): where the detail takes them past it,
        // the fitted pipeline gives up demosaic's full-resolution image first, its plan
        // tiled within the budget less the detail and its other buffers, and the detail
        // starts from the raw stage's output it keeps; what passes the budget still is
        // logged.
        if let Ok(Some((_, _, planned))) = &detail {
            let own = pipeline::detail_bytes(planned);
            let beside = pipeline::fitted_beside(&plan, own, &limits);
            let tiled = beside.and_then(|within| {
                pipeline::plan(instances, image, open.sensor, pipe, &within).ok()
            });
            if let Some(tiled) = tiled.filter(|tiled| tiled.tiled.is_some()) {
                tracing::debug!(
                    target: "memory",
                    "zoom: the fitted pipeline tiles, giving up demosaic's full-resolution image: {:.0} MiB with the detail's {:.0} MiB passes the {:.0} MiB budget",
                    pipeline::mebibytes(plan.bytes()),
                    pipeline::mebibytes(own),
                    pipeline::mebibytes(limits.budget)
                );
                plan = tiled;
                detail = plan_detail(&plan);
            }
        }
        let detail = match detail {
            Ok(detail) => detail,
            Err(why) => {
                self.zoom_refused = refuse(why);
                None
            }
        };
        // At Fit, the detail kept is the first to go where it takes the fitted pipeline past
        // the budget; going back past Fit builds it again.
        if placed.is_none()
            && let Some(kept) = &open.detail
            && plan.bytes() <= limits.budget
            && plan.bytes() + pipeline::detail_bytes(kept.pipeline.plan()) > limits.budget
        {
            tracing::debug!(
                target: "memory",
                "zoom: the detail pipeline kept at Fit, {:.0} MiB, freed: with the fitted pipeline's {:.0} MiB it passes the {:.0} MiB budget",
                pipeline::mebibytes(pipeline::detail_bytes(kept.pipeline.plan())),
                pipeline::mebibytes(plan.bytes()),
                pipeline::mebibytes(limits.budget)
            );
            open.detail = None;
        }
        // The instances the detail runs over its source, for its whole-image results.
        let after = pipeline::detail_instances(&bound.instances, &plan);
        let probing = probe
            .then(|| {
                let image = &open.image;
                pickers::probing(
                    &mut self.pickers,
                    &plan,
                    &bound.instances,
                    image,
                    self.applied,
                )
            })
            .flatten();
        let pipeline = match open.pipeline.take() {
            Some(pipeline) => pollster::block_on(pipeline.update(&self.gpu, plan))?,
            // The photo's first, taking the kernels earlier photos compiled; the session
            // keeps its own, so a build that fails loses none of them.
            None => {
                let kernels = self.kernels.clone();
                let built = Pipeline::with_kernels(&self.gpu, plan, input, kernels);
                let pipeline = pollster::block_on(built)?;
                #[cfg(test)]
                {
                    self.compiled += pipeline.kernels() - self.kernels.len();
                }
                pipeline
            }
        };
        let pipeline = open.pipeline.insert(pipeline);
        #[cfg(test)]
        if let Some(chunking) = self.chunking {
            pipeline.set_chunking(chunking);
        }
        // A thumbnail reading what this frame writes stops before it, and the others wait
        // for the editing to pause.
        let path = open.sidecar.with_extension("");
        (self.rendered_thumbnails).before_frame(&path, &self.jobs.control, pipeline);
        *self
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
            let fitted_due = fresh || !pipeline.rendered();
            let (source, key) = (pipeline.detail_source()).expect("a viewport's first cache point");
            // What the frame shown last is, kept should this render not publish one.
            let was_shown = (open.detail.as_ref()).map_or((region, scale, false, false), |d| {
                (d.region, d.scale, d.shown, d.pending)
            });
            let (old, old_display, mut results) = match open.detail.take() {
                Some(old) => (Some(old.pipeline), Some(old.display), old.results),
                None => (None, None, Results::with_kernels(pipeline.shared_kernels())),
            };
            // Keyed on that image, its whole-image passes left out where their results are
            // held, and the rounds that compute those whose key changed, haze removal's
            // estimate borrowed from the fitted pipeline (decision 99). One the GPU cannot
            // bind, as an export's, leaves the frame at Fit. Its rounds' tiles are sized within
            // what the fitted pipeline and the detail's own buffers, made before them, leave of
            // the budget first, the source they read counted as theirs, as an export's tiles
            // count their input; where the fitted pipeline passes the budget alone, within the
            // budget, as at Fit.
            let instances = &after;
            // As made: a plan taken in place may use less of its buffers than they hold.
            let fitted_bytes = pipeline.bytes();
            let left = if fitted_bytes <= limits.budget {
                let taken = fitted_bytes - source.buffer().size();
                (limits.budget).saturating_sub(taken + pipeline::detail_bytes(&planned))
            } else {
                limits.budget
            };
            let planned = results.plan(
                planned,
                key,
                instances,
                &open.image,
                &limits,
                left,
                Some(pipeline),
            );
            let (planned, rounds) = match planned {
                Ok(planned) => planned,
                Err(error) => {
                    self.zoom_refused = refuse(error.to_string());
                    break 'detail;
                }
            };
            // During a gesture, a change that would rerun a whole-image round leaves the
            // detail as it is, pending, and the frame is the fitted one, as at Fit (decision
            // 99): the drag runs no round, and the detail, its rounds run, follows the
            // gesture's end. A detail not built yet renders.
            let (old, old_display) = match (old, old_display) {
                (Some(kept), Some(display)) if dragging && !rounds.is_empty() => {
                    let (region, scale, ..) = was_shown;
                    open.detail = Some(Detail {
                        pipeline: kept,
                        results,
                        display,
                        region,
                        scale,
                        shown: false,
                        pending: true,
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
                    self.zoom_refused = Some(SessionError::Zoom(error.to_string()));
                    break 'detail;
                }
                (Ok(_), Some(error)) => {
                    tracing::error!(target: "pipe", "zoom: stays at Fit: the detail on the GPU: {error}");
                    self.zoom_refused = Some(SessionError::Zoom(error.to_string()));
                    break 'detail;
                }
            };
            #[cfg(test)]
            {
                self.compiled += built.kernels() - had;
            }
            let mut detail = built;
            // In chunks as the fitted frame is, and so is each tile of its rounds (decision
            // 112).
            let chunking = pipeline::Chunking::Bounded(pipeline::CHUNK_BOUND);
            #[cfg(test)]
            let chunking = self.chunking.unwrap_or(chunking);
            detail.set_chunking(chunking);
            // Both pipelines' buffers as made, the detail's but the source it reads in place and
            // with its display pair, and the largest round tile's while it runs.
            let display_pair = 2 * detail.output().desc().buffer_size();
            let own = detail.bytes() - source.buffer().size() + display_pair;
            let peak = fitted_bytes + own + round_bytes;
            let detail_output = detail.output();
            let detail_desc = detail_output.desc();
            let detail_bytes = detail_desc.buffer_size();
            // The detail, rendered where the edit, its region or its scale changed it;
            // else the one published, shown again.
            let detail_due = detail_fresh || !detail.rendered();
            let detail_next = if detail_due {
                1 - detail_display.published
            } else {
                detail_display.published
            };
            // The detail first (decision 99): where both are due and the detail reads
            // nothing the fitted passes write, its source and any result it borrows
            // current, the fitted frame follows in a frame of its own, once no command
            // waits, or with this frame's passes once it has waited `OVERVIEW_LAG`. A
            // tool's picker, measuring in the fitted passes, and a new size, whose
            // display holds no fitted frame yet, keep them together.
            let overdue = behind.is_some_and(|since| since.elapsed() >= OVERVIEW_LAG);
            let deferred = fitted_due
                && detail_due
                && !fresh
                && !overdue
                && probing.is_none()
                && pipeline.lends_current();
            let fitted_due = fitted_due && !deferred;
            // One frame of bounded turns (decisions 99 and 112): the fitted pipeline's
            // chunks where due, its copy in the last, then the detail's, its copy in its last,
            // at most two chunks in flight across both.
            let start = Instant::now();
            let mut flight = pipeline::InFlight::default();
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
            // Every fitted chunk done first, so a tile's chunks, outside the two in flight,
            // never make a third.
            let fitted = match fitted {
                Ok(fitted) if !rounds.is_empty() => flight.drain(&self.gpu).map(|()| fitted),
                fitted => fitted,
            };
            let rounds = if rounds.is_empty() || fitted.is_err() {
                (Ok(Timings::default()), None)
            } else {
                #[cfg(test)]
                self.in_flight_at_rounds.push(flight.len());
                let memory = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::OutOfMemory);
                let validation = (self.gpu.device).push_error_scope(wgpu::ErrorFilter::Validation);
                let ran = pollster::block_on(results.run(&self.gpu, rounds, &source, chunking));
                let validation = pollster::block_on(validation.pop());
                (ran, pollster::block_on(memory.pop()).or(validation))
            };
            let rounds = match rounds {
                (Ok(rounds), None) => rounds,
                (Err(error), _) => {
                    tracing::error!(target: "pipe", "zoom: stays at Fit: a round: {error}");
                    self.zoom_refused = Some(SessionError::Zoom(error.to_string()));
                    break 'detail;
                }
                (Ok(_), Some(error)) => {
                    tracing::error!(target: "pipe", "zoom: stays at Fit: a round on the GPU: {error}");
                    self.zoom_refused = Some(SessionError::Zoom(error.to_string()));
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
            Self::poison(self.poison.as_ref(), &self.gpu, *reduced);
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
                    let (region, scale, shown, pending) = was_shown;
                    open.detail = Some(Detail {
                        pipeline: detail,
                        results,
                        display: detail_display,
                        region,
                        scale,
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
                self.overview_behind = Some(behind.unwrap_or(since));
            }
            let buffer = detail_display.buffers[detail_next].clone();
            open.detail = Some(Detail {
                pipeline: detail,
                results,
                display: detail_display,
                region,
                scale,
                shown: true,
                pending: false,
            });
            if peak > open.zoom_peak {
                open.zoom_peak = peak;
                tracing::debug!(
                    target: "perf",
                    "zoom: peak {:.0} MiB for both pipelines' buffers, {:.0} MiB of them the fitted pipeline's, against the {:.0} MiB budget",
                    pipeline::mebibytes(peak),
                    pipeline::mebibytes(fitted_bytes),
                    pipeline::mebibytes(limits.budget)
                );
            }
            #[cfg(not(test))]
            let published = Instant::now();
            #[cfg(test)]
            let published = self.published_at.unwrap_or_else(Instant::now);
            open.history.published(published);
            // The scopes and the Colour picker read the fitted frame, so they give the
            // same values at every zoom (decisions 19, 79 and 99): where it follows, as
            // it does.
            self.probed(probing, recorded, events);
            if let Some(overview) = &overview {
                let whole = [desc.width, desc.height];
                self.count(&overview.buffer, whole, self.applied, events);
                self.sample(&overview.buffer, whole, events);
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
                detail_pending: false,
            }));
        }
        // At Fit the detail pipeline is kept, not rendered; past it, a gesture's change
        // leaves it pending, the fitted frame standing in for it.
        if let Some(detail) = &mut open.detail {
            detail.shown = false;
            detail.pending = detail_pending;
        }
        let place = FramePlace::fitted(extent, (width, height));
        let probe = Self::probe(
            self.pickers.probe_mut(),
            &self.gpu,
            probing.as_ref(),
            &mut recorded,
        );
        #[cfg(test)]
        if let Some(hold) = self.chunks_hold.take() {
            pipeline.hold_chunks(move || hold.wait());
        }
        // In chunks of bounded GPU time, each a turn at the submit gate, the copy into the
        // display buffer in the last (decision 112); no command is taken between them.
        let rendered = pipeline.render_probing(&self.gpu, probe, |encoder| {
            encoder.copy_buffer_to_buffer(output.buffer(), 0, &display.buffers[next], 0, bytes);
        });
        *reduced = recorded.is_some();
        #[cfg(test)]
        Self::poison(self.poison.as_ref(), &self.gpu, *reduced);
        let probing =
            probing.filter(|probing| probing.missed() || matches!(rendered, Ok((_, true))));
        let (timings, _) = rendered?;
        let display = self.display.as_mut().expect("the display just used");
        display.published = next;
        display.through = self.applied;
        // The frame includes every change so far, which the history's merging times from.
        #[cfg(not(test))]
        let published = Instant::now();
        #[cfg(test)]
        let published = self.published_at.unwrap_or_else(Instant::now);
        open.history.published(published);
        let buffer = display.buffers[next].clone();
        // The reading at the operation on its way; then counted after the copy, if a
        // client asks, then measured under the colour picker on; the readings come later.
        self.probed(probing, recorded, events);
        self.count(&buffer, [desc.width, desc.height], self.applied, events);
        self.sample(&buffer, [desc.width, desc.height], events);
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
        }))
    }
}

/// The perf domain's line for a live frame that took `wall` from the render's start to its
/// publication: its passes' GPU time from `timings`, left out where NaN, without timestamp
/// queries, and its `submissions` (decision 112's measurement).
fn frame_line(wall: Duration, timings: &Timings, submissions: Submissions) -> String {
    let gpu_ms: f64 = timings.passes.iter().map(|(_, ms)| ms).sum();
    let gpu = if gpu_ms.is_nan() {
        String::new()
    } else {
        format!(", GPU: {gpu_ms:.1} ms")
    };
    let Submissions { count, waited } = submissions;
    format!(
        "live frame in {:.1} ms{gpu}, {count} {}, gate wait: {:.1} ms",
        wall.as_secs_f64() * 1e3,
        if count == 1 {
            "submission"
        } else {
            "submissions"
        },
        waited.as_secs_f64() * 1e3
    )
}

impl Open {
    /// The orientation the live frame shows the photo in: Orientation's option in its edit,
    /// a tool `Hide` hides as if reset, the photo's own at auto (decision 99); not turned
    /// at all while the tool is off, its operation left out (decision 115).
    fn orientation(&self) -> crate::view::Orientation {
        use apertrust_tools::processing::orientation::{FLIP, ORIENTATION, Orientation};
        let shown = self.shown();
        if !shown.is_on(&Orientation) {
            return crate::view::Orientation::default();
        }
        let choice = shown.tool(FLIP).and_then(|tool| tool.choice(ORIENTATION));
        crate::view::Orientation::shown(choice.unwrap_or(0), &self.image)
    }

    /// Each tool's memory of the photo after `moment` ([`ProcessingTool::remember`]), every
    /// tool's, or `only`'s. A tool whose code panics keeps the memory it had.
    fn remember(&mut self, tools: &[&dyn ProcessingTool], moment: Moment<'_>, only: Option<&str>) {
        remember(
            &mut self.memories,
            &self.edit,
            &self.image,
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
        if self.hidden.is_empty() {
            return Cow::Borrowed(&self.edit);
        }
        let mut edit = self.edit.clone();
        for tool in &self.hidden {
            edit.tools.remove(*tool);
        }
        Cow::Owned(edit)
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
        sidecar::log_xml(&self.file, &log, clocks, (operations, tools), build)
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
                self.gesture = Some(Gesture {
                    tool: tool.to_owned(),
                    source,
                    note: note.cloned(),
                    edit: self.edit.clone(),
                    held: self.held.clone(),
                    unsaved: self.unsaved,
                    memories: self.memories.clone(),
                });
            }
        } else if !matches!(command, Command::CancelGesture { .. } | Command::RetrySave) {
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
        (self.edit, self.held, self.unsaved) = (gesture.edit, gesture.held, gesture.unsaved);
        self.memories = gesture.memories;
        Some(changed)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "every control's value, tool by tool; #887 moves it into session/values.rs"
    )]
    fn values(
        &mut self,
        operations: &[&dyn Operation],
        tools: &[&dyn ProcessingTool],
        through: u64,
    ) -> Values {
        let mut edited = false;
        // On a photo open for viewing only, no control can change anything.
        let editable = self.view_only.is_none();
        // The computed values shown, by tool and row, computed once the edit is bound.
        let mut shown_computed = Vec::new();
        let mut tools_state: Vec<ToolState> = tools
            .iter()
            .enumerate()
            .map(|(at, tool)| {
                let definition = tool.definition();
                let set = self.edit.tools.get(definition.tool.id);
                // Every control's value: the edit's over its default for the photo.
                let over = |defaults: &Controls| {
                    let mut values = Controls::new();
                    for control in definition.controls {
                        let value = set
                            .and_then(|set| set.get(control.id))
                            .or_else(|| defaults.get(control.id))
                            .cloned()
                            .unwrap_or_else(|| control.default());
                        values.set(control.id, value);
                    }
                    values
                };
                // A tool's code may panic, as its binding is guarded against. Should
                // its defaults panic, its controls show the definition's, live; the
                // render, which asks for them too, leaves the tool out and reports it
                // while the edit holds values of it.
                let defaults = catch_unwind(AssertUnwindSafe(|| tool.defaults(&self.image)))
                    .unwrap_or_else(|_| definition.defaults());
                let values = over(&defaults);
                // A control not ported can change nothing on any photo; the others, as
                // the tool says while the controls hold what they hold now, so a
                // control another's value disables follows it (decision 30).
                let ported = || definition.controls.iter().map(|control| !control.unported);
                let available = catch_unwind(AssertUnwindSafe(|| {
                    let available = definition.controls.iter().zip(ported()).map(
                        |(control, ported)| {
                            ported && tool.available(control.id, &values, &self.image)
                        },
                    );
                    available.collect::<Vec<bool>>()
                }));
                // Should it panic, which a change can reach, the photo's defaults stand,
                // as the render, which never asks, binds over them, and every control
                // ported shows live; a warning says so once for the photo.
                let available = available.unwrap_or_else(|panic| {
                    let id = definition.tool.id;
                    if self.available_failed.insert(id) {
                        let message = panic_message(panic.as_ref());
                        tracing::warn!(target: "pipe", "tool {id}'s controls all live: {message}");
                    }
                    ported().collect()
                });
                let controls: Vec<ControlState> = definition
                    .controls
                    .iter()
                    .zip(available)
                    .map(|(control, available)| {
                        let default = defaults
                            .get(control.id)
                            .cloned()
                            .unwrap_or_else(|| control.default());
                        let value = values
                            .get(control.id)
                            .cloned()
                            .unwrap_or_else(|| default.clone());
                        let options = self
                            .options
                            .get(&(definition.tool.id, control.id))
                            .cloned()
                            .unwrap_or_default();
                        // A choice whose photo lists only the option it holds can change
                        // nothing there (decision 30).
                        let alone = check::lists_only(control, &options, &value);
                        // A number's range for the values reported (decision 30).
                        let range = edit::range(*tool, control.id, &values).map(
                            |(range, failed)| {
                                let id = definition.tool.id;
                                if let Some(message) = failed
                                    && self.ranges_failed.insert(id)
                                {
                                    tracing::warn!(target: "pipe", "tool {id}'s ranges are its definition's: {message}");
                                }
                                range
                            },
                        );
                        let row = self
                            .rows
                            .get(&(definition.tool.id, control.id))
                            .copied()
                            .unwrap_or_default();
                        ControlState {
                            control: control.id,
                            value,
                            default,
                            mark: set.and_then(|set| set.mark(control.id)),
                            available: available && editable && !alone,
                            options,
                            range,
                            visible: row.visible,
                            label_value: row.label_value,
                        }
                    })
                    .collect();
                let enabled = self.edit.is_on(*tool);
                // The edit's own on state, apart from the history (decision 115).
                let off = !set.map_or_else(
                    || ToolValues::new().is_on(definition),
                    |set| set.is_on(definition),
                );
                // A control off its default, on or off; a switched tool on, and one on by
                // default turned off, at its defaults too (decision 115).
                let tool_edited = controls.iter().any(|c| c.value != c.default);
                let toggled = set.is_some_and(|set| set.enabled() || set.disabled());
                edited |= tool_edited || toggled;
                let presets = self.presets(*tool, &controls);
                let readouts = self.readouts(*tool, &values);
                let actions = self.actions(*tool, &values);
                let warnings = self.warnings(*tool, &values);
                let views = self.views(*tool, &controls, &values);
                let computed = definition.computed(&values);
                for (row, (value, shown)) in computed.iter().enumerate() {
                    if *shown {
                        shown_computed.push((at, row, **value));
                    }
                }
                ToolState {
                    tool: definition.tool.id,
                    always_on: definition.always_on,
                    enabled,
                    off,
                    edited: tool_edited,
                    hidden: self.hidden.contains(definition.tool.id),
                    controls,
                    presets,
                    views,
                    computed: computed
                        .iter()
                        .map(|(value, _)| ComputedState {
                            id: value.id,
                            value: None,
                        })
                        .collect(),
                    readouts,
                    actions,
                    warnings,
                }
            })
            .collect();
        let base = Base::new(operations, &self.image);
        let mut settings = Vec::new();
        for operation in operations {
            let manifest = operation.manifest();
            let (Some(defaults), true) = (base.params(manifest.id), manifest.default_enabled)
            else {
                continue;
            };
            let empty = ParamValues::new();
            let set = self.edit.params.get(manifest.id).unwrap_or(&empty);
            // Every value was checked when it was set or read.
            let Ok(resolved) = operation.schema().resolve_over(defaults, set) else {
                continue;
            };
            for param in operation.schema().params {
                if check::owner(tools, manifest.id, param.name).is_some() {
                    continue;
                }
                if let Some(value) = resolved.get(param.name) {
                    edited |= defaults.get(param.name) != Some(value);
                    settings.push(Setting::new(manifest.id, param.name, value));
                }
            }
        }
        // The edit's instances as the live frame shows them, every tool's that binds and
        // `Hide` does not hide, as the render plans them.
        let instances = edit::instances(&self.shown(), operations, tools, &self.image).instances;
        let extent = pipeline::extent(&instances, &self.image)
            .unwrap_or([self.image.width, self.image.height]);
        self.extent = extent;
        for (at, row, shown) in shown_computed {
            let value = computed(&instances, &self.image, self.sensor, &shown);
            tools_state[at].computed[row].value = value;
        }
        Values {
            tools: tools_state,
            settings,
            edited,
            through,
            extent,
            live: self.input.is_some(),
            styles: (self.history.styles().iter())
                .map(|style| StyleState {
                    name: style.name.clone(),
                    file: style.file.clone(),
                    tools: style.tools.iter().map(|tool| tool.tool.clone()).collect(),
                })
                .collect(),
        }
    }

    /// Each of the tool's preset rows while its controls hold `controls`: the option
    /// they match and the options the photo can have, an option that turns a picker on
    /// among them, none while it is open for viewing only. Should the tool's code panic,
    /// every row reads Custom, with no option to apply, and a warning says so once for the
    /// photo.
    fn presets(
        &mut self,
        tool: &dyn ProcessingTool,
        controls: &[ControlState],
    ) -> Vec<PresetState> {
        let rows = tool.definition().preset_rows;
        let editable = self.view_only.is_none();
        let mut values = Controls::new();
        for control in controls {
            values.set(control.control, control.value.clone());
        }
        let states = catch_unwind(AssertUnwindSafe(|| {
            rows.iter()
                .map(|row| PresetState {
                    preset: row.id,
                    matching: tool.matching(row.id, &values, &self.image),
                    available: row
                        .options
                        .iter()
                        .copied()
                        // An option that turns a picker on, wherever a picker can start.
                        .filter(|option| {
                            let picks = row.pickers.iter().any(|(id, _)| id == option);
                            let memory = self.memories.get(tool.definition().tool.id);
                            let recalls = || {
                                let memory = memory.cloned().unwrap_or_default();
                                (tool.recall(row.id, option, &memory, &self.image)).is_some()
                            };
                            editable
                                && (picks
                                    || tool.preset(row.id, option, &self.image).is_some()
                                    || recalls())
                        })
                        .collect(),
                })
                .collect()
        }));
        match states {
            Ok(states) => states,
            Err(panic) => {
                let id = tool.definition().tool.id;
                // The values are reported after every change: once is enough.
                if self.presets_failed.insert(id) {
                    let message = panic_message(panic.as_ref());
                    tracing::warn!(target: "pipe", "tool {id}'s presets read Custom: {message}");
                }
                rows.iter()
                    .map(|row| PresetState {
                        preset: row.id,
                        matching: None,
                        available: Vec::new(),
                    })
                    .collect()
            }
        }
    }

    /// Each readout of the tool's lines of pickers while its controls hold `values`, every
    /// control, the edit's over the defaults, on the photo's image context. Should the
    /// tool's code panic, each reads none, and a warning says so once for the photo.
    fn readouts(&mut self, tool: &dyn ProcessingTool, values: &Controls) -> Vec<ReadoutState> {
        let definition = tool.definition();
        let read = catch_unwind(AssertUnwindSafe(|| {
            (definition.readouts())
                .map(|readout| ReadoutState {
                    id: readout.id,
                    readout: tool.readout(readout.id, values, &self.image),
                })
                .collect()
        }));
        read.unwrap_or_else(|panic| {
            let id = definition.tool.id;
            // The values are reported after every change: once is enough.
            if self.readouts_failed.insert(id) {
                let message = panic_message(panic.as_ref());
                tracing::warn!(target: "pipe", "tool {id}'s readouts read none: {message}");
            }
            (definition.readouts())
                .map(|readout| ReadoutState {
                    id: readout.id,
                    readout: None,
                })
                .collect()
        })
    }

    /// Each action at the tool's rows' ends while its controls hold `values`, every
    /// control, the edit's over the defaults, on the photo's image context: available
    /// where the tool's `available` rule holds for its id, the photo takes edits and it is
    /// ported (decision 107). Should the tool's code panic, each ported one reads available
    /// while the photo takes edits, as a control's does, and a warning says so once for
    /// the photo.
    fn actions(&mut self, tool: &dyn ProcessingTool, values: &Controls) -> Vec<ActionState> {
        let definition = tool.definition();
        let editable = self.view_only.is_none();
        let ids = definition.action_ids();
        let ends = || (ids.iter()).map(|&(id, unported)| (id, editable && !unported));
        let answered = catch_unwind(AssertUnwindSafe(|| {
            ends()
                .map(|(id, can)| ActionState {
                    id,
                    available: can && tool.available(id, values, &self.image),
                })
                .collect()
        }));
        answered.unwrap_or_else(|panic| {
            let id = definition.tool.id;
            // The values are reported after every change: once is enough.
            if self.actions_failed.insert(id) {
                let message = panic_message(panic.as_ref());
                tracing::warn!(target: "pipe", "tool {id}'s actions all available: {message}");
            }
            ends()
                .map(|(id, available)| ActionState { id, available })
                .collect()
        })
    }

    /// Each warning at the tool's sliders' ends while its controls hold `values`, every
    /// control, the edit's over the defaults, on the photo's image context: on where the
    /// tool's `warning` check reports it (decision 107). Should the tool's code panic, each
    /// reads off, and a warning in the log says so once for the photo.
    fn warnings(&mut self, tool: &dyn ProcessingTool, values: &Controls) -> Vec<WarningState> {
        let definition = tool.definition();
        let ids = definition.warnings();
        let checked = catch_unwind(AssertUnwindSafe(|| {
            (ids.iter())
                .map(|&id| WarningState {
                    id,
                    on: tool.warning(id, values, &self.image),
                })
                .collect()
        }));
        checked.unwrap_or_else(|panic| {
            let id = definition.tool.id;
            // The values are reported after every change: once is enough.
            if self.warnings_failed.insert(id) {
                let message = panic_message(panic.as_ref());
                tracing::warn!(target: "pipe", "tool {id}'s warnings all off: {message}");
            }
            (ids.iter())
                .map(|&id| WarningState { id, on: false })
                .collect()
        })
    }

    /// Every coordinate of the tool's lossless views: the held coordinates through a
    /// gesture, else the tool's view of the values, each available while a control of
    /// `controls` it moves is and the tool's `available` holds for it on `values`. A view
    /// the tool fails to give, by a panic or with no coordinates, is left out, and a
    /// warning says so once for the photo.
    fn views(
        &mut self,
        tool: &dyn ProcessingTool,
        controls: &[ControlState],
        values: &Controls,
    ) -> Vec<CoordinateState> {
        let id = tool.definition().tool.id;
        let mut states = Vec::new();
        for view in tool.definition().views {
            let image = &self.image;
            let viewed = self
                .edit
                .coordinates(&self.held, tool, view, image)
                .and_then(|values| {
                    let defaults = edit::default_coordinates(tool, view, image)?;
                    Ok((values, defaults))
                });
            let (viewed, defaults) = match viewed {
                Ok(viewed) => viewed,
                Err(error) => {
                    // The values are reported after every change: once is enough.
                    if self.views_failed.insert(id) {
                        tracing::warn!(target: "pipe", "tool {id}'s views left out: {error}");
                    }
                    continue;
                }
            };
            let set = self.edit.tool(id);
            let marks: Vec<Option<Mark>> = view
                .controls
                .iter()
                .map(|control| set.and_then(|values| values.mark(control)))
                .collect();
            let first = marks.first().copied().flatten();
            let mark = first.filter(|_| marks.iter().all(|m| *m == first));
            let moves = controls
                .iter()
                .any(|shown| shown.available && view.controls.contains(&shown.control));
            let coordinates = view.coordinates.iter().zip(viewed).zip(defaults);
            for ((coordinate, value), default) in coordinates {
                // A tool's code may panic, as its binding is guarded against: the
                // coordinate then follows its controls.
                let own = catch_unwind(AssertUnwindSafe(|| {
                    tool.available(coordinate.id, values, image)
                }))
                .unwrap_or(true);
                states.push(CoordinateState {
                    view: view.id,
                    coordinate: coordinate.id,
                    value,
                    default,
                    mark,
                    available: moves && own,
                });
            }
        }
        states
    }
}

/// A session whose raws are synthetic, for the tests of its clients (the `testing`
/// feature), so a client's test runs a real session on the test's GPU with no raw on disk.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;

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
