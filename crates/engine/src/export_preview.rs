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

//! The Export dialog's feedback from the session (decision 56; `docs/engine.md`, Export
//! jobs; `docs/gui.md`, The Export dialog, Feedback): [`crate::session::Command::PreviewExport`]
//! and its answer, [`ExportPreview`], sent as [`crate::session::Event::ExportPreview`].
//!
//! A `UserForeground` job with no progress, on a job worker and never on the engine
//! thread, since a NAS can take seconds to say which files exist. The session cancels the
//! preview before it when a new one comes, so a pattern typed letter by letter queues no
//! stale work, and a preview that was cancelled sends nothing. It reports, for the photos
//! and settings given:
//!
//! - **each photo's name** as the export would write it, with the sequence rule
//!   (`_$(SEQUENCE)` added where several photos have a path with no variable) and what On
//!   conflict would do with a file already there ([`Disk::foresee`]), counting the files
//!   the photos before it take, as the export writes them one after the other;
//! - **the pattern's errors** (D8) and **the variables with no value here** (D7);
//! - **the active photo's output size**, the open photo's, which is the one whose extent
//!   is in memory;
//! - **the folders' preflight**, whether each can be made or written, without making it,
//!   each asked before anything else looks in it, within 2 s unless it is on a disk known
//!   to be local ([`volumes::ask_folder`]): one that does not answer, as on a share that
//!   hangs, is [`Blocked::NotAnswering`], and its photos' names are the path's, guesses,
//!   nothing looked up in it. A folder in a camera card's `DCIM`, once it has answered, is
//!   [`Blocked::Card`]: Apertrust writes nothing among a camera's photos (decision 85). The
//!   rest of the card is not.
//!
//! It writes nothing and makes nothing. It decodes no image: a name that uses the shooting
//! data reads it with `apertrust_raw::read_exif_file`, the metadata alone, and one that
//! uses the copy's fields, name or count reads the photo's sidecar, its `.apxmp` or else
//! darktable's `.xmp`, the open photo's as the session holds them, each only when the
//! pattern uses any (a probe expands it with and without such values to see). What
//! only a decode gives, the camera's name as the decoder reads it, the ISO, the exposure
//! bias and the image's sizes, is known for the open photo and empty for the others, whose
//! names then say they are not exact ([`PhotoName::exact`]) if the pattern uses them.

use std::cell::LazyCell;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use apertrust_base::wire::Id;
use apertrust_export::disk::{self, Claimed, Disk, Foreseen};
pub use apertrust_export::disk::{Action, Blocked, Preflight, Why};
use apertrust_export::variables::{
    DateTime, Field, Metadata, Pattern, PatternError, Size, Unavailable, Values,
};
use apertrust_export::{ExportSettings, Places};
use apertrust_library::import::source;
use apertrust_library::volumes::{self, Mount};
use apertrust_plugin::{ImageContext, ImageDesc, Operation};
use apertrust_tools::ProcessingTool;
use serde::{Deserialize, Serialize};

use crate::edit::{self, Edit};
use crate::export_job::{self, Live, SizeError};
use crate::jobs::Job;
use crate::names::{self, CopyFields, Shot, Sizes};
use crate::pipeline::{Limits, PlanError};
use crate::session::{Event, Outbox};
use crate::sidecar;

/// What the Export dialog shows under its rows, for the latest settings and photos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPreview {
    /// What stops the path (D8), shown at the field; no names then.
    pub problem: Option<PathProblem>,
    /// Several photos and no variable in the path: darktable's rule added `_$(SEQUENCE)`.
    pub sequence_added: bool,
    /// The variables the path holds that have no value here, and why (D7).
    pub not_here: Vec<Unavailable>,
    /// One for each photo, in the order given.
    pub names: Vec<PhotoName>,
    /// The open photo's size, if it is among the photos; none otherwise, since another
    /// photo's needs a decode.
    pub size: Option<ActiveSize>,
    /// Each folder the files go to, once, in the order they come.
    pub folders: Vec<FolderCheck>,
}

/// What stops the path before any photo (D8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum PathProblem {
    /// The path is empty.
    Empty,
    /// An unknown variable, one not closed, a character that is no operation, or variables
    /// nested too deep, each with its place in the path as written.
    Pattern(PatternError),
}

/// One photo's file as the export would write it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoName {
    /// The raw.
    pub source: PathBuf,
    /// Whether the name is the export's own. It is not where the path uses a value only a
    /// decode gives (the camera's name as the decoder reads it, the ISO, the exposure bias,
    /// the image's sizes) and this is not the open photo: those variables then show as
    /// empty. Nor is it where its folder did not answer ([`Blocked::NotAnswering`]): the
    /// name is then the path's, written as if no file were there.
    pub exact: bool,
    pub fate: Fate,
}

/// What the export does with a photo's file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Fate {
    /// It writes `file`.
    File {
        /// Where the file goes, a number added for Create unique filename included.
        file: PathBuf,
        /// Whether a file is already under the name the path gives, or an earlier photo of
        /// the export takes it.
        exists: bool,
        /// What On conflict does.
        action: Action,
    },
    /// The path expands to no file name for this photo (D8): the export fails it.
    NoName,
}

/// The open photo's output size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveSize {
    pub source: PathBuf,
    pub size: Result<OutputSize, SizeProblem>,
}

/// An export's size, as `apertrust_export::size` computes it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OutputSize {
    /// The photo at full resolution after its geometry.
    pub extent: [u32; 2],
    /// The file's size.
    pub width: u32,
    pub height: u32,
    /// The scale from the photo to the file: 1 at full size, below 1 where it shrinks,
    /// above 1 where it upscales.
    pub scale: f32,
}

/// Why the size stops the export (D8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum SizeProblem {
    /// A side larger than the format's largest.
    TooLarge {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        format: Id,
        largest: u32,
        width: u32,
        height: u32,
    },
    /// The size leaves less than a pixel.
    Empty { width: u32, height: u32 },
    /// The photo's edit does not bind or plan, as a kind the app words; the detail is in
    /// the log.
    Failed(SizeFailure),
}

/// Why the photo's edit gives no size, other than the size itself: what a person can tell
/// apart, the library's own English left in the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum SizeFailure {
    /// The tool `tool`'s values cannot be used: its binding set what its operations refuse.
    Tool {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
    },
    /// The edit asks for a combination of settings a port does not cover yet.
    Unsupported,
    /// An operation lacks what this install should give it (decision 170).
    Unavailable,
    /// Any other planning failure: a fault of Apertrust's, not a thing to change in the
    /// edit.
    Internal,
}

/// A folder the files go to, and whether it can be made or written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderCheck {
    pub folder: PathBuf,
    pub preflight: Preflight,
}

/// What a preview counted, for the line under On conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Photos whose name is already taken.
    pub exist: usize,
    /// Of those, the ones saved with a number added.
    pub numbered: usize,
    /// Of those, the ones that replace the file there.
    pub overwritten: usize,
    /// Of those, the ones left out.
    pub skipped: usize,
    /// Photos the path gives no file name.
    pub unnamed: usize,
    /// Photos whose name is a guess, known only as they are exported: left out of the
    /// counts above, which are then a lower bound.
    pub guessed: usize,
}

impl ExportPreview {
    /// How many photos On conflict touches.
    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for name in &self.names {
            // A guessed name may clash with nothing, or with what it does not: counted apart.
            if !name.exact {
                counts.guessed += 1;
                continue;
            }
            let Fate::File { exists, action, .. } = name.fate else {
                counts.unnamed += 1;
                continue;
            };
            counts.exist += usize::from(exists);
            match action {
                Action::Write => {}
                Action::Number => counts.numbered += 1,
                Action::Overwrite => counts.overwritten += 1,
                Action::Skip(_) => counts.skipped += 1,
            }
        }
        counts
    }
}

/// The open photo as the preview needs it: the parts of [`Live`] that plan its size and
/// fill its variables.
pub(crate) struct Active {
    sidecar: PathBuf,
    edit: Edit,
    image: ImageContext,
    sensor: ImageDesc,
    shot: Shot,
    copy: CopyFields,
    unsaved: bool,
}

impl Active {
    pub(crate) fn of(live: &Live) -> Self {
        Self {
            sidecar: live.sidecar.clone(),
            edit: live.edit.clone(),
            image: live.image.clone(),
            sensor: live.input.desc(),
            shot: live.shot.clone(),
            copy: live.copy.clone(),
            unsaved: live.unsaved,
        }
    }
}

/// What a preview job runs with, owned: its body borrows nothing of the engine thread's.
pub(crate) struct Run {
    pub operations: &'static [&'static dyn Operation],
    pub tools: Vec<&'static dyn ProcessingTool>,
    pub limits: Limits,
    pub photos: Vec<PathBuf>,
    pub settings: ExportSettings,
    pub places: Places,
    /// For the variables, as the export takes it when it starts.
    pub now: DateTime,
    pub build: String,
    pub active: Option<Active>,
    /// The number of the command, which the answer names.
    pub through: u64,
    pub outbox: Outbox,
    /// How each folder's preflight is asked: [`ask`]'s, a test's own in its place.
    pub ask: Ask,
    /// Holds the job before it looks, for a test.
    #[cfg(test)]
    pub hold: Option<crate::testing::Hold>,
}

/// Asks a folder's preflight among the system's mounts, `None` where it does not answer in
/// time.
pub type Ask = Arc<dyn Fn(&Path, Option<&[Mount]>) -> Option<Preflight> + Send + Sync>;

/// The preflight of a folder ([`disk::preflight`]) as a destination is asked
/// ([`volumes::ask_folder`]): here and now on a mount known to be local, however long the
/// disk takes, and anywhere else on a thread of its own within 2 s, `None` where it does not
/// answer in time, as on a share that hangs, or an earlier preview's ask of it has hung past
/// them. A folder that answered is then looked at for a camera card's `DCIM` ([`on_card`]) within
/// the same ask, since that reads metadata up to the mount point.
pub fn ask() -> Ask {
    Arc::new(|folder, mounts| {
        let asked = folder.to_owned();
        volumes::ask_folder(folder, mounts, move || {
            refuse_card(&asked, disk::preflight(&asked))
        })
    })
}

/// A folder an export would write in, inside a camera card's `DCIM`: refused, since Apertrust
/// writes nothing among a camera's photos (decision 85). Its words are the reason the job and
/// the CLI give.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{} is in the DCIM folder of the camera card {card}: choose a folder outside DCIM, or off the card", folder.display())]
pub struct OnCard {
    pub folder: PathBuf,
    /// The card's name ([`source::Card::name`]).
    pub card: String,
}

/// Whether `folder`, as an export would write in it, is inside a camera card's `DCIM`
/// (decision 85), at any depth: the card of [`source::card`] at the nearest folder of its path
/// that exists, since one the export makes has no disk of its own to ask yet, and the path's
/// first part below the card's mount point `DCIM`. The rest of the card, its top and any other
/// folder, is the person's to write in. A card's file system tells `DCIM` from `dcim` or
/// not as it likes, and FAT, which cards use, does not, so the part is compared with no regard
/// to ASCII case: `dcim` is `DCIM`. The path is judged where it leads, step by step as the
/// system follows it (`places`): a symbolic link is followed, and every folder the export
/// would make on its way is judged as well as the last, since making it writes in its
/// parent; the mount point is resolved the same way to compare with them. The one rule for
/// the preview, the job and the CLI. A blocking call that reads metadata up to the mount
/// point, so a caller makes it after the folder has answered ([`ask`]) where one is asked
/// first: a path's fixed folder is. For a path that starts with a variable, the job makes
/// it per photo with no ask before it, just before `Disk::prepare`, which reads the same
/// folders.
pub fn on_card(folder: &Path) -> Option<OnCard> {
    places(folder)?.iter().find_map(|place| {
        Some(OnCard {
            folder: folder.to_owned(),
            card: in_dcim(place)?,
        })
    })
}

/// The name of the card whose `DCIM` holds `place`, a path as [`places`] gives it.
fn in_dcim(place: &Path) -> Option<String> {
    let there = place.ancestors().find(|ancestor| ancestor.exists())?;
    let card = source::card(there)?;
    // The mount point as the system gives it may not be spelled as the resolved path is
    // (Windows' `\\?\` prefix, macOS' `/private` before a temporary folder).
    let mount = card
        .mount
        .canonicalize()
        .unwrap_or_else(|_| card.mount.clone());
    let first = place.strip_prefix(&mount).ok()?.components().next()?;
    let dcim = first
        .as_os_str()
        .to_str()
        .is_some_and(|part| part.eq_ignore_ascii_case(source::DCIM));
    dcim.then(|| card.name())
}

/// The folders an export to `folder` would make, then the one it writes in, each where the
/// system puts it: `folder` made absolute (Windows folds its `..` there, by reading, as its
/// system does), then followed a part at a time from its nearest part that exists. A part
/// that exists is resolved by the system (`canonicalize`), so a link is followed; one that
/// does not is a folder to make, in the folder before it; a `..` steps out of the folder
/// before it, which on Unix the system makes first if it is not there. `None` where no
/// part of it resolves.
fn places(folder: &Path) -> Option<Vec<PathBuf>> {
    let absolute = std::path::absolute(folder).ok()?;
    let (there, mut at) = absolute
        .ancestors()
        .find_map(|ancestor| Some((ancestor, ancestor.canonicalize().ok()?)))?;
    let mut places = Vec::new();
    for part in absolute.strip_prefix(there).ok()?.components() {
        match part {
            Component::Normal(name) => {
                at.push(name);
                match at.canonicalize() {
                    Ok(real) => at = real,
                    Err(_) => places.push(at.clone()),
                }
            }
            Component::ParentDir => {
                at.pop();
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    places.push(at);
    Some(places)
}

/// `answer`, the preflight of `folder`, as it stands unless the folder is in a camera card's
/// `DCIM`: it is then [`Blocked::Card`] at the folder, over any other problem, so a fixed
/// folder there stops the job before any photo.
fn refuse_card(folder: &Path, answer: Preflight) -> Preflight {
    match on_card(folder) {
        Some(OnCard { folder, card }) => Preflight::Blocked {
            at: folder,
            why: Blocked::Card { name: card },
        },
        None => answer,
    }
}

/// The job that previews `run`'s export: no progress, no GPU.
pub(crate) fn job(run: Run) -> Job {
    let description = format!("preview of an export of {} images", run.photos.len());
    Job::new("export preview", description, move |context| {
        #[cfg(test)]
        if let Some(hold) = &run.hold {
            hold.wait();
        }
        // A cancelled preview, or one a newer replaced, sends nothing.
        let Some(preview) = run.preview(|| context.cancelled()) else {
            return Ok(());
        };
        if context.cancelled() {
            return Ok(());
        }
        let event = Event::ExportPreview {
            through: run.through,
            preview: Box::new(preview),
        };
        run.outbox.send(event);
        Ok(())
    })
}

impl Run {
    /// The preview, or `None` where `cancelled` says so, which it asks between photos.
    pub(crate) fn preview(&self, cancelled: impl Fn() -> bool) -> Option<ExportPreview> {
        let settings = &self.settings;
        let total = self.photos.len();
        let extension = settings.format.extension();
        let mut preview = ExportPreview {
            problem: None,
            sequence_added: false,
            not_here: Vec::new(),
            names: Vec::new(),
            size: None,
            folders: Vec::new(),
        };

        // The path as written, so that an error's place is in the person's text and the
        // variables with no value are those it names.
        let typed = match Pattern::parse(&settings.path) {
            Ok(typed) => typed,
            Err(error) => {
                preview.problem = Some(PathProblem::Pattern(error));
                return Some(preview);
            }
        };
        preview.not_here = typed.not_here();
        let names = names::Export::new(
            self.now,
            export_job::largest_size(settings),
            settings.size.upscale,
            &self.build,
            self.places.clone(),
        );
        let disk = match Disk::new(&settings.path, settings.on_conflict, total, names.home()) {
            Ok(disk) => disk,
            Err(disk::Error::Empty) => {
                preview.problem = Some(PathProblem::Empty);
                return Some(preview);
            }
            Err(disk::Error::Pattern(error)) => {
                preview.problem = Some(PathProblem::Pattern(error));
                return Some(preview);
            }
            Err(other) => unreachable!("a path is refused for its pattern alone: {other}"),
        };
        preview.sequence_added = disk.sequence_added();

        // The open photo, whose extent is in memory.
        let active = self.active.as_ref().and_then(|active| {
            let position = self
                .photos
                .iter()
                .position(|p| sidecar::path_for(p) == active.sidecar)?;
            Some((position, active))
        });
        let sized = active.map(|(position, active)| self.size_of(&self.photos[position], active));
        preview.size = sized.as_ref().map(|(size, _)| size.clone());

        // What the path asks of each photo, found by expanding it with and without values.
        let uses = Uses::of(&disk, extension);
        let mut claimed = Claimed::default();
        let mut folders = BTreeSet::new();
        // The folders that did not answer, and the system's mounts, which tell a folder on a
        // local disk, read once as the first folder is asked.
        let mut silent = BTreeSet::new();
        let mounts = LazyCell::new(volumes::mounts);
        for (index, path) in self.photos.iter().enumerate() {
            if cancelled() {
                return None;
            }
            let open = active.filter(|(position, _)| *position == index);
            let exif = if uses.exif {
                read_exif(path)
            } else {
                apertrust_raw::Exif::default()
            };
            let (shot, sizes) = match (open, &sized) {
                (Some((_, active)), Some((_, sizes))) => (active.shot.clone(), *sizes),
                _ => (Shot::default(), UNKNOWN),
            };
            let copy = match open {
                Some((_, active)) => active.copy.clone(),
                None if uses.fields => CopyFields::read(path),
                None => CopyFields::default(),
            };
            let values = names.values_with(path, &shot, index as u32 + 1, sizes, exif, &copy);
            // A name that needs the decode, for a photo that is not the open one, is a guess.
            let mut exact = open.is_some() || !uses.decoded;
            let changed = changed(path, open.map(|(_, active)| active));
            // Its folder is asked first, once: one that does not answer is not looked in.
            let named = disk.name(&values, extension).ok();
            let folder = named.as_deref().map(folder_of);
            if let Some(folder) = &folder
                && folders.insert(folder.clone())
            {
                let preflight = (self.ask)(folder, mounts.as_deref()).unwrap_or_else(|| {
                    silent.insert(folder.clone());
                    Preflight::Blocked {
                        at: folder.clone(),
                        why: Blocked::NotAnswering,
                    }
                });
                preview.folders.push(FolderCheck {
                    folder: folder.clone(),
                    preflight,
                });
            }
            let fate = match (named, folder) {
                // The path's own name, a guess that claims no file, in a folder not looked in.
                (Some(file), Some(folder)) if silent.contains(&folder) => {
                    exact = false;
                    Fate::File {
                        file,
                        exists: false,
                        action: Action::Write,
                    }
                }
                (Some(_), _) => match disk.foresee(&values, extension, changed, &claimed) {
                    Ok(Foreseen {
                        path: file,
                        exists,
                        action,
                    }) => {
                        // Only a name that is exact claims its file: a guessed one would
                        // make a false clash for the photos after it, and the counts stay
                        // a lower bound.
                        if exact && !matches!(action, Action::Skip(_)) {
                            claimed.insert(&file);
                        }
                        Fate::File {
                            file,
                            exists,
                            action,
                        }
                    }
                    Err(_) => Fate::NoName,
                },
                (None, _) => Fate::NoName,
            };
            preview.names.push(PhotoName {
                source: path.clone(),
                exact,
                fate,
            });
        }
        Some(preview)
    }

    /// The open photo's size, and the sizes its variables read: its image's, and its
    /// extent after every geometry.
    fn size_of(&self, source: &Path, active: &Active) -> (ActiveSize, Sizes) {
        let size = |width, height| Size { width, height };
        let mut sizes = Sizes {
            sensor: size(active.sensor.width, active.sensor.height),
            developed: size(active.image.width, active.image.height),
            crop: size(active.image.width, active.image.height),
        };
        let settings = &self.settings;
        let bound = edit::instances(&active.edit, self.operations, &self.tools, &active.image);
        // The first tool that failed, as `Bound::all` takes it, but as its id and its error,
        // not the edit error `all` wraps them in: only a binding makes one.
        let result = match bound.failed.first() {
            Some((tool, error)) => {
                tracing::warn!(target: "pipe", "export size: the tool {tool} failed: {error}");
                Err(SizeProblem::Failed(SizeFailure::Tool { tool }))
            }
            None => export_job::size(
                &settings.size,
                &settings.format,
                &bound.instances,
                &active.image,
                active.sensor,
                &self.limits,
            )
            .map(|(resample, extent)| {
                sizes.crop = size(extent[0], extent[1]);
                let [width, height] = resample.map_or(extent, |r| r.output);
                OutputSize {
                    extent,
                    width,
                    height,
                    scale: resample.map_or(1.0, |r| r.scale),
                }
            })
            .map_err(size_problem),
        };
        let active_size = ActiveSize {
            source: source.to_owned(),
            size: result,
        };
        (active_size, sizes)
    }
}

/// Why the size stops the export, D8's message at the field. A failure of the plan or of
/// the size's own arithmetic is classified and logged here, its English text never sent.
fn size_problem(error: SizeError) -> SizeProblem {
    match error {
        SizeError::Size(apertrust_export::Error::TooLarge {
            format,
            largest,
            width,
            height,
        }) => SizeProblem::TooLarge {
            format,
            largest,
            width,
            height,
        },
        SizeError::Size(apertrust_export::Error::Empty { width, height }) => {
            SizeProblem::Empty { width, height }
        }
        SizeError::Plan(error) => {
            tracing::warn!(target: "pipe", "export size: the plan failed: {error}");
            SizeProblem::Failed(plan_failure(&error))
        }
        // The encoder's and the file's errors come at the write, never at the size's
        // arithmetic, which fails only as one of the two above.
        SizeError::Size(
            error @ (apertrust_export::Error::Pixels { .. }
            | apertrust_export::Error::Quality(_)
            | apertrust_export::Error::Compression(_)
            | apertrust_export::Error::Jpeg(_)
            | apertrust_export::Error::Png(_)
            | apertrust_export::Error::Io(_)),
        ) => {
            tracing::warn!(target: "pipe", "export size: {error}");
            SizeProblem::Failed(SizeFailure::Internal)
        }
    }
}

/// The kind of a failed plan. Every variant is named, so a new one is classified here.
fn plan_failure(error: &PlanError) -> SizeFailure {
    match error {
        PlanError::NotPorted(_) => SizeFailure::Unsupported,
        PlanError::Unavailable(_) => SizeFailure::Unavailable,
        PlanError::Param { .. }
        | PlanError::Format { .. }
        | PlanError::Binding { .. }
        | PlanError::Readout { .. }
        | PlanError::Empty { .. }
        | PlanError::TileInput(_)
        | PlanError::TileShape { .. }
        | PlanError::TileRegion { .. }
        | PlanError::Geometry { .. }
        | PlanError::Region { .. }
        | PlanError::Viewport { .. }
        | PlanError::Frozen { .. }
        | PlanError::Detail { .. } => SizeFailure::Internal,
    }
}

/// The sizes of a photo that is not decoded: none.
const UNKNOWN: Sizes = Sizes {
    sensor: Size {
        width: 0,
        height: 0,
    },
    developed: Size {
        width: 0,
        height: 0,
    },
    crop: Size {
        width: 0,
        height: 0,
    },
};

/// The folder `file` is written in: its parent, or the current folder for a file with none.
pub fn folder_of(file: &Path) -> PathBuf {
    let folder = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    folder.unwrap_or(Path::new(".")).to_owned()
}

/// The photo's change time for Overwrite if changed: its edit's file's time, or now for
/// the open photo's edit that is not written yet, none for a photo never edited, as the
/// export takes it (D12). Advisory for the open photo: the sidecar's time is read
/// directly, not in order with the edit writer's pending writes, so a write still queued
/// can make the answer differ from the export's, which decides.
fn changed(path: &Path, active: Option<&Active>) -> Option<SystemTime> {
    if active.is_some_and(|active| active.unsaved) {
        return Some(SystemTime::now());
    }
    std::fs::metadata(sidecar::path_for(path))
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// The photo's shooting data from its file, without decoding the image; none where it
/// cannot be read, as the export reads it.
fn read_exif(path: &Path) -> apertrust_raw::Exif {
    apertrust_raw::read_exif_file(path).unwrap_or_else(|error| {
        tracing::debug!(target: "raw", "{}: no shooting data: {error}", path.display());
        apertrust_raw::Exif::default()
    })
}

/// What the path asks of a photo beyond its file and its place in the export.
struct Uses {
    /// The shooting data its file records.
    exif: bool,
    /// Its copy's fields, name and count, which its sidecar holds.
    fields: bool,
    /// What only a decode gives.
    decoded: bool,
}

impl Uses {
    /// Expands the path for a photo with none of it, and with each filled in with values
    /// no photo has: the path uses what makes a difference. The probe sees a use by a
    /// change in the name, so only an operation that removes exactly the probe's value
    /// (a remove-prefix of "Probe lens") can hide it; any other value still shows.
    fn of(disk: &Disk, extension: &str) -> Self {
        let plain = Values {
            path: "/probe/IMG_0001.ARW".to_owned(),
            sequence: 1,
            ..Values::default()
        };
        let name = |values: &Values| disk.name(values, extension).ok();
        let bare = name(&plain);
        let differs = |fill: fn(&mut Values)| {
            let mut values = plain.clone();
            fill(&mut values);
            name(&values) != bare
        };
        Self {
            exif: differs(|v| {
                let when = DateTime {
                    year: 1999,
                    month: 12,
                    day: 31,
                    hour: 23,
                    minute: 58,
                    second: 57,
                    microsecond: 123_000,
                };
                v.taken = Some(when);
                v.exposure = 1.5;
                v.aperture = 2.8;
                v.focal_length = 85.0;
                v.focus_distance = 3.5;
                v.exposure_program = Some(3);
                v.metering_mode = Some(5);
                v.white_balance = Some(1);
                v.flash = Some(9);
                v.latitude = Some(50.45);
                v.longitude = Some(30.52);
                v.elevation = Some(179.0);
                v.lens = "Probe lens".to_owned();
                v.creator = Some("Probe creator".to_owned());
                v.rights = Some("Probe rights".to_owned());
                v.description = Some("Probe description".to_owned());
                v.crop_factor = 1.5;
            }),
            fields: differs(|v| {
                let text = |text: &str| Some(Field::Text(text.to_owned()));
                v.metadata = Metadata {
                    title: text("Probe title"),
                    description: text("Probe description"),
                    creator: text("Probe creator"),
                    publisher: text("Probe publisher"),
                    rights: text("Probe rights"),
                    notes: text("Probe notes"),
                    preserved_file_name: Some("PROBE.ARW".to_owned()),
                };
                v.version_name = "Probe name".to_owned();
                v.copies = 3;
            }),
            decoded: differs(|v| {
                v.maker = "Probe maker".to_owned();
                v.model = "Probe model".to_owned();
                v.iso = 6400.0;
                v.exposure_bias = Some(-1.5);
                v.sensor = Size {
                    width: 6048,
                    height: 4024,
                };
                v.raw = Size {
                    width: 6000,
                    height: 4000,
                };
                v.crop = Size {
                    width: 5000,
                    height: 3333,
                };
            }),
        }
    }
}

#[cfg(test)]
mod tests;
