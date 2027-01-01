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
//! `_process_lf` (1396) in both modes, correct and distort, as `prepare`'s passes,
//! `lensfun_vignette` and `lensfun_main` in `slang/lens.slang`, with the modifier in their
//! table ([`Table`]), the projections and distort mode's inverses among its maps.

use std::sync::LazyLock;

use apertrust_lensfun::{
    CalibTca, CoordMap, Database, Lens as LfLens, LensType, Modifier, Modify, Projection, STAND_IN,
    Settings, SubpixelMap, TcaModel,
};
use apertrust_plugin::{
    ImageContext, ImageDesc, NotPorted, ParamValues, PrepareError, Prepared, Resource, Scratch,
    SetupWork, WarpInterpolator,
};

use super::Unavailable;
use super::defaults::{lens_type, lensfun_mods};
use super::rim::{Rim, Search};
use super::{kept, notes};
use crate::setup::{ManualVignette, Splines, manual_vignette};
use crate::{
    CORRECT, DISTORT, DISTORTION, LENSFUN, LensfunGeometry, MANIFEST, MODIFY_FLAG_BITS, SLOTS, TCA,
    Uniforms, VIGNETTE_ENTRIES, VIGNETTING, interpolator, is_monochrome, modify_flags_of, pass,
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

/// darktable's `_commit_params_lf` for `params` on `image`, searching `database`, each
/// search kept (`kept`), with the manual vignette correction `commit_params` keeps for
/// every method.
pub fn commit(
    database: &'static Database,
    params: &ParamValues,
    image: &ImageContext,
) -> Committed {
    let camera = super::stored_camera(database, params.text("camera"));
    let name = params.text("lens");
    let lens = if name.is_empty() {
        None
    } else {
        kept::lenses(database, camera, Some(name))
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
/// floats of its frame, four of vignetting, four naming the maps, four of the
/// distortion's terms, eight of TCA's, four of the projection, four of the NaN checks,
/// four of the frame's rounding, four of the stand-in's image and four of the mode, then
/// distort mode's two rows of its inverses' decisions ([`Rim::rows`]) and 0 up to
/// [`MODIFIER_FLOATS`]. Every map lensfun 0.3.4's `Initialize` adds, each at most
/// once, in lensfun's order: in correct mode the scale, one or two projection maps, a
/// distortion and TCA; in distort mode the distortion's inverse, the projection's maps,
/// the scale and TCA's inverse.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Table {
    /// `NormScale`, `CenterX`, `CenterY` and `NormUnScale`, rounded to f32.
    pub frame: [f32; 4],
    /// Vignetting's `k1`, `k2` and `k3`, and `1 / AspectRatioCorrection`.
    pub vignetting: [f32; 4],
    /// The scale map's factor, `1 / scale` in correct mode and `scale` in distort mode, 1
    /// without one; the distortion's model, 0 none, 1 poly3, 2 poly5 and 3 ptlens, its
    /// inverse in distort mode; TCA's, 0 none, 1 linear and 2 poly3, poly3's inverse in
    /// distort mode; and 1 where vignetting is on, else 0.
    pub maps: [f32; 4],
    /// poly3's `k1` and `1 − k1`, or in distort mode `1 / k1` and `(1 − k1) / k1` from it;
    /// poly5's `k1` and `k2`; ptlens's `a`, `b`, `c` and `d = 1 − a − b − c`; each rounded
    /// from double as lensfun rounds it.
    pub distortion: [f32; 4],
    /// linear's `kr` and `kb`, in distort mode `1 / kr` and `1 / kb`; poly3's `vr`, `vb`,
    /// `cr`, `cb`, `br` and `bb`.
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
    /// 1 in distort mode, the callbacks lensfun adds with `reverse`, else 0; then 1 where a
    /// coordinate or TCA map moves a pixel, so that `lensfun_main` runs and, in distort
    /// mode, multiplies its output by vignetting's factor, else 0; two floats of 0. A
    /// modifier with no callback that tells the modes apart, a projection alone, reads
    /// as correct mode's, which renders the same.
    pub mode: [f32; 4],
}

/// Where a coordinate map runs in the kernel's order (`coordinates` in
/// `slang/common/lensfun.slang`), lensfun's priorities: correct mode's scale (100), the
/// distortion's inverse (250), the projection's first and second maps (500), the
/// distortion (750) and distort mode's scale (900).
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Stage {
    None,
    ScaleFirst,
    Undistort,
    FirstProjection,
    SecondProjection,
    Distort,
    ScaleLast,
}

/// Whether `reverse`, one callback's mode, agrees with the mode the callbacks before it
/// gave, `mode`, which takes it where none did.
fn agrees(mode: &mut Option<bool>, reverse: bool) -> bool {
    *mode.get_or_insert(reverse) == reverse
}

impl Table {
    /// The table of `modifier`'s callbacks, the NaN checks off; `None` for callbacks no
    /// `Initialize` adds: the two modes' maps mixed, a map twice, a map out of lensfun's
    /// order, or two projection maps of different focal lengths.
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
        let mut reverse = None;
        let mut stage = Stage::None;
        for callback in modifier.coord_maps() {
            let (next, mode) = match callback.map {
                CoordMap::Scale { factor } => {
                    table.maps[0] = factor;
                    match callback.priority {
                        100 => (Stage::ScaleFirst, Some(false)),
                        900 => (Stage::ScaleLast, Some(true)),
                        _ => return None,
                    }
                }
                CoordMap::Geometry {
                    projection,
                    dist,
                    inv_dist,
                } => {
                    let next = if stage < Stage::FirstProjection {
                        Stage::FirstProjection
                    } else {
                        if table.projection[2..] != [dist, inv_dist] {
                            return None;
                        }
                        Stage::SecondProjection
                    };
                    let kind = Projection::ALL
                        .iter()
                        .position(|each| *each == projection)
                        .expect("every projection is listed")
                        + 1;
                    let slot = usize::from(next == Stage::SecondProjection);
                    table.projection[slot] = kind as f32;
                    table.projection[2..].copy_from_slice(&[dist, inv_dist]);
                    (next, None)
                }
                CoordMap::DistPoly3 { k1 } => {
                    table.maps[1] = 1.0;
                    table.distortion = [k1, (1.0 - f64::from(k1)) as f32, 0.0, 0.0];
                    (Stage::Distort, Some(false))
                }
                CoordMap::UnDistPoly3 { inv_k1 } => {
                    table.maps[1] = 1.0;
                    // `ModifyCoord_UnDist_Poly3`'s `(1 - 1.0 / inv_k1) * inv_k1`, a float.
                    let inv_k1_64 = f64::from(inv_k1);
                    let one_minus_k1_div_k1 = ((1.0 - 1.0 / inv_k1_64) * inv_k1_64) as f32;
                    table.distortion = [inv_k1, one_minus_k1_div_k1, 0.0, 0.0];
                    (Stage::Undistort, Some(true))
                }
                CoordMap::DistPoly5 { k1, k2 } | CoordMap::UnDistPoly5 { k1, k2 } => {
                    table.maps[1] = 2.0;
                    table.distortion = [k1, k2, 0.0, 0.0];
                    let reverse = matches!(callback.map, CoordMap::UnDistPoly5 { .. });
                    let next = if reverse {
                        Stage::Undistort
                    } else {
                        Stage::Distort
                    };
                    (next, Some(reverse))
                }
                CoordMap::DistPtLens { a, b, c } | CoordMap::UnDistPtLens { a, b, c } => {
                    table.maps[1] = 3.0;
                    let d = (1.0 - f64::from(a) - f64::from(b) - f64::from(c)) as f32;
                    table.distortion = [a, b, c, d];
                    let reverse = matches!(callback.map, CoordMap::UnDistPtLens { .. });
                    let next = if reverse {
                        Stage::Undistort
                    } else {
                        Stage::Distort
                    };
                    (next, Some(reverse))
                }
            };
            if next <= stage || mode.is_some_and(|mode| !agrees(&mut reverse, mode)) {
                return None;
            }
            stage = next;
        }
        if table.projection[1] != 0.0 {
            table.stand_in = stand_in(&table.projection);
        }
        for callback in modifier.subpixel_maps() {
            if table.maps[2] != 0.0 {
                return None;
            }
            let (model, mode) = match callback.map {
                SubpixelMap::TcaLinear { kr, kb } | SubpixelMap::UnTcaLinear { kr, kb } => {
                    table.tca[..2].copy_from_slice(&[kr, kb]);
                    let reverse = matches!(callback.map, SubpixelMap::UnTcaLinear { .. });
                    (1.0, reverse)
                }
                SubpixelMap::TcaPoly3 { terms } | SubpixelMap::UnTcaPoly3 { terms } => {
                    table.tca[..6].copy_from_slice(&terms);
                    let reverse = matches!(callback.map, SubpixelMap::UnTcaPoly3 { .. });
                    (2.0, reverse)
                }
            };
            if !agrees(&mut reverse, mode) {
                return None;
            }
            table.maps[2] = model;
        }
        for callback in modifier.colour_maps() {
            if table.maps[3] != 0.0 || !agrees(&mut reverse, callback.map.reverse) {
                return None;
            }
            let [k1, k2, k3] = callback.map.terms;
            table.vignetting = [k1, k2, k3, callback.map.to_diagonal];
            table.maps[3] = 1.0;
        }
        let warps = !modifier.coord_maps().is_empty() || !modifier.subpixel_maps().is_empty();
        table.mode = [
            f32::from(u8::from(reverse == Some(true))),
            f32::from(u8::from(warps)),
            0.0,
            0.0,
        ];
        Some(table)
    }

    /// Whether a coordinate or TCA map moves a pixel, so that `lensfun_main` runs.
    pub fn warps(&self) -> bool {
        self.mode[1] != 0.0
    }

    /// Whether `lensfun_vignette` multiplies by lensfun's factor: in correct mode
    /// devignetting's, on the input before the warp; in distort mode vignetting's where
    /// no map moves a pixel, so that the output is the input's pixel. In distort mode with
    /// a warp, `lensfun_main` multiplies its output by it.
    pub fn vignettes_input(&self) -> bool {
        self.maps[3] != 0.0 && (self.mode[0] == 0.0 || !self.warps())
    }

    /// The kernel's table: [`MODIFIER_FLOATS`] floats of the modifier with `rim`'s rows,
    /// then, with the manual vignette on, its spline's 512 entries, at the place the
    /// embedded method's table holds it, then `rim`'s thresholds where it has any, after
    /// the spline's place, which holds 0 where the vignette is off; little-endian f32.
    pub fn bytes(&self, vignette: Option<&ManualVignette>, rim: &Rim) -> Vec<u8> {
        let mut floats = Vec::with_capacity(MODIFIER_FLOATS);
        for row in [&self.frame, &self.vignetting, &self.maps, &self.distortion] {
            floats.extend_from_slice(row);
        }
        floats.extend_from_slice(&self.tca);
        floats.extend_from_slice(&self.projection);
        floats.extend_from_slice(&self.checks);
        floats.extend_from_slice(&self.rounding);
        floats.extend_from_slice(&self.stand_in);
        floats.extend_from_slice(&self.mode);
        for row in rim.rows() {
            floats.extend_from_slice(&row);
        }
        floats.resize(MODIFIER_FLOATS, 0.0);
        if let Some(vignette) = vignette {
            floats.extend(vignette.spline());
        }
        let mut thresholds = rim.thresholds().peekable();
        if thresholds.peek().is_some() {
            floats.resize(MODIFIER_FLOATS + VIGNETTE_ENTRIES, 0.0);
            floats.extend(thresholds);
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

/// The Lensfun method's maps for `params` on `image`, in either mode: none where
/// lensfun's database is unavailable, where the render copies, where its maps move no
/// pixel (vignetting alone), or where the kernel's table cannot hold them, which `prepare`
/// refuses.
pub fn geometry(params: &ParamValues, image: &ImageContext) -> Option<LensfunGeometry> {
    let committed = commit(super::database().ok()?, params, image);
    if committed.copies() {
        return None;
    }
    let (modifier, _) = committed.modifier([image.width as f32, image.height as f32], false)?;
    let table = Table::of(&modifier)?;
    table.warps().then(|| LensfunGeometry {
        committed,
        interpolator: interpolator(image.warp_interpolator),
    })
}

/// The Lensfun method's corrections done for `params` on `image`
/// ([`Committed::corrections_done`]) over `database`: none, 0, where it is unavailable,
/// which finds no lens, as darktable's empty database does (decision 171).
pub fn corrections_done_with(
    database: Result<&'static Database, &Unavailable>,
    params: &ParamValues,
    image: &ImageContext,
) -> u32 {
    database.map_or(0, |database| {
        commit(database, params, image).corrections_done(image)
    })
}

/// Whether the Lensfun method corrects vignetting on a raw the camera already corrected,
/// darktable 5.8.0's `_shading_overcorrected` (`lens.cc:383-403`), for an instance that is
/// on, which its caller asks of: the method is Lensfun, its mode correct, its corrections
/// ask for vignetting, the camera applied its own shading compensation
/// (`Camera::shading_compensation`), and the corrections done include vignetting, so the
/// lens has a vignetting calibration at these settings. Asked in darktable's order, so
/// `database` is read only where the rest holds. False where lensfun's database is
/// unavailable, which finds no lens, as darktable's empty database does (decision 171).
/// It changes no pixel.
pub fn shading_overcorrected_with<'a>(
    database: impl FnOnce() -> Result<&'static Database, &'a Unavailable>,
    params: &ParamValues,
    image: &ImageContext,
) -> bool {
    let asked = MODIFY_FLAG_BITS
        .get(params.choice("modify_flags") as usize)
        .copied()
        .unwrap_or(0);
    let compensated = (image.camera.as_ref()).is_some_and(|camera| camera.shading_compensation);
    if params.choice("method") != LENSFUN
        || params.choice("inverse") != CORRECT
        || asked & VIGNETTING == 0
        || !compensated
    {
        return false;
    }
    let Ok(database) = database() else {
        return false;
    };
    let done = commit(database, params, image).corrections_done(image);
    MODIFY_FLAG_BITS[done as usize] & VIGNETTING != 0
}

/// Runs a search of distort mode's decisions that [`prepare_with`] deferred (decision
/// 179), named by `work`'s key, keeping its result for the next `prepare`; nothing for a key
/// that names no search.
pub fn run_setup(work: &SetupWork) {
    if let Some(search) = Search::of_key(&work.key) {
        search.run();
    }
}

/// The Lensfun method's render ([`prepare_with`]) over lensfun's database, read once.
///
/// # Errors
///
/// What [`prepare_with`] refuses.
pub fn prepare(
    params: &ParamValues,
    image: &ImageContext,
    input: &ImageDesc,
) -> Result<Prepared, PrepareError> {
    prepare_with(super::database(), params, image, input)
}

/// The Lensfun method's render in either mode, darktable's two loops (decision 167):
/// where the manual vignette is on, or devignetting in correct mode, `lensfun_vignette`,
/// per pixel of the input buffer, into scratch of the input's size, 16 bytes a pixel,
/// bound in the output's place; then `lensfun_main`, every channel's position through
/// lensfun's maps and sampled from that scratch, or from the input where
/// `lensfun_vignette` does not run, writing the output region, in distort mode multiplied
/// by vignetting's factor at the output pixel. Where no map moves a pixel,
/// `lensfun_vignette` alone writes the output, with lensfun's factor in either mode;
/// where darktable copies (no lens, no maker or no crop factor), the manual vignette's
/// gain alone. None where the render changes no pixel. Both take the embedded method's
/// uniforms, with no knots and no flags, so the derivative entry points bound as
/// `lensfun_main` give 0, and the table [`Table::bytes`]. Where lensfun's database is
/// unavailable, the render is that bypass, as darktable's empty database finds no camera
/// (decision 171). Its notes say why it copies and warn where vignetting may be
/// overcorrected (`notes::notes`); they change no pass. Where `ImageContext::defer_setup`
/// is set, distort mode takes only the decisions kept ([`Rim::kept`]) and defers each
/// missing inverse's search, its [`Search::key`] the work's, which [`run_setup`] runs
/// (decision 179).
///
/// # Errors
///
/// `NotPorted` for warp interpolators other than bicubic, and for callbacks the kernel's
/// table cannot hold, which no `Initialize` adds.
pub fn prepare_with(
    database: Result<&'static Database, &Unavailable>,
    params: &ParamValues,
    image: &ImageContext,
    input: &ImageDesc,
) -> Result<Prepared, PrepareError> {
    static EMPTY: LazyLock<Database> = LazyLock::new(Database::default);
    let committed = commit(database.unwrap_or(&EMPTY), params, image);
    let notes = notes::notes(database, params, image, &committed);
    let vignette = committed.vignette;
    let size = pipe_size(image.scale, input.extent);
    // The searches a plan on the engine thread leaves to a job (decision 179).
    let mut deferred = Vec::new();
    let (table, rim) = if committed.copies() {
        (Table::default(), Rim::default())
    } else {
        let (modifier, _) = committed
            .modifier(size, false)
            .expect("a lens where the render does not copy");
        let mut table = Table::of(&modifier).ok_or(not_ported(
            "a combination of lensfun's maps the kernel's table does not hold",
        ))?;
        table.checks[0] = if committed.nan_checks() { 1.0 } else { 0.0 };
        // Distort mode's inverses decide as lensfun does (`rim`); in a plan on the engine
        // thread, those kept, an inverse with none deciding by the f32 test meanwhile, its
        // search deferred (decision 179).
        let rim = if table.mode[0] == 0.0 {
            Rim::default()
        } else if image.defer_setup {
            let (rim, missing) = Rim::kept(&modifier);
            let work = |search: Search| SetupWork { key: search.key() };
            deferred.extend(missing.into_iter().map(work));
            rim
        } else {
            Rim::of(&modifier)
        };
        (table, rim)
    };
    let warps = table.warps();
    let vignettes_input = table.vignettes_input();
    if !warps && table.maps[3] == 0.0 && vignette.is_none() {
        return Ok(Prepared {
            output: *input,
            passes: Vec::new(),
            scratch: Vec::new(),
            readouts: Vec::new(),
            notes,
            deferred,
        });
    }
    if warps && image.warp_interpolator != WarpInterpolator::Bicubic {
        return Err(not_ported("warp interpolators other than bicubic").into());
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
    let table = table.bytes(vignette.as_ref(), &rim);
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
            notes,
            deferred,
        });
    }
    let mut passes = Vec::new();
    let mut scratch = Vec::new();
    let mut source = Resource::Input;
    if vignettes_input || vignette.is_some() {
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
        notes,
        deferred,
    })
}

#[cfg(test)]
mod tests;
