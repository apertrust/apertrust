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

//! `apertrust-library`: the library's code, with no GPU and no engine (decisions 46, 47 and 52 to 55). The engine's session serves its operations to clients; the command line's
//! `library scan` still reaches the index directly.
//!
//! Built so far: [`sidecar`], the `.apxmp` file's text layer (layer 1), versions 1 and 2,
//! [`presets`], the preset and style files of the user data folder, outside the layers
//! (decision 106), [`clock`], the hybrid logical clock and the machine id that version 2
//! holds, [`copy`], the checked copy of one photo's files into another folder (decisions 85
//! and 101), [`fields`], a virtual copy's values beside the edit, its rating and metadata fields, [`darktable`],
//! what darktable's own `.xmp` says of them, [`listing`], one folder's raws and their sidecars, listed on a worker thread, [`names`], how it compares their names as the disk does, [`index`], that listing
//! with each sidecar read, in memory, [`walk`], the walk of a folder's whole tree for its
//! folders' raw counts, [`import`], Import's code (decision 85): [`import::source`], its source,
//! the card rule and a card's `DCIM` or a folder listed for its raws, [`import::imported`],
//! the destination's trees walked for the copies of a source's photos,
//! [`import::settings`], its settings, and [`import::destination`], where it puts each
//! photo; [`ops`], the commands and events
//! clients see (layer 4), opening a folder first, [`thumbnails`], what a photo's
//! thumbnails are kept by in the disk cache, and [`samples`], the sample photos downloaded
//! into the Pictures folder (decision 129).

mod reads;

pub mod clock;
pub mod copy;
pub mod darktable;
pub mod fields;
pub mod import;
pub mod index;
pub mod listing;
pub mod names;
pub mod ops;
pub mod presets;
pub mod samples;
pub mod sidecar;
pub mod summary;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod thumbnails;
pub mod volumes;
pub mod walk;
pub mod xmp;

pub use fields::Rating;
pub use index::{Counts, Edit, Index, Sidecar};

pub use listing::{Error, Event, FileStat, Folder, ListedPhoto, Listing, Options, Orphan, Summary};
