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
//! For the Lensfun method, [`lensfun`] reads lensfun's database once from the package's
//! resources, each file checked against the SHA-256 its build script wrote, or says why it
//! is unavailable (decision 165); [`lensfun::defaults`] gives the method's defaults for
//! the photo from it, darktable's `reload_defaults`, with the automatic scale the tool
//! asks for ([`LENSFUN_AUTOSCALE`]); and [`lensfun::prepare`] renders it in correct mode
//! and in distort mode, darktable's `_commit_params_lf` and `_process_lf` with lensfun's
//! maps, its projections and distort mode's Newton inverses among them, computed at every
//! pixel, in the same kernel's `lensfun_vignette` and `lensfun_main`, its region and point
//! maps the [`LensfunGeometry`]. [`shading_overcorrected`] is its warning that vignetting
//! may be corrected twice, darktable 5.8.0's, for the tool beside the corrections done.
//! Its `prepare` gives notes with its passes (decision 171): why it corrects nothing,
//! where the camera or the lens is not detected or not found, and that warning. Its tool's
//! camera and lens lists come on request, `text_choices`, with what a choice writes,
//! `text_chosen` (decision 171).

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
    Operation, Param, ParamValues, Pass, PassKind, PrepareError, Prepared, Provenance, Resource,
    Schema, Scratch, SetupWork, Slot, Stage, TextChoices, Unavailable, Value, WarpInterpolator,
};
pub use geometry::{LensGeometry, LensfunGeometry};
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
    ) -> Result<Prepared, PrepareError> {
        prepare(params, image, input)
    }

    /// A search of the Lensfun method's distort mode a plan on the engine thread deferred
    /// ([`lensfun::run_setup`], decision 179).
    fn run_setup(&self, work: &SetupWork) {
        lensfun::run_setup(work);
    }

    /// Only the Lensfun method gives notes ([`lensfun::NOTES`]): the embedded method and
    /// only manual vignette give none.
    fn can_note(&self, params: &ParamValues) -> bool {
        params.choice("method") == LENSFUN
    }

    fn geometry(&self, params: &ParamValues, image: &ImageContext) -> Option<Box<dyn Geometry>> {
        if params.choice("method") == LENSFUN {
            return lensfun::geometry(params, image)
                .map(|geometry| Box::new(geometry) as Box<dyn Geometry>);
        }
        geometry(params, image).map(|geometry| Box::new(geometry) as Box<dyn Geometry>)
    }

    /// [`LENSFUN_AUTOSCALE`]: the Lensfun method's automatic scale, [`lensfun_autoscale`];
    /// [`CORRECTIONS_DONE`]: the option of [`MODIFY_FLAGS`] the corrections done name,
    /// [`corrections_done`], none where the embedded method refuses the settings;
    /// [`LENSFUN_MIN_FOCAL`], [`LENSFUN_MAX_FOCAL`] and [`LENSFUN_MIN_APERTURE`]: the range
    /// of the lens the stored names find, [`lensfun_range`], for the lists of the tool's
    /// focal length, aperture and distance (decision 171).
    fn computed(
        &self,
        id: &str,
        params: &ParamValues,
        image: &ImageContext,
        _input: &ImageDesc,
    ) -> Option<f32> {
        match id {
            LENSFUN_AUTOSCALE => lensfun_autoscale(params, image),
            // A whole number from 0 to 7, exact in an `f32`.
            CORRECTIONS_DONE => corrections_done(params, image).map(|done| done as f32),
            LENSFUN_MIN_FOCAL | LENSFUN_MAX_FOCAL | LENSFUN_MIN_APERTURE => {
                lensfun_range(id, params)
            }
            _ => None,
        }
    }

    /// The Lensfun method's camera and lens lists from lensfun's database
    /// ([`lensfun::text_choices_with`]).
    fn text_choices(
        &self,
        param: &str,
        params: &ParamValues,
        image: &ImageContext,
        typed: Option<&str>,
    ) -> Result<Option<TextChoices>, Unavailable> {
        lensfun::text_choices_with(lensfun::database(), param, params, image, typed)
    }

    /// What a camera or a lens chosen writes ([`lensfun::text_chosen_with`]).
    fn text_chosen(
        &self,
        param: &str,
        params: &ParamValues,
        image: &ImageContext,
    ) -> Vec<(&'static str, Value)> {
        lensfun::text_chosen_with(lensfun::database(), param, params, image)
    }
}

/// The id of what [`Operation::computed`] gives: the Lensfun method's automatic scale,
/// darktable's Scale's auto button (`_autoscale_pressed_lf`).
pub const LENSFUN_AUTOSCALE: &str = "lensfun_autoscale";

/// The ids of what [`Operation::computed`] gives for the lens the Lensfun method's stored
/// names find (`lens.cc`'s `_lens_set`, which cuts the lists of focal length, aperture and
/// distance to it): its `MinFocal`, its `MaxFocal` and its widest aperture, `MinAperture`,
/// each none where no lens is found.
pub const LENSFUN_MIN_FOCAL: &str = "lensfun_min_focal";
pub const LENSFUN_MAX_FOCAL: &str = "lensfun_max_focal";
pub const LENSFUN_MIN_APERTURE: &str = "lensfun_min_aperture";

/// The id of what [`Operation::computed`] gives: the corrections done, for the tool's
/// readout (decision 171), the option of [`MODIFY_FLAGS`] whose bits they are.
pub const CORRECTIONS_DONE: &str = "corrections_done";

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
    // The Lensfun method's (decision 171).
    notes: &lensfun::NOTES,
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

/// The Lensfun method's modes, darktable's `dt_iop_lens_mode_t`: correct the lens's
/// flaws, or add them.
pub const MODES: [&str; 2] = ["correct", "distort"];
pub const CORRECT: u32 = 0;
pub const DISTORT: u32 = 1;

/// The Lensfun method's target geometries, darktable's `dt_iop_lens_lenstype_t` in its
/// order, which is lensfun's `lfLensType`, named from its descriptions. `unknown` is kept
/// for an imported edit, never offered (`docs/ports/lens-lensfun.md`, Parameters).
pub const TARGET_GEOMS: [&str; 9] = [
    "unknown",
    "rectilinear",
    "fisheye",
    "panoramic",
    "equirectangular",
    "orthographic",
    "stereographic",
    "equisolid",
    "thoby",
];
pub const RECTILINEAR: u32 = 1;

/// A Lensfun number darktable's introspection gives no range: any finite float, as its
/// `float` without `$MIN` and `$MAX`.
const fn unbounded(name: &'static str) -> Param {
    Param::float(name, 0.0, -f32::MAX, f32::MAX)
}

/// A name of darktable's `char[128]`: text of at most 127 bytes, empty by default.
const fn name(name: &'static str) -> Param {
    Param {
        name,
        kind: Kind::Text {
            default: "",
            max_bytes: lensfun::defaults::NAME_BYTES,
        },
    }
}

/// darktable `dt_iop_lens_params_t` version 10, with its introspection's ranges and
/// defaults: the Lensfun method's fields, then the embedded-metadata method's and the
/// manual vignette's. Left out: version 1 of the embedded algorithm (`md_version`) and its
/// `scale_md_v1`, and `has_been_set`, since an edit always holds its values
/// (`docs/ports/lens.md`, Parameters). The camera's and the lens's names, `camera` and
/// `lens`, are text of at most darktable's 127 bytes (decision 169), the names the lookup
/// searches by.
///
/// The Lensfun method's fields are additions, so the version stays 1 (decision 43): an
/// edit saved before them holds none, and each resolves over [`defaults`] for its photo,
/// which renders the same, since its method is never Lensfun, which was not offered.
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
        Param {
            name: "inverse",
            kind: Kind::Choice {
                default: CORRECT,
                choices: &MODES,
            },
        },
        Param::float("scale", 1.0, 0.1, 2.0),
        unbounded("crop"),
        unbounded("focal"),
        unbounded("aperture"),
        unbounded("distance"),
        Param {
            name: "target_geom",
            kind: Kind::Choice {
                default: RECTILINEAR,
                choices: &TARGET_GEOMS,
            },
        },
        name("camera"),
        name("lens"),
        Param::flag("tca_override", false),
        Param::float("tca_r", 1.0, 0.99, 1.01),
        Param::float("tca_b", 1.0, 0.99, 1.01),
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

/// darktable's `reload_defaults` (`lens.cc:3816-3953`): embedded metadata where the photo
/// carries corrections, else Lensfun; every correction, but distortion and vignetting on a
/// monochrome photo; and the Lensfun method's fields from the EXIF and lensfun's database
/// ([`lensfun::defaults::reload_defaults`]). Where the database is unavailable, the
/// Lensfun fields are those darktable gives when no camera is found: the EXIF's, scale 1,
/// rectilinear.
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
    let lensfun = lensfun::defaults::reload_defaults(lensfun::database().ok(), image);
    values.set("method", Value::Choice(method));
    values.set("modify_flags", Value::Choice(lensfun.modify_flags));
    for (name, value) in [
        ("scale", lensfun.scale),
        ("crop", lensfun.crop),
        ("focal", lensfun.focal),
        ("aperture", lensfun.aperture),
        ("distance", lensfun.distance),
    ] {
        values.set(name, Value::Float(value));
    }
    values.set("target_geom", Value::Choice(lensfun.target_geom));
    values.set("camera", Value::Text(lensfun.camera));
    values.set("lens", Value::Text(lensfun.lens));
    values
}

/// darktable's automatic scale for the Lensfun method's `params` on `image`
/// (`_autoscale_pressed_lf`): the first lens the lens's name finds on the camera the
/// camera's name alone finds, or on every mount without one, at the full-resolution size,
/// 1 where no lens is found. The names are the parameters' `camera` and `lens`. `None`
/// where lensfun's database is unavailable.
pub fn lensfun_autoscale(params: &ParamValues, image: &ImageContext) -> Option<f32> {
    let database = lensfun::database().ok()?;
    // darktable's tool searches the stored camera by its model alone; none without one.
    let camera = lensfun::stored_camera(database, params.text("camera"));
    Some(lensfun::defaults::autoscale(
        database,
        camera,
        &lensfun::defaults::Autoscale {
            lens: params.text("lens"),
            modify_flags: params.choice("modify_flags"),
            inverse: params.choice("inverse") == DISTORT,
            crop: params.float("crop"),
            focal: params.float("focal"),
            aperture: params.float("aperture"),
            distance: params.float("distance"),
            target_geom: params.choice("target_geom"),
        },
        [image.width, image.height],
    ))
}

/// What the lens of the Lensfun method's stored names says of itself, by the id of
/// [`LENSFUN_MIN_FOCAL`], [`LENSFUN_MAX_FOCAL`] or [`LENSFUN_MIN_APERTURE`]: the first lens
/// the lens's name finds on the camera the camera's name alone finds, or on every mount
/// without one, as [`lensfun_autoscale`] searches it. `None` where no lens is found, where
/// the name is empty, or where lensfun's database is unavailable.
pub fn lensfun_range(id: &str, params: &ParamValues) -> Option<f32> {
    let database = lensfun::database().ok()?;
    let camera = lensfun::stored_camera(database, params.text("camera"));
    let lens = lensfun::stored_lens(database, camera, params.text("lens"))?;
    match id {
        LENSFUN_MIN_FOCAL => Some(lens.min_focal),
        LENSFUN_MAX_FOCAL => Some(lens.max_focal),
        LENSFUN_MIN_APERTURE => Some(lens.min_aperture),
        _ => None,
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

/// The embedded and the only manual vignette methods' maps for `params` on `image`: none
/// where the warp moves no pixel, or where [`commit`] refuses the settings, which
/// `prepare` reports; the Lensfun method's are [`lensfun::geometry`]. darktable's point maps return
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

/// The corrections done for the tool's readout (decision 25), as the option of
/// [`MODIFY_FLAGS`] whose bits they are, which the readout shows: darktable's
/// `_check_corrections_md` on what `params` commit on `image`, or for the Lensfun method
/// what lensfun's `Initialize` adds ([`lensfun::corrections_done_with`]), none (0) where
/// lensfun's database is unavailable, which finds no lens (decision 171).
/// `None` where [`commit`] refuses the embedded method's settings, as `prepare` does.
pub fn corrections_done(params: &ParamValues, image: &ImageContext) -> Option<u32> {
    if params.choice("method") == LENSFUN {
        return Some(lensfun::corrections_done_with(
            lensfun::database(),
            params,
            image,
        ));
    }
    let committed = commit(params, image).ok()?;
    Some(modify_flags_of(committed.corrections_done()))
}

/// The shading warning for the tool, darktable 5.8.0's "vignetting may be overcorrected"
/// (`_shading_overcorrected`, `_display_errors`), for an instance that is on: whether the
/// Lensfun method corrects in correct mode the vignetting the camera's shading
/// compensation already corrected ([`lensfun::shading_overcorrected_with`] over lensfun's
/// database, read only where the rest holds). False for every other method, and where
/// lensfun's database is unavailable (decision 171).
pub fn shading_overcorrected(params: &ParamValues, image: &ImageContext) -> bool {
    lensfun::shading_overcorrected_with(lensfun::database, params, image)
}

/// One pass of the kernel with `uniforms` and `table`, its images at bindings 0 and 1 as
/// `images` names them, the uniforms at 2 and the table at 3, over `size`, the output's
/// where `None`: every pass of both methods binds those four.
fn pass(
    entry_point: &'static str,
    size: Option<[u32; 2]>,
    uniforms: &[u8],
    table: &[u8],
    images: [(u32, Resource); 2],
) -> Pass {
    Pass {
        entry_point,
        kind: PassKind::PerPixel,
        params: uniforms.to_vec(),
        tables: vec![table.to_vec()],
        bindings: images
            .into_iter()
            .chain([(2, Resource::Uniforms), (3, Resource::Table(0))])
            .map(|(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size,
        strips: None,
        bands: false,
        frozen_in_drag: false,
    }
}

/// The render of the Lensfun method is [`lensfun::prepare`]'s; of the others, darktable's
/// two loops (decision 167): where the vignetting's flag or the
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
) -> Result<Prepared, PrepareError> {
    if params.choice("method") == LENSFUN {
        return lensfun::prepare(params, image, input);
    }
    let committed = commit(params, image)?;
    if committed.is_identity() {
        return Ok(Prepared {
            output: *input,
            passes: Vec::new(),
            scratch: Vec::new(),
            readouts: Vec::new(),
            notes: Vec::new(),
            deferred: Vec::new(),
        });
    }
    // The gain alone: no knots, no flags for the kernel, so the derivative entry points,
    // bound as this pass, give 0, which is every fine-tune's derivative here.
    let gain_only = committed.copies();
    if !gain_only && image.warp_interpolator != WarpInterpolator::Bicubic {
        return Err(NotPorted {
            operation: MANIFEST.id,
            what: "warp interpolators other than bicubic",
        }
        .into());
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
    let pass = |entry_point, size, bindings| pass(entry_point, size, &uniforms, &table, bindings);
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
            notes: Vec::new(),
            deferred: Vec::new(),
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
        notes: Vec::new(),
        deferred: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
