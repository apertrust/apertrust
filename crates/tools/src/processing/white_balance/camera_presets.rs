// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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

//! The camera's white balance presets in White balance's Light
//! (`docs/tools/white-balance.md`, The camera's presets; decision 27): darktable's
//! `_generate_preset_combo` listing them, its `_preset_tune_callback` applying one at a
//! tuning of 0 and its `gui_update` finding one again, over the entries of
//! `Camera::white_balance_presets`. There is no Finetune: a preset applies at its untuned
//! entry, and coefficients that are a preset's at another tuning read as user modified.

use apertrust_color::white_balance::COEFFICIENT_MAX;
use apertrust_plugin::{Camera, ImageContext, WhiteBalancePreset};

use super::{COEFFICIENTS, PRESETS};
use crate::{ControlValue, Controls, Listed, ListedLabel};

/// The names of darktable's presets, lowercased as its reader leaves them, in the order
/// `data/wb_presets.json` first gives them, each with its id in [`CAMERA_PRESETS`].
pub const NAMES: [&str; 90] = [
    "daylight",
    "cloudy",
    "tungsten",
    "fluorescent",
    "fluorescent high",
    "daylight fluorescent",
    "underwater",
    "flash",
    "shade",
    "cool white fluorescent",
    "white fluorescent",
    "5000k",
    "6500k",
    "warm white fluorescent",
    "incandescent",
    "day white fluorescent",
    "2700k",
    "3000k",
    "3300k",
    "2500k",
    "5600k",
    "6300k",
    "6700k",
    "10000k",
    "evening sun",
    "black & white",
    "5500k",
    "direct sunlight",
    "neutral fluorescent",
    "high temp. mercury-vapor",
    "2560k",
    "2630k",
    "2780k",
    "2860k",
    "2940k",
    "3030k",
    "3130k",
    "3230k",
    "3330k",
    "3450k",
    "3570k",
    "3700k",
    "3850k",
    "4000k",
    "4170k",
    "4350k",
    "4550k",
    "4760k",
    "5260k",
    "5560k",
    "5880k",
    "6250k",
    "6670k",
    "7140k",
    "7690k",
    "8330k",
    "9090k",
    "2550k",
    "3200k",
    "4500k",
    "3800k",
    "4300k",
    "5300k",
    "9100k",
    "2950k",
    "7700k",
    "3400k",
    "2650k",
    "sunny",
    "5900k",
    "2850k",
    "3100k",
    "4800k",
    "3600k",
    "8300k",
    "7100k",
    "2800k",
    "4200k",
    "sodium-vapor fluorescent",
    "high temp. mercury-vapor fluorescent",
    "flash (auto mode)",
    "incandescent warm",
    "3900k",
    "6000k",
    "6600k",
    "7500k",
    "shadow",
    "flash wb",
    "d55",
    "8500k",
];

/// The ids of darktable's 90 preset names, permanent, in the order of [`NAMES`]: the name
/// with each run of characters other than a to z and 0 to 9 replaced by one underscore and
/// none at the ends, a kelvin preset `kelvin_` and its number. They are the `light`
/// control's options after the tool's own five, where darktable stores a position in the
/// camera's list, which means another preset on another camera.
pub const CAMERA_PRESETS: [&str; 90] = [
    "daylight",
    "cloudy",
    "tungsten",
    "fluorescent",
    "fluorescent_high",
    "daylight_fluorescent",
    "underwater",
    "flash",
    "shade",
    "cool_white_fluorescent",
    "white_fluorescent",
    "kelvin_5000",
    "kelvin_6500",
    "warm_white_fluorescent",
    "incandescent",
    "day_white_fluorescent",
    "kelvin_2700",
    "kelvin_3000",
    "kelvin_3300",
    "kelvin_2500",
    "kelvin_5600",
    "kelvin_6300",
    "kelvin_6700",
    "kelvin_10000",
    "evening_sun",
    "black_white",
    "kelvin_5500",
    "direct_sunlight",
    "neutral_fluorescent",
    "high_temp_mercury_vapor",
    "kelvin_2560",
    "kelvin_2630",
    "kelvin_2780",
    "kelvin_2860",
    "kelvin_2940",
    "kelvin_3030",
    "kelvin_3130",
    "kelvin_3230",
    "kelvin_3330",
    "kelvin_3450",
    "kelvin_3570",
    "kelvin_3700",
    "kelvin_3850",
    "kelvin_4000",
    "kelvin_4170",
    "kelvin_4350",
    "kelvin_4550",
    "kelvin_4760",
    "kelvin_5260",
    "kelvin_5560",
    "kelvin_5880",
    "kelvin_6250",
    "kelvin_6670",
    "kelvin_7140",
    "kelvin_7690",
    "kelvin_8330",
    "kelvin_9090",
    "kelvin_2550",
    "kelvin_3200",
    "kelvin_4500",
    "kelvin_3800",
    "kelvin_4300",
    "kelvin_5300",
    "kelvin_9100",
    "kelvin_2950",
    "kelvin_7700",
    "kelvin_3400",
    "kelvin_2650",
    "sunny",
    "kelvin_5900",
    "kelvin_2850",
    "kelvin_3100",
    "kelvin_4800",
    "kelvin_3600",
    "kelvin_8300",
    "kelvin_7100",
    "kelvin_2800",
    "kelvin_4200",
    "sodium_vapor_fluorescent",
    "high_temp_mercury_vapor_fluorescent",
    "flash_auto_mode",
    "incandescent_warm",
    "kelvin_3900",
    "kelvin_6000",
    "kelvin_6600",
    "kelvin_7500",
    "shadow",
    "flash_wb",
    "d55",
    "kelvin_8500",
];

/// The `light` control's options: its own five, then the camera presets.
pub(super) const OPTIONS: [&str; PRESETS.len() + CAMERA_PRESETS.len()] = {
    let mut options = [""; PRESETS.len() + CAMERA_PRESETS.len()];
    let mut at = 0;
    while at < options.len() {
        options[at] = if at < PRESETS.len() {
            PRESETS[at]
        } else {
            CAMERA_PRESETS[at - PRESETS.len()]
        };
        at += 1;
    }
    options
};

/// What `_generate_preset_combo` lists at most.
const MOST: usize = 50;

/// The `light` control's value for the camera preset `id`.
pub(super) fn value(id: usize) -> u32 {
    (PRESETS.len() + id) as u32
}

/// The id of the camera preset a `light` value names, `None` for one of the tool's own.
pub(super) fn id_of(value: u32) -> Option<usize> {
    (value as usize).checked_sub(PRESETS.len())
}

/// The camera's presets: each name's run of entries, with its id in [`CAMERA_PRESETS`], in
/// the order the camera's entries give them, as `_generate_preset_combo` makes its list: a
/// new preset where the name changes, at most [`MOST`].
fn runs(camera: &Camera) -> impl Iterator<Item = (usize, &[WhiteBalancePreset])> {
    let runs = camera
        .white_balance_presets
        .chunk_by(|a, b| a.name == b.name);
    runs.filter_map(|run| Some((NAMES.iter().position(|&name| name == run[0].name)?, run)))
        .take(MOST)
}

/// The camera's presets as options, by their ids, in the order the camera lists them.
pub(super) fn listed(image: &ImageContext) -> Vec<Listed> {
    let Some(camera) = image.camera.as_ref() else {
        return Vec::new();
    };
    runs(camera)
        .map(|(id, _)| Listed {
            id: CAMERA_PRESETS[id].to_owned(),
            label: ListedLabel::Message {
                id: CAMERA_PRESETS[id],
                args: Vec::new(),
            },
        })
        .collect()
}

/// What applying the preset `id` writes of the coefficients, darktable's
/// `_preset_tune_callback` at a tuning of 0, over the preset's entries from its lowest
/// tuning to the first with its highest, as `_generate_preset_combo` bounds them (a
/// preset whose first entry is at 0 has that one alone):
///
/// - the first entry at 0, its first three channels;
/// - else the first two consecutive entries around 0, `dt_wb_preset_interpolate`'s
///   1 / ((1 - t) / a + t / b) for each, in `f64`;
/// - else `Some(None)`: the callback leaves the coefficients as they are (its `break`,
///   "hysteresis"), so only `light` is written.
///
/// `None` where a coefficient falls outside the control's 0 to [`COEFFICIENT_MAX`], which
/// the option then refuses (darktable stores a preset unclamped, so none of its file's
/// does), and for an id the camera does not list.
pub(super) fn applied(id: usize, image: &ImageContext) -> Option<Option<[f32; 3]>> {
    let camera = image.camera.as_ref()?;
    let (_, run) = runs(camera).find(|(found, _)| *found == id)?;
    let channels = untuned(run);
    let in_range = |c: &[f32; 3]| c.iter().all(|c| (0.0..=COEFFICIENT_MAX).contains(c));
    match channels {
        Some(c) if in_range(&c) => Some(Some(c)),
        Some(_) => None,
        None => Some(None),
    }
}

/// The three coefficients of `run` at a tuning of 0, if it has any.
fn untuned(run: &[WhiteBalancePreset]) -> Option<[f32; 3]> {
    let first = run.first()?;
    let end = if first.tuning == 0 {
        1
    } else {
        // Up to the first entry at the highest tuning.
        let highest = run.iter().map(|entry| entry.tuning).max()?;
        run.iter().position(|entry| entry.tuning == highest)? + 1
    };
    let range = &run[..end];
    if let Some(entry) = range.iter().find(|entry| entry.tuning == 0) {
        return Some([0, 1, 2].map(|c| entry.channels[c] as f32));
    }
    let pair = range
        .windows(2)
        .find(|pair| pair[0].tuning < 0 && pair[1].tuning > 0)?;
    let (a, b) = (&pair[0], &pair[1]);
    let t = (f64::from(-a.tuning) / f64::from(b.tuning - a.tuning)).clamp(0.0, 1.0);
    Some([0, 1, 2].map(|c| (1.0 / ((1.0 - t) / a.channels[c] + t / b.channels[c])) as f32))
}

/// The four coefficients (`emerald` 1, the fourth colour being no control) a camera
/// preset writes when it sets any.
fn coefficient_writes(c: [f32; 3]) -> Controls {
    let mut values = Controls::new();
    for (control, value) in COEFFICIENTS.into_iter().zip(c) {
        values.set(control, ControlValue::Number(value));
    }
    values.set("emerald", ControlValue::Number(1.0));
    values
}

/// The values applying the camera preset `id` writes: the coefficients and `light`, or
/// `light` alone where the coefficients stay. `None` as [`applied`].
pub(super) fn writes(id: usize, image: &ImageContext) -> Option<Controls> {
    let mut values = applied(id, image)?
        .map(coefficient_writes)
        .unwrap_or_default();
    values.set("light", ControlValue::Choice(value(id)));
    Some(values)
}

/// The coefficients the camera preset `id` writes, as a follow write of setting `light`
/// to it: none where it leaves them.
pub(super) fn coefficients(id: usize, image: &ImageContext) -> Controls {
    applied(id, image)
        .flatten()
        .map(coefficient_writes)
        .unwrap_or_default()
}

/// Whether `coefficients` are one of the camera's presets' at a tuning of 0, within
/// `equal`, darktable's `dt_dev_equal_chroma`: the first match, in the list's order.
pub(super) fn found(image: &ImageContext, equal: impl Fn([f32; 3]) -> bool) -> bool {
    let Some(camera) = image.camera.as_ref() else {
        return false;
    };
    runs(camera).any(|(_, run)| untuned(run).is_some_and(&equal))
}

/// The camera's maker and model, over its presets in the list: darktable's combobox
/// section, `camera_maker camera_model`; none where the camera has no presets.
pub(super) fn heading(image: &ImageContext) -> Option<String> {
    let camera = image.camera.as_ref()?;
    (!camera.white_balance_presets.is_empty()).then(|| format!("{} {}", camera.make, camera.model))
}
