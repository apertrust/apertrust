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

//! A photo that opens in stages (decision 77; `docs/engine.md`, Opening a photo): the
//! open's job, kind `open` on darktable's `SystemForeground` queue, with no progress. Its
//! body, on a worker, maps the raw once ([`RawFile`]) and:
//!
//! 1. reads the raw's fingerprint through the session's memo ([`library::Fingerprints`]),
//!    then sends the largest of the photo's rendered thumbnails the cache holds, stale or
//!    not, by its fingerprint and its sidecar's first copy, as [`Event::OpenPreview`];
//! 2. reads the raw's metadata without its pixels, its EXIF and its sidecar, once the
//!    edit writer has written what it was handed of it, the file naming the photo by step
//!    1's fingerprint, and hands them to the engine thread ([`Stage::Read`]), which sends
//!    `Opened` and the values, not yet live;
//! 3. where step 1 found none, sends the camera's embedded picture at the longer side of
//!    the last `Resize`, or no picture where the raw holds none;
//! 4. waits for the session's one decode slot ([`Decodes`]) through `Context::wait`, so
//!    a cancel ends the wait, tells the engine thread the decode begins
//!    ([`Stage::Decoding`]), which compiles the photo's kernels meanwhile, decodes, and
//!    hands the mosaic to the engine thread ([`Stage::Decoded`]), which uploads and
//!    renders it; a decode whose open was cancelled meanwhile runs to its end, since
//!    rawler cannot be stopped, and its mosaic is dropped.
//!
//! A newer open cancels the job: queued, it leaves at once; running, it stops at its next
//! check. A job that ends without handing its mosaic over, dropped from the stack past 30
//! or ending early, says so ([`Stage::Gone`]), so the engine thread never waits for it.
//!
//! Under `-d perf`, each stage's time from the `Open`: the picture with its source, the
//! metadata read, the decode's start and end; the engine thread's, the values, the upload
//! and the first live frame.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Instant;

use apertrust_base::cache::THUMBNAILS;
use apertrust_base::fs::file_name;
use apertrust_base::jobs::{Context, Interrupted};
use apertrust_base::settings::Choice;
use apertrust_library::ops::{self as library, Origin, RawStamp, RawThumbnails, Thumbnail};
use apertrust_plugin::{Format, ImageContext, ImageDesc, Operation};
use apertrust_raw::{Exif, Pixels, RawImage};
use apertrust_tools::processing::dynamic_range::Method;
use apertrust_tools::{Base, Moment, ProcessingTool};

use super::cache::Upkeep;
use super::values::{self, listed_options, photo_rows};
use super::view::{self, viewport_limits};
use super::{
    Decoded, Engine, Event, Inbox, Open, OpenPreview, Opening, Outbox, Photo, PreviewSource,
    SessionError, history, notes, open, render, save, thumbnail,
};
use crate::compute::GpuImage;
use crate::edit::{self, Edit, Held};
use crate::export_job::Snapshot;
use crate::gpu::GpuContext;
use crate::history::{Clock, Log};
use crate::jobs::{self, JobId, Queue};
use crate::names::Shot;
use crate::pipeline::{self, Pipe};
use crate::sidecar::{self, Edits, Stamp, ViewOnly};

/// What a photo's raw says of it without its pixels: what the engine thread shows the
/// photo's values with before its decode, and the decode gives again.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Metadata {
    /// The make and the model, as the decoder names them.
    pub camera: String,
    pub image: ImageContext,
    /// The mosaic the decode gives, which the pipeline is planned for.
    pub sensor: ImageDesc,
    /// What an export's variables and the caption read of the raw beside its EXIF.
    pub shot: Shot,
    /// The raw's EXIF as the open's one parse of its metadata read it, which the Metadata
    /// tool shows (decision 110); every field `None` where it could not be read.
    pub exif: Box<Exif>,
    /// The file's format as its decoder names it ("DNG", "CR3") and its size on disk in
    /// bytes.
    pub format: String,
    pub file_size: u64,
}

/// A decoded raw's mosaic, in memory, before its upload.
pub(crate) struct Mosaic {
    pub width: u32,
    pub height: u32,
    pub values: Vec<u16>,
}

impl Mosaic {
    /// Uploads it as the raw stage's input.
    pub(crate) fn upload(&self, gpu: &GpuContext) -> Result<GpuImage, SessionError> {
        Ok(GpuImage::upload_mosaic(
            gpu,
            self.width,
            self.height,
            &self.values,
        )?)
    }
}

/// The open photo's raw as its open read and decoded it (decision 77): its mosaic on the
/// GPU once live, and what its metadata and file gave the export and the rendered
/// thumbnail.
pub(super) struct Raw {
    /// The raw's mosaic, once decoded and uploaded: the photo is live from then on.
    pub(super) input: Option<GpuImage>,
    /// The mosaic, from the raw's metadata until it is uploaded.
    pub(super) sensor: ImageDesc,
    /// What an export's variables read of the raw, so that its export needs no decode.
    pub(super) shot: Shot,
    /// Whether Phase One made the raw, whose embedded picture darktable never takes.
    pub(super) phase_one: bool,
    /// What its open read of the raw's embedded picture, for darktable's raw-thumbnail
    /// rule.
    pub(super) embedded: EmbeddedRead,
    /// The raw's size and modified time as its open read them, which a render of it with
    /// no edit records.
    pub(super) stamp: Option<RawStamp>,
    /// The raw's fingerprint as its open read it, which its rendered thumbnails' slots are
    /// keyed by (decision 53); none where it could not be read, and nothing is rendered.
    pub(super) fingerprint: Option<String>,
}

/// A raw file a job reads, mapped once for all its readings (decision 77): its metadata,
/// its embedded picture and its decode. A test's synthetic photo stands in for one.
pub(crate) trait RawFile {
    /// Its metadata without the pixels, in milliseconds; refused where it is no mosaic
    /// the raw stage develops.
    fn metadata(&self) -> Result<Metadata, SessionError>;
    /// The camera's embedded picture, upright, at most `longest` on its longer side, and
    /// where `sized` the stored size of the largest the file holds, darktable's
    /// raw-thumbnail rule's; `None` for both where it holds none.
    fn preview(&self, longest: u32, sized: bool) -> (Option<Thumbnail>, Option<(u32, u32)>);
    /// Its decode: the metadata again, from the decode, and the mosaic.
    fn decode(&self) -> Result<(Metadata, Mosaic), SessionError>;
}

/// How the session gets a photo's raw from its path: [`files`], or a synthetic photo in
/// tests.
pub(crate) type Load = Arc<dyn Fn(&Path) -> Result<Box<dyn RawFile>, SessionError> + Send + Sync>;

/// The raw files on disk, read through `apertrust-raw`.
pub(crate) fn files() -> Load {
    Arc::new(|path: &Path| {
        let file = apertrust_raw::RawFile::open(path)?;
        Ok(Box::new(File {
            file,
            path: path.to_owned(),
        }) as Box<dyn RawFile>)
    })
}

/// Decodes the raw at `path` through `load` and uploads its mosaic: an export's photo, on
/// its job's worker.
pub(crate) fn decode(gpu: &GpuContext, load: &Load, path: &Path) -> Result<Decoded, SessionError> {
    let (metadata, mosaic) = load(path)?.decode()?;
    let input = mosaic.upload(gpu)?;
    Ok(Decoded {
        image: metadata.image,
        input,
        shot: metadata.shot,
    })
}

/// A raw file on disk.
struct File {
    file: apertrust_raw::RawFile,
    path: PathBuf,
}

impl File {
    /// What the raw stage reads of `raw`, with the shooting data `exif` records, refused
    /// where it is no 16-bit mosaic.
    fn metadata_of(&self, raw: &RawImage, exif: Option<Exif>) -> Result<Metadata, SessionError> {
        let mosaic = matches!(raw.pixels, Pixels::U16(_)) && raw.components == 1;
        if !mosaic || raw.cfa.is_none() {
            return Err(SessionError::NotAMosaic);
        }
        let shot = Shot::of(raw);
        let (shot, exif) = match exif {
            Some(exif) => (shot.with_exif(&exif), exif),
            None => {
                let path = self.path.display();
                tracing::warn!(target: "raw", "{path}: no shooting data");
                (shot, Exif::unread_all())
            }
        };
        Ok(Metadata {
            // The name the camera has, an alias's own.
            camera: format!("{} {}", raw.camera.make, raw.camera.alias),
            image: crate::raw::image_context(raw),
            sensor: ImageDesc::new(raw.width, raw.height, Format::Mosaic16),
            shot,
            exif: Box::new(exif),
            format: raw.format.to_owned(),
            file_size: self.file.size(),
        })
    }
}

impl RawFile for File {
    fn metadata(&self) -> Result<Metadata, SessionError> {
        let (raw, exif) = self.file.metadata()?;
        self.metadata_of(&raw, exif)
    }

    fn preview(&self, longest: u32, sized: bool) -> (Option<Thumbnail>, Option<(u32, u32)>) {
        let read = if sized {
            self.file.embedded(longest)
        } else {
            self.file.preview(longest).map(|preview| (preview, None))
        };
        match read {
            Ok((preview, size)) => {
                let picture = preview.map(|preview| Thumbnail {
                    width: preview.width,
                    height: preview.height,
                    pixels: preview.pixels.into(),
                });
                (picture, size)
            }
            Err(error) => {
                let name = file_name(&self.path);
                tracing::debug!(target: "raw", "no embedded picture of {name}: {error}");
                (None, None)
            }
        }
    }

    fn decode(&self) -> Result<(Metadata, Mosaic), SessionError> {
        let (raw, exif) = self.file.decode()?;
        let metadata = self.metadata_of(&raw, exif)?;
        let Pixels::U16(values) = raw.pixels else {
            return Err(SessionError::NotAMosaic);
        };
        let mosaic = Mosaic {
            width: raw.width,
            height: raw.height,
            values,
        };
        Ok((metadata, mosaic))
    }
}

/// The session's one decode slot (decision 77): one raw decodes at a time beside the
/// live one, the next open waiting for it through `Context::wait`, so a cancel ends the
/// wait. It goes to those waiting in the order they asked, passing over one cancelled.
#[derive(Default)]
pub(crate) struct Decodes {
    slot: Mutex<Slot>,
}

#[derive(Default)]
struct Slot {
    taken: bool,
    /// Those waiting, each told on its channel when the slot is theirs.
    waiting: VecDeque<mpsc::Sender<()>>,
}

/// The decode slot, held until it drops.
pub(crate) struct Turn(Arc<Decodes>);

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.release();
    }
}

impl Decodes {
    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the slot, waiting for it while another holds it; at cancel, gives up.
    pub(crate) fn take(self: &Arc<Self>, context: &Context<'_>) -> Result<Turn, Interrupted> {
        let (told, turn) = mpsc::channel();
        {
            let mut slot = self.lock();
            if !slot.taken {
                slot.taken = true;
                return Ok(Turn(Arc::clone(self)));
            }
            slot.waiting.push_back(told);
        }
        match context.wait(&turn) {
            Ok(()) => Ok(Turn(Arc::clone(self))),
            Err(interrupted) => {
                // A slot handed over as the cancel came goes to the next, under the lock
                // its handing takes, so it is never lost.
                let slot = self.lock();
                let handed = turn.try_recv().is_ok();
                drop(turn);
                drop(slot);
                if handed {
                    self.release();
                }
                Err(interrupted)
            }
        }
    }

    /// Hands the slot to the first still waiting, or frees it.
    fn release(&self) {
        let mut slot = self.lock();
        while let Some(next) = slot.waiting.pop_front() {
            if next.send(()).is_ok() {
                return;
            }
        }
        slot.taken = false;
    }
}

/// What an open's job hands the engine thread, naming its open.
pub(crate) enum Stage {
    /// Step 2: the metadata, the EXIF and the sidecar, or why they cannot be read.
    Read {
        open: u64,
        read: Result<Box<Read>, SessionError>,
    },
    /// Step 4 has the decode slot and begins to decode, with what steps 1 and 3 read of
    /// the raw's embedded picture, and the raw's size and modified time and its
    /// fingerprint as step 1 read them.
    Decoding {
        open: u64,
        embedded: EmbeddedRead,
        stamp: Option<RawStamp>,
        fingerprint: Option<String>,
    },
    /// Step 4's decode, or its failure.
    Decoded {
        open: u64,
        decoded: Result<Box<(Metadata, Mosaic)>, SessionError>,
    },
    /// The job ended without handing over its decode: `began` false where it never ran,
    /// dropped from the stack, or true where it stopped early.
    Gone { open: u64, began: bool },
}

impl Stage {
    pub(crate) fn open(&self) -> u64 {
        match *self {
            Stage::Read { open, .. }
            | Stage::Decoding { open, .. }
            | Stage::Decoded { open, .. }
            | Stage::Gone { open, .. } => open,
        }
    }
}

/// What the open read of the raw's embedded picture, for darktable's raw-thumbnail rule:
/// nothing, where a rendered picture was its first; that there is one, read at the panel's
/// size with no more, only under never or always, whose choice at the thumbnails' sizes
/// needs no size; or its stored size, `None` where there is none, read or recorded by a
/// render of the photo with no edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EmbeddedRead {
    #[default]
    Unread,
    Present,
    Sized(Option<(u32, u32)>),
}

/// What step 2 read: the raw's metadata and the photo's edit.
pub(crate) struct Read {
    pub metadata: Metadata,
    /// Every operation's defaults for the photo on `metadata`'s image context, which its
    /// tools' defaults read (decision 173), built once here, off the engine thread.
    pub base: Base,
    pub edit: Edit,
    pub hash: Option<[u8; 32]>,
    pub view_only: Option<ViewOnly>,
    /// Whether the photo starts as one never edited, on the Default tone mapper's method
    /// ([`sidecar::starts_unedited`]), asked of its file's reason for viewing only before a
    /// card's, which `view_only` names first.
    pub unedited: bool,
    /// The edit's history ([`sidecar::Loaded::log`]) and its copy's clock vector.
    pub log: Log,
    pub clocks: Vec<Clock>,
    /// The sidecar as text, which a write lays the log on, with the photo's name and
    /// fingerprint.
    pub file: Edits,
    /// The sidecar's size and modified time as read, `None` where there was none, which
    /// the edit writer compares before it writes.
    pub stamp: Option<Stamp>,
    /// The sidecar's size, modified time and hash as read, which a batch's write that
    /// landed as the photo opened is told by.
    pub file_stamp: Option<sidecar::FileStamp>,
}

/// What an open's job runs with, owned, so its body borrows nothing of the engine
/// thread's.
pub(crate) struct Run {
    /// The number of the `Open`.
    pub open: u64,
    pub path: PathBuf,
    /// When the `Open` reached the session, which each stage's time counts from.
    pub started: Instant,
    /// The last `Resize`, whose longer side the embedded picture is read at.
    pub room: Option<(u32, u32)>,
    /// From which size a photo with no edit shows a render of its raw.
    pub raw: RawThumbnails,
    /// The Default tone mapper, the method a photo with no edit renders on (decision 142).
    pub tone_mapper: Method,
    pub load: Load,
    pub cache: Option<Upkeep>,
    /// The session's memo of the photos' fingerprints.
    pub fingerprints: Arc<library::Fingerprints>,
    pub operations: &'static [&'static dyn Operation],
    pub tools: Vec<&'static dyn ProcessingTool>,
    pub retired: &'static [&'static str],
    /// The sidecar as the edit writer reads it once it has written what it was handed.
    pub snapshot: mpsc::Receiver<Vec<Snapshot>>,
    pub decodes: Arc<Decodes>,
    pub inbox: mpsc::Sender<Inbox>,
    pub outbox: Outbox,
    /// Holds the decode, the slot taken, for a test.
    #[cfg(test)]
    pub hold: Option<crate::testing::Hold>,
}

/// The sizes of the rendered thumbnails the cache may hold, largest first.
fn largest_first() -> impl Iterator<Item = u32> {
    library::THUMBNAIL_SIZES.into_iter().rev()
}

/// The open's job (decision 77), with no progress.
pub(crate) fn job(run: Run) -> jobs::Job {
    let description = format!("opening {}", run.path.display());
    // Never equal to another open's, so a newer open of the same photo is never taken for
    // the one it replaces.
    let key = format!("open {}", run.open).into_bytes();
    let mut delivery = Delivery {
        inbox: run.inbox.clone(),
        open: run.open,
        began: false,
        done: false,
    };
    jobs::Job::new("open", description, move |context| {
        delivery.began = true;
        body(&run, context, &mut delivery);
        Ok(())
    })
    .dedup(key)
}

/// What a job hands the engine thread, which says [`Stage::Gone`] as it drops should the
/// job end, or be dropped, before its last stage.
struct Delivery {
    inbox: mpsc::Sender<Inbox>,
    open: u64,
    began: bool,
    done: bool,
}

impl Delivery {
    /// Hands over `stage`; `last` where nothing more follows.
    fn send(&mut self, stage: Stage, last: bool) {
        self.done |= last;
        // An engine that has ended hears nothing.
        let _ = self.inbox.send(Inbox::Open(Box::new(stage)));
    }
}

impl Drop for Delivery {
    fn drop(&mut self) {
        if !self.done {
            let (open, began) = (self.open, self.began);
            let _ = self
                .inbox
                .send(Inbox::Open(Box::new(Stage::Gone { open, began })));
        }
    }
}

/// The milliseconds since `started`.
fn since(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1e3
}

fn body(run: &Run, context: &Context<'_>, delivery: &mut Delivery) {
    let (open, name) = (run.open, file_name(&run.path));
    let cancelled = || context.cancelled();
    // Step 1, the rendered thumbnail; one of the photo with no edit made from the live
    // photo whatever the setting, while its raw is the one it records and it was rendered
    // on the Default tone mapper's method; one the rule made only where the setting shows
    // it at the panel's size, decided from the raw's facts it records, else after the
    // embedded picture where that depends on its size.
    let room = run.room.unwrap_or((u32::MAX, u32::MAX));
    let stamp = library::raw_stamp(&run.path);
    // The fingerprint first, which step 1's slots are keyed by and step 2's file names
    // the photo by: through the memo, or read alone for a raw with no stamp, as one
    // modified before 1970 has, which the memo cannot tell from another. Read even for a
    // cloud file not on the disk, which the memo refuses otherwise, since the person asked
    // for the photo and its decode reads it anyway (decision 53).
    let fingerprint = match stamp {
        Some(stamp) => {
            let asked = library::RawState {
                stamp: Some(stamp),
                local: true,
            };
            run.fingerprints.get(&run.path, &asked)
        }
        None => sidecar::read_fingerprint(&run.path).ok(),
    };
    let rendered =
        (run.cache.as_ref().zip(fingerprint.as_deref())).and_then(|(cache, fingerprint)| {
            let copy = library::thumbnail_copy(&run.path);
            rendered(cache, fingerprint, copy.as_deref())
        });
    if cancelled() {
        return;
    }
    let method = run.tone_mapper.id();
    let recorded = |version: &[u8]| {
        (stamp.as_ref()).and_then(|stamp| library::unaltered_facts(version, stamp, method))
    };
    let mut embedded_read = EmbeddedRead::Unread;
    let (rendered, unaltered) = match rendered {
        Some((version, picture)) if run.raw.renders_at(room) => {
            if let Some((facts, _)) = recorded(&version) {
                embedded_read = EmbeddedRead::Sized(facts.embedded);
            }
            (Some(picture), None)
        }
        Some((version, picture)) if library::rendered_unaltered(&version) => {
            match recorded(&version) {
                Some((facts, Origin::Opened)) => {
                    embedded_read = EmbeddedRead::Sized(facts.embedded);
                    (Some(picture), None)
                }
                Some((facts, Origin::Rule)) => {
                    embedded_read = EmbeddedRead::Sized(facts.embedded);
                    (run.raw.shows_render(room, &facts).then_some(picture), None)
                }
                None => (None, Some(picture)),
            }
        }
        rendered => (rendered.map(|(_, picture)| picture), None),
    };
    let sent_rendered = rendered.is_some();
    if let Some(picture) = rendered {
        preview(run, &name, Some(picture), PreviewSource::Rendered);
    }
    // Step 2, the metadata, the EXIF and the sidecar.
    let file = match (run.load)(&run.path) {
        Ok(file) => file,
        Err(error) => {
            delivery.send(
                Stage::Read {
                    open,
                    read: Err(error),
                },
                true,
            );
            return;
        }
    };
    // What darktable's raw-thumbnail rule reads of the raw beside its embedded picture.
    let mut raw = (0, 0);
    let mut phase_one = false;
    let read = file.metadata().and_then(|metadata| {
        raw = (metadata.sensor.width, metadata.sensor.height);
        phase_one = library::RawFacts::phase_one(&metadata.camera);
        edit(run, context, metadata, fingerprint.as_deref()).map(Box::new)
    });
    if cancelled() {
        return;
    }
    let failed = read.is_err();
    delivery.send(Stage::Read { open, read }, failed);
    if failed {
        return;
    }
    // Step 3, the embedded picture, where no rendered one was sent, or the render it is
    // smaller than: its stored size read, from the same decode, where step 1 found no
    // record of it and the choice may depend on it: a render of the photo with no edit
    // waiting on it, or a setting but never and always, whose choice at the thumbnails'
    // sizes needs no size.
    if !sent_rendered {
        let by_size = !matches!(run.raw, RawThumbnails::Never | RawThumbnails::Always);
        let sized = embedded_read == EmbeddedRead::Unread && (unaltered.is_some() || by_size);
        let (picture, embedded) = file.preview(room.0.max(room.1), sized);
        if cancelled() {
            return;
        }
        embedded_read = match (embedded_read, sized, &picture) {
            (EmbeddedRead::Sized(recorded), ..) => EmbeddedRead::Sized(recorded),
            (_, true, _) | (_, false, None) => EmbeddedRead::Sized(embedded),
            (_, false, Some(_)) => EmbeddedRead::Present,
        };
        let facts = library::RawFacts {
            embedded,
            raw,
            phase_one,
        };
        match unaltered {
            Some(render) if run.raw.shows_render(room, &facts) => {
                preview(run, &name, Some(render), PreviewSource::Rendered);
            }
            _ => preview(run, &name, picture, PreviewSource::Embedded),
        }
    }
    // Step 4, the decode, one at a time.
    let Ok(turn) = run.decodes.take(context) else {
        return;
    };
    // Handed the slot as its cancel came: it decodes nothing, and the slot goes on to the
    // next as the turn drops.
    if cancelled() {
        return;
    }
    let embedded = embedded_read;
    delivery.send(
        Stage::Decoding {
            open,
            embedded,
            stamp,
            fingerprint,
        },
        false,
    );
    #[cfg(test)]
    if let Some(hold) = &run.hold {
        hold.wait();
    }
    let began = since(run.started);
    let decoded = file.decode();
    let ended = since(run.started);
    drop(turn);
    tracing::debug!(target: "perf", "open {name}: decode, {began:.0} to {ended:.0} ms");
    // A cancelled open's mosaic is dropped, never uploaded.
    if cancelled() {
        return;
    }
    let decoded = decoded.map(Box::new);
    delivery.send(Stage::Decoded { open, decoded }, true);
}

/// Sends the open's picture.
fn preview(run: &Run, name: &str, picture: Option<Thumbnail>, source: PreviewSource) {
    let ms = since(run.started);
    let what = match (&picture, source) {
        (None, _) => "none".to_owned(),
        (Some(p), PreviewSource::Rendered) => format!("rendered {}×{}", p.width, p.height),
        (Some(p), PreviewSource::Embedded) => format!("embedded {}×{}", p.width, p.height),
    };
    tracing::debug!(target: "perf", "open {name}: picture {what}, at {ms:.0} ms");
    run.outbox.send(Event::OpenPreview(OpenPreview {
        open: run.open,
        picture,
        source,
    }));
}

/// The largest of the rendered thumbnails the cache holds of the photo of `fingerprint` and
/// `copy`, stale or not, with its version; none where it holds none or one that cannot be
/// read.
fn rendered(cache: &Upkeep, fingerprint: &str, copy: Option<&str>) -> Option<(Vec<u8>, Thumbnail)> {
    largest_first().find_map(|size| {
        let slot = library::thumbnail_slot(fingerprint, copy, size);
        let (version, jpeg) = cache.cache().read_any(THUMBNAILS, &slot).ok()??;
        if !version.starts_with(library::RENDERED) {
            return None;
        }
        let picture = apertrust_raw::read_jpeg(&jpeg).ok()?;
        let picture = Thumbnail {
            width: picture.width,
            height: picture.height,
            pixels: picture.pixels.into(),
        };
        Some((version, picture))
    })
}

/// The photo's edit, from its sidecar as the edit writer reads it once it has written what
/// it was handed of it, clamped as an opened edit is, with its history, whether it opens for
/// viewing only, its bytes' hash and the file's stamp, and the photo's name and fingerprint
/// for the file, the fingerprint the one step 1 read: no edit, history, hash or stamp for a
/// photo never edited. `metadata`, the raw's, is what the edit is clamped on. A photo on a
/// camera card opens for viewing only, whatever its edit holds (decision 85).
fn edit(
    run: &Run,
    context: &Context<'_>,
    metadata: Metadata,
    fingerprint: Option<&str>,
) -> Result<Read, SessionError> {
    let sidecar = sidecar::path_for(&run.path);
    let snapshot = context
        .wait(&run.snapshot)
        .map_err(|_| SessionError::Stopped)?
        .pop();
    let modified = snapshot.as_ref().and_then(Snapshot::changed);
    let stamp = snapshot.as_ref().and_then(Snapshot::stamp);
    let file_stamp = snapshot.as_ref().and_then(Snapshot::file_stamp);
    let card = ViewOnly::on_card(&run.path);
    if let Some(card) = &card {
        tracing::debug!(target: "pipe", "view only: {}, {card}", file_name(&run.path));
    }
    let base = Base::new(run.operations, &metadata.image);
    let mut read = Read {
        metadata,
        base,
        edit: Edit::default(),
        hash: None,
        view_only: card.clone(),
        unedited: sidecar::starts_unedited(&Log::default(), card.as_ref()),
        log: Log::default(),
        clocks: Vec::new(),
        file: Edits::new(""),
        stamp,
        file_stamp,
    };
    // What the file names the photo by: its name, and its fingerprint (decision 53).
    let identify = |file: &mut Edits| {
        file.photo = Some(file_name(&run.path).into_owned());
        if let Some(fingerprint) = fingerprint {
            file.fingerprint = Some(fingerprint.to_owned());
        }
    };
    let xml = match snapshot.map(Snapshot::xml) {
        Some(Ok(Some(xml))) => xml,
        Some(Ok(None)) | None => {
            identify(&mut read.file);
            // darktable's rating, labels, metadata fields and version name, while the photo
            // has no `.apxmp` (decision 110), copied in at its first write.
            if let Err(error) = apertrust_library::darktable::copy_in(&run.path, &mut read.file) {
                let name = apertrust_library::darktable::path_for(&run.path);
                tracing::warn!(target: "pipe", "cannot read {}: {error}", name.display());
            }
            return Ok(read);
        }
        Some(Err(error)) => {
            return Err(SessionError::Sidecar(sidecar::SidecarError::from(error)));
        }
    };
    tracing::debug!(target: "pipe", "read {}", file_name(&sidecar));
    let start = std::time::Instant::now();
    let loaded = sidecar::from_xml_at(&xml, modified, run.operations, &run.tools, run.retired)?;
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let steps = loaded.log.steps().len();
    tracing::debug!(target: "perf", "read {}: {steps} steps in {ms:.1} ms", file_name(&sidecar));
    for warning in &loaded.warnings {
        tracing::warn!(target: "pipe", "{}: {warning}", sidecar.display());
    }
    for problem in &loaded.problems {
        tracing::warn!(target: "pipe", "{}: {problem}", sidecar.display());
    }
    let view_only = loaded.view_only();
    if let Some(view_only) = &view_only {
        let (name, by) = (file_name(&sidecar), sidecar::writer(&view_only.build));
        tracing::warn!(target: "pipe", "view only: {name}, by {by}");
    }
    // The file's reason decides its edit, a newer build's or a problem keeping what was
    // read; a card's alone leaves a photo with no step unedited (decision 142).
    let unedited = sidecar::starts_unedited(&loaded.log, view_only.as_ref().or(card.as_ref()));
    // A card's first: nothing but Import is written on it, a Discard History included.
    let view_only = card.or(view_only);
    read.clocks = loaded.clocks().to_vec();
    let sidecar::Loaded {
        mut edit,
        log,
        mut file,
        ..
    } = loaded;
    // A number outside the range its tool's values give, as only a hand-written file
    // holds, is clamped as it is read (decisions 21 and 30), and the tools are redrawn as
    // darktable's `gui_update` redraws its modules as the photo opens, White balance's
    // from image area becoming what its coefficients match; an edit open for viewing only
    // is redrawn alone, in the session, which never writes it. Both are a change not yet a
    // step, nothing written.
    let image = &read.metadata.image;
    if view_only.is_none() {
        super::history::as_read(&mut edit, &run.tools, image, &read.base);
        identify(&mut file);
    } else {
        edit.redraw(&run.tools, image, &read.base);
    }
    Ok(Read {
        edit,
        // A file holding fields alone, a photo only rated, is no edit (decision 110).
        hash: Some(library::edit_hash(xml.as_bytes())).filter(|hash| *hash != library::UNALTERED),
        view_only,
        unedited,
        log,
        file,
        ..read
    })
}

impl Engine {
    /// [`Command::Open`], numbered `open`, which reached the session `at` (decision 77): the
    /// photo before it saved and closed, the open before it cancelled, and this one's job
    /// added, which reads the photo on a worker and hands the engine thread what it read
    /// ([`Self::take_stage`]).
    ///
    /// [`Command::Open`]: super::Command::Open
    pub(super) fn open(&mut self, path: PathBuf, open: u64, at: Instant) -> Vec<Event> {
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
            raw: self.thumbnails.raw,
            tone_mapper: self.tone_mapper,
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
            hold: self.seams.decode.take(),
        };
        self.jobs
            .add(open, Queue::SystemForeground, |_| open::job(run))
    }

    /// What an open's job read (decision 77), for the open under way alone: an older
    /// open's, and one whose photo has closed, is dropped. Its metadata and sidecar install
    /// the photo, not yet live, and send `Opened` and its values; the decode's start
    /// compiles its kernels; its mosaic is uploaded, and the values, live, and the first
    /// frame follow. A failure closes the photo and fails the open.
    pub(super) fn take_stage(&mut self, stage: Stage) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(opening) = (self.opening.as_ref()).filter(|o| o.open == stage.open()) else {
            return events;
        };
        let (open, started, path) = (opening.open, opening.started, opening.path.clone());
        let name = file_name(&path);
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
                    photo.raw.embedded = embedded;
                    photo.raw.stamp = stamp;
                    photo.raw.fingerprint = fingerprint;
                }
                #[cfg(test)]
                self.seams.decoding.push(open);
                self.compile(&name);
                None
            }
            Stage::Decoded {
                decoded: Ok(decoded),
                ..
            } => {
                #[cfg(test)]
                self.seams.uploaded.push(open);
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
            mut metadata,
            base: photo_base,
            hash,
            edit,
            view_only,
            unedited,
            log,
            clocks,
            file,
            stamp,
            file_stamp,
        } = read;
        // Planned with the warp interpolator setting's choice (decision 123).
        metadata.image.warp_interpolator = self.warp_interpolator;
        let fields = (file.copies.first()).map_or_else(Vec::new, |copy| copy.fields.clone());
        let opened = file_stamp.map(|stamp| (stamp, fields));
        // What the file holds, which the first write compares: the default steps a photo
        // with no history is given are not in it until the first change writes them.
        let base = history::Base::of(&log, &clocks);
        // A photo open for viewing only takes no change, so it is given no default steps.
        let defaults = match view_only {
            None => self.defaults(),
            Some(_) => crate::history::Defaults::default(),
        };
        let mut history = history::PhotoHistory::read(log, clocks, &defaults);
        history.set_reader(&self.tools, &metadata.image, &photo_base);
        // A photo with no history starts on what its default steps hold: Dynamic range on
        // the Default tone mapper's method (decision 142); one open for viewing only, given
        // none, as on a card, on that method too.
        let edit = match (unedited, &view_only) {
            (true, None) => history.stepped().clone(),
            (true, Some(_)) => Edit::unedited(self.tone_mapper),
            (false, _) => edit,
        };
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
        let options = listed_options(&self.tools, &image, &photo_base);
        let rows = photo_rows(&self.tools, &image);
        // Its saves are the ones its thumbnail waits for, and the file as read is what the
        // first compares.
        self.writer
            .watch(Some((&sidecar::path_for(&path), stamp, base)));
        self.open = Some(Open {
            sidecar: save::Sidecar::read(&path, file, opened),
            thumbnail: thumbnail::rendered::Live::opened(hash, self.tone_mapper),
            image,
            base: photo_base,
            raw: Raw {
                input: None,
                sensor: metadata.sensor,
                shot: metadata.shot,
                phase_one,
                embedded: EmbeddedRead::Unread,
                stamp: None,
                fingerprint: None,
            },
            placed: view::Placed::new([photo.width, photo.height]),
            viewport: render::Viewport::default(),
            edit,
            view_only,
            photo: photo.clone(),
            failed: values::Failed::default(),
            noted: notes::Logged::default(),
            off_lists: values::OffLists::default(),
            options,
            rows,
            held: Held::default(),
            gesture: None,
            history,
            memories: BTreeMap::new(),
            hidden: BTreeSet::new(),
            photo_mode: self.photo_mode_view(),
            view: None,
            histogram: render::Histogram::default(),
        });
        // darktable's panel memory as the photo loads, then as it is first drawn.
        if let Some(open) = &mut self.open {
            open.remember(&self.tools, Moment::Opened, None);
            open.remember(&self.tools, Moment::Redrawn, None);
            // The view carried in is placed as it is: a photo shown in another orientation
            // than the one before is no turn.
            open.placed.oriented = open.orientation();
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
        let live = open.live_image();
        let bound = edit::instances_over(
            &open.shown(),
            self.operations,
            &self.tools,
            &live,
            &open.base,
        );
        let pipe = Pipe::Viewport { width, height };
        let limits = viewport_limits(&self.limits, [width, height], &open.raw.sensor);
        let planned = pipeline::plan(&bound.instances, &live, open.raw.sensor, pipe, &limits);
        let Ok(plan) = planned else {
            return;
        };
        let compiled = pollster::block_on(pipeline::compile(&self.gpu, &plan, &mut self.kernels));
        let ms = start.elapsed().as_secs_f64() * 1e3;
        match compiled {
            Ok(count) => {
                #[cfg(test)]
                {
                    self.seams.compiled += count;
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
        let (mut metadata, mosaic) = decoded;
        // As the metadata's was, so the two differ only in what the decode reads.
        metadata.image.warp_interpolator = self.warp_interpolator;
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
            // The operations' defaults read the image context too (decision 173).
            photo.base = Base::new(self.operations, &metadata.image);
            photo.options = listed_options(&self.tools, &metadata.image, &photo.base);
            photo.rows = photo_rows(&self.tools, &metadata.image);
            photo.off_lists = values::OffLists::default();
            photo.image = metadata.image;
            photo.photo.width = photo.image.width;
            photo.photo.height = photo.image.height;
            *photo.photo.image = photo.image.clone();
            // Clamped again to the ranges the decode's context gives and redrawn, as an
            // opened edit is; one open for viewing only redrawn alone.
            photo
                .history
                .set_reader(&self.tools, &photo.image, &photo.base);
            if photo.view_only.is_none() {
                history::as_read(&mut photo.edit, &self.tools, &photo.image, &photo.base);
            } else {
                photo.edit.redraw(&self.tools, &photo.image, &photo.base);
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
        photo.raw.sensor = input.desc();
        photo.raw.shot = metadata.shot;
        // The orientation it goes live in, the decode's own where it differs: no turn.
        photo.placed.oriented = photo.orientation();
        photo.raw.input = Some(input);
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
        self.view.answer(&rendered, events, facts);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        // A photo opened with no edit: its thumbnail waits for a dwell from its first frame
        // drawn, this one or the first after a `Resize`.
        let unedited = (self.open.as_ref())
            .is_some_and(|open| open.thumbnail.through.is_none() && self.renders_unedited(open));
        if let Some(open) = &mut self.open {
            open.thumbnail.unedited = unedited;
        }
        let at = started.elapsed().as_secs_f64() * 1e3;
        tracing::debug!(target: "perf", "open {name}: live, at {at:.0} ms");
        Ok(())
    }
}

/// A test's synthetic raws, read as files are: the engine's tests', and its clients' through
/// [`super::testing`].
#[cfg(any(test, feature = "testing"))]
pub(crate) mod testing {
    use super::*;

    /// What a test's synthetic photo gives for its path: its metadata and its mosaic.
    pub(crate) type Develop = fn(&Path) -> Result<(Metadata, Mosaic), SessionError>;

    /// The raws `develop` gives, whatever the path: the metadata read the decode's, an
    /// embedded picture only for a raw called `embedded.ARW`, 64 × 48 pixels made no larger
    /// than the longer side asked, a decode that fails for one called
    /// `undecodable.ARW`, whose metadata reads, one whose decode reads a bias of −⅔ EV
    /// the metadata missed for one called `rebias.ARW`, and one whose decode reads the
    /// EXIF orientation 6, a quarter turn, the metadata missed for one called
    /// `reoriented.ARW`.
    pub(crate) fn loading(develop: Develop) -> Load {
        Arc::new(move |path: &Path| {
            Ok(Box::new(Synthetic {
                path: path.to_owned(),
                develop,
            }) as Box<dyn RawFile>)
        })
    }

    /// `image`'s photo on a mosaic of `width` × `height` photosites holding `values`.
    pub(crate) fn photo(
        image: ImageContext,
        [width, height]: [u32; 2],
        values: Vec<u16>,
    ) -> (Metadata, Mosaic) {
        let metadata = Metadata {
            camera: "Synthetic".to_owned(),
            image,
            sensor: ImageDesc::new(width, height, Format::Mosaic16),
            shot: Shot::default(),
            exif: Box::default(),
            format: "ARW".to_owned(),
            file_size: u64::from(width * height) * 2,
        };
        let mosaic = Mosaic {
            width,
            height,
            values,
        };
        (metadata, mosaic)
    }

    struct Synthetic {
        path: PathBuf,
        develop: Develop,
    }

    impl RawFile for Synthetic {
        fn metadata(&self) -> Result<Metadata, SessionError> {
            (self.develop)(&self.path).map(|(metadata, _)| metadata)
        }

        fn preview(&self, longest: u32, sized: bool) -> (Option<Thumbnail>, Option<(u32, u32)>) {
            if !self.path.ends_with("embedded.ARW") {
                return (None, None);
            }
            let width = longest.min(64);
            let height = width * 3 / 4;
            let pixels = vec![200; (width * height * 4) as usize];
            let picture = Thumbnail {
                width,
                height,
                pixels: pixels.into(),
            };
            (Some(picture), sized.then_some((64, 48)))
        }

        fn decode(&self) -> Result<(Metadata, Mosaic), SessionError> {
            if self.path.ends_with("undecodable.ARW") {
                let error = apertrust_raw::Error::Decode("a test's undecodable raw".to_owned());
                return Err(error.into());
            }
            let (mut metadata, mosaic) = (self.develop)(&self.path)?;
            if let (true, Some(camera)) = (
                self.path.ends_with("rebias.ARW"),
                &mut metadata.image.camera,
            ) {
                camera.exposure_bias = -2.0 / 3.0;
            }
            if let (true, Some(camera)) = (
                self.path.ends_with("reoriented.ARW"),
                &mut metadata.image.camera,
            ) {
                camera.orientation = 6;
            }
            Ok((metadata, mosaic))
        }
    }
}
