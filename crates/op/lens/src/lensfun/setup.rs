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

//! The Lensfun method's setup and passes (`docs/ports/lens-lensfun.md`, Setup on the CPU
//! and Per pixel): darktable 5.8.0's `_commit_params_lf` (`lens.cc:2123-2240`), the
//! camera and the lens found by their stored names, the lens's TCA replaced by the
//! override; `_get_modifier` (1012), lensfun's modifier for one image size; and
//! `_process_lf` (1396) in correct mode, as `prepare`'s passes, `lensfun_vignette` and
//! `lensfun_main` in `slang/lens.slang`, with the modifier in their table ([`Table`]),
//! the projections among its maps. Distort mode is not ported yet.

use apertrust_lensfun::{
    CalibTca, CoordMap, Database, Lens as LfLens, LensType, Modifier, Modify, Projection, STAND_IN,
    Search, Settings, SubpixelMap, TcaModel,
};
use apertrust_plugin::{
    ImageContext, ImageDesc, NotPorted, ParamValues, Prepared, Resource, Scratch, WarpInterpolator,
};

use super::Unavailable;
use super::defaults::{lens_type, lensfun_mods};
use crate::setup::{ManualVignette, Splines, manual_vignette};
use crate::{
    DISTORT, DISTORTION, LensfunGeometry, MANIFEST, MODIFY_FLAG_BITS, SLOTS, TCA, Uniforms,
    VIGNETTING, interpolator, is_monochrome, modify_flags_of, pass,
};

/// The floats of the table the modifier takes, before the manual vignette's spline: the
/// embedded method's six rows of splines, whose place it takes.
pub const MODIFIER_FLOATS: usize = 6 * crate::KNOTS;

/// What `_commit_params_lf` gives the render, `dt_iop_lens_data_t`'s Lensfun part.
#[derive(Clone, Debug, PartialEq)]
pub struct Committed {
    /// The first lens `FindLenses(camera, NULL, lens, 0)` finds by the stored name, on the
    /// camera found or, with none, on every mount, copied, its TCA replaced by the
    /// override's; `None` with no name or none found.
    pub lens: Option<LfLens>,
    /// The crop factor of the first camera `FindCamerasExt(NULL, camera, 0)` finds by the
    /// stored model; 0 with none, as darktable's pipe data leaves it.
    pub crop: f32,
    /// What `Initialize` is asked for: the stored focal length, aperture, distance, scale
    /// and target geometry; the corrections, `_modflags_to_lensfun_mods` of the stored
    /// ones, TCA left out on a monochrome photo; and the mode.
    pub settings: Settings,
    /// The manual vignette correction, applied first, as for every method.
    pub vignette: Option<ManualVignette>,
}

/// darktable's `_commit_params_lf` for `params` on `image`, searching `database`, with the
/// manual vignette correction `commit_params` keeps for every method.
pub fn commit(database: &Database, params: &ParamValues, image: &ImageContext) -> Committed {
    let camera = params.text("camera");
    let cameras = if camera.is_empty() {
        Vec::new()
    } else {
        database.find_cameras_ext(None, Some(camera), Search::DEFAULT)
    };
    let camera = cameras.first().map(|found| found.entry);
    let name = params.text("lens");
    let lens = if name.is_empty() {
        None
    } else {
        database
            .find_lenses(camera, None, Some(name), Search::DEFAULT)
            .first()
            .map(|found| found.entry.clone())
    };
    // lensfun 0.3.4's path: the lens's TCA calibrations removed, and one linear at focal
    // 0 added, which interpolation takes as it is at any focal length above 0.
    let lens = lens.map(|mut lens| {
        if params.flag("tca_override") {
            lens.calib_tca = vec![CalibTca {
                model: TcaModel::Linear,
                focal: 0.0,
                terms: [
                    params.float("tca_r"),
                    params.float("tca_b"),
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ],
            }];
        }
        lens
    });
    let mut bits = MODIFY_FLAG_BITS
        .get(params.choice("modify_flags") as usize)
        .copied()
        .unwrap_or(0);
    if is_monochrome(image) {
        bits &= !TCA;
    }
    Committed {
        lens,
        crop: camera.map_or(0.0, |camera| camera.crop_factor),
        settings: Settings {
            focal: params.float("focal"),
            aperture: params.float("aperture"),
            distance: params.float("distance"),
            scale: params.float("scale"),
            target: lens_type(params.choice("target_geom")),
            flags: lensfun_mods(modify_flags_of(bits)),
            reverse: params.choice("inverse") == DISTORT,
        },
        vignette: manual_vignette(params),
    }
}

impl Committed {
    /// Whether darktable's render copies its input, after the manual vignette's gain: no
    /// lens, a lens with no maker, or no crop factor (`_process_lf`'s bypass).
    pub fn copies(&self) -> bool {
        self.lens.as_ref().is_none_or(|lens| lens.maker.is_none()) || self.crop <= 0.0
    }

    /// darktable's `_get_modifier` for an image of `size` pixels, each side truncated as
    /// its `int` parameters take them, with the mode flipped where `flip`, as
    /// `_distort_transform_lf` asks: lensfun's modifier with the callbacks `Initialize`
    /// adds, and the corrections it added. `None` without a lens.
    pub fn modifier(&self, size: [f32; 2], flip: bool) -> Option<(Modifier, Modify)> {
        let lens = self.lens.as_ref()?;
        let [width, height] = size.map(|side| side as i32);
        let mut modifier = Modifier::new(lens, self.crop, width, height);
        let done = modifier.initialize(
            lens,
            &Settings {
                reverse: self.settings.reverse != flip,
                ..self.settings
            },
        );
        Some((modifier, done))
    }

    /// darktable's `do_nan_checks` (`_commit_params_lf`): on unless the target geometry is
    /// rectilinear or the lens's own, so only with a projection. Where it is on, a channel
    /// whose position lensfun gives as NaN or an infinity is written 0.
    pub fn nan_checks(&self) -> bool {
        let target = self.settings.target;
        target != LensType::Rectilinear
            && self
                .lens
                .as_ref()
                .is_none_or(|lens| lens.lens_type != target)
    }

    /// The corrections done, `_modflags_from_lensfun_mods` of what `Initialize` adds at
    /// the photo's size, as `_commit_params_lf` computes them for the tool, as the option
    /// of [`MODIFY_FLAGS`](crate::MODIFY_FLAGS) whose bits they are: none without a lens.
    /// darktable computes them whether or not its render copies.
    pub fn corrections_done(&self, image: &ImageContext) -> u32 {
        let Some((_, done)) = self.modifier([image.width as f32, image.height as f32], false)
        else {
            return 0;
        };
        let mut bits = 0;
        for (modify, bit) in [
            (Modify::DISTORTION, DISTORTION),
            (Modify::TCA, TCA),
            (Modify::VIGNETTING, VIGNETTING),
        ] {
            if done.intersects(modify) {
                bits |= bit;
            }
        }
        modify_flags_of(bits)
    }
}

/// The modifier in the kernel's table, `Modifier` in `slang/common/lensfun.slang`: four
/// floats of its frame, four of devignetting, four naming the maps, four of the
/// distortion's terms, eight of TCA's, four of the projection, four of the NaN checks,
/// four of the frame's rounding and four of the stand-in's image, then 0 up to
/// [`MODIFIER_FLOATS`]. Only the maps of correct mode: the scale, one or two
/// projection maps, a distortion and TCA, each at most once, in lensfun's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Table {
    /// `NormScale`, `CenterX`, `CenterY` and `NormUnScale`, rounded to f32.
    pub frame: [f32; 4],
    /// Devignetting's `k1`, `k2` and `k3`, and `1 / AspectRatioCorrection`.
    pub vignetting: [f32; 4],
    /// The scale map's factor, 1 without one; the distortion's model, 0 none, 1 poly3, 2
    /// poly5 and 3 ptlens; TCA's, 0 none, 1 linear and 2 poly3; and 1 where devignetting
    /// is on, else 0.
    pub maps: [f32; 4],
    /// poly3's `k1` and `1 − k1`, poly5's `k1` and `k2`, ptlens's `a`, `b`, `c` and `d =
    /// 1 − a − b − c`, each rounded from double as lensfun rounds them.
    pub distortion: [f32; 4],
    /// linear's `kr` and `kb`; poly3's `vr`, `vb`, `cr`, `cb`, `br` and `bb`.
    pub tca: [f32; 8],
    /// The first and second projection maps, each its place in [`Projection::ALL`] from 1,
    /// 0 for none, then their `dist` and `inv_dist`, which lensfun gives both.
    pub projection: [f32; 4],
    /// 1 where darktable's NaN checks are on ([`Committed::nan_checks`]), else 0; three
    /// floats of 0.
    pub checks: [f32; 4],
    /// What rounding `NormScale`, `CenterX` and `CenterY` to f32 left, each double less
    /// its [`frame`](Self::frame) value, rounded to f32, then 0: with them the kernel
    /// rounds `X · NormScale − CenterX` from double once, as lensfun does, even where it
    /// nearly cancels, on the image's centre lines, where a projection near its pole
    /// multiplies what is left by millions.
    pub rounding: [f32; 4],
    /// Where lensfun's second projection map sends the first's constant stand-in for
    /// infinity, `ModifyCoord_Geom_Thoby_ERect`'s `(1.6e16, 1.6e16)` beyond the model's rim
    /// or `ModifyCoord_Geom_Stereographic_ERect`'s `(0, 1.6e16)` at the centre, then 1
    /// where that is finite, else all 0: the second map takes the sine and the tangent of
    /// 10¹⁶ radians there, which lensfun reduces in double and f32 cannot, so the setup
    /// computes it once for every pixel that reaches it.
    pub stand_in: [f32; 4],
}

impl Table {
    /// The table of `modifier`'s callbacks in correct mode, the NaN checks off; `None` for
    /// one the kernel does not hold yet: distort mode's inverses, a scale or a projection
    /// after the distortion or a scale after a projection, or devignetting's reverse,
    /// vignetting. Distort mode's scale alone, with no inverse before it, reads as correct
    /// mode's: callers refuse distort mode first.
    pub fn of(modifier: &Modifier) -> Option<Table> {
        let frame = [
            modifier.norm_scale,
            modifier.center_x,
            modifier.center_y,
            modifier.norm_unscale,
        ];
        let rest = |value: f64| (value - f64::from(value as f32)) as f32;
        let mut table = Table {
            frame: frame.map(|value| value as f32),
            rounding: [rest(frame[0]), rest(frame[1]), rest(frame[2]), 0.0],
            maps: [1.0, 0.0, 0.0, 0.0],
            ..Table::default()
        };
        let mut distorted = false;
        let mut projections = 0;
        for callback in modifier.coord_maps() {
            match callback.map {
                // Correct mode's scale comes first, at priority 100.
                CoordMap::Scale { factor } if !distorted && projections == 0 => {
                    table.maps[0] = factor;
                }
                // Then the projection's one or two maps, at 500, of one dist and inv_dist.
                CoordMap::Geometry {
                    projection,
                    dist,
                    inv_dist,
                } if !distorted && projections < 2 => {
                    if projections == 1 && table.projection[2..] != [dist, inv_dist] {
                        return None;
                    }
                    let kind = Projection::ALL
                        .iter()
                        .position(|each| *each == projection)
                        .expect("every projection is listed")
                        + 1;
                    table.projection[projections] = kind as f32;
                    table.projection[2..].copy_from_slice(&[dist, inv_dist]);
                    projections += 1;
                }
                CoordMap::DistPoly3 { k1 } => {
                    table.maps[1] = 1.0;
                    table.distortion = [k1, (1.0 - f64::from(k1)) as f32, 0.0, 0.0];
                }
                CoordMap::DistPoly5 { k1, k2 } => {
                    table.maps[1] = 2.0;
                    table.distortion = [k1, k2, 0.0, 0.0];
                }
                CoordMap::DistPtLens { a, b, c } => {
                    table.maps[1] = 3.0;
                    let d = (1.0 - f64::from(a) - f64::from(b) - f64::from(c)) as f32;
                    table.distortion = [a, b, c, d];
                }
                CoordMap::Scale { .. }
                | CoordMap::UnDistPoly3 { .. }
                | CoordMap::UnDistPoly5 { .. }
                | CoordMap::UnDistPtLens { .. }
                | CoordMap::Geometry { .. } => return None,
            }
            distorted |= table.maps[1] != 0.0;
        }
        if projections == 2 {
            table.stand_in = stand_in(&table.projection);
        }
        for callback in modifier.subpixel_maps() {
            match callback.map {
                SubpixelMap::TcaLinear { kr, kb } => {
                    table.maps[2] = 1.0;
                    table.tca[..2].copy_from_slice(&[kr, kb]);
                }
                SubpixelMap::TcaPoly3 { terms } => {
                    table.maps[2] = 2.0;
                    table.tca[..6].copy_from_slice(&terms);
                }
                SubpixelMap::UnTcaLinear { .. } | SubpixelMap::UnTcaPoly3 { .. } => {
                    return None;
                }
            }
        }
        for callback in modifier.colour_maps() {
            if callback.map.reverse {
                return None;
            }
            let [k1, k2, k3] = callback.map.terms;
            table.vignetting = [k1, k2, k3, callback.map.to_diagonal];
            table.maps[3] = 1.0;
        }
        Some(table)
    }

    /// The kernel's table: [`MODIFIER_FLOATS`] floats of the modifier, then, with the
    /// manual vignette on, its spline's 512 entries, little-endian f32, at the place the
    /// embedded method's table holds it.
    pub fn bytes(&self, vignette: Option<&ManualVignette>) -> Vec<u8> {
        let mut floats = Vec::with_capacity(MODIFIER_FLOATS);
        for row in [&self.frame, &self.vignetting, &self.maps, &self.distortion] {
            floats.extend_from_slice(row);
        }
        floats.extend_from_slice(&self.tca);
        floats.extend_from_slice(&self.projection);
        floats.extend_from_slice(&self.checks);
        floats.extend_from_slice(&self.rounding);
        floats.extend_from_slice(&self.stand_in);
        floats.resize(MODIFIER_FLOATS, 0.0);
        if let Some(vignette) = vignette {
            floats.extend(vignette.spline());
        }
        floats
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }
}

/// [`Table::stand_in`] for the two projection maps `projection` names, with their `dist`
/// and `inv_dist`.
fn stand_in(projection: &[f32; 4]) -> [f32; 4] {
    let map = |at: usize| Projection::ALL[projection[at] as usize - 1];
    let [dist, inv_dist] = [projection[2], projection[3]];
    let point = match map(0) {
        Projection::ThobyERect => [STAND_IN, STAND_IN],
        Projection::StereographicERect => [0.0, STAND_IN],
        _ => return [0.0; 4],
    };
    let second = map(1);
    let [x, y] = second.apply(point, dist, inv_dist);
    if second.finite(point, dist, inv_dist) && x.is_finite() && y.is_finite() {
        [x, y, 1.0, 0.0]
    } else {
        [0.0; 4]
    }
}

fn not_ported(what: &'static str) -> NotPorted {
    NotPorted {
        operation: MANIFEST.id,
        what,
    }
}

/// The image's size at the pipe's scale as darktable's `_process_lf` and
/// `_modify_roi_in_lf` take it, `roi_in->scale · piece->buf_in.width`, in f32.
pub fn pipe_size(scale: f32, extent: [u32; 2]) -> [f32; 2] {
    extent.map(|side| scale * side as f32)
}

/// The Lensfun method's maps for `params` on `image`: none where lensfun's database is
/// unavailable, where the render copies, where its maps move no pixel (vignetting
/// alone), or for what `prepare` does not port yet, distort mode.
pub fn geometry(params: &ParamValues, image: &ImageContext) -> Option<LensfunGeometry> {
    let committed = commit(super::database().ok()?, params, image);
    if committed.copies() || committed.settings.reverse {
        return None;
    }
    let (modifier, _) = committed.modifier([image.width as f32, image.height as f32], false)?;
    Table::of(&modifier)?;
    let warps = !modifier.coord_maps().is_empty() || !modifier.subpixel_maps().is_empty();
    warps.then(|| LensfunGeometry {
        committed,
        interpolator: interpolator(image.warp_interpolator),
    })
}

/// The Lensfun method's render ([`prepare_with`]) over lensfun's database, read once.
///
/// # Errors
///
/// What [`prepare_with`] does not port.
pub fn prepare(
    params: &ParamValues,
    image: &ImageContext,
    input: &ImageDesc,
) -> Result<Prepared, NotPorted> {
    prepare_with(super::database(), params, image, input)
}

/// The Lensfun method's render in correct mode, darktable's two loops (decision 167):
/// where devignetting or the manual vignette is on, `lensfun_vignette`, per pixel of the
/// input buffer, into scratch of the input's size, 16 bytes a pixel, bound in the
/// output's place; then `lensfun_main`, every channel's position through lensfun's maps
/// and sampled from that scratch, or from the input where `lensfun_vignette` does not
/// run, writing the output region. Where no map moves a pixel, `lensfun_vignette` alone
/// writes the output; where darktable copies (no lens, no maker or no crop factor), the
/// manual vignette's gain alone. None where the render changes no pixel. Both take the
/// embedded method's uniforms, with no knots and no flags, so the derivative entry points
/// bound as `lensfun_main` give 0, and the table [`Table::bytes`].
///
/// # Errors
///
/// `NotPorted` where lensfun's database is unavailable (`Unavailable`, which the tool
/// reports), in distort mode, and for warp interpolators other than bicubic.
pub fn prepare_with(
    database: Result<&Database, &Unavailable>,
    params: &ParamValues,
    image: &ImageContext,
    input: &ImageDesc,
) -> Result<Prepared, NotPorted> {
    let database =
        database.map_err(|_| not_ported("the Lensfun method without lensfun's database"))?;
    let committed = commit(database, params, image);
    let vignette = committed.vignette;
    let size = pipe_size(image.scale, input.extent);
    let (table, warps) = if committed.copies() {
        (Table::default(), false)
    } else {
        if committed.settings.reverse {
            return Err(not_ported("the Lensfun method's distort mode"));
        }
        let (modifier, _) = committed
            .modifier(size, false)
            .expect("a lens where the render does not copy");
        let mut table =
            Table::of(&modifier).ok_or(not_ported("the Lensfun method's distort mode"))?;
        table.checks[0] = if committed.nan_checks() { 1.0 } else { 0.0 };
        let warps = !modifier.coord_maps().is_empty() || !modifier.subpixel_maps().is_empty();
        (table, warps)
    };
    let devignettes = table.maps[3] != 0.0;
    if !warps && !devignettes && vignette.is_none() {
        return Ok(Prepared {
            output: *input,
            passes: Vec::new(),
            scratch: Vec::new(),
            readouts: Vec::new(),
        });
    }
    if warps && image.warp_interpolator != WarpInterpolator::Bicubic {
        return Err(not_ported("warp interpolators other than bicubic"));
    }
    let [x, y, width, height] = if warps {
        image.output_region.unwrap_or(input.region())
    } else {
        input.region()
    };
    let [w2, h2, r] = Uniforms::centre(image.scale, input.extent);
    let uniforms = Uniforms {
        w2,
        h2,
        r,
        inv_scale_md: 1.0,
        output_origin: [x, y],
        input_origin: input.origin,
        input_size: [input.width, input.height],
        nc: 0,
        flags: 0,
        bounds: input.bounds,
        interpolator: interpolator(image.warp_interpolator) as u32,
        strength: vignette.map_or(0.0, |vignette| vignette.factor()),
        tangents: [Splines::zero(); SLOTS],
    }
    .bytes();
    let table = table.bytes(vignette.as_ref());
    let pass = |entry_point, size, bindings| pass(entry_point, size, &uniforms, &table, bindings);
    let input_size = Some([input.width, input.height]);
    if !warps {
        return Ok(Prepared {
            output: *input,
            passes: vec![pass(
                "lensfun_vignette",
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
    if devignettes || vignette.is_some() {
        scratch.push(Scratch::per_pixel(input, 16));
        source = Resource::Scratch(0);
        passes.push(pass(
            "lensfun_vignette",
            input_size,
            [(0, Resource::Input), (1, source)],
        ));
    }
    passes.push(pass(
        "lensfun_main",
        None,
        [(0, source), (1, Resource::Output)],
    ));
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
