// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/exposure.c)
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

//! Exposure, ported from darktable (`src/iop/exposure.c`): manual mode, with
//! the camera's exposure bias and the exposure a highlight-preserving mode held back
//! compensated, and automatic mode, darktable's deflicker, which puts a percentile of the
//! raw's histogram at a target level below the white point (`docs/ports/exposure.md`).
//! The kernel computes its scale from the black level and the exposure, so the
//! operation's setup only packs them; automatic mode's exposure comes from the raw's
//! histogram, which the engine counts on the GPU and hands over in the image context
//! (decision 87).

use apertrust_plugin::darktable::{DarktableParams, DarktableParamsError};
use apertrust_plugin::{
    Domain, ImageContext, ImageDesc, Kernel, Kind, Manifest, Operation, Param, ParamValues,
    PrepareError, Prepared, Provenance, Schema, Slot, Stage, Value,
};

mod darktable;

/// The id of what [`Operation::computed`] gives: the exposure automatic mode applies,
/// darktable's "computed EC".
pub const COMPUTED_EXPOSURE: &str = "computed_exposure";

/// Generated from `slang/exposure.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "exposure",
    wgsl: include_str!("../generated/exposure.wgsl"),
    derivatives: true,
};

pub struct Exposure;

static MANIFEST: Manifest = Manifest {
    id: "exposure",
    version: 1,
    slot: Slot {
        stage: Stage::CameraRgb,
        order: 21.0,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: true,
    differentiable: true,
    radius: 0,
    default_enabled: true,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: Some(Provenance {
        darktable_module: "exposure",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &["src/iop/exposure.c", "data/kernels/basic.cl"],
    }),
    notes: &[],
};

/// darktable's modes, `dt_iop_exposure_mode_t`: manual, and automatic, its deflicker.
const MODES: [&str; 2] = ["manual", "automatic"];
const MANUAL: u32 = 0;
const AUTOMATIC: u32 = 1;

/// How far below the white a black that reaches it is put: darktable's margin, which its
/// `gui_changed` keeps and the Exposure tool's Black level correction too (decision 30).
const WHITE_MARGIN: f32 = 0.01;

/// The deflicker's percentile and target level at darktable's defaults: they act only in
/// automatic mode.
const PERCENTILE: f32 = 50.0;
const TARGET_LEVEL: f32 = -4.0;

/// darktable `dt_iop_exposure_params_t`, in its order, with its ranges and its
/// scene-referred defaults for a colour raw (`reload_defaults`), highlight-preservation
/// compensation on, as darktable turns it on for a module's first instance. Version 2
/// adds the mode, the deflicker's settings and that compensation.
static SCHEMA: Schema = Schema {
    version: 2,
    params: &[
        Param {
            name: "mode",
            kind: Kind::Choice {
                default: MANUAL,
                choices: &MODES,
            },
        },
        // darktable's -0.000244140625, exactly -2^-12.
        Param::float("black", -1.0 / 4096.0, -1.0, 1.0),
        Param::float("exposure", 0.7, -18.0, 18.0),
        Param::float("deflicker_percentile", PERCENTILE, 0.0, 100.0),
        Param::float("deflicker_target_level", TARGET_LEVEL, -18.0, 18.0),
        Param::flag("compensate_exposure_bias", true),
        Param::flag("compensate_hilite_pres", true),
    ],
};

/// The exposure automatic mode applies on `input`, as darktable's deflicker computes it
/// (`_compute_correction`): the one that puts the percentile of the raw's histogram at the
/// target level below rawprepare's white point. `None` in manual mode, and where the
/// image context holds no histogram, an image that is not a raw, where automatic mode
/// renders as manual mode.
pub fn automatic_exposure(
    params: &ParamValues,
    image: &ImageContext,
    input: &ImageDesc,
) -> Option<f32> {
    if params.choice("mode") != AUTOMATIC {
        return None;
    }
    let histogram = image.raw_histogram.as_ref()?;
    Some(histogram.exposure(
        params.float("deflicker_percentile"),
        params.float("deflicker_target_level"),
        input.raw_black,
        input.raw_white,
    ))
}

/// The default exposure, darktable 5.8.0's `reload_defaults` in the scene-referred
/// workflow for a module's first instance: +0.7 EV on a colour raw and 0 on a monochrome
/// one, each plus the DNG's baseline exposure (`Camera::baseline_exposure`, 0 where it
/// records none), in f32 as darktable adds them; 0 on an image that is not a raw.
pub fn default_exposure(image: &ImageContext) -> f32 {
    image.camera.as_ref().map_or(0.0, |camera| {
        let generic = if camera.cfa.is_some() { 0.7 } else { 0.0 };
        generic + camera.baseline_exposure
    })
}

/// darktable `_get_exposure_bias`: the camera's exposure compensation, trusted only
/// within ±5 EV.
fn exposure_bias(image: &ImageContext) -> f32 {
    image
        .camera
        .as_ref()
        .map_or(0.0, |camera| camera.exposure_bias.clamp(-5.0, 5.0))
}

/// darktable `_get_highlight_bias`: the exposure a highlight-preserving mode held back,
/// as the maker notes give it, where it is above 0, trusted only within −1 to +4 EV; 0
/// otherwise.
pub fn highlight_bias(image: &ImageContext) -> f32 {
    image.camera.as_ref().map_or(0.0, |camera| {
        if camera.highlight_preservation > 0.0 {
            camera.highlight_preservation.clamp(-1.0, 4.0)
        } else {
            0.0
        }
    })
}

/// The exposure the kernel applies, as darktable's `commit_params` computes it: the
/// parameter, less the camera's exposure bias when it is compensated, plus the exposure
/// a highlight-preserving mode held back when that is compensated.
pub fn effective_exposure(params: &ParamValues, image: &ImageContext) -> f32 {
    let mut exposure = params.float("exposure");
    if params.flag("compensate_exposure_bias") {
        exposure -= exposure_bias(image);
    }
    if params.flag("compensate_hilite_pres") {
        exposure += highlight_bias(image);
    }
    exposure
}

impl Operation for Exposure {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// darktable's `reload_defaults`: +0.7 EV, a slightly lowered black and the
    /// camera's exposure bias compensated for a colour raw; no exposure change for a
    /// monochrome raw, and none at all for an image that is not a raw. On a raw the
    /// exposure adds a DNG's baseline exposure, as darktable 5.8.0's does
    /// ([`default_exposure`]). Highlight preservation is compensated on every image, as
    /// darktable does for a module's first instance; the image context records no
    /// held-back exposure but a raw's.
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let mut values = SCHEMA.defaults();
        values.set("exposure", Value::Float(default_exposure(image)));
        match &image.camera {
            Some(camera) if camera.cfa.is_some() => {}
            Some(_) => {
                values.set("black", Value::Float(0.0));
            }
            None => {
                values.set("black", Value::Float(0.0));
                values.set("compensate_exposure_bias", Value::Bool(false));
            }
        }
        values
    }

    /// darktable's parameters at versions 2 to 7, migrated as its `legacy_params` does.
    fn darktable_params(
        &self,
        params: &DarktableParams,
    ) -> Result<ParamValues, DarktableParamsError> {
        darktable::params(params)
    }

    /// Automatic mode meters the raw's histogram.
    fn reads_raw_histogram(&self, params: &ParamValues) -> bool {
        params.choice("mode") == AUTOMATIC
    }

    /// [`COMPUTED_EXPOSURE`]: the exposure automatic mode applies, where it computes one.
    fn computed(
        &self,
        id: &str,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Option<f32> {
        (id == COMPUTED_EXPOSURE)
            .then(|| automatic_exposure(params, image, input))
            .flatten()
    }

    /// The black and the exposure: in automatic mode the one its histogram gives, which
    /// replaces the compensated exposure as darktable's `_process_common_setup` does, or
    /// without a histogram manual mode's; there the black still applies, put 0.01 below the
    /// white that exposure renders where it reaches it, the tool's rule, so the kernel's
    /// `2^−e − b` stays positive whatever the photo gives, the tool leaving it within ±1
    /// alone. The operation also enforces this for callers without a tool.
    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let exposure = automatic_exposure(params, image, input)
            .unwrap_or_else(|| effective_exposure(params, image));
        let black = params.float("black");
        // The tool's rule, darktable's margin (decision 30): a black that reaches the white
        // goes 0.01 below it, any other is kept.
        let white = (-exposure).exp2();
        let black = if black >= white {
            white - WHITE_MARGIN
        } else {
            black
        };
        // `ExposureParams` in the kernel: black, then exposure.
        let bytes = [black, exposure]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        Ok(Prepared::per_pixel(input, bytes, Vec::new()))
    }
}

#[cfg(test)]
mod tests;
