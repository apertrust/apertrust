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

//! The camera's white balance presets (decisions 24 and 27): darktable's
//! `data/wb_presets.json`, carried unchanged in the top-level `data/` (decision 45),
//! read once as darktable's `dt_wb_presets_init` reads it (`src/common/wb_presets.c`),
//! and a camera's entries found by darktable's names.

use std::sync::OnceLock;
use std::time::Instant;

use serde::Deserialize;

/// darktable's file at the master commit White balance follows (decision 27), byte for
/// byte (`data/README.md`).
const FILE: &str = include_str!("../../../data/wb_presets.json");

/// The newest version of the file darktable's reader takes, its `DT_WB_PRESETS_VERSION`.
const VERSION: u32 = 1;

/// One entry of a camera's presets, darktable's `dt_wb_data` without its make and model.
/// A preset is the run of entries of one name, one per fine tuning the file gives.
#[derive(Debug, Clone, PartialEq)]
pub struct WhiteBalancePreset {
    /// The preset's name, lowercased as darktable's reader lowercases it
    /// (`g_utf8_strdown`): "daylight", "cool white fluorescent", "5000k".
    pub name: String,
    /// The fine tuning the entry is at, in darktable's steps; 0 where the file gives none.
    pub tuning: i32,
    /// The multipliers of red, green, blue and the fourth colour, as the file gives them:
    /// green not normalised, the fourth 0 on a three-colour sensor.
    pub channels: [f64; 4],
}

/// One camera's presets, in the file's order.
#[derive(Debug)]
pub(crate) struct Model {
    pub(crate) make: String,
    pub(crate) model: String,
    pub(crate) presets: Vec<WhiteBalancePreset>,
}

/// The presets of the camera darktable names `make` and `alias`, else `make` and
/// `model`, matched exactly as darktable's `strcmp`, in the file's order; none for a
/// camera the file does not list.
///
/// darktable matches its `camera_model`, where rawspeed keeps a camera of its own for
/// several that rawler makes aliases of one (the D800E of the D800), so the alias, the
/// name the file's camera has, is looked up first.
pub(crate) fn of(make: &str, alias: &str, model: &str) -> &'static [WhiteBalancePreset] {
    let find = |name: &str| {
        models()
            .iter()
            .find(|entry| entry.make == make && entry.model == name)
    };
    find(alias)
        .or_else(|| find(model))
        .map_or(&[], |entry| &entry.presets)
}

/// Every camera's presets, makers and their models in the file's order, read on first
/// use. Empty if the file does not read, which a test rules out.
pub(crate) fn models() -> &'static [Model] {
    static MODELS: OnceLock<Vec<Model>> = OnceLock::new();
    MODELS.get_or_init(|| {
        let start = Instant::now();
        let models = read(FILE).unwrap_or_else(|error| {
            tracing::warn!(target: "raw", "darktable's white balance presets: {error}");
            Vec::new()
        });
        tracing::debug!(
            target: "perf",
            "read darktable's white balance presets of {} cameras in {:.1} ms",
            models.len(),
            start.elapsed().as_secs_f64() * 1e3
        );
        models
    })
}

/// The file as darktable's reader takes it.
#[derive(Deserialize)]
struct File {
    version: u32,
    wb_presets: Vec<Maker>,
}

#[derive(Deserialize)]
struct Maker {
    maker: String,
    models: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    model: String,
    presets: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    /// darktable reads a missing `tuning` as 0, `json_reader_get_int_value`'s answer once
    /// the member is not found.
    #[serde(default)]
    tuning: i32,
    channels: [f64; 4],
}

/// `text` read as darktable's `dt_wb_presets_init` reads it: a version it takes, each
/// name lowercased, a missing tuning 0, the four channels as given, in the file's order.
fn read(text: &str) -> Result<Vec<Model>, String> {
    let file: File = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if file.version > VERSION {
        return Err(format!(
            "version {} is newer than darktable's reader takes",
            file.version
        ));
    }
    let models = file.wb_presets.into_iter().flat_map(|maker| {
        let make = maker.maker;
        maker.models.into_iter().map(move |entry| Model {
            make: make.clone(),
            model: entry.model,
            presets: entry
                .presets
                .into_iter()
                .map(|preset| WhiteBalancePreset {
                    name: preset.name.to_lowercase(),
                    tuning: preset.tuning,
                    channels: preset.channels,
                })
                .collect(),
        })
    });
    Ok(models.collect())
}

#[cfg(test)]
mod tests;
