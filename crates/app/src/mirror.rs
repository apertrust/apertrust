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

//! The app's mirror of the session (`docs/gui.md`, A frame; decision 59): the one place the
//! session's events enter the app. [`Mirror::apply`] takes one event, updates what the app
//! keeps of the session and returns the [`Reaction`]s the app owes in reply, the things
//! only egui, the dialog host or the platform can do. It holds no egui type and reaches
//! nothing outside the mirror, so a test feeds it events and reads the state and the
//! reactions back.
//!
//! - **What it holds:** the photo ([`PhotoState`]), the tools' values as the session last
//!   reported them with the changes sent since shown over them, what the Tools panel's
//!   editing tabs draw of them ([`Shown`]), the latest frame, the scopes' reading, whether
//!   the edit is on disk ([`Saving`]), the photo's history, which names what Undo and Redo
//!   would do ([`History`]), the photo mode on ([`photo_modes::Mirror`]), the active
//!   colour picker's readings ([`pickers::Mirror`]), the jobs
//!   ([`jobs::Mirror`]), the failure the Viewer shows, the open folder
//!   ([`folder::FolderState`]), the selection and the active photo as the session last
//!   told them ([`Selection`], decision 37) and the Export tool's floor for previews.
//!   Panels read it each frame; nothing subscribes.
//! - **What it does not hold:** the app's own state (the theme, a tab, a dialog open). That
//!   changes by intents after the frame, with no event.
//! - **No photo:** before any, after an open fails and once a photo closes, the Tools panel
//!   draws every tool at its definition's defaults and Scopes with no graph, disabled
//!   ([`Shown::Nothing`]): never a blank panel.
//! - **A switch:** from the moment another photo is asked for until its values arrive, the
//!   photo left's values stay ([`Shown::Held`]), and its history and facts until the next
//!   photo's metadata, so the panel goes from one photo's values to the next's with no
//!   frame of defaults between; the next photo's replace them in one apply. For
//!   [`HELD_PLAIN`] from a switch away from a live photo, the values shown, the photo
//!   left's or the next one's before it is live, are drawn as a live photo's, taking no
//!   input ([`Mirror::inert`]); after it, disabled as a photo opening is. An open that
//!   fails, or whose values have not come [`HELD_FOR`] after the switch, ends in no photo.
//! - **Stale events:** while a photo opens, what an earlier open left on its way is dropped
//!   ([`PhotoState::stale`]), and so is what a photo closed left ([`Mirror::closing`]); a library event naming a command other than the latest open or
//!   close is dropped by the folder ([`folder::FolderState::apply`]).
//! - **Facts by their `through`:** the selection, the view, the rating, the Metadata fields,
//!   the history and the Export tool's preview are each the latest the session told, one
//!   told through an earlier command dropped ([`latest`]).
//! - **A refused command** ([`SessionError::Refused`]) names its number: its pending change
//!   stops showing, a save it would have waited for is not waited for, and a job it would
//!   have started is not waited for by quitting. The values report that follows a refusal
//!   in the same batch says what the edit holds.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use apertrust_engine::jobs::Message;
use apertrust_engine::session::library::{SamplesFailure, Thumbnail};
use apertrust_engine::session::{
    ActionState, BatchEvent, Command, ControlState, ControlValue, CoordinateState, Event,
    ExportPreview, Frame, History, LibraryEvent, MetadataState, OpenPreview, Photo, PhotoModeKind,
    PhotoModeOn, PresetState, PreviewSource, Rating, RatingChange, RatingState, ReadoutState,
    Selection, SessionError, ToolState, Values, ViewState, WarningState,
};
use apertrust_engine::view::Moved;
use apertrust_engine::{edit, sidecar};
use apertrust_library::samples::Release;
use apertrust_plugin::ImageContext;
use apertrust_tools::ProcessingTool;
use apertrust_ui::components::SaveState;

use crate::folder::{self, FolderState};
use crate::jobs;
use crate::readouts::Readouts;
use crate::scopes::Scopes;
use crate::{photo_modes, pickers};

pub mod pending;
use pending::Pending;
mod export_preview;
mod latest;
mod selection;
use selection::{Ask, Selected};

/// What the app must do in reply to an event, that the mirror cannot: it touches egui, the
/// dialog host or the platform.
#[derive(Debug, PartialEq)]
pub enum Reaction {
    /// The jobs window is to show the jobs as the mirror holds them: open, if the event was
    /// a job the user started (decision 57). Never [`jobs::Show::Nothing`].
    Jobs(jobs::Show),
    /// The Export tool shows this preview, answering the command numbered `through`, when
    /// it is the newest the tool holds. An answer to a command before the tool was last
    /// shown, or for another photo ([`Mirror::previews_from`]), is dropped before it gets
    /// here.
    Preview {
        through: u64,
        preview: Box<ExportPreview>,
    },
    /// The session's summary of several photos for the Metadata tool, which keeps the
    /// answer to its latest request (decision 110).
    Summary {
        through: u64,
        summary: std::sync::Arc<apertrust_engine::session::facts::Summary>,
    },
    /// The names a lens list row asked for, answering the command numbered `command`
    /// (decision 171): the row keeps the answer to its latest request.
    TextChoices {
        command: u64,
        choices: Result<apertrust_plugin::TextChoices, apertrust_plugin::Unavailable>,
    },
    /// The folder at this path opened: it joins the recent folders.
    FolderOpened(PathBuf),
    /// One of Import's events, or a thumbnail of no folder's open, for the Import sheet,
    /// which keeps those of its own commands' numbers (`crate::import`).
    Import(Box<LibraryEvent>),
    /// The folder at this path could not be opened: its entry in the recent folders says so.
    FolderFailed { path: PathBuf, reason: String },
    /// A tool's pick measured these settings, as a measure mode's target: the app keeps them
    /// in its settings, as darktable writes its target sliders and darktablerc.
    Measured {
        tool: &'static str,
        settings: Vec<(&'static str, ControlValue)>,
    },
    /// The first live frame of the photo the open numbered `open` replaced its first
    /// picture, the mirror's of `generation`: the Viewer fades that picture out over
    /// the frame (decision 77). Only that swap: never an edit's frame, nor another photo's.
    Swapped { open: u64, generation: u64 },
    /// The session refused the view the command numbered `command` asked for, past Fit
    /// where it cannot render yet (`SessionError::Zoom`, decision 99): the zoom goes back to
    /// Fit, with nothing said over the photo, unless a later view overtook it.
    Unzoomed { command: u64 },
    /// A batch on several photos ended (decision 109): the notice over the photo says how,
    /// with its Undo while the batch stands.
    Batch(BatchEvent),
    /// The session's notice, a tool's fallback taken (decision 126), as Rotate and
    /// perspective's "Automatic cropping failed.": said over the photo once, for a status
    /// message's time, as darktable logs it.
    Notice(Message),
    /// The `LookUpSamples` numbered `open` looked the sample photos' release up (decision
    /// 129): Get Sample Photos… asks, naming its size, where it is the app's last.
    SamplesRelease { open: u64, release: Release },
    /// The `GetSamples` numbered `open` got the sample photos into this folder, or it or
    /// the `LookUpSamples` numbered `open` failed (decision 129): the folder opens, or an
    /// alert says why, where it is the app's last.
    Samples {
        open: u64,
        got: Result<PathBuf, SamplesFailure>,
    },
    /// The `DownloadUpdate` numbered `open` downloaded the package to this path, or failed,
    /// why in the downloader's words (decision 149): the app installs it, or says why not,
    /// where it is the app's last.
    UpdateDownload {
        open: u64,
        result: Result<PathBuf, String>,
    },
    /// The session told that the graphics device is lost, for this reason (decision 145):
    /// the app says so and ends, as it does where it finds the loss itself (`lost`).
    DeviceLost(String),
}

/// What the Tools panel's editing tabs draw (`docs/gui.md`, The Tools panel): the values
/// the mirror holds, and whether what the user does to them reaches the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// The open photo's values and its scopes; its controls send their commands, unless the
    /// photo is open for viewing only (`editable` false).
    Photo { editable: bool },
    /// A photo opening whose values have arrived but which is not yet live (decision 77):
    /// its values, every control drawn disabled with its tooltip saying why, but within
    /// [`HELD_PLAIN`] of a switch ([`Mirror::inert`]), and Scopes with no graph, as with no
    /// photo.
    Opening,
    /// Another photo opening whose values have not arrived, the photo left's values: drawn
    /// as they were, taking no input, within [`HELD_PLAIN`] of the switch
    /// ([`Mirror::inert`]), then as [`Shown::Opening`] draws a photo's, disabled with their
    /// tooltip naming the photo opening, so the panel never shows a frame of defaults
    /// between two photos ([`Mirror::opening`]).
    Held,
    /// No photo, or one opening with none shown before it: every tool at its definition's
    /// defaults and Scopes with no graph, drawn disabled, with no marks.
    Nothing,
}

/// How many refused commands the mirror keeps the numbers of.
pub const REFUSED_KEPT: usize = 32;

impl Shown {
    /// Whether the Tools panel's resets are drawn enabled.
    pub fn editable(self) -> bool {
        self == Shown::Photo { editable: true }
    }
}

/// A gesture of `done: false` changes under way ([`Mirror::gesture_continues`]).
struct Gesture {
    tool: &'static str,
    /// The control of `tool` its latest change was of.
    control: &'static str,
    /// The tool as it was shown before the gesture's first change.
    before: Box<ToolState>,
}

/// The session as the app last heard of it.
pub struct Mirror {
    /// The tools the session was started with, whose views show the pending values.
    tools: &'static [&'static dyn ProcessingTool],
    pub photo: PhotoState,
    /// The tools' controls and the unowned parameters as the engine last reported them,
    /// with the pending ones in their place (`docs/gui.md`, A frame); with no photo every
    /// tool untouched ([`untouched`]), and while another opens the photo left's, read-only
    /// from [`HELD_PLAIN`] on ([`Shown::Held`]).
    pub values: Values,
    /// What the Tools panel draws of `values`.
    shown: Shown,
    /// The tool a gesture of `done: false` changes is under way on, as it was shown before
    /// the first of them, which a slider popup's cancel puts back (decision 42).
    gesture: Option<Gesture>,
    /// The photo left, while [`Shown::Held`] shows its values, until the next photo's
    /// metadata ([`Mirror::held`]).
    held: Option<Box<Photo>>,
    /// When the photo left was first left, while its values or the next photo's before it
    /// is live are shown ([`Mirror::let_go`]).
    switched: Option<Instant>,
    /// How the values shown are drawn within [`HELD_PLAIN`] of a switch away from a live
    /// photo ([`Mirror::inert`]).
    plain: Option<Shown>,
    /// The tools that change the photo in `values`, in the tools' order, worked out as
    /// `values` changes, never per frame: what the dot on the Tools panel's ⋮ reads
    /// ([`Mirror::edited`]).
    edited: Vec<&'static str>,
    /// The values with no photo, made once.
    untouched: Values,
    /// What the widgets set that no report includes yet, with each command's number.
    pub pending: Vec<(u64, Pending)>,
    /// What failed since the last frame, shown in the Viewer until the next one.
    pub failure: Option<String>,
    /// What the session said of the photo's history that lasts until another photo is asked
    /// for, which no frame clears: another program's change to its file that kept no move
    /// of the session's (`SessionError::MoveNotKept`), set by the app's drain in its own words.
    pub notice: Option<String>,
    /// The latest frame, which the viewport draws. While a geometry drag is under way it
    /// carries where the drag's newest step places it ([`Frame::moved`], decision 181),
    /// which a placement of the session's names it for ([`Event::Moved`]).
    pub frame: Option<Frame>,
    /// Where the newest step of the drag placed the frame the latest one replaced, as the
    /// session last gave it: what a blend needs of the frame fading out, which the window
    /// may not have drawn at that placement before the latest frame came.
    pub replaced: Option<Moved>,
    /// What the Viewer shows of the photo until its first live frame (decision 77):
    /// the largest thumbnail the folder held for it as it was asked for, then the
    /// session's picture where it is larger or rendered.
    pub picture: Option<Picture>,
    /// Raised whenever `picture` changes, so a texture made of it knows it is current.
    picture_generation: u64,
    /// Whether the photo is live: its values take changes, and its frames come.
    live: bool,
    /// Whether the photo was closed, with none asked for since: what the session still
    /// sends of it is dropped ([`Mirror::closing`]).
    closed: bool,
    /// When the photo open was asked for, from which Rendering… waits.
    asked_at: Option<Instant>,
    /// The latest scopes reading, and what the session was asked to count.
    pub scopes: Scopes,
    /// The readouts' latest readings, and what the session was asked to count (decision
    /// 19).
    pub readouts: Readouts,
    /// Whether the photo's edit is on disk as it is now, as the Toolbar says.
    pub saving: Saving,
    /// The open photo's history as the session last reported it, the latest by its
    /// `through` (decision 78): what Undo and Redo would do, which Edit's items name; none
    /// with no photo, and the photo left's while another opens until that one's metadata
    /// ([`Shown::Held`]), which takes no edit.
    pub history: Option<History>,
    /// The photo mode on, of any kind, as the session last told it with what the app asked
    /// since (decision 124): what the well and the photo modes' buttons show. A picker on
    /// goes with the photo it is on; an Adjust photo mode stays across photos.
    pub photo_modes: photo_modes::Mirror,
    /// The active colour picker, as the session last reported it with what the app asked
    /// since (decision 79); none with no photo, and while one opens.
    pub pickers: pickers::Mirror,
    /// What the tools' picks showed on the photo, for their warnings; none with no photo.
    pub picked: pickers::Picked,
    /// The jobs the session has reported, which the spinner and the jobs window show
    /// (decision 57).
    pub jobs: jobs::Mirror,
    /// The open folder and its photos.
    pub folder: FolderState,
    /// The selection and the active photo, the session's (decision 37), as it last told
    /// them, the latest by its `through`: empty before it tells any.
    pub selection: Selection,
    /// The selection shown: `selection`'s photos with the commands sent since and a slide
    /// under way laid over them, and a Previous Selection under way.
    selected: Selected,
    /// The session's view and its placement (decision 99), shared by every client of the
    /// session, as it last told them, the latest by its `through`: none before it tells any.
    /// Not a photo's: another photo keeps it.
    pub view: Option<ViewState>,
    /// The open photo's rating (decision 110), as the session last told it, the latest by
    /// its `through`; none before it tells one.
    pub rating: Option<RatingState>,
    /// The rating changes sent on the open photo that no report includes yet, each with its
    /// number and photo, in the order sent: laid over `rating`, so a toggle pressed again
    /// before the first is told goes back ([`Mirror::rateable`]).
    rates: Vec<(u64, PathBuf, RatingChange)>,
    /// The open photo's Metadata fields, its copy's name and place (decision 110), as the
    /// session last told them, the latest by its `through`; none before it tells them.
    pub metadata: Option<MetadataState>,
    /// How many batches on several photos have ended, which the Metadata tool asks again
    /// after, their edits and ratings changing no selection.
    pub batches_ended: u64,
    /// The number of the latest command whose batch on several photos has ended: batches
    /// end in the order sent (decision 109).
    pub batch_ended_through: u64,
    /// The numbers of the latest commands the session refused, the latest
    /// [`REFUSED_KEPT`], which a value shown for one of them stops showing at.
    pub refused: std::collections::VecDeque<u64>,
    /// The orientation the session last reported for the photo, its frames', whatever change
    /// of Orientation is still pending, which `values` shows at once: what the zoom's
    /// retained centre turns with (`docs/gui.md`, The zoom's centre).
    pub orientation: crate::zoom::Orientation,
    /// The disk cache's latest sizes and the Clears under way, Settings › Storage's.
    pub cache: crate::storage::Mirror,
    /// The cards in, as the session's watch tells them: Import…'s mark (decision 85).
    pub cards: crate::import::cards::Cards,
    /// The number of the first preview the Export tool asked for as it was shown, then of
    /// the newest answer shown: an answer to an earlier command is from an earlier showing
    /// or another photo, or is outdated, and shows nothing.
    export_floor: u64,
    /// How many times what the Export tool's preview of the open photo's size depends on
    /// changed: its history, in its steps or where it ends, and its becoming live, when its
    /// output size is first known.
    edit_changes: u64,
}

impl Mirror {
    /// The image context `tool`'s code is handed in the app: the photo's, with the stage
    /// the session reports for a tool that reads one
    /// ([`apertrust_engine::session::ToolState::stage`]). It leaves out what White Balance
    /// applies, which the session puts in the context it hands the tools (decision 27):
    /// no app path calls Colour Calibration's follow, readout or pick through it.
    pub fn tool_image(&self, tool: &str) -> ImageContext {
        let stage = (self.values.tools.iter())
            .find(|state| state.tool == tool)
            .and_then(|state| state.stage);
        ImageContext {
            stage,
            ..self.photo.image()
        }
    }

    /// The tools the session was started with.
    pub fn tools(&self) -> &'static [&'static dyn ProcessingTool] {
        self.tools
    }

    /// The mirror before any event: no photo, every tool untouched, the jobs as given.
    pub fn new(tools: &'static [&'static dyn ProcessingTool], jobs: jobs::Mirror) -> Mirror {
        let untouched = untouched(tools);
        Mirror {
            tools,
            photo: PhotoState::None,
            values: untouched.clone(),
            shown: Shown::Nothing,
            gesture: None,
            held: None,
            switched: None,
            plain: None,
            edited: Vec::new(),
            untouched,
            pending: Vec::new(),
            failure: None,
            notice: None,
            frame: None,
            replaced: None,
            picture: None,
            picture_generation: 0,
            live: false,
            closed: false,
            asked_at: None,
            scopes: Scopes::default(),
            readouts: Readouts::default(),
            saving: Saving::default(),
            history: None,
            photo_modes: photo_modes::Mirror::default(),
            pickers: pickers::Mirror::default(),
            picked: pickers::Picked::default(),
            jobs,
            folder: FolderState::default(),
            selection: Selection::default(),
            selected: Selected::default(),
            view: None,
            rating: None,
            rates: Vec::new(),
            metadata: None,
            batches_ended: 0,
            batch_ended_through: 0,
            refused: std::collections::VecDeque::new(),
            orientation: crate::zoom::Orientation::default(),
            cache: crate::storage::Mirror::default(),
            cards: crate::import::cards::Cards::default(),
            export_floor: 0,
            edit_changes: 0,
        }
    }

    /// What the Tools panel's editing tabs draw.
    pub fn shown(&self) -> Shown {
        self.shown
    }

    /// The tools that change the photo, in the tools' order, with the changes pending shown
    /// (decision 96's rule): a switched tool while it is on (`ToolState::enabled`), whatever
    /// values it keeps while off (decision 115), any other while a control is off the
    /// photo's default (`ToolState::edited`), and one on by default while it is off too.
    /// None with no photo.
    pub fn edited(&self) -> &[&'static str] {
        &self.edited
    }

    /// Works out [`Mirror::edited`] again, after `values` changed.
    fn values_changed(&mut self) {
        let tools = self.tools;
        let changes = |t: &&ToolState| {
            let definition = tools.iter().map(|tool| tool.definition());
            match definition.into_iter().find(|d| d.tool.id == t.tool) {
                Some(definition) if definition.switched => t.enabled,
                Some(definition) if definition.on_by_default() => t.edited || t.off,
                _ => t.edited,
            }
        };
        self.edited = self
            .values
            .tools
            .iter()
            .filter(changes)
            .map(|t| t.tool)
            .collect();
    }

    /// Whether a change of the edit the Tools panel's controls make is to be sent: only the
    /// open photo's, once its values have arrived, never while it is open for viewing
    /// only, and not while a Previous Selection sent may have made another photo active.
    pub fn takes_edits(&self) -> bool {
        // Not while Previous Selection may have made another photo active.
        self.shown == Shown::Photo { editable: true } && self.selected.previous.is_none()
    }

    /// Whether a style can be applied to the photos selected now (decision 109): the photo
    /// is live, open for viewing only or not, which the batch skips and names, and no
    /// Previous Selection is under way.
    pub fn takes_batches(&self) -> bool {
        matches!(self.shown, Shown::Photo { .. }) && self.selected.previous.is_none()
    }

    /// The open photo's rating where the rating's actions can run on it (decision 110):
    /// open, the session having told it, and not for viewing only unless several photos are
    /// selected, when it decides which way a toggle goes and the batch skips and names it;
    /// none else, and the rating's actions rest unless no photo is open and the folder's
    /// photos are selected (`selection::rateable`). They rest too while a selection command
    /// is not yet told, Previous Selection among them, which may have made another photo
    /// active, so a rating never reaches a photo it was not worked out for. The rating told
    /// with the changes sent since laid over it, as the session will have it once they land.
    pub fn rateable(&self) -> Option<Rating> {
        if self.selected.previous.is_some() || self.selection_pending() {
            return None;
        }
        let PhotoState::Open(photo) = &self.photo else {
            return None;
        };
        let state = self.rating.as_ref()?;
        let takes = photo.view_only.is_none() || self.selected_count() > 1;
        let told = (takes && state.photo == photo.path).then_some(state.rating)?;
        let sent = self
            .rates
            .iter()
            .filter(|(_, rated, _)| *rated == state.photo);
        Some(sent.fold(told, |rating, (_, _, change)| {
            crate::rating::applied(*change, rating)
        }))
    }

    /// The app sent `command` as `number`: a rating change that reaches the open photo,
    /// alone or among the photos it names, and not open for viewing only, which a batch
    /// skips, is laid over its rating until a report includes it ([`Mirror::rateable`]): the
    /// photo's `Rating` or `History` through it, its refusal, or the end of a batch through
    /// it. One that
    /// changed nothing, another client's change landing first, is told by none, but leaves
    /// the rating as told until a later report lets it go.
    pub fn rating_sent(&mut self, command: &Command, number: u64) {
        let Command::Rate { photos, change } = command else {
            return;
        };
        let PhotoState::Open(photo) = &self.photo else {
            return;
        };
        if photo.view_only.is_none() && (photos.is_empty() || photos.contains(&photo.path)) {
            self.rates.push((number, photo.path.clone(), *change));
        }
    }

    /// Whether Reset would change the photo: its edit holds anything, or the history's end
    /// lies before a default step, leaving a tool every photo runs not applied, which
    /// Reset applies as a step (decision 78). Its edit's `edited` alone stays what the
    /// folder marks as edited.
    pub fn resettable(&self) -> bool {
        let unapplied = |state: &ToolState| {
            !state.enabled
                && (self.tools.iter()).any(|tool| {
                    tool.definition().tool.id == state.tool && !tool.definition().switched
                })
        };
        self.values.edited || self.values.tools.iter().any(unapplied)
    }

    /// The raw at `path` is asked for by the open numbered `open`, `now`: the Tools panel
    /// keeps the photo left's values, read-only, until the new one's arrive, but nothing of
    /// it reaches the new one ([`Mirror::hold`]), and the Viewer shows at once the largest
    /// thumbnail the folder holds of it, if any (decision 77).
    pub fn opening(&mut self, path: PathBuf, open: u64, now: Instant) {
        // The session selects a photo opened from outside the selection alone.
        self.ask(open, Ask::Open(path.clone()));
        // Asked for, it wins over the photo a Previous Selection sent before would show.
        self.selected.previous = None;
        self.show_opening(path, open, now);
    }

    /// The raw at `path` shown opening for the open numbered `open`, `now`, as
    /// [`Mirror::opening`] shows it.
    fn show_opening(&mut self, path: PathBuf, open: u64, now: Instant) {
        let thumbnail = self.folder.largest_thumbnail(&path).cloned();
        let left = std::mem::replace(&mut self.photo, PhotoState::Opening { path, open });
        self.closed = false;
        self.folder.locate(self.photo.path());
        self.saving.leaving();
        self.frame = None;
        self.failure = None;
        self.notice = None;
        self.hold(left, now);
        self.live = false;
        self.asked_at = Some(now);
        self.set_picture(thumbnail.map(|image| Picture {
            image,
            rendered: false,
        }));
    }

    /// Another photo is asked for at `now`, `left` the photo until then: where its values
    /// were shown, they stay until the next photo's arrive, and its history until the next
    /// photo's metadata ([`Shown::Held`]); a live photo's drawn as they were for
    /// [`HELD_PLAIN`] ([`Mirror::inert`]), the time counted from the first switch while
    /// that lasts; held already, the values first left stay, the facts the latest photo's
    /// whose metadata came. What would reach the next
    /// photo goes at once: the changes pending, the picker, the picks and the scopes
    /// reading. With no photo's values shown, no photo.
    fn hold(&mut self, left: PhotoState, now: Instant) {
        match (left, self.shown) {
            (PhotoState::Open(photo), was @ (Shown::Photo { .. } | Shown::Opening)) => {
                self.held = Some(photo);
                // A photo not yet live, past the plain time, was drawn disabled already: so
                // it stays.
                if self.plain.is_none() {
                    self.switched = Some(now);
                    self.plain = matches!(was, Shown::Photo { .. }).then_some(was);
                }
                self.shown = Shown::Held;
            }
            // The next photo's metadata came, its values not yet: its facts are held now,
            // the values first left and the time of the first switch staying.
            (PhotoState::Open(photo), Shown::Held) => self.held = Some(photo),
            (_, Shown::Held) => {}
            _ => return self.no_photo(),
        }
        self.pending.clear();
        self.gesture = None;
        self.photo_modes.left_photo();
        self.pickers.forget();
        self.picked.forget();
        self.scopes.forget();
        self.readouts.forget();
    }

    /// The photo left, whose values and history the Tools panel holds while another opens
    /// ([`Shown::Held`]), until that one's metadata: what the Metadata and Info tools still
    /// describe meanwhile.
    pub fn held(&self) -> Option<&Photo> {
        self.held.as_deref()
    }

    /// How the Tools panel draws the values shown within [`HELD_PLAIN`] of a switch away
    /// from a live photo, the photo left's or the next photo's before it is live: as a live
    /// photo's, this look, taking no input; `None` otherwise, when they draw as
    /// [`Mirror::shown`] says.
    pub fn inert(&self) -> Option<Shown> {
        self.plain
    }

    /// The values shown since a switch, at `now`: from [`HELD_PLAIN`] on drawn disabled,
    /// and the photo left's, from [`HELD_FOR`] on, given way to no photo, both counted from
    /// the first switch while they lasted; until then, how long until the next of those,
    /// for a repaint then.
    pub fn let_go(&mut self, now: Instant) -> Option<Duration> {
        let since = self.switched?;
        if self.plain.is_some() && now >= since + HELD_PLAIN {
            self.plain = None;
            read_only(&mut self.values);
        }
        let held = self.shown == Shown::Held;
        if held && now >= since + HELD_FOR {
            self.no_photo();
            return None;
        }
        if self.plain.is_some() {
            Some(since + HELD_PLAIN - now)
        } else {
            held.then(|| since + HELD_FOR - now)
        }
    }

    /// The photo is closed, File › Close's `Command::Close` sent: none is open from now on,
    /// the Tools panel shows no photo, and what the session still sends of it is dropped,
    /// but the write of its edit, which `saving` waits for as for a photo left.
    pub fn closing(&mut self) {
        // Closed, no photo a Previous Selection sent before would show comes.
        self.selected.previous = None;
        self.show_closed();
    }

    /// Select None is sent with no photo shown: no photo a Previous Selection sent before
    /// it would show comes, as [`Mirror::closing`] says where one is shown.
    pub fn clearing(&mut self) {
        self.selected.previous = None;
    }

    /// No photo shown, as [`Mirror::closing`] leaves it.
    fn show_closed(&mut self) {
        self.photo = PhotoState::None;
        self.closed = true;
        self.folder.locate(None);
        self.saving.leaving();
        self.frame = None;
        self.failure = None;
        self.notice = None;
        self.no_photo();
        self.live = false;
        self.asked_at = None;
        self.set_picture(None);
    }

    /// Whether the photo is live, its controls taking changes and its frames coming.
    pub fn live(&self) -> bool {
        self.live
    }

    /// The photo's file name while it opens and is not yet live, for the disabled controls'
    /// tooltip ("Opening IMG_2041…"); `None` otherwise.
    pub fn opening_name(&self) -> Option<String> {
        let path = match &self.photo {
            PhotoState::Opening { path, .. } => path,
            PhotoState::Open(photo) if !self.live => &photo.path,
            _ => return None,
        };
        Some(path.file_name()?.to_string_lossy().into_owned())
    }

    /// From when the viewer bar says Rendering…, while the photo is not live:
    /// [`RENDERING_AFTER`] after it was asked for (decision 77). `None` once it is live, or
    /// with none asked for.
    pub fn rendering_from(&self) -> Option<Instant> {
        let opening = matches!(self.photo, PhotoState::Opening { .. })
            || matches!(self.photo, PhotoState::Open(_)) && !self.live;
        self.asked_at
            .filter(|_| opening)
            .map(|at| at + RENDERING_AFTER)
    }

    /// The photo's output image at full resolution as the Viewer draws it: the step a
    /// geometry drag's placement of the frame shown is for (decision 181), else the values'.
    /// A step's extent follows the crop, so the photo area follows the moved frame as the
    /// exact frames will.
    pub fn drawn_extent(&self) -> [u32; 2] {
        self.placed()
            .map_or(self.values.extent, |moved| moved.extent)
    }

    /// Where a geometry drag's newest step places the frame shown (decision 181); `None`
    /// where no placement moves it.
    pub fn placed(&self) -> Option<&Moved> {
        (self.frame.as_ref()).and_then(|frame| frame.moved.as_ref())
    }

    /// Whether the viewer bar says Rendering… at `now`: the photo still not live
    /// [`RENDERING_AFTER`] after it was asked for, so a fast open shows nothing.
    pub fn rendering(&self, now: Instant) -> bool {
        self.rendering_from().is_some_and(|from| now >= from)
    }

    /// The picture and its generation, which a texture made of it remembers.
    pub fn picture(&self) -> Option<(&Picture, u64)> {
        (self.picture.as_ref()).map(|picture| (picture, self.picture_generation))
    }

    fn set_picture(&mut self, picture: Option<Picture>) {
        self.picture = picture;
        self.picture_generation += 1;
    }

    /// The session's picture of the photo opening (decision 77): taken only for the
    /// latest open, before it is live, and only where it is rendered or larger than the
    /// picture shown.
    fn preview(&mut self, preview: OpenPreview) {
        if self.photo.open() != Some(preview.open) || self.live {
            return;
        }
        let Some(image) = preview.picture else {
            return;
        };
        let rendered = preview.source == PreviewSource::Rendered;
        let area = |image: &Thumbnail| u64::from(image.width) * u64::from(image.height);
        let larger = (self.picture.as_ref()).is_none_or(|shown| area(&image) > area(&shown.image));
        if rendered || larger {
            self.set_picture(Some(Picture { image, rendered }));
        }
    }

    /// No photo is open: every tool untouched, no history, no picker and no scopes
    /// reading, and no photo left held.
    fn no_photo(&mut self) {
        self.shown = Shown::Nothing;
        self.held = None;
        self.switched = None;
        self.plain = None;
        self.values = self.untouched.clone();
        self.values_changed();
        self.pending.clear();
        self.gesture = None;
        self.history = None;
        self.photo_modes.left_photo();
        self.pickers.forget();
        self.picked.forget();
        self.scopes.forget();
        self.readouts.forget();
    }

    /// A change of `done: false` on `tool`'s `control` is about to be sent: the tool as shown
    /// is what a cancel of the gesture puts back, kept from its first change.
    pub fn gesture_continues(&mut self, tool: &'static str, control: &'static str) {
        if let Some(held) = self.gesture.as_mut().filter(|held| held.tool == tool) {
            held.control = control;
            return;
        }
        let state = self.values.tools.iter().find(|state| state.tool == tool);
        self.gesture = state.map(|state| Gesture {
            tool,
            control,
            before: Box::new(state.clone()),
        });
    }

    /// The tool and control a gesture of `done: false` changes is under way on, from its
    /// first change to the one that ends it: what a slider's drag, by the pointer, by touch
    /// or in its popup, is changing.
    pub fn gesture_on(&self) -> Option<(&'static str, &'static str)> {
        let held = self.gesture.as_ref()?;
        Some((held.tool, held.control))
    }

    /// Any other change of the edit: no gesture is under way.
    pub fn gesture_ends(&mut self) {
        self.gesture = None;
    }

    /// The gesture under way on `tool` is cancelled: the tool as it was shown before it, if
    /// one is under way.
    pub fn gesture_cancelled(&mut self, tool: &'static str) -> Option<Box<ToolState>> {
        let held = self.gesture.take()?;
        (held.tool == tool).then_some(held.before)
    }

    /// Shows `pending`, sent as command `number`, until a report includes it. Only this
    /// change is shown over the values as they are, which hold every earlier one: shown
    /// again, a coordinate's change would start from coordinates later changes have moved.
    pub fn pend(&mut self, number: u64, pending: Pending) {
        let image = self.photo.image();
        show(&mut self.values, &pending, self.tools, &image);
        self.values_changed();
        self.pending.push((number, pending));
    }

    /// Takes in one event, but for one an earlier open left on its way while another opens
    /// ([`PhotoState::stale`]), and returns what the app owes in reply.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per event, each fact handed to its part where it has one"
    )]
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each event classified by name (decision 119)"
    )]
    pub fn apply(&mut self, event: Event) -> Vec<Reaction> {
        let mut reactions = Vec::new();
        // An open that failed selected nothing, stale or not: its own ask stops showing.
        if let Event::Failed(SessionError::Open { open, .. }) = &event {
            self.open_failed(*open);
        }
        if self.photo.stale(&event) || self.closed && of_a_photo(&event) {
            return reactions;
        }
        // Where the photo open is in the folder changes only with the photo or the listing.
        let moves = matches!(
            event,
            Event::Opened(_) | Event::Library(_) | Event::Failed(SessionError::Open { .. })
        );
        // Settings › Storage's part takes the sizes in, and its Clears' jobs and refusals,
        // which the jobs' mirror sees too.
        self.cache.apply(&event);
        // The folder takes its own events in, and the reading's job, which the jobs' mirror
        // sees too; what the app owes for them comes back from it.
        match self.folder.apply(&event) {
            Some(folder::Outcome::Opened(path)) => reactions.push(Reaction::FolderOpened(path)),
            Some(folder::Outcome::Failed { path, reason }) => {
                reactions.push(Reaction::FolderFailed { path, reason });
            }
            None => {}
        }
        match event {
            // The opening photo's picture (decision 77), for its latest open alone.
            Event::OpenPreview(preview) => self.preview(preview),
            Event::Opened(photo) => {
                // The photo left and its history go with the next one's metadata, its
                // values staying until the next one's, which may come in a later drain, so
                // no frame draws the defaults between; their extent, which places the
                // photo, is not the next photo's.
                if self.shown == Shown::Held {
                    self.held = None;
                    self.history = None;
                    self.values.extent = [0, 0];
                }
                self.saving.opened(&photo.path, photo.view_only.is_some());
                self.photo = PhotoState::Open(Box::new(photo));
            }
            Event::Saved { path, through } => self.saving.saved(&path, through),
            // A style on several photos (decision 109): each photo changed marked edited in
            // the Browser as its change lands, its thumbnail keeping its picture until it is
            // rendered again; the batch's end said by the notice over the photo.
            Event::Batch(BatchEvent::Changed { photo, edit, .. }) => {
                let edited = matches!(edit, apertrust_engine::session::library::EditState::Edited);
                self.folder.edited(&photo, edited, true);
            }
            Event::Batch(ended @ BatchEvent::Ended { command, .. }) => {
                self.batches_ended += 1;
                self.batch_ended_through = self.batch_ended_through.max(command);
                // Every command up to it has had its turn, its rating told or changed
                // nothing.
                let through = self.batch_ended_through;
                self.rates.retain(|(number, _, _)| *number > through);
                reactions.push(Reaction::Batch(ended))
            }
            // The open photo's values, which replace the untouched ones in one apply; a
            // session with no photo open sends none. Until the photo is live they show
            // read-only (decision 77).
            Event::Values(values) => {
                if let PhotoState::Open(photo) = &self.photo {
                    // The photo's cell and the Edited sort follow its edit at once.
                    let editable = photo.view_only.is_none();
                    self.folder.edited(&photo.path, values.edited, editable);
                    let live = values.live;
                    self.saving.reported(&values);
                    let image = self.photo.image();
                    self.readouts.valued(&values);
                    self.orientation = crate::zoom::shown(&values, &image);
                    self.values = reported(values, &mut self.pending, self.tools, &image);
                    self.edit_changes += u64::from(live && !self.live);
                    self.live = live;
                    self.shown = if live {
                        self.switched = None;
                        self.plain = None;
                        Shown::Photo { editable }
                    } else {
                        // Within the plain time of a switch, drawn as live ([`Mirror::inert`]).
                        match &mut self.plain {
                            Some(look) => *look = Shown::Photo { editable },
                            None => read_only(&mut self.values),
                        }
                        Shown::Opening
                    };
                    self.values_changed();
                }
            }
            // The first live frame takes the picture's place in one swap.
            Event::Frame(frame) => {
                self.replaced = self.frame.take().and_then(|before| before.moved);
                self.frame = Some(frame);
                self.failure = None;
                if self.live
                    && self.picture.take().is_some()
                    && let Some(open) = self.photo.open()
                {
                    let generation = self.picture_generation;
                    reactions.push(Reaction::Swapped { open, generation });
                }
            }
            // A geometry drag's placement of the last frame (decision 181): kept beside the
            // frame it names, and ignored where that is not the frame shown.
            Event::Moved(moved) => {
                if let Some(frame) = self.frame.as_mut().filter(|f| f.through == moved.frame) {
                    frame.moved = Some(moved);
                }
            }
            Event::Scopes(reading) => self.scopes.receive(&reading),
            Event::Readout(reading) => self.readouts.receive(reading),
            // The active picker's reading, or `None` as it turns off.
            Event::Picker { through, reading } => {
                if let Some((tool, settings)) = self.picked.apply(reading.as_ref()) {
                    reactions.push(Reaction::Measured { tool, settings });
                }
                self.pickers.apply(through, reading);
            }
            // The Export tool shows the preview, the newest it holds.
            Event::ExportPreview { through, preview } => {
                reactions.extend(self.export_preview(through, preview));
            }
            // The photo mode on, of any kind, which the well and the buttons follow.
            Event::PhotoMode { through, on } => self.photo_modes.apply(through, on),
            // The jobs' events are the spinner's and the jobs window's (decisions 57 and 72).
            event @ Event::Job { .. } => {
                let show = self.jobs.apply(&event);
                jobs_reaction(show, &mut reactions);
            }
            // The export's own record is for scripts and the CLI: no row is drawn from it.
            Event::Export { .. } => {}
            // The Metadata tool keeps the answer to its latest request.
            Event::Summary { through, summary } => {
                reactions.push(Reaction::Summary { through, summary });
            }
            // Update and Restart's download (decision 149).
            Event::UpdateDownload { open, result } => {
                reactions.push(Reaction::UpdateDownload { open, result });
            }
            // A text control's names, which a lens list row asked for as its list opened
            // (decision 171).
            Event::TextChoices {
                command, choices, ..
            } => reactions.push(Reaction::TextChoices { command, choices }),
            // The sample photos' answers, Get Sample Photos…'s (decision 129).
            Event::Library(LibraryEvent::SamplesRelease { open, release }) => {
                reactions.push(Reaction::SamplesRelease { open, release });
            }
            Event::Library(LibraryEvent::SamplesGot { open, folder }) => {
                reactions.push(Reaction::Samples {
                    open,
                    got: Ok(folder),
                });
            }
            Event::Library(LibraryEvent::SamplesFailed { open, failure }) => {
                reactions.push(Reaction::Samples {
                    open,
                    got: Err(failure),
                });
            }
            // The folder took its own in above; Import's go to its sheet, with a thumbnail of
            // another number than the folder's latest, which may be its source's; the cards
            // coming in are Import…'s mark.
            Event::Library(event) => {
                let import = match &event {
                    LibraryEvent::CardIn { .. } | LibraryEvent::CardOut { .. } => {
                        self.cards.apply(&event);
                        false
                    }
                    LibraryEvent::Thumbnail { open, .. } => *open != self.folder.latest(),
                    LibraryEvent::SourceListed { .. }
                    | LibraryEvent::SourceTaken { .. }
                    | LibraryEvent::SourceFailed { .. }
                    | LibraryEvent::SourceChecked { .. }
                    | LibraryEvent::ImportPreview { .. }
                    | LibraryEvent::Volumes { .. }
                    | LibraryEvent::SubfoldersOf { .. }
                    | LibraryEvent::Imported { .. } => true,
                    // The folder's, and the sample photos', taken in above.
                    LibraryEvent::Opened { .. }
                    | LibraryEvent::Subfolders { .. }
                    | LibraryEvent::Listed { .. }
                    | LibraryEvent::Failed { .. }
                    | LibraryEvent::Taken { .. }
                    | LibraryEvent::Closed { .. }
                    | LibraryEvent::PhotoThumbnail { .. }
                    | LibraryEvent::PhotoRating { .. }
                    | LibraryEvent::Walked { .. }
                    | LibraryEvent::SamplesRelease { .. }
                    | LibraryEvent::SamplesGot { .. }
                    | LibraryEvent::SamplesFailed { .. } => false,
                };
                if import {
                    reactions.push(Reaction::Import(Box::new(event)));
                }
            }
            // Taken in above, for Settings › Storage.
            Event::Cache(_) => {}
            Event::Selection(selection) => self.told_selection(selection),
            // The session's view, the latest by its `through`.
            Event::View(state) => {
                if latest::takes(self.view.as_ref().map(|v| v.through), state.through) {
                    self.view = Some(state);
                }
            }
            // The open photo's rating, the latest by its `through`, or another photo's; a cell's
            // follows `Rated` in the folder.
            Event::Rating(state) => {
                // What it includes is told; another photo's sent are let go.
                (self.rates)
                    .retain(|(number, photo, _)| *number > state.through && *photo == state.photo);
                // Another photo's replaces it, whatever its `through`.
                let kept = self.rating.as_ref().filter(|k| k.photo == state.photo);
                if latest::takes(kept.map(|k| k.through), state.through) {
                    self.rating = Some(state);
                }
            }
            Event::Rated { .. } => {}
            Event::Notice { message } => reactions.push(Reaction::Notice(message)),
            // The open photo's Metadata fields, as its rating is kept.
            Event::Metadata(state) => {
                // Another photo's replaces it, whatever its `through`, as the rating's.
                let kept = self.metadata.as_ref().filter(|k| k.photo == state.photo);
                if latest::takes(kept.map(|k| k.through), state.through) {
                    // The same photo's fields or copy changed, which the Export tool's
                    // preview names files by; the first of a photo is no change, as its
                    // history's is not.
                    let moved = kept.is_some_and(|kept| {
                        kept.fields != state.fields
                            || kept.copy != state.copy
                            || kept.preserved_file_name != state.preserved_file_name
                    });
                    self.edit_changes += u64::from(moved);
                    self.metadata = Some(state);
                }
            }
            // The open photo's history, the latest by its `through`, which Undo and Redo
            // name.
            Event::History(history) => {
                let open = matches!(self.photo, PhotoState::Open(_));
                // A rating that changed anything recorded a step, so its turn tells the
                // history through it, even where an Undo in the same turn left no `Rating`.
                if open {
                    (self.rates).retain(|(number, _, _)| *number > history.through);
                }
                let kept = self.history.as_ref().map(|h| h.through);
                if open && latest::takes(kept, history.through) {
                    // The same photo's steps or end moved; the first history of a photo is
                    // no change, the photo being a new one for the preview.
                    let moved = self
                        .history
                        .as_ref()
                        .is_some_and(|h| h.steps != history.steps || h.end != history.end);
                    self.edit_changes += u64::from(moved);
                    self.history = Some(history);
                }
            }
            // The session logs a failed save, a tool left out and the scopes turned off as
            // they happen; the rest only reach the app.
            Event::Failed(SessionError::Save {
                path,
                through,
                source,
            }) => {
                self.saving
                    .write_failed(&path, through, &source.to_string());
            }
            // `NotSaved` and `MoveNotKept` do not come here: the app's drain
            // ([`App::drain`]) takes them first, to say them in its own words, through
            // [`Mirror::not_saved`] and `notice`.
            Event::Failed(error) => self.failed(error, &mut reactions),
        }
        if moves {
            self.folder.locate(self.photo.path());
        }
        reactions
    }

    /// The session could not write the edit to `path`, as `why` says, after the first
    /// `through` commands: another program changed the file, and it cannot be written over
    /// (`SessionError::NotSaved`). Told as a failed write is, the open photo's or, as it
    /// closes, the photo left's: Quit asks rather than waits, and no frame clears it.
    pub fn not_saved(&mut self, path: &Path, through: u64, why: &str) {
        self.saving.write_failed(path, through, why);
    }

    fn failed(&mut self, error: SessionError, reactions: &mut Vec<Reaction>) {
        if let SessionError::Refused { command, error } = &error {
            // It changed nothing: what was shown for it, and a save awaited for it, stop.
            let command = *command;
            if self.refused.len() == REFUSED_KEPT {
                self.refused.pop_front();
            }
            self.refused.push_back(command);
            self.pending.retain(|(number, _)| *number != command);
            self.rates.retain(|(number, _, _)| *number != command);
            self.photo_modes.refused(command);
            self.pickers.refused(command);
            let lost = matches!(**error, SessionError::DeviceLost(_));
            self.saving.refused(command, lost);
            self.jobs.refused(command);
            self.readouts.refused(command);
            // A selection command refused changed nothing: the rest laid over without it.
            if (self.selected.asked.iter()).any(|asked| asked.number == command) {
                self.selected.asked.retain(|asked| asked.number != command);
                self.lay_over();
            }
            if self.selected.previous == Some(command) {
                self.selected.previous = None;
            }
        }
        // The app sends no change on the edit before the photo is live, its controls drawn
        // disabled, so it never causes this; should one come, nothing is said of it.
        if let SessionError::Refused { error: refused, .. } = &error
            && matches!(**refused, SessionError::NotLive)
        {
            return;
        }
        // A zoom the session cannot render yet keeps its frame at Fit, and the Viewer goes
        // back to Fit with it: logged under `control`, as a refused step is.
        if let SessionError::Refused {
            command,
            error: refused,
        } = &error
            && let SessionError::Zoom(why) = &**refused
        {
            tracing::debug!(target: "control", "zoom refused, back to Fit: {why}");
            reactions.push(Reaction::Unzoomed { command: *command });
            return;
        }
        if !matches!(
            error,
            SessionError::Tool { .. } | SessionError::Scopes(_) | SessionError::Readouts(_)
        ) {
            tracing::error!(target: "pipe", "{error}");
        }
        // The scopes are off for the session: their last reading stops showing.
        if matches!(error, SessionError::Scopes(_)) {
            self.scopes.forget();
        }
        // So are the readouts: their last readings stop showing.
        if matches!(error, SessionError::Readouts(_)) {
            self.readouts.forget();
        }
        // The open under way failed, or the engine ended before it could finish, or, its
        // device lost, refused the open asked for after the loss was told; anything else is
        // no open's.
        let ends_open = matches!(
            error,
            SessionError::Open { .. }
                | SessionError::Panicked(_)
                | SessionError::Stopped
                | SessionError::DeviceLost(_)
        ) || matches!(
            &error,
            SessionError::Refused { error: refused, .. }
                if matches!(**refused, SessionError::DeviceLost(_))
        );
        if let SessionError::DeviceLost(reason) = &error {
            reactions.push(Reaction::DeviceLost(reason.clone()));
        }
        if matches!(
            error,
            SessionError::Panicked(_) | SessionError::Stopped | SessionError::DeviceLost(_)
        ) {
            self.saving.stopped();
            self.photo_modes = photo_modes::Mirror::default();
            self.pickers.forget();
        }
        // No job the engine ran will report again: they end as failed. A lost device leaves
        // the engine running: its jobs end, as failed where the GPU was theirs, by their
        // own events, and a batch's photos it hands to the writer are written.
        if matches!(error, SessionError::Panicked(_) | SessionError::Stopped) {
            let show = self.jobs.engine_stopped();
            jobs_reaction(show, reactions);
        }
        // A photo opening, its values come or not, until it is live.
        let opening = match &self.photo {
            PhotoState::Opening { path, open } => Some((path.clone(), *open)),
            PhotoState::Open(photo) if !self.live => Some((photo.path.clone(), photo.open)),
            _ => None,
        };
        match opening {
            Some((path, open)) if ends_open => {
                // An open that failed selected nothing; one the engine ended never reported.
                self.open_failed(open);
                let message = format!("{}: {error}", path.display());
                self.photo = PhotoState::Failed { path, message };
                // The session closed the photo left before it tried: none is open.
                self.no_photo();
                self.set_picture(None);
                self.saving.leaving();
            }
            // The scopes failing turns them off, never the frame (decision 19): nothing over
            // the photo.
            _ if matches!(error, SessionError::Scopes(_)) => {}
            _ => self.failure = Some(error.to_string()),
        }
    }
}

/// Every tool's controls at its definition's defaults, as the Tools panel draws them with
/// no photo open: none can change anything, none is marked, no preset row's option can be
/// applied, and a choice lists every option. A preset row reads the option the defaults
/// match, and lists what the tool lists for them, and a view's coordinates are the tool's
/// view of them, all on the no-photo image ([`PhotoState::image`]); a row whose tool
/// cannot say reads Custom, listing nothing, and a view
/// whose tool cannot is left out, as the session leaves it out; a readout is the tool's
/// for the defaults on that image, none where it cannot say. Whether each control's
/// row shows, and a value after its label, are the tool's on that image too (decision
/// 88), so Exposure's camera rows, which no photo gives anything to do, are hidden.
fn untouched(tools: &[&dyn ProcessingTool]) -> Values {
    let image = PhotoState::None.image();
    let states = tools.iter().map(|tool| {
        let definition = tool.definition();
        let defaults = definition.defaults();
        let (rows, _) = edit::photo_rows(*tool, &image);
        let controls: Vec<ControlState> = definition
            .controls
            .iter()
            .zip(rows)
            .map(|(control, row)| ControlState {
                control: control.id,
                value: control.default(),
                default: control.default(),
                mark: None,
                available: false,
                options: Vec::new(),
                range: edit::range(*tool, control.id, &defaults).map(|(range, _)| range),
                visible: row.visible,
                label_value: row.label_value,
            })
            .collect();
        let presets = definition
            .preset_rows
            .iter()
            .map(|row| {
                let (matching, listed, heading) = catch_unwind(AssertUnwindSafe(|| {
                    let listed = row.listed.then(|| tool.listed(row.id, &defaults, &image));
                    let matching = tool.matching(row.id, &defaults, &image);
                    let heading = (listed.as_ref())
                        .filter(|listed| !listed.is_empty())
                        .and_then(|_| tool.listed_heading(row.id, &image));
                    (matching, listed.unwrap_or_default(), heading)
                }))
                .unwrap_or_default();
                PresetState {
                    preset: row.id,
                    matching,
                    available: Vec::new(),
                    listed,
                    custom: None,
                    heading,
                    listed_unavailable: Vec::new(),
                }
            })
            .collect();
        let mut views = Vec::new();
        for view in definition.views {
            let viewed = catch_unwind(AssertUnwindSafe(|| tool.view(view.id, &defaults, &image)));
            let Ok(Some(coordinates)) = viewed else {
                continue;
            };
            if coordinates.len() != view.coordinates.len() {
                continue;
            }
            for (coordinate, value) in view.coordinates.iter().zip(coordinates) {
                views.push(CoordinateState {
                    view: view.id,
                    coordinate: coordinate.id,
                    value,
                    default: value,
                    mark: None,
                    available: false,
                });
            }
        }
        // Its readouts for the defaults, as the session will report them, so a row of
        // pickers shows its text and swatch while the photo opens.
        let readouts = (definition.value_readouts())
            .map(|readout| ReadoutState {
                id: readout.id,
                readout: catch_unwind(AssertUnwindSafe(|| {
                    tool.readout(readout.id, &defaults, &image, None)
                }))
                .unwrap_or_default(),
            })
            .collect();
        ToolState {
            tool: definition.tool.id,
            always_on: definition.always_on,
            off: definition.switched,
            enabled: !definition.switched,
            edited: false,
            hidden: false,
            view: None,
            controls,
            presets,
            views,
            computed: Vec::new(),
            readouts,
            // None runs while the photo opens, as no control is live.
            actions: (definition.action_ids().into_iter())
                .map(|(id, _)| ActionState {
                    id,
                    available: false,
                    on: None,
                })
                .collect(),
            // Its warnings for the defaults, as the session will report them.
            warnings: (definition.warnings().into_iter())
                .map(|id| WarningState {
                    id,
                    on: catch_unwind(AssertUnwindSafe(|| tool.warning(id, &defaults, &image)))
                        .unwrap_or_default(),
                })
                .collect(),
            // darktable's guess before its pipe runs, the photo's own quarter turn, for a
            // tool whose words follow it, as the session reports.
            turned: definition.follows_turn() && apertrust_engine::session::turned_by_exif(&image),
            stage: None,
            worked: Vec::new(),
            unavailable: Vec::new(),
            notes: Vec::new(),
        }
    });
    Values {
        tools: states.collect(),
        settings: Vec::new(),
        edited: false,
        through: 0,
        extent: [0, 0],
        live: false,
        styles: Vec::new(),
    }
}

/// Whether `event` is a photo's own, which only a photo open or opening sends: its
/// picture, its opening or its failure, its values, history, frames, scopes readings,
/// picker readings and a picker on ([`picker_on`]).
fn of_a_photo(event: &Event) -> bool {
    picker_on(event)
        || matches!(
            event,
            Event::Opened(_)
                | Event::OpenPreview(_)
                | Event::Values(_)
                | Event::History(_)
                | Event::Frame(_)
                | Event::Scopes(_)
                | Event::Readout(_)
                | Event::Picker { .. }
                | Event::Failed(SessionError::Open { .. })
        )
}

/// Whether `event` tells a picker on, which the photo it is on takes with it, as an Adjust
/// photo mode on, which stays across photos, is not (decision 124).
fn picker_on(event: &Event) -> bool {
    matches!(
        event,
        Event::PhotoMode {
            on: Some(PhotoModeOn {
                kind: PhotoModeKind::Pick,
                ..
            }),
            ..
        }
    )
}

/// Asks the jobs window to show, unless the event changed nothing it shows.
fn jobs_reaction(show: jobs::Show, reactions: &mut Vec<Reaction>) {
    if show != jobs::Show::Nothing {
        reactions.push(Reaction::Jobs(show));
    }
}

pub enum PhotoState {
    None,
    /// Asked for by the open the session numbered `open`
    /// ([`Session::send`](apertrust_engine::session::Session::send)).
    Opening {
        path: PathBuf,
        open: u64,
    },
    /// Boxed, as the photo with its EXIF is far larger than the other states.
    Open(Box<Photo>),
    /// It could not be opened, as `message` says.
    Failed {
        path: PathBuf,
        message: String,
    },
}

impl PhotoState {
    /// The photo asked for, open or opening: the photo shown; none for one that failed.
    pub fn asked(&self) -> Option<&Path> {
        match self {
            PhotoState::Opening { path, .. } => Some(path),
            PhotoState::Open(photo) => Some(&photo.path),
            PhotoState::None | PhotoState::Failed { .. } => None,
        }
    }

    /// The image context a tool's view of the pending values reads ([`Pending::show`]):
    /// the open photo's, as the session reports it in `Photo` (decision 27), so a view
    /// that reads the camera, as White Balance's temperature and tint read its matrix,
    /// shows its pending values as the session will. The pending display's availability
    /// reads it too (decision 30), where the pending values move the tool's answer.
    pub fn image(&self) -> ImageContext {
        match self {
            PhotoState::Open(photo) => (*photo.image).clone(),
            _ => ImageContext::full(0, 0),
        }
    }

    /// The number of the open that asked for the photo, opening or open.
    pub fn open(&self) -> Option<u64> {
        match self {
            PhotoState::Opening { open, .. } => Some(*open),
            PhotoState::Open(photo) => Some(photo.open),
            PhotoState::None | PhotoState::Failed { .. } => None,
        }
    }

    /// The photo's file, open or not: where the open dialog starts.
    pub fn path(&self) -> Option<&Path> {
        match self {
            PhotoState::None => None,
            PhotoState::Opening { path, .. } | PhotoState::Failed { path, .. } => Some(path),
            PhotoState::Open(photo) => Some(&photo.path),
        }
    }

    /// Whether `event` is left over from before the open under way, and so not the new
    /// photo's: while a photo opens, an earlier open's photo or failure, and every values
    /// report, history, frame, scopes reading and picker on until its own `Opened`.
    fn stale(&self, event: &Event) -> bool {
        // Once open, an earlier open's failure, which may come after this one's `Opened`
        // (decision 77).
        if let PhotoState::Open(photo) = self {
            return matches!(event,
                Event::Failed(SessionError::Open { open, .. }) if *open != photo.open);
        }
        let PhotoState::Opening { open, .. } = self else {
            return false;
        };
        match event {
            Event::Opened(photo) => photo.open != *open,
            Event::Failed(SessionError::Open { open: failed, .. }) => failed != open,
            Event::Values(_)
            | Event::History(_)
            | Event::Frame(_)
            | Event::Scopes(_)
            | Event::Readout(_)
            | Event::Picker { .. } => true,
            event => picker_on(event),
        }
    }
}

/// How long a write of the open photo's edit may go unconfirmed before the Toolbar says
/// Saving… (`docs/gui.md`, The edit, saved).
pub const SAVING_AFTER: Duration = Duration::from_secs(2);

/// How long a photo may go unlive after it was asked for before the viewer bar says
/// Rendering… (decision 77): a fast open shows nothing.
pub const RENDERING_AFTER: Duration = Duration::from_secs(1);

/// How long the photo left's values stay held while the next photo opens with none of its
/// own yet ([`Shown::Held`]), counted from the first switch while they are held: as long
/// as the viewer bar waits before it says Rendering…, so a slow open is told by both
/// together.
pub const HELD_FOR: Duration = RENDERING_AFTER;

/// How long after a switch away from a live photo the values shown, the photo left's or
/// the next photo's before it is live, are drawn as a live photo's, taking no input,
/// before they are drawn disabled as a photo opening is (decision 77), counted from the
/// first switch while that lasts: a next photo live sooner changes nothing in the panel
/// but its values.
pub const HELD_PLAIN: Duration = Duration::from_millis(150);

/// The picture the Viewer shows of a photo until its first live frame (decision
/// 77), unmarked: a thumbnail, its rendered one or the camera's.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub image: Thumbnail,
    /// Whether it is Apertrust's render of the edit.
    pub rendered: bool,
}

/// Every control, coordinate and preset option of `values` drawn disabled, as a photo's
/// values are until it is live (decision 77), each keeping its value and mark.
fn read_only(values: &mut Values) {
    for tool in &mut values.tools {
        for control in &mut tool.controls {
            control.available = false;
        }
        for coordinate in &mut tool.views {
            coordinate.available = false;
        }
        for preset in &mut tool.presets {
            preset.available.clear();
        }
    }
}

/// Whether the open photo's edit is on disk as it stands, from what the app sent and the
/// session reported, for the Toolbar's save state: nothing while saving works, Saving…
/// while a write is unconfirmed [`SAVING_AFTER`] it started, and a failed write's reason
/// kept until one succeeds. Once another photo is asked for, the photo left is another
/// photo's: its last write's success changes nothing but the record the app's end reads
/// ([`Saving::unconfirmed`]), and its failure is kept apart ([`Saving::left`]), since that
/// edit is then lost.
#[derive(Debug, Default)]
pub struct Saving {
    /// The open photo's edit file; none while another photo opens.
    sidecar: Option<PathBuf>,
    /// Whether the photo open is open for viewing only: its edit is never saved.
    view_only: bool,
    /// The commands sent that change the edit and that no write includes yet; a refused
    /// command is taken out ([`Saving::refused`]), and so is a completed change that
    /// changed nothing, which no write follows ([`Saving::reported`]).
    unsaved: Vec<Sent>,
    /// The session's last values report, which tells a change that changed nothing.
    report: Option<Values>,
    /// Whether a change sent for the open photo's edit was still unconfirmed when the engine
    /// ended or its device was lost (decision 145): no write confirmed it, and one the
    /// session then refused for the loss was never applied, which the end of the app says.
    dropped: bool,
    /// Why the last write of the open photo's edit failed, until one succeeds.
    pub failure: Option<String>,
    /// The edit file of a photo no longer open whose last write failed, and why: that
    /// edit is neither on disk nor in memory. Kept over the photos opened after it, until
    /// another is asked for or a write of that file succeeds.
    pub left: Option<(PathBuf, String)>,
    /// The changes of any photo's edit not known to be on disk, by edit file and command
    /// number, which a photo asked for keeps, for the end of the app (decision 145): the
    /// last command of a write that failed, and those a photo left, or the engine's end or
    /// its device's loss, still waited for. A write of that file through it takes one out,
    /// and so does a refusal not for the loss, the change then having changed nothing.
    unconfirmed: Vec<(PathBuf, u64)>,
}

/// A command sent that changes the edit.
#[derive(Debug)]
struct Sent {
    number: u64,
    /// When it was sent, where it completes a change, which the session saves at once: a
    /// write starts with it. A gesture's change waits for the one that ends it.
    writes: Option<Instant>,
}

impl Saving {
    /// The open photo's edit file and why its last write failed, where one did: what
    /// [`Saving::left`] is to keep once the session itself has moved to another photo.
    fn departing(&self) -> Option<(PathBuf, String)> {
        (self.sidecar.clone()).zip(self.failure.clone())
    }

    /// The open photo's changes no write includes yet moved to [`Saving::unconfirmed`].
    fn keep_unsaved(&mut self) {
        if let Some(sidecar) = &self.sidecar {
            let kept = self
                .unsaved
                .iter()
                .map(|sent| (sidecar.clone(), sent.number));
            self.unconfirmed.extend(kept);
        }
        self.unsaved.clear();
    }

    /// Another photo is asked for: the open one's reports are now another photo's.
    fn leaving(&mut self) {
        self.dropped = false;
        self.keep_unsaved();
        self.report = None;
        self.sidecar = None;
        self.view_only = false;
        self.failure = None;
        self.left = None;
    }

    /// `photo` opened, for viewing only where `view_only` says so: then no change or
    /// write follows, and the save state says nothing.
    fn opened(&mut self, photo: &Path, view_only: bool) {
        self.dropped = false;
        self.unsaved.clear();
        self.report = None;
        self.view_only = view_only;
        self.sidecar = Some(sidecar::path_for(photo));
        self.failure = None;
    }

    /// What the Toolbar's save state shows at `now`.
    pub fn state(&self, now: Instant) -> SaveState<'_> {
        if self.sidecar.is_none() || self.view_only {
            return SaveState::None;
        }
        if let Some(why) = &self.failure {
            return SaveState::Failed(why);
        }
        match self.saving_from() {
            Some(from) if from <= now => SaveState::Saving,
            _ => SaveState::Saved,
        }
    }

    /// When Saving… is to show, while it is still to come: the app asks for a repaint
    /// then.
    pub fn saving_from(&self) -> Option<Instant> {
        let started = self.unsaved.iter().filter_map(|sent| sent.writes).min()?;
        (self.failure.is_none()).then_some(started + SAVING_AFTER)
    }

    /// Whether a write the session was handed for the open photo is still unconfirmed:
    /// Quit waits for it, to know whether it failed.
    pub fn writing(&self) -> bool {
        self.unsaved.iter().any(|sent| sent.writes.is_some())
    }

    /// Why the last write failed, the open photo's or, else, that of the photo left.
    pub fn failed(&self) -> Option<&str> {
        (self.failure.as_deref()).or(self.left.as_ref().map(|(_, why)| why.as_str()))
    }

    /// The command numbered `number`, which changes the edit, was sent at `now`;
    /// `completes` where it completes a change, which the session saves at once.
    pub fn sent(&mut self, number: u64, completes: bool, now: Instant) {
        if self.sidecar.is_some() && !self.view_only {
            let writes = completes.then_some(now);
            self.unsaved.push(Sent { number, writes });
        }
    }

    /// The session reported the open photo's values, `values`. Where the commands it adds
    /// changed nothing, the session hands over no write for them, unless a change before
    /// them is still to write (a gesture's, written with the change that completes it):
    /// no write is waited for them.
    fn reported(&mut self, values: &Values) {
        let before = self.report.as_ref().map_or(0, |report| report.through);
        let same = self.report.as_ref().is_some_and(|report| {
            (report.tools == values.tools)
                && (report.settings == values.settings)
                && (report.edited, report.extent) == (values.edited, values.extent)
        });
        let earlier = self.unsaved.iter().rfind(|sent| sent.number <= before);
        if same && earlier.is_none_or(|sent| sent.writes.is_some()) {
            let added = |sent: &Sent| sent.number > before && sent.number <= values.through;
            self.unsaved.retain(|sent| !added(sent));
        }
        self.report = Some(values.clone());
    }

    /// `tool`'s controls as the session last reported them, with none of the changes sent
    /// since shown over them.
    pub fn reported_tool(&self, tool: &str) -> Option<&ToolState> {
        let report = self.report.as_ref()?;
        report.tools.iter().find(|state| state.tool == tool)
    }

    fn saved(&mut self, path: &Path, through: u64) {
        (self.unconfirmed).retain(|(edit, number)| edit != path || *number > through);
        if self.sidecar.as_deref() != Some(path) {
            if self.left.as_ref().is_some_and(|(left, _)| left == path) {
                self.left = None;
            }
            return;
        }
        self.failure = None;
        self.unsaved.retain(|sent| sent.number > through);
    }

    /// The command numbered `number` was refused, for the device's loss where `lost` says
    /// so: it changed nothing, so no write follows it; refused for the loss, it was never
    /// applied, so a photo left's is still not on disk ([`Saving::unconfirmed`]).
    fn refused(&mut self, number: u64, lost: bool) {
        self.unsaved.retain(|sent| sent.number != number);
        if !lost {
            self.unconfirmed.retain(|(_, sent)| *sent != number);
        }
    }

    /// The engine has ended, or its device is lost: nothing sent will be written or reported,
    /// the changes still unconfirmed noted ([`Saving::dropped`]) and kept in
    /// [`Saving::unconfirmed`], so the session closing the photo after it loses none.
    fn stopped(&mut self) {
        self.dropped |= !self.unsaved.is_empty();
        self.keep_unsaved();
    }

    /// Whether a change of the edit was left unconfirmed by the end of the engine or the
    /// loss of its device, so may not be in the file.
    pub fn dropped(&self) -> bool {
        self.dropped
    }

    /// Whether a change of any photo's edit is not known to be on disk, over the photos
    /// asked for since: a write that failed, or a change a photo left still waited for that
    /// no write has confirmed.
    pub fn unconfirmed(&self) -> bool {
        !self.unconfirmed.is_empty()
    }

    fn write_failed(&mut self, path: &Path, through: u64, why: &str) {
        self.unconfirmed.push((path.to_owned(), through));
        if self.sidecar.as_deref() != Some(path) {
            self.left = Some((path.to_owned(), why.to_owned()));
            return;
        }
        // The write tried is over; a later change, or Try again, writes again.
        self.unsaved.retain(|sent| sent.number > through);
        self.failure = Some(why.to_owned());
    }
}

/// The engine's report with the changes sent after the commands it includes shown over
/// it in the order they were sent, so a slider never jumps back to a value the engine
/// reports late. Changes the report includes are no longer pending.
pub fn reported(
    mut reported: Values,
    pending: &mut Vec<(u64, Pending)>,
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
) -> Values {
    pending.retain(|(number, _)| *number > reported.through);
    for (_, change) in pending.iter() {
        show(&mut reported, change, tools, image);
    }
    reported
}

/// Shows a change sent in `values` as the session will report it ([`Pending::show`]): a
/// control set shows as kept, as the session keeps it, one reset its default, released,
/// and a lossless view's coordinates and controls move together. `image` is what the
/// tool's view reads.
pub fn show(
    values: &mut Values,
    change: &Pending,
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
) {
    let id = change.tool();
    let tool = tools.iter().find(|tool| tool.definition().tool.id == id);
    let state = values.tools.iter_mut().find(|state| state.tool == id);
    let (Some(tool), Some(state)) = (tool, state) else {
        return;
    };
    change.show(*tool, state, image);
    let definition = tool.definition();
    let on_by_default_off = definition.on_by_default() && state.off;
    values.edited |= state.edited || (definition.switched && state.enabled) || on_by_default_off;
}

#[cfg(test)]
mod tests;
