// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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

//! The Lensfun method's defaults for a photo, darktable 5.8.0's `reload_defaults`
//! (`lens.cc:3816-3934`) with `_lens_sanitize` (3785) and `_get_autoscale_lf` (1059), over
//! `apertrust_lensfun`'s lookup and modifier (`docs/ports/lens-lensfun.md`, Defaults): the
//! camera and the lens named from the EXIF, the camera's crop factor, the lens's type as
//! the target geometry and the automatic scale at the full-resolution size.

use apertrust_lensfun::{
    Camera as LfCamera, Database, LensType, Modifier, Modify, Search, Settings,
};
use apertrust_plugin::{ImageContext, text};

use crate::{ALL, DISTORTION, DISTORTION_VIGNETTING, MODIFY_FLAG_BITS, TCA, VIGNETTING};
use crate::{RECTILINEAR, is_monochrome};

/// The most bytes darktable's `camera` and `lens` hold, `char[128]` with its terminator.
pub const NAME_BYTES: usize = 127;

/// What `reload_defaults` sets of the Lensfun method's parameters for a photo. The
/// target geometry is darktable's `dt_iop_lens_lenstype_t`, the index of
/// [`TARGET_GEOMS`](crate::TARGET_GEOMS); the corrections the option of
/// [`MODIFY_FLAGS`](crate::MODIFY_FLAGS).
#[derive(Clone, Debug, PartialEq)]
pub struct Defaults {
    /// The camera's name the lookup searches by: the EXIF's model.
    pub camera: String,
    /// The lens's name: the EXIF's after [`sanitize`], or a fixed-lens camera's lens with
    /// the shortest name.
    pub lens: String,
    /// The camera's crop factor in the database, else the EXIF's.
    pub crop: f32,
    pub focal: f32,
    pub aperture: f32,
    /// The EXIF's focus distance in m, 1000 where it is 0.
    pub distance: f32,
    /// The automatic scale, 1 without a lens.
    pub scale: f32,
    pub target_geom: u32,
    pub modify_flags: u32,
}

/// What the automatic scale is computed from, of the Lensfun method's parameters:
/// `_get_autoscale_lf`'s dummy modifier's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Autoscale<'a> {
    /// The lens's name, searched for on the camera; no scale without one.
    pub lens: &'a str,
    /// The option of [`MODIFY_FLAGS`](crate::MODIFY_FLAGS).
    pub modify_flags: u32,
    /// Distort mode.
    pub inverse: bool,
    pub crop: f32,
    pub focal: f32,
    pub aperture: f32,
    pub distance: f32,
    /// The index of [`TARGET_GEOMS`](crate::TARGET_GEOMS).
    pub target_geom: u32,
}

/// darktable's `_lens_sanitize`: the name cut before its first " or " or " (", unless that
/// is at its very start, where it is kept whole, as Exiv2's lists of candidates and
/// unknown ids ("Unknown (0x0821)") write them.
pub fn sanitize(lens: &str) -> &str {
    let cut = [lens.find(" or "), lens.find(" (")]
        .into_iter()
        .flatten()
        .min();
    match cut {
        Some(at) if at > 0 => &lens[..at],
        _ => lens,
    }
}

/// `name` in at most [`NAME_BYTES`] bytes, as darktable's `dt_strlcpy_to_fixed` into
/// `char[128]` stores it, but cut on a character's boundary by the text parameters' cut
/// ([`text::cut`]), so it stays UTF-8; and ended before a control character, which a text
/// parameter cannot hold, as darktable's string ends at a NUL, so a photo whose EXIF holds
/// one still has defaults its schema takes.
pub fn fixed(name: &str) -> String {
    let end = name.find(char::is_control).unwrap_or(name.len());
    text::cut(&name[..end], NAME_BYTES).to_owned()
}

/// darktable's `reload_defaults` for the Lensfun method's fields on `image`, searching
/// `database`; with none, the defaults where no camera is found, as darktable's with a
/// database lensfun could not load, which then holds no camera. The method is not chosen
/// here ([`crate::defaults`]).
pub fn reload_defaults(database: Option<&Database>, image: &ImageContext) -> Defaults {
    let camera = image.camera.as_ref();
    let exif = camera.map(|camera| &camera.exif_lens);
    let maker = exif.map_or("", |exif| exif.maker.as_str());
    let model = exif.map_or("", |exif| exif.model.as_str());
    let distance = exif.map_or(0.0, |exif| finite(exif.focus_distance));
    let mut defaults = Defaults {
        camera: fixed(model),
        lens: fixed(sanitize(exif.map_or("", |exif| exif.lens.as_str()))),
        crop: camera.map_or(0.0, |camera| finite(camera.crop_factor)),
        focal: camera.map_or(0.0, |camera| finite(camera.focal_length)),
        aperture: exif.map_or(0.0, |exif| finite(exif.aperture)),
        distance: if distance == 0.0 { 1000.0 } else { distance },
        scale: 1.0,
        target_geom: RECTILINEAR,
        modify_flags: if is_monochrome(image) {
            DISTORTION_VIGNETTING
        } else {
            ALL
        },
    };
    // darktable truncates the model at its second space into a local it only tests for
    // emptiness, which the truncation cannot change.
    let Some(database) = database.filter(|_| !maker.is_empty() || !model.is_empty()) else {
        return defaults;
    };
    let cameras = database.find_cameras_ext(Some(maker), Some(model), Search::DEFAULT);
    let Some(camera) = cameras.first().map(|found| found.entry) else {
        return defaults;
    };
    let fixed_lens = is_fixed_lens(camera);
    let mut lenses =
        database.find_lenses(Some(camera), None, Some(&defaults.lens), Search::DEFAULT);
    if lenses.is_empty() && fixed_lens {
        // A fixed-lens camera whose name finds none, as "(65535)" or a name the database
        // calls its fixed lens otherwise: searched again with no name.
        defaults.lens.clear();
        lenses = database.find_lenses(Some(camera), None, None, Search::DEFAULT);
    }
    if !lenses.is_empty() {
        let mut chosen = 0;
        if defaults.lens.is_empty() && fixed_lens {
            // The lens with the shortest model, the first of equal length.
            let length = |at: usize| {
                lenses[at]
                    .entry
                    .model
                    .as_ref()
                    .map_or(0, |m| m.as_str().len())
            };
            for at in 1..lenses.len() {
                if length(at) < length(chosen) {
                    chosen = at;
                }
            }
            let model = lenses[chosen].entry.model.as_ref();
            defaults.lens = fixed(model.map_or("", |model| model.as_str()));
        }
        defaults.target_geom = lenses[chosen].entry.lens_type as u32;
    }
    defaults.crop = camera.crop_factor;
    defaults.scale = clamp_scale(autoscale(
        database,
        Some(camera),
        &Autoscale {
            lens: &defaults.lens,
            modify_flags: defaults.modify_flags,
            inverse: false,
            crop: defaults.crop,
            focal: defaults.focal,
            aperture: defaults.aperture,
            distance: defaults.distance,
            target_geom: defaults.target_geom,
        },
        [image.width, image.height],
    ));
    defaults
}

/// darktable's `_get_autoscale_lf`: the automatic scale of the first lens
/// `FindLenses(camera, NULL, lens, 0)` finds, from a modifier at the full-resolution `size`
/// with every correction `modify_flags` asks for, the geometry and the scale (`LF_MODIFY_ALL`
/// of `_modflags_to_lensfun_mods`) at scale 1; 1 with no lens's name or none found.
/// darktable's tool computes it so for the camera its model alone finds, or none.
pub fn autoscale(
    database: &Database,
    camera: Option<&LfCamera>,
    values: &Autoscale<'_>,
    [width, height]: [u32; 2],
) -> f32 {
    if values.lens.is_empty() {
        return 1.0;
    }
    let lenses = database.find_lenses(camera, None, Some(values.lens), Search::DEFAULT);
    let Some(lens) = lenses.first().map(|found| found.entry) else {
        return 1.0;
    };
    let size = |side: u32| i32::try_from(side).unwrap_or(i32::MAX);
    let mut modifier = Modifier::new(lens, values.crop, size(width), size(height));
    modifier.initialize(
        lens,
        &Settings {
            focal: values.focal,
            aperture: values.aperture,
            distance: values.distance,
            scale: 1.0,
            target: lens_type(values.target_geom),
            flags: lensfun_mods(values.modify_flags),
            reverse: values.inverse,
        },
    );
    modifier.auto_scale(values.inverse)
}

/// darktable's `_modflags_to_lensfun_mods` of the option `modify_flags`: its corrections,
/// with the geometry and the scale, which darktable always asks for.
pub fn lensfun_mods(modify_flags: u32) -> Modify {
    let bits = MODIFY_FLAG_BITS
        .get(modify_flags as usize)
        .copied()
        .unwrap_or(0);
    let mut mods = Modify::GEOMETRY | Modify::SCALE;
    for (bit, modify) in [
        (DISTORTION, Modify::DISTORTION),
        (VIGNETTING, Modify::VIGNETTING),
        (TCA, Modify::TCA),
    ] {
        if bits & bit != 0 {
            mods |= modify;
        }
    }
    mods
}

/// darktable's `_lenstype_to_lensfun_lenstype` of the index of
/// [`TARGET_GEOMS`](crate::TARGET_GEOMS), lensfun's own numbering; unknown past them.
pub fn lens_type(target_geom: u32) -> LensType {
    const TYPES: [LensType; 9] = [
        LensType::Unknown,
        LensType::Rectilinear,
        LensType::Fisheye,
        LensType::Panoramic,
        LensType::Equirectangular,
        LensType::FisheyeOrthographic,
        LensType::FisheyeStereographic,
        LensType::FisheyeEquisolid,
        LensType::FisheyeThoby,
    ];
    TYPES
        .get(target_geom as usize)
        .copied()
        .unwrap_or(LensType::Unknown)
}

/// Whether `camera` has a fixed lens: lensfun names a fixed lens's mount in lower case,
/// which darktable tests by its first character, `islower` in the C locale.
fn is_fixed_lens(camera: &LfCamera) -> bool {
    camera
        .mount
        .as_deref()
        .and_then(|mount| mount.bytes().next())
        .is_some_and(|first| first.is_ascii_lowercase())
}

/// The automatic scale within the schema's range, 0.1 to 2, darktable's slider's, which
/// Apertrust's parameters are checked against; darktable stores lensfun's as it is
/// (`docs/ports/lens-lensfun.md`, Deliberate differences, 7).
pub(super) fn clamp_scale(scale: f32) -> f32 {
    scale.clamp(0.1, 2.0)
}

/// An EXIF number as the schema can hold it: 0 where it is not finite.
fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests;
