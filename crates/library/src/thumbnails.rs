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

//! The thumbnail identity (decisions 53 and 76; `docs/cache.md`, Entries): what a photo's
//! thumbnail is kept by in the disk cache, its slot and version ([`thumbnail_key`],
//! [`thumbnail_slot`]), the raw's file as one look at its metadata gives it ([`raw_state`])
//! and its fingerprint, read once a session ([`Fingerprints`]); a rendered thumbnail's
//! version ([`rendered_version`], [`unaltered_version`]); and darktable's rule for when a
//! photo with no edit shows a render of its raw ([`RawThumbnails`]). The operations
//! re-export it for clients ([`crate::ops`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// What a thumbnail is kept by in the disk cache's thumbnails (decision 76): its slot, what
/// it stands for, and the version of the picture it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailKey {
    /// The photo's fingerprint, its virtual copy and the size asked ([`thumbnail_slot`]), so
    /// a raw renamed or moved keeps its thumbnails, and another file at its path, or another
    /// file of the same raw with another edit, never takes them.
    pub slot: Vec<u8>,
    /// What the picture depends on: the embedded picture's reading
    /// ([`apertrust_raw::PREVIEW_VERSION`]) and the file, by its size and modified time.
    pub version: Vec<u8>,
}

/// A photo's file as its thumbnails are keyed (decision 53): its size and modified time, its
/// fingerprint, and the virtual copy the session edits, none for a photo with no sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub stamp: RawStamp,
    /// [`crate::sidecar::fingerprint`]'s.
    pub fingerprint: String,
    /// The id of the sidecar's first virtual copy ([`thumbnail_copy`]).
    pub copy: Option<String>,
}

impl Identity {
    /// The identity of the raw at `path`, of `state` as just read: its fingerprint through
    /// `fingerprints`, its copy from its sidecar as it is on the disk; `None` where its
    /// fingerprint or stamp cannot be read, so it is read and not kept, or for a cloud file
    /// not on the disk ([`Fingerprints::get`]). A blocking call.
    pub fn read(path: &Path, state: RawState, fingerprints: &Fingerprints) -> Option<Identity> {
        Some(Identity {
            fingerprint: fingerprints.get(path, &state)?,
            stamp: state.stamp?,
            copy: thumbnail_copy(path),
        })
    }

    /// The cache's slot of its thumbnail at `size` ([`thumbnail_slot`]).
    pub fn slot(&self, size: u32) -> Vec<u8> {
        thumbnail_slot(&self.fingerprint, self.copy.as_deref(), size)
    }
}

/// The cache's key of the thumbnail of `photo` at `size`, as [`thumbnail`] reads it: the
/// slot its fingerprint, copy and size, the version its stamp and the embedded picture's
/// reading.
///
/// [`thumbnail`]: crate::ops::thumbnail
pub fn thumbnail_key(photo: &Identity, size: u32) -> ThumbnailKey {
    let mut version = EMBEDDED.to_vec();
    version.extend_from_slice(apertrust_raw::PREVIEW_VERSION.as_bytes());
    version.push(0);
    version.extend_from_slice(&photo.stamp);
    ThumbnailKey {
        slot: photo.slot(size),
        version,
    }
}

/// The virtual copy a thumbnail of the photo at `photo` is of: the id of its sidecar's first
/// copy, the one the session edits, as [`Edits::parse`] reads it, a version 1 file's
/// [`FIRST_COPY`]; none for a photo with no sidecar or one that cannot be read. Further
/// virtual copies come with the library's step 11.
///
/// [`Edits::parse`]: crate::sidecar::Edits::parse
/// [`FIRST_COPY`]: crate::sidecar::FIRST_COPY
pub fn thumbnail_copy(photo: &Path) -> Option<String> {
    let xml = std::fs::read_to_string(crate::sidecar::path_for(photo)).ok()?;
    // The modified time dates a version 1 file's steps alone, which the id never reads.
    let edits = crate::sidecar::Edits::parse(&xml, 0).ok()?;
    edits.copies.into_iter().next().map(|copy| copy.id)
}

/// What [`Fingerprints`] holds of each file, by its path: its stamp as read and its
/// fingerprint.
type Known = HashMap<PathBuf, (RawStamp, String)>;

/// The photos' fingerprints a session has read, by path and [`RawStamp`], so each raw is
/// fingerprinted once a session (decision 53): shared by the thumbnail jobs, the open's
/// job and the live photo's renders. A file whose size or modified time changed is
/// fingerprinted again; one replaced by another of the same size and time, as FAT32's
/// 2-second times allow, keeps its fingerprint until the next session.
pub struct Fingerprints {
    read: fn(&Path) -> std::io::Result<String>,
    known: Mutex<Known>,
}

impl Default for Fingerprints {
    fn default() -> Self {
        Fingerprints::reading(crate::sidecar::read_fingerprint)
    }
}

impl Fingerprints {
    /// A memo reading each fingerprint with `read`, a test's own in place of
    /// [`crate::sidecar::read_fingerprint`].
    fn reading(read: fn(&Path) -> std::io::Result<String>) -> Self {
        Fingerprints {
            read,
            known: Mutex::default(),
        }
    }

    /// The fingerprint of the file at `path` of `state` as just read: the one read before
    /// while its stamp holds, else read now ([`crate::sidecar::read_fingerprint`]), outside
    /// the lock, so the jobs read in parallel; `None` where it cannot be read, tried again
    /// the next time, and for a cloud file not on the disk, which is never fingerprinted
    /// (decision 53), whatever its stamp; and for a file of no stamp, which the memo cannot
    /// keep. A blocking call on a miss.
    pub fn get(&self, path: &Path, state: &RawState) -> Option<String> {
        if !state.local {
            let name = apertrust_base::fs::file_name(path);
            tracing::debug!(target: "raw", "no fingerprint of {name}: not on the disk");
            return None;
        }
        let stamp = state.stamp.as_ref()?;
        let known = (self.lock().get(path))
            .filter(|(at, _)| at == stamp)
            .map(|(_, fingerprint)| fingerprint.clone());
        if known.is_some() {
            return known;
        }
        #[cfg(any(test, feature = "testing"))]
        crate::testing::read(path);
        let fingerprint = match (self.read)(path) {
            Ok(fingerprint) => fingerprint,
            Err(error) => {
                let name = apertrust_base::fs::file_name(path);
                tracing::debug!(target: "raw", "no fingerprint of {name}: {error}");
                return None;
            }
        };
        (self.lock()).insert(path.to_owned(), (*stamp, fingerprint.clone()));
        Some(fingerprint)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A file as a thumbnail's version knows it: its size in bytes, a little-endian `u64`,
/// then its modified time in nanoseconds since the Unix epoch, a little-endian `u128`.
pub type RawStamp = [u8; 24];

/// The [`RawStamp`] of the file at `path`; `None` where its size or modified time cannot
/// be read.
pub fn raw_stamp(path: &Path) -> Option<RawStamp> {
    stamp_of(&std::fs::metadata(path).ok()?)
}

/// A raw's file as one look at its metadata gives it, before it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawState {
    /// Its [`RawStamp`]; `None` where its modified time cannot be read or comes before
    /// 1970, so nothing of it is cached or remembered.
    pub stamp: Option<RawStamp>,
    /// Whether its data is on the disk ([`crate::listing::is_local`]): false for a cloud
    /// file not on the disk, which nothing reads in the background (decision 53), whatever
    /// its stamp.
    pub local: bool,
}

/// The [`RawState`] of the file at `path`, from one `std::fs::metadata`, in place of
/// [`raw_stamp`] where the caller would read the file next; `None` where its metadata
/// cannot be read.
pub fn raw_state(path: &Path) -> Option<RawState> {
    let meta = std::fs::metadata(path).ok()?;
    let local = crate::listing::is_local(&meta);
    #[cfg(any(test, feature = "testing"))]
    let local = local && !crate::testing::evicted(path);
    Some(RawState {
        stamp: stamp_of(&meta),
        local,
    })
}

/// The [`RawStamp`] of a file of metadata `meta`.
fn stamp_of(meta: &std::fs::Metadata) -> Option<RawStamp> {
    let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let mut stamp = [0; 24];
    stamp[..8].copy_from_slice(&meta.len().to_le_bytes());
    stamp[8..].copy_from_slice(&since.as_nanos().to_le_bytes());
    Some(stamp)
}

/// The sizes a thumbnail is kept at in the cache, smallest first (`docs/cache.md`,
/// Entries).
pub const THUMBNAIL_SIZES: [u32; 4] = [128, 256, 512, 1024];

/// What the version of the camera's embedded picture kept as a thumbnail starts with.
pub const EMBEDDED: &[u8] = b"embedded\0";

/// What the version of Apertrust's own render of the photo's edit kept as a thumbnail
/// starts with, its edit's hash and the render version after it (the library's step 6),
/// which an opening photo shows first, stale or not (decision 77).
pub const RENDERED: &[u8] = b"rendered\0";

/// The operations and viewport pipeline used for rendered thumbnails. It stays 1 until
/// the first release, as no one outside the project holds a thumbnail cache before then.
/// From the first release on, increment it whenever an operation or the pipeline changes
/// the pixels a saved edit produces, including colour conversion, quantisation and
/// thumbnail averaging, and whenever a tool's or an operation's defaults change, which
/// every render of a photo with no edit ([`UNALTERED`]) holds. This is separate from the
/// application's build version so unrelated changes keep the cache useful.
pub const THUMBNAIL_RENDER_VERSION: u32 = 1;

/// A rendered thumbnail's version: [`RENDERED`], the BLAKE3 hash of the sidecar's
/// exact saved bytes ([`crate::index::hash`]), then [`THUMBNAIL_RENDER_VERSION`] as
/// four little-endian bytes.
pub fn rendered_version(edit_hash: &[u8; 32]) -> Vec<u8> {
    let mut version = RENDERED.to_vec();
    version.extend_from_slice(edit_hash);
    version.extend_from_slice(&THUMBNAIL_RENDER_VERSION.to_le_bytes());
    version
}

/// Whether a rendered thumbnail was made from these saved bytes and the current
/// render version. Other rendered versions may still be shown while a new one comes. A
/// photo with no edit's render ([`UNALTERED`]) never matches here: it is current only with
/// the facts of the raw as it is now, which [`unaltered_facts`] checks.
pub fn rendered_matches(version: &[u8], edit_hash: &[u8; 32]) -> bool {
    *edit_hash != UNALTERED && version == rendered_version(edit_hash)
}

/// Where a rendered thumbnail of a photo with no edit came from, which decides where it is
/// shown (`docs/library.md`, Thumbnails).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Made from the live photo: shown at every size, whatever `library.raw_thumbnails_from`
    /// says, while the raw is the one it records and the Default tone mapper the method it
    /// was rendered on.
    Opened,
    /// Made because darktable's rule shows a render there: shown only where the rule
    /// shows one.
    Rule,
}

impl Origin {
    fn byte(self) -> u8 {
        match self {
            Origin::Rule => 0,
            Origin::Opened => 1,
        }
    }
}

/// A rendered thumbnail's version for a photo with no edit: [`rendered_version`] of
/// [`UNALTERED`], then the raw's facts darktable's rule read as it was written, so a grid
/// read of it decides with no look at the raw: 1 or 0 for an embedded picture, its stored
/// width and height, the raw's width and height, each a little-endian `u32`, 1 or 0 for
/// Phase One; then where it came from, `origin`, 1 for [`Origin::Opened`] or 0 for
/// [`Origin::Rule`]; then the raw's [`RawStamp`] as they were read; then the id of the
/// Dynamic range `method` it was rendered on, the Default tone mapper's (decision 142). A
/// render whose facts could not be read is [`rendered_version`] of [`UNALTERED`] alone, so
/// a later read looks again.
pub fn unaltered_version(
    facts: &RawFacts,
    stamp: &RawStamp,
    origin: Origin,
    method: &str,
) -> Vec<u8> {
    let mut version = rendered_version(&UNALTERED);
    let (width, height) = facts.embedded.unwrap_or((0, 0));
    version.push(u8::from(facts.embedded.is_some()));
    for word in [width, height, facts.raw.0, facts.raw.1] {
        version.extend_from_slice(&word.to_le_bytes());
    }
    version.push(u8::from(facts.phase_one));
    version.push(origin.byte());
    version.extend_from_slice(stamp);
    version.extend_from_slice(method.as_bytes());
    version
}

/// The Dynamic range method a render of a photo with no edit counts as rendered on where its
/// version records none, AgX's id: the method of every one written before renders recorded
/// theirs.
const UNRECORDED_METHOD: &[u8] = b"agx";

/// The facts a rendered thumbnail of a photo with no edit records and where it came from,
/// at the current render version, of the raw at `stamp` and rendered on the Dynamic range
/// method `method` ([`unaltered_version`]); `None` for any other version, one of a raw since
/// replaced, one rendered on another method or one that records none. A version written
/// before renders recorded their origin, with no byte for it, is [`Origin::Rule`]'s; one
/// written before they recorded their method, with nothing after the stamp, AgX's.
pub fn unaltered_facts(
    version: &[u8],
    stamp: &RawStamp,
    method: &str,
) -> Option<(RawFacts, Origin)> {
    let recorded = version.strip_prefix(rendered_version(&UNALTERED).as_slice())?;
    let (facts, recorded) = recorded.split_at_checked(18)?;
    let (origin, recorded) = match recorded.len() {
        24 => (Origin::Rule, recorded),
        _ => match recorded.split_first()? {
            (0, rest) => (Origin::Rule, rest),
            (1, rest) => (Origin::Opened, rest),
            _ => return None,
        },
    };
    let (recorded, on) = recorded.split_at_checked(24)?;
    let on = if on.is_empty() { UNRECORDED_METHOD } else { on };
    if recorded != stamp || on != method.as_bytes() {
        return None;
    }
    let [present, rest @ .., phase_one] = facts else {
        return None;
    };
    let words: Vec<u32> = rest
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    let [width, height, raw_width, raw_height] = words[..] else {
        return None;
    };
    let facts = RawFacts {
        embedded: (*present == 1).then_some((width, height)),
        raw: (raw_width, raw_height),
        phase_one: *phase_one == 1,
    };
    (*present <= 1 && *phase_one <= 1).then_some((facts, origin))
}

/// The edit hash a rendered thumbnail of a photo with no edit carries in its version, in
/// place of its sidecar's: every such photo, with no sidecar or one at the defaults,
/// renders alike.
pub const UNALTERED: [u8; 32] = [0; 32];

/// The edit hash of a sidecar's `bytes`, which a rendered thumbnail's version holds
/// ([`rendered_version`]): the BLAKE3 hash of the file written with each copy's fields, name
/// and clock vector left out, its edit alone, so a rating or a field (decision 110), which
/// change them, change no thumbnail; [`UNALTERED`] for a file holding no step, a photo only
/// rated, titled or not, which renders as one with no sidecar; the hash of the bytes for one
/// that is no `.apxmp`.
pub fn edit_hash(bytes: &[u8]) -> [u8; 32] {
    let parsed = (std::str::from_utf8(bytes).ok())
        .and_then(|text| crate::sidecar::Edits::parse(text, 0).ok());
    let Some(mut edits) = parsed else {
        return crate::index::hash(bytes);
    };
    if edits.copies.iter().all(|copy| copy.history.is_empty()) {
        return UNALTERED;
    }
    for copy in &mut edits.copies {
        copy.fields.clear();
        copy.name.clear();
        copy.name_clock = None;
        copy.clocks.clear();
    }
    crate::index::hash(edits.to_xml().as_bytes())
}

/// Whether `version` is a rendered thumbnail of a photo with no edit, whatever its render
/// version.
pub fn rendered_unaltered(version: &[u8]) -> bool {
    version
        .strip_prefix(RENDERED)
        .is_some_and(|rest| rest.starts_with(&UNALTERED))
}

/// darktable's `plugins/lighttable/thumbnail_raw_min_level` (Preferences › Lighttable ›
/// Thumbnails), the engine's setting `library.raw_thumbnails_from`: from which size a photo
/// with no edit shows a render of its raw rather than the camera's embedded picture. Each
/// size is one of darktable's thumbnail levels, `dt_mipmap_size_t` ([`LEVELS`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RawThumbnails {
    Always,
    Small,
    Vga,
    P720,
    P1080,
    Wqxga,
    K4,
    K5,
    K6,
    K8,
    #[default]
    Never,
    Auto,
}

/// Kept by darktable's own strings in `settings.toml`, in its order.
impl apertrust_base::settings::Choice for RawThumbnails {
    const OPTIONS: &'static [(RawThumbnails, &'static str)] = &[
        (RawThumbnails::Always, "always"),
        (RawThumbnails::Small, "small"),
        (RawThumbnails::Vga, "VGA"),
        (RawThumbnails::P720, "720p"),
        (RawThumbnails::P1080, "1080p"),
        (RawThumbnails::Wqxga, "WQXGA"),
        (RawThumbnails::K4, "4K"),
        (RawThumbnails::K5, "5K"),
        (RawThumbnails::K6, "6K"),
        (RawThumbnails::K8, "8K"),
        (RawThumbnails::Never, "never"),
        (RawThumbnails::Auto, "auto"),
    ];
}

/// What darktable's raw-thumbnail rule reads of a raw besides the setting (`_init_8` of
/// `mipmap_cache.c`): the stored size of the largest embedded picture, `None` where it
/// holds none or it cannot be read; the raw's size, its whole readout, as `dt_image_t`'s
/// width and height; and whether Phase One made it, whose embedded picture darktable
/// never takes, its orientation misread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawFacts {
    pub embedded: Option<(u32, u32)>,
    pub raw: (u32, u32),
    pub phase_one: bool,
}

impl RawFacts {
    /// Whether a camera of `make` is Phase One's, as darktable tells it, by the make's
    /// start.
    pub fn phase_one(make: &str) -> bool {
        make.starts_with("Phase One")
    }

    /// A raw nothing could be read of: no embedded picture, so rendered.
    pub const UNREADABLE: RawFacts = RawFacts {
        embedded: None,
        raw: (0, 0),
        phase_one: false,
    };
}

/// darktable's thumbnail levels 0 to 9, `DT_MIPMAP_0` to `DT_MIPMAP_9`: the largest
/// picture each holds, width by height (`mipmap_cache.c`, `mipsizes`, at the reference
/// release). Level 10 holds any size.
pub const LEVELS: [(u32, u32); 10] = [
    (180, 110),
    (360, 225),
    (720, 450),
    (1440, 900),
    (1920, 1200),
    (2560, 1600),
    (4096, 2560),
    (5120, 3200),
    (6144, 3456),
    (7680, 4320),
];

impl RawThumbnails {
    /// The level from which a render is shown, as darktable's
    /// `dt_mipmap_cache_get_min_mip_from_pref` gives it: always the first, each size its
    /// own, auto every one (10, `DT_MIPMAP_LDR_MAX`), never none.
    fn threshold(self) -> Option<usize> {
        match self {
            RawThumbnails::Always => Some(0),
            RawThumbnails::Small => Some(1),
            RawThumbnails::Vga => Some(2),
            RawThumbnails::P720 => Some(3),
            RawThumbnails::P1080 => Some(4),
            RawThumbnails::Wqxga => Some(5),
            RawThumbnails::K4 => Some(6),
            RawThumbnails::K5 => Some(7),
            RawThumbnails::K6 => Some(8),
            RawThumbnails::K8 => Some(9),
            RawThumbnails::Auto => Some(LEVELS.len()),
            RawThumbnails::Never => None,
        }
    }

    /// Whether a photo with no edit shows a render of its raw, where one is in hand, for a
    /// picture of at most `asked`, rather than the camera's embedded picture, as
    /// darktable's `_init_8` chooses:
    ///
    /// - a Phase One raw, or one with no embedded picture or one that cannot be read, is
    ///   rendered whatever the choice;
    /// - never: the embedded picture;
    /// - asked at a level above the choice's: the render;
    /// - at or below it: the embedded picture, unless it is smaller on both sides than the
    ///   level's own size (any size at the last level, darktable's 999999999 by 999999999)
    ///   and than the raw's less 4 pixels.
    pub fn shows_render(self, asked: (u32, u32), facts: &RawFacts) -> bool {
        let Some((width, height)) = facts.embedded.filter(|_| !facts.phase_one) else {
            return true;
        };
        let Some(threshold) = self.threshold() else {
            return false;
        };
        let level = level(asked);
        if level > threshold {
            return true;
        }
        // darktable's last level, `mipsizes[10]`, is 999999999 on both sides.
        let (level_width, level_height) =
            LEVELS.get(level).copied().unwrap_or((u32::MAX, u32::MAX));
        let (raw_width, raw_height) = facts.raw;
        width < level_width
            && height < level_height
            && width < raw_width.saturating_sub(4)
            && height < raw_height.saturating_sub(4)
    }

    /// Whether [`Self::shows_render`] at `asked` is the render whatever the raw holds.
    pub fn renders_at(self, asked: (u32, u32)) -> bool {
        self.threshold()
            .is_some_and(|threshold| level(asked) > threshold)
    }
}

/// darktable's level for a picture of at most `width` by `height`, as
/// `dt_mipmap_cache_get_matching_size` chooses it: the first that holds it, else 10.
pub fn level((width, height): (u32, u32)) -> usize {
    LEVELS
        .iter()
        .position(|&(w, h)| w >= width && h >= height)
        .unwrap_or(LEVELS.len())
}

/// The cache's slot of a photo's thumbnail at `size`, whatever picture it holds:
/// `thumbnail`, a zero byte, the photo's `fingerprint` ([`crate::sidecar::fingerprint`]), a
/// zero byte, its virtual `copy`'s id ([`thumbnail_copy`]) or nothing, a zero byte, then
/// the size as a little-endian `u32`.
pub fn thumbnail_slot(fingerprint: &str, copy: Option<&str>, size: u32) -> Vec<u8> {
    let mut slot = b"thumbnail\0".to_vec();
    slot.extend_from_slice(fingerprint.as_bytes());
    slot.push(0);
    slot.extend_from_slice(copy.unwrap_or_default().as_bytes());
    slot.push(0);
    slot.extend_from_slice(&size.to_le_bytes());
    slot
}

#[cfg(test)]
mod tests;
