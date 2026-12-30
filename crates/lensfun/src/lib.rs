// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from include/lensfun/lensfun.h.in)
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

//! lensfun 0.3.4's library, ported to Rust: the version lens correction's Lensfun method
//! follows, the one darktable 5.8.0 links (decision 165; `docs/ports/lens-lensfun.md`).
//!
//! It holds no data. [`Database::from_files`] reads any database of lensfun's version 1
//! from the bytes it is given, as lensfun's `lfDatabase::Load` reads each file, and keeps
//! its mounts, cameras and lenses in lensfun's sorted order, ties included, which decides
//! a lookup's first match.
//!
//! Its modules, one concept each:
//!
//! - `database`: the reader, `database.cpp`'s element handlers;
//! - `markup`: GLib's `GMarkup` as lensfun drives it, over quick-xml's events;
//! - `mount`, `camera`, `lens`: the entries, their checks and their comparators;
//! - `name`: the numbers a lens's name gives, `GuessParameters`' three patterns;
//! - `lookup`: the searches, `FindMount`, `FindCamerasExt` and `FindLenses`, with
//!   compatible mounts and lensfun's scores;
//! - `strings`: lensfun's multi-language strings, `_lf_strcmp`, `_lf_mlstrcmp` and the
//!   fuzzy match of names, `lfFuzzyStrCmp`, on GLib's case folding;
//! - `sorted`: lensfun's sorted arrays, `_lf_ptr_array_insert_sorted`,
//!   `_lf_ptr_array_insert_unique` and `_lf_ptr_array_find_sorted`;
//! - `atof`: C's `atof` and `atoi` in the C locale, as lensfun reads numbers;
//! - `interpolate`: a lens's calibrations interpolated at a photo's settings,
//!   `InterpolateDistortion`, `InterpolateTCA`, `InterpolateVignetting`, `InterpolateFov`
//!   and `InterpolateRealFocal`;
//! - `modifier`: `lfModifier`, its constants, the callbacks `Initialize` adds, as data, a
//!   pixel put through them and the automatic scale, `GetAutoScale`;
//! - `maps`: each callback's arithmetic for one point, the coordinate maps with the twenty
//!   projections and where they stay finite, TCA, and vignetting's multiplier.
//!
//! [`Database::find_cameras_ext`] and [`Database::find_lenses`] search it as lensfun's
//! `FindCamerasExt` and `FindLenses` do, each list in lensfun's order with its scores.
//! [`Modifier`] then gives lensfun's corrections for a lens found, pixel by pixel.
//!
//! Everything is in f32 where lensfun's values are floats, and in f64 where its arithmetic
//! is.

mod atof;
mod camera;
mod database;
mod interpolate;
mod lens;
mod lookup;
mod maps;
mod markup;
mod modifier;
mod mount;
mod name;
mod sorted;
mod strings;

pub use camera::Camera;
pub use database::{Database, Error, ErrorKind};
pub use lens::{
    CalibCrop, CalibDistortion, CalibFov, CalibRealFocal, CalibTca, CalibVignetting, CropMode,
    DistortionModel, Lens, LensType, TcaModel, VignettingModel,
};
pub use lookup::{Found, Search};
pub use maps::{
    ColourMap, CoordMap, NEWTON_EPS, Projection, STAND_IN, SubpixelMap, untca_poly3_radius,
};
pub use modifier::{Callback, Modifier, Modify, Settings, hugin_focal_correction};
pub use mount::Mount;
pub use strings::MlStr;

/// The oldest database version lensfun 0.3.4 reads, `LF_MIN_DATABASE_VERSION`: a file
/// whose `<lensdatabase>` names no version reads as version 0.
pub const MIN_DATABASE_VERSION: i32 = 0;

/// The newest database version lensfun 0.3.4 reads, `LF_MAX_DATABASE_VERSION`.
pub const MAX_DATABASE_VERSION: i32 = 1;
