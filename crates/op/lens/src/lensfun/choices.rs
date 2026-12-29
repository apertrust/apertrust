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

//! The Lensfun method's camera and lens lists for its tool, and what a choice of one
//! writes (decision 171; `docs/ports/lens-lensfun.md`, Tool binding notes): darktable
//! 5.8.0's find camera and camera menu (`_camera_autosearch_clicked`,
//! `_camera_menusearch_clicked`), its find lens and lens menu (`_lens_autosearch_clicked`,
//! `_lens_menusearch_clicked`), and the values `_camera_set`, `_lens_set` and
//! `_lens_menu_select` write with a choice. Each list is in lensfun's order; grouping by
//! maker is the client's, as darktable's menus group them.

use apertrust_lensfun::{Camera, Database, Lens, MlStr, Search};
use apertrust_plugin::{ImageContext, ParamValues, TextChoice, TextChoices, TextDetail, Value};

use super::Unavailable;
use super::defaults::{self, Autoscale, clamp_scale};
use crate::{DISTORT, MANIFEST, TARGET_GEOMS};

/// The choices of `param` on `image` while the parameters hold `params`, searching
/// `database` ([`apertrust_plugin::Operation::text_choices`]):
///
/// - `camera`: `matches` the cameras the photo's model finds, `FindCamerasExt(NULL,
///   model, 0)`, darktable's find camera; `all` every camera, or with `typed` those it
///   finds for that model;
/// - `lens`: `matches` the lenses the photo's lens finds on the stored camera,
///   `FindLenses(camera, NULL, name, LF_SEARCH_SORT_AND_UNIQUIFY)`, darktable's find lens;
///   `all` every lens for that camera, none where it is unknown, as darktable's lens menu,
///   or with `typed` those that name finds on every mount.
///
/// No matches where the photo names no camera or lens, since `all` then holds what
/// darktable's find button lists. `Ok(None)` for any other parameter; `Err` for these two
/// where lensfun's database is unavailable, its words those of the note
/// `database_unavailable`.
///
/// # Errors
///
/// lensfun's database unavailable, as [`apertrust_plugin::Unavailable`].
pub fn text_choices_with(
    database: Result<&'static Database, &Unavailable>,
    param: &str,
    params: &ParamValues,
    image: &ImageContext,
    typed: Option<&str>,
) -> Result<Option<TextChoices>, apertrust_plugin::Unavailable> {
    if param != "camera" && param != "lens" {
        return Ok(None);
    }
    let database = database.map_err(unavailable)?;
    let typed = typed.map(parse_model).filter(|typed| !typed.is_empty());
    let exif = image.camera.as_ref().map(|camera| &camera.exif_lens);
    let choices = if param == "camera" {
        let model = defaults::fixed(exif.map_or("", |exif| exif.model.as_str()));
        let cameras = |model: &str| {
            let found = database.find_cameras_ext(None, Some(model), Search::DEFAULT);
            found.iter().map(|found| camera(found.entry)).collect()
        };
        let model = parse_model(&model);
        TextChoices {
            matches: if model.is_empty() {
                Vec::new()
            } else {
                cameras(model)
            },
            all: typed.map_or_else(|| database.cameras().iter().map(camera).collect(), cameras),
        }
    } else {
        let stored = super::stored_camera(database, params.text("camera"));
        let lenses = |camera: Option<&Camera>, name: Option<&str>| {
            let found = database.find_lenses(camera, None, name, Search::SORT_AND_UNIQUIFY);
            found.iter().map(|found| lens(found.entry)).collect()
        };
        // The photo's lens as its defaults name it: the EXIF's, or a fixed lens's.
        let photo = defaults::reload_defaults(Some(database), image).lens;
        let photo = parse_model(&photo);
        TextChoices {
            matches: if photo.is_empty() {
                Vec::new()
            } else {
                lenses(stored, Some(photo))
            },
            all: match typed {
                // With no camera and no name, lensfun finds nothing.
                None => lenses(stored, None),
                Some(typed) => lenses(None, Some(typed)),
            },
        }
    };
    Ok(Some(choices))
}

/// The other parameters a choice of `param` writes for the value `params` now hold, on
/// `image`, searching `database` ([`apertrust_plugin::Operation::text_chosen`]):
///
/// - `camera`: its crop factor, `crop`, as `_camera_set` writes it, for the camera the
///   stored name finds first;
/// - `lens`: for the first lens the stored name finds on that camera, or on every mount
///   without one, a prime's focal length, `focal`, as `_lens_set` writes it, then the
///   automatic scale at it, `scale`, as `_lens_menu_select` sets Scale's slider, within its
///   range.
///
/// None where nothing is found, as darktable writes nothing for a camera or a lens it does
/// not know, or the database is unavailable.
pub fn text_chosen_with(
    database: Result<&'static Database, &Unavailable>,
    param: &str,
    params: &ParamValues,
    image: &ImageContext,
) -> Vec<(&'static str, Value)> {
    let Ok(database) = database else {
        return Vec::new();
    };
    let camera = super::stored_camera(database, params.text("camera"));
    match param {
        "camera" => (camera.into_iter())
            .map(|camera| ("crop", Value::Float(camera.crop_factor)))
            .collect(),
        "lens" => {
            let name = params.text("lens");
            let found = if name.is_empty() {
                Vec::new()
            } else {
                database.find_lenses(camera, None, Some(name), Search::DEFAULT)
            };
            let Some(lens) = found.first().map(|found| found.entry) else {
                return Vec::new();
            };
            let prime = (lens.min_focal >= lens.max_focal).then_some(lens.min_focal);
            let scale = defaults::autoscale(
                database,
                camera,
                &Autoscale {
                    lens: name,
                    modify_flags: params.choice("modify_flags"),
                    inverse: params.choice("inverse") == DISTORT,
                    crop: params.float("crop"),
                    focal: prime.unwrap_or(params.float("focal")),
                    aperture: params.float("aperture"),
                    distance: params.float("distance"),
                    target_geom: params.choice("target_geom"),
                },
                [image.width, image.height],
            );
            let focal = prime.map(|focal| ("focal", Value::Float(focal)));
            let scale = ("scale", Value::Float(clamp_scale(scale)));
            focal.into_iter().chain([scale]).collect()
        }
        _ => Vec::new(),
    }
}

/// lensfun's database unavailable as the operation interface's [`Unavailable`]
/// (decision 170), its words the `lensfun::Unavailable`'s, which the note
/// `database_unavailable` gives too, so the tool shows the same reason for both.
///
/// [`Unavailable`]: apertrust_plugin::Unavailable
fn unavailable(why: &Unavailable) -> apertrust_plugin::Unavailable {
    apertrust_plugin::Unavailable {
        operation: MANIFEST.id,
        what: "the Lensfun method",
        why: why.to_string(),
    }
}

/// darktable's `_parse_model`: the text after its leading white space, C's `isspace` in
/// the C locale, at most 199 bytes, cut on a character's boundary.
fn parse_model(text: &str) -> &str {
    let text = text.trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']);
    apertrust_plugin::text::cut(text, 199)
}

/// A multi-language string's default text, empty for none, as `lf_mlstr_get` gives it in
/// the C locale.
fn text(string: Option<&MlStr>) -> &str {
    string.map_or("", MlStr::as_str)
}

/// A camera as its list shows it: its model stored, under its maker, labelled with its
/// variant as darktable's menu labels it, `model (variant)`; its tooltip's mount and crop
/// factor, `_camera_set`'s.
fn camera(camera: &Camera) -> TextChoice {
    let model = text(camera.model.as_ref());
    let label = match camera.variant.as_ref() {
        Some(variant) => format!("{model} ({})", variant.as_str()),
        None => model.to_owned(),
    };
    TextChoice {
        value: defaults::fixed(model),
        group: text(camera.maker.as_ref()).to_owned(),
        label,
        details: vec![
            detail("mount", camera.mount.clone().unwrap_or_default()),
            detail("crop_factor", camera.crop_factor.to_string()),
        ],
    }
}

/// A lens as its list shows it: its model stored, under its maker; its tooltip's focal
/// range in mm and aperture, each one number where it is no range, as `_lens_set` writes
/// them, its crop factor, type, one of [`TARGET_GEOMS`], and mounts.
fn lens(lens: &Lens) -> TextChoice {
    let range = |min: f32, max: f32| {
        if min < max {
            format!("{min}-{max}")
        } else {
            min.to_string()
        }
    };
    let lens_type = TARGET_GEOMS
        .get(lens.lens_type as usize)
        .copied()
        .unwrap_or(TARGET_GEOMS[0]);
    let model = text(lens.model.as_ref());
    TextChoice {
        value: defaults::fixed(model),
        group: text(lens.maker.as_ref()).to_owned(),
        label: model.to_owned(),
        details: vec![
            detail("focal_range", range(lens.min_focal, lens.max_focal)),
            detail("aperture", range(lens.min_aperture, lens.max_aperture)),
            detail("crop_factor", lens.crop_factor.to_string()),
            detail("type", lens_type.to_owned()),
            detail("mounts", lens.mounts.join(", ")),
        ],
    }
}

fn detail(id: &'static str, value: String) -> TextDetail {
    TextDetail { id, value }
}

#[cfg(test)]
mod tests;
