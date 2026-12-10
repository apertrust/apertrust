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

//! White balance (darktable's temperature), ported from darktable's master at commit
//! 19b8bd7bcd (`src/iop/temperature.c`, decision 27): multiplies each photosite of the
//! mosaic by its filter colour's coefficient, the camera's as-shot white balance by
//! default. `docs/ports/temperature.md` is its spec.
//!
//! As shot and Camera reference apply the photo's own coefficients, whatever the stored
//! ones (darktable's `_own_coeffs`). What it applies goes to the operations after it
//! through the image context, as darktable's `pipe->wb` (decision 27,
//! [`Temperature::applied_white_balance`]): with `late_correction`, on by default where
//! the camera has a colour matrix, colorin completes the late correction towards the
//! camera's D65 reference. darktable's temperature and tint controls, its colour picker
//! and its camera presets belong to tools, not to this operation, which keeps only
//! that one was applied, `camera`.

use apertrust_plugin::{
    AppliedWhiteBalance, Camera, Domain, Format, ImageContext, ImageDesc, Kernel, Kind, Manifest,
    NotPorted, Operation, Param, ParamValues, Prepared, Provenance, Schema, Slot, Stage, Strips,
    Value,
};

/// Generated from `slang/temperature.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "temperature",
    wgsl: include_str!("../generated/temperature.wgsl"),
    derivatives: false,
};

pub struct Temperature;

static MANIFEST: Manifest = Manifest {
    id: "temperature",
    version: 1,
    slot: Slot {
        stage: Stage::Raw,
        order: 3.0,
    },
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: true,
    photo_mode_views: &[],
    // darktable's master ahead of 5.8.0's tag (decision 27), as its nightly build names it.
    provenance: Some(Provenance {
        darktable_module: "temperature",
        release: "5.7.0+2603~g19b8bd7bcd",
        commit: "19b8bd7bcd",
        sources: &["src/iop/temperature.c", "data/kernels/basic.cl"],
    }),
};

const fn coefficient(name: &'static str) -> Param {
    Param::float(name, 1.0, 0.0, 8.0)
}

/// darktable's modes, `DT_IOP_TEMP_AS_SHOT` to `DT_IOP_TEMP_D65` in its order, then
/// `unknown`, its `DT_IOP_TEMP_UNKNOWN`: stored coefficients with no mode, which apply as
/// As shot or Camera reference where they equal the photo's own (`_params_mode`); then
/// `camera`: one of the camera's white balance presets, darktable's positions 5 on, which
/// applies its stored coefficients.
pub const PRESETS: &[&str] = &["as_shot", "spot", "user", "d65", "unknown", "camera"];
/// As shot's index in [`PRESETS`].
pub const AS_SHOT: u32 = 0;
/// Camera reference's index in [`PRESETS`].
pub const D65: u32 = 3;
const UNKNOWN: u32 = 4;
#[cfg(test)]
const CAMERA: u32 = 5;

/// The value darktable's params store for each of [`PRESETS`], `camera` its first camera
/// preset's.
pub const DARKTABLE_PRESETS: [i32; 6] = [0, 1, 2, 3, -1, 5];

/// darktable `dt_iop_temperature_params_t` version 5, with its ranges. Without a camera,
/// the defaults are darktable's for an image that is not a raw: every coefficient 1, as
/// shot, no late correction; [`Temperature::defaults`] gives a raw's own.
static SCHEMA: Schema = Schema {
    version: 2,
    params: &[
        coefficient("red"),
        coefficient("green"),
        coefficient("blue"),
        // The fourth colour of a four-colour sensor, unused on red, green and blue ones.
        coefficient("various"),
        Param {
            name: "preset",
            kind: Kind::Choice {
                default: AS_SHOT,
                choices: PRESETS,
            },
        },
        // darktable's "prepare data for color calibration": colorin completes the late
        // correction towards the camera's D65 reference, never in Camera reference.
        Param::flag("late_correction", false),
        // darktable's `piece->enabled`, which its `commit_params` reads: false only while
        // White balance is off (decision 115), when no pass runs but the late correction
        // As shot asks for is still left to colorin, as darktable 5.6.2 left it.
        Param::flag("enabled", true),
    ],
};

/// darktable's `legacy_params` from version 4 to 5, in darktable's values: "as shot to
/// reference" (4) becomes As shot with the late correction, the camera's presets after it
/// one lower, and every other preset keeps its value without the late correction.
pub fn from_version_4(preset: i32) -> (i32, bool) {
    const LEGACY_D65_LATE: i32 = 4;
    match preset {
        LEGACY_D65_LATE => (DARKTABLE_PRESETS[AS_SHOT as usize], true),
        later if later > LEGACY_D65_LATE => (later - 1, false),
        other => (other, false),
    }
}

/// The largest colour pattern the kernel holds: X-Trans's 6×6.
const MAX_PATTERN: usize = 36;

/// darktable `_find_coeffs`, normalised: the as-shot multipliers, else daylight's from
/// the camera's matrix, else the camera's first white balance preset entry, else
/// darktable's last resort (`apertrust-color`), each within the schema's range and 1 for
/// one that is no number, so a strange camera cannot stop planning. darktable's
/// `chr->as_shot`, which the defaults store and As shot applies.
fn as_shot(camera: &Camera) -> [f32; 4] {
    let multipliers = apertrust_color::as_shot_multipliers(
        camera.white_balance.as_deref(),
        camera.xyz_to_camera.as_ref(),
        camera
            .white_balance_presets
            .first()
            .map(|preset| &preset.channels),
    );
    multipliers.map(|c| {
        if c.is_finite() {
            c.clamp(0.0, 8.0) as f32
        } else {
            1.0
        }
    })
}

/// The camera's D65 coefficients, darktable's `D65coeffs`, as `reload_defaults` finds
/// them (`_calculate_bogus_daylight_wb`): daylight's from the camera's matrix on a colour
/// raw that has one, else 1. Its other source, a camera preset named Daylight, never
/// matches the names darktable's reader gives (`docs/ports/temperature.md`, Defaults).
fn d65(camera: &Camera) -> [f64; 3] {
    match (&camera.cfa, &camera.xyz_to_camera) {
        (Some(_), Some(matrix)) => apertrust_color::daylight_multipliers(matrix),
        _ => [1.0; 3],
    }
}

/// The stored red, green and blue coefficients.
fn stored(params: &ParamValues) -> [f32; 3] {
    ["red", "green", "blue"].map(|name| params.float(name))
}

/// darktable's `_params_mode` and `_own_coeffs`: the mode `params` apply on `camera`,
/// their own or, with none, As shot or Camera reference where the stored coefficients
/// equal the photo's within darktable's `dt_dev_equal_chroma` (1e-5 on each of the first
/// three); and the coefficients the mode applies, the photo's own for As shot and Camera
/// reference, the stored ones for the others.
fn applied(params: &ParamValues, camera: &Camera) -> (u32, [f32; 3]) {
    let stored = stored(params);
    let [r, g, b, _] = as_shot(camera);
    let as_shot = [r, g, b];
    let d65 = d65(camera).map(|c| c as f32);
    let equal = |own: [f32; 3]| (0..3).all(|c| (stored[c] - own[c]).abs() < 1e-5);
    let mode = match params.choice("preset") {
        UNKNOWN if equal(as_shot) => AS_SHOT,
        UNKNOWN if equal(d65) => D65,
        mode => mode,
    };
    let coefficients = match mode {
        AS_SHOT => as_shot,
        D65 => d65,
        _ => stored,
    };
    (mode, coefficients)
}

impl Operation for Temperature {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// darktable's scene-referred `reload_defaults`: a colour raw gets its as-shot
    /// coefficients, As shot; a monochrome raw and an image that is not a raw keep every
    /// coefficient at 1. With a colour matrix the late correction is on, so colorin
    /// returns the image to the camera's D65 reference and color calibration white
    /// balances it (decision 27); without one darktable finds the coefficients alone, and
    /// it is off.
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let mut values = SCHEMA.defaults();
        let Some(camera) = image.camera.as_ref().filter(|camera| camera.cfa.is_some()) else {
            return values;
        };
        for (name, coefficient) in ["red", "green", "blue", "various"]
            .iter()
            .zip(as_shot(camera))
        {
            values.set(name, Value::Float(coefficient));
        }
        let late = camera.xyz_to_camera.is_some();
        values.set("late_correction", Value::Bool(late));
        values
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, NotPorted> {
        let not_ported = |what| NotPorted {
            operation: "temperature",
            what,
        };
        if input.format != Format::Mosaic {
            return Err(not_ported("images other than a prepared mosaic"));
        }
        // Disabled, as White balance off plans it (decision 115), it moves no pixel and
        // runs no pass: the planner leaves it out. The late correction As shot asks of
        // colorin goes there through the image context ([`Self::applied_white_balance`]).
        if !params.flag("enabled") {
            return Ok(Prepared {
                output: *input,
                passes: Vec::new(),
                scratch: Vec::new(),
            });
        }
        let (camera, cfa) = (image.camera.as_ref())
            .and_then(|camera| Some((camera, camera.cfa.as_ref()?)))
            .ok_or(not_ported("monochrome raws"))?;
        let size = (cfa.width * cfa.height) as usize;
        if size == 0 || size > MAX_PATTERN || cfa.values.len() != size {
            return Err(not_ported("colour patterns larger than X-Trans's"));
        }
        let (_, coefficients) = applied(params, camera);
        // `TemperatureParams` in the kernel: the pattern's size, the mosaic's corner on
        // the sensor, then a coefficient per position of the pattern.
        let mut bytes = Vec::with_capacity(16 + 4 * MAX_PATTERN);
        let [x, y] = input.sensor_origin;
        for word in [cfa.width, cfa.height, x, y] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for position in 0..MAX_PATTERN {
            let coefficient = match cfa.values.get(position) {
                Some(&color) => *coefficients
                    .get(color as usize)
                    .ok_or(not_ported("colour filters other than red, green and blue"))?,
                None => 0.0,
            };
            bytes.extend_from_slice(&coefficient.to_le_bytes());
        }
        let mut prepared = Prepared::per_pixel(input, bytes, Vec::new());
        prepared.passes[0].strips = Some(Strips::PER_PIXEL);
        // darktable `_update_pipe_dsc`: what later operations learn about the image.
        let output = &mut prepared.output;
        output.maximum = [0, 1, 2].map(|c| input.maximum[c] * coefficients[c]);
        output.white_balance = coefficients;
        Ok(prepared)
    }

    /// darktable's `_wb_from_params`, what `commit_params` sets as `pipe->wb`: the
    /// coefficients applied, the photo's own for As shot and Camera reference
    /// (`_own_coeffs`), 1 where none are, on a raw with no colour filters; the camera's
    /// D65 coefficients; Camera reference; and the late correction, as `late_correction`
    /// asks, never in Camera reference or where nothing is applied.
    ///
    /// Disabled, as White balance off plans it (decision 115), it still asks colorin to
    /// complete the late correction As shot asks for over the photo's as-shot
    /// coefficients, as darktable 5.6.2's disabled module does for "as shot to
    /// reference" (`src/iop/temperature.c:707-725` at the reference release).
    fn applied_white_balance(
        &self,
        params: &ParamValues,
        image: &ImageContext,
    ) -> Option<AppliedWhiteBalance> {
        let camera = image.camera.as_ref()?;
        let (mode, coefficients) = applied(params, camera);
        let late = params.flag("late_correction");
        let d65 = d65(camera);
        if !params.flag("enabled") {
            let asks = mode == AS_SHOT && late;
            return Some(AppliedWhiteBalance {
                coefficients,
                d65,
                late_correction: asks,
                camera_reference: false,
                ran: asks,
            });
        }
        // A raw with no colour filters is white balanced by nothing, whatever the
        // parameters say.
        let applied = camera.cfa.is_some();
        let camera_reference = applied && mode == D65;
        Some(AppliedWhiteBalance {
            coefficients: if applied { coefficients } else { [1.0; 3] },
            d65,
            late_correction: applied && !camera_reference && late,
            camera_reference,
            ran: applied,
        })
    }
}

#[cfg(test)]
mod tests;
