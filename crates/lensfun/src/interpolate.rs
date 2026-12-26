// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/lens.cpp and
// libs/lensfun/auxfun.cpp)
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

//! A lens's calibrations interpolated at a photo's settings: `lfLens::InterpolateDistortion`,
//! `InterpolateTCA`, `InterpolateVignetting`, `InterpolateFov` and `InterpolateRealFocal`,
//! with `__insert_spline`, `__parameter_scales`, `__vignetting_dist` and `_lf_interpolate`.
//!
//! Every step is in f32 where lensfun's is, and in f64 where C's promotions put it: a
//! float divided into a double constant, say, is divided in double and rounded once. The
//! weights of vignetting's inverse distance weighting are `powf`'s, since C++ picks the
//! float overload for `pow (float, float)`.

use crate::lens::{
    CalibDistortion, CalibFov, CalibRealFocal, CalibTca, CalibVignetting, DistortionModel, Lens,
    TcaModel, VignettingModel,
};

/// `_lf_interpolate(y1, y2, y3, y4, t)`: the cubic Hermite between `y2` (at `t` 0) and `y3`
/// (at `t` 1), with Catmull-Rom tangents `(y3 − y1) / 2` and `(y4 − y2) / 2`, or `y3 − y2`
/// where an outer point is missing. lensfun marks a missing point with `FLT_MAX`.
pub(crate) fn hermite(y1: Option<f32>, y2: f32, y3: f32, y4: Option<f32>, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    let tg2 = match y1 {
        None => y3 - y2,
        Some(y1) => (y3 - y1) * 0.5,
    };
    let tg3 = match y4 {
        None => y3 - y2,
        Some(y4) => (y4 - y2) * 0.5,
    };
    (2.0 * t3 - 3.0 * t2 + 1.0) * y2
        + (t3 - 2.0 * t2 + t) * tg2
        + (-2.0 * t3 + 3.0 * t2) * y3
        + (t3 - t2) * tg3
}

/// The calibrations an interpolation uses, from `__insert_spline`: the slots 1 and 0 hold
/// the nearest and the next nearest calibration above the focal length, 2 and 3 the
/// nearest and the next nearest below it.
enum Bracket<'a, T> {
    /// One calibration taken as it is: the one at the focal length itself, or, with none on
    /// one side, the nearest on the other.
    Taken(&'a T),
    /// The four slots, 1 and 2 both filled.
    Between([Option<&'a T>; 4]),
}

/// `__insert_spline(spline, spline_dist, dist, val)`: `val`, `dist` = focal length minus
/// its focal length, into its slot, the farther one moved out.
fn insert_spline<'a, T>(
    spline: &mut [Option<&'a T>; 4],
    spline_dist: &mut [f32; 4],
    dist: f32,
    val: &'a T,
) {
    if dist < 0.0 {
        if dist > spline_dist[1] {
            spline_dist[0] = spline_dist[1];
            spline_dist[1] = dist;
            spline[0] = spline[1];
            spline[1] = Some(val);
        } else if dist > spline_dist[0] {
            spline_dist[0] = dist;
            spline[0] = Some(val);
        }
    } else if dist < spline_dist[2] {
        spline_dist[3] = spline_dist[2];
        spline_dist[2] = dist;
        spline[3] = spline[2];
        spline[2] = Some(val);
    } else if dist < spline_dist[3] {
        spline_dist[3] = dist;
        spline[3] = Some(val);
    }
}

/// The loop every interpolation by focal length shares: the first calibration at exactly
/// `focal` is taken, else the four nearest go into their slots; with none on one side,
/// the nearest on the other is taken; with none at all, nothing.
fn bracket<'a, T>(
    calibrations: impl IntoIterator<Item = &'a T>,
    focal: f32,
    focal_of: impl Fn(&T) -> f32,
) -> Option<Bracket<'a, T>> {
    let mut spline = [None; 4];
    let mut spline_dist = [-f32::MAX, -f32::MAX, f32::MAX, f32::MAX];
    for calibration in calibrations {
        let df = focal - focal_of(calibration);
        if df == 0.0 {
            return Some(Bracket::Taken(calibration));
        }
        insert_spline(&mut spline, &mut spline_dist, df, calibration);
    }
    match (spline[1], spline[2]) {
        (Some(_), Some(_)) => Some(Bracket::Between(spline)),
        (Some(one), None) | (None, Some(one)) => Some(Bracket::Taken(one)),
        (None, None) => None,
    }
}

/// `t` from slot 1 to slot 2: `(focal − f₁) / (f₂ − f₁)`.
fn position<T>(spline: &[Option<&T>; 4], focal: f32, focal_of: impl Fn(&T) -> f32) -> f32 {
    let (Some(one), Some(two)) = (spline[1], spline[2]) else {
        unreachable!("a bracket between two calibrations fills slots 1 and 2")
    };
    (focal - focal_of(one)) / (focal_of(two) - focal_of(one))
}

/// One term interpolated over the four slots, each value multiplied by its scale
/// (`__parameter_scales`' values: the slot's focal length, or 1) and the result divided by
/// the scale at the focal length itself.
fn interpolate_term<T>(
    spline: &[Option<&T>; 4],
    t: f32,
    value: impl Fn(&T) -> f32,
    scale: impl Fn(&T) -> f32,
    scale_at_focal: f32,
) -> f32 {
    let scaled = |slot: Option<&T>| slot.map(|c| value(c) * scale(c));
    let (Some(one), Some(two)) = (scaled(spline[1]), scaled(spline[2])) else {
        unreachable!("a bracket between two calibrations fills slots 1 and 2")
    };
    hermite(scaled(spline[0]), one, two, scaled(spline[3]), t) / scale_at_focal
}

/// `__vignetting_dist(lens, calibration, focal, aperture, distance)`: how far a vignetting
/// calibration lies from the settings, the focal lengths as fractions of the lens's range,
/// the apertures as `4 / aperture` and the distances as `0.1 / distance`.
fn vignetting_dist(
    lens: &Lens,
    calibration: &CalibVignetting,
    focal: f32,
    aperture: f32,
    distance: f32,
) -> f32 {
    let mut f1 = focal - lens.min_focal;
    let mut f2 = calibration.focal - lens.min_focal;
    let df = lens.max_focal - lens.min_focal;
    if df != 0.0 {
        f1 /= df;
        f2 /= df;
    }
    let a1 = (4.0 / f64::from(aperture)) as f32;
    let a2 = (4.0 / f64::from(calibration.aperture)) as f32;
    let d1 = (0.1 / f64::from(distance)) as f32;
    let d2 = (0.1 / f64::from(calibration.distance)) as f32;
    ((f2 - f1) * (f2 - f1) + (a2 - a1) * (a2 - a1) + (d2 - d1) * (d2 - d1)).sqrt()
}

/// The power of vignetting's inverse distance weighting.
const POWER: f32 = 3.5;

impl Lens {
    /// `lfLens::InterpolateDistortion(focal)`: the distortion at `focal`, from the
    /// calibrations of the first model met, others skipped. Between calibrations each term
    /// is multiplied by its calibration's focal length, interpolated and divided by
    /// `focal`; a calibration taken as it is keeps its own focal length and terms.
    pub fn interpolate_distortion(&self, focal: f32) -> Option<CalibDistortion> {
        let model = self
            .calib_distortion
            .iter()
            .map(|c| c.model)
            .find(|&model| model != DistortionModel::None)?;
        let calibrations = self.calib_distortion.iter().filter(|c| c.model == model);
        match bracket(calibrations, focal, |c| c.focal)? {
            Bracket::Taken(calibration) => Some(*calibration),
            Bracket::Between(spline) => {
                let t = position(&spline, focal, |c| c.focal);
                let terms = std::array::from_fn(|i| {
                    interpolate_term(&spline, t, |c| c.terms[i], |c| c.focal, focal)
                });
                Some(CalibDistortion {
                    model,
                    focal,
                    terms,
                })
            }
        }
    }

    /// `lfLens::InterpolateTCA(focal)`, as [`Lens::interpolate_distortion`], but the first
    /// two terms (`kr` and `kb`, or `vr` and `vb`) are interpolated as they are, unscaled.
    pub fn interpolate_tca(&self, focal: f32) -> Option<CalibTca> {
        let model = self
            .calib_tca
            .iter()
            .map(|c| c.model)
            .find(|&model| model != TcaModel::None)?;
        let calibrations = self.calib_tca.iter().filter(|c| c.model == model);
        match bracket(calibrations, focal, |c| c.focal)? {
            Bracket::Taken(calibration) => Some(*calibration),
            Bracket::Between(spline) => {
                let t = position(&spline, focal, |c| c.focal);
                let terms = std::array::from_fn(|i| {
                    if i < 2 {
                        interpolate_term(&spline, t, |c| c.terms[i], |_| 1.0, 1.0)
                    } else {
                        interpolate_term(&spline, t, |c| c.terms[i], |c| c.focal, focal)
                    }
                });
                Some(CalibTca {
                    model,
                    focal,
                    terms,
                })
            }
        }
    }

    /// `lfLens::InterpolateVignetting(focal, aperture, distance)`: inverse distance
    /// weighting with power 3.5 over every calibration of the first model, by
    /// `vignetting_dist`. A calibration closer than 0.0001 is taken as it is; where the
    /// closest is farther than 1, there is none.
    ///
    /// The first model is the first calibration's, even `none`: lensfun skips a calibration
    /// only where a model other than `none` is already taken and it has another.
    pub fn interpolate_vignetting(
        &self,
        focal: f32,
        aperture: f32,
        distance: f32,
    ) -> Option<CalibVignetting> {
        if self.calib_vignetting.is_empty() {
            return None;
        }
        let mut model = VignettingModel::None;
        let mut result = CalibVignetting {
            model,
            focal,
            aperture,
            distance,
            terms: [0.0; 3],
        };
        let mut total_weighting = 0.0_f32;
        let mut smallest = f32::MAX;
        for calibration in &self.calib_vignetting {
            if model == VignettingModel::None {
                model = calibration.model;
                result.model = model;
            } else if model != calibration.model {
                continue;
            }

            let interpolation_distance =
                vignetting_dist(self, calibration, focal, aperture, distance);
            if interpolation_distance < 0.0001 {
                return Some(*calibration);
            }

            // std::min (smallest, distance), which keeps `smallest` unless the distance is
            // below it.
            if interpolation_distance < smallest {
                smallest = interpolation_distance;
            }
            let weighting = (1.0 / f64::from(interpolation_distance.powf(POWER))).abs() as f32;
            for (term, value) in result.terms.iter_mut().zip(calibration.terms) {
                *term += weighting * value;
            }
            total_weighting += weighting;
        }

        if smallest > 1.0 {
            return None;
        }
        if total_weighting > 0.0 && smallest < f32::MAX {
            for term in &mut result.terms {
                *term /= total_weighting;
            }
            Some(result)
        } else {
            None
        }
    }

    /// `lfLens::InterpolateFov(focal)`: the field of view at `focal`, over the calibrations
    /// whose field of view is not 0, unscaled.
    pub fn interpolate_fov(&self, focal: f32) -> Option<CalibFov> {
        let calibrations = self.calib_fov.iter().filter(|c| c.field_of_view != 0.0);
        match bracket(calibrations, focal, |c| c.focal)? {
            Bracket::Taken(calibration) => Some(*calibration),
            Bracket::Between(spline) => {
                let t = position(&spline, focal, |c| c.focal);
                let field_of_view = interpolate_term(&spline, t, |c| c.field_of_view, |_| 1.0, 1.0);
                Some(CalibFov {
                    focal,
                    field_of_view,
                })
            }
        }
    }

    /// `lfLens::InterpolateRealFocal(focal)`: the real focal length at `focal`, over the
    /// calibrations whose real focal length is not 0, unscaled.
    pub fn interpolate_real_focal(&self, focal: f32) -> Option<CalibRealFocal> {
        let calibrations = self.calib_real_focal.iter().filter(|c| c.real_focal != 0.0);
        match bracket(calibrations, focal, |c| c.focal)? {
            Bracket::Taken(calibration) => Some(*calibration),
            Bracket::Between(spline) => {
                let t = position(&spline, focal, |c| c.focal);
                let real_focal = interpolate_term(&spline, t, |c| c.real_focal, |_| 1.0, 1.0);
                Some(CalibRealFocal { focal, real_focal })
            }
        }
    }
}

#[cfg(test)]
mod tests;
