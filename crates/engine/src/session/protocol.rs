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

//! The session protocol: what a client sends the session, [`Command`], what the session
//! tells it, [`Event`], and what they carry (decision 59; `docs/session-protocol.md`).
//!
//! These types stand in for the session protocol's until `apertrust-protocol` exists.
//! The commands, the events and what they carry derive serde in decision 59's JSON shape,
//! `Frame` excepted, and `tests/protocol.rs` round-trips every variant but the tests' own
//! commands, which serde skips; `Access` and `Topic` are the session's own, never sent.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use apertrust_base::cache::{CacheCommand, CacheEvent, Kind};
use apertrust_base::wire::Id;
use apertrust_export::{ExportSettings, Places};
use apertrust_library::Rating;
use apertrust_library::fields::FieldValue;
use apertrust_library::ops::{LibraryCommand, LibraryEvent};
use apertrust_plugin::{
    Checkerboard, ImageContext, ReadoutValue, TextChoices, Unavailable, Value, WarpInterpolator,
};
use apertrust_tools::check::ToolError;
use apertrust_tools::processing::dynamic_range::Method;
use apertrust_tools::{
    ControlValue, LabelValue, Listed, Mark, NoReading, Range, Setting, ToolValues,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{BatchEvent, Selection, SelectionCommand, TestCommand, facts, library};
use crate::compute::{ComputeError, Timings};
use crate::edit::EditError;
use crate::export_job::ExportStatus;
use crate::export_preview::ExportPreview;
use crate::gpu::GpuContext;
use crate::history::{BatchId, History, Note, RatingChange, StepId, StepSource};
use crate::jobs::{JobEvent, JobId, Message};
use crate::picker::{PhotoModeCommand, PhotoModeOn, PhotoModeRef, PickerReading};
use crate::pipeline::PlanError;
use crate::scopes::{Graphs, Reading};
use crate::sidecar::{self, ViewOnly};
use crate::view::{FramePlace, Moved, Placement, View};
// Named by the docs alone.
#[cfg(doc)]
use {
    super::{Batched, RETRIES_KEPT, Session},
    crate::jobs,
    apertrust_tools::ProcessingTool,
};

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
    /// Set several of a tool's controls as one change, each kept, as a typed aspect writes
    /// Crop's two terms, a worked field its controls or a tool's action its writes: every
    /// value checked as [`Command::SetControl`] checks it, a number's range the one the
    /// tool's values give once all are written, all or none; then the tool's follow writes
    /// run once, over every control it moved, after all are written, as darktable's aspect
    /// callback sets both terms before it applies the aspect (`crop.c`
    /// `_event_aspect_presets_changed`). A follow write to one of `values`' controls is
    /// left out, its value as written standing, as the tool worked them out together, but
    /// for the followed control's declared fallback (decision 126). A view's coordinate is
    /// refused, as a control the tool lacks. It completes a change, one step of the tool,
    /// which saves the edit.
    SetControls {
        tool: String,
        values: Vec<(String, ControlValue)>,
    },
    /// A tool's `Compute` end item run by the session (decision 107), the tone equalizer's
    /// Fit zones first: what the tool's `ProcessingTool::apply` works out from the current
    /// reading of each of its readouts (decision 19) and its values, applied as the
    /// [`Command::SetControls`] of it, which it is from then on: one change, one step of
    /// the tool. A tool the session lacks is refused ([`EditError::UnknownTool`]), and so
    /// are a compute the tool does not declare ([`SessionError::UnknownCompute`]) and one
    /// with no current reading, as after a command on the edit earlier in its batch, or
    /// nothing worked out from it ([`SessionError::NotComputed`]).
    Compute { tool: String, compute: String },
    /// A control back to its default for the photo, no longer kept. A view's coordinate
    /// goes back to its value at the tool's defaults, holding the others; once all are
    /// there, the view's controls are reset exactly.
    ResetControl { tool: String, control: String },
    /// Every control of a tool back to its default, but for those its reset keeps
    /// (`ProcessingTool::reset_keeps`, as Dynamic range's method): the header's reset.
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
    /// so they take no follow writes, as [`Command::ApplyPreset`]'s take none but on a row
    /// that declares `PresetRow::follows`; the tool is redrawn, as darktable's `gui_update` runs after a preset. It completes a change,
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
    /// resize, the scopes, a cancel naming another tool, [`Command::RetrySave`] and a
    /// `Step` refused as `DefaultSource` or `EmptyStep` leave it under way. The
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
    /// Apply an option of a tool's preset row (decision 2), as White balance's Mode, one
    /// of its own or one the photo lists ([`PresetState::listed`], decision 27): the
    /// controls it writes take its values for the photo as one change, each kept, and the
    /// tool's other controls stay as they are. An option the photo cannot have
    /// ([`PresetState::available`]), or one the row lacks, is refused, and so is an id the
    /// photo does not list (`EditError::NotListed`). It completes a change, which saves
    /// the edit.
    ApplyPreset {
        tool: String,
        preset: String,
        option: String,
    },
    /// Set a parameter no tool owns yet, of an operation an unedited photo runs; any
    /// other is refused, and so is any `instance` but 0, the one such an operation has,
    /// and the default where a client leaves it out (decision 140). It leaves the protocol
    /// before the first release, and is saved with the next completed change.
    Set {
        operation: String,
        param: String,
        value: Value,
        #[serde(default)]
        instance: u32,
    },
    /// The whole edit back to a new photo's: one history step noted `history-reset`
    /// ([`Note::reset`]) holding every tool it reset, each back to its defaults, a
    /// switched one off (decision 32) and one on by default on (decision 115); and where
    /// Dynamic range then holds the Default tone mapper's method other than as it held
    /// (decision 142), a step of Dynamic range after it, in its batch. Undo brings both
    /// back.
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
    /// It holds only `SetControl`, `SetControls`, `ResetControl`, `ResetTool`, `SetTool`,
    /// `Enable`, `Keep`, `ApplyPreset`, `Set` and `Reset`, applied in order, all or none:
    /// one refused refuses the whole, which changes nothing, naming its index
    /// ([`SessionError::InStep`]), and any other command inside is refused so
    /// ([`SessionError::NotInStep`]). [`StepSource::Default`] is the session's alone,
    /// refused ([`SessionError::DefaultSource`]), and so is a `Step` holding nothing
    /// ([`SessionError::EmptyStep`]), both before the gesture under way is touched.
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
    /// Show a tool's view on the photo in place of the render, or with `None` none
    /// (decision 107, rule 6; `docs/session-protocol.md`, Views): one across the edit,
    /// turning one on turning any other off, as the tone equalizer's Show zones shows its
    /// zones. View state, as [`Command::Hide`] is, never a command on the edit: no history
    /// step, nothing written, no export, still or thumbnail changed, a gesture under way left
    /// under way; the live frame's plans alone show it, its operation showing the view in
    /// place of its output and, for a view shown alone, the operations after it left out
    /// but those that move pixels, Colour balance's ranges rendered by the rest, and while
    /// it is on a tool's colour picker measures and applies nothing, as while
    /// `Hide` hides a tool. It ends as the photo closes or another opens, and as its tool no
    /// longer renders in the live frame: turned off, reset, or hidden by `Hide`. Reported as
    /// [`ToolState::view`]. A tool the session lacks is refused ([`EditError::UnknownTool`]),
    /// and so are a view it does not declare ([`SessionError::UnknownView`]) and one of a tool
    /// that does not render ([`SessionError::ViewOff`]); with no photo open, nothing.
    ShowView(Option<ViewRef>),
    /// Write the open photo's edit again after its last write failed, as a client's Try
    /// again does; otherwise nothing. It changes no value and leaves a gesture under way,
    /// and is reported [`Event::Saved`] or failed as any write is.
    RetrySave,
    /// Free the GPU memory the engine can render again, as a client leaves the screen or
    /// is short of memory (decision 122): the open photo's zoomed detail, and its viewport
    /// pipeline's buffers, its edit cache, cache points and whole-image results among them,
    /// but the raw stage's output, its first cache point, and its compiled kernels. The
    /// frame shown stays in its display buffers, so a client draws it again with no render;
    /// the next render builds what was freed again from the raw stage's output. Freed last
    /// in its turn, after the frames the turn's commands render, the fitted frame that
    /// follows the detail included. Never a command on the edit: it ends no gesture, sends
    /// nothing, and leaves the edit, the view, the jobs and the exports as they are. With
    /// no photo live, nothing.
    FreeMemory,
    /// Count each frame for the scopes, the totals and these graphs, or, with `None`, as
    /// until a client first asks, count nothing. Asking for what the frame shown was not
    /// counted for counts that frame again, without rendering.
    Scopes(Option<Graphs>),
    /// The readouts the client shows now (decision 19; `docs/engine.md`, Readouts), by tool,
    /// replacing the last set: each counted while its tool's operation is planned and its
    /// key changes, its reading sent as [`Event::Readout`]; empty, as until a client first
    /// asks, counts nothing. One asked whose reading is current is sent again with no
    /// render, one with none counted by a render from the newest cache point before its
    /// operation, the frame unchanged. One no tool declares is refused and reported, the
    /// others counted. Never a command on the edit.
    Readouts(Vec<ReadoutId>),
    /// The interpolator every warp samples with, as `processing.warp_interpolator` now
    /// gives it (decision 123), for a setting that applies at once: every plan's image
    /// context takes it from then on, the viewport's, an export's asked for after it, a
    /// thumbnail's and a still's. A change renders the open photo's frame again, its plan
    /// with it, the edit cache starting again at the first warp, whose key moves; the
    /// same, nothing. Thumbnails and stills made with another stay until they are made
    /// again. Never a command on the edit: the edit does not store it.
    WarpInterpolator(WarpInterpolator),
    /// Whether a slow slider drag at Fit renders at a lower scale until it is let go, as
    /// `engine.lower_slow_drags` now gives it (decision 132), for a setting that applies
    /// at once: from the next drag on, off lowering none; a drag under way keeps the scale
    /// it has. Renders nothing, and is never a command on the edit: the edit does not store
    /// it.
    LowerSlowDrags(bool),
    /// Whether a geometry drag's steps place the last frame the session published, as
    /// `engine.move_geometry_drags` now gives it (decision 181), for a setting that
    /// applies at once: from the next step on, a drag under way's among them, off placing
    /// none and lowering such a drag as any slow drag (decision 132). Renders nothing, and
    /// is never a command on the edit: the edit does not store it.
    MoveGeometryDrags(bool),
    /// The method Dynamic range starts on in a photo with no edit, as `engine.tone_mapper`,
    /// the Default tone mapper, now gives it (decision 142), for the next such photo: its
    /// default steps record it, so an edit made keeps its method whatever this says later.
    /// The photo open keeps the method it has. Renders nothing, and is never a command on
    /// the edit.
    ToneMapper(Method),
    /// The photo mode on (decision 124; `docs/session-protocol.md`, Photo modes): one at
    /// a time, whatever its kind, turning one on turning the one before it off, told in
    /// [`Event::PhotoMode`]. An Adjust photo mode's `On` and `Off` are taken with or
    /// without a photo, on one open for viewing only too; it stays on across photos and
    /// through every change of the edit, its view given to the live frame's plans alone,
    /// the frame rendered again where its operation is in the shown edit; a picker's
    /// commands for it are refused ([`SessionError::NotPick`]). Its gestures write the
    /// edit through its tool, a drag one history step ([`PhotoModeCommand::Gesture`]),
    /// and its marks, its tool's controls on the photo, ride in the fact. One that reads
    /// (decision 139) takes `Pointer` and `Point` as its places, view state, the pointer's
    /// kept in the photo's coordinates and mapped back through the live frame's geometries
    /// as it is measured, the fixed one kept in the original image's and dropped as another
    /// photo opens;
    /// its tool's readout is measured there, at most one sample-only render a turn, and
    /// its readings ride in the fact ([`crate::picker::ModeReading`]). `Pointer` is
    /// refused with no such mode on ([`SessionError::NoGesture`]).
    ///
    /// The active colour picker (decision 79; `docs/pickers.md`): turned on, its point or
    /// area moved, switched between them, reset or turned off, a tool's or the Colour
    /// picker's, and a tool's pickers' settings and channel. View state,
    /// never a command on the edit, though a tool's picker writes the edit: its tool
    /// turned on with it, and its readings applied through the tool's pick, the first
    /// after it turns on and each after its region moves, a drag's one gesture. Answered by
    /// [`Event::Picker`]; `On` refused before the photo is live ([`SessionError::NotLive`]),
    /// for a tool's picker on a photo open for viewing only ([`SessionError::ViewOnly`]) or
    /// while `Hide` hides a tool ([`SessionError::Hidden`]),
    /// and for a photo mode no tool declares ([`SessionError::UnknownPhotoMode`]); a point, an
    /// area, a switch or a reset with no picker on ([`SessionError::NoPicker`]); a
    /// switch, a point for an area picker or an area for a point picker, of a tool's
    /// picker that takes one kind ([`SessionError::OneKind`]); a setting no picker of the
    /// tool reads ([`SessionError::UnknownSetting`]).
    PhotoMode(PhotoModeCommand),
    /// Each tool's auto adjust (decision 143; `docs/gui.md`, A section's header and Auto
    /// adjust), as the wand sends it with its one tool and the Toolbar's Auto adjust with
    /// the checked ones: run in the pipeline's order, each measured on the render with the
    /// earlier ones' writes, an [`apertrust_tools::AutoAdjust::Pick`] its picker read once
    /// over its default area as [`PhotoModeCommand::Once`] reads it, with the settings its
    /// entry gives, its tool turned on as `Once` turns it on. A tool with no auto adjust,
    /// one not ready (`ProcessingTool::auto_adjust_ready`, `picker_ready` and the picker
    /// offered) and one whose picker cannot start is skipped. What they write is one
    /// completed change of source Auto, a step of each tool it writes, in one batch where
    /// there are several, so one Undo takes it back whole; it never merges, and makes no
    /// step where nothing changes. A picker on is turned off first. A picker turned on or
    /// off, or a move through the history, before the last reading arrives ends it, what
    /// it wrote so far a change of its own, the tool being measured and those after it
    /// dropped; a command on the edit ends it so too, but the tool being measured still
    /// applies its reading, as a step of its own; a pick refused ends it, the earlier
    /// tools' writes one step, the rest dropped, the command answered
    /// [`SessionError::Refused`]. Not on the edit, as `PhotoMode` is not, though its picks
    /// write it. Refused as `Once` is: before the photo is live ([`SessionError::NotLive`]),
    /// on a photo open for viewing only ([`SessionError::ViewOnly`]), while `Hide` hides a
    /// tool ([`SessionError::Hidden`]), for a tool the session lacks and a setting none of
    /// a tool's pickers reads ([`SessionError::UnknownSetting`]).
    AutoAdjust { tools: Vec<AutoAdjustTool> },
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
    /// The names a text control of `tool` chooses from (decision 171), answered in this
    /// command's number by [`Event::TextChoices`]: what the operation lists for the
    /// parameter the control maps as it is, at the open photo's edit as it stands, with
    /// `typed` the name typed so far, if any. It changes nothing. Refused for a tool the
    /// session lacks, a control it lacks ([`EditError`]), one with no choices
    /// ([`SessionError::NoTextChoices`]) and with no photo open. Not a command on the edit:
    /// it ends no gesture.
    TextChoices {
        tool: String,
        control: String,
        #[serde(default)]
        typed: Option<String>,
    },
    /// Downloads a newer version's package for the app to install (decision 149): the
    /// file at `url`, pinned by its `size` in bytes and its `sha256`, as the version list
    /// the app verified names it, fetched through base's downloader into `destination`, its
    /// folder made where it is missing. A cancellable job of kind `update` on darktable's
    /// `UserForeground` queue, its title "Downloading the update" and its progress the
    /// file's bytes; a file of another size or SHA-256 is refused and deleted, as every
    /// pinned file is. Answered in this command's number by [`Event::UpdateDownload`], a
    /// failure also ending the job with its cause, and by nothing for a cancel, whose
    /// partial file is kept for the next. The person's alone: no agent downloads an update.
    DownloadUpdate {
        url: String,
        size: u64,
        sha256: String,
        destination: PathBuf,
    },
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
    ///
    /// Photos opened alone are read by a job of their own with no progress, each one's
    /// sidecar as a listing reads it, its rating coming as [`LibraryEvent::PhotoRating`]
    /// in the open's number; the next open or close cancels it.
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
    /// A test's own command ([`TestCommand`]), which no client sends: outside the engine's
    /// tests it has no value. Never on the wire.
    #[doc(hidden)]
    #[serde(skip)]
    Test(TestCommand),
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

/// A tool whose auto adjust [`Command::AutoAdjust`] runs, with its pickers' settings as
/// the client keeps them, as [`PhotoModeCommand::Once`] takes them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoAdjustTool {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub tool: Id,
    #[serde(deserialize_with = "apertrust_base::wire::id::pairs")]
    pub settings: Vec<(&'static str, ControlValue)>,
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
/// gesture under way, but for a change that goes on with it or takes it in, a `Step`
/// refused as `DefaultSource` or `EmptyStep`, `RetrySave` and a `CancelGesture` naming
/// another tool, and is refused on a photo open for viewing only, but `DiscardHistory` on
/// one whose history cannot be read (`sidecar::Reason::Unreadable`), and on a photo not yet
/// live.
#[deny(
    clippy::wildcard_enum_match_arm,
    reason = "each command decided here by name (decision 119)"
)]
pub(super) fn on_edit(command: &Command) -> bool {
    match command {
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
        | Command::Rate { .. }
        | Command::SetMetadata { .. }
        | Command::RenameCopy { .. }
        | Command::Cache(_)
        | Command::Test(_) => false,
        Command::SetControl { .. }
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
        | Command::RetrySave => true,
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
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each command decided here by name (decision 119)"
    )]
    pub fn access(&self) -> Access {
        match self {
            Command::Open(_) | Command::Close => Access::Photos,
            // The person's client's, as it leaves the screen: an agent never slows its frames.
            Command::Resize { .. } | Command::View(_) | Command::FreeMemory => Access::Person,
            Command::SetControl { .. }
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
            Command::Hide { .. }
            | Command::ShowView(_)
            | Command::Scopes(_)
            | Command::Readouts(_) => Access::Person,
            Command::PhotoMode(picker) => match picker {
                PhotoModeCommand::On {
                    mode: PhotoModeRef::ColourPicker | PhotoModeRef::Tool { .. },
                    ..
                }
                | PhotoModeCommand::Point { .. }
                | PhotoModeCommand::Area { .. }
                | PhotoModeCommand::Switch
                | PhotoModeCommand::Reset
                | PhotoModeCommand::Settings { .. }
                | PhotoModeCommand::Channel { .. }
                | PhotoModeCommand::Off
                | PhotoModeCommand::Pointer { .. }
                | PhotoModeCommand::Gesture { .. } => Access::Person,
                PhotoModeCommand::Once { .. } => Access::EditOpenPhoto,
            },
            Command::AutoAdjust { .. } => Access::EditOpenPhoto,
            // It can stop, or run again, an export, a folder's open or a cache's Clear.
            Command::CancelJob { .. } | Command::RetryJob { .. } => Access::Organise,
            Command::Export { .. } | Command::PreviewExport { .. } => Access::Export,
            Command::Summarise { .. } | Command::TextChoices { .. } => Access::View,
            // The person's, as it downloads an app to install.
            Command::DownloadUpdate { .. } => Access::Person,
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
                // It copies photos into the person's folders, or the sample photos into
                // their Pictures folder, or reaches the network for those photos' release
                // before Get Sample Photos… asks.
                LibraryCommand::Import { .. }
                | LibraryCommand::LookUpSamples { .. }
                | LibraryCommand::GetSamples { .. } => Access::Organise,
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
            // The person's setting `processing.warp_interpolator`, which every export renders by.
            Command::WarpInterpolator(_) => Access::Organise,
            // The person's settings `engine.lower_slow_drags` and `engine.move_geometry_drags`.
            Command::LowerSlowDrags(_) | Command::MoveGeometryDrags(_) => Access::Organise,
            // The person's setting `engine.tone_mapper`, which every new photo's edit takes.
            Command::ToneMapper(_) => Access::Organise,
            // The tests' own start jobs; the top scope, so never the loosest case.
            Command::Test(_) => Access::Organise,
        }
    }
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
    /// Where a geometry drag's step places the last frame published (decision 181): sent
    /// as the step reaches the engine thread, between a frame's chunks, or at the start of
    /// the turn that applies it, after the frame it names. A fact: only the newest counts.
    /// A client draws the frame it names there until a later frame lands, and ignores one
    /// naming a frame it does not show.
    Moved(Moved),
    /// What a frame holds, counted for the scopes, about a frame after it; `through`
    /// names the frame by the commands it includes.
    Scopes(Reading),
    /// A readout's reading (decision 19), after the frame it was counted for.
    Readout(ReadoutReading),
    /// The active colour picker's reading (decision 79), after the frame it measured, as
    /// it turns on and whenever its region or the frame's colour under it changes; `None`
    /// as it turns off. `through` is the reading's, or with none every command the session
    /// had applied as the picker turned off, so a client knows which of its commands the
    /// picker's end answers.
    Picker {
        through: u64,
        reading: Option<PickerReading>,
    },
    /// The photo mode on, of any kind, or none (decision 124), as one turns on or off,
    /// whatever turned it off: a picker turned on by `On`, a one-shot pick's being none,
    /// or an Adjust photo mode. `through` is every command the session had applied then.
    PhotoMode {
        through: u64,
        on: Option<PhotoModeOn>,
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
    /// The package [`Command::DownloadUpdate`] asked for, the command numbered `open`:
    /// downloaded and checked, at its path, or why not, in the downloader's words.
    UpdateDownload {
        open: u64,
        result: Result<PathBuf, String>,
    },
    /// The Metadata tool's summary of the photos [`Command::Summarise`] named, the command
    /// numbered `through` (decision 110). A client keeps the answer with the highest
    /// `through`; one built again as facts arrive has the same.
    Summary {
        through: u64,
        summary: Arc<facts::Summary>,
    },
    /// The names [`Command::TextChoices`], the command numbered `command`, asked for:
    /// what `tool`'s text `control` chooses from, or why its operation cannot list them, as
    /// where lensfun's database is unavailable. A notice answering that one command.
    TextChoices {
        command: u64,
        tool: String,
        control: String,
        choices: Result<TextChoices, Unavailable>,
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
    /// Something the person should hear of that is no job and no failure, a message id
    /// with its arguments, never translated text: a tool's follow write setting a control
    /// to its declared fallback ([`crate::edit::FellBack`], decision 126), as Rotate and
    /// perspective's failed fit sets Automatic cropping off, "Automatic cropping failed.",
    /// once, in the turn of the change that fell back, after that command's own events.
    Notice {
        message: Message,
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

/// A tool's view, by the tool's id and its own ([`Command::ShowView`]): one of its `View`
/// end items (decision 107).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ViewRef {
    pub tool: String,
    pub view: String,
    /// The checkerboard, from the client's theme, that a view laying the render over one
    /// draws, as Colour balance's views of its ranges (decision 138); darktable's where a
    /// client sends none.
    #[serde(default)]
    pub checkerboard: Checkerboard,
}

/// A readout a client asks for ([`Command::Readouts`]): one of a tool's
/// `ProcessingDefinition::readouts`, by the tool's id and its own.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ReadoutId {
    pub tool: String,
    pub readout: String,
}

/// A readout's reading ([`Event::Readout`]): its value decoded by its operation, `None`
/// while the tool's operation is neither planned nor hosted where it would run, as while
/// the tool is off, or where its input is too large to read (`too_large`); `through` names
/// the frame it was counted for, as [`Frame::through`] does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadoutReading {
    pub tool: String,
    pub readout: String,
    pub through: u64,
    pub value: Option<ReadoutValue>,
    /// Whether `value` is `None` because its operation, planned, has an input larger than
    /// one storage binding of the GPU, which the readout's pass binds whole (decision 14),
    /// as a 61 MP mosaic on lavapipe: no reading can come on this photo.
    #[serde(default)]
    pub too_large: bool,
}

impl ReadoutReading {
    /// Its value, or why none can come, as a tool's auto adjust reads it
    /// (`ProcessingTool::auto_adjust_ready`, decision 156).
    pub fn reading(&self) -> Result<&ReadoutValue, NoReading> {
        match (&self.value, self.too_large) {
            (Some(value), _) => Ok(value),
            (None, true) => Err(NoReading::TooLarge),
            (None, false) => Err(NoReading::NotPlanned),
        }
    }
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
    /// Where a geometry drag's step places the last frame: [`Event::Moved`].
    Moved,
    /// What the frame shown holds: [`Event::Scopes`].
    Scopes,
    /// The active colour picker's reading: [`Event::Picker`].
    Picker,
    /// The photo mode on: [`Event::PhotoMode`].
    PhotoMode,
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
            Event::Moved(_) => Fact::Moved,
            Event::Scopes(_) => Fact::Scopes,
            Event::Picker { .. } => Fact::Picker,
            Event::PhotoMode { .. } => Fact::PhotoMode,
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
            // photo's thumbnail, which answers one ask. A readout's reading answers a count,
            // each of its own, taken in every time.
            Event::Opened(_)
            | Event::Readout(_)
            | Event::Saved { .. }
            | Event::Export { .. }
            | Event::UpdateDownload { .. }
            | Event::TextChoices { .. }
            | Event::Library(_)
            | Event::Batch(_)
            | Event::Rated { .. }
            | Event::Notice { .. }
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
    /// Set when the photo is open for viewing only, saying which build wrote its edit and
    /// why: a newer Apertrust wrote it, or part of its history cannot be read
    /// ([`sidecar::Reason::Unreadable`]), which [`Command::DiscardHistory`] recovers and the
    /// first cannot.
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

    /// Every tool's notes ([`ToolState::notes`]), each named by its tool, in the tools'
    /// order: what the CLI and MCP say of the open photo (decision 171).
    pub fn notes(&self) -> Vec<ToolNote> {
        let notes = (self.tools.iter()).flat_map(|state| {
            let tool = state.tool;
            (state.notes.iter()).map(move |note| ToolNote {
                tool,
                note: note.clone(),
            })
        });
        notes.collect()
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
    /// The view of its own the live frame shows ([`Command::ShowView`], decision 107), of
    /// its `View` end items; `None` for every other tool, one view being on across the
    /// edit.
    #[serde(default, deserialize_with = "apertrust_base::wire::id::option")]
    pub view: Option<Id>,
    /// Every control, in the definition's order.
    pub controls: Vec<ControlState>,
    /// Every preset row, in the definition's order.
    pub presets: Vec<PresetState>,
    /// Every coordinate of every lossless view, in the definition's order.
    pub views: Vec<CoordinateState>,
    /// Every computed value, in the definition's order (decision 87).
    pub computed: Vec<ComputedState>,
    /// Every readout of its lines, in the definition's order, but those of a photo mode's
    /// reading, which go out with it ([`crate::picker::ModeReading::readouts`]): Colour
    /// calibration's CCT and the light's colour.
    pub readouts: Vec<ReadoutState>,
    /// Every action at its rows' ends, a menu button's and its menu's among them, in the
    /// page's order, with whether it can run (decision 107); then every picker, by its id,
    /// with whether it can start, as White balance's cannot while Colour calibration sets
    /// the light (decision 27).
    pub actions: Vec<ActionState>,
    /// Every warning at its sliders' ends, in the page's order, with whether it shows
    /// (decision 107).
    pub warnings: Vec<WarningState>,
    /// For a tool with a slider whose words follow the turn (`Slider::turned`), else false:
    /// whether the photo is turned a quarter after the tool's operation, as darktable's
    /// `isflipped` finds it (`ashift.c:3452-3476`): the diagonal of the operation's input,
    /// mapped forward through every later geometry of the plan, lies within 90° ± 45° of
    /// itself. A slider that says so (`Slider::turned`) reads its turned words then, as
    /// Rotate and perspective's lens shifts swap their labels. Where the plan's geometries
    /// cannot be worked out, the photo's own quarter turn ([`super::turned_by_exif`]).
    pub turned: bool,
    /// For a tool that reads it ([`apertrust_tools::ProcessingDefinition::reads_stage`]),
    /// the size at full resolution of the stage its first operation reads, as the edit
    /// plans it, a tool `Hide` hides counted, as its commands read it: Crop's input,
    /// after Orientation's turn. The session hands it to the
    /// tool's pure functions on their [`ImageContext::stage`](apertrust_plugin::ImageContext),
    /// and a client sets it on its own copy for that tool's calls. `None` for every other
    /// tool, and where the operations before it cannot be worked out.
    #[serde(default)]
    pub stage: Option<[u32; 2]>,
    /// Every value its lines of fields work out ([`apertrust_tools::FieldOf::Worked`]),
    /// in the page's order, as the tool's `worked` gives it for the values reported, or
    /// for its defaults while it is off, on the photo's image context with its stage:
    /// Crop's Size, its defaults' window while Crop is off, a DNG's user crop or else
    /// the whole stage. A client writes a value typed
    /// in one through the tool's `field`, as one [`Command::SetControls`].
    #[serde(default)]
    pub worked: Vec<WorkedState>,
    /// Why each control, coordinate and picker reported unavailable can change nothing,
    /// where the tool says (`ProcessingTool::unavailable`), in the definition's order:
    /// White balance's Temperature and Tint while Colour calibration sets the light
    /// (decision 27). A panel's tooltip says it in place of the row's promise.
    #[serde(default)]
    pub unavailable: Vec<UnavailableState>,
    /// What the operations of its instances that render tell of their render (decision
    /// 171), in pipeline order: Lens correction's Lensfun method finding no camera, or
    /// warning that vignetting may be overcorrected. Each turns on its warning of the same
    /// id in [`Self::warnings`], whose line says it in the tool's words; `text` is the
    /// operation's, for the log, the CLI and MCP. None for a tool off or hidden.
    #[serde(default)]
    pub notes: Vec<apertrust_plugin::Note>,
}

/// An operation's note on its render (decision 171), named by the tool that owns the
/// parameters of the note's instance (decision 29), since clients speak tools (decision
/// 4): an export's result carries these for each photo ([`PhotoResult::Written`]), and
/// the CLI says each on stderr.
///
/// [`PhotoResult::Written`]: crate::export_job::PhotoResult::Written
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolNote {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub tool: Id,
    pub note: apertrust_plugin::Note,
}

/// Why a control, a coordinate or a picker can change nothing ([`ToolState::unavailable`]):
/// its id and the tool's reason, `tool-<tool>-unavailable-<why>` its words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnavailableState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub why: Id,
}

/// A value a line of fields works out ([`apertrust_tools::FieldOf::Worked`]): what the
/// tool's `worked` gives for the values reported, on the photo's image context; `None`
/// where it gives none, or panics, the field drawn disabled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkedState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub value: Option<f32>,
}

/// A warning at a slider's end ([`apertrust_tools::End::Warning`]) or of a warning line:
/// whether it shows on the values reported, by the tool's `warning` check on the photo's
/// image context, off where the check panics (decision 107), or by a note of its id in
/// [`ToolState::notes`] (decision 171).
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
    /// For an action drawn with an icon of each of two states (`Face::Either`), the state
    /// the values are in, the tool's `action_on`: `Some(false)` its first, `Some(true)` its
    /// second, `None` neither, as for every other action.
    #[serde(default)]
    pub on: Option<bool>,
}

/// A readout at a line's start ([`apertrust_tools::ReadoutDef`]): what the tool gives for
/// the values reported ([`ProcessingTool::readout`]), on the photo's image context, as its
/// preset rows' matching is, and for one of a photo mode's reading at the place shown;
/// `None` where it gives none, or panics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadoutState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub readout: Option<apertrust_tools::pick::Readout>,
}

/// A computed value ([`apertrust_tools::Row::Computed`], or one a field's list is cut to,
/// [`apertrust_tools::FieldList`]): the number its operation computes from the photo as the
/// edit renders it, as `prepare` computes it (`Operation::computed`), asked only while the
/// tool's controls show the row or the line, a list's as if the tool were on while it is
/// off; `None` while hidden, and while the operation computes none, as without a raw's
/// histogram or a lens found.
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

/// A preset row's state (decision 2): which of its options the controls hold, which of
/// its own the photo can have, and which the photo lists after them (decision 27).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub preset: Id,
    /// The option whose values the controls hold (`ProcessingTool::matching`), one of the
    /// row's own or one of [`Self::listed`]; `None` for Custom.
    #[serde(default)]
    pub matching: Option<String>,
    /// The options this photo can have, in the row's order, none while it is open for
    /// viewing only; a panel draws the others disabled, and [`Command::ApplyPreset`]
    /// refuses them. An option that turns a picker on (`PresetRow::pickers`) is listed
    /// wherever the photo can be edited, as a picker can start there: a client sends
    /// `PhotoModeCommand::On` for it, and `ApplyPreset` refuses it.
    #[serde(deserialize_with = "apertrust_base::wire::id::vec")]
    pub available: Vec<&'static str>,
    /// The options the photo lists after the row's own, for a row that declares
    /// `PresetRow::listed`, in their order, each with its id and its label
    /// (`ProcessingTool::listed`), as the tool gives them for the values reported with
    /// them: none for any other row, or where the tool panics. [`Command::ApplyPreset`]
    /// takes their ids wherever the photo can be edited.
    #[serde(default)]
    pub listed: Vec<Listed>,
    /// The ids of [`Self::listed`] the photo cannot have while the controls hold the values
    /// reported with them, the tool giving no values for them (`ProcessingTool::preset`):
    /// White balance's camera presets while Colour calibration sets the light (decision
    /// 27). A panel draws them disabled, and [`Command::ApplyPreset`] refuses them.
    #[serde(default)]
    pub listed_unavailable: Vec<String>,
    /// The words over the listed options in the row's list (`ProcessingTool::listed_heading`),
    /// shown as given: the camera's maker and model over its white balance presets. `None`
    /// where the row lists none, the tool gives none, or it panics.
    #[serde(default)]
    pub heading: Option<String>,
    /// For a row that says its own Custom (`PresetRow::custom`), while no option matches:
    /// the arguments of its words, each a name and a number (`ProcessingTool::custom`), as
    /// Crop's Aspect's typed ratio. `None` otherwise, Custom then the shared words.
    #[serde(default)]
    pub custom: Option<Vec<(String, f32)>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlState {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub control: Id,
    pub value: ControlValue,
    /// Its untouched value for the photo, which a reset goes back to, but for a control
    /// the tool's reset keeps, as Dynamic range's `method` (`ProcessingTool::reset_keeps`).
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

/// A rendered frame: RGBA `f32` in the output profile's encoding, its fourth channel
/// colorout's mark of a colour outside the output profile's gamut, 1 or 0
/// (`ImageContext::marks_gamut`), rows top to bottom, in a storage buffer the session
/// never writes again while it is the latest frame.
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
    /// region at the scale rendered, its origin the region's corner, the interim's too,
    /// but while a drag leaves the detail pending ([`Self::detail_pending`]), the fitted
    /// frame's as at Fit.
    pub place: FramePlace,
    /// Zoomed past Fit, the fitted viewport's frame, the whole photo at the fitted scale,
    /// which a client draws, enlarged to the zoom, wherever the detail does not reach,
    /// and which the scopes count and the Colour picker samples (decision 99), in the
    /// first frame that carries it; `None` at Fit and while a drag leaves the detail
    /// pending, where the frame is that, and in a detail frame whose fitted frame follows.
    /// An interim carries it, and so does the exact frame after it, the same buffer.
    pub overview: Option<Overview>,
    /// Zoomed past Fit, whether the frame stands in for the exact detail, which follows
    /// (decision 99). Two frames do:
    /// - during a gesture whose change would rerun a whole-image round of the detail, the
    ///   fitted pipeline's frame, placed as at Fit, with no overview, which a client draws
    ///   enlarged where the detail would be; the detail follows the gesture's end, its
    ///   cancel or any other command that keeps the photo open, but a `View` of the view
    ///   the session holds, which moves nothing;
    /// - outside a gesture, the interim: the detail at its own place, with its overview,
    ///   its whole-image results the fitted pipeline's resampled; the exact frame follows
    ///   at the engine thread's first turn with no command waiting.
    ///
    /// A client never takes a pending frame as the view's last word. `false` otherwise.
    pub detail_pending: bool,
    /// Whether it was rendered from a plan with setup work left out (decision 179), as Lens
    /// correction's search for distort mode's decisions after a photo opens or its lens
    /// settings change, at Fit or zoomed: it stands in for the exact frame, which follows
    /// with no command once that work's jobs end. A client never takes it as the photo's
    /// last word: the app draws it and then the exact frame, each in one cut, and the CLI
    /// and MCP wait past it. `false` otherwise.
    pub setup_pending: bool,
    /// During a geometry drag, where this frame lies in the newest step the engine had read
    /// as it was published, a step after the frame's own (decision 181): `moved.frame` is
    /// this frame's `through`, so a client draws it there at once, never a moment at its
    /// own, older geometry. `None` where no newer step waited, or its placement is none.
    pub moved: Option<Moved>,
}

/// The fitted viewport's frame beside a zoomed one ([`Frame::overview`]): RGBA `f32`, its
/// fourth channel the gamut mark, as a frame is, in a storage buffer the session never
/// writes again while it is the latest frame's overview.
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
    /// wrote its edit, or its history can't be read ([`Photo::view_only`]).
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
    /// The readouts could not be counted or read back (decision 19); the frames go on
    /// without them for the rest of the session.
    #[error("the readouts are off: {0}")]
    Readouts(String),
    /// A readout asked for that no tool declares; the others are counted.
    #[error("no tool declares the readout {tool}.{readout}")]
    UnknownReadout { tool: String, readout: String },
    /// A [`Command::ShowView`] naming a view its tool does not declare (decision 107).
    #[error("{tool} has no view {view}")]
    UnknownView { tool: String, view: String },
    /// A [`Command::ShowView`] naming a view of a tool that does not render in the live
    /// frame, off or hidden by `Hide`: its operation, not planned, shows nothing.
    #[error("{tool} is off or hidden, so its view {view} shows nothing")]
    ViewOff { tool: String, view: String },
    /// A [`Command::Compute`] its tool does not declare, or has not built (decision 107).
    #[error("{tool} has no compute {compute}")]
    UnknownCompute { tool: String, compute: String },
    /// A [`Command::Compute`] with no current reading to work from, as after a command on
    /// the edit earlier in its batch, or none its tool works anything out from.
    #[error("{tool}'s {compute} has nothing to work from yet")]
    NotComputed { tool: String, compute: String },
    /// A [`Command::TextChoices`] for a control that is no text control with choices: one
    /// whose parameter its operation lists no names for (decision 171).
    #[error("{tool}'s {control} has no choices")]
    NoTextChoices { tool: String, control: String },
    /// A [`Command::View`] past Fit that the session cannot render yet, as the reason
    /// says: an operation or a region the detail's plan refuses, a
    /// visible rectangle larger than the GPU binds, or a detail pipeline the GPU cannot
    /// build. The view is the session's all the same, and
    /// its frames stay at Fit, as [`Frame::place`] says (decision 99).
    #[error("the photo stays at Fit: {0}")]
    Zoom(String),
    /// [`PhotoModeCommand::On`] or [`PhotoModeCommand::Once`] named a picker no tool
    /// declares, or one whose operation the plan lacks once its tool is on; `Once`, the
    /// Colour picker's too.
    #[error("no tool has that photo mode")]
    UnknownPhotoMode,
    /// [`PhotoModeCommand::On`], [`PhotoModeCommand::Once`] or
    /// [`PhotoModeCommand::Settings`] named a setting none of the tool's pickers reads.
    #[error("no colour picker of the tool reads the setting {0}")]
    UnknownSetting(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A picker's command for an Adjust photo mode (decision 124): its `On` with `area`,
    /// `settings` or a `channel`, a [`PhotoModeCommand::Once`] naming one, an area, a
    /// switch or a reset while one is on, which no picker is then, or a point while one
    /// that reads nothing is on (decision 139).
    #[error("an Adjust photo mode takes no picker's command")]
    NotPick,
    /// A colour picker's point, area, switch or reset with no picker on, or with only a
    /// one-shot pick's ([`PhotoModeCommand::Once`]), which takes no moves.
    #[error("no colour picker is on")]
    NoPicker,
    /// A [`PhotoModeCommand::Gesture`] with no photo mode on that takes it: none on, a
    /// picker, or an Adjust photo mode whose declaration lists no such gesture
    /// (`AdjustDef::takes`, decision 124), as one that reads (decision 139); or a
    /// [`PhotoModeCommand::Pointer`] with no Adjust photo mode on that reads.
    #[error("no photo mode on takes that gesture")]
    NoGesture,
    /// A tool's picker that takes one kind, `takes`, was asked for the other (decision
    /// 105): a [`PhotoModeCommand::Switch`], a [`PhotoModeCommand::Point`] for an area
    /// picker or a [`PhotoModeCommand::Area`] for a point picker. The picker stays at its
    /// kind and place, a drag under way going on.
    #[error("the colour picker takes only {}", kind_words(.takes))]
    OneKind { takes: apertrust_tools::PickerKind },
    /// [`PhotoModeCommand::On`] or [`PhotoModeCommand::Once`] named a tool's picker while
    /// the `Hide` hides a tool ([`Command::Hide`]): its reading would be the view's,
    /// not the edit's, and what it wrote would reach the edit and its exports (decision 78).
    #[error("a tool is hidden in the view")]
    Hidden,
    /// [`PhotoModeCommand::On`] or [`PhotoModeCommand::Once`] named a tool's picker that
    /// cannot start with the settings it carries
    /// ([`apertrust_tools::ProcessingTool::picker_ready`], decision 88), as Exposure's
    /// toward a reference with none set, so a script cannot pick toward nothing.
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
    /// The graphics card's device is lost, as `reason` says (a reset of the GPU, the card
    /// gone, the driver ended): told once, with the open photo's edit saved and the photo
    /// closed, and every later command refused with it, since nothing more computes or
    /// draws on that device (decision 145).
    #[error("the graphics card stopped answering: {0}")]
    DeviceLost(String),
    /// A [`Command::Rate`], [`Command::SetMetadata`], [`Command::RenameCopy`] or
    /// [`Command::TextChoices`] with no photo open or opening.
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
