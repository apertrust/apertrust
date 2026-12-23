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

//! The library's operations, layer 4 of decision 54: [`LibraryCommand`] and
//! [`LibraryEvent`], what clients send and hear through the session protocol, which the
//! engine's session serves (`Command::Library`, `Event::Library`), the long ones as jobs
//! of its control (decision 57). Plain data, so they can move into the protocol.
//!
//! Built so far: opening a folder ([`open`]), which reports the folder, the camera card it
//! is on, if any, which opens it view-only (decision 85), its subfolders and its photos,
//! each with what its sidecar says, then their capture times, closing it,
//! walking the whole tree under the folder opened for each folder's raw count and
//! subfolders ([`walk`]), listing a subfolder's own subfolders for Collections' tree
//! ([`subfolders`]), and its photos' thumbnails, or those of photos opened alone
//! ([`thumbnail`]), the camera's embedded pictures until Apertrust renders its own; and
//! for Import, its source listed, a card's `DCIM` or a folder ([`list_source`]), and
//! checked against the destination ([`check_source`]), and a card come in counted for its
//! new photos ([`count_card`]); and the sample photos' release looked up
//! ([`look_up_samples`]) and the photos got ([`get_samples`]). The
//! session runs [`open`] and [`thumbnail`] as jobs' bodies and hands each an observer,
//! which turns each [`LibraryEvent`] into its own event, and a cancel closure, the job's;
//! the library knows nothing of the engine or its events (`docs/events.md`, Lower crates
//! report through an observer).
//!
//! Every event names the open it is about by its number, the one the session gave the
//! command that opened the folder, or closed it: a client keeps the number of its latest
//! `Open` or `Close` and drops what an earlier one sends on its way.

use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use apertrust_base::download::Downloader;
pub use apertrust_base::variables::Places;
pub use apertrust_raw::DateTime;
use apertrust_raw::{Exif, RawFile, RawImage};
use serde::{Deserialize, Serialize};

use crate::fields::{Fields, Rating};
pub use crate::import::destination::{Row, Uses};
pub use crate::import::settings::ImportSettings;
pub use crate::import::source::{LeftOut, SourceFailure, SourceFile, Unreadable};
pub use crate::import::{
    Counted, FateCounts, Fix, FolderPreview, ImportCause, ImportEnd, ImportFailure, ImportFate,
    ImportPhotos, ImportPreview, ImportProblem, ImportResult, ImportStep, ImportedPhoto, OnSource,
    PhotoPreview, Problem, SourceShot, SourceState, Trees, Unwritable, check_source, count_card,
    list_source, preview_import, relative_inside, run_import, volumes,
};
use crate::index::{Index, READERS, Sidecar};
use crate::listing::Options;
pub use crate::listing::browser_order;
use crate::samples;
use crate::sidecar::Newer;
pub use crate::thumbnails::{
    EMBEDDED, Fingerprints, Identity, LEVELS, Origin, RENDERED, RawFacts, RawStamp, RawState,
    RawThumbnails, THUMBNAIL_RENDER_VERSION, THUMBNAIL_SIZES, ThumbnailKey, UNALTERED, edit_hash,
    level, raw_stamp, raw_state, rendered_matches, rendered_unaltered, rendered_version,
    thumbnail_copy, thumbnail_key, thumbnail_slot, unaltered_facts, unaltered_version,
};
pub use crate::volumes::{CardChanges, FreeSpace, Volume, card_changes, free_space};
pub use crate::walk::WalkedFolder;

/// How many photos a [`LibraryEvent::Listed`] carries at most.
pub const CHUNK: usize = 256;

/// What the library opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Source {
    /// A folder, in folder mode (decision 47): its photos, not its subfolders'.
    Folder(PathBuf),
    /// Photos opened alone, together, from any folders (`docs/library.md`, One photo), in
    /// the order opened: the collection in place of a folder's. No folder is read, only
    /// each one's sidecar, its rating told as it is read ([`LibraryEvent::PhotoRating`]);
    /// the folder open is closed.
    Photos(Vec<PathBuf>),
}

/// What a client asks of the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum LibraryCommand {
    /// Opens a folder, or photos alone, in place of what is open, whose reading stops.
    /// Opening either opens no photo.
    Open(Source),
    /// Closes the folder open, stopping its reading; answered by
    /// [`LibraryEvent::Closed`].
    Close,
    /// Asks for thumbnails of the open folder's `photos`, each named by its file name, at
    /// most `size` pixels on their longer side, the first the most wanted; answered by a
    /// [`LibraryEvent::Thumbnail`] for each. A new open or a close drops those not yet sent.
    Thumbnails { photos: Vec<String>, size: u32 },
    /// Asks for thumbnails of photos opened alone (`docs/library.md`, One photo), each
    /// named by its path, at most `size` pixels on their longer side, the first the most
    /// wanted; answered by a [`LibraryEvent::PhotoThumbnail`] for each, in the number of
    /// the latest open or close. Only each photo's own file is read, never its folder. A
    /// new open or a close drops those not yet sent.
    PhotoThumbnails { paths: Vec<PathBuf>, size: u32 },
    /// Lists the subfolders of `folder`, one inside the tree of the folder opened, as
    /// Collections opens it: the tree's root is the first folder opened, kept while each
    /// later open lies inside it ([`inside`]). Answered by [`LibraryEvent::SubfoldersOf`].
    /// A new open or a close drops it.
    Subfolders { folder: PathBuf },
    /// From which size a photo with no edit shows a render of its raw rather than the
    /// camera's embedded picture, the engine's setting `library.raw_thumbnails_from`, for
    /// the thumbnails and opening pictures from now on; answered by nothing.
    RawThumbnails(RawThumbnails),
    /// Lists Import's source, the folder `source` (decision 85): where it is on a card, its
    /// root or any folder inside it, the card's `DCIM` whole; else the folder alone, or with
    /// every folder under it where `include_subfolders`, off until the Import tool's toggle
    /// comes. Raws only; nothing is written on the source. Answered in this command's number
    /// by [`LibraryEvent::SourceListed`] chunks, then [`LibraryEvent::SourceTaken`], or by
    /// [`LibraryEvent::SourceFailed`]; then checked against the trees of `base_folder` and
    /// `default_folder`, the patterns of `import.base_folder` and `import.default_folder` as
    /// the settings hold them, expanded from `places`, the client's, since the engine reads
    /// no platform folder: [`LibraryEvent::SourceChecked`], the listing's own check, its
    /// first. The next `ListSource` or a [`CancelListing`](LibraryCommand::CancelListing)
    /// drops it.
    ListSource {
        source: PathBuf,
        include_subfolders: bool,
        base_folder: String,
        default_folder: String,
        places: Places,
    },
    /// Drops the source's listing numbered `listing`, the `ListSource`'s number, as the
    /// Import sheet closes: it sends nothing more. A listing that is not the latest is
    /// dropped already.
    CancelListing { listing: u64 },
    /// Checks the source's listing numbered `listing` again, against the trees of
    /// `base_folder` and `default_folder` expanded from `places`, as Folder changes: its
    /// next check, numbered one past the last, answered by [`LibraryEvent::SourceChecked`]
    /// in the listing's number. It cancels the check still running, which sends nothing
    /// more; one asked while the listing runs is the check the listing ends with. A listing
    /// that is not the latest is not checked.
    CheckSource {
        listing: u64,
        base_folder: String,
        default_folder: String,
        places: Places,
    },
    /// Asks for thumbnails of Import's source's `photos`, files of the latest listing,
    /// numbered `listing`, by their paths relative to the folder listed, the first the
    /// most wanted, at most `size` pixels on their longer side: the camera's embedded
    /// pictures, read whatever folder is open and kept in the disk cache by fingerprint, so
    /// the copies' are there once they land. Answered by a [`LibraryEvent::Thumbnail`] for
    /// each in the listing's number, its `photo` the path asked as text, lossy where it is
    /// not valid Unicode. A path that is absolute or holds a `..` is refused, nothing read;
    /// the next listing or a [`CancelListing`](LibraryCommand::CancelListing) drops those
    /// not yet sent.
    SourceThumbnails {
        listing: u64,
        photos: Vec<PathBuf>,
        size: u32,
    },
    /// Lists the cards and drives mounted, for Import's Source as its sheet opens; answered
    /// by [`LibraryEvent::Volumes`].
    ListVolumes,
    /// Watches for a card coming in (decision 85): the volumes read again every few
    /// seconds, and each card come in, those in already among them, counted for its photos
    /// not imported before, checked against the trees of `base_folder` and
    /// `default_folder` expanded from `places`, as [`LibraryCommand::ListSource`] checks a
    /// listing; answered by [`LibraryEvent::CardIn`] as each count ends and
    /// [`LibraryEvent::CardOut`] as a card goes, with no number. The next `WatchCards`
    /// replaces it, every card in told again and one the watch before knew that is gone by
    /// its first read told out, and
    /// [`StopWatchingCards`](LibraryCommand::StopWatchingCards) ends it.
    WatchCards {
        base_folder: String,
        default_folder: String,
        places: Places,
    },
    /// Stops watching for a card coming in, its counts still running cancelled: nothing
    /// more is told of the cards.
    StopWatchingCards,
    /// Lists the subfolders of `folder`, any place's, for the Import tool's Folders tree, as
    /// [`LibraryCommand::Subfolders`] lists the open folder's, but whatever folder is open,
    /// or none: answered by [`LibraryEvent::SubfoldersOf`] in this command's own number. A
    /// relative `folder`, or one with a `..` in it, is refused. A second ask for the same
    /// folder, or a [`CancelListing`](LibraryCommand::CancelListing), drops it.
    SourceSubfolders { folder: PathBuf },
    /// Works out where each of `photos`, the source's checked photos, would go with
    /// `settings`, and what stands in the way, before anything is copied (decision 85):
    /// answered by [`LibraryEvent::ImportPreview`] in this command's number. The next
    /// `PreviewImport` cancels it, which then sends nothing. Nothing is written or made.
    PreviewImport {
        photos: ImportPhotos,
        settings: ImportSettings,
    },
    /// Copies `photos`, the source's checked photos, into their destination with `settings`
    /// (decision 85): a cancellable job of kind `import`, one photo at a time in the order of
    /// their paths, each whole or not at all, never overwriting a file nor writing on the
    /// source, telling each photo in [`LibraryEvent::Imported`] chunks in this command's
    /// number, its progress and end as the job's.
    Import {
        photos: ImportPhotos,
        settings: ImportSettings,
    },
    /// Looks up the sample photos' release `release`, `samples.release`, names, the build's
    /// where it is none or 0 (decision 129; [`samples::release`]), from its own downloads:
    /// its zip's size and SHA-256, so a client can name the size before it asks. Run off the
    /// session's thread by a job of kind `samples release` with no progress, answered in
    /// this command's number by [`LibraryEvent::SamplesRelease`] or
    /// [`LibraryEvent::SamplesFailed`].
    ///
    /// [`samples::release`]: crate::samples::release
    LookUpSamples { release: Option<u32> },
    /// Gets the sample photos (decision 129) into Apertrust Sample Photos in `parent`, the
    /// client's Pictures folder, the session reading no platform folder: `release`, as a
    /// [`LibraryCommand::LookUpSamples`] answered, its zip's address the session's own from
    /// its number, downloaded, checked against its size and SHA-256 and unpacked by a cancellable job of kind `samples`, its progress the zip's
    /// bytes; the folder there already is answered at once, nothing downloaded, unless
    /// `replace`: then each file of the release is moved over the file of the same path in
    /// that folder, every other file there staying. Answered in this command's number by
    /// [`LibraryEvent::SamplesGot`] or [`LibraryEvent::SamplesFailed`]; a cancel by
    /// nothing.
    GetSamples {
        release: samples::Release,
        parent: PathBuf,
        replace: bool,
    },
}

/// What the library tells a client. `open` is the number of the command it answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum LibraryEvent {
    /// The folder was listed and its sidecars read: its name, the last part of its path,
    /// and the path as asked for. `card` names the camera card it is on, its root or any
    /// folder inside it ([`Card::name`]): such a folder opens view-only, nothing written on
    /// it outside Import (decision 85).
    ///
    /// [`Card::name`]: crate::import::source::Card::name
    Opened {
        open: u64,
        name: String,
        folder: PathBuf,
        #[serde(default)]
        card: Option<String>,
    },
    /// The folder's subfolders, hidden ones left out, as the system's file browser sorts
    /// them; sent once, before the photos, empty where there is none.
    Subfolders { open: u64, names: Vec<String> },
    /// The subfolders of `folder`, as [`LibraryCommand::Subfolders`] asked, in the open
    /// numbered `open`: hidden ones left out, as the system's file browser sorts them,
    /// empty where there is none. `unreadable` says why the folder could not be listed, in
    /// plain words, its `names` empty then: a share that is down a moment is not a folder
    /// with no subfolders.
    SubfoldersOf {
        open: u64,
        folder: PathBuf,
        names: Vec<String>,
        unreadable: Option<String>,
    },
    /// More of the folder's photos, in name order across chunks, at most [`CHUNK`] each;
    /// the last says `done`, and an empty folder sends one, empty and done.
    Listed {
        open: u64,
        photos: Vec<Photo>,
        done: bool,
    },
    /// The folder could not be listed, in plain words: missing, no folder, unreadable, or
    /// gone while it was read. It ends the open, in place of [`Opened`].
    ///
    /// [`Opened`]: LibraryEvent::Opened
    Failed { open: u64, reason: String },
    /// When each photo was taken, sent once after the last [`Listed`] chunk: one time for
    /// each photo listed, in the listing's order, the camera's clock as the raw's EXIF
    /// holds it, `None` where it holds none or cannot be read. A client sorts by the
    /// files' modified times until it comes.
    ///
    /// [`Listed`]: LibraryEvent::Listed
    Taken {
        open: u64,
        times: Vec<Option<DateTime>>,
    },
    /// No folder is open: the answer to [`LibraryCommand::Close`], whose number it names.
    Closed { open: u64 },
    /// A photo's thumbnail at `size`, as [`LibraryCommand::Thumbnails`] asked, naming the
    /// open of its folder: the camera's embedded picture, upright, or `None` where the raw
    /// holds none that can be read. A photo of Import's source, as
    /// [`LibraryCommand::SourceThumbnails`] asked, names its listing, `photo` its path
    /// asked as text, lossy where the path is not valid Unicode, which the listing never
    /// lists.
    Thumbnail {
        open: u64,
        photo: String,
        size: u32,
        image: Option<Thumbnail>,
    },
    /// A thumbnail of a photo opened alone at `size`, as [`LibraryCommand::PhotoThumbnails`]
    /// asked, named by its path as asked, in the number of the latest open or close: what
    /// [`LibraryEvent::Thumbnail`] carries of a folder's photo.
    PhotoThumbnail {
        open: u64,
        path: PathBuf,
        size: u32,
        image: Option<Thumbnail>,
    },
    /// The rating of a photo opened alone, its stars, reject and colour labels, as the
    /// session reads its sidecar once [`Source::Photos`] opens it, in that open's number,
    /// named by its path as given: its `.apxmp`'s, else darktable's `.xmp`'s beside it,
    /// else none, what [`LibraryEvent::Listed`] carries of a folder's photo (decision 110).
    PhotoRating {
        open: u64,
        path: PathBuf,
        rating: Rating,
    },
    /// More folders of the tree under the folder opened, walked breadth first after the
    /// folder's own listing ([`walk`]): each with its raws counted and its subfolders
    /// named, or why it could not be read. `open` is the number of the open that made the
    /// folder the tree's root, which later opens inside the tree keep; the last batch says
    /// `done`. A new root or a close stops it.
    Walked {
        open: u64,
        folders: Vec<WalkedFolder>,
        done: bool,
    },
    /// More of Import's source, as [`LibraryCommand::ListSource`] numbered `open` asked:
    /// `folder`, the folder listed, the card's `DCIM` or the folder, and its raws, each by
    /// its path relative to `folder`, in the order of their paths across chunks, at most
    /// [`CHUNK`] each; the last says `done` and carries what was left out, `left_out`, none
    /// before it.
    SourceListed {
        open: u64,
        folder: PathBuf,
        files: Vec<SourceFile>,
        done: bool,
        left_out: Option<LeftOut>,
    },
    /// When each raw of the source was taken and by which camera, sent once after the last
    /// [`SourceListed`](LibraryEvent::SourceListed) chunk: one for each file, in the
    /// listing's order.
    SourceTaken { open: u64, shots: Vec<SourceShot> },
    /// Import's source could not be listed: not there, no folder, unreadable, or gone
    /// while it was read, a card pulled out, as a code the client words. It ends the
    /// listing.
    SourceFailed { open: u64, failure: SourceFailure },
    /// Whether each photo of the source was imported before, as the check numbered
    /// `check` within the listing numbered `open` tells it from the trees it walked,
    /// `folders`, the trees that did not answer within the bound, as on a share that
    /// hangs, left out and named in `not_answering`: `states`, one for each photo, in the
    /// listing's order, at most [`CHUNK`] a chunk; `checked` photos of `of` so far; the
    /// last says `done`. A client keeps only the latest check's.
    SourceChecked {
        open: u64,
        check: u64,
        folders: Vec<PathBuf>,
        not_answering: Vec<PathBuf>,
        states: Vec<SourceState>,
        checked: usize,
        of: usize,
        done: bool,
    },
    /// The cards and drives mounted a person would import from, in the order the system
    /// lists them, each by its name, a card marked as one, with its free space. It answers
    /// [`LibraryCommand::ListVolumes`] and, as volumes come and go (planned), no command, so
    /// it carries no number: [`LibraryEvent::open`] gives it 0.
    Volumes { volumes: Vec<Volume> },
    /// A card in, as [`LibraryCommand::WatchCards`] watches, with its photos not imported
    /// before counted, `new`, none where every photo on it was: the card at `mount_point`,
    /// by its `name` as [`Volume::name`]. It answers no command, so it carries no number:
    /// [`LibraryEvent::open`] gives it 0.
    CardIn {
        mount_point: PathBuf,
        name: String,
        new: usize,
    },
    /// The card at `mount_point` is gone, as [`LibraryCommand::WatchCards`] watches; told
    /// whether or not its count had ended. With no number, as [`LibraryEvent::CardIn`].
    CardOut { mount_point: PathBuf },
    /// Where each checked photo would go and what stands in the way, as
    /// [`LibraryCommand::PreviewImport`] numbered `open` asked ([`ImportPreview`]). A client
    /// keeps only the latest preview's.
    ImportPreview {
        open: u64,
        preview: Box<ImportPreview>,
    },
    /// More photos of the [`LibraryCommand::Import`] numbered `open` as each ended, in the
    /// order the copy took them: each source photo and its copy, or why it was skipped or
    /// failed.
    Imported {
        open: u64,
        photos: Vec<ImportedPhoto>,
    },
    /// The sample photos' release, as the [`LibraryCommand::LookUpSamples`] numbered `open`
    /// looked it up: its number and its zip's size and SHA-256.
    SamplesRelease {
        open: u64,
        release: samples::Release,
    },
    /// The sample photos are in `folder`, as the [`LibraryCommand::GetSamples`] numbered
    /// `open` asked: got, or there already.
    SamplesGot { open: u64, folder: PathBuf },
    /// The sample photos could not be looked up or got, as the
    /// [`LibraryCommand::LookUpSamples`] or [`LibraryCommand::GetSamples`] numbered `open`
    /// asked, and why.
    SamplesFailed { open: u64, failure: SamplesFailure },
}

/// Why the sample photos could not be got (decision 129), as a client words it: the
/// library's error in plain data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum SamplesFailure {
    /// No connection to the server, after the tries again.
    Connection,
    /// The server answered `status` in place of the file.
    Status { status: u16 },
    /// What arrived is not the release looked up, or a zip that cannot be unpacked: its
    /// size or SHA-256 another, unreadable, an entry that would leave its folder, or not one
    /// folder.
    Damaged,
    /// Release `number`, the build's or the one `samples.release` names, cannot be looked
    /// up: no `SHA256SUMS` or no zip, or no SHA-256 of the zip in its `SHA256SUMS`, or no
    /// size for it.
    Release { number: u32 },
    /// The file or folder at `path` could not be read, written, renamed or removed:
    /// `reason`, the system's words, a full disk say.
    File { path: PathBuf, reason: String },
}

impl SamplesFailure {
    /// Why getting release `number` failed with `error`; none for a cancel, which a client
    /// is not told of.
    pub fn of(error: &samples::Error, number: u32) -> Option<SamplesFailure> {
        use apertrust_base::download::Error as Download;
        let file = |path: &Path, source: &std::io::Error| SamplesFailure::File {
            path: path.to_owned(),
            reason: source.to_string(),
        };
        Some(match error {
            samples::Error::Download(Download::Cancelled) => return None,
            samples::Error::Download(Download::Connection { .. }) => SamplesFailure::Connection,
            samples::Error::Download(Download::Status { status, .. }) => {
                SamplesFailure::Status { status: *status }
            }
            samples::Error::Download(Download::Size { .. } | Download::Checksum { .. })
            | samples::Error::Zip(_)
            | samples::Error::Unsafe { .. }
            | samples::Error::Layout => SamplesFailure::Damaged,
            // A SHA-256 that is no SHA-256, a `SHA256SUMS` too long or a zip with no size:
            // the release's.
            samples::Error::Download(
                Download::Pin { .. } | Download::TooLong { .. } | Download::NoSize { .. },
            )
            | samples::Error::Release { .. } => SamplesFailure::Release { number },
            samples::Error::Download(Download::File { path, source })
            | samples::Error::File { path, source } => file(path, source),
        })
    }
}

impl LibraryEvent {
    /// The number of the command it answers: the open or close it is about, or Import's
    /// listing; 0 for the volumes and the cards, which may answer none.
    pub fn open(&self) -> u64 {
        match *self {
            LibraryEvent::Opened { open, .. }
            | LibraryEvent::Subfolders { open, .. }
            | LibraryEvent::SubfoldersOf { open, .. }
            | LibraryEvent::Listed { open, .. }
            | LibraryEvent::Failed { open, .. }
            | LibraryEvent::Taken { open, .. }
            | LibraryEvent::Closed { open }
            | LibraryEvent::Thumbnail { open, .. }
            | LibraryEvent::PhotoThumbnail { open, .. }
            | LibraryEvent::PhotoRating { open, .. }
            | LibraryEvent::Walked { open, .. }
            | LibraryEvent::SourceListed { open, .. }
            | LibraryEvent::SourceTaken { open, .. }
            | LibraryEvent::SourceFailed { open, .. }
            | LibraryEvent::SourceChecked { open, .. }
            | LibraryEvent::ImportPreview { open, .. }
            | LibraryEvent::Imported { open, .. }
            | LibraryEvent::SamplesRelease { open, .. }
            | LibraryEvent::SamplesGot { open, .. }
            | LibraryEvent::SamplesFailed { open, .. } => open,
            LibraryEvent::Volumes { .. }
            | LibraryEvent::CardIn { .. }
            | LibraryEvent::CardOut { .. } => 0,
        }
    }
}

/// A thumbnail's picture: 8-bit RGBA, rows top to bottom, four bytes a pixel, upright, its
/// pixels shared so that the event's copies cost nothing.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
}

impl fmt::Debug for Thumbnail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The pixels are too many to print.
        write!(f, "Thumbnail({}×{})", self.width, self.height)
    }
}

/// The facts of one photo the Metadata tool describes (decision 110): what one parse of
/// its metadata gives ([`apertrust_raw::RawFile::metadata`]), read when a summary needs
/// them, never with the folder's capture times, which read the EXIF alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    /// Its EXIF; every field unread where it cannot be read.
    pub exif: Exif,
    /// Its ISO by darktable's rule, as the decoder reads it.
    pub iso: Option<f32>,
    /// The size it develops to ([`RawImage::developed_size`]), and the sensor's readout.
    pub size: [u32; 2],
    pub sensor: [u32; 2],
    /// Its format, as `apertrust_raw` names it ("ARW", "DNG").
    pub format: String,
    /// The camera's maker and model as the decoder spells them, for a raw whose EXIF names
    /// none.
    pub make: String,
    pub alias: String,
    /// Its size on disk, in bytes.
    pub file_size: u64,
}

// Its numbers are EXIF's rationals and the decoder's, never NaN.
impl Eq for Shot {}

impl Shot {
    /// The facts of `raw`, read with no pixels, its `exif`, none where it cannot be read,
    /// and its file's size.
    pub fn of(raw: &RawImage, exif: Option<Exif>, file_size: u64) -> Shot {
        let size = raw.developed_size();
        Shot {
            exif: exif.unwrap_or_else(Exif::unread_all),
            iso: raw.iso.filter(|iso| *iso > 0.0),
            size: [size.width, size.height],
            sensor: [raw.width, raw.height],
            format: raw.format.to_owned(),
            make: raw.camera.make.clone(),
            alias: raw.camera.alias.clone(),
            file_size,
        }
    }

    /// The facts of the raw at `path`, from one read of its metadata: a blocking call, made
    /// off the interface thread. None where it cannot be read or its reading panics, and
    /// for a cloud file not on the disk, which is not read ([`raw_state`]).
    pub fn read(path: &Path) -> Option<Shot> {
        if raw_state(path).is_some_and(|state| !state.local) {
            return None;
        }
        #[cfg(any(test, feature = "testing"))]
        crate::testing::read(path);
        panic::catch_unwind(AssertUnwindSafe(|| {
            let file = RawFile::open(path).ok()?;
            let (raw, exif) = file.metadata().ok()?;
            Some(Shot::of(&raw, exif, file.size()))
        }))
        .unwrap_or(None)
    }
}

/// A photo of the open folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Photo {
    /// The raw's file name.
    pub name: String,
    /// The raw's size in bytes.
    pub size: u64,
    /// The raw's modified time, `None` where the system gives none.
    #[serde(default, with = "apertrust_base::wire::system_time::option")]
    pub modified: Option<SystemTime>,
    pub edit: EditState,
    /// Its rating, stars, reject and colour labels: its `.apxmp`'s first copy's, else
    /// darktable's `.xmp`'s, else none (decision 110).
    pub rating: Rating,
    /// Its fields, its first copy's name and how many copies it has, as its rating is read
    /// (decision 110), which a summary of several photos compares.
    pub fields: Arc<Fields>,
}

/// What a photo's sidecar says of its edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum EditState {
    /// No edit: no sidecar, or one with nothing in it.
    None,
    /// An edit this build can change.
    Edited,
    /// An edit a newer Apertrust wrote, which opens for viewing only, and why
    /// (decision 43).
    ViewOnly(Newer),
    /// The sidecar could not be read or is no `.apxmp`: the reason, in plain words.
    Unreadable(String),
}

/// How an [`open`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Every photo was listed, the last chunk saying done, and their capture times sent.
    Listed,
    /// It was cancelled, and sent nothing more: no chunk said done, or no capture times
    /// came after the last.
    Cancelled,
    /// It sent [`LibraryEvent::Failed`].
    Failed,
}

/// Lists the subfolders of `folder`, inside the tree's root `root`, for the open numbered
/// `open`, telling `observer` once with [`LibraryEvent::SubfoldersOf`]: a folders-only
/// listing on the listing's own thread ([`listing::subfolders`]), by its rules for hidden
/// names, names that are not text and links, waited for while `cancel` is asked. A folder
/// that cannot be listed says why. A `folder` outside `root`, relative, or with a `..` in
/// it is refused with a warning and nothing sent, so a client lists only the tree of a
/// folder it opened. A blocking call, made by a job's body; once `cancel` answers true nothing is
/// sent.
///
/// [`listing::subfolders`]: crate::listing::subfolders
pub fn subfolders(
    open: u64,
    root: &Path,
    folder: &Path,
    observer: &(dyn Fn(LibraryEvent) + Send + Sync),
    cancel: &(dyn Fn() -> bool + Sync),
) -> Ended {
    if !inside(root, folder) {
        tracing::warn!(
            "{}: not inside the folder opened, {}; not listed",
            folder.display(),
            root.display()
        );
        return Ended::Failed;
    }
    let (names, unreadable) = match crate::listing::subfolders(folder, cancel) {
        Ok(Some(names)) => (names, None),
        Ok(None) => return Ended::Cancelled,
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    if cancel() {
        return Ended::Cancelled;
    }
    observer(LibraryEvent::SubfoldersOf {
        open,
        folder: folder.to_owned(),
        names,
        unreadable,
    });
    Ended::Listed
}

/// Lists the subfolders of `folder`, a place's, for the Import tool's Folders tree, for the
/// command numbered `open`, as [`subfolders`] lists the open folder's, whatever folder is
/// open: refused, with a warning and nothing sent, only where `folder` is relative or holds
/// a `..`. A blocking call, made by a job's body; once `cancel` answers true nothing is
/// sent.
pub fn source_subfolders(
    open: u64,
    folder: &Path,
    observer: &(dyn Fn(LibraryEvent) + Send + Sync),
    cancel: &(dyn Fn() -> bool + Sync),
) -> Ended {
    subfolders(open, folder, folder, observer, cancel)
}

/// Walks the whole tree under `root`, the folder the open numbered `open` made the tree's
/// root, telling `observer` what it finds as [`LibraryEvent::Walked`] batches
/// ([`walk::walk`](crate::walk::walk)): directory entries alone, breadth first, hidden
/// folders left out and links named but not walked into, a folder that cannot be read recorded as such. A relative
/// `root`, or one with a `..` in it, is refused with a warning and nothing sent. A
/// blocking call, made by a job's body; once `cancel` answers true nothing more is sent.
pub fn walk(
    open: u64,
    root: &Path,
    observer: &(dyn Fn(LibraryEvent) + Send + Sync),
    cancel: &(dyn Fn() -> bool + Sync),
) -> Ended {
    if !inside(root, root) {
        tracing::warn!("{}: no absolute folder; not walked", root.display());
        return Ended::Failed;
    }
    let mut tell = |folders, done| {
        observer(LibraryEvent::Walked {
            open,
            folders,
            done,
        });
        true
    };
    if crate::walk::walk(root, &mut tell, cancel) {
        Ended::Listed
    } else {
        Ended::Cancelled
    }
}

/// Looks up the sample photos' release for the [`LibraryCommand::LookUpSamples`] numbered
/// `open`: the one `setting`, `samples.release`, names, under `downloads`,
/// [`samples::DOWNLOADS`] but in a test ([`samples::release`]), through `downloader`, then
/// tells `observer` [`LibraryEvent::SamplesRelease`], or [`LibraryEvent::SamplesFailed`]
/// with a warning. A blocking call, made by a job's body.
pub fn look_up_samples(
    open: u64,
    downloader: &Downloader,
    downloads: &str,
    setting: Option<u32>,
    observer: &dyn Fn(LibraryEvent),
) {
    let error = match samples::release(downloader, downloads, setting) {
        Ok(release) => return observer(LibraryEvent::SamplesRelease { open, release }),
        Err(error) => error,
    };
    let number = samples::number(setting);
    if let Some(failure) = SamplesFailure::of(&error, number) {
        tracing::warn!("samples: release {number} not looked up: {error}");
        observer(LibraryEvent::SamplesFailed { open, failure });
    }
}

/// Gets the sample photos for the [`LibraryCommand::GetSamples`] numbered `open`:
/// `release`, as looked up, its zip under `downloads`, [`samples::DOWNLOADS`] but in a test,
/// into `parent` through `downloader` ([`samples::get`], `replace` as it takes it),
/// `progress` given the zip's bytes done and its size and `cancel` asked as it downloads,
/// then tells `observer` [`LibraryEvent::SamplesGot`], or [`LibraryEvent::SamplesFailed`]
/// with a warning, nothing for a cancel. A blocking call, made by a job's body.
#[expect(
    clippy::too_many_arguments,
    reason = "the command's number, where the release comes from and goes, and the job's \
              observer, progress and cancel"
)]
pub fn get_samples(
    open: u64,
    downloader: &Downloader,
    downloads: &str,
    release: &samples::Release,
    parent: &Path,
    replace: bool,
    observer: &dyn Fn(LibraryEvent),
    progress: &mut dyn FnMut(u64, u64),
    cancel: &dyn Fn() -> bool,
) {
    let got = samples::get(
        downloader, downloads, release, parent, replace, progress, cancel,
    );
    let error = match got {
        Ok(folder) => return observer(LibraryEvent::SamplesGot { open, folder }),
        Err(error) => error,
    };
    let number = release.number;
    if let Some(failure) = SamplesFailure::of(&error, number) {
        tracing::warn!("samples: release {number} not got: {error}");
        observer(LibraryEvent::SamplesFailed { open, failure });
    }
}

/// Whether `folder` is `root` or a folder inside it, both absolute, with no `..` that could
/// lead out of it.
pub fn inside(root: &Path, folder: &Path) -> bool {
    let up = |path: &Path| {
        path.components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    };
    root.is_absolute()
        && folder.is_absolute()
        && !up(root)
        && !up(folder)
        && folder.starts_with(root)
}

/// Opens `source` for the command numbered `open`, telling `observer` what it finds, in
/// order: [`Opened`](LibraryEvent::Opened), [`Subfolders`](LibraryEvent::Subfolders),
/// the photos in [`Listed`](LibraryEvent::Listed) chunks and their capture times
/// ([`Taken`](LibraryEvent::Taken)), or [`Failed`](LibraryEvent::Failed) in their place.
/// A blocking call, made by a job's body: it lists the folder and reads its sidecars
/// ([`Index::build`]) before it sends anything, the listing telling a folder missing, a
/// file in its place or one that cannot be read, and reads the raws' EXIF once every
/// photo is sent, [`READERS`] at a time, so the photos show before their times are known.
/// `cancel` is asked between calls into the folder and before each event; once it answers
/// true, the call returns and nothing more is sent, without waiting for a call into the
/// folder that has not returned. Photos opened alone send nothing.
pub fn open(
    open: u64,
    source: &Source,
    observer: &(dyn Fn(LibraryEvent) + Send + Sync),
    cancel: &(dyn Fn() -> bool + Sync),
) -> Ended {
    open_in_chunks(open, source, CHUNK, observer, cancel)
}

/// [`open`] with chunks of at most `chunk` photos.
fn open_in_chunks(
    open: u64,
    source: &Source,
    chunk: usize,
    observer: &(dyn Fn(LibraryEvent) + Send + Sync),
    cancel: &(dyn Fn() -> bool + Sync),
) -> Ended {
    // Photos opened alone are listed by no one: nothing is read of them.
    let Source::Folder(folder) = source else {
        return Ended::Listed;
    };
    // Each event is sent only while the open still stands.
    let tell = |event| {
        if cancel() {
            return false;
        }
        observer(event);
        true
    };
    if cancel() {
        return Ended::Cancelled;
    }
    let index = match Index::build(folder, Options::default(), cancel) {
        Ok(index) if !index.cancelled => index,
        Ok(_) => return Ended::Cancelled,
        Err(error) => {
            let reason = error.to_string();
            return if tell(LibraryEvent::Failed { open, reason }) {
                Ended::Failed
            } else {
                Ended::Cancelled
            };
        }
    };
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| folder.display().to_string());
    let card = crate::import::source::card(folder).map(|card| card.name());
    if let Some(card) = &card {
        tracing::debug!(
            "{}: on the camera card {card}, open for viewing only",
            folder.display()
        );
    }
    let opened = LibraryEvent::Opened {
        open,
        name,
        folder: folder.clone(),
        card,
    };
    let subfolders = LibraryEvent::Subfolders {
        open,
        names: index.subfolders,
    };
    if !tell(opened) || !tell(subfolders) {
        return Ended::Cancelled;
    }

    let chunk = chunk.max(1);
    let photos: Vec<Photo> = index.photos.into_iter().map(photo).collect();
    let names: Vec<String> = photos.iter().map(|photo| photo.name.clone()).collect();
    let chunks = photos.len().div_ceil(chunk).max(1);
    let mut photos = photos.into_iter();
    for sent in 1..=chunks {
        let listed = LibraryEvent::Listed {
            open,
            photos: photos.by_ref().take(chunk).collect(),
            done: sent == chunks,
        };
        if !tell(listed) {
            return Ended::Cancelled;
        }
    }
    let Some(times) = capture_times(folder, &names, cancel) else {
        return Ended::Cancelled;
    };
    if !tell(LibraryEvent::Taken { open, times }) {
        return Ended::Cancelled;
    }
    Ended::Listed
}

/// When each of `names`, raws of `folder`, was taken, from their EXIF and not their
/// pixels, each from its start ([`apertrust_raw::read_capture_exif_file`]), read
/// [`READERS`] at a time; `None` once `cancel` answers true. A raw that
/// cannot be read, whose reading panics, or a cloud file not on the disk, which is not
/// read ([`raw_state`]), has no time. How long they took is a `-d perf` line.
fn capture_times(
    folder: &Path,
    names: &[String],
    cancel: &(dyn Fn() -> bool + Sync),
) -> Option<Vec<Option<DateTime>>> {
    let started = Instant::now();
    let paths = names.iter().map(|name| folder.join(name)).collect();
    let (read, stopped) = crate::reads::read(
        paths,
        READERS,
        |path| {
            if raw_state(path).is_some_and(|state| !state.local) {
                return None;
            }
            #[cfg(any(test, feature = "testing"))]
            crate::testing::read(path);
            panic::catch_unwind(AssertUnwindSafe(|| {
                apertrust_raw::read_capture_exif_file(path).ok()?.taken
            }))
            .unwrap_or(None)
        },
        cancel,
    );
    if stopped {
        return None;
    }
    let mut times = vec![None; names.len()];
    for (at, taken) in read {
        times[at] = taken;
    }
    tracing::debug!(
        target: "perf",
        "capture times of {}: {} raws, {} with a time, in {:.1} ms",
        folder.display(),
        names.len(),
        times.iter().flatten().count(),
        started.elapsed().as_secs_f64() * 1e3,
    );
    Some(times)
}

/// Reads the thumbnail of `photo`, a file of `folder`, at most `size` pixels on its longer
/// side, for the open numbered `open`, and tells `observer` as one
/// [`LibraryEvent::Thumbnail`], unless `cancel` answers true by then. A blocking call, made
/// by a job's body. Until Apertrust renders its own, a thumbnail is the camera's embedded
/// picture, shown as darktable shows it; a raw with none, or one that cannot be read, has
/// none, which is told too. A name that is no plain file name reads nothing, nor a cloud
/// file not on the disk ([`raw_state`], decision 53), which has no thumbnail until it is.
pub fn thumbnail(
    open: u64,
    folder: &Path,
    photo: &str,
    size: u32,
    observer: &(dyn Fn(LibraryEvent) + Send + Sync),
    cancel: &(dyn Fn() -> bool + Sync),
) {
    if cancel() {
        return;
    }
    let plain = Path::new(photo).file_name() == Some(std::ffi::OsStr::new(photo));
    let image = plain
        .then(|| folder.join(photo))
        .filter(|path| {
            let local = raw_state(path).is_none_or(|state| state.local);
            if !local {
                tracing::debug!(target: "raw", "no thumbnail of {photo}: not on the disk");
            }
            local
        })
        .and_then(|path| {
            #[cfg(any(test, feature = "testing"))]
            crate::testing::read(&path);
            match apertrust_raw::read_preview_file(&path, size) {
                Ok(preview) => preview,
                Err(error) => {
                    tracing::debug!(target: "raw", "no thumbnail of {photo}: {error}");
                    None
                }
            }
        })
        .map(|preview| Thumbnail {
            width: preview.width,
            height: preview.height,
            pixels: preview.pixels.into(),
        });
    if cancel() {
        return;
    }
    observer(LibraryEvent::Thumbnail {
        open,
        photo: photo.to_owned(),
        size,
        image,
    });
}

/// What a sidecar says of its photo's edit, as a client sees it.
fn edit_state(sidecar: Sidecar) -> EditState {
    match sidecar {
        Sidecar::Read(edit) => match edit.view_only {
            Some(newer) => EditState::ViewOnly(newer),
            None if edit.edited => EditState::Edited,
            None => EditState::None,
        },
        Sidecar::Unreadable(reason) => EditState::Unreadable(reason),
        // An index that was not cancelled has read every sidecar.
        Sidecar::None | Sidecar::NotRead => EditState::None,
    }
}

/// The edit state of the photo whose sidecar is at `path`, read now, as a listing of its
/// folder would read it.
pub fn sidecar_state(path: &Path) -> EditState {
    edit_state(crate::index::read_one(path))
}

/// The edit state, the rating and the fields of `photo`, its sidecar read now, as a
/// listing of its folder would read them: its `.apxmp`'s, else, with none, darktable's
/// `.xmp`'s beside it (decision 110).
pub fn photo_state(photo: &Path) -> (EditState, Rating, Arc<Fields>) {
    let sidecar = crate::index::read_one(&crate::sidecar::path_for(photo));
    let darktable = match &sidecar {
        Sidecar::None => crate::darktable::read_fields(photo).ok().flatten(),
        _ => None,
    };
    let darktable = darktable.as_ref().map(crate::index::darktable);
    let (rating, fields) = crate::index::held(&sidecar, darktable.as_ref());
    (edit_state(sidecar), rating, fields)
}

/// A photo of the index as a client sees it.
fn photo(entry: crate::index::Entry) -> Photo {
    let (rating, fields) = (entry.rating(), entry.fields());
    let edit = edit_state(entry.sidecar);
    Photo {
        name: entry.name,
        size: entry.raw.size,
        modified: entry.raw.modified,
        edit,
        rating,
        fields,
    }
}

#[cfg(test)]
mod tests;
