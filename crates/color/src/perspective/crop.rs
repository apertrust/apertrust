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

//! Rotate and perspective's automatic crop on the CPU (decision 125): darktable's
//! `do_crop` (`src/iop/ashift.c:2644-2806`) with `crop_fitness` (2558-2636) and
//! `crop_constraint` (2541-2550), the largest rectangle of a given aspect angle that fits
//! inside the corrected image, found by darktable's Nelder–Mead simplex
//! ([`super::simplex`]) in f64, its fitness in f32, as darktable computes them
//! (`docs/ports/ashift.md`, The automatic crop); and `crop_adjust` (2808-2940), the
//! largest rectangle of the input's aspect at a centre the crop area is dragged to
//! ([`crop_adjust`]).

use super::{Correction, Matrix, homography, mat3mulv, simplex};

/// The simplex's stopping rule, an area in pixels: darktable's `NMS_CROP_EPSILON`.
const EPSILON: f64 = 100.0;
/// The initial simplex's size, `NMS_CROP_SCALE`.
const SCALE: f64 = 0.5;
/// The iterations a fit may take, `NMS_CROP_ITERATIONS`; one that takes them all fails.
const ITERATIONS: usize = 100;

/// What the fit varies, darktable's crop modes but off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// darktable's largest area: the rectangle's centre and its aspect angle.
    Largest,
    /// darktable's original format: its centre, the angle the input's own.
    Original,
}

/// The crop margins, fractions of the corrected image's width and height: darktable's
/// `cl`, `cr`, `ct` and `cb`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub cl: f32,
    pub cr: f32,
    pub ct: f32,
    pub cb: f32,
}

impl Margins {
    /// The whole image, darktable's `_clear_shadow_crop_box`.
    pub const FULL: Self = Self {
        cl: 0.0,
        cr: 1.0,
        ct: 0.0,
        cb: 1.0,
    };
}

/// darktable's `dt_iop_ashift_cropfit_params_t`: what the fitness reads besides the
/// simplex's parameters.
struct CropFit {
    wd: f32,
    ht: f32,
    homograph: Matrix<f32>,
    edges: [[f32; 3]; 4],
    /// The aspect angle, where the fit holds it: original format's.
    alpha: Option<f32>,
}

/// darktable's `vec3prodn`: the cross product of `a` and `b`, normalised to length 1, an
/// all-zero product left as it is.
fn vec3prodn(a: &[f32; 3], b: &[f32; 3]) -> [f32; 3] {
    let l1 = a[1] * b[2] - a[2] * b[1];
    let l2 = a[2] * b[0] - a[0] * b[2];
    let l3 = a[0] * b[1] - a[1] * b[0];
    let sq = libm::sqrtf(l1 * l1 + l2 * l2 + l3 * l3);
    let f = if sq > 0.0 { 1.0 / sq } else { 1.0 };
    [l1 * f, l2 * f, l3 * f]
}

/// darktable's `vec3isnull`: every component within 1e-10 of 0.
fn vec3isnull(v: &[f32; 3]) -> bool {
    v.iter().all(|c| c.abs() < 1e-10)
}

/// darktable's `crop_constraint`: each parameter made non-negative, then a centre
/// coordinate above 1 taken to `1 − p` and an angle above π/2 to `π/2 − p`.
fn crop_constraint(params: &mut [f64]) {
    for p in params.iter_mut() {
        *p = p.abs();
    }
    for (i, p) in params.iter_mut().enumerate() {
        match i {
            0 | 1 if *p > 1.0 => *p = 1.0 - *p,
            2 if *p > 0.5 * std::f64::consts::PI => *p = 0.5 * std::f64::consts::PI - *p,
            _ => {}
        }
    }
}

impl CropFit {
    /// The rectangle's centre and aspect angle for the simplex's `params`, each as f32.
    fn centre(&self, params: &[f64]) -> (f32, f32, f32) {
        let alpha = self
            .alpha
            .unwrap_or(params.get(2).copied().unwrap_or(0.0) as f32);
        (params[0] as f32, params[1] as f32, alpha)
    }

    /// The centre `(x, y)`, fractions of the input, in the output's coordinates.
    fn output(&self, x: f32, y: f32) -> [f32; 3] {
        let p = mat3mulv(&self.homograph, [x * self.wd, y * self.ht, 1.0]);
        [p[0] / p[2], p[1] / p[2], 1.0]
    }

    /// darktable's `crop_fitness`: minus the area of the largest rectangle centred at
    /// `params`' centre, at its aspect angle, that fits inside the corrected image, from
    /// the shortest distance of the centre to where its diagonals meet the image's edges.
    fn fitness(&self, params: &[f64]) -> f64 {
        let (x, y, alpha) = self.centre(params);
        let d2min = nearest(&self.output(x, y), alpha, &self.edges);
        let area = 2.0 * d2min * libm::sinf(2.0 * alpha);
        f64::from(-area)
    }
}

/// The square of the shortest distance from `p`, in the output's coordinates, to where the
/// two diagonals through it at the aspect angle `alpha` meet the image's `edges`: the half
/// diagonal of the largest rectangle centred at `p` that fits, squared, as `crop_fitness`
/// and `crop_adjust` both find it (`ashift.c:2580-2625`, `2874-2919`).
fn nearest(p: &[f32; 3], alpha: f32, edges: &[[f32; 3]; 4]) -> f32 {
    let (cos, sin) = (libm::cosf(alpha), libm::sinf(alpha));
    let aside = [
        [p[0] + 10.0 * cos, p[1] + 10.0 * sin, 1.0],
        [p[0] + 10.0 * cos, p[1] - 10.0 * sin, 1.0],
    ];
    let diagonals = aside.map(|a| vec3prodn(p, &a));
    let mut d2min = f32::MAX;
    for edge in edges {
        for diagonal in &diagonals {
            let i = vec3prodn(edge, diagonal);
            // The centre on the edge: no room. darktable's `break` leaves only the
            // diagonals' loop.
            if vec3isnull(&i) {
                d2min = 0.0;
                break;
            }
            // Parallel: they meet at infinity.
            if i[2] == 0.0 {
                continue;
            }
            let (ix, iy) = (i[0] / i[2], i[1] / i[2]);
            let (dx, dy) = (p[0] - ix, p[1] - iy);
            let d2 = dx * dx + dy * dy;
            // GLib's MIN.
            d2min = if d2min < d2 { d2min } else { d2 };
        }
    }
    d2min
}

/// The corrected image's outline as `do_crop` and `crop_adjust` both work it out: its
/// corners `(0, 0)`, `(0, ht)`, `(wd, ht)` and `(wd, 0)` through the homography, the lines
/// along its edges, and its extent in the output.
struct Outline {
    edges: [[f32; 3]; 4],
    owd: f32,
    oht: f32,
}

impl Outline {
    fn of(homograph: &Matrix<f32>, wd: f32, ht: f32) -> Outline {
        let corners = [[0.0, 0.0], [0.0, ht], [wd, ht], [wd, 0.0]].map(|[x, y]| {
            let v = mat3mulv(homograph, [x, y, 1.0]);
            [v[0] / v[2], v[1] / v[2], 1.0]
        });
        // darktable's starting values, FLT_MIN for the maxima, with GLib's MIN and MAX.
        let (mut xmin, mut ymin, mut xmax, mut ymax) =
            (f32::MAX, f32::MAX, f32::MIN_POSITIVE, f32::MIN_POSITIVE);
        for v in &corners {
            xmin = if xmin < v[0] { xmin } else { v[0] };
            xmax = if xmax > v[0] { xmax } else { v[0] };
            ymin = if ymin < v[1] { ymin } else { v[1] };
            ymax = if ymax > v[1] { ymax } else { v[1] };
        }
        Outline {
            edges: std::array::from_fn(|n| vec3prodn(&corners[n], &corners[(n + 1) % 4])),
            owd: xmax - xmin,
            oht: ymax - ymin,
        }
    }

    /// The margins of the rectangle of half diagonal `d` at the aspect angle `alpha`
    /// centred at `p`, fractions of the extent, held to 0 to 1 by GLib's CLAMP, which keeps
    /// a value that is not a number as it is.
    fn margins(&self, p: &[f32; 3], d: f32, alpha: f32) -> Margins {
        let (cos, sin) = (libm::cosf(alpha), libm::sinf(alpha));
        let clamp = |v: f32| v.clamp(0.0, 1.0);
        Margins {
            cl: clamp((p[0] - d * cos) / self.owd),
            cr: clamp((p[0] + d * cos) / self.owd),
            ct: clamp((p[1] - d * sin) / self.oht),
            cb: clamp((p[1] + d * sin) / self.oht),
        }
    }
}

/// darktable's `do_crop` for a crop mode other than off: the margins of the largest
/// rectangle that `fit` allows inside the image `width` × `height`, the buffer the fit runs on,
/// corrected by `correction`, as `commit_params` reads the parameters (the generic model's
/// focal length, lens dependence and aspect already in it). `None` where darktable's fit
/// fails, which then writes full margins and sets the crop mode off: the simplex taking
/// all its iterations, a rectangle of no area or an empty one. A margin that is not a
/// number fails too, where darktable would store it and its `commit_params` crop nothing.
pub fn crop(correction: &Correction<f32>, width: u32, height: u32, fit: Fit) -> Option<Margins> {
    let homograph = homography(correction, width, height);
    let (wd, ht) = (width as f32, height as f32);
    // The image's outline in the output's coordinates, and its extent there.
    let outline = Outline::of(&homograph, wd, ht);

    let angle = libm::atan2f(ht, wd);
    let (mut params, alpha) = match fit {
        Fit::Largest => (vec![0.5, 0.5, f64::from(angle)], None),
        Fit::Original => (vec![0.5, 0.5], Some(angle)),
    };
    let cropfit = CropFit {
        wd,
        ht,
        homograph,
        edges: outline.edges,
        alpha,
    };
    let used = simplex(
        |params| cropfit.fitness(params),
        &mut params,
        EPSILON,
        SCALE,
        ITERATIONS,
        crop_constraint,
    );
    if used >= ITERATIONS {
        return None;
    }
    let (x, y, alpha) = cropfit.centre(&params);
    let area = cropfit.fitness(&params).abs() as f32;
    if area == 0.0 {
        return None;
    }
    // The half diagonal, in the output's pixels.
    let d = libm::sqrtf(area / (2.0 * libm::sinf(2.0 * alpha)));
    let margins = outline.margins(&cropfit.output(x, y), d, alpha);
    let finite = [margins.cl, margins.cr, margins.ct, margins.cb]
        .iter()
        .all(|m| m.is_finite());
    if !finite || margins.cr - margins.cl <= 0.0 || margins.cb - margins.ct <= 0.0 {
        return None;
    }
    Some(margins)
}

/// darktable's `crop_adjust` (`ashift.c:2808-2940`), the crop area moved in original
/// format: the margins of the largest rectangle of the input's aspect, `width` × `height`
/// being the buffer the fit runs on, centred at `centre`, fractions of the corrected
/// image's extent, that fits inside the image corrected by `correction`, as `do_crop` reads
/// it. `None` where that rectangle's area is under 1% of the input's, where darktable
/// leaves the margins as they were. As darktable's, the centre is `centre` times the
/// extent, from the output's origin.
pub fn crop_adjust(
    correction: &Correction<f32>,
    width: u32,
    height: u32,
    [newx, newy]: [f32; 2],
) -> Option<Margins> {
    let (wd, ht) = (width as f32, height as f32);
    let alpha = libm::atan2f(ht, wd);
    let outline = Outline::of(&homography(correction, width, height), wd, ht);
    let p = [newx * outline.owd, newy * outline.oht, 1.0];
    let d = libm::sqrtf(nearest(&p, alpha, &outline.edges));
    // No crop area under 1% of the input's.
    let area = 2.0 * d * d * libm::sinf(2.0 * alpha);
    if area < 0.01 * wd * ht {
        return None;
    }
    Some(outline.margins(&p, d, alpha))
}

#[cfg(test)]
mod tests;
