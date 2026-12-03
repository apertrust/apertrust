// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2026  darktable developers (ported from src/iop/ashift.c)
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

//! Rotate and perspective, ported from darktable (`src/iop/ashift.c`,
//! `docs/ports/ashift.md`): one homography built from a rotation about the centre, a
//! shear, two lens shifts with their compressions and an aspect, whose inverse maps every
//! output pixel to the input the warp interpolator samples, and four margins that crop.
//!
//! On the CPU: the manifest and schema, the defaults from the photo's focal length and
//! crop factor, `commit_params`, the identity test, the [`AshiftGeometry`] of
//! darktable's four region and point maps, and `prepare`'s uniforms and tangents; on the
//! GPU, its kernel, `slang/ashift.slang`, darktable's `process` per pixel through
//! `apertrust-color`'s warp interpolators, with its derivative entry points. [`Ashift`]
//! is the operation, whose `defaults`, `prepare` and `geometry` are this crate's
//! functions of those names.

mod dual;
mod geometry;
mod setup;
#[cfg(test)]
pub(crate) mod testing;

use apertrust_color::interpolation::Interpolator;
use apertrust_color::perspective::Correction;
use apertrust_plugin::{
    Domain, Geometry, ImageContext, ImageDesc, Kernel, Kind, Manifest, NotPorted, Operation, Param,
    ParamValues, Pass, Prepared, Provenance, Schema, Slot, Stage, Value, WarpInterpolator,
};
pub use dual::{Dual, SLOTS};
pub use geometry::AshiftGeometry;
pub use setup::{Uniforms, tangents};

/// Generated from `slang/ashift.slang`, with its derivative entry points, which take four
/// parameters: rotation, the vertical and the horizontal lens shift and the shear.
pub const KERNEL: Kernel = Kernel {
    name: "ashift",
    wgsl: include_str!("../generated/ashift.wgsl"),
    derivatives: true,
};

/// Rotate and perspective's operation.
pub struct Ashift;

impl Operation for Ashift {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    fn defaults(&self, image: &ImageContext) -> ParamValues {
        defaults(image)
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, NotPorted> {
        prepare(params, image, input)
    }

    fn geometry(&self, params: &ParamValues, image: &ImageContext) -> Option<Box<dyn Geometry>> {
        geometry(params, image).map(|geometry| Box::new(geometry) as Box<dyn Geometry>)
    }
}

pub static MANIFEST: Manifest = Manifest {
    id: "ashift",
    version: 1,
    // darktable's v5.0 order: after haze removal (14), before orientation (16).
    slot: Slot {
        stage: Stage::CameraRgb,
        order: 15.0,
    },
    domain: Domain::Scene,
    // darktable's `IOP_FLAGS_ONE_INSTANCE`: it changes the image's geometry.
    layers: false,
    differentiable: true,
    // A gather whose reach is its geometry's input region.
    radius: 0,
    // darktable's `reload_defaults`.
    default_enabled: false,
    provenance: Some(Provenance {
        darktable_module: "ashift",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &[
            "src/iop/ashift.c",
            "src/common/interpolation.c",
            "src/common/matrices.c",
            "src/common/math.h",
            "src/common/exif.cc",
        ],
    }),
};

/// darktable's `DEFAULT_F_LENGTH`.
pub const DEFAULT_F_LENGTH: f32 = 28.0;

/// The lens model's choices, darktable's `dt_iop_ashift_mode_t`.
pub const MODES: [&str; 2] = ["generic", "specific"];
pub const GENERIC: u32 = 0;
pub const SPECIFIC: u32 = 1;

/// darktable `dt_iop_ashift_params_t` version 5, the fields `commit_params` reads, with
/// its introspection's ranges and defaults. The crop mode and the drawn lines are the
/// tool's alone (decision 126).
pub static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        Param::float("rotation", 0.0, -180.0, 180.0),
        Param::float("lensshift_v", 0.0, -2.0, 2.0),
        Param::float("lensshift_h", 0.0, -2.0, 2.0),
        Param::float("shear", 0.0, -0.5, 0.5),
        Param::float("f_length", DEFAULT_F_LENGTH, 1.0, 2000.0),
        Param::float("crop_factor", 1.0, 0.5, 10.0),
        Param::float("orthocorr", 100.0, 0.0, 100.0),
        Param::float("aspect", 1.0, 0.5, 2.0),
        Param {
            name: "mode",
            kind: Kind::Choice {
                default: GENERIC,
                choices: &MODES,
            },
        },
        Param::float("cl", 0.0, 0.0, 1.0),
        Param::float("cr", 1.0, 0.0, 1.0),
        Param::float("ct", 0.0, 0.0, 1.0),
        Param::float("cb", 1.0, 0.0, 1.0),
    ],
};

/// darktable's `reload_defaults` (`ashift.c:5659-5690`): the photo's focal length where
/// it lies in (0, 1e6], else 28, and its crop factor where it lies in (0, 1000], else 1,
/// each then held to the schema's range, which darktable's default may leave (a
/// deliberate difference); the schema's defaults for an image that is no raw.
pub fn defaults(image: &ImageContext) -> ParamValues {
    let mut values = SCHEMA.defaults();
    let Some(camera) = &image.camera else {
        return values;
    };
    let f_length = if camera.focal_length > 0.0 && camera.focal_length <= 1_000_000.0 {
        camera.focal_length
    } else {
        DEFAULT_F_LENGTH
    };
    let crop_factor = if camera.crop_factor > 0.0 && camera.crop_factor <= 1000.0 {
        camera.crop_factor
    } else {
        1.0
    };
    values.set("f_length", Value::Float(f_length.clamp(1.0, 2000.0)));
    values.set("crop_factor", Value::Float(crop_factor.clamp(0.5, 10.0)));
    values
}

/// The crop margins kept, fractions of the output's width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub cl: f32,
    pub cr: f32,
    pub ct: f32,
    pub cb: f32,
}

impl Margins {
    /// The whole image.
    pub const FULL: Self = Self {
        cl: 0.0,
        cr: 1.0,
        ct: 0.0,
        cb: 1.0,
    };
}

/// What darktable's `commit_params` gives the render (`dt_iop_ashift_data_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Committed {
    pub correction: Correction<f32>,
    pub margins: Margins,
}

/// darktable's `commit_params` (`ashift.c:5590-5628`): the generic model takes a focal
/// length of 28, no lens dependence and an aspect of 1; the margins are full where any
/// is not finite, darktable's NaN check. darktable also shows them full while its module
/// has focus; Apertrust's tool's Show on photo is to do so in the viewport (decision 124,
/// sub-issue 14), so here they are always the parameters'.
pub fn commit(params: &ParamValues) -> Committed {
    let specific = params.choice("mode") == SPECIFIC;
    let margins = Margins {
        cl: params.float("cl"),
        cr: params.float("cr"),
        ct: params.float("ct"),
        cb: params.float("cb"),
    };
    let finite = [margins.cl, margins.cr, margins.ct, margins.cb]
        .iter()
        .all(|margin| margin.is_finite());
    Committed {
        correction: Correction {
            rotation: params.float("rotation"),
            lensshift_v: params.float("lensshift_v"),
            lensshift_h: params.float("lensshift_h"),
            shear: params.float("shear"),
            f_length_kb: if specific {
                params.float("f_length") * params.float("crop_factor")
            } else {
                DEFAULT_F_LENGTH
            },
            orthocorr: if specific {
                params.float("orthocorr")
            } else {
                0.0
            },
            aspect: if specific {
                params.float("aspect")
            } else {
                1.0
            },
        },
        margins: if finite { margins } else { Margins::FULL },
    }
}

impl Committed {
    /// darktable's `_isneutral` (`ashift.c:984-999`): the rotation, both shifts and the
    /// shear within 1e-4 of 0, the aspect of 1 and each margin of full (`feqf`).
    pub fn is_neutral(&self) -> bool {
        let near = |value: f32, to: f32| (value - to).abs() < 1e-4;
        let c = &self.correction;
        let m = &self.margins;
        near(c.rotation, 0.0)
            && near(c.lensshift_v, 0.0)
            && near(c.lensshift_h, 0.0)
            && near(c.shear, 0.0)
            && near(c.aspect, 1.0)
            && near(m.cl, 0.0)
            && near(m.cr, 1.0)
            && near(m.ct, 0.0)
            && near(m.cb, 1.0)
    }
}

/// The warp interpolator the image context names, as `apertrust-color` computes it.
pub fn interpolator(choice: WarpInterpolator) -> Interpolator {
    match choice {
        WarpInterpolator::Bilinear => Interpolator::Bilinear,
        WarpInterpolator::Bicubic => Interpolator::Bicubic,
        WarpInterpolator::Lanczos2 => Interpolator::Lanczos2,
        WarpInterpolator::Lanczos3 => Interpolator::Lanczos3,
    }
}

/// Its maps for `params` on `image`, none at the identity, which the planner then leaves
/// out, as darktable's piece copies its input.
pub fn geometry(params: &ParamValues, image: &ImageContext) -> Option<AshiftGeometry> {
    let committed = commit(params);
    (!committed.is_neutral()).then(|| AshiftGeometry {
        committed,
        interpolator: interpolator(image.warp_interpolator),
    })
}

/// One per-pixel pass writing the output region from the input region, its uniforms
/// [`Uniforms`], the tangents among them, or none at the identity and with darktable's
/// insane data, its output then its input as it is. The output region is
/// `ImageContext::output_region`, which the planner sets; outside a plan the whole
/// output at full resolution.
pub fn prepare(
    params: &ParamValues,
    image: &ImageContext,
    input: &ImageDesc,
) -> Result<Prepared, NotPorted> {
    let unchanged = || Prepared {
        output: *input,
        passes: Vec::new(),
        scratch: Vec::new(),
    };
    let Some(geometry) = geometry(params, image) else {
        return Ok(unchanged());
    };
    let Some(extent) = geometry.cropped_extent(input.extent) else {
        tracing::debug!(
            target: "pipe",
            "ashift has insane data, its output under 4 pixels on a side, so it is bypassed",
        );
        return Ok(unchanged());
    };
    let [x, y, width, height] = image.output_region.unwrap_or([0, 0, extent[0], extent[1]]);
    let uniforms = Uniforms {
        inverse: geometry.inverse_matrix(input.extent),
        clip: geometry.clip(extent, image.scale),
        scale_in: image.scale,
        scale_out: image.scale,
        output_origin: [x, y],
        input_origin: input.origin,
        input_size: [input.width, input.height],
        interpolator: geometry.interpolator as u32,
        bounds: input.bounds,
        tangents: tangents(&geometry.committed.correction, input.extent),
    };
    Ok(Prepared {
        output: ImageDesc {
            width,
            height,
            ..*input
        },
        passes: vec![Pass::per_pixel(uniforms.bytes(), Vec::new())],
        scratch: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
