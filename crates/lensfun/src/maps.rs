// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/mod-coord.cpp,
// libs/lensfun/mod-subpix.cpp and libs/lensfun/mod-color.cpp; most of their maths borrowed
// from PanoTools)
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

//! lensfun's maps for one point: the callbacks `lfModifier::Initialize` adds, as data, each
//! with its `ModifyCoord_*` or `ModifyColor_*` arithmetic restated for a single pixel.
//!
//! - [`CoordMap`]: the coordinate maps, applied to all three channels' positions: the scale,
//!   distortion and its inverse for each model, and the twenty projections ([`Projection`]);
//! - [`SubpixelMap`]: TCA and its inverse, red and blue only;
//! - [`ColourMap`]: vignetting's multiplier, in correct mode `1 / c` and in distort mode `c`.
//!
//! Each works in lensfun's first coordinate system, where 1 is half the shorter side of the
//! calibration's sensor ([`Modifier`](crate::Modifier)). The arithmetic is lensfun's own,
//! type for type: f32 where its locals are floats, f64 where C's promotions or its
//! `double` locals put it, and C++'s overloads for the functions of `<math.h>`, so `tan`
//! of a float is `tanf` and `sqrt (x * x + y * y)` of floats is `sqrtf`, even where the
//! result goes into a double. The inverses' Newton iterations run in f64 as lensfun's do.
//!
//! A projection can give NaN or an infinity where its arithmetic leaves its domain, and so
//! can every map fed an infinity; [`Projection::finite`] says where, from the same
//! intermediates, without testing for NaN, as a kernel must (AGENTS.md rule 25).

use std::f64::consts::PI;

/// lensfun's stand-in for infinity in the projections, `1.6e16F`.
pub const STAND_IN: f32 = 1.6e16;

/// `NEWTON_EPS` (`lensfunprv.h`): the residual at which the inverses' Newton iterations
/// stop, in the first coordinate system.
pub const NEWTON_EPS: f64 = 0.00001;

/// The projections' `EPSLN`.
const EPSLN: f64 = 1.0e-10;

/// lensfun's two constants of Thoby's fisheye, `r = k₁ · f · sin(k₂ · θ)`.
const THOBY_K1: f32 = 1.47;
const THOBY_K2: f32 = 0.713;

/// The Newton iterations' last step: lensfun gives up once the step count passes 5, so at
/// most 6 updates and 7 evaluations.
const NEWTON_STEPS: i32 = 5;

/// One of lensfun's twenty projection maps, `ModifyCoord_Geom_<to>_<from>`: each takes a
/// point of the `to` projection to the `from` one, so a modifier that renders a lens of
/// projection `from` as `to` looks up each output point in the input.
///
/// Its data are lensfun's two floats, `dist`, the focal length in the first coordinate
/// system (`focal / NormalizedInMillimeters`), and `inv_dist`, `1 / dist` rounded to f32.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    /// `ModifyCoord_Geom_FishEye_Rect`.
    FishEyeRect,
    /// `ModifyCoord_Geom_Panoramic_Rect`.
    PanoramicRect,
    /// `ModifyCoord_Geom_ERect_Rect`.
    ERectRect,
    /// `ModifyCoord_Geom_Rect_FishEye`.
    RectFishEye,
    /// `ModifyCoord_Geom_Panoramic_FishEye`.
    PanoramicFishEye,
    /// `ModifyCoord_Geom_ERect_FishEye`.
    ERectFishEye,
    /// `ModifyCoord_Geom_Rect_Panoramic`.
    RectPanoramic,
    /// `ModifyCoord_Geom_FishEye_Panoramic`.
    FishEyePanoramic,
    /// `ModifyCoord_Geom_ERect_Panoramic`.
    ERectPanoramic,
    /// `ModifyCoord_Geom_Rect_ERect`.
    RectERect,
    /// `ModifyCoord_Geom_FishEye_ERect`.
    FishEyeERect,
    /// `ModifyCoord_Geom_Panoramic_ERect`.
    PanoramicERect,
    /// `ModifyCoord_Geom_Orthographic_ERect`.
    OrthographicERect,
    /// `ModifyCoord_Geom_ERect_Orthographic`.
    ERectOrthographic,
    /// `ModifyCoord_Geom_Stereographic_ERect`.
    StereographicERect,
    /// `ModifyCoord_Geom_ERect_Stereographic`.
    ERectStereographic,
    /// `ModifyCoord_Geom_Equisolid_ERect`.
    EquisolidERect,
    /// `ModifyCoord_Geom_ERect_Equisolid`.
    ERectEquisolid,
    /// `ModifyCoord_Geom_Thoby_ERect`.
    ThobyERect,
    /// `ModifyCoord_Geom_ERect_Thoby`.
    ERectThoby,
}

/// `phi` and `theta` brought into lensfun's range: `theta` folded into `[0, π]`, `phi`
/// turned half a circle each time it is.
fn fold(mut phi: f64, mut theta: f64) -> (f64, f64) {
    if theta < 0.0 {
        theta = -theta;
        phi += PI;
    }
    if theta > PI {
        theta = 2.0 * PI - theta;
        phi += PI;
    }
    (phi, theta)
}

/// An equirectangular point's longitude and polar angle: `phi = x / dist`, `theta =
/// −y / dist + π / 2`, each product in f32, folded.
fn erect_angles(x: f32, y: f32, inv_dist: f32) -> (f64, f64) {
    fold(f64::from(x * inv_dist), f64::from(-y * inv_dist) + PI / 2.0)
}

/// The tail the fisheyes' maps to equirectangular share: the angle `theta` from the axis
/// and the azimuth `phi` to the equirectangular point, through the direction
/// `(vx, vy) = (cos θ, s · dist · θ · cos φ)`.
fn to_erect(theta: f64, phi: f64, s: f64, dist: f64) -> [f32; 2] {
    let vx = theta.cos();
    let vy = s * dist * theta * phi.cos();
    [
        (dist * vy.atan2(vx)) as f32,
        (dist * (s * dist * theta * phi.sin() / (vx * vx + vy * vy).sqrt()).atan()) as f32,
    ]
}

/// The direction `(vx, vy)` and `s = sin θ` an equirectangular point gives, from its folded
/// angles, which the maps from equirectangular to a fisheye start from.
fn erect_direction(phi: f64, theta: f64) -> (f64, f64, f64) {
    let s = theta.sin();
    (s, s * phi.sin(), theta.cos())
}

impl Projection {
    /// Every projection map, in lensfun's order of declaration.
    pub const ALL: [Projection; 20] = [
        Projection::FishEyeRect,
        Projection::PanoramicRect,
        Projection::ERectRect,
        Projection::RectFishEye,
        Projection::PanoramicFishEye,
        Projection::ERectFishEye,
        Projection::RectPanoramic,
        Projection::FishEyePanoramic,
        Projection::ERectPanoramic,
        Projection::RectERect,
        Projection::FishEyeERect,
        Projection::PanoramicERect,
        Projection::OrthographicERect,
        Projection::ERectOrthographic,
        Projection::StereographicERect,
        Projection::ERectStereographic,
        Projection::EquisolidERect,
        Projection::ERectEquisolid,
        Projection::ThobyERect,
        Projection::ERectThoby,
    ];

    /// lensfun's name for the map's function.
    pub fn name(self) -> &'static str {
        match self {
            Projection::FishEyeRect => "ModifyCoord_Geom_FishEye_Rect",
            Projection::PanoramicRect => "ModifyCoord_Geom_Panoramic_Rect",
            Projection::ERectRect => "ModifyCoord_Geom_ERect_Rect",
            Projection::RectFishEye => "ModifyCoord_Geom_Rect_FishEye",
            Projection::PanoramicFishEye => "ModifyCoord_Geom_Panoramic_FishEye",
            Projection::ERectFishEye => "ModifyCoord_Geom_ERect_FishEye",
            Projection::RectPanoramic => "ModifyCoord_Geom_Rect_Panoramic",
            Projection::FishEyePanoramic => "ModifyCoord_Geom_FishEye_Panoramic",
            Projection::ERectPanoramic => "ModifyCoord_Geom_ERect_Panoramic",
            Projection::RectERect => "ModifyCoord_Geom_Rect_ERect",
            Projection::FishEyeERect => "ModifyCoord_Geom_FishEye_ERect",
            Projection::PanoramicERect => "ModifyCoord_Geom_Panoramic_ERect",
            Projection::OrthographicERect => "ModifyCoord_Geom_Orthographic_ERect",
            Projection::ERectOrthographic => "ModifyCoord_Geom_ERect_Orthographic",
            Projection::StereographicERect => "ModifyCoord_Geom_Stereographic_ERect",
            Projection::ERectStereographic => "ModifyCoord_Geom_ERect_Stereographic",
            Projection::EquisolidERect => "ModifyCoord_Geom_Equisolid_ERect",
            Projection::ERectEquisolid => "ModifyCoord_Geom_ERect_Equisolid",
            Projection::ThobyERect => "ModifyCoord_Geom_Thoby_ERect",
            Projection::ERectThoby => "ModifyCoord_Geom_ERect_Thoby",
        }
    }

    /// The map at one point, as lensfun computes it, NaN and infinities included.
    #[expect(
        clippy::too_many_lines,
        reason = "the twenty projections of mod-coord.cpp, one arm each, kept beside one \
                  another as lensfun keeps them"
    )]
    pub fn apply(self, point: [f32; 2], dist: f32, inv_dist: f32) -> [f32; 2] {
        let [x, y] = point;
        let d = f64::from(dist);
        let id = f64::from(inv_dist);
        match self {
            Projection::FishEyeRect => {
                let r = (x * x + y * y).sqrt();
                let theta = r * inv_dist;
                let rho = if f64::from(theta) >= PI / 2.0 {
                    STAND_IN
                } else if theta == 0.0 {
                    1.0
                } else {
                    theta.tan() / theta
                };
                [rho * x, rho * y]
            }
            Projection::RectFishEye => {
                let r = (x * x + y * y).sqrt() * inv_dist;
                let theta = if r == 0.0 { 1.0 } else { r.atan() / r };
                [theta * x, theta * y]
            }
            Projection::PanoramicRect => {
                let x = x * inv_dist;
                [dist * x.tan(), y / x.cos()]
            }
            Projection::RectPanoramic => {
                let x = dist * (x * inv_dist).atan();
                [x, y * (x * inv_dist).cos()]
            }
            Projection::FishEyePanoramic | Projection::FishEyeERect => {
                let r = f64::from((x * x + y * y).sqrt());
                let theta = r * id;
                let s = if theta == 0.0 { id } else { theta.sin() / r };
                let vx = theta.cos();
                let vy = s * f64::from(x);
                let norm = (vx * vx + vy * vy).sqrt();
                let along = (d * vy.atan2(vx)) as f32;
                if self == Projection::FishEyePanoramic {
                    [along, (d * s * f64::from(y) / norm) as f32]
                } else {
                    [along, (d * (s * f64::from(y) / norm).atan()) as f32]
                }
            }
            Projection::PanoramicFishEye => {
                let phi = f64::from(x * inv_dist);
                let s = d * phi.sin();
                let r = (s * s + f64::from(y * y)).sqrt();
                let theta = if r == 0.0 {
                    0.0
                } else {
                    d * r.atan2(d * phi.cos()) / r
                };
                [(theta * s) as f32, (theta * f64::from(y)) as f32]
            }
            Projection::ERectRect => {
                let (phi, theta) = erect_angles(x, y, inv_dist);
                [
                    (d * phi.tan()) as f32,
                    (d / (theta.tan() * phi.cos())) as f32,
                ]
            }
            Projection::RectERect => [
                dist * x.atan2(dist),
                dist * y.atan2((dist * dist + x * x).sqrt()),
            ],
            Projection::ERectFishEye => {
                let (phi, theta) = erect_angles(x, y, inv_dist);
                let (s, vx, vy) = erect_direction(phi, theta);
                let r = (vx * vx + vy * vy).sqrt();
                let theta = d * r.atan2(s * phi.cos());
                let r = 1.0 / r;
                [(theta * vx * r) as f32, (theta * vy * r) as f32]
            }
            Projection::ERectPanoramic => [x, dist * (y * inv_dist).tan()],
            Projection::PanoramicERect => [x, dist * (y * inv_dist).atan()],
            Projection::OrthographicERect => {
                let r = f64::from((x * x + y * y).sqrt());
                let theta = if r < d { (r * id).asin() } else { PI / 2.0 };
                let phi = f64::from(y.atan2(x));
                let s = if theta == 0.0 {
                    id
                } else {
                    theta.sin() / (theta * d)
                };
                to_erect(theta, phi, s, d)
            }
            Projection::ERectOrthographic | Projection::ERectThoby => {
                let (phi, theta) = erect_angles(x, y, inv_dist);
                let (s, vx, vy) = erect_direction(phi, theta);
                let theta = (vx * vx + vy * vy).sqrt().atan2(s * phi.cos());
                let phi = vy.atan2(vx);
                let rho = if self == Projection::ERectOrthographic {
                    d * theta.sin()
                } else {
                    f64::from(THOBY_K1 * dist) * (theta * f64::from(THOBY_K2)).sin()
                };
                [(rho * phi.cos()) as f32, (rho * phi.sin()) as f32]
            }
            Projection::StereographicERect => {
                let x = x * inv_dist;
                let y = y * inv_dist;
                let rh = f64::from((x * x + y * y).sqrt());
                let c = 2.0 * (rh / 2.0).atan();
                let sinc = c.sin();
                let cosc = c.cos();
                if rh.abs() <= EPSLN {
                    [0.0, STAND_IN]
                } else {
                    let latitude = ((f64::from(y) * sinc / rh).asin() * d) as f32;
                    let longitude = if cosc.abs() >= EPSLN || f64::from(x.abs()) >= EPSLN {
                        ((f64::from(x) * sinc).atan2(cosc * rh) * d) as f32
                    } else {
                        STAND_IN
                    };
                    [longitude, latitude]
                }
            }
            Projection::ERectStereographic => {
                let lon = x * inv_dist;
                let lat = y * inv_dist;
                let cosphi = f64::from(lat.cos());
                let ksp = d * 2.0 / (1.0 + cosphi * f64::from(lon.cos()));
                [
                    (ksp * cosphi * f64::from(lon.sin())) as f32,
                    (ksp * f64::from(lat.sin())) as f32,
                ]
            }
            Projection::EquisolidERect => {
                let r = f64::from((x * x + y * y).sqrt());
                let theta = if r < d * 2.0 {
                    2.0 * (r * id / 2.0).asin()
                } else {
                    PI / 2.0
                };
                let phi = f64::from(y.atan2(x));
                let s = if theta == 0.0 {
                    id
                } else {
                    theta.sin() / (d * theta)
                };
                to_erect(theta, phi, s, d)
            }
            Projection::ERectEquisolid => {
                let lambda = f64::from(x / dist);
                let phi = f64::from(y / dist);
                if (phi.cos() * lambda.cos() + 1.0).abs() <= EPSLN {
                    [STAND_IN, STAND_IN]
                } else {
                    let k1 = (2.0 / (1.0 + phi.cos() * lambda.cos())).sqrt();
                    [
                        (d * k1 * phi.cos() * lambda.sin()) as f32,
                        (d * k1 * phi.sin()) as f32,
                    ]
                }
            }
            Projection::ThobyERect => {
                // `sqrt (x * x + y * y) * inv_dist` is a float product, widened after.
                let rho = f64::from((x * x + y * y).sqrt() * inv_dist);
                let k1 = f64::from(THOBY_K1);
                if rho < f64::from(-THOBY_K1) || rho > k1 {
                    [STAND_IN, STAND_IN]
                } else {
                    let theta = (rho / k1).asin() / f64::from(THOBY_K2);
                    let phi = f64::from(y.atan2(x));
                    let s = if theta == 0.0 {
                        id
                    } else {
                        theta.sin() / (d * theta)
                    };
                    to_erect(theta, phi, s, d)
                }
            }
        }
    }

    /// Whether [`Projection::apply`] gives a finite point at `point`, a finite one whose
    /// coordinates' squares stay finite in f32 (lensfun's stand-ins among them), told from
    /// the map's own intermediates by comparisons alone, never by testing for NaN or an
    /// infinity. Three maps can leave their domain:
    ///
    /// - `OrthographicERect` and `EquisolidERect` take `asin` of `r / dist` and `r / 2dist`
    ///   where `r` is below `dist` or `2 dist`, the ratio computed with `inv_dist` rounded
    ///   to f32, so a point just inside can give a ratio just above 1, and NaN;
    /// - `ERectStereographic` divides by `1 + cos(lat) · cos(lon)`, each cosine in f32,
    ///   which is 0 where they round to 1 and −1, and gives an infinity, or NaN where a
    ///   sine is 0 as well.
    ///
    /// The others are finite there: their divisions have divisors bounded away from 0, and
    /// their `asin` arguments cannot pass 1.
    pub fn finite(self, point: [f32; 2], dist: f32, inv_dist: f32) -> bool {
        let [x, y] = point;
        let d = f64::from(dist);
        let id = f64::from(inv_dist);
        match self {
            Projection::OrthographicERect => {
                let r = f64::from((x * x + y * y).sqrt());
                !(r < d && r * id > 1.0)
            }
            Projection::EquisolidERect => {
                let r = f64::from((x * x + y * y).sqrt());
                !(r < d * 2.0 && r * id / 2.0 > 1.0)
            }
            Projection::ERectStereographic => {
                let cosphi = f64::from((y * inv_dist).cos());
                1.0 + cosphi * f64::from((x * inv_dist).cos()) != 0.0
            }
            Projection::FishEyeRect
            | Projection::PanoramicRect
            | Projection::ERectRect
            | Projection::RectFishEye
            | Projection::PanoramicFishEye
            | Projection::ERectFishEye
            | Projection::RectPanoramic
            | Projection::FishEyePanoramic
            | Projection::ERectPanoramic
            | Projection::RectERect
            | Projection::FishEyeERect
            | Projection::PanoramicERect
            | Projection::ERectOrthographic
            | Projection::StereographicERect
            | Projection::ERectEquisolid
            | Projection::ThobyERect
            | Projection::ERectThoby => true,
        }
    }
}

/// A coordinate map, one of the callbacks lensfun keeps in `CoordCallbacks`, with its data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoordMap {
    /// `ModifyCoord_Scale`: both coordinates times `factor`, `1 / scale` in correct mode and
    /// `scale` in distort mode.
    Scale {
        /// The factor.
        factor: f32,
    },
    /// `ModifyCoord_Dist_Poly3`: `× (1 − k₁ + k₁ r²)`.
    DistPoly3 {
        /// `k1`.
        k1: f32,
    },
    /// `ModifyCoord_UnDist_Poly3`: poly3's inverse, by Newton's method.
    UnDistPoly3 {
        /// `1 / k1`, in f32.
        inv_k1: f32,
    },
    /// `ModifyCoord_Dist_Poly5`: `× (1 + k₁ r² + k₂ r⁴)`.
    DistPoly5 {
        /// `k1`.
        k1: f32,
        /// `k2`.
        k2: f32,
    },
    /// `ModifyCoord_UnDist_Poly5`: poly5's inverse, by Newton's method.
    UnDistPoly5 {
        /// `k1`.
        k1: f32,
        /// `k2`.
        k2: f32,
    },
    /// `ModifyCoord_Dist_PTLens`: `× (a r³ + b r² + c r + d)`, `d = 1 − a − b − c`.
    DistPtLens {
        /// `a`.
        a: f32,
        /// `b`.
        b: f32,
        /// `c`.
        c: f32,
    },
    /// `ModifyCoord_UnDist_PTLens`: ptlens's inverse, by Newton's method.
    UnDistPtLens {
        /// `a`.
        a: f32,
        /// `b`.
        b: f32,
        /// `c`.
        c: f32,
    },
    /// One of the projections, `ModifyCoord_Geom_*`.
    Geometry {
        /// Which.
        projection: Projection,
        /// `focal / NormalizedInMillimeters`, in f32.
        dist: f32,
        /// `1 / dist`, in f32.
        inv_dist: f32,
    },
}

/// Newton's method on the radius, as lensfun's inverses run it: from `ru = rd`, until the
/// residual `f(ru)` is within [`NEWTON_EPS`], at most [`NEWTON_STEPS`] steps past the
/// first; `None` where it does not converge.
fn newton(rd: f64, f: impl Fn(f64) -> f64, derivative: impl Fn(f64) -> f64) -> Option<f64> {
    let mut ru = rd;
    let mut step = 0;
    loop {
        let fru = f(ru);
        if (-NEWTON_EPS..NEWTON_EPS).contains(&fru) {
            return Some(ru);
        }
        if step > NEWTON_STEPS {
            return None;
        }
        ru -= fru / derivative(ru);
        step += 1;
    }
}

/// A distortion's inverse at one point: the radius `rd = sqrtf(x² + y²)`, `radius`'s
/// undistorted radius for it, and the point scaled by `ru / rd`. The point stays where `rd`
/// is 0 or where `radius` finds none.
fn undistort(point: [f32; 2], radius: impl Fn(f64) -> Option<f64>) -> [f32; 2] {
    let [x, y] = point;
    let rd = f64::from((x * x + y * y).sqrt());
    if rd == 0.0 {
        return point;
    }
    match radius(rd) {
        Some(ru) => {
            let ru = ru / rd;
            [(f64::from(x) * ru) as f32, (f64::from(y) * ru) as f32]
        }
        None => point,
    }
}

/// Newton's undistorted radius for `rd`, where it converges and `keep` takes it.
fn solved(
    rd: f64,
    f: impl Fn(f64) -> f64,
    derivative: impl Fn(f64) -> f64,
    keep: impl Fn(f64) -> bool,
) -> Option<f64> {
    newton(rd, f, derivative).filter(|&ru| keep(ru))
}

impl CoordMap {
    /// lensfun's name for the map's function.
    pub fn name(&self) -> &'static str {
        match self {
            CoordMap::Scale { .. } => "ModifyCoord_Scale",
            CoordMap::DistPoly3 { .. } => "ModifyCoord_Dist_Poly3",
            CoordMap::UnDistPoly3 { .. } => "ModifyCoord_UnDist_Poly3",
            CoordMap::DistPoly5 { .. } => "ModifyCoord_Dist_Poly5",
            CoordMap::UnDistPoly5 { .. } => "ModifyCoord_UnDist_Poly5",
            CoordMap::DistPtLens { .. } => "ModifyCoord_Dist_PTLens",
            CoordMap::UnDistPtLens { .. } => "ModifyCoord_UnDist_PTLens",
            CoordMap::Geometry { projection, .. } => projection.name(),
        }
    }

    /// The map's data, the floats lensfun copies into the callback, in its order.
    pub fn data(&self) -> Vec<f32> {
        match *self {
            CoordMap::Scale { factor } => vec![factor],
            CoordMap::DistPoly3 { k1 } => vec![k1],
            CoordMap::UnDistPoly3 { inv_k1 } => vec![inv_k1],
            CoordMap::DistPoly5 { k1, k2 } | CoordMap::UnDistPoly5 { k1, k2 } => vec![k1, k2],
            CoordMap::DistPtLens { a, b, c } | CoordMap::UnDistPtLens { a, b, c } => {
                vec![a, b, c]
            }
            CoordMap::Geometry { dist, inv_dist, .. } => vec![dist, inv_dist],
        }
    }

    /// The map at one point, as lensfun computes it.
    pub fn apply(&self, point: [f32; 2]) -> [f32; 2] {
        let [x, y] = point;
        match *self {
            CoordMap::Scale { factor } => [x * factor, y * factor],
            CoordMap::DistPoly3 { k1 } => {
                let one_minus_k1 = (1.0 - f64::from(k1)) as f32;
                let poly2 = one_minus_k1 + k1 * (x * x + y * y);
                [x * poly2, y * poly2]
            }
            CoordMap::UnDistPoly3 { .. }
            | CoordMap::UnDistPoly5 { .. }
            | CoordMap::UnDistPtLens { .. } => undistort(point, |rd| self.undistorted_radius(rd)),
            CoordMap::DistPoly5 { k1, k2 } => {
                let ru2 = x * x + y * y;
                let poly4 = (1.0 + f64::from(k1 * ru2) + f64::from(k2 * ru2 * ru2)) as f32;
                [x * poly4, y * poly4]
            }
            CoordMap::DistPtLens { a, b, c } => {
                let d = (1.0 - f64::from(a) - f64::from(b) - f64::from(c)) as f32;
                let ru2 = x * x + y * y;
                let r = ru2.sqrt();
                let poly3 = a * ru2 * r + b * ru2 + c * r + d;
                [x * poly3, y * poly3]
            }
            CoordMap::Geometry {
                projection,
                dist,
                inv_dist,
            } => projection.apply(point, dist, inv_dist),
        }
    }

    /// The radius a distortion's inverse, `ModifyCoord_UnDist_Poly3`, `_Poly5` or
    /// `_PTLens`, finds for a point at radius `rd` above 0, in double as lensfun runs it:
    /// Newton's root where it converges to a radius not negative, `None` where lensfun
    /// leaves the point, and for every other map.
    pub fn undistorted_radius(&self, rd: f64) -> Option<f64> {
        match *self {
            CoordMap::UnDistPoly3 { inv_k1 } => {
                let inv_k1_64 = f64::from(inv_k1);
                let one_minus_k1_div_k1 = f64::from(((1.0 - 1.0 / inv_k1_64) * inv_k1_64) as f32);
                let rd_div_k1 = f64::from((rd * inv_k1_64) as f32);
                solved(
                    rd,
                    |ru| ru * ru * ru + ru * one_minus_k1_div_k1 - rd_div_k1,
                    |ru| 3.0 * ru * ru + one_minus_k1_div_k1,
                    |ru| ru >= 0.0,
                )
            }
            CoordMap::UnDistPoly5 { k1, k2 } => {
                let (k1_64, k2_64) = (f64::from(k1), f64::from(k2));
                let (k1_3, k2_5) = (f64::from(3.0 * k1), f64::from(5.0 * k2));
                solved(
                    rd,
                    |ru| {
                        let ru2 = ru * ru;
                        ru * (1.0 + k1_64 * ru2 + k2_64 * ru2 * ru2) - rd
                    },
                    |ru| {
                        let ru2 = ru * ru;
                        1.0 + k1_3 * ru2 + k2_5 * ru2 * ru2
                    },
                    |ru| ru >= 0.0,
                )
            }
            CoordMap::UnDistPtLens { a, b, c } => {
                let d = f64::from((1.0 - f64::from(a) - f64::from(b) - f64::from(c)) as f32);
                // `4 * a`, `3 * b` and `2 * c` are floats in lensfun, so rounded to f32.
                let (a4, b3, c2) = (f64::from(4.0 * a), f64::from(3.0 * b), f64::from(2.0 * c));
                let (a, b, c) = (f64::from(a), f64::from(b), f64::from(c));
                solved(
                    rd,
                    |ru| ru * (a * ru * ru * ru + b * ru * ru + c * ru + d) - rd,
                    |ru| a4 * ru * ru * ru + b3 * ru * ru + c2 * ru + d,
                    |ru| ru >= 0.0,
                )
            }
            CoordMap::Scale { .. }
            | CoordMap::DistPoly3 { .. }
            | CoordMap::DistPoly5 { .. }
            | CoordMap::DistPtLens { .. }
            | CoordMap::Geometry { .. } => None,
        }
    }
}

/// A subpixel map, one of the callbacks lensfun keeps in `SubpixelCallbacks`: TCA, which
/// moves red's and blue's positions and leaves green's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SubpixelMap {
    /// `ModifyCoord_TCA_Linear`: red's position times `kr`, blue's times `kb`.
    TcaLinear {
        /// `kr`.
        kr: f32,
        /// `kb`.
        kb: f32,
    },
    /// `ModifyCoord_UnTCA_Linear`: the same arithmetic with `1 / kr` and `1 / kb`, in f32.
    UnTcaLinear {
        /// `1 / kr`.
        kr: f32,
        /// `1 / kb`.
        kb: f32,
    },
    /// `ModifyCoord_TCA_Poly3`: `× (b r² + c r + v)`, each channel at its own radius.
    TcaPoly3 {
        /// `vr`, `vb`, `cr`, `cb`, `br` and `bb`.
        terms: [f32; 6],
    },
    /// `ModifyCoord_UnTCA_Poly3`: poly3's inverse, by Newton's method.
    UnTcaPoly3 {
        /// `vr`, `vb`, `cr`, `cb`, `br` and `bb`.
        terms: [f32; 6],
    },
}

/// TCA poly3's inverse for one channel: `b ru³ + c ru² + v ru = rd` by Newton's method, the
/// point moved only where it converges to a positive radius.
fn untca_poly3(point: [f32; 2], v: f32, c: f32, b: f32) -> [f32; 2] {
    undistort(point, |rd| untca_poly3_radius(rd, v, c, b))
}

/// The radius TCA poly3's inverse, `ModifyCoord_UnTCA_Poly3`, finds on one channel for a
/// point at radius `rd` above 0, in double as lensfun runs it: Newton's root of
/// `b ru³ + c ru² + v ru = rd` where it converges to a positive radius, `None` where
/// lensfun leaves the point.
pub fn untca_poly3_radius(rd: f64, v: f32, c: f32, b: f32) -> Option<f64> {
    let (v, c64, b64) = (f64::from(v), f64::from(c), f64::from(b));
    let (b3, c2) = (f64::from(3.0 * b), f64::from(2.0 * c));
    solved(
        rd,
        |ru| {
            let ru2 = ru * ru;
            b64 * ru2 * ru + c64 * ru2 + v * ru - rd
        },
        |ru| b3 * ru * ru + c2 * ru + v,
        |ru| ru > 0.0,
    )
}

impl SubpixelMap {
    /// lensfun's name for the map's function.
    pub fn name(&self) -> &'static str {
        match self {
            SubpixelMap::TcaLinear { .. } => "ModifyCoord_TCA_Linear",
            SubpixelMap::UnTcaLinear { .. } => "ModifyCoord_UnTCA_Linear",
            SubpixelMap::TcaPoly3 { .. } => "ModifyCoord_TCA_Poly3",
            SubpixelMap::UnTcaPoly3 { .. } => "ModifyCoord_UnTCA_Poly3",
        }
    }

    /// The map's data, the floats lensfun copies into the callback, in its order.
    pub fn data(&self) -> Vec<f32> {
        match *self {
            SubpixelMap::TcaLinear { kr, kb } | SubpixelMap::UnTcaLinear { kr, kb } => {
                vec![kr, kb]
            }
            SubpixelMap::TcaPoly3 { terms } | SubpixelMap::UnTcaPoly3 { terms } => terms.to_vec(),
        }
    }

    /// The map at one pixel's three positions, red, green and blue, as lensfun computes it.
    pub fn apply(&self, rgb: [[f32; 2]; 3]) -> [[f32; 2]; 3] {
        let [mut red, green, mut blue] = rgb;
        match *self {
            SubpixelMap::TcaLinear { kr, kb } | SubpixelMap::UnTcaLinear { kr, kb } => {
                red = [red[0] * kr, red[1] * kr];
                blue = [blue[0] * kb, blue[1] * kb];
            }
            SubpixelMap::TcaPoly3 { terms } => {
                let [vr, vb, cr, cb, br, bb] = terms;
                // lensfun skips both square roots where neither `c` is used.
                let poly2 = |[x, y]: [f32; 2], v: f32, c: f32, b: f32| {
                    let ru2 = x * x + y * y;
                    let poly2 = if cr == 0.0 && cb == 0.0 {
                        b * ru2 + v
                    } else {
                        b * ru2 + c * ru2.sqrt() + v
                    };
                    [x * poly2, y * poly2]
                };
                red = poly2(red, vr, cr, br);
                blue = poly2(blue, vb, cb, bb);
            }
            SubpixelMap::UnTcaPoly3 { terms } => {
                let [vr, vb, cr, cb, br, bb] = terms;
                red = untca_poly3(red, vr, cr, br);
                blue = untca_poly3(blue, vb, cb, bb);
            }
        }
        [red, green, blue]
    }
}

/// A colour map, one of the callbacks lensfun keeps in `ColorCallbacks`: vignetting's
/// multiplier, `c = 1 + k₁ r² + k₂ r⁴ + k₃ r⁶`, `r` in lensfun's second coordinate system,
/// where 1 is the half-diagonal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColourMap {
    /// `k1`, `k2` and `k3`.
    pub terms: [f32; 3],
    /// `NormScale / AspectRatioCorrection`, in f32: one pixel in the second system, which
    /// lensfun steps `r²` by along a row of several pixels.
    pub step: f32,
    /// `1 / AspectRatioCorrection`, in f32: the first system to the second.
    pub to_diagonal: f32,
    /// `ModifyColor_Vignetting_PA`, which multiplies by `c` (distort mode), rather than
    /// `ModifyColor_DeVignetting_PA`, which multiplies by `1 / c` (correct mode).
    pub reverse: bool,
}

impl ColourMap {
    /// lensfun's name for the map's function, as instantiated for f32 pixels.
    pub fn name(&self) -> &'static str {
        if self.reverse {
            "ModifyColor_Vignetting_PA"
        } else {
            "ModifyColor_DeVignetting_PA"
        }
    }

    /// The map's data, the five floats lensfun copies into the callback, in its order.
    pub fn data(&self) -> Vec<f32> {
        vec![
            self.terms[0],
            self.terms[1],
            self.terms[2],
            self.step,
            self.to_diagonal,
        ]
    }

    /// The multiplier at one point of the first coordinate system: `c`, or `1.0f / c`, in
    /// f32. The polynomial's sum is in f64 (lensfun's `1.0 +` is a double) and rounded
    /// once.
    pub fn multiplier(&self, point: [f32; 2]) -> f32 {
        let x = point[0] * self.to_diagonal;
        let y = point[1] * self.to_diagonal;
        let r2 = x * x + y * y;
        let r4 = r2 * r2;
        let r6 = r4 * r2;
        let [k1, k2, k3] = self.terms;
        let c = (1.0 + f64::from(k1 * r2) + f64::from(k2 * r4) + f64::from(k3 * r6)) as f32;
        if self.reverse { c } else { 1.0 / c }
    }
}

#[cfg(test)]
mod tests;
