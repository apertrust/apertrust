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

//! The session's export job (decision 56; `docs/engine.md`, Export jobs): darktable's
//! `dt_control_export`, a `UserExport` job of the session's control ([`crate::jobs`],
//! decision 57), so one runs at a time and a later one waits, queued.
//!
//! - **Each photo's edit as it is when Export is pressed** (D12): the open photo's from the
//!   session's memory as the command is handled, every other's read from its sidecar by
//!   the session's edit writer, in order with the writes it was handed, with each
//!   sidecar's modification time as the photo's change time for Overwrite if changed
//!   (`Snapshot`).
//! - **Each photo in turn, on the job's worker:** decoded and uploaded (the open photo's
//!   uploaded raw serves its own export); named, its folder and temporary file made
//!   through `apertrust_export::disk` before it renders; planned, its kernels compiled and
//!   its buffers made, always in tiles of at most [`LARGEST_TILE`], each render handed
//!   to the engine thread as a GPU task it steps after the live frame, a step per chunk
//!   of bounded GPU time (decision 112), each tile read back through a mapping the
//!   thread's polls answer, which the worker waits for ([`crate::export`]'s handing
//!   export), and the operations before the tiles (the raw stage on a default edit),
//!   beside a live frame, a step per pass, in row strips of [`STRIP_BINDING`] a step per
//!   strip, each new buffer touched first, and with no live frame, the CLI's session's,
//!   in chunks as the tiles; then quantised, encoded and written into its temporary
//!   file, and renamed into place, by the worker itself, as darktable's store runs on its
//!   worker.
//! - **What the client hears:** the job's whole row as `Event::Job` (decision 72): as it
//!   is added, darktable's title at 0, its photos as its total, its folder as its
//!   destination where it holds no variable, and a queued detail; for each photo its
//!   title, a detail naming it and the photos done; the first file written as its
//!   destination; at its end its outcome by its counts, the failure that ended it or else
//!   the first photo's, and Try again for the photos not written, unless it was cancelled
//!   or refused, its retry, the same export of those photos, left with the session for
//!   `Command::RetryJob`. Each photo's start and result, and the job's counts, also come as
//!   `Event::Export` ([`ExportStatus`]), the record for scripts and the CLI.
//! - **Failures:** a photo's own fails that photo, and the job goes on; a failure of the
//!   destination, or the engine stopping under it ([`Failure::ends_job`]), ends the job
//!   failed, the photos after it not reached. A cancel takes effect before the job's next
//!   submission: the photo under way is dropped with its temporary file, and the files
//!   written stay.

use std::fmt::Display;
use std::io::{self, BufWriter, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Instant, SystemTime};

use apertrust_base::fs::file_name;
pub use apertrust_export::disk::Why;
use apertrust_export::disk::{self, Blocked, Disk, Preflight, Prepared, Skipped, Stored, Target};
use apertrust_export::size::{self, Request};
use apertrust_export::variables::{DateTime, Size};
use apertrust_export::{ExportSettings, Format, Image, Places};
use apertrust_library::volumes;
use apertrust_plugin::{ImageContext, ImageDesc, Operation, WarpInterpolator};
use apertrust_tools::processing::dynamic_range::Method;
use apertrust_tools::{Base, ProcessingTool};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::compute::GpuImage;
use crate::edit::{self, Edit, panic_message};
use crate::export::{
    Commands, ExportError, Hand, MapResult, Mapping, Readback, Rendered, Submit, Tiling,
    export_handing,
};
use crate::export_preview::{self, Ask, OnCard};
use crate::gpu::GpuContext;
use crate::jobs::{self, Context, Destination, Interrupted, Job, Message, Offer, TaskError, Tasks};
use crate::names::{self, CopyFields, Shot, Sizes};
use crate::pipeline::{self, Instance, Limits, Pipe, PlanError, Resample};
use crate::session::{Command, Decoded, Event, Load, Outbox, Retries, ToolNote, tool_notes};
use crate::sidecar::{self, FileStamp, Stamp};

/// What the session reports of an export job's photos, as `Event::Export`, in order: each
/// photo's start and result, then the job's counts. The job itself, queued, running, its
/// progress, title and end, comes as `Event::Job`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ExportStatus {
    /// Photo `index` of the job's photos, the raw at `source`, begins.
    Started { index: usize, source: PathBuf },
    /// Photo `index` ended so.
    Done { index: usize, result: PhotoResult },
    /// The job ended: what became of its photos.
    Finished(Summary),
}

/// What became of one photo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum PhotoResult {
    /// Its file, renamed into place: its size, in how many tiles it rendered, whether
    /// a newer Apertrust wrote its edit, exported as this build shows it (decision 43), and
    /// what its export plan's operations note of the render, each named by its tool
    /// (decision 171), as Lens correction's Lensfun method finding no camera.
    Written {
        path: PathBuf,
        width: u32,
        height: u32,
        tiles: usize,
        newer: bool,
        #[serde(default)]
        notes: Vec<ToolNote>,
    },
    /// Left out as On conflict says, before it rendered or as its file was renamed.
    Skipped {
        path: PathBuf,
        why: Why,
    },
    Failed(Failure),
}

/// What became of a job's photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Summary {
    pub written: usize,
    pub skipped: usize,
    pub failed: usize,
    /// The photos it never reached: after a failure of the destination or a cancel, the
    /// photo a cancel interrupted among them, or all of them where it was refused.
    pub not_reached: usize,
    pub cancelled: bool,
}

impl Summary {
    fn count(&mut self, result: &PhotoResult) {
        match result {
            PhotoResult::Written { .. } => self.written += 1,
            PhotoResult::Skipped { .. } => self.skipped += 1,
            PhotoResult::Failed(_) => self.failed += 1,
        }
    }
}

/// Why a photo was not written, or a job ended failed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    /// What failed, as a code for a client to word ([`Cause::id`]).
    pub cause: Cause,
    /// The file it was writing, where one was named.
    pub file: Option<PathBuf>,
    /// The error, in plain words, for the log and a client without words of its own.
    pub message: String,
}

impl Failure {
    fn new(cause: Cause, file: Option<PathBuf>, error: impl Display) -> Self {
        Self {
            cause,
            file,
            message: error.to_string(),
        }
    }

    /// File on disk's error, the destination's where [`disk::Error::destination`] says so.
    fn disk(error: &disk::Error, file: Option<PathBuf>) -> Self {
        let cause = match error {
            disk::Error::Empty | disk::Error::Pattern(_) => Cause::Pattern,
            disk::Error::NoName(_) => Cause::Name,
            disk::Error::CreateFolder { source, .. } | disk::Error::WriteFolder { source, .. } => {
                Cause::of_kind(source.kind()).unwrap_or(Cause::Folder)
            }
            disk::Error::Write { source, .. } => {
                Cause::of_kind(source.kind()).unwrap_or(Cause::Write)
            }
        };
        Self::new(cause, file, error)
    }

    /// The photo's refusal where the folder its pattern gives it, `file`'s, is in a camera
    /// card's `DCIM` (decision 85), before the folder is made or anything written.
    fn card(file: PathBuf) -> Option<Self> {
        let on = export_preview::on_card(&export_preview::folder_of(&file))?;
        Some(Self::new(Cause::Card, Some(file), on))
    }

    /// The encoder's error writing `file`: the destination's where
    /// [`apertrust_export::Error::destination`] says so.
    fn encoder(error: &apertrust_export::Error, file: &Path) -> Self {
        let cause = error
            .io_kind()
            .and_then(Cause::of_kind)
            .unwrap_or(Cause::Encode);
        let message = format!("cannot write {}: {error}", file.display());
        Self::new(cause, Some(file.to_owned()), message)
    }

    /// Whether the destination is at fault, a folder that cannot be made or written or a
    /// disk full, read-only or gone, which ends the job: [`disk::Error::destination`]'s
    /// rule, and [`apertrust_export::Error::destination`]'s for the file's own writes.
    pub fn destination(&self) -> bool {
        self.cause.destination()
    }

    /// Whether it ends the job, the photos after it not reached: the destination's, or the
    /// engine stopping under it, since every later photo would fail the same way.
    pub fn ends_job(&self) -> bool {
        self.destination() || self.cause == Cause::Engine
    }

    /// The job's failure, as its `Ended` carries it, the photo `photo`'s where it is one.
    fn ended(&self, photo: Option<&Path>) -> jobs::Failure {
        jobs::Failure {
            cause: self.cause.id().to_owned(),
            item: photo.map(Path::to_owned),
            file: self.file.clone(),
            reason: self.message.clone(),
        }
    }
}

/// What failed, as a code a client words: the activity's cause (`docs/gui.md`, The jobs
/// window).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    /// The raw is missing or cannot be decoded.
    Unreadable,
    /// Its edit cannot be read.
    Edit,
    /// A tool's binding fails on its edit: an export renders the edit as it is or not
    /// at all.
    Binding,
    /// The format cannot hold the size asked for, or the size leaves no image (D8).
    Size,
    /// The path, empty or a pattern File on disk refuses (D8): the whole job's.
    Pattern,
    /// The path names no file for this photo.
    Name,
    /// Planning or rendering failed, the GPU's errors included.
    Render,
    /// The encoder failed.
    Encode,
    /// The disk is full or over its quota.
    DiskFull,
    /// The disk or the folder is read-only.
    ReadOnly,
    /// The folder, or the disk it is on, has gone.
    Gone,
    /// The folder cannot be made or written for another reason, such as permissions.
    Folder,
    /// The folder, on no mount known to be local, did not answer within the bound, as on a
    /// share that hangs: the job stopped before any photo, which Try again exports.
    NotAnswering,
    /// The folder is in a camera card's `DCIM`, where Apertrust writes nothing (decision 85). The
    /// photo's, since a pattern such as `$(FILE.FOLDER)` sends each photo to its own folder,
    /// so the others go on; the job's where the folder every photo goes under is in one.
    Card,
    /// The file could not be written or renamed into place for another reason.
    Write,
    /// A bug in the engine, or the engine stopping.
    Engine,
}

impl Cause {
    /// Its id, for a message's argument and a client's words.
    pub fn id(self) -> &'static str {
        match self {
            Cause::Unreadable => "unreadable",
            Cause::Edit => "edit",
            Cause::Binding => "binding",
            Cause::Size => "size",
            Cause::Pattern => "pattern",
            Cause::Name => "name",
            Cause::Render => "render",
            Cause::Encode => "encode",
            Cause::DiskFull => "disk-full",
            Cause::ReadOnly => "read-only",
            Cause::Gone => "gone",
            Cause::Folder => "folder",
            Cause::NotAnswering => "not-answering",
            Cause::Card => "card",
            Cause::Write => "write",
            Cause::Engine => "engine",
        }
    }

    /// The destination's causes: those [`disk::Error::destination`] and
    /// [`apertrust_export::Error::destination`] say are, and a folder that does not answer.
    pub fn destination(self) -> bool {
        matches!(
            self,
            Cause::DiskFull | Cause::ReadOnly | Cause::Gone | Cause::Folder | Cause::NotAnswering
        )
    }

    /// The cause of a write that failed so, where it is the destination's.
    fn of_kind(kind: io::ErrorKind) -> Option<Self> {
        use io::ErrorKind::{NotFound, QuotaExceeded, ReadOnlyFilesystem, StorageFull};
        match kind {
            StorageFull | QuotaExceeded => Some(Cause::DiskFull),
            ReadOnlyFilesystem => Some(Cause::ReadOnly),
            NotFound => Some(Cause::Gone),
            _ => None,
        }
    }
}

/// Why an export's size could not be computed.
#[derive(Debug, Error)]
pub enum SizeError {
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error(transparent)]
    Size(#[from] apertrust_export::Error),
}

/// The export's resample to the size `request` asks of `format`, as darktable computes it
/// from the photo's extent after its geometry (`apertrust_export::size`, decision 56), and
/// that extent; `None` at full size. `sensor` is the uploaded mosaic's description. A size
/// the format cannot hold stops the photo before it renders.
pub fn size(
    request: &Request,
    format: &Format,
    instances: &[Instance],
    image: &ImageContext,
    sensor: ImageDesc,
    limits: &Limits,
) -> Result<(Option<Resample>, [u32; 2]), SizeError> {
    let extent = pipeline::plan(instances, image, sensor, Pipe::Export, limits)?.extent();
    let size = size::size(request, format, extent)?;
    tracing::debug!(
        target: "pipe",
        "export size: {}×{} to {}×{}, scale {:.6}{}",
        extent[0],
        extent[1],
        size.width,
        size.height,
        size.scale,
        match (size.resamples(), size.finalscale) {
            (false, _) => ", no resample",
            (true, true) => ", resampled at finalscale's place",
            (true, false) => ", resampled after demosaic",
        }
    );
    let resample = size.resamples().then_some(Resample {
        output: [size.width, size.height],
        scale: size.scale as f32,
        finalscale: size.finalscale,
    });
    Ok((resample, extent))
}

/// The export's largest size as the storage is given it, `$(WIDTH.MAX)` and
/// `$(HEIGHT.MAX)`: each side capped by the format's largest, a side left at 0 staying 0.
pub(crate) fn largest_size(settings: &ExportSettings) -> Size {
    let largest = |side: u32| {
        if side == 0 {
            0
        } else {
            side.min(settings.format.largest())
        }
    };
    Size {
        width: largest(settings.size.width),
        height: largest(settings.size.height),
    }
}

/// The open photo as the session holds it when Export is pressed (D12): its edit from
/// memory, its image context and its uploaded raw, which serves its own export.
pub(crate) struct Live {
    /// Its edit's file, by which the job knows it among its photos.
    pub sidecar: PathBuf,
    pub edit: Edit,
    /// Whether a newer Apertrust wrote the edit.
    pub newer: bool,
    pub image: ImageContext,
    pub input: GpuImage,
    pub shot: Shot,
    /// Its copy's fields, name and count as the session holds them, darktable's read from
    /// its `.xmp` among them where they are not yet written.
    pub copy: CopyFields,
    /// Whether the edit has changed since it was last handed to the writer, so its change
    /// time is the export's moment rather than its file's.
    pub unsaved: bool,
}

/// A photo's sidecar as the edit writer read it for an export (D12), after every write
/// handed to it before: its text, none where there is no file, and its modification time,
/// the photo's change time for Overwrite if changed, none for a photo never edited.
#[derive(Debug)]
pub(crate) struct Snapshot {
    xml: io::Result<Option<String>>,
    changed: Option<SystemTime>,
    stamp: Option<Stamp>,
}

impl Snapshot {
    /// The sidecar at `path` as it is now.
    /// Its text and its stamp come from the one file opened, so another program's write
    /// between the two is never taken for the text read.
    pub(crate) fn read(path: &Path) -> Self {
        use std::io::Read;
        let opened = std::fs::File::open(path).and_then(|mut file| {
            let metadata = file.metadata()?;
            let mut xml = String::new();
            file.read_to_string(&mut xml)?;
            Ok((xml, metadata))
        });
        let (xml, stamp) = match opened {
            Ok((xml, metadata)) => {
                let stamp = metadata.is_file().then(|| Stamp::from_metadata(&metadata));
                (Ok(Some(xml)), stamp)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => (Ok(None), None),
            Err(error) => (Err(error), Stamp::of(path)),
        };
        let changed = stamp.and_then(|stamp| stamp.modified);
        Self {
            xml,
            changed,
            stamp,
        }
    }

    /// Its file's size and modified time as it was read, `None` where there was no file.
    pub(crate) fn stamp(&self) -> Option<Stamp> {
        self.stamp
    }

    /// Its file's size, modified time and the hash of its text as it was read, which a write
    /// over the file as read compares (decision 109), hashed as it is asked: `None` where
    /// there was no file, and where one was there that could not be read, which a write over
    /// it then finds changed.
    pub(crate) fn file_stamp(&self) -> Option<FileStamp> {
        let (stamp, xml) = (self.stamp?, self.xml.as_ref().ok()?.as_ref()?);
        Some(FileStamp {
            len: stamp.len,
            modified: stamp.modified,
            hash: apertrust_library::index::hash(xml.as_bytes()),
        })
    }

    /// Its text, none where there is no file: what an opening photo reads its edit from
    /// (decision 77).
    pub(crate) fn xml(self) -> io::Result<Option<String>> {
        self.xml
    }

    /// When its file was last modified, where it could be read.
    pub(crate) fn changed(&self) -> Option<SystemTime> {
        self.changed
    }
}

/// What an export job runs with: everything it needs of the session, owned, so its body
/// borrows nothing of the engine thread's.
pub(crate) struct Run {
    pub gpu: GpuContext,
    pub operations: &'static [&'static dyn Operation],
    pub tools: Vec<&'static dyn ProcessingTool>,
    pub retired: &'static [&'static str],
    pub limits: Limits,
    /// The warp interpolator setting's choice as Export was pressed, which every photo's
    /// image context takes (decision 123).
    pub warp_interpolator: WarpInterpolator,
    /// The method a photo never edited renders on, the Default tone mapper's as Export
    /// was pressed (decision 142).
    pub tone_mapper: Method,
    pub load: Load,
    pub photos: Vec<PathBuf>,
    /// The photos' places in the export first asked for, which a retry keeps.
    pub numbering: Numbering,
    pub settings: ExportSettings,
    /// The person's folders and name, as the client gives them.
    pub places: Places,
    /// When Export was pressed, for the variables.
    pub now: DateTime,
    /// The build the session records, `$(VERSION)`.
    pub build: String,
    pub live: Option<Live>,
    /// Whether the session draws a live frame, which shares the GPU with the export: a
    /// photo open and the viewport's size given. Read as each photo's operations before
    /// the tiles are planned, so a photo opened under way changes the next one's.
    pub live_frame: Arc<AtomicBool>,
    /// The photos' sidecars, in their order, as the edit writer reads them.
    pub snapshot: Receiver<Vec<Snapshot>>,
    pub outbox: Outbox,
    /// How the destination folder is asked, as the preview asks each folder
    /// ([`crate::export_preview::ask`]).
    pub ask: Ask,
    /// Where the job leaves the session its retry, as it offers Try again (decision 72).
    pub retries: Retries,
    /// Holds the job's first render step for a test.
    #[cfg(test)]
    pub hold: Option<crate::testing::Hold>,
}

/// Where an export's photos stand in the export first asked for, so that a retry of some
/// of them writes the files that export would have: each photo's `$(SEQUENCE)`, in the
/// photos' order, and how many photos that export had, which decides whether `_$(SEQUENCE)`
/// is added to a pattern with no variable. Kept with a retry beside its `Command::Export`,
/// which stays the protocol's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Numbering {
    pub sequences: Vec<u32>,
    pub count: usize,
}

impl Numbering {
    /// An export of `photos` photos asked for as it is: numbered from 1.
    pub(crate) fn of(photos: usize) -> Self {
        Self {
            sequences: (1..=photos as u32).collect(),
            count: photos,
        }
    }

    /// The numbering of the photos at `indices` of these.
    fn of_these(&self, indices: &[usize]) -> Self {
        Self {
            sequences: indices.iter().map(|&i| self.sequences[i]).collect(),
            count: self.count,
        }
    }
}

/// The largest tile a job's export renders, across and down, however much the budget
/// allows: spike X1 measured a tile of 1024 at 4.8 ms of GPU time on the M4 for a Bayer
/// raw and 13.4 ms for X-Trans, and a whole render up to 0.9 s, which a frame would wait
/// behind.
pub const LARGEST_TILE: u32 = 1024;

/// The most bytes a row strip of a job's export binds of an image of the operations before
/// the tiles (the raw stage on a default edit): 8 Mi photosites of the f32 mosaic, about 8
/// MP a step, where the raw stage over the whole image is one step of up to 45 ms of GPU
/// time on the M4 at 61 MP; 2 MP of an RGBA image, where an edit with an operation that
/// runs whole with everything before it, bilat's or filmic rgb's, takes demosaic and more
/// before the tiles. Highlights' dilation, which binds only its masks, runs in bands of as
/// many rows, a step each; a pass that takes no strips stays one step: its chroma
/// (`opposed_chroma`) and demosaic (spike X1). Only beside a live frame: with none those
/// operations take a step per chunk, as the tiles do.
pub const STRIP_BINDING: u64 = 32 << 20;

/// How a job's export reaches the engine thread: each render handed through `tasks` and
/// its readback's mapping waited for, both through the job's context, so either returns
/// at a cancel; the operations before the tiles in strips while `live_frame` says a live
/// frame shares the GPU.
struct Handing<'a, 'b> {
    tasks: &'a Tasks,
    context: &'a Context<'b>,
    live_frame: &'a AtomicBool,
    /// Holds the first render's step for a test, and tells it the strips chosen.
    #[cfg(test)]
    hold: Option<crate::testing::Hold>,
}

impl Hand for Handing<'_, '_> {
    fn hand(&mut self, submit: Submit) -> Result<Rendered, TaskError> {
        #[cfg(test)]
        if let Some(hold) = &self.hold
            && hold.refuses()
        {
            if submit.reads_back() {
                return self.tasks.run(self.context, testing::Refused(submit));
            }
            return self.tasks.run(self.context, submit);
        }
        #[cfg(test)]
        if let Some(hold) = self.hold.take() {
            return self
                .tasks
                .run(self.context, testing::Held::new(hold, submit));
        }
        self.tasks.run(self.context, submit)
    }

    fn hand_commands(&mut self, commands: Commands) -> Result<Readback, TaskError> {
        self.tasks.run(self.context, commands)
    }

    fn wait(&mut self, mapping: &Mapping) -> Result<MapResult, TaskError> {
        jobs::wait(self.context, mapping)
    }

    fn strip(&self) -> Option<u64> {
        let strip = self
            .live_frame
            .load(Ordering::Relaxed)
            .then_some(STRIP_BINDING);
        #[cfg(test)]
        if let Some(hold) = &self.hold {
            hold.chose(strip);
        }
        strip
    }
}

/// The job that exports `run`'s photos, its renders handed to the engine thread through
/// `tasks`: darktable's "export images", cancellable. As it is added: darktable's title at
/// photo 0, its photos as its total, the folder its path names as its destination where
/// it holds no variable, and the detail that it waits, with that folder as typed, in the
/// system's separators where it holds no variable or escape.
pub(crate) fn job(run: Run, tasks: Tasks) -> Job {
    let total = run.photos.len();
    let description = format!("export {total} images");
    let path = &run.settings.path;
    let folder = typed_folder(path);
    let shown = match folder {
        Some(folder) if !folder.contains(['$', '\\']) => disk::system_separators(folder),
        _ => folder.unwrap_or(path).to_owned(),
    };
    let queued = Message::new("job-export-queued")
        .with("count", total)
        .with("folder", shown.as_str());
    let destination = folder.and_then(|folder| destination(folder, run.places.home.as_deref()));
    let job = Job::new("export", description, move |context| {
        run.body(&tasks, context)
    })
    .progress(title(0, total), true)
    .total(total as u64)
    .detail(queued);
    match destination {
        Some(destination) => job.destination(destination),
        None => job,
    }
}

/// darktable's message as it exports photo `number` of `total`, from 1, and 0 before the
/// first: "Exporting 3 / 12 to file on disk".
fn title(number: usize, total: usize) -> Message {
    Message::new("job-export-photo")
        .with("number", number)
        .with("total", total)
        .with("storage", "disk")
}

/// The folder an export's path names, as typed: the text before its last `/`, the
/// separator a path takes on every system, since it reads `\` as an escape; a root with
/// its `/`, `/` itself or a drive's `D:/`, and none for a path with no folder.
fn typed_folder(path: &str) -> Option<&str> {
    let (folder, _) = path.rsplit_once('/')?;
    let drive = |folder: &str| {
        let mut chars = folder.chars();
        matches!((chars.next(), chars.next(), chars.next()), (Some(c), Some(':'), None) if c.is_ascii_alphabetic())
    };
    let root = folder.is_empty() || drive(folder);
    Some(if root { &path[..=folder.len()] } else { folder })
}

/// Where `folder`, as typed, is: none where it holds a variable, which each photo expands
/// in its own way, or an escape, which the text as typed does not resolve; a leading `~`
/// the person's `home`, as File on disk reads it, and in the system's separators.
fn destination(folder: &str, home: Option<&Path>) -> Option<Destination> {
    if folder.contains(['$', '\\']) {
        return None;
    }
    let folder = disk::home_for_tilde(folder, home);
    Some(Destination::Folder(PathBuf::from(disk::system_separators(
        &folder,
    ))))
}

/// The folder every photo goes under, which the job asks before it looks in it: the
/// folder `path` names up to its first variable or escape, a leading `~` the person's
/// `home` as File on disk reads it, in the system's separators; none where the path starts
/// with one, or names no folder.
fn asked_folder(path: &str, home: Option<&Path>) -> Option<PathBuf> {
    let fixed = path.find(['$', '\\']).map_or(path, |at| &path[..at]);
    let folder = disk::home_for_tilde(typed_folder(fixed)?, home);
    Some(PathBuf::from(disk::system_separators(&folder)))
}

/// The folder an export's destination asked, which did not answer in the bound.
#[derive(Debug, Error)]
#[error("{} is not answering", .0.display())]
pub struct NotAnswering(PathBuf);

/// Why an export's destination is refused before any photo: the folder every photo goes under
/// did not answer, or is in a camera card's `DCIM`.
#[derive(Debug, Error)]
pub enum Refused {
    #[error(transparent)]
    NotAnswering(NotAnswering),
    #[error(transparent)]
    OnCard(OnCard),
}

/// Asks the folder every photo of an export to `path` goes under, before anything looks in
/// it, as the preview asks each folder (`ask`): at once on a mount known to be local, else
/// within 2 s. Where it does not answer, as on a share that hangs, or answers that it is in a
/// camera card's `DCIM` (decision 85), it is the export's to stop before any photo; a path that names
/// no folder up to its first variable asks none. `home` is the person's, for a leading `~`.
/// The job and the CLI's direct render both ask through this.
pub fn ask_destination(path: &str, home: Option<&Path>, ask: &Ask) -> Result<(), Refused> {
    let Some(folder) = asked_folder(path, home) else {
        return Ok(());
    };
    ask_folder(&folder, ask)
}

/// Asks `folder` itself, as [`ask_destination`] asks the folder a path names: the CLI's
/// `-o`, a path read as it is written, with no variable, escape or `~` to resolve.
pub fn ask_folder(folder: &Path, ask: &Ask) -> Result<(), Refused> {
    let mounts = volumes::mounts();
    match ask(folder, mounts.as_deref()) {
        None => Err(Refused::NotAnswering(NotAnswering(folder.to_owned()))),
        Some(Preflight::Blocked {
            at: folder,
            why: Blocked::Card { name: card },
        }) => Err(Refused::OnCard(OnCard { folder, card })),
        Some(Preflight::Ready | Preflight::Creates { .. } | Preflight::Blocked { .. }) => Ok(()),
    }
}

/// The ended row's title: what became of the job's photos, cancelled, failed, or finished.
fn outcome(summary: &Summary, total: usize, cancelled: bool, failed: bool) -> Message {
    let id = if cancelled {
        "job-export-cancelled"
    } else if failed {
        "job-export-failed-outcome"
    } else {
        "job-export-finished"
    };
    Message::new(id)
        .with("written", summary.written)
        .with("skipped", summary.skipped)
        .with("failed", summary.failed)
        .with("total", total)
}

impl Run {
    /// Each photo in turn, until the last, a failure of the destination or a cancel.
    fn body(self, tasks: &Tasks, context: &Context<'_>) -> Result<(), jobs::Failure> {
        let start = Instant::now();
        let total = self.photos.len();
        let job = context.job();
        let report = |status| {
            self.outbox.send(Event::Export { job, status });
        };
        let mut summary = Summary::default();
        let settings = &self.settings;
        let names = names::Export::new(
            self.now,
            largest_size(settings),
            settings.size.upscale,
            &self.build,
            self.places.clone(),
        );
        // The counts, then the outcome and Try again for the photos at `left`, those that
        // failed and those not reached, unless it was cancelled, a cancel too late to stop a
        // photo included; `failure`, what ended it or else the first photo's, makes it a
        // failed job. Its retry, the same export of those photos with their numbering, is
        // left with the session before the body returns, so it is kept before the offer
        // reaches a client.
        let end = |summary: Summary, failure: Option<jobs::Failure>, left: Vec<usize>| {
            report(ExportStatus::Finished(summary));
            let cancelled = summary.cancelled || context.cancelled();
            let failed = failure.is_some();
            context.set_outcome(outcome(&summary, total, cancelled, failed));
            if !cancelled && !left.is_empty() {
                context.offer(Offer::Retry {
                    items: left.len() as u64,
                });
                let retry = Command::Export {
                    photos: left.iter().map(|&i| self.photos[i].clone()).collect(),
                    settings: settings.clone(),
                    places: self.places.clone(),
                };
                self.retries
                    .keep(job, retry, self.numbering.of_these(&left));
            }
            failure.map_or(Ok(()), Err)
        };
        // Refused before any photo: the same settings would be refused again, so no Try
        // again.
        let refused = |failure: Failure, mut summary: Summary| {
            tracing::debug!(target: "pipe", "export refused: {}", failure.message);
            summary.not_reached = total;
            end(summary, Some(failure.ended(None)), Vec::new())
        };
        // The path and its pattern before any photo (D8).
        let home = names.home();
        // As many photos as the export first asked for, which a retry's names follow.
        let count = self.numbering.count;
        let disk = match Disk::new(&settings.path, settings.on_conflict, count, home) {
            Ok(disk) => disk,
            Err(error) => return refused(Failure::disk(&error, None), summary),
        };
        // The folder the photos go under, asked before anything looks in it, as the preview
        // asks each folder: one that does not answer within the bound stops the job before
        // any photo, every photo left for Try again, unless a cancel came as it waited.
        match ask_destination(&settings.path, home, &self.ask) {
            Ok(()) => {}
            // Every photo goes under a folder in a card's `DCIM`: refused before any, like a path no
            // photo can use.
            Err(Refused::OnCard(on)) => {
                return refused(Failure::new(Cause::Card, None, on), summary);
            }
            Err(Refused::NotAnswering(not_answering)) => {
                summary.not_reached = total;
                if context.cancelled() {
                    summary.cancelled = true;
                    return end(summary, None, Vec::new());
                }
                let failure = Failure::new(Cause::NotAnswering, None, not_answering);
                tracing::debug!(target: "pipe", "export stopped: {}", failure.message);
                return end(summary, Some(failure.ended(None)), (0..total).collect());
            }
        }
        // The edits as they were when Export was pressed (D12).
        let snapshot = match context.wait(&self.snapshot) {
            Ok(snapshot) => snapshot,
            Err(Interrupted::Cancelled) => {
                summary.not_reached = total;
                summary.cancelled = true;
                return end(summary, None, Vec::new());
            }
            Err(Interrupted::Disconnected) => {
                let failure = Failure::new(Cause::Engine, None, "the edit writer stopped");
                return refused(failure, summary);
            }
        };
        // The first photo's failure, which the job ends with where nothing ended it.
        let mut first_failure = None;
        // Where the photos that failed are, which Try again exports with those not reached.
        let mut left = Vec::new();
        let mut first_file = true;
        for (index, (path, snapshot)) in self.photos.iter().zip(snapshot).enumerate() {
            if context.cancelled() {
                summary.not_reached = total - index;
                summary.cancelled = true;
                break;
            }
            let source = path.clone();
            report(ExportStatus::Started { index, source });
            context.set_title(title(index + 1, total).with("photo", path.as_path()));
            context.set_detail(Some(
                Message::new("job-export-now")
                    .with("done", index)
                    .with("total", total)
                    .with("photo", path.as_path()),
            ));
            let Some(result) = self.photo(tasks, context, index, path, snapshot, &disk, &names)
            else {
                // Cancelled with it under way: dropped, its temporary file removed.
                summary.not_reached = total - index;
                summary.cancelled = true;
                break;
            };
            summary.count(&result);
            // The failure that ends the job, which explains the photos not reached.
            let mut stop = None;
            let file = match &result {
                PhotoResult::Written { path, .. } | PhotoResult::Skipped { path, .. } => {
                    Some(path.clone())
                }
                PhotoResult::Failed(failure) => {
                    let number = index + 1;
                    tracing::debug!(target: "pipe", "export: photo {number} failed: {}", failure.message);
                    let ended = failure.ended(Some(path));
                    left.push(index);
                    if failure.ends_job() {
                        stop = Some(ended);
                    } else {
                        first_failure.get_or_insert(ended);
                    }
                    None
                }
            };
            report(ExportStatus::Done { index, result });
            // The first file written, or left by On conflict, is where the photos go.
            if let Some(file) = file
                && first_file
            {
                first_file = false;
                context.set_destination(Destination::File(file));
            }
            let done = index + 1;
            context.set_progress(done as u64, Some(total as u64));
            context.set_detail(Some(
                Message::new("job-export-between")
                    .with("done", done)
                    .with("total", total),
            ));
            if let Some(failure) = stop {
                summary.not_reached = total - done;
                let rest = summary.not_reached;
                tracing::debug!(target: "pipe", "export: ended by its failure, {rest} not reached");
                left.extend(done..total);
                return end(summary, Some(failure), left);
            }
        }
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let photos = if total == 1 { "photo" } else { "photos" };
        tracing::debug!(target: "perf", "exported {total} {photos} in {ms:.0} ms");
        // A cancel offers no Try again, so the photos it left need not be named.
        end(summary, first_failure, left)
    }

    /// Photo `index` of the job, the raw at `path` with the edit `snapshot` holds, or the
    /// open photo's: its result, or `None` where a cancel stopped it.
    #[allow(
        clippy::too_many_arguments,
        reason = "the photo, its place, and what the job holds for every photo"
    )]
    fn photo(
        &self,
        tasks: &Tasks,
        context: &Context<'_>,
        index: usize,
        path: &Path,
        snapshot: Snapshot,
        disk: &Disk,
        names: &names::Export,
    ) -> Option<PhotoResult> {
        let failed = |cause, file, error: &dyn Display| {
            Some(PhotoResult::Failed(Failure::new(cause, file, error)))
        };
        let live = self.live.as_ref();
        let live = live.filter(|live| live.sidecar == sidecar::path_for(path));
        let (mut edit, newer, image, input, shot, copy, changed) = match live {
            Some(live) => {
                let changed = if live.unsaved {
                    Some(SystemTime::now())
                } else {
                    snapshot.changed
                };
                let (image, input) = (live.image.clone(), live.input.clone());
                (
                    live.edit.clone(),
                    live.newer,
                    image,
                    input,
                    live.shot.clone(),
                    live.copy.clone(),
                    changed,
                )
            }
            None => {
                let (edit, newer, copy) = match self.edit(path, snapshot.xml) {
                    Ok(edit) => edit,
                    Err(message) => return failed(Cause::Edit, None, &message),
                };
                let decoded = match decode(&self.gpu, &self.load, path) {
                    Ok(decoded) => decoded,
                    Err(message) => return failed(Cause::Unreadable, None, &message),
                };
                let Decoded {
                    image, input, shot, ..
                } = decoded;
                (edit, newer, image, input, shot, copy, snapshot.changed)
            }
        };
        // The live photo's holds it already; a photo decoded here takes it (decision 123).
        let image = ImageContext {
            warp_interpolator: self.warp_interpolator,
            ..image
        };
        // As the session reads an edit: a number outside its range clamped, a newer
        // Apertrust's edit exported as this build shows it (decisions 30 and 43).
        let base = Base::new(self.operations, &image);
        if !newer {
            for warning in edit.clamp_read(&self.tools, &image, &base) {
                tracing::warn!(target: "pipe", "{warning}");
            }
        }
        // A tool whose binding fails fails the photo: an export renders the edit as it
        // is, or not at all.
        let bound = edit::instances_over(&edit, self.operations, &self.tools, &image, &base);
        let instances = match bound.all() {
            Ok(instances) => instances,
            Err(error) => return failed(Cause::Binding, None, &error),
        };
        let settings = &self.settings;
        let sensor = input.desc();
        let sized = size(
            &settings.size,
            &settings.format,
            &instances,
            &image,
            sensor,
            &self.limits,
        );
        let (resample, extent) = match sized {
            Ok(sized) => sized,
            Err(error @ SizeError::Plan(_)) => return failed(Cause::Render, None, &error),
            Err(error @ SizeError::Size(_)) => return failed(Cause::Size, None, &error),
        };

        // The name, and so whether the photo is exported at all, before it renders: the
        // folder made, On conflict applied, and the temporary file the render goes into.
        let size = |width, height| Size { width, height };
        let sizes = Sizes {
            sensor: size(sensor.width, sensor.height),
            developed: size(image.width, image.height),
            crop: size(extent[0], extent[1]),
        };
        // Its place in the export first asked for, which a retry keeps.
        let sequence = self.numbering.sequences[index];
        let values = names.values(path, &shot, sequence, sizes, &copy);
        let extension = settings.format.extension();
        // Apertrust writes nothing in a camera card's `DCIM` (decision 85), whichever folder the
        // pattern gives this photo: refused before the folder is made.
        if let Some(failure) = disk.name(&values, extension).ok().and_then(Failure::card) {
            return Some(PhotoResult::Failed(failure));
        }
        let mut target = match disk.prepare(&values, extension, changed) {
            Ok(Prepared::Write(target)) => target,
            Ok(Prepared::Skip(Skipped { path, why })) => {
                return Some(PhotoResult::Skipped { path, why });
            }
            Err(error) => {
                let file = disk.name(&values, extension).ok();
                return Some(PhotoResult::Failed(Failure::disk(&error, file)));
            }
        };
        let file = target.path();

        // From here a cancel or a failure drops the target, which removes its file.
        let tiling = Tiling::AtMost {
            budget: self.limits.budget,
            edge: LARGEST_TILE,
        };
        // Planned, compiled and allocated here; only the submissions go to the engine
        // thread, each waited for through the job's context.
        let mut hand = Handing {
            tasks,
            context,
            live_frame: &self.live_frame,
            #[cfg(test)]
            hold: self.hold.clone(),
        };
        let gpu = &self.gpu;
        let (exported, error) = scoped(gpu, || {
            pollster::block_on(export_handing(
                gpu, &instances, &image, input, tiling, resample, &mut hand,
            ))
        });
        let exported = match (exported, error) {
            (Err(ExportError::Handed(TaskError::Cancelled)), _) => return None,
            (Err(ExportError::Handed(TaskError::Stopped)), _) => {
                return failed(Cause::Engine, Some(file), &TaskError::Stopped);
            }
            (_, Some(error)) => return failed(Cause::Render, Some(file), &error),
            (Err(error), None) => return failed(Cause::Render, Some(file), &error),
            (Ok(exported), None) => exported,
        };
        let ImageDesc { width, height, .. } = exported.desc;
        if let Err(failure) = write(
            &mut target,
            &settings.format,
            &exported.pixels,
            width,
            height,
        ) {
            return Some(PhotoResult::Failed(failure));
        }
        if context.cancelled() {
            return None;
        }
        let start = Instant::now();
        let result = match target.finish() {
            Ok(Stored::Written(path)) => PhotoResult::Written {
                path,
                width,
                height,
                tiles: exported.tiles,
                newer,
                notes: tool_notes(
                    &self.tools,
                    exported.notes.iter().map(|(o, i, n)| (*o, *i, n)),
                ),
            },
            Ok(Stored::Skipped(Skipped { path, why })) => PhotoResult::Skipped { path, why },
            Err(error) => PhotoResult::Failed(Failure::disk(&error, Some(file.clone()))),
        };
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let name = file_name(&file);
        tracing::debug!(target: "perf", "stored {name} in {ms:.0} ms");
        Some(result)
    }

    /// The edit a photo starts on from its sidecar, as `xml` the writer read it
    /// ([`sidecar::starting_edit`]), whether a newer Apertrust wrote it, and its first
    /// copy's fields, name and count; for a photo with no sidecar, the edit of one never
    /// edited, its fields darktable's `.xmp`'s.
    fn edit(
        &self,
        path: &Path,
        xml: io::Result<Option<String>>,
    ) -> Result<(Edit, bool, CopyFields), String> {
        let sidecar = sidecar::path_for(path);
        let reading = |error: &dyn Display| format!("reading {}: {error}", sidecar.display());
        let xml = match xml {
            Ok(Some(xml)) => xml,
            Ok(None) => {
                let unedited = sidecar::starting_edit(None, self.tone_mapper);
                return Ok((unedited, false, CopyFields::darktable(path)));
            }
            Err(error) => return Err(reading(&error)),
        };
        let loaded = sidecar::from_xml(&xml, self.operations, &self.tools, self.retired)
            .map_err(|error| reading(&error))?;
        for warning in &loaded.warnings {
            tracing::warn!(target: "pipe", "{}: {warning}", sidecar.display());
        }
        let newer = loaded.view_only().is_some();
        let copy = CopyFields::of(&loaded.file);
        let edit = sidecar::starting_edit(Some(&loaded), self.tone_mapper);
        Ok((edit, newer, copy))
    }
}

/// Decodes and uploads the raw at `path` through `load` on the job's worker, a panic and
/// the GPU's errors caught as its failure, in plain words.
fn decode(gpu: &GpuContext, load: &Load, path: &Path) -> Result<Decoded, String> {
    let (decoded, error) = scoped(gpu, || {
        panic::catch_unwind(AssertUnwindSafe(|| {
            crate::session::open::decode(gpu, load, path)
        }))
    });
    if let Some(error) = error {
        return Err(format!("uploading {}: {error}", path.display()));
    }
    match decoded {
        Ok(Ok(decoded)) => Ok(decoded),
        Ok(Err(error)) => Err(error.to_string()),
        Err(panic) => Err(format!(
            "the decoder failed: {}",
            panic_message(panic.as_ref())
        )),
    }
}

/// Runs `work` on this thread inside error scopes of its own, and returns what it returned
/// and the first GPU error it caused, in plain words, rather than the panic wgpu makes of
/// one: the worker makes buffers and pipelines, which the engine thread's scopes never see.
fn scoped<T>(gpu: &GpuContext, work: impl FnOnce() -> T) -> (T, Option<String>) {
    let memory = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = work();
    let errors = [validation.pop(), memory.pop()].map(pollster::block_on);
    let error = errors.into_iter().flatten().next();
    (result, error.map(|error| format!("the GPU: {error}")))
}

/// Writes an image output colour has encoded for darktable's sRGB in `format` into
/// `target`'s temporary file, as `apertrust-cli export` wrote it.
fn write(
    target: &mut Target,
    format: &Format,
    pixels: &[[f32; 4]],
    width: u32,
    height: u32,
) -> Result<(), Failure> {
    let file = target.path();
    let image = Image::new(pixels, width, height)
        .map_err(|error| Failure::new(Cause::Encode, Some(file.clone()), error))?;
    let start = Instant::now();
    let mut out = BufWriter::new(target.file());
    // The buffer's last bytes can meet a full disk too.
    let written = format
        .write(image, &mut out)
        .and_then(|()| out.flush().map_err(apertrust_export::Error::Io));
    written.map_err(|error| Failure::encoder(&error, &file))?;
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let name = file_name(&file);
    tracing::debug!(target: "perf", "wrote {name} in {ms:.0} ms");
    Ok(())
}

/// What the tests hold an export with.
#[cfg(test)]
pub(crate) mod testing {
    use crate::gpu::GpuContext;
    use crate::jobs::{GpuTask, Step};
    use crate::testing::Hold;

    /// A GPU task whose first step waits for its hold first.
    pub(super) struct Held<T> {
        hold: Option<Hold>,
        task: T,
    }

    impl<T> Held<T> {
        pub(super) fn new(hold: Hold, task: T) -> Self {
            let hold = Some(hold);
            Self { hold, task }
        }
    }

    impl<T: GpuTask> GpuTask for Held<T> {
        type Output = T::Output;

        fn step(&mut self, gpu: &GpuContext) -> Result<Step<T::Output>, String> {
            if let Some(hold) = self.hold.take() {
                hold.wait();
            }
            self.task.step(gpu)
        }
    }

    /// A GPU task whose every step ends with a copy the GPU refuses, as a refused render
    /// would: its step's error scopes hear it after the step has finished.
    pub(super) struct Refused<T>(pub T);

    impl<T: GpuTask> GpuTask for Refused<T> {
        type Output = T::Output;

        fn step(&mut self, gpu: &GpuContext) -> Result<Step<T::Output>, String> {
            let step = self.0.step(gpu)?;
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("refused"),
                size: 256,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let mut encoder = gpu
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            // Past the buffer's end.
            encoder.copy_buffer_to_buffer(&buffer, 0, &buffer, 128, 1024);
            gpu.submit([encoder.finish()]);
            Ok(step)
        }
    }
}

#[cfg(test)]
mod tests;
