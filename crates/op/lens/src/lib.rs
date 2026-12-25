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

//! Lens correction, ported from darktable (`src/iop/lens.cc`, `docs/ports/lens.md`): the
//! embedded-metadata method, which corrects distortion, transverse chromatic aberration
//! and vignetting from the corrections the raw records, each channel sampled at its own
//! warped position; the only manual vignette method; and the manual vignette correction,
//! which both apply first.
//!
//! On the CPU: the manifest and schema, the defaults from the photo, [`commit`],
//! darktable's `commit_params` with version 2's tables for a DNG's, Sony's, Fujifilm's,
//! Olympus's and Panasonic's corrections, their automatic scale and their tangents by dual numbers
//! ([`Dual`]), and the manual vignette's spline; the [`LensGeometry`] of darktable's
//! region and point maps with a tile's region holding every mirrored tap, `prepare`'s
//! passes, uniforms and table, and the corrections done for the tool's readout. On the
//! GPU, its kernel, `slang/lens.slang`: darktable 5.8.0's `process` and `_process_md` in
//! their two loops, the manual vignette's gain and the vignetting, then the warp through
//! `apertrust-color`'s bicubic taps, with the warp's derivative entry points (decision
//! 167). [`Lens`] is the operation, whose `defaults`, `prepare` and `geometry` are this
//! crate's functions of those names.
//!
//! For the Lensfun method, not ported yet ([`NotPorted`]), [`lensfun`] reads lensfun's
//! database once from the package's resources, each file checked against the SHA-256 its
//! build script wrote, or says why it is unavailable (decision 165).

mod geometry;
pub mod lensfun;
mod setup;
mod spline;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use apertrust_color::dual::{Dual, SLOTS};
use apertrust_color::interpolation::Interpolator;
use apertrust_plugin::{
    Binding, Domain, Geometry, ImageContext, ImageDesc, Kernel, Kind, Manifest, NotPorted,
    Operation, Param, ParamValues, Pass, PassKind, Prepared, Provenance, Resource, Schema, Scratch,
    Slot, Stage, Value, WarpInterpolator,
};
pub use geometry::LensGeometry;
pub use setup::{
    Committed, KNOTS, ManualVignette, Splines, Uniforms, VIGNETTE_ENTRIES, commit, is_monochrome,
};
pub use spline::{Scalar, interpolate};

/// Generated from `slang/lens.slang`, with its derivative entry points, which take four
/// parameters: the fine-tunes of distortion, vignetting, TCA red and TCA blue.
pub const KERNEL: Kernel = Kernel {
    name: "lens",
    wgsl: include_str!("../generated/lens.wgsl"),
    derivatives: true,
};

/// Lens correction's operation.
pub struct Lens;

impl Operation for Lens {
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
    id: "lens",
    version: 1,
    // darktable's v5.0 order: after denoise (profiled) (9), before chromatic
    // aberrations (13.5) and haze removal (14).
    slot: Slot {
        stage: Stage::CameraRgb,
        order: 13.0,
    },
    second_slot: None,
    domain: Domain::Scene,
    // Background only: it moves pixels, and its maps carry layers' masks (decision 16).
    layers: false,
    differentiable: true,
    // A gather whose reach is its geometry's input region.
    radius: 0,
    // darktable's lens correction has no `init` and no auto-applied preset.
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: Some(Provenance {
        darktable_module: "lens",
        release: "5.8.0",
        commit: "f3d053079a",
        sources: &[
            "src/iop/lens.cc",
            "src/common/interpolation.c",
            "src/common/math.h",
        ],
    }),
};

/// The correction methods, darktable's `dt_iop_lens_method_t`.
pub const METHODS: [&str; 3] = ["embedded_metadata", "lensfun", "only_vignette"];
pub const EMBEDDED_METADATA: u32 = 0;
pub const LENSFUN: u32 = 1;
pub const ONLY_VIGNETTE: u32 = 2;

/// darktable's `dt_iop_lens_modify_flag_t`: the corrections' bits.
pub const TCA: u32 = 1;
pub const VIGNETTING: u32 = 1 << 1;
pub const DISTORTION: u32 = 1 << 2;

/// The corrections, darktable's `dt_iop_lens_modflag_t` in its order, named from its
/// descriptions, and the bits of each.
pub const MODIFY_FLAGS: [&str; 8] = [
    "none",
    "all",
    "distortion_tca",
    "distortion_vignetting",
    "tca_vignetting",
    "distortion",
    "tca",
    "vignetting",
];
pub const MODIFY_FLAG_BITS: [u32; 8] = [
    0,
    DISTORTION | TCA | VIGNETTING,
    DISTORTION | TCA,
    DISTORTION | VIGNETTING,
    TCA | VIGNETTING,
    DISTORTION,
    TCA,
    VIGNETTING,
];
pub const ALL: u32 = 1;
pub const DISTORTION_VIGNETTING: u32 = 3;

/// The option of [`MODIFY_FLAGS`] whose bits are `bits`, of the three corrections.
pub fn modify_flags_of(bits: u32) -> u32 {
    MODIFY_FLAG_BITS
        .iter()
        .position(|&each| each == bits & (DISTORTION | TCA | VIGNETTING))
        .map_or(0, |index| index as u32)
}

/// darktable `dt_iop_lens_params_t` version 10, the fields the embedded-metadata method
/// and the manual vignette read, with its introspection's ranges and defaults. Version 1
/// of the embedded algorithm (`md_version`) and its `scale_md_v1` are left out, as is
/// `has_been_set`: an edit always holds its values (`docs/ports/lens.md`, Parameters).
/// Lensfun's fields join with its port.
pub static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        Param {
            name: "method",
            kind: Kind::Choice {
                default: LENSFUN,
                choices: &METHODS,
            },
        },
        Param {
            name: "modify_flags",
            kind: Kind::Choice {
                default: ALL,
                choices: &MODIFY_FLAGS,
            },
        },
        Param::float("cor_dist_ft", 1.0, 0.0, 2.0),
        Param::float("cor_vig_ft", 1.0, 0.0, 2.0),
        Param::float("cor_ca_r_ft", 1.0, 0.0, 2.0),
        Param::float("cor_ca_b_ft", 1.0, 0.0, 2.0),
        Param::float("scale_md", 1.0, 0.1, 2.0),
        Param::float("v_strength", 0.0, 0.0, 1.0),
        Param::float("v_radius", 0.5, 0.0, 1.0),
        Param::float("v_steepness", 0.5, 0.0, 1.0),
    ],
};

/// darktable's `reload_defaults` (`lens.cc:3816-3953`) for the embedded-metadata method:
/// embedded metadata where the photo carries corrections, else Lensfun; every correction,
/// but distortion and vignetting on a monochrome photo. Lensfun's lens lookup joins with
/// its port.
pub fn defaults(image: &ImageContext) -> ParamValues {
    let mut values = SCHEMA.defaults();
    let corrections = image
        .camera
        .as_ref()
        .is_some_and(|camera| camera.lens_correction.is_some());
    let method = if corrections {
        EMBEDDED_METADATA
    } else {
        LENSFUN
    };
    let flags = if is_monochrome(image) {
        DISTORTION_VIGNETTING
    } else {
        ALL
    };
    values.set("method", Value::Choice(method));
    values.set("modify_flags", Value::Choice(flags));
    values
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

/// Its maps for `params` on `image`: none where the warp moves no pixel, or where
/// [`commit`] refuses the settings, which `prepare` reports. darktable's point maps return
/// false only with no corrections or no flags; leaving the maps out where the positions
/// are kept is decision 16's allowance ([`Committed::keeps_positions`]).
pub fn geometry(params: &ParamValues, image: &ImageContext) -> Option<LensGeometry> {
    let committed = commit(params, image).ok()?;
    let moves = committed.splines.nc > 0 && committed.flags != 0 && !committed.keeps_positions();
    moves.then(|| LensGeometry {
        committed,
        interpolator: interpolator(image.warp_interpolator),
    })
}

/// The corrections done for the tool's readout (decision 25): darktable's
/// `_check_corrections_md` on what `params` commit on `image`, as the option of
/// [`MODIFY_FLAGS`] whose bits they are, which the readout shows.
pub fn corrections_done(params: &ParamValues, image: &ImageContext) -> Result<u32, NotPorted> {
    Ok(modify_flags_of(commit(params, image)?.corrections_done()))
}

/// The render, darktable's two loops (decision 167): where the vignetting's flag or the
/// manual vignette is on, `vignette`, per pixel of the input buffer, applying the manual
/// vignette's gain and dividing each pixel by its brightness, into scratch of the input's
/// size, 16 bytes a pixel, bound in the output's place; then `main`, the warp, writing the
/// output region from that scratch, bound in the input's place, or from the input where
/// `vignette` does not run. Where the corrections copy ([`Committed::copies`]), as the
/// only manual vignette method does, `vignette` alone, the gain then darktable's copy,
/// writing the output. Both take the uniforms [`Uniforms`], the tangents among them, and
/// the table ([`Committed::table`]). None where the render changes no pixel, its output
/// then its input as it is. The output region is `ImageContext::output_region`, which
/// the planner sets for a geometry; where the warp moves no pixel, or outside a plan, the
/// input's own region. Warp interpolators other than bicubic are not ported yet
/// (`docs/ports/lens.md`, Deliberate differences, 5).
pub fn prepare(
    params: &ParamValues,
    image: &ImageContext,
    input: &ImageDesc,
) -> Result<Prepared, NotPorted> {
    let committed = commit(params, image)?;
    if committed.is_identity() {
        return Ok(Prepared {
            output: *input,
            passes: Vec::new(),
            scratch: Vec::new(),
            readouts: Vec::new(),
        });
    }
    // The gain alone: no knots, no flags for the kernel, so the derivative entry points,
    // bound as this pass, give 0, which is every fine-tune's derivative here.
    let gain_only = committed.copies();
    if !gain_only && image.warp_interpolator != WarpInterpolator::Bicubic {
        return Err(NotPorted {
            operation: MANIFEST.id,
            what: "warp interpolators other than bicubic",
        });
    }
    let [x, y, width, height] = if gain_only {
        input.region()
    } else {
        image.output_region.unwrap_or(input.region())
    };
    let [w2, h2, r] = Uniforms::centre(image.scale, input.extent);
    let uniforms = Uniforms {
        w2,
        h2,
        r,
        inv_scale_md: 1.0 / committed.scale_md,
        output_origin: [x, y],
        input_origin: input.origin,
        input_size: [input.width, input.height],
        nc: if gain_only {
            0
        } else {
            committed.splines.nc as u32
        },
        flags: if gain_only { 0 } else { committed.flags },
        bounds: input.bounds,
        interpolator: interpolator(image.warp_interpolator) as u32,
        strength: committed.vignette.map_or(0.0, |vignette| vignette.factor()),
        tangents: committed.tangents,
    }
    .bytes();
    let table = committed.table();
    let pass = |entry_point, size, bindings: [(u32, Resource); 2]| Pass {
        entry_point,
        kind: PassKind::PerPixel,
        params: uniforms.clone(),
        tables: vec![table.clone()],
        bindings: bindings
            .into_iter()
            .chain([(2, Resource::Uniforms), (3, Resource::Table(0))])
            .map(|(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size,
        strips: None,
        bands: false,
    };
    let input_size = Some([input.width, input.height]);
    if gain_only {
        return Ok(Prepared {
            output: *input,
            passes: vec![pass(
                "vignette",
                input_size,
                [(0, Resource::Input), (1, Resource::Output)],
            )],
            scratch: Vec::new(),
            readouts: Vec::new(),
        });
    }
    let mut passes = Vec::new();
    let mut scratch = Vec::new();
    let mut source = Resource::Input;
    if committed.flags & VIGNETTING != 0 || committed.vignette.is_some() {
        scratch.push(Scratch::per_pixel(input, 16));
        source = Resource::Scratch(0);
        passes.push(pass(
            "vignette",
            input_size,
            [(0, Resource::Input), (1, source)],
        ));
    }
    passes.push(pass("main", None, [(0, source), (1, Resource::Output)]));
    Ok(Prepared {
        output: ImageDesc {
            width,
            height,
            ..*input
        },
        passes,
        scratch,
        readouts: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
