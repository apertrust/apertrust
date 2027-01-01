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

//! Lens correction's setup, darktable's `commit_params` and `_commit_params_md` for the
//! embedded-metadata method, version 2 (`_init_coeffs_md_v2`, `lens.cc:2498-2822`): the
//! splines from the raw's corrections and the fine-tunes, the automatic scale, and their
//! tangents by the four fine-tunes; the manual vignette correction and its spline
//! (`_init_vignette_spline`), for every method; and the kernel's uniforms and table
//! (`docs/ports/lens.md`, Setup on the CPU and Gradients): a DNG's, Sony's, Fujifilm's,
//! Olympus's and Panasonic's corrections, and the only manual vignette method.

use apertrust_plugin::{
    DngCorrection, FujifilmCorrection, ImageContext, LensCorrection, NotPorted, OlympusCorrection,
    PanasonicCorrection, ParamValues, SonyCorrection,
};

use crate::spline::{Scalar, interpolate};
use crate::{
    DISTORTION, EMBEDDED_METADATA, LENSFUN, MODIFY_FLAG_BITS, ONLY_VIGNETTE, TCA, VIGNETTING,
};
use apertrust_color::dual::{Dual, SLOTS};

/// darktable's `MAXKNOTS`: every spline's capacity.
pub const KNOTS: usize = 16;

/// darktable's `VIGSPLINES`: the manual vignette spline's entries.
pub const VIGNETTE_ENTRIES: usize = 512;

/// darktable's spline tables of `dt_iop_lens_data_t`: the distortion's knots, in the
/// output's radius, with each channel's input radius over the output radius, and the
/// vignetting's knots, in the input's radius, with its brightness. Entries past those
/// darktable writes are 0, as its pipe data's `calloc` leaves them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Splines<S = f32> {
    /// The knots the kernel reads, darktable's `nc`: Sony's own, at most 16, and 16 for
    /// Fujifilm, a DNG, Olympus and Panasonic.
    pub nc: usize,
    pub knots_dist: [S; KNOTS],
    /// Red, green and blue.
    pub cor_rgb: [[S; KNOTS]; 3],
    pub knots_vig: [S; KNOTS],
    pub vig: [S; KNOTS],
}

impl<S: Scalar> Splines<S> {
    pub(crate) fn zero() -> Self {
        Self {
            nc: 0,
            knots_dist: [S::of(0.0); KNOTS],
            cor_rgb: [[S::of(0.0); KNOTS]; 3],
            knots_vig: [S::of(0.0); KNOTS],
            vig: [S::of(0.0); KNOTS],
        }
    }

    /// Channel `c`'s input radius over the output radius at output radius `radius`.
    pub fn distortion(&self, c: usize, radius: S) -> S {
        interpolate(
            &self.knots_dist[..self.nc],
            &self.cor_rgb[c][..self.nc],
            radius,
        )
    }

    /// The vignetting's brightness at input radius `radius`, which the pixel is divided
    /// by, held above 1e-4 in the kernel.
    pub fn vignetting(&self, radius: S) -> S {
        interpolate(&self.knots_vig[..self.nc], &self.vig[..self.nc], radius)
    }
}

impl Splines<Dual> {
    /// The values, as the kernel reads them.
    fn values(&self) -> Splines {
        let value = |row: &[Dual; KNOTS]| row.map(|entry| entry.value);
        Splines {
            nc: self.nc,
            knots_dist: value(&self.knots_dist),
            cor_rgb: self.cor_rgb.each_ref().map(value),
            knots_vig: value(&self.knots_vig),
            vig: value(&self.vig),
        }
    }

    /// Each entry's derivative by slot `slot`; the vignetting's knots, which no fine-tune
    /// moves, are 0.
    fn tangent(&self, slot: usize) -> Splines {
        let tangent = |row: &[Dual; KNOTS]| row.map(|entry| entry.tangent[slot]);
        Splines {
            nc: self.nc,
            knots_dist: tangent(&self.knots_dist),
            cor_rgb: self.cor_rgb.each_ref().map(tangent),
            knots_vig: tangent(&self.knots_vig),
            vig: tangent(&self.vig),
        }
    }
}

impl Splines {
    /// The kernel's table: little-endian f32 rows of 16, the distortion's knots, red's,
    /// green's and blue's values, the vignetting's knots and its values, 384 bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let rows = [
            &self.knots_dist,
            &self.cor_rgb[0],
            &self.cor_rgb[1],
            &self.cor_rgb[2],
            &self.knots_vig,
            &self.vig,
        ];
        rows.into_iter()
            .flatten()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }
}

/// What `_commit_params_md` gives the render, `dt_iop_lens_data_t`'s embedded-metadata
/// part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Committed {
    /// The corrections applied, darktable's `d->modify_flags`: the parameters' bits
    /// ([`TCA`], [`VIGNETTING`], [`DISTORTION`]), TCA cleared on a monochrome photo. The
    /// tables follow the parameters' own bits, TCA kept, as in darktable.
    pub flags: u32,
    pub splines: Splines,
    /// The splines' derivative by each slot ([`SLOTS`]).
    pub tangents: [Splines; SLOTS],
    /// The output's scale over the automatic one, `d->scale_md`: the parameter, or 1
    /// outside 0.1 to 2.
    pub scale_md: f32,
    /// The manual vignette correction, which every method applies first: `None` at
    /// strength 0, where darktable runs none (`process`' `pre_vignette`).
    pub vignette: Option<ManualVignette>,
}

impl Committed {
    /// Whether the warp moves no pixel: every channel's table 1 at the image scale 1, so
    /// that each position is its pixel's own but for the last bits of `(X − w2) + w2`,
    /// which decision 16 lets the planner leave out.
    pub fn keeps_positions(&self) -> bool {
        self.scale_md == 1.0
            && self
                .splines
                .cor_rgb
                .iter()
                .all(|row| row[..self.splines.nc].iter().all(|&value| value == 1.0))
    }

    /// Whether dividing by the vignetting's brightness changes no pixel: its flag off, or
    /// every entry 1. Fujifilm's table holds 0 past its knots, so it never is with the
    /// flag on.
    pub fn keeps_brightness(&self) -> bool {
        self.flags & VIGNETTING == 0
            || self.splines.vig[..self.splines.nc]
                .iter()
                .all(|&value| value == 1.0)
    }

    /// Whether the corrections copy their input, darktable's `!d->nc || modify_flags ==
    /// NONE`, as the only manual vignette method does: the manual vignette's gain is then
    /// all the render does.
    pub fn copies(&self) -> bool {
        self.splines.nc == 0 || self.flags == 0
    }

    /// Whether the corrections change no pixel: they copy, or change nothing as they run.
    pub fn corrects_nothing(&self) -> bool {
        self.copies() || (self.keeps_positions() && self.keeps_brightness())
    }

    /// Whether the render changes no pixel: the corrections change none and the manual
    /// vignette is off.
    pub fn is_identity(&self) -> bool {
        self.vignette.is_none() && self.corrects_nothing()
    }

    /// The kernel's table: the splines' rows ([`Splines::bytes`]), then, with the manual
    /// vignette on, its spline's 512 entries ([`ManualVignette::spline`]), little-endian
    /// f32.
    pub fn table(&self) -> Vec<u8> {
        let mut table = self.splines.bytes();
        if let Some(vignette) = &self.vignette {
            table.extend(
                vignette
                    .spline()
                    .iter()
                    .flat_map(|value| value.to_le_bytes()),
            );
        }
        table
    }

    /// darktable's `_check_corrections_md` (`lens.cc:2847-2880`): the bits of the
    /// corrections the tables make. TCA where its flag is on and the channels' tables
    /// differ anywhere; vignetting where its flag is on and a brightness differs from 1
    /// by 1e-7 or more; distortion where its flag is on and green's value differs from
    /// its first by 1e-7 or more. Every table is divided by the automatic scale, so a
    /// constant green is a scaling, and chromatic aberration alone moves only red and
    /// blue.
    pub fn corrections_done(&self) -> u32 {
        // darktable's `feqf`: `|a − b| < eps`.
        let feqf = |a: f32, b: f32| (a - b).abs() < 1e-7;
        let s = &self.splines;
        let (mut vignette, mut distort, mut tca) = (false, false, false);
        for i in 0..s.nc {
            vignette |= !feqf(s.vig[i], 1.0);
            distort |= !feqf(s.cor_rgb[1][i], s.cor_rgb[1][0]);
            let [r, g, b] = [s.cor_rgb[0][i], s.cor_rgb[1][i], s.cor_rgb[2][i]];
            tca |= r != g || r != b || g != b;
        }
        let bit = |flag: u32, done: bool| {
            if self.flags & flag != 0 && done {
                flag
            } else {
                0
            }
        };
        bit(TCA, tca) | bit(VIGNETTING, vignette) | bit(DISTORTION, distort)
    }
}

/// The manual vignette correction, darktable's `v_strength`, `v_radius` and
/// `v_steepness`: a radial gain `1 + max(0, 2 · strength · S(ρ))` on red, green and blue,
/// with `S` a spline of the input's radius from the centre, 0 at the centre and the
/// steepness at the corner (`process`, `_preprocess_vignette`, `lens.cc:2275-2310`;
/// `docs/ports/lens.md`, The manual vignette's spline).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManualVignette {
    pub strength: f32,
    pub radius: f32,
    pub steepness: f32,
}

impl ManualVignette {
    /// darktable's `_init_vignette_spline` (`lens.cc:2243-2259`), in f64, each entry
    /// stored as f32: `v + mul · tanh(b · (1 − i / 511))` with `v` the steepness, `b = 1 +
    /// 10 · radius` and `mul = −v / tanh(b)`.
    pub fn spline(&self) -> [f32; VIGNETTE_ENTRIES] {
        let v = f64::from(self.steepness);
        let b = 1.0 + f64::from(self.radius) * 10.0;
        let mul = -v / b.tanh();
        std::array::from_fn(|i| {
            let radius = i as f64 / (VIGNETTE_ENTRIES - 1) as f64;
            (v + mul * (b * (1.0 - radius)).tanh()) as f32
        })
    }

    /// The spline's factor, darktable's `strength = 2.0f * d->v_strength`.
    pub fn factor(&self) -> f32 {
        2.0 * self.strength
    }

    /// The gain's `max(0, factor · S(ρ))` at the input radius `radius`, over 1 at the
    /// corner, with `S` read from `spline` as `_calc_vignette_spline` reads it
    /// (`lens.cc:2261-2272`): its last entry from 1, else the entries either side of
    /// `ρ · 511` by `fmaf`.
    pub fn gain(&self, spline: &[f32; VIGNETTE_ENTRIES], radius: f32) -> f32 {
        let value = if radius >= 1.0 {
            spline[VIGNETTE_ENTRIES - 1]
        } else {
            let r = radius * (VIGNETTE_ENTRIES - 1) as f32;
            let frac = r - r.trunc();
            let i = r as usize;
            let p0 = spline[i];
            (spline[i + 1] - p0).mul_add(frac, p0)
        };
        (self.factor() * value).max(0.0)
    }
}

/// The manual vignette correction `params` set: on where its strength is above 0, as
/// darktable's `process` runs it.
pub(crate) fn manual_vignette(params: &ParamValues) -> Option<ManualVignette> {
    let strength = params.float("v_strength");
    (strength > 0.0).then(|| ManualVignette {
        strength,
        radius: params.float("v_radius"),
        steepness: params.float("v_steepness"),
    })
}

fn not_ported(what: &'static str) -> NotPorted {
    NotPorted {
        operation: crate::MANIFEST.id,
        what,
    }
}

/// Whether the photo is darktable's monochrome (`dt_image_is_monochrome`): a raw without
/// a colour filter array.
pub fn is_monochrome(image: &ImageContext) -> bool {
    image
        .camera
        .as_ref()
        .is_some_and(|camera| camera.cfa.is_none())
}

/// darktable's `commit_params` with `_commit_params_md`'s version 2 for `params` on
/// `image`, and the manual vignette correction every method applies. The only manual
/// vignette method corrects nothing but by that gain: no knots, no flags. `NotPorted` for
/// the Lensfun method, whose setup is lensfun's (`crate::lensfun::commit`), and for
/// embedded metadata on a photo without corrections (which
/// darktable gives Lensfun's method while the module has not been set, and copies after).
/// Version 1 of the embedded algorithm is not in the schema (`docs/ports/lens.md`,
/// Deliberate differences, 1). `has_been_set` is always set: an edit holds its values.
pub fn commit(params: &ParamValues, image: &ImageContext) -> Result<Committed, NotPorted> {
    let vignette = manual_vignette(params);
    match params.choice("method") {
        EMBEDDED_METADATA => {}
        LENSFUN => return Err(not_ported("the Lensfun method")),
        ONLY_VIGNETTE => {
            return Ok(Committed {
                flags: 0,
                splines: Splines::zero(),
                tangents: [Splines::zero(); SLOTS],
                scale_md: 1.0,
                vignette,
            });
        }
        _ => return Err(not_ported("a correction method darktable does not have")),
    }
    let corrections = image
        .camera
        .as_ref()
        .and_then(|camera| camera.lens_correction.as_ref());
    let bits = MODIFY_FLAG_BITS[params.choice("modify_flags") as usize];
    let fine = [
        Dual::slot(params.float("cor_dist_ft"), 0),
        Dual::slot(params.float("cor_vig_ft"), 1),
        Dual::slot(params.float("cor_ca_r_ft"), 2),
        Dual::slot(params.float("cor_ca_b_ft"), 3),
    ];
    let mut splines = match corrections {
        None => {
            return Err(not_ported(
                "embedded metadata on a photo without corrections",
            ));
        }
        Some(LensCorrection::Sony(correction)) => sony(fine, bits, correction),
        Some(LensCorrection::Fujifilm(fuji)) => fujifilm(fine, bits, fuji),
        Some(LensCorrection::Dng(correction)) => dng(fine, bits, correction),
        Some(LensCorrection::Olympus(correction)) => olympus(fine, bits, correction),
        Some(LensCorrection::Panasonic(correction)) => panasonic(fine, bits, correction),
    };
    autoscale(&mut splines, [image.width, image.height]);
    let scale_md = params.float("scale_md");
    Ok(Committed {
        flags: if is_monochrome(image) {
            bits & !TCA
        } else {
            bits
        },
        splines: splines.values(),
        tangents: std::array::from_fn(|slot| splines.tangent(slot)),
        scale_md: if (0.1..=2.0).contains(&scale_md) {
            scale_md
        } else {
            1.0
        },
        vignette,
    })
}

/// C's `powf(2, x)` with its derivative, `2^x · ln 2` along `x`'s.
fn pow2(x: Dual) -> Dual {
    let value = 2f32.powf(x.value);
    Dual {
        value,
        tangent: x.tangent.map(|t| value * std::f32::consts::LN_2 * t),
    }
}

/// `_init_coeffs_md_v2`'s Sony branch (`lens.cc:2510-2540`) with the fine-tunes
/// `[ft_d, ft_v, ft_r, ft_b]` and the parameters' flag bits: the data's `nc` knots at
/// `(i + 0.5) / (nc − 1)` for both splines, the distortion `ft_d · D · 2⁻¹⁴ + 1` for every
/// channel, red's and blue's times `ft · C · 2⁻²¹ + 1`, and the brightness `2^(0.5 −
/// 2^(ft_v · V · 2⁻¹³ − 1))`. Fewer than two knots correct nothing: none as darktable,
/// which copies the image, and one where darktable's knot is 0.5 / 0, infinite, so its
/// splines give their first value everywhere (`docs/ports/lens.md`, Deliberate
/// differences, 3).
fn sony(fine: [Dual; SLOTS], bits: u32, sony: &SonyCorrection) -> Splines<Dual> {
    let [ft_d, ft_v, ft_r, ft_b] = fine;
    let of = Dual::of;
    let mut splines = Splines::zero();
    let nc = (sony.nc as usize).min(KNOTS);
    if nc < 2 {
        return splines;
    }
    splines.nc = nc;
    // powf(2, −14), powf(2, −21) and powf(2, −13), exact.
    let [d_unit, ca_unit, v_unit] = [-14, -21, -13].map(|e| of(2f32.powi(e)));
    for i in 0..nc {
        // (float)(i + 0.5) / (nc − 1): the sum in double, exact, then a float division.
        let knot = of((i as f64 + 0.5) as f32 / (nc - 1) as f32);
        splines.knots_dist[i] = knot;
        splines.knots_vig[i] = knot;
        let distortion = if bits & DISTORTION != 0 {
            ft_d * of(f32::from(sony.distortion[i])) * d_unit + of(1.0)
        } else {
            of(1.0)
        };
        splines.cor_rgb = splines.cor_rgb.map(|mut row| {
            row[i] = distortion;
            row
        });
        if bits & TCA != 0 {
            splines.cor_rgb[0][i] =
                splines.cor_rgb[0][i] * (ft_r * of(f32::from(sony.ca_r[i])) * ca_unit + of(1.0));
            splines.cor_rgb[2][i] =
                splines.cor_rgb[2][i] * (ft_b * of(f32::from(sony.ca_b[i])) * ca_unit + of(1.0));
        }
        splines.vig[i] = if bits & VIGNETTING != 0 {
            let exponent = ft_v * of(f32::from(sony.vignetting[i])) * v_unit - of(1.0);
            pow2(of(0.5) - pow2(exponent))
        } else {
            of(1.0)
        };
    }
    splines
}

/// `_init_coeffs_md_v2`'s Fujifilm branch (`lens.cc:2541-2622`) with the fine-tunes
/// `[ft_d, ft_v, ft_r, ft_b]` and the parameters' flag bits: a knot (0, 1) first where the
/// data's first knot is above 0, then the data's knots times `cropf`, and the
/// distortion's spline turned from the input's radius to the output's on 16 knots.
fn fujifilm(fine: [Dual; SLOTS], bits: u32, fuji: &FujifilmCorrection) -> Splines<Dual> {
    let [ft_d, ft_v, ft_r, ft_b] = fine;
    let of = Dual::of;
    let mut splines = Splines::zero();
    let mut knots_in = [of(0.0); KNOTS];
    let mut cor_rgb_in = [of(0.0); KNOTS];
    let mut cor_ca_r_in = [of(0.0); KNOTS];
    let mut cor_ca_b_in = [of(0.0); KNOTS];
    let mut j = 0;
    if fuji.knots[0] > 0.0 {
        cor_rgb_in[j] = of(1.0);
        splines.vig[j] = of(1.0);
        j += 1;
    }
    let count = (fuji.nc as usize).min(fuji.knots.len());
    for i in 0..count {
        let knot = of(fuji.cropf * fuji.knots[i]);
        knots_in[j] = knot;
        cor_rgb_in[j] = ft_d * of(fuji.distortion[i]) / of(100.0) + of(1.0);
        cor_ca_r_in[j] = ft_r * of(fuji.ca_r[i]);
        cor_ca_b_in[j] = ft_b * of(fuji.ca_b[i]);
        // The vignetting applies before the distortion, so its knots are the input's.
        splines.knots_vig[j] = knot;
        splines.vig[j] = if bits & VIGNETTING != 0 {
            of(1.0) - ft_v * (of(1.0) - of(fuji.vignetting[i]) / of(100.0))
        } else {
            of(1.0)
        };
        j += 1;
    }
    let ncin = j;
    splines.nc = KNOTS;
    for i in 0..KNOTS {
        let rin = of(i as f32 / (KNOTS - 1) as f32);
        let m = interpolate(&knots_in[..ncin], &cor_rgb_in[..ncin], rin);
        splines.knots_dist[i] = rin / m;
        for c in 0..3 {
            splines.cor_rgb[c][i] = if bits & DISTORTION != 0 { m } else { of(1.0) };
        }
        if bits & TCA != 0 {
            let mcar = interpolate(&knots_in[..ncin], &cor_ca_r_in[..ncin], rin);
            let mcab = interpolate(&knots_in[..ncin], &cor_ca_b_in[..ncin], rin);
            splines.cor_rgb[0][i] = splines.cor_rgb[0][i] * (mcar + of(1.0));
            splines.cor_rgb[2][i] = splines.cor_rgb[2][i] * (mcab + of(1.0));
        }
    }
    splines
}

/// `_init_coeffs_md_v2`'s DNG branch (`lens.cc:2623-2662`) with the fine-tunes `[ft_d,
/// ft_v, ft_r, ft_b]` and the parameters' flag bits: 16 knots at `r = i / 15` for both
/// splines, every table 1, then, with a WarpRectilinear and distortion or TCA on, each
/// plane's `ft_d · (kr0 + kr1 r² + kr2 r⁴ + kr3 r⁶ − 1) + 1`, one plane copied to all three,
/// and, with a FixVignetteRadial and vignetting on, the brightness
/// `1 / (1 + ft_v · (k0 r² + k1 r⁴ + k2 r⁶ + k3 r⁸ + k4 r¹⁰))`. The TCA fine-tunes are not
/// read: a DNG's chromatic aberration is in its planes. The reader gives 1 or 3 planes; more, which darktable
/// would read past its three, are held to three.
fn dng(fine: [Dual; SLOTS], bits: u32, dng: &DngCorrection) -> Splines<Dual> {
    let [ft_d, ft_v, _, _] = fine;
    let of = Dual::of;
    let mut splines = Splines::zero();
    splines.nc = KNOTS;
    let planes = (dng.planes as usize).min(3);
    for i in 0..KNOTS {
        let r = i as f32 / (KNOTS - 1) as f32;
        splines.knots_dist[i] = of(r);
        splines.knots_vig[i] = of(r);
        for row in &mut splines.cor_rgb {
            row[i] = of(1.0);
        }
        splines.vig[i] = of(1.0);
        let [pw2, pw4, pw6] = [2.0, 4.0, 6.0].map(|n| r.powf(n));
        if dng.has_warp && bits & (DISTORTION | TCA) != 0 {
            for c in 0..planes {
                let [kr0, kr1, kr2, kr3, _, _] = dng.cwarp[c];
                let r_cor = kr0 + kr1 * pw2 + kr2 * pw4 + kr3 * pw6;
                splines.cor_rgb[c][i] = ft_d * of(r_cor - 1.0) + of(1.0);
            }
            if dng.planes == 1 {
                splines.cor_rgb[1][i] = splines.cor_rgb[0][i];
                splines.cor_rgb[2][i] = splines.cor_rgb[0][i];
            }
        }
        if dng.has_vignette && bits & VIGNETTING != 0 {
            let [k0, k1, k2, k3, k4] = dng.cvig;
            let dvig = k0 * pw2 + k1 * pw4 + k2 * pw6 + k3 * r.powf(8.0) + k4 * r.powf(10.0);
            splines.vig[i] = of(1.0) / (of(1.0) + ft_v * of(dvig));
        }
    }
    splines
}

/// `_init_coeffs_md_v2`'s Olympus branch (`lens.cc:2668-2733`) with the fine-tunes `[ft_d,
/// ft_v, ft_r, ft_b]` and the parameters' flag bits: 16 knots at `r = i / 15` for both
/// splines; with distortion on, the polynomial's `r_cor = drs · (1 + rs2 (dk2 + rs2 (dk4 +
/// rs2 · dk6)))`, `rs2 = (r · drs)²`, as `ft_d · (r_cor − 1) + 1` for every channel, else 1;
/// with TCA on, red's `ft_r · rd (car0 + rd² (car2 + rd² · car4)) / r` added at the input
/// radius `rd` of green's table, and blue's likewise, from the second knot; no vignetting.
/// Without `has_dist` the polynomial is `drs` 1 and the rest 0, without `has_ca` the
/// chromatic aberration 0.
fn olympus(fine: [Dual; SLOTS], bits: u32, olympus: &OlympusCorrection) -> Splines<Dual> {
    let [ft_d, _, ft_r, ft_b] = fine;
    let of = Dual::of;
    let [dk2, dk4, dk6, drs] = if olympus.has_dist {
        olympus.dist
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let [car0, car2, car4, cab0, cab2, cab4] = if olympus.has_ca {
        olympus.ca.map(of)
    } else {
        [of(0.0); 6]
    };
    let mut splines = Splines::zero();
    splines.nc = KNOTS;
    for i in 0..KNOTS {
        let r = i as f32 / (KNOTS - 1) as f32;
        splines.knots_dist[i] = of(r);
        splines.knots_vig[i] = of(r);
        let distortion = if bits & DISTORTION != 0 {
            // `powf(r * drs, 2)`, which the compiler makes a product, as here.
            let rs2 = (r * drs) * (r * drs);
            let r_cor = drs * (1.0 + rs2 * (dk2 + rs2 * (dk4 + rs2 * dk6)));
            ft_d * of(r_cor - 1.0) + of(1.0)
        } else {
            of(1.0)
        };
        for row in &mut splines.cor_rgb {
            row[i] = distortion;
        }
        if bits & TCA != 0 && r > 0.0 {
            // The knot's input radius, green's table at it.
            let rd = splines.cor_rgb[1][i] * of(r);
            let rd2 = rd * rd;
            splines.cor_rgb[0][i] =
                splines.cor_rgb[0][i] + ft_r * rd * (car0 + rd2 * (car2 + rd2 * car4)) / of(r);
            splines.cor_rgb[2][i] =
                splines.cor_rgb[2][i] + ft_b * rd * (cab0 + rd2 * (cab2 + rd2 * cab4)) / of(r);
        }
        splines.vig[i] = of(1.0);
    }
    splines
}

/// `_init_coeffs_md_v2`'s Panasonic branch (`lens.cc:2735-2781`) with the fine-tunes `[ft_d,
/// ft_v, ft_r, ft_b]` and the parameters' flag bits: 16 knots at `r = i / 15` for both
/// splines; with distortion on, the input radius `rd` of the output radius `r` by two
/// fixed-point steps of `rd = r / f(rd)` from `rd = r`, `f = 1 + scale (a rd² + b rd⁴ + c
/// rd⁶)` (`r` itself where `f` is not above 1e-6), and `ft_d · (rd / r − 1) + 1` for every
/// channel, 1 at the centre; else 1. No chromatic aberration or vignetting: the TCA and
/// vignetting fine-tunes are not read.
fn panasonic(fine: [Dual; SLOTS], bits: u32, panasonic: &PanasonicCorrection) -> Splines<Dual> {
    let [ft_d, ..] = fine;
    let of = Dual::of;
    let PanasonicCorrection { a, b, c, scale } = *panasonic;
    let mut splines = Splines::zero();
    splines.nc = KNOTS;
    for i in 0..KNOTS {
        let r = i as f32 / (KNOTS - 1) as f32;
        splines.knots_dist[i] = of(r);
        splines.knots_vig[i] = of(r);
        let distortion = if bits & DISTORTION != 0 {
            let mut rd = r;
            for _ in 0..2 {
                let rd2 = rd * rd;
                let rd4 = rd2 * rd2;
                let rd6 = rd4 * rd2;
                let f = 1.0 + scale * (a * rd2 + b * rd4 + c * rd6);
                rd = if f > 1e-6 { r / f } else { r };
            }
            let dr = if r > 0.0 { rd / r } else { 1.0 };
            ft_d * of(dr - 1.0) + of(1.0)
        } else {
            of(1.0)
        };
        for row in &mut splines.cor_rgb {
            row[i] = distortion;
        }
        splines.vig[i] = of(1.0);
    }
    splines
}

/// The end of `_init_coeffs_md_v2` (`lens.cc:2783-2821`), for every type: the largest of
/// the three channels' splines over 200 radii from the shorter edge's midpoint to the
/// corner, of the developed image `size` (darktable's `p_width` and `p_height`), divides
/// every value and multiplies every distortion knot, so the corrected image fills the
/// frame. The vignetting's knots stay.
fn autoscale(splines: &mut Splines<Dual>, [width, height]: [u32; 2]) {
    let iwd2 = 0.5 * width as f32;
    let iht2 = 0.5 * height as f32;
    let r = iwd2.hypot(iht2);
    let sr = if iwd2 < iht2 { iwd2 } else { iht2 };
    let srr = sr / r;
    let tested = 200.0f32;
    let mut scale = Dual::of(0.0);
    let mut i = 0.0f32;
    while i < tested {
        for c in 0..3 {
            let x = srr + (1.0 - srr) * i / (tested - 1.0);
            let current = splines.distortion(c, Dual::of(x));
            // GLib's MAX, the later on a tie.
            if current.value >= scale.value {
                scale = current;
            }
        }
        i += 1.0;
    }
    for i in 0..splines.nc {
        splines.knots_dist[i] = splines.knots_dist[i] * scale;
        for c in 0..3 {
            splines.cor_rgb[c][i] = splines.cor_rgb[c][i] / scale;
        }
    }
}

/// The kernel's uniforms after the pass header, `LensParams` in the kernel: 1,360 bytes.
/// The tangents are uniforms rather than a table, since `main` reads none of them and
/// every binding of a pass is one its entry point uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uniforms {
    /// The centre at the pipe's scale, darktable's `w2 = 0.5 · roi_in->scale ·
    /// buf_in.width` and `h2`, and `r`, 1 over the half-diagonal.
    pub w2: f32,
    pub h2: f32,
    pub r: f32,
    /// 1 over [`Committed::scale_md`].
    pub inv_scale_md: f32,
    /// The output region's corner in its stage at the pipe's scale, darktable's
    /// `roi_out.x` and `.y`.
    pub output_origin: [u32; 2],
    /// The input buffer's corner in the input stage at the pipe's scale, and its size.
    pub input_origin: [u32; 2],
    pub input_size: [u32; 2],
    /// The splines' knots, [`Splines::nc`].
    pub nc: u32,
    /// The corrections applied, [`Committed::flags`]: the kernel divides by the
    /// vignetting's brightness where [`VIGNETTING`] is set.
    pub flags: u32,
    /// The region positions are clamped to and taps mirrored at, x, y, width, height,
    /// darktable's `roi_in` (decision 25).
    pub bounds: [u32; 4],
    /// `apertrust_color::interpolation::Interpolator` as its index.
    pub interpolator: u32,
    /// The manual vignette's [`ManualVignette::factor`], `2 · v_strength`, or 0 where it
    /// is off: the `vignette` pass applies its gain where this is above 0, reading its
    /// spline from the table ([`Committed::table`]).
    pub strength: f32,
    /// Each slot's derivative of the table's rows but the vignetting's knots
    /// ([`Committed::tangents`]).
    pub tangents: [Splines; SLOTS],
}

impl Uniforms {
    /// darktable's `w2`, `h2` and `r` at `scale` for a stage of `extent` at full
    /// resolution, in its order of f32 arithmetic: `0.5 · scale · W`, and `1 /
    /// hypotf_refined(w2, h2)`, which returns `hypotf`.
    pub fn centre(scale: f32, extent: [u32; 2]) -> [f32; 3] {
        let w2 = 0.5 * scale * extent[0] as f32;
        let h2 = 0.5 * scale * extent[1] as f32;
        [w2, h2, 1.0 / w2.hypot(h2)]
    }

    /// The bytes, little-endian: `w2`, `h2`, `r` and `1 / scale_md`; both origins; the
    /// input's size, `nc` and the flags; the bounds; the interpolator, the manual
    /// vignette's strength, 0, which the kernel reads as the masked split's run-time zero
    /// (`exact_product.slang`), and a word of padding; then for each slot the derivatives
    /// of the distortion's knots, red's, green's and blue's values and the vignetting's
    /// values, rows of 16 floats.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(1360);
        for value in [self.w2, self.h2, self.r, self.inv_scale_md] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let words = [
            self.output_origin[0],
            self.output_origin[1],
            self.input_origin[0],
            self.input_origin[1],
            self.input_size[0],
            self.input_size[1],
            self.nc,
            self.flags,
        ];
        for word in words.into_iter().chain(self.bounds).chain([
            self.interpolator,
            self.strength.to_bits(),
            // The masked split's run-time zero, then padding.
            0,
            0,
        ]) {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for tangent in &self.tangents {
            let rows = [
                &tangent.knots_dist,
                &tangent.cor_rgb[0],
                &tangent.cor_rgb[1],
                &tangent.cor_rgb[2],
                &tangent.vig,
            ];
            bytes.extend(
                rows.into_iter()
                    .flatten()
                    .flat_map(|value| value.to_le_bytes()),
            );
        }
        bytes
    }
}

#[cfg(test)]
mod tests;
