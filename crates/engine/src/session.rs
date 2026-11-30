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
mod tests {
    mod batch;
    mod chunks;
    mod fields;
    mod history;
    mod import;
    mod metadata;
    mod protocol;
    mod selection;
    mod set_tool;
    mod styles;
    mod summary;
    mod view;

    use std::sync::mpsc::Receiver;

    use apertrust_operations::OPERATIONS;
    use apertrust_tools::testing::{self, Defaultless, Faulty, Pushing, Sample};
    use apertrust_tools::{
        ChoiceStyle, Control, ControlError, ControlKind, Coordinate, Owned, PresetRow,
        ProcessingDefinition, Reset, Row, Slider, Tab, ToolDefinition, ToolValues, View,
    };

    use super::*;
    use crate::compute::read_buffer;
    use crate::gpu::GpuOptions;
    use crate::jobs::testing::{Fault, Synthetic, Told};
    use crate::jobs::{Destination, Message, Offer, State, TaskError};
    use crate::pipeline::Instance;
    use crate::raw;
    use open::testing::loading;
    use open::{Metadata, Mosaic};

    fn gpu() -> GpuContext {
        pollster::block_on(GpuContext::new(&GpuOptions::default()))
            .expect("a GPU adapter, hardware or software")
    }

    /// The build the tests' sessions record in the edits they write.
    const BUILD: &str = "0.4.0+12~g1a2b3c4";

    #[test]
    fn a_live_frame_s_line_gives_its_times_and_its_submissions() {
        let timings = Timings {
            passes: vec![("demosaic", 30.0), ("colorequal", 48.3)],
            wall_ms: 80.0,
        };
        let submissions = Submissions {
            count: 2,
            waited: Duration::from_micros(4100),
        };
        let wall = Duration::from_micros(85_040);
        assert_eq!(
            frame_line(wall, &timings, submissions),
            "live frame in 85.0 ms, GPU: 78.3 ms, 2 submissions, gate wait: 4.1 ms"
        );
        // Without timestamp queries the GPU time is left out.
        let untimed = Timings {
            passes: vec![("demosaic", f64::NAN)],
            wall_ms: 80.0,
        };
        let one = Submissions {
            count: 1,
            waited: Duration::ZERO,
        };
        assert_eq!(
            frame_line(wall, &untimed, one),
            "live frame in 85.0 ms, 1 submission, gate wait: 0.0 ms"
        );
    }

    /// `testing::image`'s photo, whatever the path; one called `bias.ARW` records an
    /// exposure bias of −0.7 EV, one called `held.ARW` a bias of −⅔ EV and 1 EV held back
    /// by a highlight-preserving mode, one called `xtrans.ARW` has an X-Trans filter, one
    /// called `wide.ARW` is 1100 photosites wide, its image 1088 × 62, and one called
    /// `wide-xtrans.ARW` is both.
    fn synthetic(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
        let mut image = testing::image();
        let x_trans = path.ends_with("xtrans.ARW") || path.ends_with("wide-xtrans.ARW");
        if let (true, Some(camera)) = (x_trans, &mut image.camera) {
            #[rustfmt::skip]
            let values = vec![
                1, 1, 0, 1, 1, 2,
                1, 1, 2, 1, 1, 0,
                2, 0, 1, 0, 2, 1,
                1, 1, 2, 1, 1, 0,
                1, 1, 0, 1, 1, 2,
                0, 2, 1, 2, 0, 1,
            ];
            camera.cfa = Some(apertrust_plugin::Pattern {
                width: 6,
                height: 6,
                values,
            });
        }
        if path.ends_with("wide.ARW")
            || path.ends_with("wide-xtrans.ARW")
            || path.ends_with("thumbnail-large.ARW")
        {
            let [width, height] = if path.ends_with("thumbnail-large.ARW") {
                [3104, 2064]
            } else {
                [1100, 72]
            };
            let mut camera = image.camera.expect("a raw's");
            camera.width = width;
            camera.height = height;
            camera.crop = [2, 2, width - 4, height - 4];
            camera.declared = [6, 4, width - 12, height - 10];
            let image = ImageContext {
                camera: Some(camera),
                ..ImageContext::full(width - 12, height - 10)
            };
            let mosaic = vec![2000; (width * height) as usize];
            return Ok(open::testing::photo(image, [width, height], mosaic));
        }
        if let (true, Some(camera)) = (path.ends_with("bias.ARW"), &mut image.camera) {
            camera.exposure_bias = -0.7;
        }
        if let (true, Some(camera)) = (path.ends_with("held.ARW"), &mut image.camera) {
            camera.exposure_bias = -2.0 / 3.0;
            camera.highlight_preservation = 1.0;
        }
        // A photo taken upright, its EXIF orientation rotate 270° clockwise, darktable's
        // rotate 90° anticlockwise.
        if let (true, Some(camera)) = (path.ends_with("portrait.ARW"), &mut image.camera) {
            camera.orientation = 6;
        }
        Ok(open::testing::photo(image, [96, 72], testing::mosaic()))
    }

    /// A session opening the synthetic photos `develop` gives.
    fn start_with(
        gpu: &GpuContext,
        tools: &'static [&'static dyn ProcessingTool],
        develop: open::testing::Develop,
    ) -> (Session, Receiver<()>) {
        spawned(gpu, tools, None, loading(develop))
    }

    /// A session opening the raws `load` gives, keeping `cache`.
    fn spawned(
        gpu: &GpuContext,
        tools: &'static [&'static dyn ProcessingTool],
        cache: Option<CacheOptions>,
        load: Load,
    ) -> (Session, Receiver<()>) {
        let (woken, wakes) = mpsc::channel();
        let wake = move || {
            let _ = woken.send(());
        };
        let session = Session::spawn(
            gpu.clone(),
            OPERATIONS,
            tools,
            BUILD,
            ViewOptions::default(),
            cache,
            Arc::new(wake),
            load,
        );
        (session, wakes)
    }

    /// A session opening the raws on disk.
    fn start(
        gpu: &GpuContext,
        tools: &'static [&'static dyn ProcessingTool],
    ) -> (Session, Receiver<()>) {
        spawned(gpu, tools, None, open::files())
    }

    /// Whether `event` is the values of a photo gone live.
    fn live(event: &Event) -> bool {
        matches!(event, Event::Values(values) if values.live)
    }

    /// Opens `path` and waits until it is live, its events returned.
    fn open_live(session: &Session, wakes: &Receiver<()>, path: &Path) -> Vec<Event> {
        session.send(Command::Open(path.to_owned()));
        until(session, wakes, live)
    }

    /// The events up to the first that `last` accepts, waiting at most [`TEST_WAIT`] for
    /// each wake.
    fn until(session: &Session, wakes: &Receiver<()>, last: impl Fn(&Event) -> bool) -> Vec<Event> {
        let mut events = Vec::new();
        loop {
            wakes
                .recv_timeout(TEST_WAIT)
                .expect("the session answers in time");
            events.extend(session.events());
            if events.iter().any(&last) {
                return events;
            }
        }
    }

    /// The synthetic photo with the shooting data a decode gives it.
    fn synthetic_shot(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
        let (mut metadata, mosaic) = synthetic(path)?;
        let exif = apertrust_raw::Exif {
            exposure_time: Some(1.0 / 250.0),
            aperture: Some(5.6),
            focal_length: Some(35.0),
            software: Some("Ver.1.00".to_owned()),
            ..Default::default()
        };
        metadata.shot = metadata.shot.with_exif(&exif);
        metadata.exif = Box::new(exif);
        Ok((metadata, mosaic))
    }

    /// A client shows the exposure time, the f-number and the focal length in the photo's
    /// caption, and has them from the photo the session reports, not from the file. So does the
    /// Metadata tool, with the rest of the EXIF, the format, the size on disk and the readout
    /// (decision 110).
    #[test]
    fn an_opened_photo_carries_the_shooting_data_its_decode_read() {
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[], synthetic_shot);
        session.send(Command::Open(PathBuf::from("photo.ARW")));
        let events = until(&session, &wakes, |e| matches!(e, Event::Opened(_)));
        let Some(Event::Opened(photo)) = events.iter().find(|e| matches!(e, Event::Opened(_)))
        else {
            panic!("{events:?}");
        };
        assert_eq!(
            (photo.exposure_time, photo.aperture, photo.focal_length),
            (Some(1.0 / 250.0), Some(5.6), Some(35.0))
        );
        assert_eq!(photo.exif.software.as_deref(), Some("Ver.1.00"));
        assert_eq!(photo.exif.exposure_time, photo.exposure_time);
        let sizes = (photo.format.as_str(), photo.file_size, photo.sensor);
        assert_eq!(sizes, ("ARW", 96 * 72 * 2, [96, 72]));
        // A photo whose EXIF could not be read carries none.
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        session.send(Command::Open(PathBuf::from("photo.ARW")));
        let events = until(&session, &wakes, |e| matches!(e, Event::Opened(_)));
        let Some(Event::Opened(photo)) = events.iter().find(|e| matches!(e, Event::Opened(_)))
        else {
            panic!("{events:?}");
        };
        assert_eq!(
            (photo.exposure_time, photo.aperture, photo.focal_length),
            (None, None, None)
        );
    }

    /// File › Close while the photo decodes, through a real session: nothing of that open
    /// goes live, no live values and no frame; the next photo opened is the one that does.
    /// An open's job has no progress, so a client hears nothing of it; its cancel is held
    /// by the test after this one.
    #[test]
    fn close_while_decoding_lets_nothing_of_the_open_go_live() {
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldDecode(hold));
        session.send(Command::Resize {
            width: 40,
            height: 40,
        });
        session.send(Command::Open(PathBuf::from("photo.ARW")));
        begun.recv_timeout(TEST_WAIT).expect("the decode begins");
        session.send(Command::Close);
        permit.send(()).unwrap();
        // The next photo, upright where the first lies on its side, goes live; every frame
        // until then is its.
        let next = session.send(Command::Open(PathBuf::from("portrait.ARW")));
        let events = until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
        let opened = |e: &Event| matches!(e, Event::Opened(photo) if photo.open == next);
        let at = events
            .iter()
            .position(opened)
            .expect("the next photo opens");
        assert!(!events[..at].iter().any(live), "{events:?}");
        assert!(
            !events[..at].iter().any(|e| matches!(e, Event::Frame(_))),
            "{events:?}"
        );
        assert_eq!(events.iter().filter(|e| live(e)).count(), 1, "{events:?}");
        for event in &events {
            if let Event::Frame(frame) = event {
                assert!(frame.height > frame.width, "{frame:?}");
            }
        }
    }

    /// File › Close while the photo decodes: its open's job is cancelled at once, and ends
    /// once its decode does, its mosaic never uploaded, nothing of it going live.
    #[test]
    fn close_while_decoding_cancels_the_open_s_job() {
        let path = scratch("close-decoding");
        let mut driven = Driven::new(&[&Sample]);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([
            Command::HoldDecode(hold),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        let one = driven.engine.applied + 1;
        driven.run([Command::Open(path.clone())]);
        let mut events = driven.pump(|engine, _| engine.decoding == [one]);
        begun.recv_timeout(TEST_WAIT).expect("the decode begins");
        let job = driven.engine.opening.as_ref().expect("opening").job;
        events.extend(driven.run([Command::Close]));
        assert_eq!(
            driven.engine.jobs.control.state(job),
            Some(State::Cancelled)
        );
        permit.send(()).unwrap();
        let gone = |engine: &Engine, _: &[Event]| engine.jobs.control.state(job).is_none();
        events.extend(driven.pump_until(gone, || Duration::from_millis(50)));
        assert!(driven.engine.uploaded.is_empty());
        assert!(!events.iter().any(live), "{events:?}");
        assert!(
            !events.iter().any(|e| matches!(e, Event::Frame(_))),
            "{events:?}"
        );
        remove(&path);
    }

    /// The real decode reads them from the file's EXIF.
    #[test]
    #[ignore = "needs the raw.pixls.us corpus: tools/fetch-raw-corpus.sh"]
    fn a_decoded_raw_carries_its_exif_shooting_data() {
        let file = open::files()(&corpus_raw()).expect("the raw opens");
        let shot = file.metadata().expect("its metadata reads").shot;
        assert!(shot.exposure_time.is_some_and(|t| t > 0.0), "{shot:?}");
        assert!(shot.aperture.is_some_and(|f| f > 0.0), "{shot:?}");
        assert!(shot.focal_length.is_some_and(|f| f > 0.0), "{shot:?}");
    }

    #[test]
    fn a_frame_has_the_size_its_photo_gives_for_the_bounds_it_was_rendered_for() {
        let gpu = gpu();
        // A photo the right way up, then one its orientation turns upright.
        for (file, extent, small, large) in [
            ("photo.ARW", [84, 62], (40, 30), (84, 62)),
            ("portrait.ARW", [62, 84], (30, 40), (62, 84)),
        ] {
            let (session, wakes) = start_with(&gpu, &[], synthetic);
            session.send(Command::Open(PathBuf::from(file)));
            let mut values = None;
            // Smaller than the photo, then larger.
            for bounds in [(40, 40), (300, 200)] {
                let sent = session.send(Command::Resize {
                    width: bounds.0,
                    height: bounds.1,
                });
                let events = until(
                    &session,
                    &wakes,
                    |e| matches!(e, Event::Frame(frame) if frame.through >= sent),
                );
                values = events
                    .iter()
                    .rev()
                    .find_map(|e| match e {
                        Event::Values(values) => Some(values.clone()),
                        _ => None,
                    })
                    .or(values);
                let values = values.as_ref().expect("the photo's values");
                let frame = events
                    .iter()
                    .rev()
                    .find_map(|e| match e {
                        Event::Frame(frame) => Some(frame),
                        _ => None,
                    })
                    .expect("a frame");
                assert_eq!((frame.width, frame.height), values.viewport_size(bounds));
            }
            let values = values.expect("the photo's values");
            assert_eq!(values.extent, extent, "{file}");
            assert_eq!(values.viewport_size((40, 40)), small, "{file}");
            assert_eq!(values.viewport_size((300, 200)), large, "{file}");
        }
    }

    /// A photo whose EXIF orientation turns it shows upright: at full size, its frame is
    /// the frame of the same photo the right way up, turned 90° anticlockwise, pixel
    /// for pixel, as darktable's flip turns its buffer.
    #[test]
    fn a_portrait_photo_shows_upright() {
        let gpu = gpu();
        let frame_of = |file: &str| {
            let (session, wakes) = start_with(&gpu, &[], synthetic);
            session.send(Command::Open(PathBuf::from(file)));
            let sent = session.send(Command::Resize {
                width: 300,
                height: 300,
            });
            let events = until(
                &session,
                &wakes,
                |e| matches!(e, Event::Frame(frame) if frame.through >= sent),
            );
            let frame = events
                .iter()
                .rev()
                .find_map(|e| match e {
                    Event::Frame(frame) => Some(frame),
                    _ => None,
                })
                .expect("a frame");
            let bytes = read_buffer(&gpu, &frame.buffer, frame.buffer.size()).expect("it reads");
            let pixels: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&bytes);
            ((frame.width, frame.height), pixels)
        };
        let ((width, height), level) = frame_of("photo.ARW");
        let (turned_size, turned) = frame_of("portrait.ARW");
        assert_eq!((width, height), (84, 62));
        assert_eq!(turned_size, (height, width));
        let pixel = |frame: &[[f32; 4]], width: u32, x: u32, y: u32| {
            frame[(y * width + x) as usize].map(f32::to_bits)
        };
        // Anticlockwise: input pixel (x, y) lands at (y, width - 1 - x).
        for y in 0..height {
            for x in 0..width {
                assert_eq!(
                    pixel(&turned, height, y, width - 1 - x),
                    pixel(&level, width, x, y),
                    "pixel ({x}, {y})"
                );
            }
        }
    }

    /// A window's toolkit holds the submit gate in its callbacks, inside which the app
    /// drops its session, while the engine may be blocked on the gate in a submission.
    #[test]
    fn a_session_ends_while_the_thread_dropping_it_holds_the_submit_gate() {
        let gpu = gpu();
        let (session, _wakes) = start_with(&gpu, &[], synthetic);
        let (ended, done) = mpsc::channel();
        let gate = gpu.gate.clone();
        std::thread::spawn(move || {
            let _held = gate.hold();
            session.send(Command::Resize {
                width: 64,
                height: 48,
            });
            session.send(Command::Open(PathBuf::from("photo.ARW")));
            // Long enough for the engine to reach a submission and wait at the gate.
            std::thread::sleep(Duration::from_millis(500));
            drop(session);
            let _ = ended.send(());
        });
        done.recv_timeout(TEST_WAIT)
            .expect("the session ends with the gate held by the thread dropping it");
    }

    /// While a window resizes, its toolkit holds the submit gate in callback after
    /// callback with no pause between them. Each of a frame's turns at the gate, one a
    /// chunk (decision 112), waits for the callback under way and gets in before the next,
    /// so the frame comes, in as many holds as it has turns. A frame whose passes the
    /// last frame timed within the bound is one turn. The test's thread is the toolkit,
    /// holding the gate from one change to the next (order, not time).
    #[test]
    fn a_frame_waits_for_one_hold_of_the_submit_gate_at_most_while_it_is_held_again_and_again() {
        let gpu = gpu();
        let path = scratch("gate");
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 64,
            height: 48,
        });
        // The first frame opens the photo and compiles the kernels, the gate free.
        open_live(&session, &wakes, &path);
        let frame = |sent: u64| move |e: &Event| matches!(e, Event::Frame(f) if f.through >= sent);
        let the_frame = |events: &[Event], sent: u64| {
            (events.iter()).find_map(|event| match event {
                Event::Frame(f) if f.through >= sent => Some(f.timings.clone()),
                _ => None,
            })
        };
        let sent = session.send(set("brightness", ControlValue::Number(0.5), false));
        let mut last = the_frame(&until(&session, &wakes, frame(sent)), sent).expect("a frame");
        let timestamps = (gpu.device.features()).contains(wgpu::Features::TIMESTAMP_QUERY);
        let mut held = gpu.gate.hold();
        for value in [-0.5, 1.0, -1.0, 0.25, -0.25, 0.75, -0.75] {
            let sent = session.send(set("brightness", ControlValue::Number(value), false));
            let mut events = Vec::new();
            let mut turns = 0;
            let timings = loop {
                // The callback under way, and the frame's next turn waiting at the gate;
                // or, its last turn taken, the frame.
                let deadline = Instant::now() + TEST_WAIT;
                events.extend(session.events());
                while gpu.gate.asked() < 2 && the_frame(&events, sent).is_none() {
                    assert!(Instant::now() < deadline, "neither a turn nor the frame");
                    std::thread::sleep(Duration::from_micros(100));
                    events.extend(session.events());
                }
                // A turn asked after the frame went out, a job's, finds it here.
                events.extend(session.events());
                if let Some(timings) = the_frame(&events, sent) {
                    break timings;
                }
                assert_eq!(gpu.gate.asked(), 2, "turns asked at the gate");
                // The next callback asks at once, after the frame's turn: a gate that let
                // the toolkit in first would hold the frame back for ever.
                drop(held);
                held = gpu.gate.hold();
                turns += 1;
            };
            // A turn a chunk, each chunk a pass at least; one where the last frame timed
            // every pass and they fit the bound.
            let within = (last.passes.iter()).all(|(_, ms)| ms.is_finite())
                && last.passes.iter().map(|(_, ms)| ms).sum::<f64>() <= pipeline::CHUNK_BOUND;
            let case = format!("timestamp queries: {timestamps}, last frame: {last:?}");
            assert!(
                (1..=timings.passes.len()).contains(&turns),
                "{turns} turns, {case}"
            );
            if within {
                assert_eq!(turns, 1, "{case}");
            }
            last = timings;
        }
        drop(held);
        drop(session);
        remove(&path);
    }

    #[test]
    fn a_session_without_a_photo_renders_nothing_and_reports_what_fails() {
        let gpu = gpu();
        let (session, wakes) = start(&gpu, &[&Sample]);
        session.send(Command::Resize {
            width: 640,
            height: 480,
        });
        session.send(Command::SetControl {
            tool: "sample".to_owned(),
            control: "brightness".to_owned(),
            value: ControlValue::Number(1.0),
            done: true,
        });
        let sent = session.send(Command::Open(PathBuf::from("no such raw.CR2")));
        let mut events = until(&session, &wakes, |e| matches!(e, Event::Failed(_)));
        // The photo asked for is the active one, selected, until its open fails.
        events.retain(|e| !matches!(e, Event::Selection(_)));
        assert!(
            matches!(&events[..], [Event::Failed(SessionError::Open { open, error })]
                if *open == sent && matches!(**error, SessionError::Decode(_))),
            "{events:?}"
        );
    }

    #[test]
    fn each_photo_opened_carries_the_number_its_open_was_sent_with() {
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let opened = |open: u64| move |e: &Event| matches!(e, Event::Opened(p) if p.open == open);
        // Each opened in turn: a second sent at once would cancel the first (decision 77).
        let first = session.send(Command::Open(PathBuf::from("first.ARW")));
        let mut events = until(&session, &wakes, opened(first));
        let second = session.send(Command::Open(PathBuf::from("second.ARW")));
        events.extend(until(&session, &wakes, opened(second)));
        let opened: Vec<(u64, &Path)> = events
            .iter()
            .filter_map(|e| match e {
                Event::Opened(photo) => Some((photo.open, photo.path.as_path())),
                _ => None,
            })
            .collect();
        let expected = [(first, "first.ARW"), (second, "second.ARW")];
        assert_eq!(opened, expected.map(|(n, p)| (n, Path::new(p))));
    }

    /// A command the session refuses at once, with no photo open, naming `field`: a
    /// field set on a photo not open, refused before any batch.
    fn unknown_field(field: String) -> Command {
        Command::SetMetadata {
            photos: vec![PathBuf::from("/nowhere/photo.ARW")],
            fields: vec![(field, None)],
            values: Vec::new(),
        }
    }

    /// The fields the refusals among `events` name, by the number the engine counted.
    fn refused_fields(events: &[Event]) -> Vec<(u64, String)> {
        (events.iter())
            .filter_map(|e| match e {
                Event::Failed(SessionError::Refused { command, error }) => match &**error {
                    SessionError::UnknownField { field } => Some((*command, field.clone())),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// A sender and its clones number on the session's counter with `Session::send`, and
    /// the engine thread takes the commands in the order of their numbers, whichever handle
    /// sent them and from whichever thread.
    #[test]
    fn senders_number_on_the_session_s_counter_in_the_engine_s_order() {
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let sender = session.sender();
        let clone = sender.clone();
        let mut sent = vec![
            (
                session.send(unknown_field("session 1".to_owned())),
                "session 1".to_owned(),
            ),
            (
                sender.send(unknown_field("sender 1".to_owned())),
                "sender 1".to_owned(),
            ),
            (
                clone.send(unknown_field("clone 1".to_owned())),
                "clone 1".to_owned(),
            ),
            (
                session.send(unknown_field("session 2".to_owned())),
                "session 2".to_owned(),
            ),
        ];
        assert_eq!(
            sent.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        // Two threads at once, each its own clone, with the session's handle between them.
        let threads = std::thread::scope(|scope| {
            let threads = [sender.clone(), clone.clone()].map(|sender| {
                scope.spawn(move || {
                    let name = format!("{:?}", std::thread::current().id());
                    (0..200)
                        .map(|i| {
                            let field = format!("{name} {i}");
                            (sender.send(unknown_field(field.clone())), field)
                        })
                        .collect::<Vec<_>>()
                })
            });
            for i in 0..200 {
                let field = format!("between {i}");
                sent.push((session.send(unknown_field(field.clone())), field));
            }
            threads.map(|thread| thread.join().expect("the sending thread ends"))
        });
        sent.extend(threads.into_iter().flatten());
        sent.sort();
        let numbers: Vec<u64> = sent.iter().map(|(n, _)| *n).collect();
        assert_eq!(numbers, (1..=604).collect::<Vec<_>>(), "no gap, no repeat");
        let events = until(&session, &wakes, |e| {
            matches!(e, Event::Failed(SessionError::Refused { command: 604, .. }))
        });
        assert_eq!(refused_fields(&events), sent);
    }

    /// A sender outlives the session's handle: its commands go nowhere, still numbered.
    #[test]
    fn a_sender_after_the_session_has_dropped_sends_nowhere() {
        let gpu = gpu();
        let (session, _wakes) = start_with(&gpu, &[], synthetic);
        let sender = session.sender();
        assert_eq!(session.send(unknown_field("before".to_owned())), 1);
        drop(session);
        assert_eq!(sender.send(unknown_field("after".to_owned())), 2);
        assert_eq!(sender.clone().send(unknown_field("again".to_owned())), 3);
    }

    /// What an open's events say, in order, its picture left out: `Opened`, the values
    /// not live and live, the frame and a failure.
    fn stages(events: &[Event]) -> Vec<&'static str> {
        let stage = |event: &Event| match event {
            Event::Opened(_) => Some("opened"),
            Event::Values(values) if values.live => Some("live"),
            Event::Values(_) => Some("values"),
            Event::Frame(_) => Some("frame"),
            Event::Failed(SessionError::Open { .. }) => Some("failed"),
            _ => None,
        };
        events.iter().filter_map(stage).collect()
    }

    /// The open's pictures among `events`.
    fn pictures(events: &[Event]) -> Vec<&OpenPreview> {
        (events.iter())
            .filter_map(|event| match event {
                Event::OpenPreview(preview) => Some(preview),
                _ => None,
            })
            .collect()
    }

    /// A photo opens in stages (decision 77): the engine thread sends `Opened`, the values
    /// not yet live, then, in the batch of the first frame, the values live and the frame;
    /// the job sends the picture, none for a raw that holds none; each names the open.
    #[test]
    fn an_open_s_events_come_in_order_named_by_its_number() {
        let gpu = gpu();
        let path = scratch("stages");
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 40,
            height: 40,
        });
        let sent = session.send(Command::Open(path.clone()));
        let mut events = until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
        if pictures(&events).is_empty() {
            events.extend(until(&session, &wakes, |e| {
                matches!(e, Event::OpenPreview(_))
            }));
        }
        assert_eq!(stages(&events), ["opened", "values", "live", "frame"]);
        assert!(
            (events.iter()).any(|e| matches!(e, Event::Opened(p) if p.open == sent)),
            "{events:?}"
        );
        assert_eq!(
            pictures(&events),
            [&OpenPreview {
                open: sent,
                picture: None,
                source: PreviewSource::Embedded,
            }]
        );
        // The first frame's latency counts from the `Open`.
        let Some(Event::Frame(frame)) = events.iter().find(|e| matches!(e, Event::Frame(_))) else {
            unreachable!()
        };
        assert!(frame.through >= sent && frame.latency_ms > 0.0);
        drop(session);
        remove(&path);
    }

    /// A rating batch naming the active photo and another, queued as the handle drops
    /// while the photo opens, is refused whole as a turn refuses it (`NotLive`); one naming
    /// the active photo alone is set.
    #[test]
    fn a_rating_batch_at_the_drop_is_refused_while_the_photo_opens() {
        let path = scratch("drop-not-live");
        let other = scratch("drop-not-live-other");
        let mut driven = Driven::new(&[&Sample]);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([Command::HoldDecode(hold)]);
        driven.run([
            Command::Open(path.clone()),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Values(_))));
        begun.recv_timeout(TEST_WAIT).expect("the decode begins");
        let rating = |driven: &Driven| driven.engine.open.as_ref().unwrap().rating().stars;
        let now = Instant::now();
        let batch = Command::Rate {
            photos: vec![path.clone(), other.clone()],
            change: RatingChange::Stars(4),
        };
        driven.engine.apply_edits(vec![(now, batch)]);
        assert_eq!(rating(&driven), 0);
        let alone = Command::Rate {
            photos: vec![path.clone()],
            change: RatingChange::Stars(2),
        };
        driven.engine.apply_edits(vec![(now, alone)]);
        assert_eq!(rating(&driven), 2);
        drop(permit);
        remove(&path);
        remove(&other);
    }

    /// Every command on the edit, from the `Open` until the photo is live, is refused as
    /// `NotLive`, changing and writing nothing; once live, it is taken (decision 77).
    #[test]
    fn a_command_on_the_edit_before_the_photo_is_live_is_refused_and_writes_nothing() {
        let path = scratch("not-live");
        let mut driven = Driven::new(&[&Sample]);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([Command::HoldDecode(hold)]);
        driven.run([
            Command::Open(path.clone()),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        // Before the photo's metadata arrives.
        let early = driven.engine.applied + 1;
        let mut events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
        // Its values, not live, then its decode held.
        events
            .extend(driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Values(_)))));
        begun.recv_timeout(TEST_WAIT).expect("the decode begins");
        let late = driven.engine.applied + 1;
        events.extend(driven.run([
            set("brightness", ControlValue::Number(0.5), true),
            Command::Reset,
            Command::RetrySave,
            Command::ApplyStyle {
                name: "Warm film".to_owned(),
                file: "Warm film.apstyle".to_owned(),
                mode: StyleMode::Append,
                tools: Vec::new(),
                photos: Vec::new(),
            },
            Command::ClearStyle {
                name: "Warm film".to_owned(),
                file: "Warm film.apstyle".to_owned(),
            },
        ]));
        let refused: Vec<u64> = events
            .iter()
            .filter_map(|e| match e {
                Event::Failed(SessionError::Refused { command, error })
                    if matches!(**error, SessionError::NotLive) =>
                {
                    Some(*command)
                }
                _ => None,
            })
            .collect();
        let late: Vec<u64> = (late..late + 5).collect();
        assert_eq!(refused, [&[early][..], &late].concat(), "{events:?}");
        let reported = values(&events);
        assert!(!reported.live);
        assert_eq!(
            control(reported, "sample", "brightness").value,
            ControlValue::Number(0.0)
        );
        assert!(driven.writes().is_empty());
        assert!(!sidecar::path_for(&path).exists());
        // Live: taken.
        permit.send(()).unwrap();
        let events = driven.settle();
        assert_eq!(stages(&events), ["live", "frame"]);
        let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(
            control(values(&events), "sample", "brightness").value,
            ControlValue::Number(0.5)
        );
        assert_eq!(
            written(&driven.writes()),
            [(sidecar::path_for(&path).as_path(), true)]
        );
        remove(&path);
    }

    /// Switching quickly (decision 77): a newer open cancels the older, whose decode, under
    /// way, runs to its end alone, the newer's waiting for the slot, and whose mosaic is
    /// never uploaded; only the newer goes live.
    #[test]
    fn a_newer_open_cancels_the_older_whose_decode_runs_alone_and_is_never_uploaded() {
        let first = scratch("switch-first");
        let second = scratch("switch-second");
        let mut driven = Driven::new(&[&Sample]);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([
            Command::HoldDecode(hold),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        let one = driven.engine.applied + 1;
        driven.run([Command::Open(first.clone())]);
        // The first's decode under way and held, the slot its.
        let mut events = driven.pump(|engine, _| engine.decoding == [one]);
        begun
            .recv_timeout(TEST_WAIT)
            .expect("the first's decode begins");
        let two = driven.engine.applied + 1;
        events.extend(driven.run([Command::Open(second.clone())]));
        let opened = |open: u64| move |e: &Event| matches!(e, Event::Opened(p) if p.open == open);
        events.extend(driven.pump(|_, events| events.iter().any(opened(two))));
        // The second's decode waits for the first's.
        events.extend(driven.pump_for(Duration::from_millis(200)));
        assert_eq!(driven.engine.decoding, [one]);
        permit.send(()).unwrap();
        events.extend(driven.settle());
        assert_eq!(driven.engine.decoding, [one, two]);
        assert_eq!(driven.engine.uploaded, [two]);
        assert_eq!(
            stages(&events),
            ["opened", "values", "opened", "values", "live", "frame"]
        );
        let second_opened = events.iter().position(opened(two)).unwrap();
        let first_live = events.iter().position(live).unwrap();
        assert!(second_opened < first_live, "{events:?}");
        remove(&first);
        remove(&second);
    }

    /// Three photos switched quickly: the second, cancelled while it waits for the slot,
    /// decodes nothing, even handed the slot as its cancel comes; the first's decode, under
    /// way, ends, and the third's follows (decision 77).
    #[test]
    fn a_cancelled_open_waiting_for_the_decode_slot_decodes_nothing() {
        let paths = ["switch-a", "switch-b", "switch-c"].map(scratch);
        let mut driven = Driven::new(&[&Sample]);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([
            Command::HoldDecode(hold),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        let a = driven.engine.applied + 1;
        driven.run([Command::Open(paths[0].clone())]);
        driven.pump(|engine, _| engine.decoding == [a]);
        begun.recv_timeout(TEST_WAIT).expect("A's decode begins");
        let b = driven.engine.applied + 1;
        driven.run([Command::Open(paths[1].clone())]);
        let opened = |open: u64| move |e: &Event| matches!(e, Event::Opened(p) if p.open == open);
        driven.pump(|_, events| events.iter().any(opened(b)));
        // B waits for the slot; C cancels it, and A's decode ends as it does.
        driven.pump_for(Duration::from_millis(100));
        let c = driven.engine.applied + 1;
        driven.run([Command::Open(paths[2].clone())]);
        permit.send(()).unwrap();
        driven.settle();
        assert_eq!(driven.engine.decoding, [a, c]);
        assert_eq!(driven.engine.uploaded, [c]);
        for path in &paths {
            remove(path);
        }
    }

    /// Reopening the photo that is opening cancels the first open and opens it again,
    /// never taken for the first by the stack's deduplication (decision 77).
    #[test]
    fn reopening_a_photo_while_it_opens_opens_it_again() {
        let path = scratch("reopen");
        let mut driven = Driven::new(&[&Sample]);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([
            Command::HoldDecode(hold),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        let first = driven.engine.applied + 1;
        driven.run([Command::Open(path.clone())]);
        driven.pump(|engine, _| engine.decoding == [first]);
        begun
            .recv_timeout(TEST_WAIT)
            .expect("the first decode begins");
        let second = driven.engine.applied + 1;
        driven.run([Command::Open(path.clone())]);
        permit.send(()).unwrap();
        let events = driven.settle();
        assert_eq!(driven.engine.decoding, [first, second]);
        assert_eq!(driven.engine.uploaded, [second]);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Opened(p) if p.open == second))
        );
        assert_eq!(stages(&events)[2..], ["live", "frame"]);
        remove(&path);
    }

    /// An open job that ends before its decode, as one panicking would, fails its open,
    /// and what it handed over after is dropped (decision 77).
    #[test]
    fn an_open_job_that_ends_early_fails_its_open() {
        let path = scratch("ends-early");
        let mut driven = Driven::new(&[&Sample]);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([Command::HoldDecode(hold)]);
        let open = driven.engine.applied + 1;
        driven.run([Command::Open(path.clone())]);
        driven.pump(|engine, _| engine.decoding == [open]);
        begun.recv_timeout(TEST_WAIT).expect("the decode begins");
        let events = driven.engine.stage(Stage::Gone { open, began: true });
        assert!(
            matches!(&events[..], [Event::Failed(SessionError::Open { open: failed, error })]
                if *failed == open && matches!(**error, SessionError::Panicked(_))),
            "{events:?}"
        );
        assert!(driven.engine.opening.is_none() && driven.engine.open.is_none());
        // The job's decode, ending after, changes nothing.
        permit.send(()).unwrap();
        assert!(driven.pump_for(Duration::from_millis(200)).is_empty());
        assert!(driven.engine.uploaded.is_empty());
        remove(&path);
    }

    /// An open job dropped from the stack, past 30 jobs added after it while every worker
    /// is busy, is added again, and the photo still goes live (decision 77).
    #[test]
    fn an_open_job_dropped_from_the_stack_is_added_again() {
        let gpu = gpu();
        let path = scratch("dropped-open");
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 40,
            height: 40,
        });
        // Every worker held.
        let (told, _heard) = Heard::start();
        let mut gos = Vec::new();
        for _ in 0..apertrust_base::jobs::workers(64) {
            let label: &'static str = Box::leak(format!("busy {}", gos.len()).into_boxed_str());
            let (job, go) = Synthetic::new(label, Queue::UserBackground, 1, &told).held();
            session.send(Command::Synthetic(job));
            gos.push(go);
        }
        std::thread::sleep(Duration::from_millis(300));
        session.send(Command::Open(path.clone()));
        for n in 0..31 {
            let label: &'static str = Box::leak(format!("stacked {n}").into_boxed_str());
            let job = Synthetic::new(label, Queue::SystemForeground, 1, &told);
            session.send(Command::Synthetic(job));
        }
        std::thread::sleep(Duration::from_millis(100));
        drop(gos);
        until(&session, &wakes, live);
        drop(session);
        remove(&path);
    }

    /// A photo still opening is no live photo for an export, which reads its file
    /// (decision 77).
    #[test]
    fn a_photo_still_opening_is_exported_from_its_file() {
        let path = scratch("export-opening");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        assert!(
            driven
                .engine
                .live_among(std::slice::from_ref(&path))
                .is_some()
        );
        let (hold, begun, permit) = export_job::testing::Hold::new();
        driven.run([Command::HoldDecode(hold), Command::Open(path.clone())]);
        begun.recv_timeout(TEST_WAIT).expect("the decode begins");
        driven.pump(|engine, _| engine.open.is_some());
        assert!(
            driven
                .engine
                .live_among(std::slice::from_ref(&path))
                .is_none()
        );
        permit.send(()).unwrap();
        driven.settle();
        assert!(
            driven
                .engine
                .live_among(std::slice::from_ref(&path))
                .is_some()
        );
        remove(&path);
    }

    /// Kernels are kept across photos (decisions 37 and 77): a Bayer photo, an X-Trans
    /// one, which adds its demosaic's, then a Bayer one again, compiling nothing.
    #[test]
    fn kernels_are_kept_across_photos() {
        let mut driven = Driven::new(&[&Sample]);
        let mut counts = Vec::new();
        for name in ["kernels-bayer", "kernels-xtrans", "kernels-bayer-again"] {
            let mut path = scratch(name);
            if name.ends_with("xtrans") {
                path.set_file_name("xtrans.ARW");
            }
            let before = driven.engine.compiled;
            let events = driven.open(&path);
            assert!(
                events.iter().any(|e| matches!(e, Event::Frame(_))),
                "{events:?}"
            );
            counts.push(driven.engine.compiled - before);
            remove(&path);
        }
        assert!(counts[0] > 0 && counts[1] > 0, "{counts:?}");
        assert_eq!(counts[2], 0, "{counts:?}");
    }

    /// A photo's first pipeline that fails to build leaves the kernels earlier photos
    /// compiled to the next, which compiles none (decision 77).
    #[test]
    fn a_failed_build_leaves_the_kernels_to_the_next_photo() {
        let options = GpuOptions {
            max_storage_binding: Some(512 * 1024),
            ..GpuOptions::default()
        };
        let gpu = pollster::block_on(GpuContext::new(&options)).expect("a GPU adapter");
        let mut driven = Driven::on(gpu, &[&Sample], ViewOptions::default());
        let first = scratch("failed-build-first");
        driven.open(&first);
        // Planned as if the GPU bound anything, the wide photo's build fails.
        let honest = driven.engine.limits;
        driven.engine.limits.binding = u64::MAX;
        let wide = scratch("failed-build").with_file_name("wide.ARW");
        driven.run([Command::Open(wide.clone())]);
        let events = driven.settle();
        let refused = |e: &Event| {
            matches!(
                e,
                Event::Failed(SessionError::Compute(ComputeError::Binding { .. }))
            )
        };
        assert!(
            events.iter().all(|e| !matches!(e, Event::Frame(_))) && events.iter().any(refused),
            "{:?}",
            stages(&events)
        );
        driven.engine.limits = honest;
        let before = driven.engine.compiled;
        let next = scratch("failed-build-next");
        let events = driven.open(&next);
        assert!(
            events.iter().any(|e| matches!(e, Event::Frame(_))),
            "{events:?}"
        );
        assert_eq!(driven.engine.compiled, before);
        for path in [first, wide, next] {
            remove(&path);
        }
    }

    /// A decode that fails after the photo's values were sent fails its open, the photo
    /// closed (decision 77).
    #[test]
    fn a_decode_failing_after_opened_fails_the_open() {
        let gpu = gpu();
        let path = scratch("undecodable").with_file_name("undecodable.ARW");
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 40,
            height: 40,
        });
        let sent = session.send(Command::Open(path.clone()));
        let failed = |e: &Event| matches!(e, Event::Failed(SessionError::Open { .. }));
        let events = until(&session, &wakes, failed);
        assert_eq!(stages(&events), ["opened", "values", "failed"]);
        assert!(
            events.iter().any(|e| matches!(e,
                Event::Failed(SessionError::Open { open, error })
                    if *open == sent && matches!(**error, SessionError::Decode(_)))),
            "{events:?}"
        );
        drop(session);
        remove(&path);
    }

    /// The opening photo's picture (decision 77): the camera's embedded picture at the
    /// last `Resize`'s longer side; the largest rendered thumbnail the cache holds, stale
    /// or not, in its place, an embedded one in the cache passed over.
    #[test]
    fn an_open_s_picture_is_the_cache_s_rendered_thumbnail_else_the_embedded_one() {
        use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
        let gpu = gpu();
        let path = scratch("pictures").with_file_name("embedded.ARW");
        std::fs::write(&path, b"synthetic raw").unwrap();
        let frame = |e: &Event| matches!(e, Event::Frame(_));
        let picture = |events: &[Event]| {
            let shown: Vec<(Option<(u32, u32)>, PreviewSource)> = pictures(events)
                .iter()
                .map(|p| (p.picture.as_ref().map(|p| (p.width, p.height)), p.source))
                .collect();
            shown
        };

        // The camera's.
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 40,
            height: 30,
        });
        let mut events = open_live(&session, &wakes, &path);
        if pictures(&events).is_empty() {
            events.extend(until(&session, &wakes, |e| {
                matches!(e, Event::OpenPreview(_))
            }));
        }
        assert_eq!(
            picture(&events),
            [(Some((40, 30)), PreviewSource::Embedded)]
        );
        drop(session);

        // The cache's rendered one, the largest, stale or not.
        let cache = Cache::create(path.parent().unwrap().join("cache")).expect("a cache");
        let cache = Arc::new(cache);
        let thumbnail = |width: u32, height: u32| library::Thumbnail {
            width,
            height,
            pixels: vec![128; (width * height * 4) as usize].into(),
        };
        let keep = |size: u32, version: &[u8], width: u32, height: u32| {
            let jpeg = thumbnail::encode(&thumbnail(width, height)).expect("a JPEG");
            let slot = slot_of(&path, size);
            cache.write(THUMBNAILS, &slot, version, &jpeg).unwrap();
        };
        let rendered = [library::RENDERED, b"an older edit"].concat();
        keep(256, &rendered, 256, 192);
        keep(512, &rendered, 512, 384);
        keep(1024, &[library::EMBEDDED, b"a reading"].concat(), 1024, 768);
        let options = CacheOptions {
            cache: Arc::clone(&cache),
            limit: Limit::Unlimited,
        };
        let (session, wakes) = spawned(&gpu, &[&Sample], Some(options), loading(synthetic));
        session.send(Command::Resize {
            width: 40,
            height: 30,
        });
        let events = open_live(&session, &wakes, &path);
        let mut events = events;
        if !events.iter().any(frame) {
            events.extend(until(&session, &wakes, frame));
        }
        assert_eq!(
            picture(&events),
            [(Some((512, 384)), PreviewSource::Rendered)]
        );
        drop(session);
        remove(&path);
    }

    /// An opening photo finds its rendered thumbnail by its fingerprint (decision 53): a
    /// raw rendered, then renamed, opens with that render as its first picture.
    #[test]
    fn an_open_s_picture_is_found_by_the_fingerprint() {
        use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
        let gpu = gpu();
        let rendered = scratch("fingerprinted").with_file_name("embedded.ARW");
        std::fs::write(&rendered, b"synthetic raw").unwrap();
        let cache = Cache::create(rendered.parent().unwrap().join("cache")).expect("a cache");
        let cache = Arc::new(cache);
        let picture = library::Thumbnail {
            width: 512,
            height: 384,
            pixels: vec![128; 512 * 384 * 4].into(),
        };
        let jpeg = thumbnail::encode(&picture).expect("a JPEG");
        let version = library::rendered_version(&[7; 32]);
        (cache.write(THUMBNAILS, &slot_of(&rendered, 512), &version, &jpeg)).unwrap();
        let renamed = rendered.with_file_name("renamed.ARW");
        std::fs::rename(&rendered, &renamed).unwrap();
        let options = CacheOptions {
            cache: Arc::clone(&cache),
            limit: Limit::Unlimited,
        };
        let (session, wakes) = spawned(&gpu, &[&Sample], Some(options), loading(synthetic));
        session.send(Command::Resize {
            width: 40,
            height: 30,
        });
        let mut events = open_live(&session, &wakes, &renamed);
        if pictures(&events).is_empty() {
            events.extend(until(&session, &wakes, |e| {
                matches!(e, Event::OpenPreview(_))
            }));
        }
        let shown: Vec<_> = pictures(&events)
            .iter()
            .map(|p| (p.picture.as_ref().map(|p| (p.width, p.height)), p.source))
            .collect();
        assert_eq!(shown, [(Some((512, 384)), PreviewSource::Rendered)]);
        drop(session);
        remove(&renamed);
    }

    /// A raw modified before 1970 has no stamp, so no memo holds its fingerprint: the open
    /// reads it alone, and the edit's file names the photo by it.
    #[test]
    fn a_raw_modified_before_1970_is_named_by_its_fingerprint() {
        let path = scratch("before-1970");
        std::fs::write(&path, b"synthetic raw").unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        let before = std::time::UNIX_EPOCH - Duration::from_secs(86_400);
        if file.set_modified(before).is_err() || library::raw_stamp(&path).is_some() {
            // A platform that keeps no time before 1970 has nothing to test.
            remove(&path);
            return;
        }
        drop(file);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        driven.run([set("brightness", ControlValue::Number(0.8), true)]);
        driven.engine.writer.flush(None);
        let file = apertrust_library::sidecar::read_edits(&sidecar::path_for(&path)).unwrap();
        let fingerprint = sidecar::read_fingerprint(&path).unwrap();
        assert_eq!(file.fingerprint, Some(fingerprint));
        drop(driven);
        remove(&path);
    }

    /// Owns exposure's exposure too, which [`Sample`] has.
    struct Rival;

    static RIVAL: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "rival",
            tabs: &[Tab {
                id: None,
                rows: &[Row::Slider(Slider::new("amount"))],
            }],
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        version: 1,
        layers: true,
        auto: false,
        switched: false,
        always_on: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls: &[Control {
            id: "amount",
            kind: ControlKind::Number {
                min: 0.0,
                max: 1.0,
                step: 0.01,
                default: 0.0,
            },
            unit: None,
            unported: false,
        }],
        preset_rows: &[],
        views: &[],
        pickers: &[],
        facts: None,
    };

    static RIVAL_OWNS: [Owned; 1] = [Owned::new("exposure", "exposure")];

    impl ProcessingTool for Rival {
        fn definition(&self) -> &'static ProcessingDefinition {
            &RIVAL
        }

        fn owns(&self) -> &'static [Owned] {
            &RIVAL_OWNS
        }

        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }
    }

    #[test]
    fn a_faulty_tool_is_reported_and_left_out() {
        let gpu = gpu();
        let (session, wakes) = start(&gpu, &[&Sample, &Rival]);
        let events = until(&session, &wakes, |e| matches!(e, Event::Failed(_)));
        assert!(
            matches!(
                events[..],
                [Event::Failed(SessionError::Tool {
                    tool: "rival",
                    source: ToolError::OwnedTwice {
                        owner: "sample",
                        ..
                    }
                })]
            ),
            "{events:?}"
        );

        // Left out: its commands are refused, and the values have no place for it.
        let mut driven = Driven::new(&[&Sample, &Rival]);
        driven.open(&scratch("rival"));
        let events = driven.run([Command::SetControl {
            tool: "rival".to_owned(),
            control: "amount".to_owned(),
            value: ControlValue::Number(0.5),
            done: true,
        }]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::UnknownTool(_))]
            ),
            "{events:?}"
        );
        let tools: Vec<&str> = values(&events).tools.iter().map(|m| m.tool).collect();
        assert_eq!(tools, ["sample"]);
    }

    /// A session's engine, driven directly, its photos the synthetic one, with the
    /// writer's events in `saved`.
    struct Driven {
        gpu: GpuContext,
        /// The engine thread's inbox, which its jobs hand their tasks to: dropped before the
        /// engine, so a job waiting on it after a failed assertion hears it gone rather than
        /// hold the writer's join.
        inbox: Receiver<Inbox>,
        engine: Engine,
        saved: Drain,
    }

    impl Driven {
        fn new(tools: &'static [&'static dyn ProcessingTool]) -> Self {
            Driven::within(tools, pipeline::BUDGET)
        }

        /// An engine that plans within `budget` bytes.
        fn within(tools: &'static [&'static dyn ProcessingTool], budget: u64) -> Self {
            let view = ViewOptions {
                budget,
                ..ViewOptions::default()
            };
            Driven::with(tools, view)
        }

        /// An engine that renders as `view` says.
        fn with(tools: &'static [&'static dyn ProcessingTool], view: ViewOptions) -> Self {
            Driven::on(gpu(), tools, view)
        }

        /// An engine on `gpu` that renders as `view` says.
        fn on(
            gpu: GpuContext,
            tools: &'static [&'static dyn ProcessingTool],
            view: ViewOptions,
        ) -> Self {
            let (sent, saved) = outbox::channel(Arc::new(|| {}));
            let (tasks, inbox) = mpsc::channel();
            let (mut engine, _) = Engine::new(
                gpu.clone(),
                OPERATIONS,
                tools,
                BUILD.to_owned(),
                view,
                Writer::start(sent.clone()),
                Jobs::start(sent, tasks),
            );
            engine.load = loading(synthetic);
            Driven {
                gpu,
                engine,
                saved,
                inbox,
            }
        }

        /// Opens the synthetic photo as `path`, as a client does, and sizes the viewport,
        /// taking in what the open's job hands the engine until the photo is live.
        fn open(&mut self, path: &Path) -> Vec<Event> {
            let mut events = self.run([
                Command::Open(path.to_owned()),
                Command::Resize {
                    width: 40,
                    height: 40,
                },
            ]);
            events.extend(self.settle());
            // The open's events start with its `Opened`; a batch whose job ends meanwhile,
            // and the batches it lets start, may tell theirs first, with the History fact
            // they change and a rating batch's `Rated`.
            let opened = events.iter().position(|e| matches!(e, Event::Opened(_)));
            let (before, from) = events.split_at(opened.unwrap_or(events.len()));
            assert!(
                before.iter().all(|e| matches!(
                    e,
                    Event::Batch(_) | Event::History(_) | Event::Rated { .. }
                )) && matches!(from.first(), Some(Event::Opened(photo)) if (photo.width, photo.height) == (84, 62)),
                "{events:?}"
            );
            events
        }

        fn run(&mut self, commands: impl IntoIterator<Item = Command>) -> Vec<Event> {
            self.engine.published_at = None;
            let batch = commands.into_iter().map(|c| (Instant::now(), c)).collect();
            self.engine.apply(batch)
        }

        /// [`Self::run`], the commands sent at `at` and the frame published at `at`.
        fn run_at(
            &mut self,
            at: Instant,
            commands: impl IntoIterator<Item = Command>,
        ) -> Vec<Event> {
            self.engine.published_at = Some(at);
            let batch = commands.into_iter().map(|c| (at, c)).collect();
            self.engine.apply(batch)
        }

        /// Takes in what reaches the engine thread, as its loop does, until the open under
        /// way is live or has failed.
        fn settle(&mut self) -> Vec<Event> {
            self.pump(|engine, _| engine.opening.is_none())
        }

        /// Takes in what reaches the engine thread, as its loop does, until `done` holds of
        /// the engine and the events so far, waiting at most [`TEST_WAIT`] for each.
        fn pump(&mut self, done: impl Fn(&Engine, &[Event]) -> bool) -> Vec<Event> {
            let mut events = Vec::new();
            while !done(&self.engine, &events) {
                match self
                    .inbox
                    .recv_timeout(TEST_WAIT)
                    .expect("the open goes on")
                {
                    Inbox::Open(stage) => events.extend(self.engine.stage(*stage)),
                    Inbox::Task(waiting) => self.engine.jobs.background.add(waiting),
                    Inbox::Route(route) => {
                        self.engine.routes.push(*route);
                        events.extend(self.engine.take_routes());
                    }
                    Inbox::BatchEnded => events.extend(self.engine.start_batches()),
                    Inbox::Command(..)
                    | Inbox::Evict
                    | Inbox::Saved
                    | Inbox::Newer
                    | Inbox::Listing(_)
                    | Inbox::Classified { .. }
                    | Inbox::Facts { .. }
                    | Inbox::Stop => {}
                    Inbox::Fields { photo, fields } => {
                        self.engine.selection.set_fields(&photo, fields);
                    }
                    Inbox::Cards { watch, changes } => {
                        self.engine.cards_changed(watch, changes);
                    }
                }
            }
            events
        }

        /// Takes in what reaches the engine thread, as its loop does, for `time`.
        fn pump_for(&mut self, time: Duration) -> Vec<Event> {
            let until = Instant::now() + time;
            let left = || until.saturating_duration_since(Instant::now());
            self.pump_until(|_, _| left().is_zero(), left)
        }

        /// [`Self::pump`], each wait at most `wait` long.
        fn pump_until(
            &mut self,
            done: impl Fn(&Engine, &[Event]) -> bool,
            wait: impl Fn() -> Duration,
        ) -> Vec<Event> {
            let mut events = Vec::new();
            while !done(&self.engine, &events) {
                match self.inbox.recv_timeout(wait()) {
                    Ok(Inbox::Open(stage)) => events.extend(self.engine.stage(*stage)),
                    Ok(Inbox::Task(waiting)) => self.engine.jobs.background.add(waiting),
                    Ok(Inbox::Route(route)) => {
                        self.engine.routes.push(*route);
                        events.extend(self.engine.take_routes());
                    }
                    Ok(Inbox::BatchEnded) => events.extend(self.engine.start_batches()),
                    Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            events
        }

        /// What the writer has reported since, once it is done: the open's pictures, which
        /// come through the same outbox, left out.
        fn writes(&self) -> Vec<Event> {
            self.engine.writer.flush(None);
            let mut events = self.saved.events();
            events.retain(|event| !matches!(event, Event::OpenPreview(_)));
            events
        }
    }

    fn set(control: &str, value: ControlValue, done: bool) -> Command {
        Command::SetControl {
            tool: "sample".to_owned(),
            control: control.to_owned(),
            value,
            done,
        }
    }

    fn reset(control: &str) -> Command {
        Command::ResetControl {
            tool: "sample".to_owned(),
            control: control.to_owned(),
        }
    }

    fn frame(gpu: &GpuContext, events: &[Event]) -> Vec<u8> {
        let frame = events
            .iter()
            .find_map(|e| match e {
                Event::Frame(frame) => Some(frame),
                _ => None,
            })
            .unwrap_or_else(|| panic!("a frame in {events:?}"));
        read_buffer(gpu, &frame.buffer, frame.buffer.size()).expect("it reads back")
    }

    fn values(events: &[Event]) -> &Values {
        events
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::Values(values) => Some(values),
                _ => None,
            })
            .unwrap_or_else(|| panic!("values in {events:?}"))
    }

    fn failures(events: &[Event]) -> Vec<&SessionError> {
        events
            .iter()
            .filter_map(|e| match e {
                // A refused command's error, as the command was refused.
                Event::Failed(SessionError::Refused { error, .. }) => Some(&**error),
                Event::Failed(error) => Some(error),
                _ => None,
            })
            .collect()
    }

    /// The files each write in `writes` saved, or failed to.
    fn written(writes: &[Event]) -> Vec<(&Path, bool)> {
        writes
            .iter()
            .filter_map(|e| match e {
                Event::Saved { path, .. } => Some((path.as_path(), true)),
                Event::Failed(SessionError::Save { path, .. }) => Some((path.as_path(), false)),
                _ => None,
            })
            .collect()
    }

    fn control<'v>(values: &'v Values, tool: &str, control: &str) -> &'v ControlState {
        values
            .tools
            .iter()
            .find(|m| m.tool == tool)
            .and_then(|m| m.controls.iter().find(|c| c.control == control))
            .unwrap()
    }

    /// The viewport pipe's render of the synthetic photo through the operations an
    /// unedited photo runs, decision 22's eight and colour calibration (decision 27),
    /// named here rather than taken from an edit, and `extra`, with `settings`: as the
    /// engine rendered before tools.
    fn direct(gpu: &GpuContext, extra: &[&str], settings: &[(&str, &str, Value)]) -> Vec<u8> {
        let ids = [
            "rawprepare",
            "temperature",
            "highlights",
            "demosaic",
            "exposure",
            "colorin",
            "channelmixerrgb",
            "agx",
            "colorout",
        ];
        let instances: Vec<Instance> = ids
            .iter()
            .chain(extra)
            .map(|id| {
                let operation = apertrust_operations::operation(id).expect("an operation");
                let mut params = ParamValues::new();
                for &(op, name, value) in settings {
                    if op == *id {
                        params.set(name, value);
                    }
                }
                Instance { operation, params }
            })
            .collect();
        let input = GpuImage::upload_mosaic(gpu, 96, 72, &testing::mosaic()).unwrap();
        let pipe = Pipe::Viewport {
            width: 40,
            height: 40,
        };
        let plan = pipeline::plan(
            &instances,
            &testing::image(),
            input.desc(),
            pipe,
            &Limits::of(gpu),
        )
        .expect("a plan");
        let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
        // In one submission, against which a session's frames in chunks are checked.
        pipeline.set_chunking(pipeline::Chunking::Whole);
        pipeline.render(gpu).expect("it renders");
        bytemuck::cast_slice(&pipeline.output().download(gpu).expect("it reads back")).to_vec()
    }

    /// The cache's slot of the thumbnail at `size` of the raw at `path` as it is now: its
    /// fingerprint and its sidecar's first copy (decision 53).
    fn slot_of(path: &Path, size: u32) -> Vec<u8> {
        let fingerprint = sidecar::read_fingerprint(path).expect("the raw's fingerprint");
        library::thumbnail_slot(&fingerprint, library::thumbnail_copy(path).as_deref(), size)
    }

    /// A photo's path in a folder of the test's own, emptied first.
    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("apertrust-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        directory.join("synthetic.ARW")
    }

    /// A write whose file's metadata could not be read after its rename records the file's
    /// stamp as it is now, so the next save compares with this write's file and is never
    /// taken for another program's change and skipped.
    #[test]
    fn a_write_with_no_metadata_records_the_file_as_it_is() {
        let raw = scratch("no-metadata");
        let edit = raw.with_file_name("synthetic.ARW.apxmp");
        std::fs::write(&edit, b"<x:xmpmeta>one</x:xmpmeta>").unwrap();
        let before = Stamp::of(&edit);
        std::fs::write(&edit, b"<x:xmpmeta>one, longer</x:xmpmeta>").unwrap();
        let now = Stamp::of(&edit);
        assert!(now.is_some() && now != before);
        assert_eq!(written_stamp(&edit, None), now);
        assert_eq!(written_stamp(&edit, before), before);
        remove(&raw);
    }

    /// The writer looks at a file it wrote for its stamp before it takes the lock the
    /// engine takes too, so a slow mount never holds the engine up; what it finds is still
    /// what the next write compares.
    #[test]
    fn a_written_file_s_stamp_is_read_outside_the_lock() {
        let photo = scratch("stamp-unlocked");
        let path = sidecar::path_for(&photo);
        // Holding the bytes already, the write reads no metadata, and looks at the file.
        std::fs::write(&path, XML).unwrap();
        let (sent, _saved) = outbox::channel(Arc::new(|| {}));
        let writer = Writer::start(sent);
        let base = crate::session::history::Base::default;
        writer.watch(Some((&path, Stamp::of(&path), base())));
        let (looking, writer_looks) = mpsc::channel();
        let (go, writer_goes) = mpsc::channel();
        let slow = (path.clone(), looking, writer_goes);
        SLOW_STAMPS.lock().unwrap().push(slow);
        writer.write(path.clone(), XML.to_owned(), 1, false, base());
        writer_looks
            .recv_timeout(Duration::from_secs(10))
            .expect("the writer looks at the file");
        assert!(writer.files.try_lock().is_ok(), "looked at under the lock");
        drop(go);
        writer.flush(Some(&path));
        let known = writer.files().known.clone();
        assert_eq!(known, Some((path.clone(), Stamp::of(&path))));
        remove(&photo);
    }

    /// Removes `path`'s folder, trying again for a while should a write still under way,
    /// the edit writer's temporary file beside the edit, land in it meanwhile.
    fn remove(path: &Path) {
        let folder = path.parent().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match std::fs::remove_dir_all(folder) {
                Ok(()) => return,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(error) => panic!("removing {}: {error}", folder.display()),
            }
        }
    }

    thread_local! {
        /// How many times [`Lists`] has been asked for its `counted` list on this thread: a
        /// `Driven` engine runs on its test's, so each test counts only its own asks.
        static COUNTED_ASKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    /// How many times [`Lists`] has been asked for its `counted` list on this thread.
    fn counted_asked() -> u64 {
        COUNTED_ASKED.with(std::cell::Cell::get)
    }

    /// A tool with two choices for the session's lists (decision 30): `mode`, which
    /// every photo lists only at its default, one, as darktable lists a monochrome
    /// sensor's one demosaic method; and `counted`, whose list panics, counting the times
    /// it is asked. It owns and binds nothing.
    struct Lists;

    static LISTS: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "lists",
            tabs: &[Tab {
                id: None,
                rows: &[
                    Row::Choice {
                        control: "mode",
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                    Row::Choice {
                        control: "counted",
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                ],
            }],
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        version: 1,
        layers: false,
        auto: false,
        switched: false,
        always_on: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls: &[
            Control {
                id: "mode",
                kind: ControlKind::Choice {
                    options: &["one", "two"],
                    default: 0,
                    unported: &[],
                },
                unit: None,
                unported: false,
            },
            Control {
                id: "counted",
                kind: ControlKind::Choice {
                    options: &["a", "b"],
                    default: 0,
                    unported: &[],
                },
                unit: None,
                unported: false,
            },
        ],
        preset_rows: &[],
        views: &[],
        pickers: &[],
        facts: None,
    };

    impl ProcessingTool for Lists {
        fn definition(&self) -> &'static ProcessingDefinition {
            &LISTS
        }

        fn owns(&self) -> &'static [Owned] {
            &[]
        }

        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }

        fn options(&self, control: &str, _: &ImageContext) -> Vec<&'static str> {
            if control == "counted" {
                COUNTED_ASKED.with(|asked| asked.set(asked.get() + 1));
                panic!("no list for counted");
            }
            vec!["one"]
        }
    }

    fn method(option: u32) -> Command {
        set("method", ControlValue::Choice(option), true)
    }

    /// Sample's method lists camera only on a photo that records an exposure bias.
    const CAMERA: u32 = 3;

    #[test]
    fn a_choice_reports_the_options_its_photo_lists_and_refuses_any_other() {
        let path = scratch("listed");
        let mut driven = Driven::new(&[&Sample]);
        let events = driven.open(&path);
        let reported = values(&events);
        let method = control(reported, "sample", "method");
        assert_eq!(method.options, ["even", "biased", "film"]);
        assert!(method.available);
        assert_eq!(control(reported, "sample", "size").options.len(), 3);
        assert!(control(reported, "sample", "grain").options.is_empty());
        // Camera is refused, the edit as it was.
        let events = driven.run([self::method(CAMERA)]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::NotListed {
                    tool: "sample",
                    control: "method",
                    option: "camera",
                })]
            ),
            "{events:?}"
        );
        assert!(driven.engine.open.as_ref().unwrap().edit.is_empty());
        // On a photo that records a bias, it is listed and taken.
        let biased = path.with_file_name("bias.ARW");
        let events = driven.open(&biased);
        let method = control(values(&events), "sample", "method");
        assert_eq!(method.options, ["even", "biased", "film", "camera"]);
        let events = driven.run([self::method(CAMERA)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let method = control(values(&events), "sample", "method");
        assert_eq!(method.value, ControlValue::Choice(CAMERA));
        driven.writes();
        remove(&path);
    }

    #[test]
    fn an_option_from_another_photo_s_edit_is_kept_rendered_and_saved_as_it_is() {
        let path = scratch("unlisted");
        let mut edit = Edit::default();
        let mut biased = testing::image();
        if let Some(camera) = &mut biased.camera {
            camera.exposure_bias = -0.7;
        }
        let camera = ControlValue::Choice(CAMERA);
        edit.set_control(&Sample, "method", camera.clone(), &biased)
            .unwrap();
        let xml = sidecar::to_xml(&edit, OPERATIONS, &[&Sample], BUILD);
        std::fs::write(sidecar::path_for(&path), &xml).unwrap();
        // Opened on a photo that records no bias, which does not list camera: kept, the
        // photo editable, its frame rendered with nothing failing.
        let mut driven = Driven::new(&[&Sample]);
        let events = driven.open(&path);
        assert!(
            matches!(events.first(), Some(Event::Opened(photo)) if photo.view_only.is_none()),
            "{events:?}"
        );
        assert!(failures(&events).is_empty(), "{events:?}");
        frame(&driven.gpu, &events);
        let method = control(values(&events), "sample", "method");
        assert_eq!(method.value, camera);
        assert_eq!(method.options, ["even", "biased", "film"]);
        assert!(method.available);
        // Saved as it is after another change.
        driven.run([set("grain", ControlValue::Number(20.0), true)]);
        driven.writes();
        let saved = std::fs::read_to_string(sidecar::path_for(&path)).unwrap();
        assert!(saved.contains(r#"control:method="camera""#), "{saved}");
        // Choosing another option leaves it, and it cannot come back.
        driven.run([self::method(0)]);
        let events = driven.run([self::method(CAMERA)]);
        assert_eq!(failures(&events).len(), 1, "{events:?}");
        driven.writes();
        remove(&path);
    }

    #[test]
    fn a_choice_whose_photo_lists_only_the_option_it_holds_is_unavailable() {
        let path = scratch("alone");
        let mut driven = Driven::new(&[&Sample, &Lists]);
        let events = driven.open(&path);
        let values = values(&events);
        let mode = control(values, "lists", "mode");
        assert_eq!(
            (mode.options.as_slice(), mode.available),
            (&["one"][..], false)
        );
        // A list with unported options beside the one held stays live, as Exposure's Mode.
        assert!(control(values, "sample", "method").available);
        let events = driven.run([Command::SetControl {
            tool: "lists".to_owned(),
            control: "mode".to_owned(),
            value: ControlValue::Choice(1),
            done: true,
        }]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::NotListed {
                    option: "two",
                    ..
                })]
            ),
            "{events:?}"
        );
        remove(&path);
    }

    #[test]
    fn a_list_that_panics_lists_every_option_asked_once_as_the_photo_opens() {
        let path = scratch("panicking-list");
        let mut driven = Driven::new(&[&Sample, &Lists]);
        let before = counted_asked();
        let events = driven.open(&path);
        let counted = control(values(&events), "lists", "counted");
        assert_eq!(
            (counted.options.as_slice(), counted.available),
            (&["a", "b"][..], true)
        );
        assert_eq!(counted_asked(), before + 1);
        // Reported again after a change, it is not asked again.
        let events = driven.run([set("grain", ControlValue::Number(20.0), true)]);
        assert_eq!(
            control(values(&events), "lists", "counted").options,
            ["a", "b"]
        );
        assert_eq!(counted_asked(), before + 1);
        driven.writes();
        remove(&path);
    }

    #[test]
    fn a_control_that_cannot_act_on_the_photo_is_reported_unavailable() {
        use apertrust_tools::processing::exposure::Exposure;
        let path = scratch("available");
        let mut driven = Driven::new(&[&Exposure]);
        let events = driven.open(&path);
        let values = values(&events);
        // The synthetic raw records no exposure bias, so there is none to undo.
        assert!(!control(values, "exposure", "camera_bias").available);
        assert!(control(values, "exposure", "exposure").available);
        assert!(control(values, "exposure", "black_level").available);
        // Nor does its camera hold exposure back in a highlight-preserving mode.
        assert!(!control(values, "exposure", "compensate_hilite_pres").available);
        // Automatic mode's controls act on a raw.
        assert!(control(values, "exposure", "mode").available);
        assert!(control(values, "exposure", "deflicker_percentile").available);
        remove(&path);
    }

    /// Exposure's two camera rows are hidden on a photo that gives them nothing to do,
    /// and shown with the photo's value after their labels on one that does (decision 88);
    /// every other row shows, with no value.
    #[test]
    fn the_photo_says_which_rows_show_and_the_values_after_their_labels() {
        use apertrust_tools::processing::exposure::Exposure;
        let path = scratch("camera-rows");
        let mut driven = Driven::new(&[&Exposure]);
        let events = driven.open(&path);
        let camera = ["camera_bias", "compensate_hilite_pres"];
        for state in &values(&events).tools[0].controls {
            assert_eq!(state.visible, !camera.contains(&state.control), "{state:?}");
            assert_eq!(state.label_value, None, "{state:?}");
        }
        let held = path.with_file_name("held.ARW");
        let events = driven.open(&held);
        let report = values(&events);
        for state in &report.tools[0].controls {
            assert!(state.visible, "{state:?}");
        }
        let bias = control(report, "exposure", "camera_bias").label_value;
        let given_back = control(report, "exposure", "compensate_hilite_pres").label_value;
        assert_eq!(
            bias,
            Some(LabelValue {
                value: -2.0 / 3.0,
                unit: apertrust_tools::Unit::Ev,
                format: ValueFormat::Thirds,
            })
        );
        assert_eq!(
            given_back,
            Some(LabelValue {
                value: 1.0,
                unit: apertrust_tools::Unit::Ev,
                format: ValueFormat::Decimals(1),
            })
        );
        // Read once as the photo opened, they stay through a change.
        let events = driven.run([Command::SetControl {
            tool: "exposure".to_owned(),
            control: "camera_bias".to_owned(),
            value: ControlValue::Bool(false),
            done: true,
        }]);
        let state = control(values(&events), "exposure", "camera_bias");
        assert!(state.visible);
        assert_eq!(state.label_value, bias);
        // And through an undo and a move to the history's start.
        for command in [Command::Undo, Command::GoTo { step: None }] {
            let events = driven.run([command]);
            assert!(failures(&events).is_empty(), "{events:?}");
            let state = control(values(&events), "exposure", "camera_bias");
            assert_eq!(state.value, ControlValue::Bool(true));
            assert!(state.visible);
            assert_eq!(state.label_value, bias);
        }
        driven.writes();
        remove(&path);
    }

    /// Where the decode reads a bias the metadata missed, the photo's rows are read again
    /// from the decode's context as it goes live, as its options are.
    #[test]
    fn the_decode_s_context_says_which_rows_show() {
        use apertrust_tools::processing::exposure::Exposure;
        let path = scratch("rebias").with_file_name("rebias.ARW");
        let mut driven = Driven::new(&[&Exposure]);
        let events = driven.open(&path);
        let reports: Vec<&Values> = events
            .iter()
            .filter_map(|event| match event {
                Event::Values(values) => Some(values),
                _ => None,
            })
            .collect();
        // The metadata's values first, with no bias: hidden.
        let first = control(reports[0], "exposure", "camera_bias");
        assert!(!first.visible && first.label_value.is_none(), "{first:?}");
        let live = control(reports[reports.len() - 1], "exposure", "camera_bias");
        assert!(live.visible, "{live:?}");
        assert_eq!(live.label_value.map(|label| label.value), Some(-2.0 / 3.0));
        let revised = events
            .iter()
            .rposition(|event| matches!(event, Event::Opened(_)))
            .unwrap();
        let Event::Opened(photo) = &events[revised] else {
            unreachable!()
        };
        assert_eq!(
            photo.image.as_ref(),
            &driven.engine.open.as_ref().unwrap().image
        );
        assert!(
            revised
                < events
                    .iter()
                    .rposition(|event| matches!(event, Event::Values(_)))
                    .unwrap()
        );
        remove(&path);
    }

    /// A tool whose `visible` and `label_value` panic, as a tool's bug may make them.
    struct Hiding;

    impl ProcessingTool for Hiding {
        fn definition(&self) -> &'static ProcessingDefinition {
            Sample.definition()
        }

        fn owns(&self) -> &'static [Owned] {
            Sample.owns()
        }

        fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
            Sample.bind(values, image, base)
        }

        fn visible(&self, _: &str, _: &ImageContext) -> bool {
            panic!("a bug in visibility")
        }

        fn label_value(&self, _: &str, _: &ImageContext) -> Option<LabelValue> {
            panic!("a bug in a label's value")
        }
    }

    #[test]
    fn rows_whose_tool_panics_all_show_with_no_value() {
        let path = scratch("hiding");
        let mut driven = Driven::new(&[&Hiding]);
        let events = driven.open(&path);
        assert!(failures(&events).is_empty(), "{events:?}");
        let controls = &values(&events).tools[0].controls;
        assert!(!controls.is_empty());
        for state in controls {
            assert!(state.visible, "{state:?}");
            assert_eq!(state.label_value, None, "{state:?}");
        }
        remove(&path);
    }

    /// A frame left at manual mode by a failed count, the histogram counted later outside
    /// a batch by a thumbnail's retry, is rendered again in that turn, a timer's with no
    /// command, with values that report the computed exposure (decision 87); and a GPU
    /// error rendering it is reported, the photo still open.
    #[test]
    fn a_stale_frame_is_rendered_again_in_a_turn_with_no_command() {
        use apertrust_tools::processing::exposure::Exposure;
        let path = scratch("stale-frame");
        let mut driven = Driven::new(&[&Exposure]);
        driven.open(&path);
        driven.run([Command::SetControl {
            tool: "exposure".to_owned(),
            control: "mode".to_owned(),
            value: ControlValue::Choice(1),
            done: true,
        }]);
        // Nothing stale, nothing sent.
        let events = driven.engine.turn(Vec::new(), None);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::Values(_) | Event::Frame(_)))
        );
        driven.engine.open.as_mut().unwrap().stale_frame = true;
        let events = driven.engine.turn(Vec::new(), None);
        assert!(failures(&events).is_empty(), "{events:?}");
        let computed = values(&events).tools[0].computed[0].value;
        assert!(computed.is_some(), "{events:?}");
        assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
        // Once.
        let events = driven.engine.turn(Vec::new(), None);
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        // A GPU error rendering it: reported, the photo open, the frame still stale; the
        // next turn, healthy, publishes it.
        driven.engine.poison = Some(Poison::Always);
        driven.engine.open.as_mut().unwrap().stale_frame = true;
        let events = driven.engine.turn(Vec::new(), None);
        assert!(
            matches!(failures(&events)[..], [SessionError::Gpu(_)]),
            "{events:?}"
        );
        assert!(driven.engine.open.is_some());
        assert!(driven.engine.stale());
        driven.engine.poison = None;
        let events = driven.engine.turn(Vec::new(), None);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert!(!driven.engine.stale());
        // A frame the turn published before its refresh, as a batch's, or a newer
        // sidecar's after it recovered the histogram, proves nothing: the refresh failing,
        // the frame stays stale, and the thread wakes to try again.
        driven.engine.open.as_mut().unwrap().stale_frame = true;
        assert_eq!(driven.engine.stale_wait(), Some(STALE_FRAME_RETRY));
        driven.engine.poison_refresh = true;
        let batch = vec![(
            Instant::now(),
            Command::SetControl {
                tool: "exposure".to_owned(),
                control: "deflicker_target_level".to_owned(),
                value: ControlValue::Number(-3.0),
                done: true,
            },
        )];
        let events = driven.engine.turn(batch, None);
        let frames = events
            .iter()
            .filter(|e| matches!(e, Event::Frame(_)))
            .count();
        assert_eq!(frames, 1, "the batch's: {events:?}");
        assert!(
            matches!(failures(&events)[..], [SessionError::Gpu(_)]),
            "{events:?}"
        );
        assert!(driven.engine.stale());
        driven.engine.poison_refresh = false;
        let events = driven.engine.turn(Vec::new(), None);
        assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert!(!driven.engine.stale());
        assert_eq!(driven.engine.stale_wait(), None);
        // Failing every time: tried STALE_FRAME_TRIES turns, then left.
        driven.engine.poison = Some(Poison::Always);
        driven.engine.open.as_mut().unwrap().stale_frame = true;
        for turn in 1..=STALE_FRAME_TRIES {
            let events = driven.engine.turn(Vec::new(), None);
            assert!(
                matches!(failures(&events)[..], [SessionError::Gpu(_)]),
                "{events:?}"
            );
            assert_eq!(
                driven.engine.stale(),
                turn < STALE_FRAME_TRIES,
                "turn {turn}"
            );
        }
        let events = driven.engine.turn(Vec::new(), None);
        assert!(failures(&events).is_empty(), "{events:?}");
        driven.engine.poison = None;
        driven.writes();
        remove(&path);
    }

    /// The rendered thumbnail renders the edit as its file holds it: with Exposure hidden
    /// by `Hide`, so the frame shows manual mode, automatic mode set still
    /// counts the raw's histogram, and the thumbnail's plan applies it (decision 87).
    #[test]
    fn automatic_mode_on_a_hidden_tool_still_counts_for_the_thumbnail() {
        use apertrust_tools::processing::exposure::Exposure;
        let path = scratch("hidden-automatic");
        let mut driven = Driven::new(&[&Exposure]);
        driven.open(&path);
        let events = driven.run([Command::Hide {
            tool: "exposure".to_owned(),
            hidden: true,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let events = driven.run([Command::SetControl {
            tool: "exposure".to_owned(),
            control: "mode".to_owned(),
            value: ControlValue::Choice(1),
            done: true,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let open = driven.engine.open.as_ref().unwrap();
        assert!(
            open.image.raw_histogram.is_some(),
            "counted for the saved edit"
        );
        assert!(driven.engine.thumbnail_plan(open).is_ok());
        driven.writes();
        remove(&path);
    }

    /// Exposure's automatic mode reports the exposure it computes from the raw's histogram
    /// with the values that show it, before the frame that applies it (decision 87): none
    /// in manual mode, where nothing is counted; a target level 2 EV higher puts it 2 EV
    /// higher.
    #[test]
    fn automatic_mode_reports_the_exposure_it_computes_with_the_values() {
        use apertrust_tools::processing::exposure::Exposure;
        let path = scratch("computed");
        let mut driven = Driven::new(&[&Exposure]);
        let computed = |events: &[Event]| {
            let values = values(events);
            let [computed] = values.tools[0].computed.as_slice() else {
                panic!("one computed value: {values:?}");
            };
            assert_eq!(computed.id, "computed_exposure");
            computed.value
        };
        let opened = driven.open(&path);
        assert_eq!(computed(&opened), None);
        let set = |control: &str, value| Command::SetControl {
            tool: "exposure".to_owned(),
            control: control.to_owned(),
            value,
            done: true,
        };
        let events = driven.run([set("mode", ControlValue::Choice(1))]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let first = computed(&events).expect("computed in automatic mode");
        assert!(first.is_finite());
        let events = driven.run([set("deflicker_target_level", ControlValue::Number(-2.0))]);
        let second = computed(&events).expect("computed in automatic mode");
        assert!((second - first - 2.0).abs() < 1e-5, "{first} then {second}");
        // Back in manual mode the computed value is hidden, none.
        let events = driven.run([set("mode", ControlValue::Choice(0))]);
        assert_eq!(computed(&events), None);
        driven.writes();
        remove(&path);
    }

    /// Sample's coarseness acts only on coarse grain that is on, as darktable makes
    /// vignetting's width/height ratio insensitive while automatic ratio is on (decision
    /// 30): every kind of change moves it, a set, a reset, a preset's option, a view's
    /// coordinate and a held gesture, and a keep leaves it.
    #[test]
    fn a_control_another_s_value_disables_follows_it_after_each_change_keeping_its_value() {
        let path = scratch("follows");
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        assert!(!control(values(&opened), "sample", "coarseness").available);
        // Each change's report: coarseness's availability and value, and the pair's
        // difference, with every other control available.
        let mut run = |command: Command| {
            let events = driven.run([command]);
            assert!(failures(&events).is_empty(), "{events:?}");
            let values = values(&events);
            let sample = &values.tools[0];
            let mut others = sample.controls.iter().filter(|c| c.control != "coarseness");
            assert!(others.all(|c| c.available), "{sample:?}");
            let state = control(values, "sample", "coarseness");
            let ControlValue::Number(value) = state.value else {
                unreachable!()
            };
            (state.available, value, pair(values)[1].0)
        };
        let keep = |control: &str, kept| Command::Keep {
            tool: "sample".to_owned(),
            control: control.to_owned(),
            kept,
        };
        let (number, coarse) = (ControlValue::Number, ControlValue::Choice(2));
        // Unavailable, it still takes a value, and keeps it throughout.
        assert_eq!(
            run(set("coarseness", number(150.0), true)),
            (false, 150.0, -100.0)
        );
        assert_eq!(run(set("grain", number(20.0), true)), (false, 150.0, -80.0));
        // A set of size to coarse makes it available; a keep leaves it so.
        assert_eq!(run(set("size", coarse.clone(), true)), (true, 150.0, -80.0));
        assert_eq!(run(keep("size", false)), (true, 150.0, -80.0));
        assert_eq!(run(keep("grain", true)), (true, 150.0, -80.0));
        // A reset of size to medium takes that back.
        assert_eq!(run(reset("size")), (false, 150.0, -80.0));
        // So do a preset's options: grainy writes coarse grain on, untouched medium and off.
        assert_eq!(run(apply("grainy")), (true, 150.0, -50.0));
        assert_eq!(run(apply("untouched")), (false, 150.0, -100.0));
        // Coarse but off: the pair's sum moves grain on, then off again.
        assert_eq!(run(set("size", coarse, true)), (false, 150.0, -100.0));
        assert_eq!(run(set("bias", number(50.0), true)), (false, 150.0, -50.0));
        assert_eq!(run(set("sum", number(70.0), true)), (true, 150.0, -50.0));
        // A drag of the sum, the difference held at −50 %, follows each step.
        assert_eq!(run(set("sum", number(50.0), false)), (false, 150.0, -50.0));
        assert_eq!(run(set("sum", number(90.0), false)), (true, 150.0, -50.0));
        assert_eq!(run(set("sum", number(50.0), true)), (false, 150.0, -50.0));
        remove(&path);
    }

    /// Sample's coarseness reaches up to 100 % plus the bias (decision 30): the session
    /// reports each number's range for the values it reports, refuses a value outside it,
    /// and clamps one a change leaves outside in that change, saved once with it; an edit
    /// read with one outside is clamped as the photo opens.
    #[test]
    fn a_range_that_follows_another_control_is_reported_and_its_clamp_is_one_change() {
        let path = scratch("ranges");
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        let range = |values: &Values| control(values, "sample", "coarseness").range.unwrap();
        assert_eq!(range(values(&opened)).max, 200.0);
        assert_eq!(control(values(&opened), "sample", "size").range, None);
        let events = driven.run([set("coarseness", ControlValue::Number(150.0), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        driven.writes();
        // A bias of 20 % moves the range to 50 to 120 %, and clamps coarseness with it.
        let events = driven.run([set("bias", ControlValue::Number(20.0), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let reported = values(&events);
        let coarseness = control(reported, "sample", "coarseness");
        assert_eq!(
            (coarseness.value.clone(), coarseness.mark),
            (ControlValue::Number(120.0), Some(Mark::Kept))
        );
        assert_eq!(
            (range(reported).max, range(reported).soft),
            (120.0, (50.0, 120.0))
        );
        assert_eq!(driven.writes().len(), 1, "the clamp saved with its change");
        // A value outside the range the values give now is refused.
        let events = driven.run([set("coarseness", ControlValue::Number(150.0), true)]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::Control {
                    source: ControlError::OutOfRange { .. },
                    ..
                })]
            ),
            "{events:?}"
        );
        remove(&path);

        // An edit read with a number outside its range is clamped as the photo opens.
        let path = scratch("ranges-read");
        let mut edit = Edit::default();
        let image = testing::image();
        edit.set_control(&Sample, "coarseness", ControlValue::Number(150.0), &image)
            .unwrap();
        edit.set_control(&Sample, "bias", ControlValue::Number(20.0), &image)
            .unwrap();
        let xml = sidecar::to_xml(&edit, OPERATIONS, &[&Sample], "test");
        std::fs::write(sidecar::path_for(&path), xml).unwrap();
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        let coarseness = control(values(&opened), "sample", "coarseness");
        assert_eq!(coarseness.value, ControlValue::Number(120.0));
        remove(&path);
    }

    /// Each change's clamp asks every tool (decision 30) and passes over one whose
    /// defaults for the photo panic: another tool's changes apply with their clamps, and
    /// the photo stays open and saves them.
    #[test]
    fn a_tool_whose_defaults_panic_leaves_the_others_changes_to_apply() {
        let path = scratch("defaultless");
        let mut driven = Driven::new(&[&Defaultless, &Sample]);
        driven.open(&path);
        // A bias of 20 % clamps coarseness to 120 %.
        for (id, value, coarseness) in [("coarseness", 150.0, 150.0), ("bias", 20.0, 120.0)] {
            let events = driven.run([set(id, ControlValue::Number(value), true)]);
            assert!(failures(&events).is_empty(), "{id}: {events:?}");
            assert_eq!(
                control(values(&events), "sample", "coarseness").value,
                ControlValue::Number(coarseness)
            );
        }
        assert!(!driven.writes().is_empty());
        let mut again = Driven::new(&[&Defaultless, &Sample]);
        let opened = again.open(&path);
        let coarseness = control(values(&opened), "sample", "coarseness");
        assert_eq!(coarseness.value, ControlValue::Number(120.0));
        remove(&path);
    }

    /// A drag of a view's coordinate whose move of a range clamps another control
    /// (decision 30): each step clamps in the same change, and the coordinates it holds
    /// survive the clamp, the difference held exactly where the tool's view of the
    /// values would round it.
    #[test]
    fn a_coordinate_s_drag_clamps_what_its_range_leaves_outside_holding_the_others() {
        let path = scratch("view-clamp");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        driven.run([set("coarseness", ControlValue::Number(180.0), true)]);
        // The difference up, the sum held at 100: a bias of 70.15 %, so coarseness reaches
        // only 170.15 % and is clamped there, kept.
        let events = driven.run([set("difference", ControlValue::Number(-40.3), false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let [_, ControlValue::Number(bias)] = unviewed([100.0, -40.3]) else {
            unreachable!()
        };
        let coarseness = control(values(&events), "sample", "coarseness");
        assert_eq!(
            (coarseness.value.clone(), coarseness.mark),
            (ControlValue::Number(100.0 + bias), Some(Mark::Kept))
        );
        // Then the sum, the difference held through the clamp.
        let events = driven.run([set("sum", ControlValue::Number(103.1), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let shown = values(&events);
        assert_eq!(coordinate(shown, "difference").value, -40.3);
        assert_ne!(viewed(&grain_and_bias(shown))[1], -40.3);
        driven.writes();
        remove(&path);
    }

    /// A drag step whose clamp would rewrite what the step itself wrote is the tool's
    /// failure (decision 30): [`Pushing`]'s bias writes a coarseness of 190 % as it
    /// moves, which a bias under 90 % leaves outside. The step is refused, the edit as the
    /// step before left it, and the gesture's held coordinates dropped: the coordinates are
    /// the tool's view of the values again.
    #[test]
    fn a_drag_step_whose_clamp_is_refused_changes_nothing_and_ends_the_gesture() {
        let path = scratch("view-clamp-refused");
        let mut driven = Driven::new(&[&Pushing]);
        driven.open(&path);
        // A bias of 95.15 %, then 96.7 %, coarseness written at 190 %, inside; then
        // coarseness set to 150 %, which leaves the pair's coordinates held.
        driven.run([set("difference", ControlValue::Number(-90.3), false)]);
        driven.run([set("sum", ControlValue::Number(103.1), false)]);
        let events = driven.run([set("coarseness", ControlValue::Number(150.0), false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let held = values(&events);
        assert_eq!(pair(held).map(|(value, ..)| value), [103.1, -90.3]);
        let stepped = grain_and_bias(held);
        // A bias of 86.7 % writes coarseness at 190 %, outside, and the clamp would
        // rewrite it.
        let events = driven.run([set("difference", ControlValue::Number(-70.3), false)]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::ClampFailed {
                    tool: "sample",
                    control: "coarseness"
                })]
            ),
            "{events:?}"
        );
        let refused = values(&events);
        assert_eq!(grain_and_bias(refused), stepped);
        assert_eq!(
            control(refused, "sample", "coarseness").value,
            ControlValue::Number(150.0)
        );
        let shown = pair(refused).map(|(value, ..)| value);
        assert_eq!(shown[..], viewed(&stepped)[..]);
        assert_ne!(shown[0], 103.1);
        driven.writes();
        remove(&path);
    }

    /// The session plans each photo within the budget its client hands it, the settings'
    /// `engine.memory_budget`: one smaller than demosaic's full-resolution image tiles the
    /// viewport's demosaic, to the same frame (decision 14).
    #[test]
    fn a_session_plans_within_the_budget_it_is_given() {
        let path = scratch("budget");
        let mut driven = Driven::new(&[&Sample]);
        let events = driven.open(&path);
        let whole = frame(&driven.gpu, &events);
        let tiled = |driven: &Driven| {
            let open = driven.engine.open.as_ref().expect("a photo open");
            open.pipeline
                .as_ref()
                .expect("a pipeline")
                .plan()
                .tiled
                .is_some()
        };
        assert!(!tiled(&driven));
        // Demosaic's image of the 96×72 mosaic takes 108 KiB.
        let mut small = Driven::within(&[&Sample], 64 << 10);
        assert_eq!(small.engine.limits.budget, 64 << 10);
        let events = small.open(&path);
        assert!(tiled(&small));
        assert!(frame(&small.gpu, &events) == whole);
        remove(&path);
    }

    #[test]
    fn an_untouched_tool_renders_what_the_engine_did_before_tools() {
        let path = scratch("untouched");
        let mut driven = Driven::new(&[&Sample]);
        let events = driven.open(&path);
        let untouched = frame(&driven.gpu, &events);
        assert!(untouched == direct(&driven.gpu, &[], &[]));

        // Set to their defaults and kept, the controls change nothing.
        let events = driven.run([
            set("brightness", ControlValue::Number(0.0), true),
            set("grain", ControlValue::Number(0.0), true),
            set("size", ControlValue::Choice(1), true),
        ]);
        assert!(frame(&driven.gpu, &events) == untouched);
        let values = values(&events);
        assert!(!values.edited && !values.tools[0].edited);
        let brightness = control(values, "sample", "brightness");
        assert_eq!(
            (&brightness.value, &brightness.default, brightness.mark),
            (
                &ControlValue::Number(0.0),
                &ControlValue::Number(0.0),
                Some(Mark::Kept)
            )
        );
        // Sample owns exposure's exposure, so it is no unowned setting; grain is optional.
        assert!(
            values
                .settings
                .iter()
                .any(|s| (s.operation, s.param) == ("exposure", "black"))
        );
        assert!(
            !values
                .settings
                .iter()
                .any(|s| (s.operation, s.param) == ("exposure", "exposure")
                    || s.operation == "grain")
        );
        remove(&path);
    }

    /// A switched tool (decision 32): off and unedited on a new photo; a write at its
    /// default turns it on, rendering darktable's new instance, the edit edited but the tool
    /// not, no control off its default (decision 115); a cancelled gesture and its reset each
    /// put it back off, the second rendering the untouched frame.
    #[test]
    fn a_switched_tool_reports_on_from_a_write_until_its_reset() {
        use apertrust_tools::processing::grain::Grain;
        let path = scratch("switched");
        let mut driven = Driven::new(&[&Grain]);
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let state = |events: &[Event]| values(events).tools[0].clone();
        let grain = state(&opened);
        assert!(!grain.enabled && !grain.edited && !values(&opened).edited);
        let strength = |done| Command::SetControl {
            tool: "grain".to_owned(),
            control: "strength".to_owned(),
            value: ControlValue::Number(25.0),
            done,
        };
        let events = driven.run([strength(false)]);
        let grain = state(&events);
        assert!(!grain.always_on && grain.enabled && !grain.edited && values(&events).edited);
        assert!(grain.controls.iter().all(|c| c.value == c.default));
        assert!(frame(&driven.gpu, &events) != untouched);
        let events = driven.run([Command::CancelGesture {
            tool: "grain".to_owned(),
        }]);
        assert!(!state(&events).enabled);

        driven.run([strength(true)]);
        let events = driven.run([Command::ResetControl {
            tool: "grain".to_owned(),
            control: "strength".to_owned(),
        }]);
        assert!(state(&events).enabled, "a control's reset leaves it on");
        let events = driven.run([Command::ResetTool {
            tool: "grain".to_owned(),
        }]);
        let grain = state(&events);
        assert!(!grain.enabled && !grain.edited && !values(&events).edited);
        assert!(frame(&driven.gpu, &events) == untouched);
        remove(&path);
    }

    /// `Enable` (decision 115): a switched tool turned off keeps its values and marks,
    /// rendering the untouched frame, not `always_on`, not `enabled`, and `edited`; turned
    /// on again, it renders what it rendered before. A tool already so is left as it is,
    /// and an always-on tool is refused, as is a tool the session lacks.
    #[test]
    fn enable_turns_a_switched_tool_off_keeping_its_values_and_on_again() {
        use apertrust_tools::processing::output_colour_profile::OutputColourProfile;
        use apertrust_tools::processing::soften::Soften;
        let path = scratch("enable");
        let mut driven = Driven::new(&[&OutputColourProfile, &Soften]);
        let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let state = |events: &[Event]| values(events).tools[1].clone();
        let enable = |tool: &str, on| Command::Enable {
            tool: tool.to_owned(),
            on,
        };
        let amount = Command::SetControl {
            tool: "soften".to_owned(),
            control: "amount".to_owned(),
            value: ControlValue::Number(40.0),
            done: true,
        };
        let on = driven.run([amount]);
        let softened = frame(&driven.gpu, &on);
        assert!(softened != untouched);
        let kept = edit(&driven).tool("soften").cloned().unwrap();

        let events = driven.run([enable("soften", false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let soften = state(&events);
        assert!(!soften.always_on && !soften.enabled && soften.edited);
        assert!(values(&events).edited);
        assert_eq!(
            control(values(&events), "soften", "amount").value,
            ControlValue::Number(40.0)
        );
        assert!(frame(&driven.gpu, &events) == untouched);
        let mut off = kept.clone();
        off.set_enabled(false);
        assert_eq!(edit(&driven).tool("soften"), Some(&off));
        // Off already: nothing changes.
        let again = driven.run([enable("soften", false)]);
        assert!(failures(&again).is_empty(), "{again:?}");
        assert_eq!(edit(&driven).tool("soften"), Some(&off));

        let events = driven.run([enable("soften", true)]);
        let soften = state(&events);
        assert!(soften.enabled && soften.edited);
        assert_eq!(edit(&driven).tool("soften"), Some(&kept));
        assert!(frame(&driven.gpu, &events) == softened);

        // Output colour profile is always on, and there is no tool `nothing`: both refused.
        let events = driven.run([enable("colorout", false), enable("nothing", true)]);
        assert!(
            matches!(
                failures(&events)[..],
                [
                    SessionError::Edit(EditError::AlwaysOn("colorout")),
                    SessionError::Edit(EditError::UnknownTool(_)),
                ]
            ),
            "{events:?}"
        );
        let colorout = values(&events).tools[0].clone();
        assert!(colorout.always_on && colorout.enabled);
        assert!(state(&events).enabled);
        remove(&path);
    }

    /// `Enable` on a tool on by default (decision 115): off, it keeps its values and marks
    /// and leaves its operations out of the plan, rendering as off at its defaults does,
    /// not `always_on`, not `enabled`, and `edited`; on again, it renders as before; its
    /// reset turns it on at its defaults, the untouched frame; off at its defaults, the
    /// edit is edited, the tool not.
    #[test]
    fn enable_turns_a_tool_on_by_default_off_keeping_its_values_and_on_again() {
        let path = scratch("enable-on-by-default");
        let mut driven = Driven::new(&[&Sample]);
        let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
        let planned = |driven: &Driven| {
            let open = driven.engine.open.as_ref().unwrap();
            let bound = edit::instances(&open.edit, OPERATIONS, &[&Sample], &open.image);
            (bound.instances.iter())
                .map(|instance| instance.operation.manifest().id)
                .collect::<Vec<_>>()
        };
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let every = planned(&driven);
        assert!(every.contains(&"exposure"));
        let state = |events: &[Event]| values(events).tools[0].clone();
        let enable = |on| Command::Enable {
            tool: "sample".to_owned(),
            on,
        };
        let brightness = Command::SetControl {
            tool: "sample".to_owned(),
            control: "brightness".to_owned(),
            value: ControlValue::Number(1.0),
            done: true,
        };
        let events = driven.run([brightness]);
        let moved = frame(&driven.gpu, &events);
        assert!(moved != untouched);
        let kept = edit(&driven).tool("sample").cloned().unwrap();

        let events = driven.run([enable(false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let sample = state(&events);
        assert!(!sample.always_on && !sample.enabled && sample.edited);
        assert!(values(&events).edited);
        let without: Vec<&str> = (every.iter().copied())
            .filter(|id| *id != "exposure")
            .collect();
        assert_eq!(planned(&driven), without);
        let off = frame(&driven.gpu, &events);
        assert!(off != untouched && off != moved);
        let mut kept_off = kept.clone();
        kept_off.set_disabled(true);
        assert_eq!(edit(&driven).tool("sample"), Some(&kept_off));
        // Off already: nothing changes.
        driven.run([enable(false)]);
        assert_eq!(edit(&driven).tool("sample"), Some(&kept_off));

        let events = driven.run([enable(true)]);
        assert!(state(&events).enabled);
        assert_eq!(edit(&driven).tool("sample"), Some(&kept));
        assert!(frame(&driven.gpu, &events) == moved);

        // Its reset, off or on, turns it on at its defaults.
        driven.run([enable(false)]);
        let events = driven.run([Command::ResetTool {
            tool: "sample".to_owned(),
        }]);
        let sample = state(&events);
        assert!(sample.enabled && !sample.edited && !values(&events).edited);
        assert!(frame(&driven.gpu, &events) == untouched);
        assert_eq!(planned(&driven), every);

        // Off at its defaults: the edit is edited, the tool not, rendering as off with
        // values does, whatever they were.
        let events = driven.run([enable(false)]);
        let sample = state(&events);
        assert!(!sample.enabled && !sample.edited && values(&events).edited);
        assert!(frame(&driven.gpu, &events) == off);
        // Reset turns it on.
        let events = driven.run([Command::Reset]);
        assert!(state(&events).enabled && !values(&events).edited);
        assert!(frame(&driven.gpu, &events) == untouched);
        remove(&path);
    }

    /// `Enable` in a `Step`, applied with the step's other commands; one on an always-on
    /// tool refuses the whole step.
    #[test]
    fn enable_in_a_step() {
        use apertrust_tools::processing::output_colour_profile::OutputColourProfile;
        use apertrust_tools::processing::soften::Soften;
        let path = scratch("enable-step");
        let mut driven = Driven::new(&[&OutputColourProfile, &Soften]);
        let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let step = |commands| Command::Step {
            source: StepSource::Assistant,
            note: None,
            commands,
        };
        let enable = |tool: &str, on| Command::Enable {
            tool: tool.to_owned(),
            on,
        };
        let amount = Command::SetControl {
            tool: "soften".to_owned(),
            control: "amount".to_owned(),
            value: ControlValue::Number(40.0),
            done: true,
        };
        let events = driven.run([step(vec![amount, enable("soften", false)])]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let soften = edit(&driven).tool("soften").cloned().unwrap();
        assert!(!soften.enabled());
        assert_eq!(soften.number("amount"), Some(40.0));
        assert!(frame(&driven.gpu, &events) == untouched);

        let events = driven.run([step(vec![enable("soften", true), enable("colorout", true)])]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::InStep { index: 1, error }]
                    if matches!(**error, SessionError::Edit(EditError::AlwaysOn("colorout")))
            ),
            "{events:?}"
        );
        assert!(!edit(&driven).tool("soften").unwrap().enabled());
        let events = driven.run([step(vec![enable("soften", true)])]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert!(edit(&driven).tool("soften").unwrap().enabled());
        remove(&path);
    }

    #[test]
    fn tool_commands_render_the_parameters_their_binding_derives() {
        let path = scratch("derived");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let events = driven.run([set("brightness", ControlValue::Number(0.5), false)]);
        let exposure = ("exposure", "exposure", Value::Float(0.7 + 0.5));
        assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &[], &[exposure]));
        assert!(values(&events).edited);

        // Grain joins the plan once its control leaves 0, at its own pipeline position.
        let events = driven.run([
            set("grain", ControlValue::Number(40.0), false),
            set("size", ControlValue::Choice(2), true),
        ]);
        let scale = Base::new(OPERATIONS, &testing::image()).float("grain", "scale");
        let grain = [
            exposure,
            ("grain", "strength", Value::Float(40.0)),
            ("grain", "scale", Value::Float(2.0 * scale)),
        ];
        assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &["grain"], &grain));
        remove(&path);
    }

    #[test]
    fn a_control_moved_and_reset_renders_the_untouched_frame() {
        let path = scratch("reset");
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let moved = driven.run([
            set("brightness", ControlValue::Number(-1.0), false),
            set("grain", ControlValue::Number(60.0), true),
        ]);
        assert!(frame(&driven.gpu, &moved) != untouched);
        let events = driven.run([reset("grain"), reset("brightness")]);
        assert!(frame(&driven.gpu, &events) == untouched);
        let values = values(&events);
        assert!(!values.edited);
        assert_eq!(control(values, "sample", "grain").mark, None);

        driven.run([set("grain", ControlValue::Number(60.0), true)]);
        let events = driven.run([Command::ResetTool {
            tool: "sample".to_owned(),
        }]);
        assert!(frame(&driven.gpu, &events) == untouched);
        driven.run([set("brightness", ControlValue::Number(2.0), true)]);
        let events = driven.run([Command::Reset]);
        assert!(frame(&driven.gpu, &events) == untouched);
        remove(&path);
    }

    #[test]
    fn values_out_of_range_and_unknown_controls_are_refused() {
        let path = scratch("refused");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        driven.run([set("brightness", ControlValue::Number(1.0), true)]);
        let events = driven.run([
            set("brightness", ControlValue::Number(9.0), true),
            set("size", ControlValue::Number(1.0), true),
            set("method", ControlValue::Choice(2), true),
            set("contrast", ControlValue::Number(1.0), true),
            Command::Keep {
                tool: "exposure".to_owned(),
                control: "exposure".to_owned(),
                kept: true,
            },
        ]);
        let failures = failures(&events);
        assert!(
            matches!(
                failures[..],
                [
                    SessionError::Edit(EditError::Control {
                        source: ControlError::OutOfRange { .. },
                        ..
                    }),
                    SessionError::Edit(EditError::Control {
                        source: ControlError::WrongKind { .. },
                        ..
                    }),
                    // An option darktable lists that the tool does not port.
                    SessionError::Edit(EditError::Control {
                        source: ControlError::Unported { option: "film", .. },
                        ..
                    }),
                    SessionError::Edit(EditError::UnknownControl { .. }),
                    SessionError::Edit(EditError::UnknownTool(_)),
                ]
            ),
            "{failures:?}"
        );
        // The values that follow keep the old one.
        let values = values(&events);
        assert_eq!(
            control(values, "sample", "brightness").value,
            ControlValue::Number(1.0)
        );
        assert_eq!(values.through, driven.engine.applied);
        remove(&path);
    }

    /// Applies `option` of [`Sample`]'s look.
    fn apply(option: &str) -> Command {
        Command::ApplyPreset {
            tool: "sample".to_owned(),
            preset: "look".to_owned(),
            option: option.to_owned(),
        }
    }

    /// The state of [`Sample`]'s look.
    fn look(values: &Values) -> &PresetState {
        values
            .tools
            .iter()
            .find(|m| m.tool == "sample")
            .and_then(|m| m.presets.iter().find(|p| p.preset == "look"))
            .unwrap()
    }

    #[test]
    fn a_preset_s_option_sets_its_controls_as_one_change_each_kept_and_leaves_the_rest() {
        let path = scratch("preset");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        // The synthetic raw records no exposure bias, so it cannot have the camera's look.
        let state = look(values(&opened));
        assert_eq!(state.matching, Some("untouched"));
        assert_eq!(state.available, ["untouched", "grainy"]);

        // Controls the look does not write: one set, one released.
        driven.run([
            set("method", ControlValue::Choice(1), false),
            set("bias", ControlValue::Number(30.0), true),
            Command::Keep {
                tool: "sample".to_owned(),
                control: "bias".to_owned(),
                kept: false,
            },
        ]);
        driven.writes();
        let events = driven.run([apply("grainy")]);
        let applied = values(&events);
        for (id, value) in [
            ("brightness", ControlValue::Number(0.0)),
            ("grain", ControlValue::Number(50.0)),
            ("size", ControlValue::Choice(2)),
        ] {
            let shown = control(applied, "sample", id);
            assert_eq!(
                (&shown.value, shown.mark),
                (&value, Some(Mark::Kept)),
                "{id}"
            );
        }
        let method = control(applied, "sample", "method");
        assert_eq!(
            (&method.value, method.mark),
            (&ControlValue::Choice(1), Some(Mark::Kept))
        );
        let bias = control(applied, "sample", "bias");
        assert_eq!(
            (&bias.value, bias.mark),
            (&ControlValue::Number(30.0), None)
        );
        assert_eq!(look(applied).matching, Some("grainy"));
        // One change: it renders what its bindings derive, and saves once.
        let scale = Base::new(OPERATIONS, &testing::image()).float("grain", "scale");
        let grain = [
            ("grain", "strength", Value::Float(50.0)),
            ("grain", "scale", Value::Float(2.0 * scale)),
            ("grain", "midtones_bias", Value::Float(30.0)),
        ];
        assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &["grain"], &grain));
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);

        // A control it writes, moved off the option's value, is Custom.
        let events = driven.run([set("grain", ControlValue::Number(49.0), true)]);
        assert_eq!(look(values(&events)).matching, None);
        driven.run([apply("grainy")]);
        driven.writes();
        // The option the controls already hold changes nothing, so renders and writes
        // nothing.
        let events = driven.run([apply("grainy")]);
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert!(driven.writes().is_empty());
        // Back to the defaults, kept: the photo as first shown.
        let events = driven.run([apply("untouched")]);
        assert!(frame(&driven.gpu, &events) == untouched);
        assert_eq!(look(values(&events)).matching, Some("untouched"));
        remove(&path);
    }

    #[test]
    fn a_preset_s_option_the_photo_cannot_have_or_the_row_lacks_is_refused() {
        let path = scratch("preset-refused");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        driven.run([set("grain", ControlValue::Number(20.0), true)]);
        driven.writes();
        let other = |tool: &str, preset: &str| Command::ApplyPreset {
            tool: tool.to_owned(),
            preset: preset.to_owned(),
            option: "grainy".to_owned(),
        };
        let events = driven.run([
            apply("camera"),
            apply("film"),
            other("sample", "tone"),
            other("exposure", "look"),
        ]);
        let failures = failures(&events);
        assert!(
            matches!(
                failures[..],
                [
                    SessionError::Edit(EditError::Unavailable {
                        option: "camera",
                        ..
                    }),
                    SessionError::Edit(EditError::UnknownOption { .. }),
                    SessionError::Edit(EditError::UnknownPreset { .. }),
                    SessionError::Edit(EditError::UnknownTool(_)),
                ]
            ),
            "{failures:?}"
        );
        // Nothing changed: no frame, no write, the values as they were.
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert!(driven.writes().is_empty());
        let values = values(&events);
        assert_eq!(
            control(values, "sample", "grain").value,
            ControlValue::Number(20.0)
        );
        assert_eq!(look(values).matching, None);
        remove(&path);
    }

    /// The state of the coordinate `id` of [`Sample`]'s pair.
    fn coordinate<'v>(values: &'v Values, id: &str) -> &'v CoordinateState {
        values
            .tools
            .iter()
            .find(|m| m.tool == "sample")
            .and_then(|m| m.views.iter().find(|c| c.coordinate == id))
            .unwrap()
    }

    /// The pair's sum and difference as the values report them: value, default and mark.
    fn pair(values: &Values) -> [(f32, f32, Option<Mark>); 2] {
        ["sum", "difference"].map(|id| {
            let shown = coordinate(values, id);
            (shown.value, shown.default, shown.mark)
        })
    }

    /// Grain and bias as the values report them, with their marks.
    fn grain_and_bias(values: &Values) -> [(ControlValue, Option<Mark>); 2] {
        ["grain", "bias"].map(|id| {
            let shown = control(values, "sample", id);
            (shown.value.clone(), shown.mark)
        })
    }

    /// The pair's coordinates for grain and bias, the tool's view of them.
    fn viewed(grain_and_bias: &[(ControlValue, Option<Mark>); 2]) -> Vec<f32> {
        let mut values = Sample.defaults(&testing::image());
        for (id, (value, _)) in ["grain", "bias"].into_iter().zip(grain_and_bias) {
            values.set(id, value.clone());
        }
        Sample.view("pair", &values, &testing::image()).unwrap()
    }

    /// Grain and bias for the pair's `coordinates`, the tool's inverse of its view.
    fn unviewed(coordinates: [f32; 2]) -> [ControlValue; 2] {
        let values = Sample
            .unview("pair", &coordinates, &testing::image())
            .unwrap();
        ["grain", "bias"].map(|id| values.get(id).unwrap().clone())
    }

    #[test]
    fn a_coordinate_s_drag_writes_its_view_s_controls_as_one_change_holding_the_others() {
        let path = scratch("view");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        // Untouched, grain 0 and bias 100: their sum 100, their difference −100.
        assert_eq!(
            pair(values(&opened)),
            [(100.0, 100.0, None), (-100.0, -100.0, None)]
        );

        // The difference, the sum held at 100; then a drag of the sum, the difference held.
        driven.run([set("difference", ControlValue::Number(-40.3), false)]);
        for sum in [101.7, 103.1, 104.9] {
            let events = driven.run([set("sum", ControlValue::Number(sum), false)]);
            assert_eq!(coordinate(values(&events), "difference").value, -40.3);
        }
        assert!(driven.writes().is_empty(), "nothing saved until done");
        let events = driven.run([set("sum", ControlValue::Number(110.1), true)]);
        let shown = values(&events);
        // Grain and bias are what the tool's inverse gives the sum and the difference
        // held, each kept, as though the drag had been one step.
        let [grain, bias] = unviewed([110.1, -40.3]);
        let kept = Some(Mark::Kept);
        assert_eq!(grain_and_bias(shown), [(grain.clone(), kept), (bias, kept)]);
        assert_eq!(pair(shown), [(110.1, 100.0, kept), (-40.3, -100.0, kept)]);
        // The tool's view of them gives the difference back only to a rounding: the
        // session's hold is what keeps it exact.
        assert_ne!(viewed(&grain_and_bias(shown))[1], -40.3);
        // One change, saved once, rendering what the binding derives.
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        let ControlValue::Number(strength) = grain else {
            unreachable!()
        };
        let grain = [("grain", "strength", Value::Float(strength))];
        assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &["grain"], &grain));
        remove(&path);
    }

    #[test]
    fn another_change_to_a_view_s_controls_drops_its_held_coordinates() {
        let path = scratch("view-dropped");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        for other in [
            set("grain", ControlValue::Number(30.0), true),
            apply("grainy"),
            reset("bias"),
        ] {
            driven.run([
                Command::Reset,
                set("difference", ControlValue::Number(-40.3), true),
            ]);
            // A change to grain or bias but through the pair: the coordinates are the
            // tool's view of the values again, ...
            let events = driven.run([other.clone()]);
            let viewed = viewed(&grain_and_bias(values(&events)));
            let shown = pair(values(&events)).map(|(value, ..)| value);
            assert_eq!(shown[..], viewed[..], "{other:?}");
            assert_ne!(shown[1], -40.3, "{other:?}");
            // ... and the next coordinate set starts from them.
            let events = driven.run([set("sum", ControlValue::Number(101.7), true)]);
            let [grain, bias] = unviewed([101.7, viewed[1]]);
            let kept = Some(Mark::Kept);
            assert_eq!(
                grain_and_bias(values(&events)),
                [(grain, kept), (bias, kept)],
                "{other:?}"
            );
        }
        // The last change saved before the folder goes.
        driven.writes();
        remove(&path);
    }

    #[test]
    fn a_coordinate_resets_holding_the_others_and_all_back_leave_the_tool_untouched() {
        let path = scratch("view-reset");
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        // Untouched, a reset changes nothing: no frame, no file.
        let events = driven.run([reset("sum"), reset("difference")]);
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert!(driven.writes().is_empty());

        let moved = [
            set("difference", ControlValue::Number(-40.0), false),
            set("sum", ControlValue::Number(120.0), true),
        ];
        let kept = Some(Mark::Kept);
        driven.run(moved.clone());
        // The sum back to its default, the difference held: grain and bias written, kept.
        let events = driven.run([reset("sum")]);
        let shown = values(&events);
        assert_eq!(pair(shown), [(100.0, 100.0, kept), (-40.0, -100.0, kept)]);
        let [grain, bias] = unviewed([100.0, -40.0]);
        assert_eq!(grain_and_bias(shown), [(grain, kept), (bias, kept)]);
        // The difference back too: grain and bias are untouched again, values and marks.
        let events = driven.run([reset("difference")]);
        let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
        assert_eq!(edit(&driven), Edit::default());
        assert!(frame(&driven.gpu, &events) == untouched);
        assert!(!values(&events).edited);
        assert_eq!(
            pair(values(&events)),
            [(100.0, 100.0, None), (-100.0, -100.0, None)]
        );

        // Both in one batch, then the tool's own reset: the same.
        driven.run(moved.clone());
        let events = driven.run([reset("sum"), reset("difference")]);
        assert_eq!(edit(&driven), Edit::default());
        assert!(frame(&driven.gpu, &events) == untouched);
        driven.run(moved);
        let events = driven.run([Command::ResetTool {
            tool: "sample".to_owned(),
        }]);
        assert_eq!(edit(&driven), Edit::default());
        assert_eq!(
            pair(values(&events)),
            [(100.0, 100.0, None), (-100.0, -100.0, None)]
        );
        // The last change saved before the folder goes.
        driven.writes();
        remove(&path);
    }

    #[test]
    fn a_coordinate_outside_its_range_or_putting_a_control_outside_its_own_is_refused() {
        let path = scratch("view-refused");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        // Grain 40, bias 80.
        driven.run([
            set("difference", ControlValue::Number(-40.0), false),
            set("sum", ControlValue::Number(120.0), true),
        ]);
        driven.writes();
        let events = driven.run([
            set("sum", ControlValue::Number(250.0), true),
            set("sum", ControlValue::Bool(true), true),
            // Bias at 115 %.
            set("sum", ControlValue::Number(190.0), true),
            // The difference back to its default while the sum is off its own: bias at
            // 110 %.
            reset("difference"),
            set("ratio", ControlValue::Number(1.0), true),
        ]);
        let failures = failures(&events);
        assert!(
            matches!(
                failures[..],
                [
                    SessionError::Edit(EditError::Control {
                        source: ControlError::OutOfRange { control: "sum", .. },
                        ..
                    }),
                    SessionError::Edit(EditError::Control {
                        source: ControlError::WrongKind { control: "sum", .. },
                        ..
                    }),
                    SessionError::Edit(EditError::Coordinate {
                        coordinate: "sum",
                        source: ControlError::OutOfRange {
                            control: "bias",
                            ..
                        },
                        ..
                    }),
                    SessionError::Edit(EditError::Coordinate {
                        coordinate: "difference",
                        source: ControlError::OutOfRange {
                            control: "bias",
                            ..
                        },
                        ..
                    }),
                    SessionError::Edit(EditError::UnknownControl { .. }),
                ]
            ),
            "{failures:?}"
        );
        // Nothing changed: no frame, no write, the values as they were.
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert!(driven.writes().is_empty());
        let kept = Some(Mark::Kept);
        let shown = values(&events);
        assert_eq!(pair(shown), [(120.0, 100.0, kept), (-40.0, -100.0, kept)]);
        let [grain, bias] = unviewed([120.0, -40.0]);
        assert_eq!(grain_and_bias(shown), [(grain, kept), (bias, kept)]);
        remove(&path);
    }

    #[test]
    fn keeping_a_coordinate_keeps_its_view_s_controls() {
        let path = scratch("view-kept");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let keep = |control: &str, kept| Command::Keep {
            tool: "sample".to_owned(),
            control: control.to_owned(),
            kept,
        };
        let events = driven.run([keep("sum", true)]);
        let kept = Some(Mark::Kept);
        // Held at their defaults, grain 0 and bias 100.
        assert_eq!(
            grain_and_bias(values(&events)),
            [
                (ControlValue::Number(0.0), kept),
                (ControlValue::Number(100.0), kept)
            ]
        );
        assert_eq!(
            pair(values(&events)),
            [(100.0, 100.0, kept), (-100.0, -100.0, kept)]
        );
        // A mark changes no pixel, and saves.
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert_eq!(written(&driven.writes()).len(), 1);
        let events = driven.run([keep("difference", false)]);
        assert_eq!(pair(values(&events))[0].2, None);
        assert_eq!(driven.engine.open.as_ref().unwrap().edit, Edit::default());
        // Set to the value it has, a coordinate writes no value but keeps the controls,
        // as setting a control keeps it.
        driven.run([set("sum", ControlValue::Number(100.0), true)]);
        let values_of = driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .edit
            .tool("sample")
            .cloned();
        let values_of = values_of.expect("the pair's controls kept");
        assert_eq!(
            (values_of.get("grain"), values_of.mark("grain")),
            (None, kept)
        );
        assert_eq!(
            (values_of.get("bias"), values_of.mark("bias")),
            (None, kept)
        );
        // One of its controls kept, the other released: the pair's mark is none.
        let events = driven.run([keep("bias", false)]);
        assert_eq!(pair(values(&events))[1].2, None);
        // The last change saved before the folder goes.
        driven.writes();
        remove(&path);
    }

    /// A tool whose availability rule and warning check panic, as a tool's bug may make
    /// them, with an action at a line's end and a warning at its slider's (decision 107).
    struct Unruly;

    static UNRULY: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "unruly",
            tabs: &[Tab {
                id: None,
                rows: &[
                    Row::Slider(Slider::new("amount").end(apertrust_tools::End::Warning("odd"))),
                    Row::Line {
                        start: apertrust_tools::LineStart::None,
                        readout: None,
                        end: &[apertrust_tools::End::Action(apertrust_tools::ActionEnd {
                            id: "act",
                            face: apertrust_tools::Face::Text,
                            menu: &[],
                            reads: &[],
                            unported: false,
                        })],
                    },
                ],
            }],
            ..BRITTLE.tool
        },
        preset_rows: &[],
        views: &[],
        ..BRITTLE
    };

    impl ProcessingTool for Unruly {
        fn definition(&self) -> &'static ProcessingDefinition {
            &UNRULY
        }

        fn owns(&self) -> &'static [Owned] {
            &[]
        }

        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }

        fn available(&self, _: &str, _: &Controls, _: &ImageContext) -> bool {
            panic!("a bug in the rule");
        }

        fn warning(&self, _: &str, _: &Controls, _: &ImageContext) -> bool {
            panic!("a bug in the check");
        }
    }

    /// A tool's actions and warnings are reported with its state; where its rule panics,
    /// each ported action reads available while the photo takes edits, where its check
    /// panics each warning reads off, and the log says so once for the photo, though the
    /// values are reported again.
    #[test]
    fn an_action_whose_tool_s_rule_panics_reads_available_and_is_warned_of_once() {
        let path = scratch("unruly");
        let mut driven = Driven::new(&[&Sample, &Unruly]);
        let events = driven.open(&path);
        let unruly = &values(&events).tools[1];
        let act = ActionState {
            id: "act",
            available: true,
        };
        assert_eq!(unruly.actions, std::slice::from_ref(&act));
        let events = driven.run([set("grain", ControlValue::Number(20.0), true)]);
        assert_eq!(values(&events).tools[1].actions, [act]);
        let off = WarningState {
            id: "odd",
            on: false,
        };
        assert_eq!(values(&events).tools[1].warnings, [off]);
        let open = driven.engine.open.as_ref().expect("the photo is open");
        assert_eq!(open.actions_failed, BTreeSet::from(["unruly"]));
        assert_eq!(open.warnings_failed, BTreeSet::from(["unruly"]));
        remove(&path);
    }

    /// AgX's actions are reported with its state on a photo, each by its rule, and follow
    /// a `SetControl` of Reverse all: Set from above can run only while it is off.
    #[test]
    fn agx_s_actions_follow_reverse_all() {
        use apertrust_tools::processing::agx::Agx;
        let path = scratch("agx-actions");
        let mut driven = Driven::new(&[&Agx]);
        let available = |values: &Values, id: &str| -> bool {
            let found = (values.tools[0].actions.iter()).find(|action| action.id == id);
            found.unwrap_or_else(|| panic!("{id}")).available
        };
        let events = driven.open(&path);
        // On the photo, each action ported can run, Set from above among them.
        for end in Agx.definition().action_ends() {
            let (id, unported) = (end.id, end.unported);
            assert_eq!(available(values(&events), id), !unported, "{id}");
        }
        let reverse = |on| Command::SetControl {
            tool: "agx".to_owned(),
            control: "completely_reverse_primaries".to_owned(),
            value: ControlValue::Bool(on),
            done: true,
        };
        let events = driven.run([reverse(true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert!(!available(values(&events), "set_from_above"));
        let events = driven.run([reverse(false)]);
        assert!(available(values(&events), "set_from_above"));
        // The toe's and the shoulder's warnings, off at the defaults, on as Contrast falls.
        let warned = |values: &Values| -> Vec<(&'static str, bool)> {
            (values.tools[0].warnings.iter())
                .map(|warning| (warning.id, warning.on))
                .collect()
        };
        assert_eq!(
            warned(values(&events)),
            [("shoulder", false), ("toe", false)]
        );
        let events = driven.run([Command::SetControl {
            tool: "agx".to_owned(),
            control: "curve_contrast_around_pivot".to_owned(),
            value: ControlValue::Number(0.5),
            done: true,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let mut contrast = Agx.definition().defaults();
        contrast.set("curve_contrast_around_pivot", ControlValue::Number(0.5));
        let image = &driven.engine.open.as_ref().unwrap().image;
        let expected: Vec<(&str, bool)> = ["shoulder", "toe"]
            .map(|id| (id, Agx.warning(id, &contrast, image)))
            .to_vec();
        assert_eq!(warned(values(&events)), expected);
        assert!(expected.iter().any(|(_, on)| *on));
        remove(&path);
    }

    /// A preset row whose options panic, and a lossless view whose coordinates do, as a
    /// tool's bug may make them.
    struct Brittle;

    static BRITTLE: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "brittle",
            tabs: &[Tab {
                id: None,
                rows: &[
                    Row::Preset {
                        preset: "look",
                        style: ChoiceStyle::List,
                    },
                    Row::Slider(Slider::new("amount")),
                    Row::Slider(Slider::new("percent")),
                ],
            }],
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        version: 1,
        layers: false,
        auto: false,
        switched: false,
        always_on: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls: &[Control {
            id: "amount",
            kind: ControlKind::Number {
                min: 0.0,
                max: 1.0,
                step: 0.01,
                default: 0.0,
            },
            unit: None,
            unported: false,
        }],
        preset_rows: &[PresetRow {
            id: "look",
            options: &["full"],
            controls: &["amount"],
            pickers: &[],
        }],
        views: &[View {
            id: "scaled",
            controls: &["amount"],
            coordinates: &[Coordinate {
                id: "percent",
                min: 0.0,
                max: 100.0,
                step: 1.0,
                unit: None,
            }],
        }],
        pickers: &[],
        facts: None,
    };

    impl ProcessingTool for Brittle {
        fn definition(&self) -> &'static ProcessingDefinition {
            &BRITTLE
        }

        fn owns(&self) -> &'static [Owned] {
            &[]
        }

        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }

        fn preset(&self, _: &str, _: &str, _: &ImageContext) -> Option<Controls> {
            panic!("a bug in the look");
        }

        fn view(&self, _: &str, _: &Controls, _: &ImageContext) -> Option<Vec<f32>> {
            panic!("a bug in the view");
        }
    }

    #[test]
    fn a_preset_row_whose_tool_panics_reads_custom_and_refuses_its_options() {
        let path = scratch("brittle");
        let mut driven = Driven::new(&[&Sample, &Brittle]);
        let events = driven.open(&path);
        let brittle = &values(&events).tools[1];
        let state = PresetState {
            preset: "look",
            matching: None,
            available: Vec::new(),
        };
        assert_eq!(brittle.presets, [state]);
        let events = driven.run([
            Command::ApplyPreset {
                tool: "brittle".to_owned(),
                preset: "look".to_owned(),
                option: "full".to_owned(),
            },
            set("grain", ControlValue::Number(20.0), true),
        ]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::PresetFailed {
                    tool: "brittle",
                    preset: "look",
                    option: "full",
                    message,
                })] if message == "a bug in the look"
            ),
            "{events:?}"
        );
        // The photo stays open, and the rest of the edit renders.
        assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
        // Warned of once for the photo, though the values were reported twice.
        let open = driven.engine.open.as_ref().expect("the photo is open");
        assert_eq!(open.presets_failed, BTreeSet::from(["brittle"]));
        remove(&path);
    }

    #[test]
    fn a_view_whose_tool_panics_is_left_out_and_refuses_its_coordinates() {
        let path = scratch("brittle-view");
        let mut driven = Driven::new(&[&Sample, &Brittle]);
        let events = driven.open(&path);
        let tools = &values(&events).tools;
        assert!(tools[1].views.is_empty());
        assert_eq!(tools[0].views.len(), 2, "Sample's pair still shows");
        let events = driven.run([
            Command::SetControl {
                tool: "brittle".to_owned(),
                control: "percent".to_owned(),
                value: ControlValue::Number(50.0),
                done: true,
            },
            set("grain", ControlValue::Number(20.0), true),
        ]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::ViewFailed {
                    tool: "brittle",
                    view: "scaled",
                    message,
                })] if message == "a bug in the view"
            ),
            "{events:?}"
        );
        // The photo stays open, the rest of the edit renders, and the warning came once.
        assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
        let open = driven.engine.open.as_ref().expect("the photo is open");
        assert_eq!(open.views_failed, BTreeSet::from(["brittle"]));
        // The last change saved before the folder goes.
        driven.writes();
        remove(&path);
    }

    /// Colour calibration's CAT tab (decision 27): choosing daylight writes the light it
    /// describes into `x` and `y`, kept, in the same change, rendered and saved once, and
    /// hue and chroma follow; the temperature it reads is the stored one.
    #[test]
    fn a_control_s_follow_writes_are_one_change_with_it() {
        use apertrust_color::illuminants::{self, Illuminant};
        use apertrust_tools::processing::colour_calibration::ColourCalibration;
        let path = scratch("follow");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&ColourCalibration]);
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let shown = |values: &Values, id: &str| {
            let state = control(values, "channelmixerrgb", id);
            (state.value.clone(), state.mark)
        };
        let number = |values: &Values, id: &str| match shown(values, id).0 {
            ControlValue::Number(value) => value,
            other => panic!("{id}: {other:?}"),
        };
        let temperature = number(values(&opened), "temperature");
        let events = driven.run([Command::SetControl {
            tool: "channelmixerrgb".to_owned(),
            control: "illuminant".to_owned(),
            value: ControlValue::Choice(2),
            done: true,
        }]);
        let daylight = values(&events);
        let [x, y] = illuminants::illuminant_to_xy(Illuminant::D, temperature, 2, 4, None).unwrap();
        assert_eq!(
            shown(daylight, "x"),
            (ControlValue::Number(x), Some(Mark::Kept))
        );
        assert_eq!(
            shown(daylight, "y"),
            (ControlValue::Number(y), Some(Mark::Kept))
        );
        // Daylight reads the temperature, which it leaves as it was.
        assert_eq!(shown(daylight, "temperature").1, None);
        assert_eq!(number(daylight, "temperature"), temperature);
        // Hue and chroma, a view of x and y, follow.
        let views = &daylight.tools[0].views;
        let viewed = ColourCalibration.view(
            "hue_chroma",
            &{
                let mut values = ColourCalibration.defaults(&testing::image());
                values.set("x", ControlValue::Number(x));
                values.set("y", ControlValue::Number(y));
                values
            },
            &testing::image(),
        );
        let reported: Vec<f32> = views.iter().map(|c| c.value).collect();
        assert_eq!(Some(reported), viewed);
        // One change: one frame, the photo's daylight, and one write.
        assert!(frame(&driven.gpu, &events) != untouched);
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        // As shot in camera forces CAT16: the adaptation is reported unavailable while it is
        // chosen (decision 30), and available again once it is left.
        assert!(control(daylight, "channelmixerrgb", "adaptation").available);
        let choose = |option| Command::SetControl {
            tool: "channelmixerrgb".to_owned(),
            control: "illuminant".to_owned(),
            value: ControlValue::Choice(option),
            done: true,
        };
        let events = driven.run([choose(8)]);
        assert!(!control(values(&events), "channelmixerrgb", "adaptation").available);
        let events = driven.run([choose(7)]);
        assert!(control(values(&events), "channelmixerrgb", "adaptation").available);
        driven.writes();
        remove(&path);
    }

    /// `testing::image`'s photo with no colour matrix, as a camera darktable lacks one for.
    fn synthetic_without_a_matrix(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
        let (mut metadata, mosaic) = synthetic(path)?;
        if let Some(camera) = metadata.image.camera.as_mut() {
            camera.xyz_to_camera = None;
        }
        Ok((metadata, mosaic))
    }

    /// White balance (decision 27): the photo carries its image context; a coefficient set
    /// writes user modified, kept, in the same change, as darktable's `gui_changed`; a
    /// Settings option writes its values as they are, with no follow writes, as
    /// `_preset_tune_callback`; and temperature and tint are unavailable on a camera with no
    /// colour matrix, the coefficients still live.
    #[test]
    fn a_white_balance_coefficient_writes_user_modified_and_a_setting_writes_none() {
        use apertrust_tools::processing::white_balance::{self, WhiteBalance};
        let path = scratch("white-balance");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&WhiteBalance]);
        let opened = driven.open(&path);
        assert!(
            matches!(opened.first(), Some(Event::Opened(photo)) if *photo.image == testing::image())
        );
        let settings = |values: &Values| {
            let tool = &values.tools[0];
            let row = tool.presets.iter().find(|p| p.preset == "settings");
            (
                row.unwrap().matching,
                control(values, "temperature", "preset").value.clone(),
                control(values, "temperature", "preset").mark,
            )
        };
        let preset = |option| {
            let index = white_balance::SETTINGS.iter().position(|o| *o == option);
            ControlValue::Choice(index.unwrap() as u32)
        };
        assert_eq!(
            settings(values(&opened)),
            (Some("d65_late"), preset("d65_late"), None)
        );
        let views = &values(&opened).tools[0].views;
        assert!(
            views.len() == 2 && views.iter().all(|c| c.available),
            "{views:?}"
        );

        let events = driven.run([Command::SetControl {
            tool: "temperature".to_owned(),
            control: "red".to_owned(),
            value: ControlValue::Number(2.5),
            done: true,
        }]);
        assert_eq!(
            settings(values(&events)),
            (Some("user"), preset("user"), Some(Mark::Kept))
        );
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);

        // Camera reference writes the camera's D65 coefficients, which a follow write
        // would have turned into user modified.
        let events = driven.run([Command::ApplyPreset {
            tool: "temperature".to_owned(),
            preset: "settings".to_owned(),
            option: "d65".to_owned(),
        }]);
        assert_eq!(
            settings(values(&events)),
            (Some("d65"), preset("d65"), Some(Mark::Kept))
        );
        driven.writes();
        remove(&path);

        let path = scratch("white-balance-no-matrix");
        driven.engine.load = loading(synthetic_without_a_matrix);
        let opened = driven.open(&path);
        let values = values(&opened);
        assert_eq!(settings(values), (Some("as_shot"), preset("as_shot"), None));
        let views = &values.tools[0].views;
        assert!(
            views.len() == 2 && views.iter().all(|c| !c.available),
            "{views:?}"
        );
        assert!(control(values, "temperature", "red").available);
        driven.writes();
        remove(&path);
    }

    /// White balance's user modified writes back the coefficients the session remembers
    /// for the photo, darktable's `mod_coeff` (decision 27): a move's, past another option;
    /// the photo's as it opens with user-modified coefficients; and after Undo past a move,
    /// the coefficients the redraw reads, as darktable's `gui_update` sets the memory once
    /// it is set.
    #[test]
    fn white_balance_s_user_modified_writes_back_the_coefficients_the_session_remembers() {
        use apertrust_tools::processing::white_balance::{SETTINGS, WhiteBalance};
        let path = scratch("white-balance-user");
        let mut driven = Driven::new(&[&WhiteBalance]);
        let opened = driven.open(&path);
        let as_shot =
            ["red", "blue"].map(|id| control(values(&opened), "temperature", id).value.clone());
        let user = ControlValue::Choice(SETTINGS.iter().position(|o| *o == "user").unwrap() as u32);
        let settings = |values: &Values| {
            let row = values.tools[0]
                .presets
                .iter()
                .find(|p| p.preset == "settings");
            row.unwrap().clone()
        };
        assert!(settings(values(&opened)).available.contains(&"user"));
        let set = |id: &str, value: f32| Command::SetControl {
            tool: "temperature".to_owned(),
            control: id.to_owned(),
            value: ControlValue::Number(value),
            done: true,
        };
        let apply = |option: &str| Command::ApplyPreset {
            tool: "temperature".to_owned(),
            preset: "settings".to_owned(),
            option: option.to_owned(),
        };
        let coefficients = |events: &[Event]| {
            ["red", "blue"].map(|id| control(values(events), "temperature", id).value.clone())
        };
        let number = ControlValue::Number;

        // A move, then as shot, then user modified: the move's coefficients back.
        driven.run([set("red", 2.5)]);
        driven.run([apply("as_shot")]);
        let events = driven.run([apply("user")]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);
        assert_eq!(
            control(values(&events), "temperature", "preset").value,
            user
        );
        assert_eq!(settings(values(&events)).matching, Some("user"));

        // Reopened with those coefficients, user modified gives them, the photo's own.
        driven.open(&scratch("white-balance-user-other"));
        driven.writes();
        driven.open(&path);
        driven.run([apply("as_shot")]);
        let events = driven.run([apply("user")]);
        assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);

        // Undo past a move: the redraw sets the memory to what the edit holds then.
        driven.run([set("blue", 2.0)]);
        let undone = driven.run([Command::Undo]);
        assert_eq!(coefficients(&undone), [number(2.5), as_shot[1].clone()]);
        driven.run([apply("as_shot")]);
        let events = driven.run([apply("user")]);
        assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);

        // A refused `Step` and a cancelled gesture leave the memory as it was.
        let refused = driven.run([Command::Step {
            source: crate::history::StepSource::You,
            note: None,
            commands: vec![set("red", 3.0), set("nothing", 1.0)],
        }]);
        assert_eq!(failures(&refused).len(), 1, "{refused:?}");
        driven.run([Command::SetControl {
            tool: "temperature".to_owned(),
            control: "red".to_owned(),
            value: number(4.0),
            done: false,
        }]);
        driven.run([Command::CancelGesture {
            tool: "temperature".to_owned(),
        }]);
        driven.run([apply("as_shot")]);
        let events = driven.run([apply("user")]);
        assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);
        driven.writes();
        remove(&path);
    }

    /// darktable's reset runs `reload_defaults`, then `gui_update` (`imageop.c:2329-2336`):
    /// once the memory is set, a reset of White balance, or of the edit, leaves the as-shot
    /// coefficients there, which user modified then writes back.
    #[test]
    fn a_reset_sets_white_balance_s_memory_to_what_it_leaves() {
        use apertrust_tools::processing::white_balance::WhiteBalance;
        let path = scratch("white-balance-user-reset");
        let mut driven = Driven::new(&[&WhiteBalance]);
        let opened = driven.open(&path);
        let red = |events: &[Event]| control(values(events), "temperature", "red").value.clone();
        let as_shot = red(&opened);
        let user = || Command::ApplyPreset {
            tool: "temperature".to_owned(),
            preset: "settings".to_owned(),
            option: "user".to_owned(),
        };
        let resets = [
            Command::ResetTool {
                tool: "temperature".to_owned(),
            },
            Command::Reset,
        ];
        for reset in resets {
            driven.run([Command::SetControl {
                tool: "temperature".to_owned(),
                control: "red".to_owned(),
                value: ControlValue::Number(2.5),
                done: true,
            }]);
            let events = driven.run([reset.clone()]);
            assert_eq!(red(&events), as_shot, "{reset:?}");
            let events = driven.run([user()]);
            assert!(failures(&events).is_empty(), "{events:?}");
            assert_eq!(red(&events), as_shot, "{reset:?}");
        }
        driven.writes();
        remove(&path);
    }

    /// A newer file taken in during a gesture on White balance rebases the edit the cancel
    /// puts back, and the memory it puts back with it follows that edit, redrawn: blue
    /// moved, so the memory is set; another program's red of 2.5 found by an Exposure
    /// change's write and taken in during a drag of red; the drag cancelled, then user
    /// modified gives the 2.5 the restored edit holds.
    #[test]
    fn a_cancel_after_a_take_in_puts_back_the_memory_of_the_rebased_edit() {
        use apertrust_tools::processing::exposure::Exposure;
        use apertrust_tools::processing::white_balance::WhiteBalance;

        use crate::history::{Change, StepSource};
        const TOOLS: &[&dyn ProcessingTool] = &[&WhiteBalance, &Exposure];
        let path = scratch("white-balance-user-cancel-newer");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(TOOLS);
        driven.open(&path);
        // A first change, so the file holds the history the newer one extends.
        let blue = |value: f32| Command::SetControl {
            tool: "temperature".to_owned(),
            control: "blue".to_owned(),
            value: ControlValue::Number(value),
            done: true,
        };
        driven.run([blue(1.6)]);
        driven.writes();

        // Another program's step a minute on: red at 2.5.
        let open = driven.engine.open.as_ref().unwrap();
        let mut theirs = open.history.log().clone();
        let mut clocks = open.history.clocks().to_vec();
        let last = theirs.steps().last().unwrap().clock.when;
        let clock = Clock::at(last + 60_000, None, "00000000".parse().unwrap());
        let fold = theirs.fold();
        let mut newer = fold.clone();
        let red = ControlValue::Number(2.5);
        let image = testing::image();
        (newer.set_control(&WhiteBalance, "red", red.clone(), &image)).unwrap();
        let changes = Change::between(&fold, &newer, &[]);
        theirs.add_change(changes, StepSource::You, None, None, clock);
        clocks.push(clock);
        let file = sidecar::Edits::new("");
        let tools = (OPERATIONS, TOOLS);
        sidecar::write_log(&sidecar, &file, &theirs, &clocks, tools, "cli").unwrap();

        // A change of Exposure, whose write finds that file, then a drag of red begun
        // before the file is taken in.
        driven.run([Command::SetControl {
            tool: "exposure".to_owned(),
            control: "exposure".to_owned(),
            value: ControlValue::Number(0.5),
            done: true,
        }]);
        driven.run([Command::SetControl {
            tool: "temperature".to_owned(),
            control: "red".to_owned(),
            value: ControlValue::Number(3.0),
            done: false,
        }]);
        driven.writes();
        let taken = driven.engine.newer_file(false);
        assert!(failures(&taken).is_empty(), "{taken:?}");
        assert!(driven.engine.open.as_ref().unwrap().gesture.is_some());

        // The drag cancelled: the newer red, and user modified gives it back.
        let events = driven.run([Command::CancelGesture {
            tool: "temperature".to_owned(),
        }]);
        assert_eq!(control(values(&events), "temperature", "red").value, red);
        let apply = |option: &str| Command::ApplyPreset {
            tool: "temperature".to_owned(),
            preset: "settings".to_owned(),
            option: option.to_owned(),
        };
        driven.run([apply("as_shot")]);
        let events = driven.run([apply("user")]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(control(values(&events), "temperature", "red").value, red);
        driven.writes();
        remove(&path);
    }

    #[test]
    fn a_follow_write_its_tool_gets_wrong_refuses_the_change() {
        use apertrust_tools::testing::{Follow, Following};
        let path = scratch("follow-wrong");
        let mut driven = Driven::new(&[&Following(Follow::OutOfRange)]);
        driven.open(&path);
        driven.writes();
        let events = driven.run([set("grain", ControlValue::Number(60.0), true)]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Edit(EditError::FollowFailed {
                    tool: "sample",
                    control: "grain",
                    ..
                })]
            ),
            "{events:?}"
        );
        // Nothing changed: no frame, no write, the grain as it was.
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert!(driven.writes().is_empty());
        let grain = control(values(&events), "sample", "grain");
        assert_eq!(
            (&grain.value, grain.mark),
            (&ControlValue::Number(0.0), None)
        );
        remove(&path);
    }

    /// [`Sample`] whose grain writes its size as [`testing::Following`]'s does: follow
    /// writes, a range that clamps (coarseness up to 100 % plus the bias) and a lossless
    /// view on one tool, for the tests of a gesture's cancel.
    struct Followed;

    impl ProcessingTool for Followed {
        fn definition(&self) -> &'static ProcessingDefinition {
            Sample.definition()
        }

        fn owns(&self) -> &'static [Owned] {
            Sample.owns()
        }

        fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
            Sample.bind(values, image, base)
        }

        fn available(&self, control: &str, values: &Controls, image: &ImageContext) -> bool {
            Sample.available(control, values, image)
        }

        fn range(&self, control: &str, values: &Controls) -> Option<Range> {
            Sample.range(control, values)
        }

        fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
            Sample.options(control, image)
        }

        fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
            Sample.preset(preset, option, image)
        }

        fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
            Sample.view(view, values, image)
        }

        fn unview(
            &self,
            view: &str,
            coordinates: &[f32],
            image: &ImageContext,
        ) -> Option<Controls> {
            Sample.unview(view, coordinates, image)
        }

        fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
            testing::Following(testing::Follow::Size).follow(control, values, image)
        }
    }

    fn cancel() -> Command {
        Command::CancelGesture {
            tool: "sample".to_owned(),
        }
    }

    /// The values as reported, but for how many commands they include.
    fn reported(values: &Values) -> Values {
        Values {
            through: 0,
            ..values.clone()
        }
    }

    /// The open photo's edit.
    fn edit_of(driven: &Driven) -> Edit {
        driven
            .engine
            .open
            .as_ref()
            .expect("a photo open")
            .edit
            .clone()
    }

    /// A slider popup's cancel (decision 42): a drag of several `done: false` changes on
    /// one tool, with a change to another of its controls, follow writes and a clamp, is
    /// put back exactly, every value and mark and the coordinate the pair held, and the
    /// frame before it renders again. It is no history step and leaves nothing to write:
    /// the writer reports it saved with the cancel's number and writes nothing, neither
    /// then nor as the photo closes.
    #[test]
    fn a_cancelled_gesture_puts_its_tool_back_as_it_was_and_writes_nothing() {
        let path = scratch("cancel");
        let other = scratch("cancel-other");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Followed]);
        driven.open(&path);
        // Coarseness at 150 %, then the difference at −40.3 %, the sum held at 100 %:
        // grain at 29.85 %, which makes the size fine, and bias at 70.15 %.
        driven.run([set("coarseness", ControlValue::Number(150.0), true)]);
        let events = driven.run([set("difference", ControlValue::Number(-40.3), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let before = values(&events).clone();
        assert_eq!(
            control(&before, "sample", "size").value,
            ControlValue::Choice(0)
        );
        let shown = frame(&driven.gpu, &events);
        let edit = edit_of(&driven);
        driven.writes();
        // The file's bytes and modified time show whether anything writes it again; taken
        // away, it would be another program's change, which the session takes in.
        let file = written_file(&sidecar);

        // Brightness, then the difference up, the sum held: grain over 50 %, which makes
        // the size coarse, and bias down to 35 %, which clamps coarseness to 135 %.
        let mut events = Vec::new();
        for step in [
            set("brightness", ControlValue::Number(0.5), false),
            set("difference", ControlValue::Number(-10.0), false),
            set("difference", ControlValue::Number(20.0), false),
            set("difference", ControlValue::Number(30.0), false),
        ] {
            events = driven.run([step]);
            assert!(failures(&events).is_empty(), "{events:?}");
        }
        let dragged = values(&events);
        let shown_as = |values: &Values, id: &str| {
            let state = control(values, "sample", id);
            (state.value.clone(), state.mark)
        };
        let kept = Some(Mark::Kept);
        assert_eq!(shown_as(dragged, "size"), (ControlValue::Choice(2), kept));
        assert_eq!(
            shown_as(dragged, "coarseness"),
            (ControlValue::Number(135.0), kept)
        );
        assert_eq!(
            shown_as(dragged, "brightness"),
            (ControlValue::Number(0.5), kept)
        );

        let events = driven.run([cancel()]);
        let through = driven.engine.applied;
        assert!(failures(&events).is_empty(), "{events:?}");
        let cancelled = values(&events);
        assert_eq!(reported(cancelled), reported(&before));
        assert_eq!(cancelled.through, through);
        // The difference as the pair held it, where the tool's view of grain and bias
        // rounds it.
        assert_eq!(coordinate(cancelled, "difference").value, -40.3);
        assert_ne!(viewed(&grain_and_bias(cancelled))[1], -40.3);
        assert_eq!(edit_of(&driven), edit);
        assert!(frame(&driven.gpu, &events) == shown);
        let writes = driven.writes();
        assert!(
            matches!(&writes[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through),
            "{writes:?}"
        );
        assert_eq!(written_file(&sidecar), file, "the edit was written");
        driven.open(&other);
        assert!(driven.writes().is_empty());
        assert_eq!(
            written_file(&sidecar),
            file,
            "the edit was written as the photo closed"
        );
        remove(&path);
        remove(&other);
    }

    /// Where the batch that completed a change began the gesture too, the writer is handed
    /// the log, which holds no change of the gesture, whether that completed change changed
    /// the edit or not: the cancel puts back the edit the file holds, reported saved.
    #[test]
    fn a_cancel_writes_back_the_edit_where_the_writer_was_handed_part_of_its_gesture() {
        let path = scratch("cancel-handed");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let grain = |sidecar: &Path| {
            let read = sidecar::read(sidecar, OPERATIONS, &[&Sample], &[]).unwrap();
            read.edit.tool("sample").and_then(|v| v.number("grain"))
        };
        // Grain to 30 %, then again at 30 %, which changes nothing.
        for _ in 0..2 {
            driven.run([
                set("grain", ControlValue::Number(30.0), true),
                set("grain", ControlValue::Number(60.0), false),
            ]);
            driven.writes();
            assert_eq!(grain(&sidecar), Some(30.0));
            driven.run([cancel()]);
            assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
            assert_eq!(grain(&sidecar), Some(30.0));
        }
        remove(&path);
    }

    /// With no gesture under way on the tool it names, a cancel changes nothing: no
    /// frame, no write, the values as they were, and the gesture under way on another
    /// tool still under way. Like every cancel (decision 42), it is reported saved with
    /// its number while the file holds the edit; while the file does not, as after a step
    /// of a gesture or an unowned parameter's `Set`, it is not, and the edit is saved when
    /// it would have been.
    #[test]
    fn a_cancel_with_no_gesture_under_way_on_its_tool_changes_nothing() {
        let path = scratch("cancel-nothing");
        let other = scratch("cancel-nothing-other");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        /// Runs `command`, which changes nothing, and gives what the writer reported.
        fn nothing(driven: &mut Driven, command: Command, before: &Values) -> Vec<Event> {
            let events = driven.run([command]);
            assert!(failures(&events).is_empty(), "{events:?}");
            assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
            assert_eq!(reported(values(&events)), reported(before));
            driven.writes()
        }
        let saved = |driven: &Driven, writes: &[Event]| {
            let through = driven.engine.applied;
            matches!(writes, [Event::Saved { path, through: t }] if *path == sidecar && *t == through)
        };
        // A photo just opened, with no file beside it, then after a completed change, its
        // file taken away to show that nothing writes it again.
        let opened = driven.open(&path);
        let writes = nothing(&mut driven, cancel(), values(&opened));
        assert!(saved(&driven, &writes), "{writes:?}");
        assert!(!sidecar.exists());
        let events = driven.run([set("grain", ControlValue::Number(30.0), true)]);
        driven.writes();
        let file = written_file(&sidecar);
        let writes = nothing(&mut driven, cancel(), values(&events));
        assert!(saved(&driven, &writes), "{writes:?}");
        assert_eq!(written_file(&sidecar), file);
        // Another tool named, while a gesture is under way on this one.
        let events = driven.run([set("grain", ControlValue::Number(60.0), false)]);
        let elsewhere = Command::CancelGesture {
            tool: "other".to_owned(),
        };
        let writes = nothing(&mut driven, elsewhere, values(&events));
        assert!(writes.is_empty(), "{writes:?}");
        let events = driven.run([cancel()]);
        assert_eq!(
            control(values(&events), "sample", "grain").value,
            ControlValue::Number(30.0)
        );
        let writes = driven.writes();
        assert!(saved(&driven, &writes), "{writes:?}");
        assert_eq!(written_file(&sidecar), file);
        // After a `Set`, which only a completed change or the photo's closing saves.
        let events = driven.run([Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(0.01),
        }]);
        let writes = nothing(&mut driven, cancel(), values(&events));
        assert!(writes.is_empty(), "{writes:?}");
        driven.open(&other);
        driven.writes();
        let read = sidecar::read(&sidecar, OPERATIONS, &[&Sample], &[]).unwrap();
        let black = read.edit.params("exposure").and_then(|p| p.get("black"));
        assert_eq!(black, Some(Value::Float(0.01)));
        remove(&path);
        remove(&other);
    }

    /// A gesture that begins with a change no write includes yet, the end of a gesture on
    /// another tool or an unowned parameter's `Set`, starts unsaved: its cancel writes
    /// the log, which holds the other gesture's step but not the `Set`, a change not yet a
    /// step; once another photo opens, the `Set` is a step, and the file holds both.
    #[test]
    fn a_cancel_writes_back_a_change_before_its_gesture_that_no_write_included() {
        let level = Command::SetControl {
            tool: "touchy".to_owned(),
            control: "level".to_owned(),
            value: ControlValue::Number(10.0),
            done: false,
        };
        let black = Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(0.01),
        };
        let held = |edit: &Edit| {
            let level = edit.tool("touchy").and_then(|v| v.number("level"));
            let black = edit.params("exposure").and_then(|p| p.get("black"));
            let grain = edit.tool("sample").and_then(|v| v.number("grain"));
            (level, black, grain)
        };
        let cases = [
            ("level", level, (Some(10.0), None, None), true),
            (
                "black",
                black,
                (None, Some(Value::Float(0.01)), None),
                false,
            ),
        ];
        for (name, first, expected, stepped) in cases {
            let path = scratch(&format!("cancel-unsaved-{name}"));
            let other = scratch(&format!("cancel-unsaved-{name}-other"));
            let sidecar = sidecar::path_for(&path);
            let read = || {
                let read = sidecar::read(&sidecar, OPERATIONS, &[&Sample, &Touchy], &[]);
                read.unwrap_or_else(|e| panic!("{name}: {e}")).edit
            };
            let mut driven = Driven::new(&[&Sample, &Touchy]);
            driven.open(&path);
            driven.run([first]);
            driven.run([set("grain", ControlValue::Number(20.0), false)]);
            driven.run([cancel()]);
            assert_eq!(held(&edit_of(&driven)), expected, "{name}");
            driven.writes();
            let written = if stepped {
                expected
            } else {
                (None, None, None)
            };
            assert_eq!(held(&read()), written, "{name}");
            driven.open(&other);
            driven.writes();
            assert_eq!(held(&read()), expected, "{name}");
            remove(&path);
            remove(&other);
        }
    }

    /// Any other change to the edit ends a gesture as completed (decision 42), so a cancel
    /// after it changes nothing, and a gesture on another tool begins where the first
    /// ended; a resize and the scopes, which change no edit, leave it under way.
    #[test]
    fn another_change_ends_a_gesture_as_completed_but_a_resize_does_not() {
        let path = scratch("cancel-ended");
        let mut driven = Driven::new(&[&Sample, &Touchy]);
        driven.open(&path);
        let level = Command::SetControl {
            tool: "touchy".to_owned(),
            control: "level".to_owned(),
            value: ControlValue::Number(10.0),
            done: false,
        };
        let size = |kept| Command::Keep {
            tool: "sample".to_owned(),
            control: "size".to_owned(),
            kept,
        };
        let others = [
            set("grain", ControlValue::Number(40.0), true),
            reset("size"),
            size(true),
            apply("grainy"),
            Command::ResetTool {
                tool: "sample".to_owned(),
            },
            Command::Set {
                operation: "exposure".to_owned(),
                param: "black".to_owned(),
                value: Value::Float(0.01),
            },
            Command::Reset,
            level,
        ];
        for other in others {
            // Brightness completed, then a gesture on grain.
            driven.run([
                Command::Reset,
                set("brightness", ControlValue::Number(1.0), true),
                set("grain", ControlValue::Number(20.0), false),
            ]);
            driven.run([other.clone()]);
            let ended = edit_of(&driven);
            let events = driven.run([cancel()]);
            assert!(failures(&events).is_empty(), "{other:?}: {events:?}");
            assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
            assert_eq!(edit_of(&driven), ended, "{other:?}");
        }
        // The gesture on Touchy's level began with grain at 20 %, which its cancel keeps.
        driven.run([Command::CancelGesture {
            tool: "touchy".to_owned(),
        }]);
        let edit = edit_of(&driven);
        let sample = edit.tool("sample").unwrap();
        assert_eq!(sample.number("grain"), Some(20.0));
        assert!(edit.tool("touchy").is_none_or(ToolValues::is_empty));

        driven.run([
            Command::Reset,
            set("brightness", ControlValue::Number(1.0), true),
        ]);
        let before = edit_of(&driven);
        driven.run([
            set("grain", ControlValue::Number(20.0), false),
            Command::Resize {
                width: 60,
                height: 60,
            },
            Command::Scopes(None),
        ]);
        driven.run([cancel()]);
        assert_eq!(edit_of(&driven), before);
        driven.writes();
        remove(&path);
    }

    /// A drag of White balance's temperature, a lossless view's coordinate (decisions 2
    /// and 27), cancelled: the coefficients it moved, the user modified its follow writes
    /// made Settings, their marks and the tint it held are as before, the untouched frame
    /// renders again, and no file is written beside the untouched photo, though the writer
    /// reports the cancel saved.
    #[test]
    fn a_cancelled_drag_of_white_balance_s_temperature_leaves_the_photo_untouched() {
        use apertrust_tools::processing::white_balance::WhiteBalance;
        let path = scratch("cancel-white-balance");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&WhiteBalance]);
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let before = values(&opened).clone();
        let coordinate = |values: &Values, id: &str| {
            let views = &values.tools[0].views;
            views.iter().find(|c| c.coordinate == id).unwrap().value
        };
        let settings = |values: &Values| {
            let tool = &values.tools[0];
            let row = tool.presets.iter().find(|p| p.preset == "settings");
            (
                row.unwrap().matching,
                control(values, "temperature", "preset").mark,
            )
        };
        assert_eq!(settings(&before), (Some("d65_late"), None));
        let temperature = coordinate(&before, "temperature");
        let mut events = Vec::new();
        for step in [300.0, 600.0, 900.0] {
            events = driven.run([Command::SetControl {
                tool: "temperature".to_owned(),
                control: "temperature".to_owned(),
                value: ControlValue::Number(temperature - step),
                done: false,
            }]);
            assert!(failures(&events).is_empty(), "{events:?}");
        }
        let dragged = values(&events);
        assert_eq!(settings(dragged), (Some("user"), Some(Mark::Kept)));
        assert_eq!(coordinate(dragged, "tint"), coordinate(&before, "tint"));

        let events = driven.run([Command::CancelGesture {
            tool: "temperature".to_owned(),
        }]);
        let through = driven.engine.applied;
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(reported(values(&events)), reported(&before));
        // Nothing set. The tools darktable's workflow applies, which this session lacks
        // and so gave no default step, the log names not applied.
        assert!(edit_of(&driven).is_empty());
        assert!(frame(&driven.gpu, &events) == untouched);
        let writes = driven.writes();
        assert!(
            matches!(&writes[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through),
            "{writes:?}"
        );
        assert!(!sidecar.exists());
        remove(&path);
    }

    /// A tool whose `available` panics while its `trigger` is on, as a tool's bug may
    /// make it, so a change reaches the bug (decision 30). Its `level` defaults to the
    /// photo's width, which its preset row's one option writes, and `later` is not ported.
    struct Touchy;

    static TOUCHY: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "touchy",
            tabs: &[Tab {
                id: None,
                rows: &[
                    Row::Preset {
                        preset: "look",
                        style: ChoiceStyle::List,
                    },
                    Row::Slider(Slider::new("level")),
                    Row::Toggle {
                        control: "trigger",
                        end: &[],
                    },
                    Row::Toggle {
                        control: "later",
                        end: &[],
                    },
                ],
            }],
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        version: 1,
        layers: false,
        auto: false,
        switched: false,
        always_on: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls: &[
            Control {
                id: "level",
                kind: ControlKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    step: 1.0,
                    default: 0.0,
                },
                unit: None,
                unported: false,
            },
            Control {
                id: "trigger",
                kind: ControlKind::Bool { default: false },
                unit: None,
                unported: false,
            },
            Control {
                id: "later",
                kind: ControlKind::Bool { default: false },
                unit: None,
                unported: true,
            },
        ],
        preset_rows: &[PresetRow {
            id: "look",
            options: &["photo"],
            controls: &["level"],
            pickers: &[],
        }],
        views: &[],
        pickers: &[],
        facts: None,
    };

    /// [`Touchy`]'s level for `image`: its width.
    fn photo_level(image: &ImageContext) -> Controls {
        let mut values = Controls::new();
        values.set("level", ControlValue::Number(image.width as f32));
        values
    }

    impl ProcessingTool for Touchy {
        fn definition(&self) -> &'static ProcessingDefinition {
            &TOUCHY
        }

        fn defaults(&self, image: &ImageContext) -> Controls {
            let mut defaults = TOUCHY.defaults();
            defaults.set("level", photo_level(image).get("level").unwrap().clone());
            defaults
        }

        fn owns(&self) -> &'static [Owned] {
            &[]
        }

        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }

        fn preset(&self, _: &str, option: &str, image: &ImageContext) -> Option<Controls> {
            (option == "photo").then(|| photo_level(image))
        }

        fn available(&self, _: &str, values: &Controls, _: &ImageContext) -> bool {
            assert!(!values.flag("trigger"), "a bug in availability");
            true
        }
    }

    #[test]
    fn an_availability_that_panics_keeps_the_photo_s_defaults_and_shows_the_controls_live() {
        let path = scratch("touchy");
        let mut driven = Driven::new(&[&Sample, &Touchy]);
        let touchy = |events: &[Event]| {
            assert!(failures(events).is_empty(), "{events:?}");
            values(events).tools[1].clone()
        };
        let untouched = touchy(&driven.open(&path));
        assert!(!untouched.edited);
        // Trigger on reaches the bug, and the values are reported twice while it is.
        let on = Command::SetControl {
            tool: "touchy".to_owned(),
            control: "trigger".to_owned(),
            value: ControlValue::Bool(true),
            done: true,
        };
        let reports = [
            touchy(&driven.run([on])),
            touchy(&driven.run([set("grain", ControlValue::Number(20.0), true)])),
        ];
        for tool in &reports {
            let state = |id| tool.controls.iter().find(|c| c.control == id).unwrap();
            // The photo's defaults stand: level at its width, its preset's option matched,
            // and nothing but the trigger edited.
            let level = state("level");
            assert_eq!(level.value, ControlValue::Number(84.0));
            assert_eq!(level.default, ControlValue::Number(84.0));
            assert_eq!(tool.presets[0].matching, Some("photo"));
            assert!(tool.edited);
            let edited: Vec<&str> = tool
                .controls
                .iter()
                .filter(|c| c.value != c.default)
                .map(|c| c.control)
                .collect();
            assert_eq!(edited, ["trigger"]);
            // Every control ported shows live, the one not ported does not.
            assert!(level.available && state("trigger").available);
            assert!(!state("later").available);
        }
        // Warned of once for the photo.
        let open = driven.engine.open.as_ref().expect("the photo is open");
        assert_eq!(open.available_failed, BTreeSet::from(["touchy"]));
        // Trigger off, it answers again, and nothing is edited.
        let off = Command::ResetControl {
            tool: "touchy".to_owned(),
            control: "trigger".to_owned(),
        };
        let tool = touchy(&driven.run([off]));
        assert_eq!(tool, untouched);
        driven.writes();
        remove(&path);
    }

    #[test]
    fn set_takes_only_unowned_parameters_of_operations_an_unedited_photo_runs() {
        let path = scratch("set");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let set_param = |operation: &str, param: &str, value| Command::Set {
            operation: operation.to_owned(),
            param: param.to_owned(),
            value,
        };
        let events = driven.run([
            set_param("exposure", "exposure", Value::Float(1.0)),
            set_param("grain", "strength", Value::Float(10.0)),
            set_param("exposure", "black", Value::Float(0.01)),
        ]);
        let failures = failures(&events);
        assert!(
            matches!(
                failures[..],
                [
                    SessionError::Edit(EditError::Owned { tool: "sample", .. }),
                    SessionError::Edit(EditError::Optional { operation: "grain" }),
                ]
            ),
            "{failures:?}"
        );
        let black = ("exposure", "black", Value::Float(0.01));
        assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &[], &[black]));
        let values = values(&events);
        assert!(values.edited);
        assert!(
            values
                .settings
                .contains(&Setting::new("exposure", "black", Value::Float(0.01)))
        );
        remove(&path);
    }

    #[test]
    fn done_saves_the_edit_and_it_reads_back() {
        let path = scratch("saved");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        // A drag saves nothing until it is done, then once, saying how far it got.
        driven.run([set("grain", ControlValue::Number(10.0), false)]);
        driven.run([set("grain", ControlValue::Number(20.0), false)]);
        assert!(driven.writes().is_empty());
        let edited = driven.run([set("grain", ControlValue::Number(30.0), true)]);
        let writes = driven.writes();
        let through = driven.engine.applied;
        assert!(
            matches!(&writes[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through),
            "{writes:?}"
        );
        let xml = std::fs::read_to_string(&sidecar).unwrap();
        assert!(xml.contains(r#"control:grain="30""#), "{xml}");
        // It records the build the client handed the session.
        assert!(
            xml.contains(&format!(r#"x:xmptk="Apertrust {BUILD}""#)),
            "{xml}"
        );
        // A keep saves.
        driven.run([Command::Keep {
            tool: "sample".to_owned(),
            control: "size".to_owned(),
            kept: true,
        }]);
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);

        // Opened again, the photo has its edit back, and renders as it did.
        let mut again = Driven::new(&[&Sample]);
        let events = again.open(&path);
        assert!(frame(&again.gpu, &events) == frame(&driven.gpu, &edited));
        let values = values(&events);
        let grain = control(values, "sample", "grain");
        assert_eq!(
            (&grain.value, grain.mark),
            (&ControlValue::Number(30.0), Some(Mark::Kept))
        );
        assert_eq!(control(values, "sample", "size").mark, Some(Mark::Kept));
        remove(&path);
    }

    /// File › Close: a change never completed is saved, the photo is dropped, and nothing
    /// more is said of it; a resize then renders nothing, and a second close does nothing.
    #[test]
    fn close_saves_what_the_edit_still_needs_and_drops_the_photo() {
        let path = scratch("closed");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        driven.run([set("grain", ControlValue::Number(20.0), false)]);
        assert!(driven.writes().is_empty());
        let events = driven.run([Command::Close]);
        assert!(events.is_empty(), "{events:?}");
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        let xml = std::fs::read_to_string(&sidecar).unwrap();
        assert!(xml.contains(r#"control:grain="20""#), "{xml}");
        assert!(driven.engine.open.is_none() && driven.engine.display.is_none());
        let resize = Command::Resize {
            width: 50,
            height: 50,
        };
        let events = driven.run([resize, Command::Close]);
        assert!(events.is_empty(), "{events:?}");
        assert!(driven.writes().is_empty());
        remove(&path);
    }

    /// An edit [`Sample`]'s brightness at 0.5 sets, as `build` writes it.
    fn brightened(build: &str) -> String {
        let mut edit = Edit::default();
        edit.set_control(
            &Sample,
            "brightness",
            ControlValue::Number(0.5),
            &testing::image(),
        )
        .unwrap();
        sidecar::to_xml(&edit, OPERATIONS, &[&Sample], build)
    }

    /// [`brightened`] as version 2 writes it, a log of its one step.
    fn brightened_log(build: &str) -> String {
        let tools: &[&dyn ProcessingTool] = &[&Sample];
        let loaded = sidecar::from_xml(&brightened(build), OPERATIONS, tools, &[]).unwrap();
        let (log, clocks) = (&loaded.log, loaded.clocks());
        sidecar::log_xml(&loaded.file, log, clocks, (OPERATIONS, tools), build)
    }

    /// `xml` with a tool entry for `lens`, which no build here has, before the others.
    fn with_lens(xml: &str) -> String {
        xml.replacen(
            "<rdf:Seq>\n",
            "<rdf:Seq>\n<rdf:li><rdf:Description apertrust:tool=\"lens\" apertrust:toolVersion=\"1\" control:amount=\"1\"/></rdf:li>\n",
            1,
        )
    }

    /// Every command that changes an edit, each refused on a photo open for viewing only.
    fn every_edit() -> Vec<Command> {
        vec![
            set("brightness", ControlValue::Number(1.0), true),
            set("grain", ControlValue::Number(20.0), false),
            reset("brightness"),
            Command::ResetTool {
                tool: "sample".to_owned(),
            },
            Command::Keep {
                tool: "sample".to_owned(),
                control: "size".to_owned(),
                kept: true,
            },
            apply("grainy"),
            Command::SetTool {
                tool: "sample".to_owned(),
                values: ToolValues::new(),
            },
            Command::Set {
                operation: "exposure".to_owned(),
                param: "black".to_owned(),
                value: Value::Float(0.01),
            },
            Command::Reset,
            cancel(),
        ]
    }

    #[test]
    fn a_newer_apertrust_s_edit_opens_for_viewing_only_and_is_never_written() {
        let brightened_by = brightened("0.9.0");
        let cases = [
            (
                "file",
                brightened_log("0.9.0")
                    .replace(r#"apertrust:version="2""#, r#"apertrust:version="3""#),
                sidecar::Newer::Version(3),
            ),
            (
                "tool",
                brightened_by.replace(
                    r#"apertrust:toolVersion="1""#,
                    r#"apertrust:toolVersion="2""#,
                ),
                sidecar::Newer::ToolVersion {
                    tool: "sample".to_owned(),
                    version: "2".to_owned(),
                    has: 1,
                },
            ),
            (
                "unreadable",
                brightened_by.replace(
                    r#"apertrust:toolVersion="1""#,
                    r#"apertrust:toolVersion="2.0""#,
                ),
                sidecar::Newer::ToolVersion {
                    tool: "sample".to_owned(),
                    version: "2.0".to_owned(),
                    has: 1,
                },
            ),
            (
                "unknown",
                with_lens(&brightened_by),
                sidecar::Newer::Tool("lens".to_owned()),
            ),
        ];
        for (name, xml, newer) in cases {
            let path = scratch(&format!("newer-{name}"));
            let sidecar = sidecar::path_for(&path);
            std::fs::write(&sidecar, &xml).unwrap();
            let mut driven = Driven::new(&[&Sample]);
            let opened = driven.open(&path);
            let Some(Event::Opened(photo)) = opened.first() else {
                unreachable!()
            };
            assert_eq!(
                photo.view_only,
                Some(ViewOnly {
                    build: Some("0.9.0".to_owned()),
                    reason: sidecar::Reason::Newer(newer),
                }),
                "{name}"
            );
            // What this build reads renders, and no control can change it.
            let exposure = ("exposure", "exposure", Value::Float(0.7 + 0.5));
            assert!(frame(&driven.gpu, &opened) == direct(&driven.gpu, &[], &[exposure]));
            let values = values(&opened);
            let brightness = control(values, "sample", "brightness");
            assert_eq!(brightness.value, ControlValue::Number(0.5), "{name}");
            let sample = &values.tools[0];
            assert!(sample.controls.iter().all(|c| !c.available), "{name}");
            assert!(look(values).available.is_empty(), "{name}");

            // Every change refused, nothing written, then nothing as the photo closes,
            // nor as the session ends.
            let events = driven.run(every_edit());
            let failures = failures(&events);
            assert_eq!(failures.len(), every_edit().len(), "{name}: {events:?}");
            assert!(
                failures
                    .iter()
                    .all(|f| matches!(f, SessionError::ViewOnly(v) if v.build.as_deref() == Some("0.9.0"))),
                "{name}: {failures:?}"
            );
            assert!(driven.writes().is_empty(), "{name}");
            assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml, "{name}");
            let other = scratch(&format!("newer-{name}-other"));
            driven.open(&other);
            assert!(driven.writes().is_empty(), "{name}");
            driven.open(&path);
            let Driven {
                engine,
                saved,
                inbox,
                ..
            } = driven;
            engine.finish(inbox);
            // Nothing but the last open's picture and the end of the session's threads.
            let ended = |e: &Event| {
                matches!(
                    e,
                    Event::Failed(SessionError::Stopped) | Event::OpenPreview(_)
                )
            };
            assert!(saved.events().iter().all(ended), "{name}");
            assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml, "{name}");
            remove(&path);
            remove(&other);
        }
    }

    #[test]
    fn a_retired_tool_is_left_out_and_the_photo_stays_editable() {
        let path = scratch("retired");
        let sidecar = sidecar::path_for(&path);
        std::fs::write(&sidecar, with_lens(&brightened("0.3.0"))).unwrap();
        let mut driven = Driven::new(&[&Sample]);
        driven.engine.retired = &["lens"];
        let opened = driven.open(&path);
        let Some(Event::Opened(photo)) = opened.first() else {
            unreachable!()
        };
        assert_eq!(photo.view_only, None);
        assert!(control(values(&opened), "sample", "grain").available);
        driven.run([set("grain", ControlValue::Number(30.0), true)]);
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        // Saved as this build writes it, without the retired tool's values.
        let xml = std::fs::read_to_string(&sidecar).unwrap();
        assert!(!xml.contains("lens"), "{xml}");
        assert!(xml.contains(r#"control:brightness="0.5""#), "{xml}");
        assert!(xml.contains(BUILD), "{xml}");
        remove(&path);
    }

    #[test]
    fn a_reset_writes_and_a_change_that_changes_nothing_does_not() {
        let path = scratch("resets");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        // Resetting what is untouched leaves no file beside a photo never edited.
        driven.run([
            Command::ResetTool {
                tool: "sample".to_owned(),
            },
            reset("grain"),
            Command::Reset,
        ]);
        assert!(driven.writes().is_empty());
        assert!(!sidecar.exists());

        driven.run([set("grain", ControlValue::Number(30.0), true)]);
        // The same value again, done, changes nothing, so nothing is written.
        driven.run([set("grain", ControlValue::Number(30.0), true)]);
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        // A reset writes.
        driven.run([Command::Reset]);
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        // The log kept, its Reset last: the edit it folds to holds nothing.
        let read = sidecar::read(&sidecar, OPERATIONS, &[&Sample], &[]).unwrap();
        assert!(read.edit.is_empty());
        assert_eq!(read.log.steps().len(), 2);
        // Counted as handed to the writer, which writes the two as one where the second comes
        // before it has taken the first.
        let handed = driven.engine.handed;
        driven.run([set("brightness", ControlValue::Number(1.0), true)]);
        driven.run([reset("brightness")]);
        assert_eq!(driven.engine.handed - handed, 2);
        let writes = driven.writes();
        assert!(
            matches!(written(&writes)[..], [(_, true)] | [(_, true), (_, true)]),
            "{writes:?}"
        );
        remove(&path);
    }

    #[test]
    fn a_change_never_done_is_saved_when_another_photo_opens_or_the_session_ends() {
        let first = scratch("unsaved-first");
        let second = scratch("unsaved-second");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&first);
        driven.run([set("brightness", ControlValue::Number(0.3), false)]);
        driven.open(&second);
        let writes = driven.writes();
        assert_eq!(
            written(&writes),
            [(sidecar::path_for(&first).as_path(), true)]
        );
        driven.run([Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(0.01),
        }]);
        assert!(driven.writes().is_empty());
        let Driven {
            engine,
            saved,
            inbox,
            ..
        } = driven;
        engine.finish(inbox);
        let writes: Vec<Event> = saved.events();
        assert_eq!(
            written(&writes),
            [(sidecar::path_for(&second).as_path(), true)]
        );
        assert!(
            std::fs::read_to_string(sidecar::path_for(&second))
                .unwrap()
                .contains(r#"param:black="0.01""#)
        );
        remove(&first);
        remove(&second);
    }

    /// A rating, a Metadata field and the copy's name sent just before the handle drops
    /// are set and saved as an edit's change is.
    #[test]
    fn fields_sent_as_the_client_drops_its_handle_are_saved() {
        let path = scratch("dropped-fields");
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 40,
            height: 40,
        });
        open_live(&session, &wakes, &path);
        let (told, mut heard) = Heard::start();
        let (long, permit) = Synthetic::new("long", Queue::UserBackground, 1, &told).gated(1);
        session.send(Command::Synthetic(long));
        heard.until(&Told::Began("long", 1));
        session.send(Command::SetMetadata {
            photos: Vec::new(),
            values: Vec::new(),
            fields: vec![("dc:title".to_owned(), Some("Morning market".to_owned()))],
        });
        session.send(Command::RenameCopy {
            name: "Black and white".to_owned(),
        });
        session.send(Command::Rate {
            photos: Vec::new(),
            change: RatingChange::Stars(4),
        });
        let letting_go = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(permit);
        });
        drop(session);
        drop(wakes);
        letting_go.join().unwrap();
        let xml = std::fs::read_to_string(sidecar::path_for(&path)).expect("written");
        let saved = sidecar::Edits::parse(&xml, 0).unwrap();
        let copy = &saved.copies[0];
        let title = apertrust_library::fields::value(&copy.fields, "dc:title");
        assert_eq!(
            title.map(|value| value.shown()).as_deref(),
            Some("Morning market")
        );
        assert_eq!(copy.name, "Black and white");
        assert_eq!(Rating::of(&copy.fields).stars, 4);
        remove(&path);
    }

    #[test]
    fn commands_queued_when_the_client_drops_its_handle_are_saved() {
        let path = scratch("dropped");
        let other = scratch("dropped-other");
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 40,
            height: 40,
        });
        open_live(&session, &wakes, &path);
        // A GPU task's step holds the engine thread while the rest queues behind it and
        // the handle drops, the step let go a moment after.
        let (told, mut heard) = Heard::start();
        let (long, permit) = Synthetic::new("long", Queue::UserBackground, 1, &told).gated(1);
        session.send(Command::Synthetic(long));
        heard.until(&Told::Began("long", 1));
        session.send(set("grain", ControlValue::Number(25.0), false));
        session.send(set("brightness", ControlValue::Number(0.5), true));
        // A photo opened after the drop never opens, and nothing after it applies.
        session.send(Command::Open(other.clone()));
        session.send(set("brightness", ControlValue::Number(-1.0), true));
        let letting_go = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(permit);
        });
        drop(session);
        drop(wakes);
        letting_go.join().unwrap();
        let saved = sidecar::read(&sidecar::path_for(&path), OPERATIONS, &[&Sample], &[])
            .expect("the edit was saved")
            .edit;
        let values = saved.tool("sample").expect("the tool's values");
        assert_eq!(values.number("grain"), Some(25.0));
        assert_eq!(values.number("brightness"), Some(0.5));
        assert!(!sidecar::path_for(&other).exists());
        remove(&path);
        remove(&other);
    }

    #[test]
    fn a_failed_write_is_reported_and_written_again() {
        let folder = scratch("missing").with_file_name("not yet");
        let path = folder.join("synthetic.ARW");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let events = driven.run([set("brightness", ControlValue::Number(0.4), true)]);
        let writes = driven.writes();
        assert!(
            matches!(&writes[..], [Event::Failed(SessionError::Save { through, .. })] if *through == driven.engine.applied),
            "{writes:?}"
        );
        // The edit is still there.
        assert_eq!(
            control(values(&events), "sample", "brightness").value,
            ControlValue::Number(0.4)
        );
        // Once the folder exists, closing the photo writes the edit again, changed or not.
        std::fs::create_dir_all(&folder).unwrap();
        driven.open(&scratch("missing-other"));
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        let saved = sidecar::read(&sidecar, OPERATIONS, &[&Sample], &[])
            .unwrap()
            .edit;
        assert_eq!(
            saved.tool("sample").and_then(|v| v.number("brightness")),
            Some(0.4)
        );
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
        remove(&scratch("missing-other"));
    }

    /// Try again (`RetrySave`) writes the edit again after a failed write, and nothing
    /// otherwise; a gesture under way goes on.
    #[test]
    fn retry_save_writes_again_only_after_a_failed_write() {
        let folder = scratch("retry").with_file_name("not yet");
        let path = folder.join("synthetic.ARW");
        let sidecar = sidecar::path_for(&path);
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        driven.run([set("brightness", ControlValue::Number(0.4), true)]);
        assert!(matches!(
            &driven.writes()[..],
            [Event::Failed(SessionError::Save { .. })]
        ));
        // Still failing, it fails again; once the folder exists, it is written.
        driven.run([Command::RetrySave]);
        assert!(matches!(
            &driven.writes()[..],
            [Event::Failed(SessionError::Save { .. })]
        ));
        std::fs::create_dir_all(&folder).unwrap();
        driven.run([Command::RetrySave]);
        let through = driven.engine.applied;
        assert!(
            matches!(&driven.writes()[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through)
        );
        // Written, it writes nothing more, and leaves a gesture under way.
        driven.run([
            set("brightness", ControlValue::Number(0.6), false),
            Command::RetrySave,
        ]);
        assert!(driven.writes().is_empty());
        assert!(driven.engine.open.as_ref().unwrap().gesture.is_some());
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }

    /// The file at `path`'s bytes and modified time, which tell whether it was written.
    fn written_file(path: &Path) -> (Vec<u8>, std::time::SystemTime) {
        let metadata = std::fs::metadata(path).unwrap();
        (std::fs::read(path).unwrap(), metadata.modified().unwrap())
    }

    /// What the writer tests write: the writer writes whatever it is given.
    const XML: &str = "<x:xmpmeta/>";

    fn job(path: &Path, through: u64, held: bool) -> Job {
        Job {
            path: path.to_owned(),
            xml: XML.to_owned(),
            through,
            held,
            generation: 0,
            base: Arc::default(),
        }
    }

    /// A write handed over before the live photo's newer sidecar was taken in, or another
    /// photo watched, is dropped unwritten: here held up by the writer's knowledge of the
    /// file, which the test holds while the file is taken.
    #[test]
    fn a_write_handed_over_before_a_newer_file_was_taken_is_dropped() {
        let photo = scratch("stale-generation");
        let path = sidecar::path_for(&photo);
        std::fs::write(&path, b"another program's").unwrap();
        let (sent, _saved) = outbox::channel(Arc::new(|| {}));
        let writer = Writer::start(sent);
        writer.watch(Some((
            &path,
            Stamp::of(&path),
            crate::session::history::Base::default(),
        )));
        let jobs = writer.jobs.as_ref().expect("the writer runs");
        {
            let mut files = writer.files();
            writer.lock().pending.insert(path.clone(), 1);
            let stale = Job {
                generation: files.generation(&path),
                ..job(&path, 1, false)
            };
            jobs.send(Order::Write(stale)).unwrap();
            // Taken in before the writer reaches the write.
            files.raise(&path);
        }
        writer.flush(Some(&path));
        assert_eq!(std::fs::read(&path).unwrap(), b"another program's");
        assert!(!writer.failed(&path));
        remove(&photo);
    }

    /// How a write over a sidecar as read ended, once the writer answers.
    fn answered(over: mpsc::Receiver<Over>) -> Over {
        over.recv_timeout(TEST_WAIT).expect("the writer answers")
    }

    /// A photo that is not live is written over its sidecar as read, by its size, modified
    /// time and hash, as `apertrust-cli edit` writes (decision 109): never over a file
    /// another program wrote since, one that kept the size and set the time back among
    /// them, nor over one that cannot be read.
    #[test]
    fn a_write_over_the_file_as_read_is_made_only_over_that_file() {
        let photo = scratch("write-over");
        let path = sidecar::path_for(&photo);
        let (sent, _saved) = outbox::channel(Arc::new(|| {}));
        let writer = Writer::start(sent);
        // As the job reads it, through the writer after the writes handed over before.
        let read = |writer: &Writer| {
            let mut read = writer.read(vec![path.clone()]).recv_timeout(TEST_WAIT);
            read.as_mut().unwrap().remove(0).file_stamp()
        };
        // No file as read and none since: written.
        let stamp = read(&writer);
        assert_eq!(stamp, None);
        let over = writer.write_over(path.clone(), "<ours/>".to_owned(), stamp);
        assert!(matches!(answered(over), Over::Written));
        assert_eq!(std::fs::read(&path).unwrap(), b"<ours/>");
        // As read: written.
        let stamp = read(&writer);
        let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
        assert!(matches!(answered(over), Over::Written));
        assert_eq!(std::fs::read(&path).unwrap(), XML.as_bytes());
        // Another program's bytes of the same size, the modified time set back as it was.
        std::fs::write(&path, b"<ours/>").unwrap();
        let stamp = read(&writer);
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::write(&path, b"<them/>").unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(modified).unwrap();
        drop(file);
        let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
        assert!(matches!(answered(over), Over::Changed));
        assert_eq!(std::fs::read(&path).unwrap(), b"<them/>");
        // No file as read, one written since.
        std::fs::remove_file(&path).unwrap();
        let stamp = read(&writer);
        std::fs::write(&path, b"<them/>").unwrap();
        let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
        assert!(matches!(answered(over), Over::Changed));
        assert_eq!(std::fs::read(&path).unwrap(), b"<them/>");
        // A folder in its place, which cannot be read: nothing written over it.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let over = writer.write_over(path.clone(), XML.to_owned(), None);
        assert!(matches!(answered(over), Over::Failed(_)));
        assert!(path.is_dir());
        remove(&photo);
    }

    /// The writer's generation is kept by file (decision 109): while a write over the
    /// sidecar of a photo that is not live waits, the live photo's newer file taken in and
    /// another photo opened drop none of it, and only its own photo's open drops its write.
    #[test]
    fn another_file_s_generation_drops_no_write_over_a_file_as_read() {
        let photo = scratch("write-over-generations");
        let live = sidecar::path_for(&photo);
        let other = photo.with_file_name("other.ARW.apxmp");
        let opened = photo.with_file_name("opened.ARW.apxmp");
        let base = crate::session::history::Base::default;
        std::fs::write(&live, XML).unwrap();
        let (sent, _saved) = outbox::channel(Arc::new(|| {}));
        let writer = Writer::start(sent);
        writer.watch(Some((&live, Stamp::of(&live), base())));
        // Another program writes the live photo's sidecar, which a write finds.
        std::fs::write(&live, b"another program's, longer").unwrap();
        writer.write(live.clone(), XML.to_owned(), 1, false, base());
        writer.flush(None);
        let permit = writer.hold();
        let to_other = writer.write_over(other.clone(), XML.to_owned(), None);
        let to_opened = writer.write_over(opened.clone(), XML.to_owned(), None);
        // While they wait: the newer file taken in, then another photo opened.
        assert!(writer.take_newer(&live).is_some());
        writer.watch(Some((&opened, None, base())));
        drop(permit);
        assert!(matches!(answered(to_other), Over::Written));
        assert_eq!(std::fs::read(&other).unwrap(), XML.as_bytes());
        assert!(matches!(answered(to_opened), Over::Dropped));
        assert!(!opened.exists());
        writer.flush(None);
        assert!(writer.lock().pending.is_empty());
        remove(&photo);
    }

    /// A held write, as a cancel's (decision 42), is compared with the file too: one another
    /// program changed is left for the engine, never taken as the file the writer knows.
    #[test]
    fn a_held_write_finds_another_program_s_file() {
        let photo = scratch("held-newer");
        let path = sidecar::path_for(&photo);
        std::fs::write(&path, XML).unwrap();
        let (sent, _saved) = outbox::channel(Arc::new(|| {}));
        let writer = Writer::start(sent);
        writer.watch(Some((
            &path,
            Stamp::of(&path),
            crate::session::history::Base::default(),
        )));
        std::fs::write(&path, b"another program's, longer").unwrap();
        writer.write(
            path.clone(),
            XML.to_owned(),
            1,
            true,
            crate::session::history::Base::default(),
        );
        writer.flush(None);
        assert!(writer.take_newer(&path).is_some());
        // Still compared with what the session read, so the next write finds it again.
        writer.write(
            path.clone(),
            XML.to_owned(),
            2,
            false,
            crate::session::history::Base::default(),
        );
        writer.flush(None);
        assert_eq!(std::fs::read(&path).unwrap(), b"another program's, longer");
        assert!(writer.take_newer(&path).is_some());
        remove(&photo);
    }

    /// An edit the file is to hold already, as a cancel hands over (decision 42), is
    /// written after the file's last write failed.
    #[test]
    fn a_held_edit_is_written_after_a_failed_write() {
        let folder = scratch("held-failed").with_file_name("not yet");
        let path = folder.join("synthetic.ARW.apxmp");
        let (sent, _saved) = outbox::channel(Arc::new(|| {}));
        let writer = Writer::start(sent);
        writer.write(
            path.clone(),
            XML.to_owned(),
            1,
            false,
            crate::session::history::Base::default(),
        );
        writer.flush(None);
        assert!(writer.failed(&path));
        std::fs::create_dir_all(&folder).unwrap();
        writer.write(
            path.clone(),
            XML.to_owned(),
            2,
            true,
            crate::session::history::Base::default(),
        );
        writer.flush(None);
        assert!(path.exists());
        assert!(!writer.failed(&path));
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_held_save_hashes_the_preserved_packet_instead_of_new_serialisation() {
        let photo = scratch("held-thumbnail-hash");
        let path = sidecar::path_for(&photo);
        let original = b"<x:xmpmeta>packet from an older build</x:xmpmeta>";
        std::fs::write(&path, original).unwrap();
        let (sent, _saved) = outbox::channel(Arc::new(|| {}));
        let writer = Writer::start(sent);
        writer.watch(Some((
            &path,
            Stamp::of(&path),
            crate::session::history::Base::default(),
        )));
        writer.write(
            path.clone(),
            XML.to_owned(),
            1,
            true,
            crate::session::history::Base::default(),
        );
        writer.flush(None);
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(
            writer.lock().saved.get(&path).map(|(hash, _, _)| *hash),
            Some(library::edit_hash(original))
        );
        remove(&photo);
    }

    /// The writer writes only the latest of a file's edits waiting, and a held one in place
    /// of one still to write is written (decision 42). Held up in another file's write by
    /// its state, which the test holds, the writer finds both of `p`'s waiting together.
    #[test]
    fn a_held_edit_in_place_of_one_still_to_write_is_written() {
        let photo = scratch("held-merged");
        let (q, p) = (
            photo.with_file_name("q.apxmp"),
            photo.with_file_name("p.apxmp"),
        );
        let (woken, wakes) = mpsc::channel();
        let (sent, _saved) = outbox::channel(Arc::new(move || {
            let _ = woken.send(());
        }));
        let writer = Writer::start(sent);
        let jobs = writer.jobs.as_ref().expect("the writer runs");
        {
            let mut state = writer.lock();
            state.pending.insert(p.clone(), 2);
            jobs.send(Order::Write(job(&q, 1, false))).unwrap();
            // Told of q's write, the writer waits for its state.
            wakes.recv_timeout(TEST_WAIT).expect("q is written");
            jobs.send(Order::Write(job(&p, 2, false))).unwrap();
            jobs.send(Order::Write(job(&p, 3, true))).unwrap();
        }
        writer.flush(Some(&p));
        assert!(p.exists());
        remove(&photo);
    }

    #[test]
    fn a_tool_whose_binding_fails_is_left_out_and_the_rest_renders() {
        let path = scratch("faulty");
        let mut driven = Driven::new(&[&Faulty, &Sample]);
        let opened = driven.open(&path);
        let untouched = frame(&driven.gpu, &opened);
        let faulty = |control: &str| Command::SetControl {
            tool: "faulty".to_owned(),
            control: control.to_owned(),
            value: ControlValue::Bool(true),
            done: true,
        };
        let events = driven.run([faulty("panic")]);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Tool {
                    tool: "faulty",
                    source: ToolError::Panicked(_)
                }]
            ),
            "{events:?}"
        );
        assert!(frame(&driven.gpu, &events) == untouched);
        // Reported once: the next change renders Sample's part, and says nothing more.
        let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let exposure = ("exposure", "exposure", Value::Float(0.7 + 0.5));
        assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &[], &[exposure]));
        let events = driven.run([faulty("stray")]);
        assert!(failures(&events).is_empty(), "{events:?}");

        // The saved edit still opens, the tool reported again, the rest rendered.
        driven.writes();
        let mut again = Driven::new(&[&Faulty, &Sample]);
        let events = again.open(&path);
        assert!(
            matches!(
                failures(&events)[..],
                [SessionError::Tool { tool: "faulty", .. }]
            ),
            "{events:?}"
        );
        assert!(frame(&again.gpu, &events) == direct(&again.gpu, &[], &[exposure]));
        remove(&path);
    }

    /// The commands the frame in `events` includes.
    fn frame_through(events: &[Event]) -> u64 {
        events
            .iter()
            .find_map(|e| match e {
                Event::Frame(frame) => Some(frame.through),
                _ => None,
            })
            .unwrap_or_else(|| panic!("a frame in {events:?}"))
    }

    /// The frame in `events`, its pixels read back, which waits for the GPU, and the
    /// commands it includes.
    fn frame_pixels(gpu: &GpuContext, events: &[Event]) -> (Vec<[f32; 4]>, u64) {
        let through = frame_through(events);
        (bytemuck::pod_collect_to_vec(&frame(gpu, events)), through)
    }

    fn scopes(events: &[Event]) -> Vec<&Reading> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Scopes(reading) => Some(reading),
                _ => None,
            })
            .collect()
    }

    impl Driven {
        /// The scopes' readings still on their way, picked up as the thread picks them up,
        /// looking at the GPU between commands.
        fn readings(&mut self) -> Vec<Reading> {
            let start = Instant::now();
            let mut readings = Vec::new();
            loop {
                for event in self.engine.scopes() {
                    match event {
                        Event::Scopes(reading) => readings.push(reading),
                        event => panic!("{event:?}"),
                    }
                }
                if !self.engine.reading() {
                    return readings;
                }
                assert!(start.elapsed() < TEST_WAIT, "no reading");
                std::thread::sleep(POLL_INTERVAL);
            }
        }
    }

    /// Whether `reading` counts `pixels` as the kernel does, but for luminance, whose
    /// power functions round the CPU's own way: the totals, and each colour channel's
    /// histogram where there is one.
    fn counts(reading: &Reading, pixels: &[[f32; 4]]) -> bool {
        let bin = |v: f32| (v * 256.0).clamp(0.0, 255.0) as usize;
        let mut totals = crate::scopes::Totals::default();
        let mut bins = [[0u32; 256]; 3];
        for pixel in pixels {
            totals.pixels += 1;
            totals.shadows += u32::from(pixel[..3].iter().any(|&v| v <= 0.0));
            totals.highlights += u32::from(pixel[..3].iter().any(|&v| v >= 1.0));
            for c in 0..3 {
                bins[c][bin(pixel[c])] += 1;
            }
        }
        reading.totals == totals
            && reading.histogram.as_ref().is_none_or(|histogram| {
                [&histogram.red, &histogram.green, &histogram.blue]
                    .iter()
                    .zip(&bins)
                    .all(|(read, counted)| read[..] == counted[..])
                    && histogram.luminance.iter().sum::<u32>() == totals.pixels
            })
    }

    /// Whether the reading of the frame `through` names is still to arrive, as it is when
    /// the frame was published without waiting for it.
    fn awaits(driven: &mut Driven, through: u64) -> bool {
        driven
            .engine
            .meter
            .as_mut()
            .is_some_and(|meter| meter.awaits(through))
    }

    #[test]
    fn nothing_is_counted_until_asked_then_every_frame_as_asked() {
        let path = scratch("scopes");
        let mut driven = Driven::new(&[&Sample]);
        let events = driven.open(&path);
        assert!(driven.engine.meter.is_none() && !driven.engine.reading());
        let (pixels, through) = frame_pixels(&driven.gpu, &events);

        // Asking counts the frame shown at once, rendering nothing.
        let events = driven.run([Command::Scopes(Some(Graphs::default()))]);
        assert!(events.is_empty(), "{events:?}");
        let readings = driven.readings();
        let [reading] = &readings[..] else {
            panic!("{readings:?}");
        };
        assert_eq!(
            (reading.through, reading.width, reading.height),
            (through, 40, 30)
        );
        assert!(reading.histogram.is_none() && reading.waveform.is_none());
        assert!(counts(reading, &pixels), "{reading:?}");

        // So does asking for the histogram, which the frame shown was not counted for.
        let histogram = Graphs {
            histogram: true,
            waveform: false,
            vectorscope: false,
        };
        let events = driven.run([Command::Scopes(Some(histogram))]);
        assert!(events.is_empty(), "{events:?}");
        let readings = driven.readings();
        let [reading] = &readings[..] else {
            panic!("{readings:?}");
        };
        assert_eq!(reading.through, through);
        assert!(reading.histogram.is_some() && counts(reading, &pixels));

        // From then on every frame brings it, published before its reading arrives: before
        // anything else looks at the GPU, its mapping has not completed.
        let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
        assert!(awaits(&mut driven, frame_through(&events)));
        let (pixels, through) = frame_pixels(&driven.gpu, &events);
        let readings = driven.readings();
        assert!(
            matches!(&readings[..], [r] if r.through == through && r.histogram.is_some() && counts(r, &pixels)),
            "{readings:?}"
        );

        // Back to the totals alone, which counts nothing again; then nothing at all.
        driven.run([Command::Scopes(Some(Graphs::default()))]);
        assert!(!driven.engine.reading());
        let events = driven.run([set("brightness", ControlValue::Number(0.2), true)]);
        let (pixels, through) = frame_pixels(&driven.gpu, &events);
        let readings = driven.readings();
        assert!(
            matches!(&readings[..], [r] if r.through == through && r.histogram.is_none() && counts(r, &pixels)),
            "{readings:?}"
        );
        driven.run([Command::Scopes(None)]);
        let events = driven.run([set("brightness", ControlValue::Number(0.3), true)]);
        frame_pixels(&driven.gpu, &events);
        assert!(!driven.engine.reading());
        remove(&path);
    }

    #[test]
    fn a_drag_never_waits_for_its_counts_and_the_last_reading_arrives() {
        let path = scratch("scopes-drag");
        let mut driven = Driven::new(&[&Sample]);
        driven.run([Command::Scopes(Some(Graphs {
            histogram: true,
            waveform: true,
            vectorscope: false,
        }))]);
        let opened = driven.open(&path);
        let mut frames = vec![frame_pixels(&driven.gpu, &opened)];
        // A drag, each frame published before its reading arrives and while the readings
        // of those before it are still to be picked up: the first two take the staging
        // buffers, and the counts of the others wait in the counts buffer, each replacing
        // the last.
        for i in 1..=4 {
            let events = driven.run([set(
                "brightness",
                ControlValue::Number(0.1 * i as f32),
                false,
            )]);
            assert!(awaits(&mut driven, frame_through(&events)), "frame {i}");
            frames.push(frame_pixels(&driven.gpu, &events));
        }
        let readings = driven.readings();
        let through: Vec<u64> = readings.iter().map(|r| r.through).collect();
        let shown: Vec<u64> = frames.iter().map(|(_, through)| *through).collect();
        assert_eq!(through, [shown[0], shown[1], shown[4]]);
        for reading in &readings {
            let (pixels, _) = frames
                .iter()
                .find(|(_, through)| *through == reading.through)
                .unwrap();
            assert!(
                counts(reading, pixels) && reading.waveform.is_some(),
                "{reading:?}"
            );
        }

        // Opening another photo drops the readings of the last one's frames.
        driven.run([set("brightness", ControlValue::Number(1.0), true)]);
        let events = driven.open(&scratch("scopes-other"));
        let (_, through) = frame_pixels(&driven.gpu, &events);
        let readings = driven.readings();
        assert!(
            matches!(&readings[..], [r] if r.through == through),
            "{readings:?}"
        );
        remove(&path);
        remove(&scratch("scopes-other"));
    }

    #[test]
    fn a_failure_of_the_scopes_is_reported_once_and_the_frames_go_on() {
        let path = scratch("scopes-failed");
        let mut driven = Driven::new(&[&Sample]);
        driven.run([Command::Scopes(Some(Graphs::default()))]);
        driven.open(&path);
        driven.readings();
        // A count the GPU refuses: a frame larger than its buffer.
        let small = driven.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let mut events = Vec::new();
        driven.engine.count(&small, [40, 30], 0, &mut events);
        assert!(
            matches!(failures(&events)[..], [SessionError::Scopes(_)]),
            "{events:?}"
        );
        // The frames go on, counted no more, with nothing more reported.
        for value in [0.4, 0.6] {
            let events = driven.run([set("brightness", ControlValue::Number(value), true)]);
            assert!(failures(&events).is_empty(), "{events:?}");
            frame_pixels(&driven.gpu, &events);
            assert!(driven.engine.meter.is_none() && !driven.engine.reading());
        }
        remove(&path);
    }

    #[test]
    fn a_session_sends_a_reading_with_no_command_after_its_frame() {
        let path = scratch("scopes-session");
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Scopes(Some(Graphs::default())));
        session.send(Command::Open(path.clone()));
        session.send(Command::Resize {
            width: 40,
            height: 40,
        });
        // No command follows the frame: the thread looks for its reading by itself.
        let events = until(&session, &wakes, |e| matches!(e, Event::Scopes(_)));
        let Some(Event::Frame(frame)) = events.iter().find(|e| matches!(e, Event::Frame(_))) else {
            panic!("{events:?}");
        };
        let readings = scopes(&events);
        assert!(
            matches!(readings[..], [r] if r.through == frame.through && r.totals.pixels == frame.width * frame.height && r.histogram.is_none()),
            "{events:?}"
        );
        drop(session);
        remove(&path);
    }

    /// The colour pickers through the session (decision 79).
    mod pickers;

    /// The raw.pixls.us corpus's Canon EOS 5D Mark IV sample, where
    /// `tools/fetch-raw-corpus.sh` puts it or under `APERTRUST_RAW_CORPUS`.
    fn corpus_raw() -> PathBuf {
        let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
            PathBuf::from,
        );
        corpus.join("Canon/EOS 5D Mark IV/B13A0729.CR2")
    }

    /// What the viewport pipe renders for the raw at `exposure`, rendered directly.
    fn rendered(gpu: &GpuContext, path: &Path, exposure: Option<f32>) -> Vec<u8> {
        let decoded = apertrust_raw::decode_file(path).expect("the raw decodes");
        let input = raw::upload(gpu, &decoded)
            .expect("a mosaic")
            .expect("it uploads");
        let image = raw::image_context(&decoded);
        let mut edit = Edit::default();
        if let Some(ev) = exposure {
            edit.set_param(OPERATIONS, &[], "exposure", "exposure", Value::Float(ev))
                .unwrap();
        }
        let instances = edit::instances(&edit, OPERATIONS, &[], &image)
            .all()
            .unwrap();
        let pipe = Pipe::Viewport {
            width: 640,
            height: 480,
        };
        let plan = pipeline::plan(&instances, &image, input.desc(), pipe, &Limits::of(gpu))
            .expect("a plan");
        let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
        pipeline.render(gpu).expect("it renders");
        bytemuck::cast_slice(&pipeline.output().download(gpu).expect("it reads back")).to_vec()
    }

    fn pixels(gpu: &GpuContext, frame: &Frame) -> Vec<u8> {
        read_buffer(gpu, &frame.buffer, frame.buffer.size()).expect("it reads back")
    }

    #[test]
    #[ignore = "needs the raw.pixls.us corpus: tools/fetch-raw-corpus.sh"]
    fn a_session_renders_what_the_pipe_does_and_coalesces_a_drag() {
        // A link to the raw in a folder of the test's own, so the edit the session saves
        // at its end is not left beside the corpus's raw, nor one there read.
        let path = scratch("corpus").with_extension("CR2");
        std::fs::hard_link(corpus_raw(), &path)
            .or_else(|_| std::fs::copy(corpus_raw(), &path).map(|_| ()))
            .expect("the corpus raw");
        let gpu = gpu();
        // No tools, so exposure's exposure is unowned and `Set` drives it, as the app's
        // spike slider does.
        let (session, wakes) = start(&gpu, &[]);
        session.send(Command::Open(path.clone()));
        session.send(Command::Resize {
            width: 640,
            height: 480,
        });
        let events = until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
        // The picture first, from the job; then the engine thread's, `Opened` first.
        let mut events = events.into_iter().peekable();
        assert!(matches!(
            events.next_if(|e| matches!(e, Event::OpenPreview(_))),
            Some(Event::OpenPreview(OpenPreview {
                picture: Some(_),
                source: PreviewSource::Embedded,
                ..
            }))
        ));
        let events: Vec<Event> = events.collect();
        let Some(Event::Opened(photo)) = events.first() else {
            panic!("{events:?}");
        };
        assert_eq!(photo.camera, "Canon EOS 5D Mark IV");
        let Some(Event::Frame(frame)) = events.last() else {
            unreachable!()
        };
        assert!(frame.width <= 640 && frame.height <= 480);
        assert!(pixels(&gpu, frame) == rendered(&gpu, &path, None));

        // A drag: every value sent before the session wakes, so far fewer renders.
        let drag: Vec<f32> = (1..=30).map(|i| 0.7 + 0.05 * i as f32).collect();
        for &ev in &drag {
            session.send(Command::Set {
                operation: "exposure".to_owned(),
                param: "exposure".to_owned(),
                value: Value::Float(ev),
            });
        }
        let last = *drag.last().expect("a drag");
        let is_last = |e: &Event| match e {
            Event::Values(values) => values.settings.iter().any(|s| {
                (s.operation, s.param, s.value) == ("exposure", "exposure", Value::Float(last))
            }),
            _ => false,
        };
        let mut events = until(&session, &wakes, is_last);
        let at = events.iter().position(is_last).expect("the last value");
        if !events[at..].iter().any(|e| matches!(e, Event::Frame(_))) {
            events.extend(until(&session, &wakes, |e| matches!(e, Event::Frame(_))));
        }
        let frames: Vec<&Frame> = events
            .iter()
            .filter_map(|e| match e {
                Event::Frame(frame) => Some(frame),
                _ => None,
            })
            .collect();
        assert!(frames.len() < drag.len(), "{} renders", frames.len());
        let Some(Event::Values(values)) = events.iter().rfind(|e| matches!(e, Event::Values(_)))
        else {
            unreachable!()
        };
        assert!(values.edited);
        // Open, Resize and the drag.
        assert_eq!(values.through, 2 + drag.len() as u64);
        let frame = frames.last().expect("a frame");
        assert!(pixels(&gpu, frame) == rendered(&gpu, &path, Some(last)));

        // A value out of range is refused, and the values that follow keep the old one.
        let refused = session.send(Command::Set {
            operation: "exposure".to_owned(),
            param: "exposure".to_owned(),
            value: Value::Float(99.0),
        });
        let events = until(&session, &wakes, |e| matches!(e, Event::Values(_)));
        assert!(matches!(
            &events[0],
            Event::Failed(SessionError::Refused { command, error })
                if *command == refused && matches!(**error, SessionError::Edit(EditError::Param { .. }))
        ));
        let Some(Event::Values(values)) = events.last() else {
            unreachable!()
        };
        assert_eq!(values.through, refused);
        assert!(is_last(&events[1]));
        // Dropping the session saves the drag, which was never done.
        drop(session);
        assert!(sidecar::path_for(&path).exists());
        remove(&path);
    }

    // The session's jobs (decision 57), their test caller a synthetic GPU job beside a
    // viewport. Nothing here races on time: a step that must hold the engine thread waits
    // for the test's permit, a body that must wait for its go waits through its context,
    // and the test waits for what a job or the session tells it.

    /// What synthetic jobs have told the test so far, waited for by what it needs.
    struct Heard {
        receiver: Receiver<Told>,
        seen: Vec<Told>,
    }

    impl Heard {
        fn start() -> (mpsc::Sender<Told>, Heard) {
            let (told, receiver) = mpsc::channel();
            let seen = Vec::new();
            (told, Heard { receiver, seen })
        }

        /// Waits until `told` has been heard.
        fn until(&mut self, told: &Told) {
            while !self.seen.contains(told) {
                let next = self.receiver.recv_timeout(TEST_WAIT).unwrap_or_else(|_| {
                    panic!("still waiting for {told:?}, heard {:?}", self.seen)
                });
                self.seen.push(next);
            }
        }

        /// Every step begun so far, in order.
        fn steps(&mut self) -> Vec<(&'static str, usize)> {
            self.seen.extend(self.receiver.try_iter());
            self.seen
                .iter()
                .filter_map(|told| match told {
                    Told::Began(label, step) => Some((*label, *step)),
                    _ => None,
                })
                .collect()
        }

        /// How many of `label`'s steps have begun so far.
        fn began(&mut self, label: &str) -> usize {
            self.steps().iter().filter(|(own, _)| *own == label).count()
        }

        /// Waits for `count` ends of `label`'s tasks, and returns them in the order told.
        fn ends(&mut self, label: &str, count: usize) -> Vec<Result<usize, TaskError>> {
            let ends = |seen: &[Told]| -> Vec<Result<usize, TaskError>> {
                seen.iter()
                    .filter_map(|told| match told {
                        Told::Ended(own, end) if *own == label => Some(end.clone()),
                        _ => None,
                    })
                    .collect()
            };
            while ends(&self.seen).len() < count {
                let next = self
                    .receiver
                    .recv_timeout(TEST_WAIT)
                    .unwrap_or_else(|_| panic!("still waiting for {label}, heard {:?}", self.seen));
                self.seen.push(next);
            }
            ends(&self.seen)
        }
    }

    fn job_of(event: &JobEvent) -> JobId {
        event.job()
    }

    /// The job the command numbered `command` started, and its events so far, in order.
    fn of_job(events: &[Event], command: u64) -> Option<(JobId, Vec<JobEvent>)> {
        let job = events.iter().find_map(|e| match e {
            Event::Job {
                event: JobEvent::Added { job, .. },
                command: Some(started),
            } if *started == command => Some(*job),
            _ => None,
        })?;
        let own = events.iter().filter_map(|e| match e {
            Event::Job { event, .. } if job_of(event) == job => Some(event.clone()),
            _ => None,
        });
        Some((job, own.collect()))
    }

    /// Reads the session's events into `events` until the job the command numbered
    /// `command` started has sent one that `last` accepts; that job and its events.
    fn follow(
        session: &Session,
        wakes: &Receiver<()>,
        events: &mut Vec<Event>,
        command: u64,
        last: impl Fn(&JobEvent) -> bool,
    ) -> (JobId, Vec<JobEvent>) {
        loop {
            if let Some((job, own)) = of_job(events, command)
                && own.iter().any(&last)
            {
                return (job, own);
            }
            wakes
                .recv_timeout(TEST_WAIT)
                .expect("the session answers in time");
            events.extend(session.events());
        }
    }

    fn ended(event: &JobEvent) -> bool {
        matches!(event, JobEvent::Ended { .. })
    }

    fn frame_after(sent: u64) -> impl Fn(&Event) -> bool {
        move |e: &Event| matches!(e, Event::Frame(frame) if frame.through >= sent)
    }

    /// A session with the synthetic photo open beside its jobs, its first frame shown.
    fn beside_a_viewport(gpu: &GpuContext, path: &Path) -> (Session, Receiver<()>) {
        let (session, wakes) = start_with(gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 64,
            height: 48,
        });
        open_live(&session, &wakes, path);
        let sent = session.send(set("brightness", ControlValue::Number(0.5), false));
        until(&session, &wakes, frame_after(sent));
        (session, wakes)
    }

    #[test]
    fn a_change_to_the_live_photo_waits_for_one_step_of_a_gpu_task_at_most() {
        let gpu = gpu();
        let path = scratch("one-step");
        let (session, wakes) = beside_a_viewport(&gpu, &path);
        let (told, mut heard) = Heard::start();
        let (long, permit) = Synthetic::new("long", Queue::UserBackground, 50, &told).gated(50);
        session.send(Command::Synthetic(long));
        for (step, value) in [(1, -0.5), (2, 1.0), (3, -1.0), (4, 0.25)] {
            // The engine thread is in the step, as in a long one, when the change comes.
            heard.until(&Told::Began("long", step));
            let sent = session.send(set("brightness", ControlValue::Number(value), false));
            permit.send(()).unwrap();
            // Its frame comes with the next step held for its permit, so after this step
            // and before any other: one that waited for that step would never come.
            until(&session, &wakes, frame_after(sent));
        }
        // The rest of the steps run on their own.
        drop(permit);
        heard.until(&Told::Ended("long", Ok(50)));
        drop(session);
        remove(&path);
    }

    #[test]
    fn a_cancel_takes_effect_before_the_task_s_next_step() {
        let gpu = gpu();
        let path = scratch("cancel-job");
        let (session, wakes) = beside_a_viewport(&gpu, &path);
        let (told, mut heard) = Heard::start();
        let (job, permit) = Synthetic::new("cancelled", Queue::UserBackground, 50, &told)
            .cancellable()
            .gated(50);
        let started = session.send(Command::Synthetic(job));
        heard.until(&Told::Began("cancelled", 1));
        let mut events = Vec::new();
        let (job, _) = follow(&session, &wakes, &mut events, started, |e| {
            matches!(
                e,
                JobEvent::State {
                    state: State::Running,
                    ..
                }
            )
        });
        // Sent while the engine thread is in the first step, then that step ends.
        session.send(Command::CancelJob { job });
        permit.send(()).unwrap();
        let (_, own) = follow(&session, &wakes, &mut events, started, ended);
        assert!(
            matches!(
                own.last(),
                Some(JobEvent::Ended {
                    state: State::Cancelled,
                    failure: None,
                    ..
                })
            ),
            "{own:?}"
        );
        heard.until(&Told::Ended("cancelled", Err(TaskError::Cancelled)));
        // The engine goes on: a resize's frame comes, which a second step, held for its
        // permit, would hold back.
        let sent = session.send(Command::Resize {
            width: 80,
            height: 60,
        });
        until(&session, &wakes, frame_after(sent));
        assert_eq!(heard.began("cancelled"), 1);
        // Cancelling a job that has ended changes nothing.
        let sent = session.send(Command::CancelJob { job });
        session.send(Command::Resize {
            width: 64,
            height: 48,
        });
        let events = until(&session, &wakes, frame_after(sent));
        assert!(failures(&events).is_empty(), "{events:?}");
        drop(permit);
        drop(session);
        remove(&path);
    }

    #[test]
    fn waiting_tasks_step_in_darktable_s_order() {
        let gpu = gpu();
        let (session, _wakes) = start_with(&gpu, &[], synthetic);
        let (told, mut heard) = Heard::start();
        let (foreground, go) = Synthetic::new("fg", Queue::UserForeground, 8, &told).held();
        let (background, permit) = Synthetic::new("bg", Queue::UserBackground, 3, &told).gated(1);
        session.send(Command::Synthetic(foreground));
        session.send(Command::Synthetic(background));
        // The background task's first step holds the engine thread while the foreground's
        // arrives, so both wait for the next turn.
        heard.until(&Told::Began("bg", 1));
        go.send(()).unwrap();
        heard.until(&Told::Handed("fg"));
        permit.send(()).unwrap();
        heard.until(&Told::Ended("fg", Ok(8)));
        heard.until(&Told::Ended("bg", Ok(3)));
        // darktable's rule, each step added to its queue as a job: a foreground head
        // starts at priority 4 and a background one at 0, which gains one each turn it
        // loses, a tie going to the earlier queue, so it wins once at 5.
        let expected = [
            ("bg", 1),
            ("fg", 1),
            ("fg", 2),
            ("fg", 3),
            ("fg", 4),
            ("fg", 5),
            ("bg", 2),
            ("fg", 6),
            ("fg", 7),
            ("fg", 8),
            ("bg", 3),
        ];
        assert_eq!(heard.steps(), expected);
    }

    /// The session keeps the latest [`RETRIES_KEPT`] retries, the oldest dropped past
    /// them, and each is taken once (decision 72).
    #[test]
    fn the_latest_64_retries_are_kept_and_each_is_taken_once() {
        // Job numbers come only from a control.
        let control = apertrust_base::jobs::Control::start(|_| {});
        let ids: Vec<JobId> = (0..=RETRIES_KEPT)
            .map(|_| {
                let job = jobs::Job::new("test", "a job to number", |_| Ok(()));
                control.add(Queue::SystemBackground, job)
            })
            .collect();
        let retries = Retries::default();
        for &job in &ids {
            retries.keep(job, Command::Reset, Numbering::of(1));
        }
        let kept = Some((Command::Reset, Numbering::of(1)));
        assert_eq!(RETRIES_KEPT, 64);
        assert_eq!(retries.take(ids[0]), None, "the oldest is dropped");
        assert_eq!(retries.take(ids[1]), kept);
        assert_eq!(retries.take(ids[1]), None, "used once");
        assert_eq!(retries.take(ids[RETRIES_KEPT]), kept);
    }

    /// The session keeps the disk cache it is handed within its limit (decision 76): the
    /// start's walk finds it past the limit and evicts, and a limit lowered by
    /// `CacheCommand::Limit` evicts again; a session with none starts as every other
    /// test's does.
    #[test]
    fn the_session_keeps_the_cache_it_is_handed_within_its_limit() {
        use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
        // An entry's file: its mark, the version's length, the version and its bytes.
        const ENTRY: u64 = 4 + 4 + 1 + 1000;
        let gpu = gpu();
        let photo = scratch("cache");
        let cache = Cache::create(photo.parent().unwrap().join("cache")).expect("a cache");
        let cache = Arc::new(cache);
        for slot in 0u64..10 {
            let entry = cache.write(THUMBNAILS, &slot.to_le_bytes(), b"v", &[0; 1000]);
            entry.expect("an entry is written");
        }
        let options = CacheOptions {
            cache: Arc::clone(&cache),
            limit: Limit::Bytes(5 * ENTRY),
        };
        let session = Session::spawn(
            gpu,
            OPERATIONS,
            &[],
            BUILD,
            ViewOptions::default(),
            Some(options),
            Arc::new(|| {}),
            loading(synthetic),
        );
        let within = |limit: u64| {
            let deadline = Instant::now() + TEST_WAIT;
            while !cache
                .sizes()
                .is_some_and(|sizes| sizes.limited().bytes <= limit * 9 / 10)
            {
                assert!(Instant::now() < deadline, "the cache is evicted in time");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        within(5 * ENTRY);
        session.send(Command::Cache(CacheCommand::Limit(Limit::Bytes(2 * ENTRY))));
        within(2 * ENTRY);
        assert_eq!(cache.walk(&|| false).unwrap().unwrap().limited().entries, 1);
        drop(session);
        remove(&photo);
    }

    /// The bytes of each thumbnail [`with_cache`] writes: its mark, the version's length, a
    /// one-byte version and a thousand bytes.
    const CACHED: u64 = 4 + 4 + 1 + 1000;

    /// The limit [`with_cache`]'s sessions keep their cache within, far past what they hold.
    const ROOMY: apertrust_base::cache::Limit = apertrust_base::cache::Limit::Bytes(1 << 30);

    /// Thumbnails for the slots `slots` in `cache`, each [`CACHED`] bytes.
    fn cache_thumbnails(cache: &apertrust_base::cache::Cache, slots: std::ops::Range<u64>) {
        for slot in slots {
            let entry = cache.write(
                apertrust_base::cache::THUMBNAILS,
                &slot.to_le_bytes(),
                b"v",
                &[0; 1000],
            );
            entry.expect("an entry is written");
        }
    }

    /// A session handed a cache of `entries` thumbnails in a folder of the test's own,
    /// within [`ROOMY`], once its start's walk has counted them: the session, its wakes, the
    /// cache, and a path in the folder for [`remove`].
    fn with_cache(
        gpu: &GpuContext,
        name: &str,
        entries: u64,
    ) -> (
        Session,
        Receiver<()>,
        Arc<apertrust_base::cache::Cache>,
        PathBuf,
    ) {
        let photo = scratch(name);
        let cache = apertrust_base::cache::Cache::create(photo.parent().unwrap().join("cache"));
        let cache = Arc::new(cache.expect("a cache"));
        cache_thumbnails(&cache, 0..entries);
        let (woken, wakes) = mpsc::channel();
        let wake = move || {
            let _ = woken.send(());
        };
        let options = CacheOptions {
            cache: Arc::clone(&cache),
            limit: ROOMY,
        };
        let session = Session::spawn(
            gpu.clone(),
            OPERATIONS,
            &[],
            BUILD,
            ViewOptions::default(),
            Some(options),
            Arc::new(wake),
            open::testing::loading(synthetic),
        );
        let deadline = Instant::now() + TEST_WAIT;
        while cache.sizes().is_none() {
            assert!(Instant::now() < deadline, "the start's walk ends in time");
            std::thread::sleep(Duration::from_millis(1));
        }
        (session, wakes, cache, photo)
    }

    /// The thumbnails' usage an [`Event::Cache`] tells.
    fn thumbnails_told(event: &Event) -> Option<apertrust_base::cache::Usage> {
        match event {
            Event::Cache(CacheEvent::Sizes { sizes, .. }) => {
                Some(sizes.of(apertrust_base::cache::THUMBNAILS))
            }
            _ => None,
        }
    }

    /// The error the command numbered `command` was refused with, among `events`.
    fn refusal(events: &[Event], command: u64) -> Option<&SessionError> {
        events.iter().find_map(|e| match e {
            Event::Failed(SessionError::Refused { command: c, error }) if *c == command => {
                Some(&**error)
            }
            _ => None,
        })
    }

    /// `Sizes` is answered at once with what the session's handle counts, then again by a
    /// walk, which counts what another process wrote meanwhile; its answer comes last, so
    /// it is the fact a client keeps.
    #[test]
    fn sizes_are_told_from_the_count_at_once_then_walked_again() {
        use apertrust_base::cache::{Cache, Usage};
        let gpu = gpu();
        let (session, wakes, cache, photo) = with_cache(&gpu, "cache-sizes", 4);
        cache_thumbnails(&Cache::open(cache.folder()), 4..6);

        session.send(Command::Cache(CacheCommand::Sizes));
        let six = |e: &Event| thumbnails_told(e).is_some_and(|usage| usage.entries == 6);
        let events = until(&session, &wakes, six);
        let told: Vec<_> = events.iter().filter_map(thumbnails_told).collect();
        let usage = |entries| Usage {
            entries,
            bytes: entries * CACHED,
        };
        assert_eq!(told, [usage(4), usage(6)]);
        let Some(Event::Cache(CacheEvent::Sizes { limited, limit, .. })) = events.last() else {
            panic!("the walk's answer comes last: {events:?}");
        };
        assert_eq!((*limited, *limit), (usage(6), ROOMY));
        drop(session);
        remove(&photo);
    }

    /// A Clear is a cancellable `UserBackground` job, its row's title, progress, detail
    /// and outcome its own messages, and as it ends it tells the sizes again, with the
    /// kind empty.
    #[test]
    fn a_clear_is_a_job_with_a_row_and_tells_the_sizes_as_it_ends() {
        use apertrust_base::cache::{THUMBNAILS, Usage};
        let gpu = gpu();
        let (session, wakes, cache, photo) = with_cache(&gpu, "cache-clear", 10);

        let clear = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
        let mut events = Vec::new();
        let (job, own) = follow(&session, &wakes, &mut events, clear, ended);
        assert_eq!(
            own.first(),
            Some(&JobEvent::Added {
                job,
                kind: "cache-clear",
                queue: Some(Queue::UserBackground),
                title: Message::new("job-cache-clear").with("kind", "thumbnails"),
                cancellable: true,
                destination: None,
                detail: None,
                progress: jobs::Progress::default(),
                retries: None,
                quiet: false,
            })
        );
        let progress: Vec<_> = own
            .iter()
            .filter_map(|e| match e {
                JobEvent::Progress { done, total, .. } => Some(jobs::Progress {
                    done: *done,
                    total: *total,
                }),
                _ => None,
            })
            .collect();
        assert_eq!(
            progress.first().map(|p| p.total),
            Some(Some(10)),
            "{progress:?}"
        );
        let done = jobs::Progress {
            done: 10,
            total: Some(10),
        };
        assert_eq!(progress.last(), Some(&done));
        let detail = own.iter().rev().find_map(|e| match e {
            JobEvent::Detail { detail, .. } => Some(detail.clone()),
            _ => None,
        });
        let now = Message::new("job-cache-clear-now")
            .with("done", 10u64)
            .with("total", 10u64);
        assert_eq!(detail, Some(Some(now)));
        // 10,090 bytes: 10 kB.
        let cleared = Message::new("job-cache-cleared")
            .with("kind", "thumbnails")
            .with("entries", 10u64)
            .with(
                "size",
                crate::jobs::Argument::Decimals {
                    value: 10.0,
                    at_least: 0,
                },
            )
            .with("unit", "kb");
        assert!(
            matches!(
                own.last(),
                Some(JobEvent::Ended {
                    state: State::Finished,
                    outcome: Some(outcome),
                    failure: None,
                    ..
                }) if *outcome == cleared
            ),
            "{own:?}"
        );
        // The sizes, before the job's end, the kind empty.
        let told = events.iter().filter_map(thumbnails_told).next_back();
        assert_eq!(told, Some(Usage::default()));
        assert_eq!(
            cache.walk(&|| false).unwrap().unwrap().of(THUMBNAILS),
            Usage::default()
        );
        drop(session);
        remove(&photo);
    }

    /// A Clear cancelled stops before its next removal: the entries it reached are gone,
    /// the rest stay, and its outcome and the sizes say so.
    #[test]
    fn a_clear_cancelled_stops_before_its_next_removal() {
        use apertrust_base::cache::{THUMBNAILS, Usage};
        let gpu = gpu();
        let (session, wakes, cache, photo) = with_cache(&gpu, "cache-clear-cancelled", 10);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldClear(hold));
        let clear = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
        // Held as it tells none done, then after each of two removals.
        for _ in 0..2 {
            begun
                .recv_timeout(TEST_WAIT)
                .expect("the clear tells its progress");
            permit.send(()).unwrap();
        }
        begun
            .recv_timeout(TEST_WAIT)
            .expect("the clear tells its progress");
        let mut events = Vec::new();
        let (job, _) = follow(&session, &wakes, &mut events, clear, |_| true);
        session.send(Command::CancelJob { job });
        let stopping = |e: &JobEvent| {
            matches!(
                e,
                JobEvent::State {
                    state: State::Cancelled,
                    ..
                }
            )
        };
        follow(&session, &wakes, &mut events, clear, stopping);
        drop(permit);

        let (_, own) = follow(&session, &wakes, &mut events, clear, ended);
        let cancelled = Message::new("job-cache-clear-cancelled")
            .with("kind", "thumbnails")
            .with("entries", 2u64)
            .with(
                "size",
                crate::jobs::Argument::Decimals {
                    value: 2.0,
                    at_least: 1,
                },
            )
            .with("unit", "kb");
        assert!(
            matches!(
                own.last(),
                Some(JobEvent::Ended {
                    state: State::Cancelled,
                    outcome: Some(outcome),
                    failure: None,
                    ..
                }) if *outcome == cancelled
            ),
            "{own:?}"
        );
        let left = Usage {
            entries: 8,
            bytes: 8 * CACHED,
        };
        let told = events.iter().filter_map(thumbnails_told).next_back();
        assert_eq!(told, Some(left));
        assert_eq!(cache.walk(&|| false).unwrap().unwrap().of(THUMBNAILS), left);
        drop(session);
        remove(&photo);
    }

    /// A Clear is refused for a kept kind, for a kind a Clear is clearing already, and
    /// with no cache, where the sizes say there is none.
    #[test]
    fn a_clear_is_refused_for_a_kept_kind_one_under_way_and_no_cache() {
        use apertrust_base::cache::{LIBRARIES, THUMBNAILS};
        let gpu = gpu();
        let (session, wakes, _cache, photo) = with_cache(&gpu, "cache-refused", 3);
        let kept = session.send(Command::Cache(CacheCommand::Clear { kind: LIBRARIES }));
        let events = until(
            &session,
            &wakes,
            |e| matches!(e, Event::Failed(SessionError::Refused { command, .. }) if *command == kept),
        );
        assert!(
            matches!(
                refusal(&events, kept),
                Some(SessionError::CacheKept { kind }) if *kind == LIBRARIES
            ),
            "{events:?}"
        );

        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldClear(hold));
        let first = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
        begun.recv_timeout(TEST_WAIT).expect("the clear begins");
        let again = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
        let mut events = until(
            &session,
            &wakes,
            |e| matches!(e, Event::Failed(SessionError::Refused { command, .. }) if *command == again),
        );
        assert!(
            matches!(
                refusal(&events, again),
                Some(SessionError::CacheClearing { kind }) if *kind == THUMBNAILS
            ),
            "{events:?}"
        );
        drop(permit);
        follow(&session, &wakes, &mut events, first, ended);
        drop(session);
        remove(&photo);

        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let none = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
        session.send(Command::Cache(CacheCommand::Sizes));
        let events = until(&session, &wakes, |e| matches!(e, Event::Cache(_)));
        assert!(
            matches!(refusal(&events, none), Some(SessionError::NoCache)),
            "{events:?}"
        );
        assert!(matches!(
            events.last(),
            Some(Event::Cache(CacheEvent::NoCache))
        ));
    }

    #[test]
    fn a_job_s_events_reach_the_client_in_order_its_added_naming_its_command() {
        let gpu = gpu();
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let (told, _heard) = Heard::start();
        // The first reports its whole row (decision 72), the second its title and
        // progress alone.
        let jobs = [
            ("first", Queue::UserBackground, 3, true, true),
            ("second", Queue::UserForeground, 2, false, false),
        ];
        let started = jobs.map(|(label, queue, steps, cancellable, reporting)| {
            let job = Synthetic::new(label, queue, steps, &told);
            let job = if cancellable { job.cancellable() } else { job };
            let job = if reporting { job.reporting() } else { job };
            session.send(Command::Synthetic(job))
        });
        let mut events = Vec::new();
        for ((label, queue, steps, cancellable, reporting), command) in
            jobs.into_iter().zip(started)
        {
            let (job, own) = follow(&session, &wakes, &mut events, command, ended);
            let steps = Message::new("job-synthetic-steps").with("steps", steps);
            let mut expected = vec![
                JobEvent::Added {
                    job,
                    kind: "synthetic",
                    queue: Some(queue),
                    title: Message::new("job-synthetic"),
                    cancellable,
                    destination: reporting.then(|| Destination::Folder(label.into())),
                    detail: reporting.then(|| Message::new("job-synthetic-queued")),
                    progress: jobs::Progress {
                        done: 0,
                        total: reporting.then_some(1),
                    },
                    retries: None,
                    quiet: false,
                },
                JobEvent::State {
                    job,
                    state: State::Queued,
                },
                JobEvent::State {
                    job,
                    state: State::Running,
                },
            ];
            if reporting {
                expected.extend([
                    JobEvent::Detail {
                        job,
                        detail: Some(Message::new("job-synthetic-detail")),
                    },
                    JobEvent::Destination {
                        job,
                        destination: Destination::File(Path::new(label).join("done")),
                    },
                ]);
            }
            expected.extend([
                JobEvent::Title { job, title: steps },
                JobEvent::Progress {
                    job,
                    done: 1,
                    total: Some(1),
                },
                JobEvent::Ended {
                    job,
                    state: State::Finished,
                    outcome: reporting.then(|| Message::new("job-synthetic-done")),
                    failure: None,
                    at: std::time::SystemTime::UNIX_EPOCH,
                    offers: if reporting {
                        vec![Offer::Retry { items: 1 }]
                    } else {
                        Vec::new()
                    },
                },
            ]);
            // The end's time is the control's clock: compared apart.
            let mut own = own;
            if let Some(JobEvent::Ended { at, .. }) = own.last_mut() {
                *at = std::time::SystemTime::UNIX_EPOCH;
            }
            assert_eq!(own, expected);
        }
        // Only `Added` names a command.
        for event in &events {
            if let Event::Job { event, command } = event {
                assert_eq!(command.is_some(), matches!(event, JobEvent::Added { .. }));
            }
        }
    }

    /// The observer's map of the jobs shown: each from its `Added` to its `Ended`, with
    /// whether it can be cancelled, the rest of its row leaving the map as it was; so a
    /// cancel stops one that can be, is refused for one that cannot, and changes nothing
    /// once it has ended.
    #[test]
    fn the_observer_keeps_each_job_shown_from_its_added_to_its_end() {
        let (woken, wakes) = mpsc::channel();
        let (outbox, drain) = outbox::channel(Arc::new(move || {
            let _ = woken.send(());
        }));
        let (inbox, _tasks) = mpsc::channel();
        let mut jobs = Jobs::start(outbox, inbox);
        let shown = |jobs: &Jobs| -> Vec<(JobId, bool)> {
            let shown = jobs.shown.lock().unwrap_or_else(PoisonError::into_inner);
            shown
                .iter()
                .map(|(job, cancellable)| (*job, *cancellable))
                .collect()
        };
        let mut events = Vec::new();
        let mut until = |job: JobId, last: fn(&JobEvent) -> bool| {
            while !events
                .iter()
                .any(|e| matches!(e, Event::Job { event, .. } if event.job() == job && last(event)))
            {
                wakes
                    .recv_timeout(TEST_WAIT)
                    .expect("the job's events come in time");
                events.extend(drain.events());
            }
        };
        let (told, _heard) = Heard::start();
        // Each held before it hands its task, its detail and destination reported.
        let (first, _go) = Synthetic::new("first", Queue::UserBackground, 1, &told)
            .cancellable()
            .reporting()
            .held();
        let (second, go) = Synthetic::new("second", Queue::UserBackground, 1, &told)
            .reporting()
            .held();
        let one = jobs.add(1, first.queue, |tasks| first.job(tasks));
        let two = jobs.add(2, second.queue, |tasks| second.job(tasks));
        assert_eq!(shown(&jobs), [(one, true), (two, false)]);
        until(one, |e| matches!(e, JobEvent::Destination { .. }));
        assert_eq!(shown(&jobs), [(one, true), (two, false)]);

        // Cancelled as it waits, it ends and goes.
        assert_eq!(jobs.cancel(one).ok(), Some(true));
        until(one, ended);
        assert_eq!(shown(&jobs), [(two, false)]);
        assert!(matches!(
            jobs.cancel(two),
            Err(SessionError::NotCancellable { job }) if job == two
        ));
        // Its go gone, the second ends without handing its task.
        drop(go);
        until(two, ended);
        assert_eq!(shown(&jobs), []);
        // Ended, its cancel is not taken.
        assert_eq!(jobs.cancel(two).ok(), Some(false));
    }

    #[test]
    fn a_job_that_panics_or_fails_ends_failed_and_the_session_goes_on() {
        let gpu = gpu();
        let path = scratch("failed-job");
        let (session, wakes) = beside_a_viewport(&gpu, &path);
        let (told, mut heard) = Heard::start();
        let faults = [
            ("body", Fault::BodyPanics),
            ("panics", Fault::StepPanics(2)),
            ("fails", Fault::StepFails(1)),
            ("refused", Fault::StepInvalid(2)),
            // Its last step, which hands the body its result.
            ("refused-last", Fault::StepInvalid(3)),
        ];
        let mut events = Vec::new();
        for (label, fault) in faults {
            let job = Synthetic::new(label, Queue::UserBackground, 3, &told).fault(fault);
            let command = session.send(Command::Synthetic(job));
            let (_, own) = follow(&session, &wakes, &mut events, command, ended);
            let Some(JobEvent::Ended {
                state: State::Finished,
                failure: Some(failure),
                ..
            }) = own.last()
            else {
                panic!("{label} did not end failed: {own:?}");
            };
            let cause = match fault {
                Fault::BodyPanics => jobs::Failure::PANICKED,
                _ => "synthetic",
            };
            assert_eq!(failure.cause, cause, "{label}: {failure:?}");
        }
        // The tasks the GPU refused told their bodies why, before the jobs ended, the one
        // refused in its last step too, never its result.
        heard.steps();
        for label in ["refused", "refused-last"] {
            let refused = |told: &Told| matches!(told, Told::Ended(l, Err(TaskError::Failed(_))) if *l == label);
            assert!(heard.seen.iter().any(refused), "{label}: {:?}", heard.seen);
            let answered = |told: &Told| matches!(told, Told::Ended(l, Ok(_)) if *l == label);
            assert!(
                !heard.seen.iter().any(answered),
                "{label}: {:?}",
                heard.seen
            );
        }
        // The session goes on: a change renders, and a job runs to its end.
        let sent = session.send(set("brightness", ControlValue::Number(-0.5), false));
        until(&session, &wakes, frame_after(sent));
        let after = Synthetic::new("after", Queue::UserBackground, 3, &told);
        session.send(Command::Synthetic(after));
        heard.until(&Told::Ended("after", Ok(3)));
        drop(session);
        remove(&path);
    }

    #[test]
    fn a_session_ends_with_a_gpu_job_that_cannot_be_cancelled_in_flight() {
        let gpu = gpu();
        let path = scratch("job-at-drop");
        let (session, wakes) = beside_a_viewport(&gpu, &path);
        let (told, mut heard) = Heard::start();
        let (stubborn, go) = Synthetic::new("stubborn", Queue::UserBackground, 40, &told).held();
        let stubborn = session.send(Command::Synthetic(stubborn));
        let yielding = Synthetic::new("yielding", Queue::UserBackground, 100_000, &told);
        session.send(Command::Synthetic(yielding.cancellable()));
        heard.until(&Told::Began("yielding", 1));
        let mut events = Vec::new();
        let (job, _) = follow(&session, &wakes, &mut events, stubborn, |e| {
            matches!(
                e,
                JobEvent::State {
                    state: State::Running,
                    ..
                }
            )
        });
        // It cannot be cancelled from its progress.
        let cancel = session.send(Command::CancelJob { job });
        until(&session, &wakes, |e| {
            matches!(e, Event::Failed(SessionError::Refused { command, error })
                if *command == cancel && matches!(**error, SessionError::NotCancellable { job: refused } if refused == job))
        });

        let (ended, done) = mpsc::channel();
        std::thread::spawn(move || {
            drop(session);
            let _ = ended.send(());
        });
        // The session's end cancels the job that can be, and finishes the other, whose
        // body hands its task only now, as the control shuts down.
        heard.until(&Told::Ended("yielding", Err(TaskError::Cancelled)));
        go.send(()).unwrap();
        heard.until(&Told::Ended("stubborn", Ok(40)));
        done.recv_timeout(TEST_WAIT)
            .expect("the session ends once the job that cannot be cancelled has finished");
        remove(&path);
    }

    #[test]
    fn a_task_that_has_stepped_outlasts_the_stack_s_limit_of_thirty() {
        let gpu = gpu();
        let (session, _wakes) = start_with(&gpu, &[], synthetic);
        let (told, mut heard) = Heard::start();
        let newer = Synthetic::new("newer", Queue::SystemForeground, 1, &told).tasks(31);
        let (newer, go) = newer.held();
        let (started, permit) =
            Synthetic::new("started", Queue::SystemForeground, 2, &told).gated(1);
        session.send(Command::Synthetic(newer));
        session.send(Command::Synthetic(started));
        // The first step holds the engine thread while 31 newer tasks arrive, so the stack
        // holds the stepped task under 31 that have not stepped.
        heard.until(&Told::Began("started", 1));
        go.send(()).unwrap();
        heard.until(&Told::Handed("newer"));
        permit.send(()).unwrap();
        heard.until(&Told::Ended("started", Ok(2)));
        // Past 30 the oldest that had not stepped went, the first two handed.
        let ends = heard.ends("newer", 31);
        assert_eq!(
            ends[..2],
            [Err(TaskError::Stopped), Err(TaskError::Stopped)]
        );
        assert!(ends[2..].iter().all(|end| *end == Ok(1)), "{ends:?}");
    }

    /// A task asleep whose job is cancelled is dropped at the next step, with nothing left
    /// to wake, and its body hears it cancelled.
    #[test]
    fn a_task_asleep_is_dropped_as_its_job_is_cancelled() {
        let mut driven = Driven::new(&[]);
        let (told, mut heard) = Heard::start();
        let synthetic = Synthetic::new("asleep", Queue::UserBackground, 2, &told)
            .cancellable()
            .fault(Fault::StepSleeps(1));
        let job = (driven.engine.jobs).add(0, Queue::UserBackground, |tasks| synthetic.job(tasks));
        heard.until(&Told::Handed("asleep"));
        for item in driven.inbox.try_iter() {
            if let Inbox::Task(waiting) = item {
                driven.engine.jobs.background.add(waiting);
            }
        }
        driven.engine.jobs.step(&driven.gpu);
        let background = &driven.engine.jobs.background;
        assert!(background.wakes_at().is_some() && !background.waiting());
        assert!(driven.engine.jobs.control.cancel(job));
        driven.engine.jobs.step(&driven.gpu);
        assert_eq!(driven.engine.jobs.background.wakes_at(), None);
        heard.until(&Told::Ended("asleep", Err(TaskError::Cancelled)));
    }

    /// A task asleep has stepped, so it counts in the stack's limit of 30 and is never the
    /// one that goes: past 30, the oldest that has not stepped does. Woken, it runs to its
    /// end, and no other task is stopped.
    #[test]
    fn a_task_asleep_keeps_its_place_in_the_stack_s_limit() {
        fn take(driven: &mut Driven) {
            for item in driven.inbox.try_iter() {
                if let Inbox::Task(waiting) = item {
                    driven.engine.jobs.background.add(waiting);
                }
            }
        }
        let mut driven = Driven::new(&[]);
        let (told, mut heard) = Heard::start();
        let foreground = Queue::SystemForeground;
        let sleeper = Synthetic::new("sleeper", foreground, 2, &told).fault(Fault::StepSleeps(1));
        let job = (driven.engine.jobs).add(0, foreground, |tasks| sleeper.job(tasks));
        heard.until(&Told::Handed("sleeper"));
        take(&mut driven);
        driven.engine.jobs.step(&driven.gpu);
        assert!(driven.engine.jobs.background.wakes_at().is_some(), "asleep");
        let many = Synthetic::new("many", foreground, 1, &told).tasks(30);
        (driven.engine.jobs).add(0, foreground, |tasks| many.job(tasks));
        heard.until(&Told::Handed("many"));
        take(&mut driven);
        assert_eq!(heard.ends("many", 1), [Err(TaskError::Stopped)]);
        driven.engine.jobs.background.wake_job(job);
        let deadline = Instant::now() + TEST_WAIT;
        let ended = |seen: &[Told], label| {
            (seen.iter())
                .filter(|told| matches!(told, Told::Ended(l, _) if *l == label))
                .count()
        };
        while ended(&heard.seen, "sleeper") < 1 || ended(&heard.seen, "many") < 30 {
            driven.engine.jobs.step(&driven.gpu);
            heard.steps();
            assert!(Instant::now() < deadline, "heard {:?}", heard.seen);
        }
        assert!(heard.seen.contains(&Told::Ended("sleeper", Ok(2))));
        let ends = heard.ends("many", 30);
        assert!(ends[1..].iter().all(|end| *end == Ok(1)), "{ends:?}");
    }

    #[test]
    fn a_panic_ending_the_jobs_still_lets_the_session_end() {
        let mut driven = Driven::new(&[]);
        let (told, mut heard) = Heard::start();
        // It cannot be cancelled, so the control's end waits for its body, which waits
        // for a task no one has stepped yet.
        let waiting = Synthetic::new("waiting", Queue::UserBackground, 3, &told);
        driven.run([Command::Synthetic(waiting)]);
        heard.until(&Told::Handed("waiting"));
        let Driven {
            mut engine, inbox, ..
        } = driven;
        engine.jobs.panic_in_finish = true;
        let (ended, done) = mpsc::channel();
        std::thread::spawn(move || {
            let panicked = catch_unwind(AssertUnwindSafe(|| engine.finish(inbox))).is_err();
            let _ = ended.send(panicked);
        });
        let panicked = done
            .recv_timeout(TEST_WAIT)
            .expect("the jobs end after the panic");
        assert!(panicked, "the panic goes on once the jobs have ended");
        heard.until(&Told::Ended("waiting", Err(TaskError::Stopped)));
    }

    /// Every event's kind, stated again by a match with no catch-all, so a new variant
    /// stops this test from building until its kind is decided (decision 59, rule 1).
    fn kind(event: &Event) -> Topic {
        match event {
            Event::OpenPreview(_) => Topic::Fact(Fact::OpenPreview),
            Event::Opened(_) => Topic::Notice,
            Event::Values(_) => Topic::Fact(Fact::Values),
            Event::Frame(_) => Topic::Fact(Fact::Frame),
            Event::Scopes(_) => Topic::Fact(Fact::Scopes),
            Event::Picker { .. } => Topic::Fact(Fact::Picker),
            Event::Saved { .. } => Topic::Notice,
            Event::Batch(_) => Topic::Notice,
            Event::Job { event, .. } => match *event {
                JobEvent::Added { .. } | JobEvent::Ended { .. } => Topic::Notice,
                JobEvent::Progress { job, .. } => Topic::Fact(Fact::Progress(job)),
                JobEvent::Title { job, .. } => Topic::Fact(Fact::Title(job)),
                JobEvent::Detail { job, .. } => Topic::Fact(Fact::Detail(job)),
                JobEvent::Destination { job, .. } => Topic::Fact(Fact::Destination(job)),
                JobEvent::State { job, .. } => Topic::Fact(Fact::State(job)),
            },
            Event::Export { status, .. } => match status {
                ExportStatus::Started { .. }
                | ExportStatus::Done { .. }
                | ExportStatus::Finished(_) => Topic::Notice,
            },
            Event::ExportPreview { .. } => Topic::Fact(Fact::ExportPreview),
            Event::Summary { .. } => Topic::Fact(Fact::Summary),
            Event::Library(event) => match event {
                LibraryEvent::Opened { .. }
                | LibraryEvent::Subfolders { .. }
                | LibraryEvent::SubfoldersOf { .. }
                | LibraryEvent::Listed { .. }
                | LibraryEvent::Failed { .. }
                | LibraryEvent::Taken { .. }
                | LibraryEvent::Closed { .. }
                | LibraryEvent::Thumbnail { .. }
                | LibraryEvent::PhotoThumbnail { .. }
                | LibraryEvent::Walked { .. }
                | LibraryEvent::SourceListed { .. }
                | LibraryEvent::SourceTaken { .. }
                | LibraryEvent::SourceFailed { .. }
                | LibraryEvent::SourceChecked { .. }
                | LibraryEvent::Volumes { .. }
                | LibraryEvent::CardIn { .. }
                | LibraryEvent::CardOut { .. }
                | LibraryEvent::ImportPreview { .. }
                | LibraryEvent::Imported { .. } => Topic::Notice,
            },
            Event::Cache(event) => match event {
                CacheEvent::Sizes { .. } | CacheEvent::NoCache => Topic::Fact(Fact::Cache),
            },
            Event::History(_) => Topic::Fact(Fact::History),
            Event::Selection(_) => Topic::Fact(Fact::Selection),
            Event::View(_) => Topic::Fact(Fact::View),
            Event::Rating(_) => Topic::Fact(Fact::Rating),
            Event::Metadata(_) => Topic::Fact(Fact::Metadata),
            Event::Rated { .. } => Topic::Notice,
            Event::Failed(_) => Topic::Notice,
        }
    }

    #[test]
    fn every_event_states_whether_it_is_a_fact_or_a_notice() {
        let gpu = gpu();
        let path = scratch("topics");
        let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
        session.send(Command::Resize {
            width: 64,
            height: 48,
        });
        let mut events = open_live(&session, &wakes, &path);
        session.send(Command::Scopes(Some(Graphs::default())));
        let sent = session.send(set("brightness", ControlValue::Number(0.2), true));
        events.extend(until(&session, &wakes, |e| matches!(e, Event::Scopes(_))));
        let saved = |e: &Event| matches!(e, Event::Saved { through, .. } if *through >= sent);
        if !events.iter().any(saved) {
            events.extend(until(&session, &wakes, saved));
        }
        // Two jobs, whose facts are their own, each reporting its whole row.
        let (told, _heard) = Heard::start();
        let mut ids = Vec::new();
        for label in ["first", "second"] {
            let job = Synthetic::new(label, Queue::UserBackground, 2, &told).reporting();
            let command = session.send(Command::Synthetic(job));
            ids.push(follow(&session, &wakes, &mut events, command, ended).0);
        }
        drop(session);
        let one = ids[0];
        events.extend([
            Event::Export {
                job: one,
                status: ExportStatus::Started {
                    index: 0,
                    source: path.clone(),
                },
            },
            Event::Export {
                job: one,
                status: ExportStatus::Done {
                    index: 0,
                    result: PhotoResult::Failed(Failure {
                        cause: Cause::Render,
                        file: None,
                        message: "no".to_owned(),
                    }),
                },
            },
            Event::Export {
                job: one,
                status: ExportStatus::Finished(Summary::default()),
            },
            Event::ExportPreview {
                through: 1,
                preview: Box::new(ExportPreview {
                    problem: None,
                    sequence_added: false,
                    not_here: Vec::new(),
                    names: Vec::new(),
                    size: None,
                    folders: Vec::new(),
                }),
            },
            Event::Failed(SessionError::Stopped),
            Event::Rated {
                photo: path.clone(),
                rating: Rating::default(),
            },
            Event::Picker {
                through: 3,
                reading: None,
            },
            Event::Cache(CacheEvent::NoCache),
            Event::Cache(CacheEvent::sizes(
                Default::default(),
                apertrust_base::cache::Limit::Unlimited,
            )),
        ]);
        let folder = path.parent().unwrap().to_owned();
        events.extend(
            [
                LibraryEvent::Opened {
                    open: 1,
                    name: "topics".to_owned(),
                    folder,
                },
                LibraryEvent::Subfolders {
                    open: 1,
                    names: Vec::new(),
                },
                LibraryEvent::Listed {
                    open: 1,
                    photos: Vec::new(),
                    done: true,
                },
                LibraryEvent::Failed {
                    open: 1,
                    reason: "gone".to_owned(),
                },
                LibraryEvent::Taken {
                    open: 1,
                    times: Vec::new(),
                },
                LibraryEvent::Closed { open: 2 },
                LibraryEvent::Thumbnail {
                    open: 1,
                    photo: "A.ARW".to_owned(),
                    size: 256,
                    image: None,
                },
            ]
            .map(Event::Library),
        );
        let mut seen = BTreeSet::new();
        let mut jobs = BTreeSet::new();
        for event in &events {
            assert_eq!(event.topic(), kind(event), "{event:?}");
            seen.insert(format!("{:?}", std::mem::discriminant(event)));
            // `-d event` writes each with its kind, a job's with its name and job first.
            let line = outbox::line(event);
            if let Event::Job { event, .. } = event {
                jobs.insert(format!("{:?}", std::mem::discriminant(event)));
                let name = match event {
                    JobEvent::Added { .. } => "Job Added",
                    JobEvent::Progress { .. } => "Job Progress",
                    JobEvent::Title { .. } => "Job Title",
                    JobEvent::Detail { .. } => "Job Detail",
                    JobEvent::Destination { .. } => "Job Destination",
                    JobEvent::State { .. } => "Job State",
                    JobEvent::Ended { .. } => "Job Ended",
                };
                let start = format!("{name}, job {}", event.job());
                assert!(line.starts_with(&start), "{line}");
            }
            let kind = match event.topic() {
                Topic::Fact(_) => ", a fact",
                Topic::Notice => ", a notice",
            };
            assert!(line.ends_with(kind), "{line}");
        }
        // Every variant, the ones a session sent among them, the selection and the view as
        // the photo opened, and every job event.
        assert_eq!(seen.len(), 19, "{events:?}");
        assert_eq!(jobs.len(), 7, "{jobs:?}");
        // Each job's progress, title, detail, destination and state are facts of their
        // own.
        let topics: BTreeSet<Topic> = events.iter().map(Event::topic).collect();
        for job in ids {
            for fact in [
                Fact::Progress(job),
                Fact::Title(job),
                Fact::Detail(job),
                Fact::Destination(job),
                Fact::State(job),
            ] {
                assert!(topics.contains(&Topic::Fact(fact)), "{topics:?}");
            }
        }
        remove(&path);
    }

    /// Rule 5 within a batch: a refused command's failure, naming its number, comes before
    /// the values after it, and the values before the batch's frame.
    #[test]
    fn a_batch_s_refusal_comes_before_its_values_and_its_values_before_its_frame() {
        let path = scratch("batch-order");
        let mut driven = Driven::new(&[&Sample]);
        driven.open(&path);
        let first = driven.engine.applied + 1;
        let events = driven.run([
            set("nothing", ControlValue::Number(1.0), false),
            set("brightness", ControlValue::Number(0.4), false),
        ]);
        let through = driven.engine.applied;
        assert!(
            matches!(
                &events[..],
                [
                    Event::Failed(SessionError::Refused { command, error }),
                    Event::Values(values),
                    Event::Frame(frame),
                ] if *command == first
                    && matches!(**error, SessionError::Edit(EditError::UnknownControl { .. }))
                    && values.through == through
                    && frame.through == through
            ),
            "{events:?}"
        );
        remove(&path);
    }

    /// Over a drag, panning the view as it goes, the values, the views, the frames, their
    /// scopes readings and the saves each name a number that never decreases, and the last
    /// of each includes the drag's end, the view's its last pan.
    #[test]
    fn through_never_decreases_over_a_drag() {
        let gpu = gpu();
        let path = scratch("drag-through");
        let (session, wakes) = beside_a_viewport(&gpu, &path);
        session.send(Command::Scopes(Some(Graphs::default())));
        let (mut last, mut panned) = (0, 0);
        for step in 0..=40 {
            // 84 × 62 at 100% in 64 × 48: a centre from 0.4 to 0.6 across is never clamped.
            panned = session.send(Command::View(crate::view::View {
                scale: ViewScale::Factor(1.0),
                centre: [0.4 + 0.005 * step as f32, 0.5],
            }));
            let value = -1.0 + 0.05 * step as f32;
            last = session.send(set("brightness", ControlValue::Number(value), step == 40));
        }
        let counted = |e: &Event| matches!(e, Event::Scopes(r) if r.through >= last);
        let saved = |e: &Event| matches!(e, Event::Saved { through, .. } if *through >= last);
        let mut events = Vec::new();
        while !(events.iter().any(counted) && events.iter().any(saved)) {
            events.extend(until(&session, &wakes, |e| counted(e) || saved(e)));
        }
        let mut seen: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
        for event in &events {
            let (kind, through) = match event {
                Event::Values(values) => ("values", values.through),
                Event::View(state) => ("view", state.through),
                Event::Frame(frame) => ("frame", frame.through),
                Event::Scopes(reading) => ("scopes", reading.through),
                Event::Saved { through, .. } => ("saved", *through),
                _ => continue,
            };
            seen.entry(kind).or_default().push(through);
        }
        assert_eq!(seen.len(), 5, "{seen:?}");
        for (kind, throughs) in &seen {
            assert!(throughs.is_sorted(), "{kind}: {throughs:?}");
            if *kind == "view" {
                // The last pan's batch may end before the last change's.
                let told = throughs.last().copied().unwrap_or_default();
                assert!((panned..=last).contains(&told), "{kind}: {throughs:?}");
            } else {
                assert_eq!(throughs.last(), Some(&last), "{kind}: {throughs:?}");
            }
        }
        drop(session);
        remove(&path);
    }

    /// A folder of its own holding two raws and a subfolder, and a path in it, which
    /// [`remove`] takes.
    fn photo_folder(name: &str) -> (PathBuf, PathBuf) {
        let path = scratch(name);
        let folder = path.parent().unwrap().to_owned();
        for raw in ["B.ARW", "A.ARW"] {
            std::fs::write(folder.join(raw), [0u8; 4]).unwrap();
        }
        std::fs::create_dir(folder.join("Day 1")).unwrap();
        (folder, path)
    }

    fn open_folder(folder: &Path) -> Command {
        Command::Library(LibraryCommand::Open(library::Source::Folder(
            folder.to_owned(),
        )))
    }

    /// The library's events among `events` about the open numbered `open`.
    fn library_of(events: &[Event], open: u64) -> Vec<&LibraryEvent> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Library(event) if event.open() == open => Some(event),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_folder_opens_as_a_job_whose_events_name_the_open() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-open");
        let (session, wakes) = start_with(&gpu, &[], synthetic);

        let open = session.send(open_folder(&folder));
        let mut events = Vec::new();
        let (job, own) = follow(&session, &wakes, &mut events, open, ended);

        assert_eq!(
            own.first(),
            Some(&JobEvent::Added {
                job,
                kind: "folder",
                queue: Some(Queue::UserBackground),
                title: Message::new("job-folder").with("folder", folder.as_path()),
                cancellable: true,
                destination: None,
                detail: None,
                progress: jobs::Progress::default(),
                retries: None,
                quiet: false,
            })
        );
        assert!(
            matches!(
                own.last(),
                Some(JobEvent::Ended {
                    state: State::Finished,
                    failure: None,
                    ..
                })
            ),
            "{own:?}"
        );
        // Then the tree's walk, in the open's number, after the open's own photos are
        // listed.
        let walked =
            |e: &Event| matches!(e, Event::Library(LibraryEvent::Walked { done: true, .. }));
        if !events.iter().any(walked) {
            events.extend(until(&session, &wakes, walked));
        }
        let library = library_of(&events, open);
        let all = events.iter().filter(|e| matches!(e, Event::Library(_)));
        assert_eq!(all.count(), library.len());
        let at = |pick: fn(&&LibraryEvent) -> bool| library.iter().position(pick).unwrap();
        let listed_at = at(|e| matches!(e, LibraryEvent::Listed { done: true, .. }));
        let walked_at = at(|e| matches!(e, LibraryEvent::Walked { .. }));
        assert!(listed_at < walked_at, "{library:?}");
        let tree: Vec<&library::WalkedFolder> = library
            .iter()
            .flat_map(|e| match e {
                LibraryEvent::Walked { folders, .. } => folders.iter().collect(),
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(tree.len(), 2, "{tree:?}");
        assert_eq!((&tree[0].folder, tree[0].raws), (&folder, 2));
        assert_eq!(tree[0].subfolders, ["Day 1"]);
        assert_eq!((&tree[1].folder, tree[1].raws), (&folder.join("Day 1"), 0));
        // The open's own events, all before its job's end, sent by the same worker.
        let library: Vec<&LibraryEvent> = library
            .into_iter()
            .filter(|e| !matches!(e, LibraryEvent::Walked { .. }))
            .collect();
        let [
            LibraryEvent::Opened {
                name,
                folder: opened,
                ..
            },
            LibraryEvent::Subfolders { names, .. },
            LibraryEvent::Listed {
                photos, done: true, ..
            },
            LibraryEvent::Taken { times, .. },
        ] = library.as_slice()
        else {
            panic!("{library:?}");
        };
        assert_eq!(opened, &folder);
        assert_eq!(
            Some(name.as_str()),
            folder.file_name().and_then(|n| n.to_str())
        );
        assert_eq!(names, &["Day 1"]);
        let listed: Vec<&str> = photos.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(listed, ["A.ARW", "B.ARW"]);
        assert!(photos.iter().all(|p| p.edit == library::EditState::None));
        assert_eq!(times.len(), photos.len());
        // Opening a folder opens no photo.
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::Opened(_) | Event::Values(_)))
        );
        drop(session);
        remove(&path);
    }

    /// Whether `event` is the last batch of the walk numbered `open`.
    fn walk_done(open: u64) -> impl Fn(&Event) -> bool {
        move |e: &Event| matches!(e, Event::Library(LibraryEvent::Walked { open: o, done: true, .. }) if *o == open)
    }

    /// The opens whose walk sent anything among `events`.
    fn walks(events: &[Event]) -> Vec<u64> {
        let mut walks: Vec<u64> = events
            .iter()
            .filter_map(|e| match e {
                Event::Library(LibraryEvent::Walked { open, .. }) => Some(*open),
                _ => None,
            })
            .collect();
        walks.dedup();
        walks
    }

    /// A new root cancels the walk before it, and so does a close: a walk held once its
    /// root is listed sends nothing after either, though let go after them, while the new
    /// root's walk goes on. A folder opened inside the tree starts no walk of its own; the
    /// root opened again is walked again.
    #[test]
    fn a_new_root_or_a_close_cancels_the_walk_and_a_folder_inside_starts_none() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-walk-cancel");
        let (other, other_path) = photo_folder("library-walk-other");
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let mut events = Vec::new();
        for close in [false, true] {
            let (hold, begun, permit) = export_job::testing::Hold::new();
            session.send(Command::HoldWalk(hold));
            let held = session.send(open_folder(&folder));
            begun.recv_timeout(TEST_WAIT).expect("the walk begins");
            if close {
                let closed = session.send(Command::Library(LibraryCommand::Close));
                let is = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == closed);
                events.extend(until(&session, &wakes, is));
            } else {
                let next = session.send(open_folder(&other));
                events.extend(until(&session, &wakes, walk_done(next)));
            }
            drop(permit);
            // A walk after it, on the same queue, ends once the held one has run out.
            let after = session.send(open_folder(&other));
            events.extend(until(&session, &wakes, walk_done(after)));
            assert!(!walks(&events).contains(&held), "close {close}: {events:?}");
            events.clear();
        }

        // Inside the tree: no walk of its own.
        let inside = session.send(open_folder(&other.join("Day 1")));
        follow(&session, &wakes, &mut events, inside, ended);
        let root = session.send(open_folder(&folder));
        events.extend(until(&session, &wakes, walk_done(root)));
        assert!(!walks(&events).contains(&inside), "{events:?}");
        // The root again: walked again.
        let again = session.send(open_folder(&folder));
        events.extend(until(&session, &wakes, walk_done(again)));
        drop(session);
        remove(&path);
        remove(&other_path);
    }

    /// The walk waits while the root's own reading is held, and comes after its listing.
    #[test]
    fn the_walk_waits_for_the_root_s_reading() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-walk-waits");
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldFolder(hold));
        let open = session.send(open_folder(&folder));
        begun.recv_timeout(TEST_WAIT).expect("the reading begins");
        let mut events = Vec::new();
        let quiet = Instant::now() + Duration::from_millis(300);
        while Instant::now() < quiet {
            let _ = wakes.recv_timeout(Duration::from_millis(20));
            events.extend(session.events());
        }
        assert!(walks(&events).is_empty(), "{events:?}");
        drop(permit);
        events.extend(until(&session, &wakes, walk_done(open)));
        let library = library_of(&events, open);
        let listed = library
            .iter()
            .position(|e| matches!(e, LibraryEvent::Listed { done: true, .. }));
        let walked = library
            .iter()
            .position(|e| matches!(e, LibraryEvent::Walked { .. }));
        assert!(listed < walked, "{library:?}");
        drop(session);
        remove(&path);
    }

    /// Dropping the session mid-walk returns at once: the walk is cancelled, though it has
    /// no progress and would otherwise wait on its folders for ever.
    #[test]
    fn dropping_the_session_mid_walk_returns_promptly() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-walk-drop");
        let (session, _wakes) = start_with(&gpu, &[], synthetic);
        let (hold, begun, _permit) = export_job::testing::Hold::new();
        session.send(Command::HoldWalk(hold));
        session.send(open_folder(&folder));
        begun.recv_timeout(TEST_WAIT).expect("the walk begins");
        let started = Instant::now();
        drop(session);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        remove(&path);
    }

    /// A subfolder's subfolders are listed by a job of their own with no progress, answered
    /// in the open folder's number; with no folder open, nothing is listed.
    #[test]
    fn a_subfolder_s_subfolders_are_listed_as_a_job_in_the_open_s_number() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-subfolders");
        let day = folder.join("Day 1");
        std::fs::create_dir(day.join("Morning")).unwrap();
        std::fs::create_dir(day.join(".hidden")).unwrap();
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let mut events = Vec::new();
        let open = session.send(open_folder(&folder));
        follow(&session, &wakes, &mut events, open, ended);

        session.send(Command::Library(LibraryCommand::Subfolders {
            folder: day.clone(),
        }));
        // A job with no progress, which shows in no job event: its answer alone comes.
        let listed = |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
        events.extend(until(&session, &wakes, listed));
        let listed: Vec<_> = library_of(&events, open)
            .into_iter()
            .filter(|e| matches!(e, LibraryEvent::SubfoldersOf { .. }))
            .collect();
        assert_eq!(
            listed,
            [&LibraryEvent::SubfoldersOf {
                open,
                folder: day.clone(),
                names: vec!["Morning".to_owned()],
                unreadable: None,
            }]
        );

        // Closed, the folder's tree is gone: nothing is asked.
        let close = session.send(Command::Library(LibraryCommand::Close));
        let closed = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
        events.extend(until(&session, &wakes, closed));
        events.clear();
        session.send(Command::Library(LibraryCommand::Subfolders { folder: day }));
        let again = session.send(open_folder(&folder));
        follow(&session, &wakes, &mut events, again, ended);
        let late = |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
        assert!(!events.iter().any(late), "{events:?}");
        drop(session);
        remove(&path);
    }

    /// An open inside the tree of the folder first opened keeps that folder as the tree's
    /// root, so a sibling of the folder open now is listed, and a folder outside the root is
    /// still refused; an open outside it becomes the root.
    #[test]
    fn an_open_inside_the_tree_keeps_its_root_for_the_subfolders() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-tree-root");
        let (day, sibling) = (folder.join("Day 1"), folder.join("Day 2"));
        std::fs::create_dir(&sibling).unwrap();
        std::fs::create_dir(sibling.join("Evening")).unwrap();
        let (other, other_path) = photo_folder("library-tree-other");
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let mut events = Vec::new();
        let root = session.send(open_folder(&folder));
        follow(&session, &wakes, &mut events, root, ended);
        let inside = session.send(open_folder(&day));
        follow(&session, &wakes, &mut events, inside, ended);
        events.clear();

        // Outside the root first, then the sibling: only the sibling is answered.
        let answer = |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
        let ask = |folder: &Path| {
            let folder = folder.to_owned();
            session.send(Command::Library(LibraryCommand::Subfolders { folder }))
        };
        ask(&other);
        ask(&sibling);
        events.extend(until(&session, &wakes, answer));
        // A reading after them, so the refused one has had its turn.
        let after = session.send(open_folder(&day));
        follow(&session, &wakes, &mut events, after, ended);
        let answered: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::Library(LibraryEvent::SubfoldersOf {
                    open,
                    folder,
                    names,
                    ..
                }) => Some((*open, folder.clone(), names.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            answered,
            [(inside, sibling.clone(), vec!["Evening".to_owned()])]
        );

        // Opened outside the tree, the other folder is the root, and the first one's
        // folders are outside it.
        let moved = session.send(open_folder(&other));
        follow(&session, &wakes, &mut events, moved, ended);
        events.clear();
        ask(&sibling);
        ask(&other.join("Day 1"));
        events.extend(until(&session, &wakes, answer));
        let again = session.send(open_folder(&other));
        follow(&session, &wakes, &mut events, again, ended);
        let folders: Vec<&Path> = events
            .iter()
            .filter_map(|e| match e {
                Event::Library(LibraryEvent::SubfoldersOf { folder, .. }) => Some(folder.as_path()),
                _ => None,
            })
            .collect();
        assert_eq!(folders, [other.join("Day 1")]);
        drop(session);
        remove(&path);
        remove(&other_path);
    }

    /// A subfolders job under way is cancelled by a new open and by a close: neither its
    /// answer nor a job event of its own comes.
    #[test]
    fn a_new_open_or_a_close_cancels_a_subfolders_job_under_way() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-subfolders-cancel");
        let day = folder.join("Day 1");
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let mut events = Vec::new();
        for close in [false, true] {
            let open = session.send(open_folder(&folder));
            follow(&session, &wakes, &mut events, open, ended);
            events.clear();
            // Held as it begins, with the hold no reading takes before it.
            let (hold, begun, permit) = export_job::testing::Hold::new();
            session.send(Command::HoldFolder(hold));
            let asked = session.send(Command::Library(LibraryCommand::Subfolders {
                folder: day.clone(),
            }));
            begun.recv_timeout(TEST_WAIT).expect("the listing begins");
            if close {
                let closed = session.send(Command::Library(LibraryCommand::Close));
                let is = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == closed);
                events.extend(until(&session, &wakes, is));
            } else {
                // Applied, which cancels the listing, before the hold lets it go: its
                // reading added. The reading waits behind the held listing on its queue.
                let opened = session.send(open_folder(&folder));
                let is = |e: &Event| matches!(e, Event::Job { event: JobEvent::Added { .. }, command: Some(c) } if *c == opened);
                events.extend(until(&session, &wakes, is));
            }
            drop(permit);
            // A reading after it, on the same queue, ends once the held job has run out.
            let after = session.send(open_folder(&folder));
            follow(&session, &wakes, &mut events, after, ended);
            let answered =
                |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
            assert!(!events.iter().any(answered), "close {close}: {events:?}");
            assert!(of_job(&events, asked).is_none(), "close {close}");
        }
        drop(session);
        remove(&path);
    }

    #[test]
    fn a_second_open_cancels_the_first_and_a_close_the_second() {
        let gpu = gpu();
        let (folder, path) = photo_folder("library-again");
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let mut events = Vec::new();

        // The first reading is held as it begins, so the second open finds it running.
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldFolder(hold));
        let first = session.send(open_folder(&folder));
        begun
            .recv_timeout(TEST_WAIT)
            .expect("the first reading begins");
        let second = session.send(open_folder(&folder));
        let (_, own) = follow(&session, &wakes, &mut events, second, ended);
        assert!(
            matches!(
                own.last(),
                Some(JobEvent::Ended {
                    state: State::Finished,
                    ..
                })
            ),
            "{own:?}"
        );
        drop(permit);
        let (_, own) = follow(&session, &wakes, &mut events, first, ended);
        assert!(
            matches!(
                own.last(),
                Some(JobEvent::Ended {
                    state: State::Cancelled,
                    ..
                })
            ),
            "{own:?}"
        );
        assert!(library_of(&events, first).is_empty());
        // The reading's own events, the tree's walk in the same number aside.
        let listed: Vec<&LibraryEvent> = library_of(&events, second)
            .into_iter()
            .filter(|e| !matches!(e, LibraryEvent::Walked { .. }))
            .collect();
        assert!(
            matches!(listed.last(), Some(LibraryEvent::Taken { .. })),
            "{listed:?}"
        );

        // A close answers at once, and the reading it cancels sends nothing.
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldFolder(hold));
        let third = session.send(open_folder(&folder));
        begun
            .recv_timeout(TEST_WAIT)
            .expect("the third reading begins");
        let close = session.send(Command::Library(LibraryCommand::Close));
        let closed = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
        events.extend(until(&session, &wakes, closed));
        drop(permit);
        let (_, own) = follow(&session, &wakes, &mut events, third, ended);
        assert!(
            matches!(
                own.last(),
                Some(JobEvent::Ended {
                    state: State::Cancelled,
                    ..
                })
            ),
            "{own:?}"
        );
        assert!(library_of(&events, third).is_empty());
        assert_eq!(
            library_of(&events, close),
            [&LibraryEvent::Closed { open: close }]
        );
        drop(session);
        remove(&path);
    }

    fn thumbnails(photos: &[String]) -> Command {
        Command::Library(LibraryCommand::Thumbnails {
            photos: photos.to_vec(),
            size: 256,
        })
    }

    /// The photos the thumbnails among `events` of the open numbered `open` are of, in the
    /// order they came; none has a picture, the raws being no raws.
    fn thumbnails_of(events: &[Event], open: u64) -> Vec<String> {
        library_of(events, open)
            .into_iter()
            .filter_map(|event| match event {
                LibraryEvent::Thumbnail {
                    photo, size, image, ..
                } => {
                    assert_eq!((*size, image), (256, &None), "{photo}");
                    Some(photo.clone())
                }
                _ => None,
            })
            .collect()
    }

    /// Thumbnails are darktable's: a job each on the `SystemForeground` stack, the newest
    /// asked first, one asked again while queued moving to the top and one being read not
    /// read twice; a close drops those not yet sent.
    #[test]
    fn thumbnails_are_read_newest_first_once_each_and_none_after_a_close() {
        let gpu = gpu();
        let path = scratch("library-thumbnails");
        let folder = path.parent().unwrap().to_owned();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let workers = apertrust_base::jobs::workers(threads);
        let names = |prefix: &str, count: usize| -> Vec<String> {
            (0..count).map(|i| format!("{prefix}{i:02}.ARW")).collect()
        };
        let (held, queued) = (names("P", workers), names("Q", 3));
        for raw in held.iter().chain(&queued) {
            std::fs::write(folder.join(raw), [0u8; 4]).unwrap();
        }
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let mut events = Vec::new();
        let open = session.send(open_folder(&folder));
        // The reading has ended, so every worker is free.
        follow(&session, &wakes, &mut events, open, ended);

        // Every worker held by a thumbnail of its own, then three more queued, the first
        // asked on top; asked again, the last moves above them, and one being read is not
        // read again.
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldThumbnails(hold));
        session.send(thumbnails(&held));
        for _ in 0..workers {
            begun
                .recv_timeout(TEST_WAIT)
                .expect("each worker begins a thumbnail");
        }
        session.send(thumbnails(&queued));
        session.send(thumbnails(&[queued[2].clone(), held[0].clone()]));
        // A job's `Added` comes as the session adds it, so the asks before it are in. It
        // waits behind the thumbnails, of a queue of a lower priority.
        let (told, _heard) = Heard::start();
        let marker = Synthetic::new("marker", Queue::UserBackground, 1, &told);
        let marker = session.send(Command::Synthetic(marker));
        follow(&session, &wakes, &mut events, marker, |e| {
            matches!(e, JobEvent::Added { .. })
        });
        // One worker let go reads its own, then the stack from its top, alone.
        permit.send(()).unwrap();
        let a_thumbnail = |e: &Event| thumbnails_of(std::slice::from_ref(e), open).len() == 1;
        while thumbnails_of(&events, open).len() < 4 {
            events.extend(until(&session, &wakes, a_thumbnail));
        }
        let order = thumbnails_of(&events, open);
        assert!(held.contains(&order[0]), "{order:?}");
        assert_eq!(
            order[1..4],
            [&queued[2], &queued[0], &queued[1]].map(Clone::clone)
        );
        drop(permit);
        while thumbnails_of(&events, open).len() < workers + 3 {
            events.extend(until(&session, &wakes, a_thumbnail));
        }
        let mut each = thumbnails_of(&events, open);
        each.sort();
        let mut all: Vec<String> = held.iter().chain(&queued).cloned().collect();
        all.sort();
        assert_eq!(each, all, "each photo once");

        // A close drops those held and those queued: none is told.
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldThumbnails(hold));
        let reopen = session.send(open_folder(&folder));
        follow(&session, &wakes, &mut events, reopen, ended);
        let every: Vec<String> = held.iter().chain(&queued).cloned().collect();
        session.send(thumbnails(&every));
        for _ in 0..workers {
            begun
                .recv_timeout(TEST_WAIT)
                .expect("each worker begins a thumbnail");
        }
        let close = session.send(Command::Library(LibraryCommand::Close));
        let closed = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
        events.extend(until(&session, &wakes, closed));
        drop(permit);
        // The bodies let go find themselves cancelled at once; given time, none has told.
        std::thread::sleep(Duration::from_millis(500));
        events.extend(session.events());
        assert!(thumbnails_of(&events, reopen).is_empty());
        // With no folder open, nothing is read.
        session.send(thumbnails(&every[..1]));
        std::thread::sleep(Duration::from_millis(200));
        events.extend(session.events());
        let told = |e: &Event| matches!(e, Event::Library(LibraryEvent::Thumbnail { .. }));
        assert_eq!(events.iter().filter(|e| told(e)).count(), workers + 3);
        drop(session);
        remove(&path);
    }

    /// The thumbnails of photos opened alone, with no folder open, each under its own
    /// path, two of one name from two folders apart; a close drops those not yet sent.
    #[test]
    fn photos_alone_s_thumbnails_come_under_their_paths_and_none_after_a_close() {
        let gpu = gpu();
        let path = scratch("library-alone-thumbnails");
        let folder = path.parent().unwrap().to_owned();
        let photos: Vec<PathBuf> = ["a", "b"]
            .iter()
            .map(|sub| folder.join(sub).join("x.ARW"))
            .collect();
        for photo in &photos {
            std::fs::create_dir_all(photo.parent().unwrap()).unwrap();
            std::fs::write(photo, [0u8; 4]).unwrap();
        }
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let workers = apertrust_base::jobs::workers(threads);
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        let ask = |size| {
            Command::Library(LibraryCommand::PhotoThumbnails {
                paths: photos.clone(),
                size,
            })
        };
        // Each photo alone told, by its number and path; none has a picture.
        let alone_of = |events: &[Event]| -> Vec<(u64, PathBuf)> {
            (events.iter())
                .filter_map(|event| match event {
                    Event::Library(LibraryEvent::PhotoThumbnail {
                        open,
                        path,
                        size,
                        image,
                    }) => {
                        assert_eq!((*size, image), (256, &None), "{path:?}");
                        Some((*open, path.clone()))
                    }
                    _ => None,
                })
                .collect()
        };
        let one = |e: &Event| !alone_of(std::slice::from_ref(e)).is_empty();
        let mut events = Vec::new();

        // Held as they begin, then let go: one each, under its own path, in no open's
        // number, since none was sent.
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldThumbnails(hold));
        session.send(ask(256));
        begun.recv_timeout(TEST_WAIT).expect("a thumbnail begins");
        drop(permit);
        while alone_of(&events).len() < 2 {
            events.extend(until(&session, &wakes, one));
        }
        let mut told = alone_of(&events);
        told.sort();
        let each: Vec<(u64, PathBuf)> = photos.iter().map(|p| (0, p.clone())).collect();
        assert_eq!(told, each);

        // Held again, then a close: those held and those queued are dropped, none told.
        // At another size, so no job is dropped as equal to one of the first ask's still
        // ending after it told its photo.
        let (hold, begun, permit) = export_job::testing::Hold::new();
        session.send(Command::HoldThumbnails(hold));
        session.send(ask(128));
        for _ in 0..workers.min(2) {
            begun.recv_timeout(TEST_WAIT).expect("a thumbnail begins");
        }
        let close = session.send(Command::Library(LibraryCommand::Close));
        let closed = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
        events.extend(until(&session, &wakes, closed));
        drop(permit);
        std::thread::sleep(Duration::from_millis(500));
        events.extend(session.events());
        assert_eq!(alone_of(&events).len(), 2, "none after the close");
        drop(session);
        remove(&path);
    }

    mod rendered_thumbnails {
        use super::*;
        use crate::jobs::{GpuTask, Step};
        use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
        use apertrust_tools::processing::haze_removal::HazeRemoval;
        use thumbnail::rendered::{THUMBNAIL_SETTLE, ThumbnailPlan};

        fn cached(name: &str) -> (Driven, Arc<Cache>, PathBuf) {
            cached_with(name, &[&Sample])
        }

        fn with_cache(driven: &mut Driven, folder: &Path) -> Arc<Cache> {
            let cache = Arc::new(Cache::create(folder.join("cache")).unwrap());
            driven.engine.cache = Some(Upkeep::start(
                CacheOptions {
                    cache: cache.clone(),
                    limit: Limit::Unlimited,
                },
                &driven.engine.jobs.control,
                Arc::new(|| {}),
                Arc::new(AtomicBool::new(false)),
            ));
            cache
        }

        /// The synthetic photo `embedded.ARW`, whose raw holds an embedded picture of 64 by
        /// 48, opened with a cache.
        fn cached_embedded(name: &str) -> (Driven, Arc<Cache>, PathBuf) {
            let path = scratch(name).with_file_name("embedded.ARW");
            std::fs::write(&path, b"synthetic raw").unwrap();
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            driven.run([
                Command::Open(path.clone()),
                Command::Resize {
                    width: 40,
                    height: 40,
                },
            ]);
            driven.settle();
            (driven, cache, path)
        }

        /// Steps the jobs until each slot holds no render, the camera's picture or none.
        fn embedded_only(driven: &mut Driven, cache: &Cache, path: &Path) {
            let deadline = Instant::now() + TEST_WAIT;
            let rendered = |slot: &Option<Vec<u8>>| {
                slot.as_ref()
                    .is_some_and(|version| version.starts_with(library::RENDERED))
            };
            while slots(cache, path).iter().any(rendered)
                || driven.engine.jobs.control.pending() > 0
            {
                step(driven);
                assert!(Instant::now() < deadline);
            }
        }

        fn cached_with(
            name: &str,
            tools: &'static [&'static dyn ProcessingTool],
        ) -> (Driven, Arc<Cache>, PathBuf) {
            let path = scratch(name);
            std::fs::write(&path, b"synthetic raw").unwrap();
            let mut driven = Driven::new(tools);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            driven.open(&path);
            (driven, cache, path)
        }

        /// The large synthetic photo beside `path`, opened at 512 pixels with haze removal,
        /// whose full-resolution part a still reads in place, saved.
        fn large_with_haze(driven: &mut Driven, path: &Path) -> PathBuf {
            let large = path.with_file_name("thumbnail-large.ARW");
            std::fs::write(&large, b"synthetic raw, large").unwrap();
            driven.run([
                Command::Open(large.clone()),
                Command::Resize {
                    width: 512,
                    height: 512,
                },
            ]);
            let events = driven.settle();
            assert!(failures(&events).is_empty());
            driven.run([haze(0.3, true)]);
            driven.engine.writer.flush(None);
            large
        }

        fn haze(value: f32, done: bool) -> Command {
            Command::SetControl {
                tool: "hazeremoval".into(),
                control: "strength".into(),
                value: ControlValue::Number(value),
                done,
            }
        }

        fn step(driven: &mut Driven) {
            for item in driven.inbox.try_iter() {
                if let Inbox::Task(waiting) = item {
                    driven.engine.jobs.background.add(waiting);
                }
            }
            driven.engine.jobs.step(&driven.gpu);
            std::thread::sleep(Duration::from_millis(1));
        }

        /// Steps the jobs until none is left.
        fn finish(driven: &mut Driven) {
            let deadline = Instant::now() + TEST_WAIT;
            while driven.engine.jobs.control.pending() > 0 {
                step(driven);
                assert!(Instant::now() < deadline);
            }
        }

        /// Ages the photo's last save past the settle.
        fn settled(driven: &mut Driven, path: &Path) {
            let sidecar = sidecar::path_for(path);
            let mut writes = driven.engine.writer.lock();
            writes.saved.get_mut(&sidecar).unwrap().1 -= Duration::from_secs(2);
        }

        fn slots(cache: &Cache, path: &Path) -> Vec<Option<Vec<u8>>> {
            (library::THUMBNAIL_SIZES.iter())
                .map(|&size| cache.version(THUMBNAILS, &slot_of(path, size)))
                .map(Result::unwrap)
                .collect()
        }

        fn written(driven: &mut Driven, cache: &Cache, path: &Path, hash: &[u8; 32]) -> Vec<Event> {
            let deadline = Instant::now() + TEST_WAIT;
            loop {
                step(driven);
                // A photo with no edit's render records its raw's facts, made from the live
                // photo.
                let stamp = library::raw_stamp(path).expect("the raw's stamp");
                let current = |version: &Vec<u8>| match *hash == library::UNALTERED {
                    true => matches!(
                        library::unaltered_facts(version, &stamp),
                        Some((_, library::Origin::Opened))
                    ),
                    false => library::rendered_matches(version, hash),
                };
                if slots(cache, path)
                    .iter()
                    .all(|slot| slot.as_ref().is_some_and(current))
                {
                    break;
                }
                assert!(Instant::now() < deadline, "all thumbnail slots written");
            }
            driven.saved.events()
        }

        fn library_hash(path: &Path) -> [u8; 32] {
            library::edit_hash(&std::fs::read(path).unwrap())
        }

        #[test]
        fn a_saved_edit_settles_once_and_updates_the_requested_cell() {
            let (mut driven, cache, path) = cached("rendered-settle");
            driven.engine.rendered_thumbnails.asked(
                19,
                path.parent().unwrap(),
                "synthetic.ARW",
                256,
            );
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            let hash = library_hash(&sidecar::path_for(&path));
            // Saved a moment ago: it waits for the settle, then wakes for it.
            driven.engine.thumbnail_tick(false);
            assert_eq!(driven.engine.jobs.control.pending(), 0);
            let wait = driven
                .engine
                .thumbnail_wait()
                .expect("a wake for the settle");
            assert!(
                wait <= THUMBNAIL_SETTLE && wait > Duration::ZERO,
                "{wait:?}"
            );
            settled(&mut driven, &path);
            assert_eq!(driven.engine.thumbnail_wait(), Some(Duration::ZERO));
            driven.engine.thumbnail_tick(false);
            let events = written(&mut driven, &cache, &path, &hash);
            assert!(events.iter().any(|event| matches!(
                event,
                Event::Library(LibraryEvent::Thumbnail {
                    open: 19,
                    size: 256,
                    image: Some(_),
                    ..
                })
            )));
            // Every size has a version of exactly the sidecar bytes, and an upright JPEG.
            for size in library::THUMBNAIL_SIZES {
                let (version, jpeg) = cache
                    .read_any(THUMBNAILS, &slot_of(&path, size))
                    .unwrap()
                    .unwrap();
                assert!(library::rendered_matches(&version, &hash));
                let image = apertrust_raw::read_jpeg(&jpeg).unwrap();
                assert!(image.width.max(image.height) <= size);
            }
            finish(&mut driven);
            assert_eq!(driven.engine.thumbnail_wait(), None);
            // No second render for the same saved edit, idle or leaving.
            driven.engine.thumbnail_tick(false);
            assert_eq!(driven.engine.jobs.control.pending(), 0);
            driven.engine.thumbnail_tick(true);
            assert_eq!(driven.engine.jobs.control.pending(), 0);
            drop(driven);
            remove(&path);
        }

        /// Asks for the thumbnails of the photos alone at `paths` at 256.
        fn alone(paths: &[&PathBuf]) -> Command {
            Command::Library(LibraryCommand::PhotoThumbnails {
                paths: paths.iter().map(|&path| path.clone()).collect(),
                size: 256,
            })
        }

        /// The library's events the jobs send, until `count` thumbnails of photos alone
        /// have come.
        fn alone_told(driven: &mut Driven, count: usize) -> Vec<LibraryEvent> {
            let deadline = Instant::now() + TEST_WAIT;
            let mut told = Vec::new();
            loop {
                told.extend(
                    driven
                        .saved
                        .events()
                        .into_iter()
                        .filter_map(|event| match event {
                            Event::Library(event) => Some(event),
                            _ => None,
                        }),
                );
                let alone = |e: &&LibraryEvent| matches!(e, LibraryEvent::PhotoThumbnail { .. });
                if told.iter().filter(alone).count() >= count {
                    return told;
                }
                assert!(Instant::now() < deadline, "{count} thumbnails: {told:?}");
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        /// Photos opened alone (`docs/library.md`, One photo) get their thumbnails as a
        /// folder's photos do, from the cache where it holds them, else read from their own
        /// file, each by its path in the number of the latest open or close; nothing of
        /// their folder is listed.
        #[test]
        fn photos_alone_s_thumbnails_come_by_path_from_the_cache_or_their_own_file() {
            let x = scratch("alone-thumbnails").with_file_name("x.ARW");
            let folder = x.parent().unwrap().to_owned();
            let y = folder.join("y.ARW");
            for raw in [&x, &y] {
                std::fs::write(raw, format!("no raw: {}", raw.display())).unwrap();
            }
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, &folder);
            // X's embedded picture is in the cache at its file's version; y's is read.
            let state = library::raw_state(&x).expect("x's state");
            let fingerprints = library::Fingerprints::default();
            let x_now = library::Identity::read(&x, state, &fingerprints).expect("x's identity");
            let key = library::thumbnail_key(&x_now, 256);
            let picture = library::Thumbnail {
                width: 4,
                height: 3,
                pixels: vec![200; 48].into(),
            };
            let jpeg = thumbnail::encode(&picture).expect("a JPEG");
            cache
                .write(THUMBNAILS, &key.slot, &key.version, &jpeg)
                .unwrap();

            assert!(driven.run([alone(&[&x, &y])]).is_empty());
            let told = alone_told(&mut driven, 2);
            let of = |path: &PathBuf| {
                (told.iter()).find_map(|event| match event {
                    LibraryEvent::PhotoThumbnail {
                        open: 0,
                        path: at,
                        size: 256,
                        image,
                    } if at == path => Some(image.clone()),
                    _ => None,
                })
            };
            let cached = of(&x).expect("x's").expect("x's picture");
            assert_eq!((cached.width, cached.height), (4, 3));
            assert_eq!(of(&y), Some(None));
            // Nothing listed, opened or walked: only the two thumbnails.
            assert_eq!(told.len(), 2, "{told:?}");
            assert!(
                cache
                    .version(THUMBNAILS, &slot_of(&y, 256))
                    .unwrap()
                    .is_none()
            );

            // After a close, they name it.
            let closed = driven.run([Command::Library(LibraryCommand::Close)]);
            let [Event::Library(LibraryEvent::Closed { open: close })] = closed[..] else {
                panic!("not closed: {closed:?}");
            };
            driven.run([alone(&[&y])]);
            let told = alone_told(&mut driven, 1);
            assert!(
                matches!(&told[..], [LibraryEvent::PhotoThumbnail { open, path, .. }] if *open == close && *path == y),
                "{told:?}"
            );
            finish(&mut driven);
            drop(driven);
            remove(&x);
        }

        /// A cloud file not on the disk, as the library's test hook marks it, is never read
        /// in the background (decision 53): its thumbnail is none though the cache holds
        /// one for its fingerprint, nothing of it is read, its fingerprint, embedded picture
        /// or EXIF, nothing is written, and its capture time is none; the raw beside it on
        /// the disk is read as before.
        #[test]
        fn a_file_not_on_the_disk_gets_no_thumbnail_and_nothing_is_read() {
            use apertrust_library::testing;
            let cloud = scratch("not-on-the-disk").with_file_name("cloud.ARW");
            let folder = cloud.parent().unwrap().to_owned();
            let local = folder.join("local.ARW");
            for raw in [&cloud, &local] {
                std::fs::write(raw, format!("no raw: {}", raw.display())).unwrap();
            }
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, &folder);
            // The cloud file's embedded picture in the cache from when it was on the disk.
            let state = library::raw_state(&cloud).expect("its state");
            let fingerprints = library::Fingerprints::default();
            let identity = library::Identity::read(&cloud, state, &fingerprints).unwrap();
            let key = library::thumbnail_key(&identity, 256);
            let picture = library::Thumbnail {
                width: 4,
                height: 3,
                pixels: vec![200; 48].into(),
            };
            let jpeg = thumbnail::encode(&picture).expect("a JPEG");
            (cache.write(THUMBNAILS, &key.slot, &key.version, &jpeg)).unwrap();
            assert_eq!(testing::reads(&cloud), 1, "its fingerprint, then");
            testing::evict(&cloud);

            let open = Command::Library(LibraryCommand::Open(library::Source::Folder(
                folder.clone(),
            )));
            let ask = Command::Library(LibraryCommand::Thumbnails {
                photos: vec!["cloud.ARW".to_owned(), "local.ARW".to_owned()],
                size: 256,
            });
            driven.run([open, ask]);
            let deadline = Instant::now() + TEST_WAIT;
            let mut told = Vec::new();
            let (mut images, mut times) = (Vec::new(), None);
            while images.len() < 2 || times.is_none() {
                assert!(Instant::now() < deadline, "{told:?}");
                std::thread::sleep(Duration::from_millis(5));
                for event in driven.saved.events() {
                    match event {
                        Event::Library(LibraryEvent::Thumbnail { photo, image, .. }) => {
                            images.push((photo, image));
                        }
                        Event::Library(LibraryEvent::Taken { times: taken, .. }) => {
                            times = Some(taken);
                        }
                        event => told.push(event),
                    }
                }
            }
            finish(&mut driven);
            images.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(
                images,
                [
                    ("cloud.ARW".to_owned(), None),
                    ("local.ARW".to_owned(), None)
                ]
            );
            assert_eq!(times, Some(vec![None, None]), "cloud.ARW, local.ARW");
            assert_eq!(
                testing::reads(&cloud),
                1,
                "nothing read of the cloud file since"
            );
            // The local raw's fingerprint, embedded picture and EXIF.
            assert_eq!(testing::reads(&local), 3);
            // Nothing written: the cloud file's entry as it was, and no other.
            assert_eq!(
                cache.version(THUMBNAILS, &key.slot).unwrap(),
                Some(key.version)
            );
            let walked = cache.walk(&|| false).unwrap().unwrap();
            assert_eq!(walked.of(THUMBNAILS).entries, 1);
            testing::restore(&cloud);
            drop(driven);
            remove(&cloud);
        }

        /// The live photo opened alone, its thumbnail asked for by its path, gets its
        /// render by that path once its saved edit settles, as a folder's photo does by
        /// name.
        #[test]
        fn the_live_photo_alone_s_render_comes_by_its_path() {
            let (mut driven, cache, path) = cached("rendered-alone");
            driven.run([alone(&[&path])]);
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            let hash = library_hash(&sidecar::path_for(&path));
            settled(&mut driven, &path);
            driven.engine.thumbnail_tick(false);
            let events = written(&mut driven, &cache, &path, &hash);
            let rendered = |event: &Event| {
                matches!(
                    event,
                    Event::Library(LibraryEvent::PhotoThumbnail {
                        open: 0,
                        path: at,
                        size: 256,
                        image: Some(_),
                    }) if *at == path
                )
            };
            assert!(events.iter().any(rendered), "{events:?}");
            let by_name = |e: &Event| matches!(e, Event::Library(LibraryEvent::Thumbnail { .. }));
            assert!(!events.iter().any(by_name), "{events:?}");
            finish(&mut driven);
            drop(driven);
            remove(&path);
        }

        /// The same saved edit is not rendered again in a later session: its render in the
        /// cache is found by its version, with no job.
        #[test]
        fn a_render_in_the_cache_is_not_made_again_by_the_next_session() {
            let (mut driven, cache, path) = cached("rendered-next-session");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            settled(&mut driven, &path);
            driven.engine.thumbnail_tick(false);
            written(
                &mut driven,
                &cache,
                &path,
                &library_hash(&sidecar::path_for(&path)),
            );
            finish(&mut driven);
            drop(driven);
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            driven.open(&path);
            driven.engine.thumbnail_tick(true);
            assert_eq!(driven.engine.jobs.control.pending(), 0);
            assert_eq!(driven.engine.thumbnail_wait(), None);
            drop((driven, cache));
            remove(&path);
        }

        /// Automatic mode set in the batch that closes the photo, which reports no values,
        /// is counted for its thumbnail before the photo leaves, and rendered (decision 87).
        #[test]
        fn leaving_in_automatic_mode_counts_the_histogram_and_renders_the_thumbnail() {
            use apertrust_tools::processing::exposure::Exposure;
            let (mut driven, cache, path) = cached_with("rendered-automatic", &[&Exposure]);
            driven.run([
                Command::SetControl {
                    tool: "exposure".to_owned(),
                    control: "mode".to_owned(),
                    value: ControlValue::Choice(1),
                    done: true,
                },
                Command::Close,
            ]);
            driven.engine.writer.flush(None);
            assert!(driven.engine.open.is_none());
            let hash = library_hash(&sidecar::path_for(&path));
            written(&mut driven, &cache, &path, &hash);
            finish(&mut driven);
            drop(driven);
            remove(&path);
        }

        /// A frame published in a turn before its thumbnail's tick counts the raw's
        /// histogram, after a failed count, is no proof of it: the turn publishes the frame
        /// again with the computed exposure (decision 87).
        #[test]
        fn a_frame_before_the_tick_counts_is_rendered_again_in_the_same_turn() {
            use apertrust_tools::processing::exposure::Exposure;
            let (mut driven, _cache, path) = cached_with("rendered-stale", &[&Exposure]);
            driven.engine.fail_histogram = true;
            let events = driven.run([Command::SetControl {
                tool: "exposure".to_owned(),
                control: "mode".to_owned(),
                value: ControlValue::Choice(1),
                done: true,
            }]);
            assert!(matches!(failures(&events)[..], [SessionError::Compute(_)]));
            assert!(
                driven
                    .engine
                    .open
                    .as_ref()
                    .unwrap()
                    .image
                    .raw_histogram
                    .is_none()
            );
            driven.engine.writer.flush(None);
            settled(&mut driven, &path);
            driven.engine.fail_histogram = false;
            // A resize renders a frame and reports no values, so nothing counts before the
            // tick, which counts for the thumbnail.
            let resize = (
                Instant::now(),
                Command::Resize {
                    width: 30,
                    height: 20,
                },
            );
            let events = driven.engine.turn(vec![resize], None);
            assert!(failures(&events).is_empty(), "{events:?}");
            assert!(
                driven
                    .engine
                    .open
                    .as_ref()
                    .unwrap()
                    .image
                    .raw_histogram
                    .is_some()
            );
            let frames = events
                .iter()
                .filter(|e| matches!(e, Event::Frame(_)))
                .count();
            assert_eq!(frames, 2, "{events:?}");
            let computed = values(&events).tools[0].computed[0].value;
            assert!(computed.is_some(), "{events:?}");
            assert!(!driven.engine.stale());
            finish(&mut driven);
            drop(driven);
            remove(&path);
        }

        #[test]
        fn leaving_saves_the_last_gesture_and_renders_without_a_second_decode() {
            let (mut driven, cache, path) = cached("rendered-leave");
            driven.run([set("brightness", ControlValue::Number(1.1), false)]);
            driven.run([Command::Close]);
            driven.engine.writer.flush(None);
            assert!(driven.engine.open.is_none());
            let hash = library_hash(&sidecar::path_for(&path));
            written(&mut driven, &cache, &path, &hash);
            assert_eq!(driven.engine.uploaded.len(), 1);
            // The writer keeps no saved hash of a photo no longer open.
            finish(&mut driven);
            assert!(driven.engine.writer.lock().saved.is_empty());
            drop(driven);
            remove(&path);
        }

        /// A photo whose edit settled and rendered, closed and opened again, shows that
        /// render first, from the slot of 1024.
        #[test]
        fn a_reopened_photo_shows_its_render_first() {
            let (mut driven, cache, path) =
                cached_with("rendered-reopen", &[&Sample, &HazeRemoval]);
            let large = large_with_haze(&mut driven, &path);
            settled(&mut driven, &large);
            driven.engine.thumbnail_tick(false);
            written(
                &mut driven,
                &cache,
                &large,
                &library_hash(&sidecar::path_for(&large)),
            );
            finish(&mut driven);
            driven.run([Command::Close]);
            driven.saved.events();
            driven.run([Command::Open(large.clone())]);
            driven.settle();
            let previews: Vec<OpenPreview> = (driven.saved.events().into_iter())
                .filter_map(|event| match event {
                    Event::OpenPreview(preview) => Some(preview),
                    _ => None,
                })
                .collect();
            let [preview] = previews.as_slice() else {
                panic!("one picture: {previews:?}");
            };
            assert_eq!(preview.source, PreviewSource::Rendered);
            let picture = preview.picture.as_ref().unwrap();
            assert_eq!(picture.width.max(picture.height), 1024);
            drop(driven);
            remove(&path);
        }

        /// Under never, a photo with no edit whose raw holds an embedded picture is rendered
        /// once opened, as its defaults, and explicit default parameters render as no edit
        /// does: its render stands, made already, with no second still.
        #[test]
        fn explicit_defaults_keep_the_render_of_the_defaults() {
            let (mut driven, cache, path) = cached_embedded("rendered-defaults");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            driven.run([
                Command::Set {
                    operation: "colorout".into(),
                    param: "intent".into(),
                    value: Value::Choice(0),
                },
                Command::RetrySave,
            ]);
            driven.engine.writer.flush(None);
            shown(&mut driven);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            drop(driven);
            remove(&path);
        }

        /// The camera's picture of a raw replaced since the open, written in place of a
        /// refused still of the photo with no edit, is another raw's: never kept under the
        /// open raw's slots, which keep it while the raw is unchanged.
        #[test]
        fn an_embedded_picture_of_a_raw_replaced_since_the_open_is_not_kept() {
            for replaced in [false, true] {
                let name = format!("rendered-replaced-{replaced}");
                let (mut driven, cache, path) = cached_embedded(&name);
                let opened = library::THUMBNAIL_SIZES.map(|size| slot_of(&path, size));
                if replaced {
                    std::fs::write(&path, b"another synthetic raw").unwrap();
                }
                driven.engine.limits.budget = 1;
                shown(&mut driven);
                finish(&mut driven);
                for slot in &opened {
                    let version = cache.version(THUMBNAILS, slot).unwrap();
                    let embedded = version.is_some_and(|v| v.starts_with(library::EMBEDDED));
                    assert_eq!(embedded, !replaced, "replaced {replaced}");
                }
                drop(driven);
                remove(&path);
            }
        }

        /// The still made from the tick's own plan equals the live frame at its size, byte
        /// for byte before the JPEG, reading the live pipe's cached image and, with haze
        /// removal, its whole-image result in place, while a live frame of another size
        /// renders between its turns; and with its downscale in bands, each starting at
        /// its own row.
        #[test]
        fn the_still_equals_the_live_frame_at_the_same_size_before_jpeg() {
            for (haze, banded) in [(false, false), (true, false), (false, true)] {
                let band = banded.then_some(96 << 10);
                pipeline::TEST_BAND_BYTES.set(band);
                let mut driven = Driven::new(&[&Sample, &HazeRemoval]);
                let path = scratch(if haze {
                    "rendered-equality-haze"
                } else {
                    "rendered-equality"
                });
                let path = path.with_file_name("wide.ARW");
                driven.run([
                    Command::Open(path.clone()),
                    Command::Resize {
                        width: 512,
                        height: 512,
                    },
                ]);
                driven.settle();
                driven.run([set("brightness", ControlValue::Number(0.7), true)]);
                if haze {
                    driven.run([self::haze(0.3, true)]);
                }
                let events = driven.run([Command::Resize {
                    width: 1024,
                    height: 1024,
                }]);
                let expected = frame(&driven.gpu, &events);
                driven.run([Command::Resize {
                    width: if haze { 512 } else { 2400 },
                    height: if haze { 512 } else { 1600 },
                }]);
                let open = driven.engine.open.as_ref().unwrap();
                let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
                    panic!("a still's plan");
                };
                let budget = driven.engine.limits.budget;
                let pipeline = driven
                    .engine
                    .open
                    .as_mut()
                    .unwrap()
                    .pipeline
                    .as_mut()
                    .unwrap();
                let (mut still, sources) =
                    pollster::block_on(pipeline.still(&driven.gpu, *plan, budget)).unwrap();
                if haze {
                    assert!(
                        still.reused_results > 0,
                        "the equality case must reuse the full-resolution result"
                    );
                }
                if banded {
                    assert!(still.bands > 4, "a downscale in bands: {}", still.bands);
                } else {
                    assert_eq!(still.bands, 1);
                }
                let deadline = Instant::now() + TEST_WAIT;
                let mut turns = 0;
                let pixels = loop {
                    match still.step(&driven.gpu).unwrap() {
                        Step::Done((_, pixels)) => break pixels,
                        Step::Again => {
                            driven.gpu.wait().unwrap();
                        }
                        Step::Wait(_) => unreachable!("a still that yields to nothing"),
                    }
                    // A live frame of another size, between the still's turns, writes
                    // nothing it reads.
                    if turns == 1 {
                        driven.run([Command::Resize {
                            width: 700,
                            height: 700,
                        }]);
                        let live = driven.engine.open.as_ref().unwrap().pipeline.as_ref();
                        assert!(!live.unwrap().writes(&sources));
                    }
                    turns += 1;
                    assert!(Instant::now() < deadline);
                };
                pipeline::TEST_BAND_BYTES.set(None);
                assert_eq!(
                    bytemuck::cast_slice::<[f32; 4], u8>(&pixels),
                    &expected,
                    "haze={haze}, banded={banded}"
                );
                drop(driven);
                remove(&path);
            }
        }

        #[test]
        fn quitting_saves_the_edit_without_starting_a_thumbnail() {
            let (mut driven, cache, path) = cached("rendered-quit");
            driven.run([set("brightness", ControlValue::Number(0.9), false)]);
            let Driven { engine, inbox, .. } = driven;
            engine.finish(inbox);
            assert!(sidecar::path_for(&path).is_file());
            assert_eq!(slots(&cache, &path), [None, None, None, None]);
            remove(&path);
        }

        /// A render under way as the session ends is cancelled, never waited for to its end.
        #[test]
        fn quitting_cancels_a_render_under_way() {
            let (mut driven, cache, path) =
                cached_with("rendered-quit-running", &[&Sample, &HazeRemoval]);
            let large = large_with_haze(&mut driven, &path);
            settled(&mut driven, &large);
            driven.engine.thumbnail_tick(false);
            let job = driven
                .engine
                .rendered_thumbnails
                .job(&large)
                .expect("a render");
            // Under way.
            let deadline = Instant::now() + TEST_WAIT;
            while driven.engine.jobs.control.state(job) != Some(State::Running) {
                step(&mut driven);
                assert!(Instant::now() < deadline);
            }
            let Driven { engine, inbox, .. } = driven;
            let quitting = Instant::now();
            engine.finish(inbox);
            assert!(
                quitting.elapsed() < Duration::from_secs(5),
                "{:?}",
                quitting.elapsed()
            );
            assert_eq!(slots(&cache, &large), [None, None, None, None]);
            remove(&path);
        }

        #[test]
        fn a_cancel_keeps_an_older_builds_exact_sidecar_hash() {
            let (mut driven, cache, path) = cached("rendered-held-bytes");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            let sidecar = sidecar::path_for(&path);
            let xml = std::fs::read_to_string(&sidecar)
                .unwrap()
                .replace(BUILD, "0.1.0");
            std::fs::write(&sidecar, &xml).unwrap();
            driven.run([Command::Open(path.clone())]);
            driven.settle();
            driven.run([set("brightness", ControlValue::Number(1.3), false)]);
            driven.run([Command::CancelGesture {
                tool: "sample".into(),
            }]);
            driven.engine.writer.flush(None);
            assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml);
            driven.engine.thumbnail_tick(true);
            written(
                &mut driven,
                &cache,
                &path,
                &library::edit_hash(xml.as_bytes()),
            );
            drop(driven);
            remove(&path);
        }

        /// A held save writes nothing: the render of a sidecar read with no virtual copy, a
        /// gesture cancelled on it, is keyed by no copy, as the file on the disk is, and a
        /// grid read finds it.
        #[test]
        fn a_held_save_keys_its_render_by_the_copy_on_the_disk() {
            let (mut driven, cache, path) = cached("rendered-held-no-copy");
            let sidecar = sidecar::path_for(&path);
            let mut file = sidecar::Edits::new(BUILD);
            file.photo = Some("synthetic.ARW".to_owned());
            let xml = file.to_xml();
            std::fs::write(&sidecar, &xml).unwrap();
            driven.run([Command::Open(path.clone())]);
            driven.settle();
            driven.run([set("brightness", ControlValue::Number(1.3), false)]);
            driven.run([Command::CancelGesture {
                tool: "sample".into(),
            }]);
            driven.engine.writer.flush(None);
            assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml, "held");
            assert_eq!(library::thumbnail_copy(&path), None);
            // At the defaults and never edited, it is rendered once shown past its dwell.
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            drop(driven);
            remove(&path);
        }

        /// A still that cannot be made, its buffers past the budget or a binding past the
        /// GPU's, is refused once: no job, nothing to wait for, until the edit changes.
        #[test]
        fn a_refused_thumbnail_is_not_tried_again_for_the_same_edit() {
            for name in ["budget", "binding"] {
                let (mut driven, cache, path) = cached(&format!("rendered-refused-{name}"));
                driven.run([set("brightness", ControlValue::Number(0.8), true)]);
                driven.engine.writer.flush(None);
                settled(&mut driven, &path);
                match name {
                    "budget" => driven.engine.limits.budget = 1,
                    _ => driven.engine.limits.binding = 1,
                }
                driven.engine.thumbnail_tick(false);
                assert_eq!(driven.engine.jobs.control.pending(), 0, "{name}");
                assert_eq!(driven.engine.thumbnail_wait(), None, "{name}");
                driven.engine.thumbnail_tick(true);
                assert_eq!(driven.engine.jobs.control.pending(), 0, "{name}");
                assert_eq!(slots(&cache, &path), [None, None, None, None]);
                drop(driven);
                remove(&path);
            }
        }

        /// No idle wake while the thumbnail waits for something else: a failed write, and
        /// a write under way, which wakes the engine as it ends.
        #[test]
        fn a_thumbnail_waits_for_the_writer_without_waking() {
            let (mut driven, _cache, path) = cached("rendered-save-retry");
            let sidecar = sidecar::path_for(&path);
            std::fs::create_dir(&sidecar).unwrap();
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            assert!(driven.engine.writer.failed(&sidecar));
            assert_eq!(driven.engine.thumbnail_wait(), None);
            std::fs::remove_dir(&sidecar).unwrap();
            let (wake, woken) = mpsc::channel();
            driven.engine.writer.on_saved(Arc::new(move || {
                let _ = wake.send(());
            }));
            // Held, so the retried write is still under way as the engine asks, however long
            // the engine thread takes.
            let permit = driven.engine.writer.hold();
            driven.run([Command::RetrySave]);
            assert!(driven.engine.writer.lock().pending.contains_key(&sidecar));
            assert_eq!(driven.engine.thumbnail_wait(), None);
            drop(permit);
            driven.engine.writer.flush(None);
            // The writer calls back after releasing its lock, which `flush` may see first.
            woken
                .recv_timeout(Duration::from_secs(5))
                .expect("the writer wakes the engine as it saves");
            assert!(
                driven
                    .engine
                    .thumbnail_wait()
                    .is_some_and(|wait| wait <= THUMBNAIL_SETTLE)
            );
            drop(driven);
            remove(&path);
        }

        /// A folder opened while the photo stays open saves nothing of a gesture under way
        /// and makes no thumbnail: only leaving the photo does.
        #[test]
        fn a_folder_change_keeping_the_photo_neither_saves_nor_renders() {
            let (mut driven, _cache, path) = cached("rendered-folder");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            driven.run([set("brightness", ControlValue::Number(1.2), false)]);
            let before = std::fs::read(sidecar::path_for(&path)).unwrap();
            let folder = path.parent().unwrap().to_owned();
            driven.run([Command::Library(LibraryCommand::Open(
                library::Source::Folder(folder),
            ))]);
            driven.engine.writer.flush(None);
            assert!(driven.engine.open.as_ref().unwrap().unsaved);
            assert_eq!(std::fs::read(sidecar::path_for(&path)).unwrap(), before);
            assert!(driven.engine.rendered_thumbnails.job(&path).is_none());
            drop(driven);
            remove(&path);
        }

        #[test]
        fn departure_retains_a_kernel_first_used_by_its_thumbnail() {
            let (mut driven, cache, path) =
                cached_with("rendered-first-kernel", &[&Sample, &HazeRemoval]);
            let before = driven
                .engine
                .open
                .as_ref()
                .unwrap()
                .pipeline
                .as_ref()
                .unwrap()
                .kernels();
            driven.run([haze(0.3, false), Command::Close]);
            assert!(
                driven.engine.kernels.len() > before,
                "the departure's first-use kernel stays in the session cache"
            );
            driven.engine.writer.flush(None);
            written(
                &mut driven,
                &cache,
                &path,
                &library_hash(&sidecar::path_for(&path)),
            );
            drop(driven);
            remove(&path);
        }

        /// A still reading the live pipe in place goes on through a live frame of another
        /// size, is cancelled before a frame that writes what it reads, is tried again once
        /// the edit settles, and outlives its photo's departure.
        #[test]
        fn a_still_reading_the_live_pipe_stops_only_for_a_frame_that_writes_it() {
            let (mut driven, cache, path) =
                cached_with("rendered-source-lifetime", &[&Sample, &HazeRemoval]);
            let large = large_with_haze(&mut driven, &path);
            settled(&mut driven, &large);
            driven.engine.thumbnail_tick(false);
            let job = driven
                .engine
                .rendered_thumbnails
                .job(&large)
                .expect("a render");
            // Under way, reading the live raw stage.
            let deadline = Instant::now() + TEST_WAIT;
            while driven.engine.jobs.control.state(job) != Some(State::Running) {
                step(&mut driven);
                assert!(Instant::now() < deadline);
            }
            driven.gpu.wait().unwrap();
            driven.run([Command::Resize {
                width: 600,
                height: 600,
            }]);
            assert_eq!(
                driven.engine.jobs.control.state(job),
                Some(State::Running),
                "a resize writes nothing a still reads"
            );
            // A change to the raw stage writes its cache point: the still stops first.
            driven.run([
                Command::Set {
                    operation: "temperature".into(),
                    param: "red".into(),
                    value: Value::Float(1.1),
                },
                set("brightness", ControlValue::Number(0.7), false),
            ]);
            assert!(
                matches!(
                    driven.engine.jobs.control.state(job),
                    None | Some(State::Cancelled)
                ),
                "cancelled jobs may already have left the control"
            );
            finish(&mut driven);
            assert_eq!(
                slots(&cache, &large),
                [None, None, None, None],
                "a still of mixed sources is never kept"
            );
            driven.run([set("brightness", ControlValue::Number(0.7), true)]);
            driven.engine.writer.flush(None);
            let hash = library_hash(&sidecar::path_for(&large));
            driven.engine.thumbnail_tick(true);
            let job = driven
                .engine
                .rendered_thumbnails
                .job(&large)
                .expect("a new render");
            let other = path.with_file_name("after.ARW");
            driven.run([Command::Open(other)]);
            assert!(
                driven.engine.rendered_thumbnails.hurried(&large),
                "a departed photo's still reads its buffers at once"
            );
            driven.settle();
            assert_ne!(
                driven.engine.jobs.control.state(job),
                Some(State::Cancelled),
                "another photo has its own buffers"
            );
            written(&mut driven, &cache, &large, &hash);
            drop(driven);
            remove(&path);
        }

        /// A still whose photo has left submits all it reads of the live pipe in its next
        /// turn, its downscale's bands together, so the old buffers go when the GPU is done.
        #[test]
        fn a_departed_photo_s_still_reads_the_live_pipe_in_one_turn() {
            let (mut driven, _cache, path) =
                cached_with("rendered-hurry", &[&Sample, &HazeRemoval]);
            let large = large_with_haze(&mut driven, &path);
            pipeline::TEST_BAND_BYTES.set(Some(4 << 20));
            let open = driven.engine.open.as_ref().unwrap();
            let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
                panic!("a still's plan");
            };
            let budget = driven.engine.limits.budget;
            let pipeline = driven
                .engine
                .open
                .as_mut()
                .unwrap()
                .pipeline
                .as_mut()
                .unwrap();
            let (mut still, sources) =
                pollster::block_on(pipeline.still(&driven.gpu, *plan, budget)).unwrap();
            pipeline::TEST_BAND_BYTES.set(None);
            assert!(still.bands > 4, "{}", still.bands);
            assert!(!sources.released());
            sources.hurry();
            assert_eq!(still.step(&driven.gpu).unwrap(), Step::Again);
            assert!(sources.released(), "everything read in one turn");
            let deadline = Instant::now() + TEST_WAIT;
            while matches!(still.step(&driven.gpu).unwrap(), Step::Again) {
                driven.gpu.wait().unwrap();
                assert!(Instant::now() < deadline);
            }
            drop(driven);
            remove(&large);
        }

        /// A job that ends, its still run through or never run, as a cancelled one, is
        /// forgotten: no later frame waits on what it read.
        #[test]
        fn an_ended_job_is_forgotten() {
            let (mut driven, _cache, path) = cached("rendered-forgotten");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            settled(&mut driven, &path);
            driven.engine.thumbnail_tick(false);
            let job = driven
                .engine
                .rendered_thumbnails
                .job(&path)
                .expect("a render");
            driven.engine.jobs.control.cancel(job);
            finish(&mut driven);
            driven.engine.thumbnail_tick(false);
            assert_ne!(driven.engine.rendered_thumbnails.job(&path), Some(job));
            drop(driven);
            remove(&path);
        }

        /// A change to the live photo during a still postpones the still's next turn until
        /// the photo has stood still for `EDITING_QUIET` after it.
        #[test]
        fn a_change_postpones_the_still_s_next_turn() {
            let (mut driven, _cache, path) = cached("rendered-yield");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            let open = driven.engine.open.as_ref().unwrap();
            let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
                panic!("a still's plan");
            };
            let budget = driven.engine.limits.budget;
            let pipeline = driven
                .engine
                .open
                .as_mut()
                .unwrap()
                .pipeline
                .as_mut()
                .unwrap();
            let (mut still, _) =
                pollster::block_on(pipeline.still(&driven.gpu, *plan, budget)).unwrap();
            still.yield_to(Arc::clone(&driven.engine.last_change));
            let changed = Instant::now();
            driven.run([set("brightness", ControlValue::Number(0.9), false)]);
            let left = still.left();
            assert!(left > 0);
            while changed.elapsed() < pipeline::EDITING_QUIET - Duration::from_millis(20) {
                let Step::Wait(until) = still.step(&driven.gpu).unwrap() else {
                    panic!("a wait within the quiet");
                };
                assert!(until >= changed + pipeline::EDITING_QUIET);
                assert!(until <= Instant::now() + pipeline::EDITING_QUIET);
                assert_eq!(still.left(), left, "no turn within the quiet");
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(pipeline::EDITING_QUIET);
            still.step(&driven.gpu).unwrap();
            assert_eq!(still.left(), left - 1, "a turn once the photo stood still");
            drop(driven);
            remove(&path);
        }

        /// A still yielding to a change leaves the engine thread nothing to poll: its task
        /// sleeps out of the turns until the quiet ends, and the thread's wait is that long.
        #[test]
        fn a_yielding_still_leaves_nothing_to_poll() {
            let (mut driven, _cache, path) = cached("rendered-no-poll");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            settled(&mut driven, &path);
            driven.engine.thumbnail_tick(false);
            let job = driven
                .engine
                .rendered_thumbnails
                .job(&path)
                .expect("a render");
            // Its task handed to the engine thread.
            let deadline = Instant::now() + TEST_WAIT;
            while !driven.engine.jobs.background.waiting() {
                for item in driven.inbox.try_iter() {
                    if let Inbox::Task(waiting) = item {
                        driven.engine.jobs.background.add(waiting);
                    }
                }
                assert!(Instant::now() < deadline);
            }
            let changed = Instant::now();
            driven.run([set("brightness", ControlValue::Number(0.9), false)]);
            driven.gpu.wait().unwrap();
            driven.engine.jobs.step(&driven.gpu);
            let background = &driven.engine.jobs.background;
            assert!(!background.waiting(), "nothing to poll while it waits");
            let wakes = background.wakes_at().expect("a wake");
            assert!(wakes >= changed + pipeline::EDITING_QUIET);
            assert!(wakes <= Instant::now() + pipeline::EDITING_QUIET);
            // Stepped again before then, it stays asleep.
            driven.engine.jobs.step(&driven.gpu);
            assert!(!driven.engine.jobs.background.waiting());
            std::thread::sleep(wakes.saturating_duration_since(Instant::now()));
            driven.engine.jobs.step(&driven.gpu);
            assert!(
                driven.engine.jobs.background.waiting(),
                "a turn once it wakes"
            );
            assert_eq!(driven.engine.jobs.control.state(job), Some(State::Running));
            drop(driven);
            remove(&path);
        }

        /// A still asleep, yielding to editing, wakes as its photo leaves: the next step
        /// submits its reads of the old pipe, with no wait for the quiet's end.
        #[test]
        fn a_departing_still_asleep_wakes_to_hurry() {
            let (mut driven, _cache, path) = cached("rendered-asleep-hurry");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            settled(&mut driven, &path);
            driven.engine.thumbnail_tick(false);
            let deadline = Instant::now() + TEST_WAIT;
            while !driven.engine.jobs.background.waiting() {
                for item in driven.inbox.try_iter() {
                    if let Inbox::Task(waiting) = item {
                        driven.engine.jobs.background.add(waiting);
                    }
                }
                assert!(Instant::now() < deadline);
            }
            // A frame just now, with the saved edit unchanged.
            *driven.engine.last_change.lock().unwrap() = Some(Instant::now());
            driven.engine.jobs.step(&driven.gpu);
            assert!(driven.engine.jobs.background.wakes_at().is_some(), "asleep");
            let thumbnails = &driven.engine.rendered_thumbnails;
            assert!(!thumbnails.released(&path), "it reads the live pipe");
            driven.run([Command::Close]);
            let background = &driven.engine.jobs.background;
            assert!(background.waiting(), "woken as its photo leaves");
            assert_eq!(background.wakes_at(), None);
            driven.engine.jobs.step(&driven.gpu);
            let thumbnails = &driven.engine.rendered_thumbnails;
            assert!(thumbnails.released(&path), "its reads submitted at once");
            drop(driven);
            remove(&path);
        }

        fn raw_thumbnails(driven: &mut Driven, raw: library::RawThumbnails) {
            driven.run([Command::Library(LibraryCommand::RawThumbnails(raw))]);
        }

        fn previews(driven: &mut Driven) -> Vec<OpenPreview> {
            (driven.saved.events().into_iter())
                .filter_map(|event| match event {
                    Event::OpenPreview(preview) => Some(preview),
                    _ => None,
                })
                .collect()
        }

        /// A photo never edited is rendered once shown past its settle, whatever the setting,
        /// its version the defaults' own, made from the live photo: under never with no
        /// embedded picture and with one; under always, made already, no second render, nor
        /// back under never.
        #[test]
        fn an_unedited_photo_is_rendered_whatever_the_setting() {
            // No embedded picture: rendered under never.
            let (mut driven, cache, path) = cached("rendered-unedited");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert!(!sidecar::path_for(&path).exists(), "no sidecar is written");
            drop(driven);
            remove(&path);
            // An embedded picture: rendered under never too.
            let (mut driven, cache, path) = cached_embedded("rendered-unedited-embedded");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            // Made already: no second render under always, nor back under never.
            for raw in [
                library::RawThumbnails::Always,
                library::RawThumbnails::Never,
            ] {
                raw_thumbnails(&mut driven, raw);
                shown(&mut driven);
                assert_eq!(driven.engine.jobs.control.pending(), 0, "{raw:?}");
            }
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            drop(driven);
            remove(&path);
        }

        /// The photo at `path` in a session of its own on the cache beside it, under `raw`,
        /// opened with the panel's size unknown and closed, its jobs done: how many stills
        /// it prepared, and its first picture's source.
        fn next_session(path: &Path, raw: library::RawThumbnails) -> (usize, PreviewSource) {
            let mut driven = Driven::new(&[&Sample]);
            with_cache(&mut driven, path.parent().unwrap());
            raw_thumbnails(&mut driven, raw);
            driven.run([Command::Open(path.to_owned())]);
            driven.settle();
            let first = previews(&mut driven)
                .first()
                .expect("a first picture")
                .source;
            driven.run([Command::Close]);
            finish(&mut driven);
            (driven.engine.rendered_thumbnails.stills, first)
        }

        /// A photo with no edit prepares one still once shown past its settle, whatever the
        /// setting and whether its raw holds an embedded picture, and none once its render is made, read
        /// in the next session from what the render records of the raw, which is that
        /// session's first picture.
        #[test]
        fn a_photo_with_no_edit_prepares_one_still_then_none() {
            use library::RawThumbnails::{Auto, Never, P720};
            for (raw, embedded) in [(Never, true), (Never, false), (Auto, true), (P720, true)] {
                let name = format!("still-{raw:?}-{embedded}");
                let (mut driven, cache, path) = if embedded {
                    cached_embedded(&name)
                } else {
                    cached(&name)
                };
                raw_thumbnails(&mut driven, raw);
                shown(&mut driven);
                written(&mut driven, &cache, &path, &library::UNALTERED);
                finish(&mut driven);
                assert_eq!(driven.engine.rendered_thumbnails.stills, 1, "{raw:?}");
                drop(driven);
                let next = next_session(&path, raw);
                assert_eq!(next, (0, PreviewSource::Rendered), "{raw:?}, {embedded}");
                remove(&path);
            }
        }

        /// A render of a photo with no edit records no facts where its raw is gone or was
        /// replaced since the open: its version is the defaults' alone, so a later read
        /// looks at the raw again.
        #[test]
        fn a_render_of_a_raw_gone_or_replaced_records_no_facts() {
            for replaced in [false, true] {
                let (mut driven, cache, path) = cached(&format!("rendered-gone-{replaced}"));
                // The open's slot, of the raw it read.
                let slot = slot_of(&path, 1024);
                if replaced {
                    std::fs::write(&path, b"another synthetic raw").unwrap();
                } else {
                    std::fs::remove_file(&path).unwrap();
                }
                shown(&mut driven);
                finish(&mut driven);
                let version = cache.version(THUMBNAILS, &slot).unwrap();
                let plain = library::rendered_version(&library::UNALTERED);
                assert_eq!(version.as_ref(), Some(&plain), "replaced {replaced}");
                let stamp = library::raw_stamp(&path).unwrap_or_default();
                assert_eq!(library::unaltered_facts(&plain, &stamp), None);
                drop(driven);
                remove(&path);
            }
        }

        /// The render of a photo with no edit is its first picture only where darktable's
        /// rule shows one at the panel's size: under never, the embedded picture, but for a
        /// raw that holds none; under auto, the render here, as the 64 by 48 embedded
        /// picture is smaller than the level of the panel's 40 by 40.
        #[test]
        fn an_opening_photo_with_no_edit_shows_its_render_as_the_setting_says() {
            use library::RawThumbnails::{Always, Auto, Never};
            for (raw, embedded, rendered) in [
                (Never, true, false),
                (Never, false, true),
                (Always, true, true),
                (Auto, true, true),
            ] {
                let name = format!("rendered-first-{raw:?}-{embedded}");
                let (mut driven, cache, path) = if embedded {
                    cached_embedded(&name)
                } else {
                    cached(&name)
                };
                let slot = slot_of(&path, 1024);
                let picture = library::Thumbnail {
                    width: 84,
                    height: 62,
                    pixels: vec![128; 84 * 62 * 4].into(),
                };
                let jpeg = thumbnail::encode(&picture).unwrap();
                let version = library::rendered_version(&library::UNALTERED);
                cache.write(THUMBNAILS, &slot, &version, &jpeg).unwrap();
                raw_thumbnails(&mut driven, raw);
                driven.run([Command::Close]);
                previews(&mut driven);
                driven.run([Command::Open(path.clone())]);
                driven.settle();
                let previews = previews(&mut driven);
                let [preview] = previews.as_slice() else {
                    panic!("one picture: {previews:?}");
                };
                let source = if rendered {
                    PreviewSource::Rendered
                } else {
                    PreviewSource::Embedded
                };
                assert_eq!(preview.source, source, "{raw:?}, embedded {embedded}");
                drop(driven);
                remove(&path);
            }
        }

        /// Ages the open photo, never edited in this session, past its settle: the moment it
        /// opened, and its first live frame where it opened with no edit.
        fn settled_unedited(driven: &mut Driven) {
            let open = driven.engine.open.as_mut().expect("an open photo");
            let at = open.thumbnail_saved_at.expect("opened");
            open.thumbnail_saved_at = Some(at - Duration::from_secs(2));
            open.shown_at = (open.shown_at).map(|at| at - Duration::from_secs(2));
        }

        /// The open photo, never edited, shown past its settle, then its thumbnail's tick.
        fn shown(driven: &mut Driven) {
            settled_unedited(driven);
            driven.engine.thumbnail_tick(false);
        }

        /// The size of the picture the cache holds in the slot of `path` at `size`.
        fn kept_size(cache: &Cache, path: &Path, size: u32) -> (u32, u32) {
            let slot = slot_of(path, size);
            let (_, jpeg) = cache.read_any(THUMBNAILS, &slot).unwrap().unwrap();
            let image = apertrust_raw::read_jpeg(&jpeg).unwrap();
            (image.width, image.height)
        }

        /// The picture of `path` at 256 a grid read sends, asked for by its path.
        fn grid_read(driven: &mut Driven, path: &Path) -> Option<(u32, u32)> {
            driven.run([alone(&[&path.to_owned()])]);
            let told = alone_told(driven, 1);
            let image = (told.iter()).find_map(|event| match event {
                LibraryEvent::PhotoThumbnail {
                    path: at, image, ..
                } if at == path => Some(image.clone()),
                _ => None,
            });
            let image = image.expect("the photo's thumbnail");
            image.map(|image| (image.width, image.height))
        }

        /// Whether every slot of `path` holds the camera's embedded picture.
        fn all_embedded(cache: &Cache, path: &Path) -> bool {
            slots(cache, path).iter().all(|slot| {
                slot.as_ref()
                    .is_some_and(|version| version.starts_with(library::EMBEDDED))
            })
        }

        /// Under never, a photo opened and looked at, never edited, gets Apertrust's render
        /// at every size once it has been live a settle, made from the live photo, and a
        /// grid read sends that render, not the 64 by 48 embedded picture.
        #[test]
        fn an_opened_photo_never_edited_gets_its_render() {
            let (mut driven, cache, path) = cached_embedded("opened-never-edited");
            // Live a moment ago: it waits for the settle.
            driven.engine.thumbnail_tick(false);
            assert_eq!(driven.engine.rendered_thumbnails.job(&path), None);
            let wait = driven
                .engine
                .thumbnail_wait()
                .expect("a wake for the settle");
            assert!(wait > Duration::ZERO, "{wait:?}");
            settled_unedited(&mut driven);
            driven.engine.thumbnail_tick(false);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            assert!(!sidecar::path_for(&path).exists(), "no sidecar is written");
            let rendered = kept_size(&cache, &path, 256);
            assert_ne!(rendered, (64, 48));
            assert_eq!(grid_read(&mut driven, &path), Some(rendered));
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            drop(driven);
            remove(&path);
        }

        /// A photo opened with an edit, nothing changed, its render not in the cache, is
        /// rendered once live a settle: the render of its edit.
        #[test]
        fn an_opened_edited_photo_without_a_current_render_gets_one() {
            let path = scratch("opened-edited-no-render").with_file_name("embedded.ARW");
            std::fs::write(&path, b"synthetic raw").unwrap();
            let mut driven = Driven::new(&[&Sample]);
            driven.open(&path);
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            drop(driven);
            let hash = library_hash(&sidecar::path_for(&path));
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            driven.open(&path);
            assert_eq!(slots(&cache, &path), [None, None, None, None]);
            settled_unedited(&mut driven);
            driven.engine.thumbnail_tick(false);
            written(&mut driven, &cache, &path, &hash);
            finish(&mut driven);
            drop(driven);
            remove(&path);
        }

        /// Under never, an edit rendered, then `back` to the defaults: the render of the
        /// defaults, made from the live photo, takes every slot, not the embedded picture.
        fn back_to_the_defaults_keeps_their_render(name: &str, back: Command) {
            let (mut driven, cache, path) = cached_embedded(name);
            driven.run([set("brightness", ControlValue::Number(1.0), true)]);
            driven.engine.writer.flush(None);
            settled(&mut driven, &path);
            driven.engine.thumbnail_tick(false);
            let hash = library_hash(&sidecar::path_for(&path));
            written(&mut driven, &cache, &path, &hash);
            finish(&mut driven);
            let events = driven.run([back]);
            assert!(failures(&events).is_empty(), "{events:?}");
            driven.engine.writer.flush(None);
            settled(&mut driven, &path);
            driven.engine.thumbnail_tick(false);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 2);
            assert_ne!(kept_size(&cache, &path, 256), (64, 48));
            drop(driven);
            remove(&path);
        }

        #[test]
        fn a_reset_keeps_the_render_of_the_defaults() {
            back_to_the_defaults_keeps_their_render("reset-render", Command::Reset);
        }

        #[test]
        fn discarding_history_keeps_the_render_of_the_defaults() {
            back_to_the_defaults_keeps_their_render("discard-render", Command::DiscardHistory);
        }

        #[test]
        fn going_to_original_keeps_the_render_of_the_defaults() {
            back_to_the_defaults_keeps_their_render(
                "original-render",
                Command::GoTo { step: None },
            );
        }

        /// A photo never edited, left for another before its settle, starts no still and
        /// writes nothing, so its slots keep what Raw thumbnails from shows.
        #[test]
        fn a_photo_never_edited_left_before_its_settle_keeps_what_the_rule_shows() {
            let (mut driven, cache, path) = cached_embedded("left-before-settle");
            let other = path.with_file_name("other.ARW");
            std::fs::write(&other, b"synthetic raw").unwrap();
            driven.run([Command::Open(other.clone())]);
            assert_eq!(driven.engine.rendered_thumbnails.job(&path), None);
            driven.settle();
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 0);
            assert_eq!(slots(&cache, &path), [None, None, None, None]);
            drop(driven);
            remove(&path);
        }

        /// A photo never edited waits `UNEDITED_SETTLE` after its first live frame, then gets
        /// its render while shown; left with the still under way, the still is hurried and
        /// finished.
        #[test]
        fn a_photo_never_edited_shown_past_its_settle_gets_its_render() {
            use thumbnail::rendered::UNEDITED_SETTLE;
            let (mut driven, cache, path) = cached_embedded("shown-past-settle");
            driven.engine.thumbnail_tick(false);
            assert_eq!(driven.engine.rendered_thumbnails.job(&path), None);
            let wait = driven
                .engine
                .thumbnail_wait()
                .expect("a wake for the dwell");
            assert!(wait > Duration::ZERO && wait <= UNEDITED_SETTLE, "{wait:?}");
            shown(&mut driven);
            assert!(driven.engine.rendered_thumbnails.job(&path).is_some());
            let other = path.with_file_name("other.ARW");
            std::fs::write(&other, b"synthetic raw").unwrap();
            driven.run([Command::Open(other.clone())]);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            drop(driven);
            remove(&path);
        }

        /// A photo never edited opened before the viewport's size is known is live with no
        /// frame drawn: no still is tried, nor a retry put off, until its first frame, after
        /// a `Resize` 500 ms later; its render is then due `UNEDITED_SETTLE` after that frame.
        #[test]
        fn a_photo_never_edited_waits_for_its_first_frame_drawn() {
            use thumbnail::rendered::UNEDITED_SETTLE;
            let path = scratch("first-frame-drawn").with_file_name("embedded.ARW");
            std::fs::write(&path, b"synthetic raw").unwrap();
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            driven.run([Command::Open(path.clone())]);
            driven.settle();
            assert!(driven.engine.open.as_ref().unwrap().input.is_some(), "live");
            assert_eq!(driven.engine.thumbnail_wait(), None);
            std::thread::sleep(Duration::from_millis(500));
            settled_unedited(&mut driven);
            driven.engine.thumbnail_tick(false);
            assert_eq!(driven.engine.rendered_thumbnails.job(&path), None);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 0);
            let events = driven.run([Command::Resize {
                width: 40,
                height: 40,
            }]);
            assert!(
                events.iter().any(|e| matches!(e, Event::Frame(_))),
                "{events:?}"
            );
            let wait = driven
                .engine
                .thumbnail_wait()
                .expect("a wake for the dwell");
            assert!(wait > Duration::ZERO && wait <= UNEDITED_SETTLE, "{wait:?}");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            drop(driven);
            remove(&path);
        }

        /// A frame dropped for a GPU error is no frame shown: the photo's dwell starts from
        /// its first frame published.
        #[test]
        fn a_photo_is_shown_from_its_first_frame_published() {
            use thumbnail::rendered::UNEDITED_SETTLE;
            let path = scratch("first-frame-published").with_file_name("embedded.ARW");
            std::fs::write(&path, b"synthetic raw").unwrap();
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            driven.run([Command::Open(path.clone())]);
            driven.settle();
            driven.engine.poison = Some(Poison::Always);
            let size = |width| Command::Resize { width, height: 40 };
            let events = driven.run([size(40)]);
            assert!(
                matches!(failures(&events)[..], [SessionError::Gpu(_)]),
                "{events:?}"
            );
            assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
            assert_eq!(driven.engine.open.as_ref().unwrap().shown_at, None);
            assert_eq!(driven.engine.thumbnail_wait(), None);
            driven.engine.poison = None;
            let events = driven.run([size(41)]);
            assert!(
                events.iter().any(|e| matches!(e, Event::Frame(_))),
                "{events:?}"
            );
            let first = driven.engine.open.as_ref().unwrap().shown_at;
            assert!(first.is_some());
            let wait = driven
                .engine
                .thumbnail_wait()
                .expect("a wake for the dwell");
            assert!(wait > Duration::ZERO && wait <= UNEDITED_SETTLE, "{wait:?}");
            // Later frames leave it as it was.
            driven.run([size(42)]);
            assert_eq!(driven.engine.open.as_ref().unwrap().shown_at, first);
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            drop(driven);
            remove(&path);
        }

        /// A gesture cancelled on a photo never edited hands the writer a held save that
        /// finds no sidecar: the photo is still never edited, and gets its render once shown
        /// past its dwell.
        #[test]
        fn a_gesture_cancelled_on_a_photo_never_edited_keeps_its_render_due() {
            let (mut driven, cache, path) = cached_embedded("cancelled-pristine");
            driven.run([set("brightness", ControlValue::Number(1.2), false)]);
            driven.run([Command::CancelGesture {
                tool: "sample".into(),
            }]);
            driven.engine.writer.flush(None);
            assert!(!sidecar::path_for(&path).exists(), "no sidecar is written");
            assert!(
                driven
                    .engine
                    .open
                    .as_ref()
                    .unwrap()
                    .thumbnail_through
                    .is_some()
            );
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            drop(driven);
            remove(&path);
        }

        /// A gesture cancelled on a photo opened with a sidecar at the defaults hands the
        /// writer a held save of the bytes it opened with: the photo is still never edited,
        /// due `UNEDITED_SETTLE` after its first frame, and gets its render once shown past
        /// it.
        #[test]
        fn a_gesture_cancelled_on_a_photo_opened_at_the_defaults_keeps_its_render_due() {
            use thumbnail::rendered::UNEDITED_SETTLE;
            let path = scratch("cancelled-defaults").with_file_name("embedded.ARW");
            std::fs::write(&path, b"synthetic raw").unwrap();
            // A sidecar at the defaults: an edit, then a reset.
            let mut driven = Driven::new(&[&Sample]);
            driven.open(&path);
            driven.run([set("brightness", ControlValue::Number(1.2), true)]);
            driven.run([Command::Reset]);
            driven.engine.writer.flush(None);
            drop(driven);
            let sidecar = sidecar::path_for(&path);
            let bytes = std::fs::read(&sidecar).expect("a sidecar");
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            driven.open(&path);
            assert!(driven.engine.open.as_ref().unwrap().unedited);
            driven.run([set("brightness", ControlValue::Number(1.2), false)]);
            driven.run([Command::CancelGesture {
                tool: "sample".into(),
            }]);
            driven.engine.writer.flush(None);
            assert_eq!(std::fs::read(&sidecar).unwrap(), bytes);
            assert!(
                driven
                    .engine
                    .open
                    .as_ref()
                    .unwrap()
                    .thumbnail_through
                    .is_some()
            );
            let wait = driven
                .engine
                .thumbnail_wait()
                .expect("a wake for the dwell");
            assert!(wait <= UNEDITED_SETTLE, "{wait:?}");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            drop(driven);
            remove(&path);
        }

        /// A photo never edited, rendered, closed, its raw given another stamp, its bytes and
        /// so its slots the same, and opened again, is not done with: shown past its dwell, it
        /// gets a new render recording the raw as it is now.
        #[test]
        fn a_raw_replaced_between_opens_gets_a_new_render() {
            use std::time::SystemTime;
            let (mut driven, cache, path) = cached_embedded("replaced-between-opens");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            driven.run([Command::Close]);
            std::fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(SystemTime::now() + Duration::from_secs(5)))
                .unwrap();
            driven.run([Command::Open(path.clone())]);
            driven.settle();
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 2);
            drop(driven);
            remove(&path);
        }

        /// An edited photo left for another before its saved edit settles is rendered as it
        /// leaves.
        #[test]
        fn an_edited_photo_left_before_its_settle_is_rendered_as_it_leaves() {
            let (mut driven, cache, path) = cached_embedded("edited-left-before-settle");
            driven.run([set("brightness", ControlValue::Number(0.8), true)]);
            driven.engine.writer.flush(None);
            let hash = library_hash(&sidecar::path_for(&path));
            let other = path.with_file_name("other.ARW");
            std::fs::write(&other, b"synthetic raw").unwrap();
            driven.run([Command::Open(other.clone())]);
            written(&mut driven, &cache, &path, &hash);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 1);
            drop(driven);
            remove(&path);
        }

        /// A photo left for another before its first live frame, its decode held, gets
        /// nothing: no still, no slot written.
        #[test]
        fn a_photo_left_before_its_first_live_frame_gets_nothing() {
            let path = scratch("left-before-live").with_file_name("embedded.ARW");
            let other = path.with_file_name("other.ARW");
            for raw in [&path, &other] {
                std::fs::write(raw, b"synthetic raw").unwrap();
            }
            let mut driven = Driven::new(&[&Sample]);
            let cache = with_cache(&mut driven, path.parent().unwrap());
            let (hold, begun, permit) = export_job::testing::Hold::new();
            driven.run([
                Command::HoldDecode(hold),
                Command::Resize {
                    width: 40,
                    height: 40,
                },
            ]);
            let first = driven.engine.applied + 1;
            driven.run([Command::Open(path.clone())]);
            driven.pump(|engine, _| engine.decoding == [first]);
            begun
                .recv_timeout(TEST_WAIT)
                .expect("the first's decode begins");
            driven.run([Command::Open(other.clone())]);
            permit.send(()).unwrap();
            driven.settle();
            driven.engine.thumbnail_tick(false);
            finish(&mut driven);
            assert_eq!(driven.engine.rendered_thumbnails.stills, 0);
            assert_eq!(slots(&cache, &path), [None, None, None, None]);
            drop(driven);
            remove(&path);
        }

        /// Under never, a photo with an embedded picture rendered while shown, then opened in
        /// the next session, shows that render first, with no second still.
        #[test]
        fn an_opened_render_is_the_opening_picture_under_never() {
            let (mut driven, cache, path) = cached_embedded("opened-first-picture");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            drop(driven);
            let next = next_session(&path, library::RawThumbnails::Never);
            assert_eq!(next, (0, PreviewSource::Rendered));
            remove(&path);
        }

        /// A render made from the live photo whose raw was replaced since, by another
        /// stamp, is judged by the rule: under never, the next open's first picture is the
        /// embedded one. A grid read's is `serve`'s test.
        #[test]
        fn an_opened_render_of_a_replaced_raw_follows_the_rule() {
            use std::time::SystemTime;
            let (mut driven, cache, path) = cached_embedded("opened-replaced");
            shown(&mut driven);
            written(&mut driven, &cache, &path, &library::UNALTERED);
            finish(&mut driven);
            drop(driven);
            let (_, first) = next_session(&path, library::RawThumbnails::Never);
            assert_eq!(first, PreviewSource::Rendered);
            // Another stamp, its bytes and so its slots the same.
            std::fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(SystemTime::now() + Duration::from_secs(5)))
                .unwrap();
            let (_, first) = next_session(&path, library::RawThumbnails::Never);
            assert_eq!(first, PreviewSource::Embedded);
            remove(&path);
        }

        /// A photo never edited whose still is refused, its buffers past the budget, gets
        /// the camera's embedded picture at every size, versioned as the embedded picture,
        /// or no slot where its raw holds none, and is not tried again for the same edit.
        #[test]
        fn a_refused_still_of_an_unedited_photo_writes_the_embedded_picture() {
            for embedded in [true, false] {
                let name = format!("unedited-refused-{embedded}");
                let (mut driven, cache, path) = if embedded {
                    cached_embedded(&name)
                } else {
                    cached(&name)
                };
                settled_unedited(&mut driven);
                driven.engine.limits.budget = 1;
                driven.engine.thumbnail_tick(false);
                embedded_only(&mut driven, &cache, &path);
                finish(&mut driven);
                if embedded {
                    assert!(all_embedded(&cache, &path));
                    assert_eq!(kept_size(&cache, &path, 256), (64, 48));
                } else {
                    assert_eq!(slots(&cache, &path), [None, None, None, None]);
                }
                assert_eq!(driven.engine.thumbnail_wait(), None, "{embedded}");
                driven.engine.thumbnail_tick(false);
                assert_eq!(driven.engine.jobs.control.pending(), 0, "{embedded}");
                driven.engine.thumbnail_tick(true);
                assert_eq!(driven.engine.jobs.control.pending(), 0, "{embedded}");
                assert_eq!(driven.engine.rendered_thumbnails.stills, 1, "{embedded}");
                drop(driven);
                remove(&path);
            }
        }

        /// Times the still and its writes, and the live frame beside it, for docs/cache.md:
        /// APERTRUST_THUMBNAIL_RAWS lists two raw paths, separated by the platform's
        /// path-list separator, APERTRUST_THUMBNAIL_HAZE=1 adds haze removal, and
        /// APERTRUST_THUMBNAIL_ROUNDS sets the runs of each, 3 by default. Hard links
        /// keep the source raws and sidecars untouched.
        #[test]
        #[ignore = "needs 24 MP and 61 MP raws on the timing machine"]
        #[expect(
            clippy::too_many_lines,
            reason = "one timing run, step by step; moves out with the tests by #871"
        )]
        fn time_rendered_thumbnails() {
            let haze = std::env::var_os("APERTRUST_THUMBNAIL_HAZE").is_some();
            let paths = std::env::split_paths(
                &std::env::var_os("APERTRUST_THUMBNAIL_RAWS").expect("two raw paths"),
            )
            .collect::<Vec<_>>();
            // Three runs of each, or as many as APERTRUST_THUMBNAIL_ROUNDS says.
            let rounds = std::env::var("APERTRUST_THUMBNAIL_ROUNDS")
                .ok()
                .and_then(|rounds| rounds.parse().ok())
                .unwrap_or(3);
            for (index, source) in paths.iter().enumerate() {
                for round in 0..rounds {
                    let path = scratch(&format!("rendered-timing-{index}-{round}"));
                    std::fs::hard_link(source, &path).unwrap();
                    let mut driven = Driven::new(&[&Sample, &HazeRemoval]);
                    driven.engine.load = open::files();
                    driven.run([
                        Command::Open(path.clone()),
                        Command::Resize {
                            width: 2400,
                            height: 1600,
                        },
                    ]);
                    let events = driven.settle();
                    assert!(failures(&events).is_empty(), "{:?}", failures(&events));
                    let change = |value| {
                        if haze {
                            self::haze(value, true)
                        } else {
                            set("brightness", ControlValue::Number(value), true)
                        }
                    };
                    let latency = |events: &[Event]| {
                        events
                            .iter()
                            .find_map(|event| match event {
                                Event::Frame(frame) => Some(frame.latency_ms),
                                _ => None,
                            })
                            .unwrap()
                    };
                    // The same change, settled, as the frames beside the still have it.
                    if haze {
                        driven.run([change(0.4)]);
                    }
                    // Alone, in the rhythm the still meets below: the photo still for
                    // EDITING_QUIET, then four changes 20 ms apart, six times; the first of each
                    // four after a pause apart, as the GPU slows while idle.
                    let (mut alone_first, mut alone) = (Vec::new(), Vec::new());
                    let mut passes = Vec::new();
                    for turn in 0..24 {
                        if turn % 4 == 0 {
                            std::thread::sleep(pipeline::EDITING_QUIET);
                        }
                        let events = driven.run([change(if turn % 2 == 0 { 0.6 } else { 0.5 })]);
                        if turn % 4 == 0 {
                            alone_first.push(latency(&events));
                        } else {
                            alone.push(latency(&events));
                        }
                        if let Some(Event::Frame(frame)) =
                            events.iter().find(|event| matches!(event, Event::Frame(_)))
                        {
                            passes = frame.timings.passes.clone();
                        }
                        driven.gpu.wait().unwrap();
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    // The last frame alone's GPU time, and its three slowest passes.
                    let gpu_ms: f64 = passes.iter().map(|(_, ms)| ms).sum();
                    passes.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let slowest_passes = (passes.iter().take(3))
                        .map(|(name, ms)| format!("{name} {ms:.2}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let open = driven.engine.open.as_ref().unwrap();
                    let planning = Instant::now();
                    let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
                        panic!("a still's plan");
                    };
                    let plan_ms = planning.elapsed().as_secs_f64() * 1e3;
                    let budget = driven.engine.limits.budget;
                    let prepare = Instant::now();
                    let (mut still, _) = pollster::block_on(
                        driven
                            .engine
                            .open
                            .as_mut()
                            .unwrap()
                            .pipeline
                            .as_mut()
                            .unwrap()
                            .still(&driven.gpu, (*plan).clone(), budget),
                    )
                    .unwrap();
                    let prepare_ms = prepare.elapsed().as_secs_f64() * 1e3;
                    // The GPU woken from the pause above, as a still meets it after an edit.
                    driven.run([change(0.55)]);
                    driven.gpu.wait().unwrap();
                    let render = Instant::now();
                    let mut slowest = 0.0f64;
                    loop {
                        let turn = Instant::now();
                        if matches!(still.step(&driven.gpu).unwrap(), Step::Done(_)) {
                            break;
                        }
                        driven.gpu.wait().unwrap();
                        slowest = slowest.max(turn.elapsed().as_secs_f64() * 1e3);
                    }
                    let render_ms = render.elapsed().as_secs_f64() * 1e3;
                    // Beside the live frame, as a person editing would have it: the still takes
                    // a turn once the photo has stood still, then the editing resumes, four
                    // changes 20 ms apart, the still asked for a turn after each, as the engine
                    // thread asks; then the photo stands still again.
                    let (mut still, _) = pollster::block_on(
                        driven
                            .engine
                            .open
                            .as_mut()
                            .unwrap()
                            .pipeline
                            .as_mut()
                            .unwrap()
                            .still(&driven.gpu, *plan, budget),
                    )
                    .unwrap();
                    still.yield_to(Arc::clone(&driven.engine.last_change));
                    let (mut resumed, mut editing) = (Vec::new(), Vec::new());
                    let mut turn = 0;
                    let (size, pixels) = 'still: loop {
                        std::thread::sleep(pipeline::EDITING_QUIET);
                        if let Step::Done(picture) = still.step(&driven.gpu).unwrap() {
                            break 'still picture;
                        }
                        for change_at in 0..4 {
                            let events =
                                driven.run([change(if turn % 2 == 0 { 0.6 } else { 0.5 })]);
                            turn += 1;
                            let ms = latency(&events);
                            if change_at == 0 {
                                resumed.push(ms);
                            } else {
                                editing.push(ms);
                            }
                            driven.gpu.wait().unwrap();
                            let left = still.left();
                            if let Step::Done(picture) = still.step(&driven.gpu).unwrap() {
                                break 'still picture;
                            }
                            assert_eq!(still.left(), left, "no turn while the photo changes");
                            std::thread::sleep(Duration::from_millis(20));
                        }
                    };
                    let cache =
                        Arc::new(Cache::create(path.parent().unwrap().join("cache")).unwrap());
                    let upkeep = Upkeep::start(
                        CacheOptions {
                            cache,
                            limit: Limit::Unlimited,
                        },
                        &driven.engine.jobs.control,
                        Arc::new(|| {}),
                        Arc::new(AtomicBool::new(false)),
                    );
                    let image = thumbnail::rendered::rgba(size, &pixels);
                    let write = Instant::now();
                    for size in library::THUMBNAIL_SIZES {
                        let image = thumbnail::rendered::average(&image, size);
                        assert!(thumbnail::write(
                            &upkeep,
                            &library::ThumbnailKey {
                                slot: slot_of(&path, size),
                                version: library::rendered_version(&[0; 32])
                            },
                            &image,
                            "timing"
                        ));
                    }
                    let write_ms = write.elapsed().as_secs_f64() * 1e3;
                    let spread = |times: &mut Vec<f64>| {
                        times.sort_by(f64::total_cmp);
                        (times[0], times[times.len() / 2], times[times.len() - 1])
                    };
                    let (alone_min, alone_median, alone_max) = spread(&mut alone);
                    let (first_min, first_median, first_max) = spread(&mut alone_first);
                    let over =
                        |times: &[f64], max: f64| times.iter().filter(|&&ms| ms > max).count();
                    let (editing_over, resumed_over) =
                        (over(&editing, alone_max), over(&resumed, first_max));
                    let (_, editing_median, editing_max) = spread(&mut editing);
                    let (_, resumed_median, resumed_max) = spread(&mut resumed);
                    eprintln!(
                        "{}{} round {round}: prepare {prepare_ms:.2} ms, render {render_ms:.2} ms \
                         (slowest turn {slowest:.2} ms), JPEG writes {write_ms:.2} ms; frame \
                         alone {alone_min:.2} / {alone_median:.2} / {alone_max:.2} ms, its first \
                         after a pause {first_min:.2} / {first_median:.2} / {first_max:.2} ms; \
                         editing beside the still median {editing_median:.2}, worst \
                         {editing_max:.2} ms, {editing_over} of {} over the slowest alone; \
                         resumed after a turn median {resumed_median:.2}, worst {resumed_max:.2} \
                         ms, {resumed_over} of {} over the slowest first alone; frame alone on the GPU {gpu_ms:.2} ms, slowest passes \
                         {slowest_passes}; a plan {plan_ms:.2} ms",
                        source.display(),
                        if haze { " (haze)" } else { "" },
                        editing.len(),
                        resumed.len(),
                    );
                    drop(driven);
                    remove(&path);
                }
            }
        }

        /// Times flipping through photos never edited, as the Viewer's → does, for
        /// docs/engine.md: APERTRUST_FLIP_RAWS lists raw paths, separated by the platform's
        /// path-list separator, each hard-linked APERTRUST_FLIP_PHOTOS times, 20 by default,
        /// into a temporary folder of its own, which must be on the raws' file system, each
        /// link with a sidecar never edited naming a first copy of its own, so that it has
        /// its own thumbnail slots, with a cache, under the default setting, never, through a session of its own with the
        /// built-in tools. Each is opened APERTRUST_FLIP_DWELL_MS after the one before went
        /// live, 0 by default; APERTRUST_FLIP_NO_CACHE leaves the cache out, for the same
        /// flip with no thumbnail work. Prints, for each raw, how many photos have a render
        /// at every size, and the median and the slowest time from each `Open` to its
        /// photo's first live frame (`Frame::latency_ms`), the first photo left out, as it
        /// compiles the kernels.
        #[test]
        #[ignore = "needs raws on the timing machine"]
        fn time_flipping_photos() {
            let paths =
                std::env::split_paths(&std::env::var_os("APERTRUST_FLIP_RAWS").expect("raw paths"))
                    .collect::<Vec<_>>();
            let photos: usize = std::env::var("APERTRUST_FLIP_PHOTOS")
                .ok()
                .and_then(|photos| photos.parse().ok())
                .unwrap_or(20);
            let dwell = Duration::from_millis(
                std::env::var("APERTRUST_FLIP_DWELL_MS")
                    .ok()
                    .and_then(|ms| ms.parse().ok())
                    .unwrap_or(0),
            );
            let gpu = gpu();
            for (index, source) in paths.iter().enumerate() {
                let first = scratch(&format!("flip-timing-{index}"));
                let folder = first.parent().unwrap().to_owned();
                let extension = source.extension().unwrap_or_default();
                let links: Vec<PathBuf> = (0..photos)
                    .map(|photo| {
                        let link = folder.join(format!("{photo:02}")).with_extension(extension);
                        std::fs::hard_link(source, &link).unwrap();
                        // Links share the raw's fingerprint: a sidecar never edited, its
                        // first copy's id the link's own, gives each its own slots.
                        let mut file = sidecar::Edits::new(BUILD);
                        file.photo = Some(link.file_name().unwrap().to_string_lossy().into());
                        file.copies.push(apertrust_library::sidecar::VirtualCopy {
                            id: format!("{photo:08x}"),
                            number: "0".to_owned(),
                            name: String::new(),
                            name_clock: None,
                            end: String::new(),
                            fields: Vec::new(),
                            clocks: Vec::new(),
                            history: Vec::new(),
                        });
                        std::fs::write(sidecar::path_for(&link), file.to_xml()).unwrap();
                        link
                    })
                    .collect();
                let cache = Arc::new(Cache::create(folder.join("cache")).unwrap());
                let options = CacheOptions {
                    cache: Arc::clone(&cache),
                    limit: Limit::Unlimited,
                };
                // With no cache, the same flip with no thumbnail work.
                let options =
                    (std::env::var_os("APERTRUST_FLIP_NO_CACHE").is_none()).then_some(options);
                let tools = apertrust_tools::TOOLS;
                let (session, wakes) = spawned(&gpu, tools, options, open::files());
                session.send(Command::Resize {
                    width: 2400,
                    height: 1600,
                });
                let frame = |event: &Event| matches!(event, Event::Frame(_));
                let mut times = Vec::new();
                for link in &links {
                    let mut events = open_live(&session, &wakes, link);
                    if !events.iter().any(frame) {
                        events.extend(until(&session, &wakes, frame));
                    }
                    assert!(failures(&events).is_empty(), "{:?}", failures(&events));
                    let latency = (events.iter())
                        .find_map(|event| match event {
                            Event::Frame(frame) => Some(frame.latency_ms),
                            _ => None,
                        })
                        .unwrap();
                    times.push(latency);
                    std::thread::sleep(dwell);
                }
                drop(session);
                // The photos with a render at every size: none flicked past within
                // `UNEDITED_SETTLE`.
                let rendered = (links.iter())
                    .filter(|link| {
                        library::THUMBNAIL_SIZES.iter().all(|&size| {
                            let slot = slot_of(link, size);
                            (cache.version(THUMBNAILS, &slot).ok().flatten())
                                .is_some_and(|version| version.starts_with(library::RENDERED))
                        })
                    })
                    .count();
                let mut later = times[1..].to_vec();
                later.sort_by(f64::total_cmp);
                let (median, slowest) = (later[later.len() / 2], later[later.len() - 1]);
                let each = (times.iter())
                    .map(|ms| format!("{ms:.0}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                eprintln!(
                    "{}: {photos} photos, each shown {dwell:?}, {rendered} rendered, from the \
                     Open to the first live frame, the first left out: median {median:.1} ms, \
                     slowest {slowest:.1} ms; each: {each}",
                    source.display(),
                );
                remove(&first);
            }
        }
    }
}
