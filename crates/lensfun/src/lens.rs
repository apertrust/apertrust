// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/lens.cpp and
// include/lensfun/lensfun.h.in)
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

//! A lens, lensfun's `lfLens`, with its calibrations, `GuessParameters`, its check and its
//! comparator.

use crate::name::parse_lens_name;
use crate::strings::{MlStr, lf_strcmp, text};

/// A lens's projection, lensfun's `lfLensType`, with its values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LensType {
    /// `LF_UNKNOWN`, which no database entry has: a lens's type is rectilinear unless its
    /// `<type>` says otherwise.
    #[default]
    Unknown = 0,
    /// `rectilinear`.
    Rectilinear = 1,
    /// `fisheye`: equidistant.
    Fisheye = 2,
    /// `panoramic`: cylindrical.
    Panoramic = 3,
    /// `equirectangular`.
    Equirectangular = 4,
    /// `orthographic`.
    FisheyeOrthographic = 5,
    /// `stereographic`.
    FisheyeStereographic = 6,
    /// `equisolid`.
    FisheyeEquisolid = 7,
    /// `fisheye_thoby`.
    FisheyeThoby = 8,
}

/// A distortion model, `lfDistortionModel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DistortionModel {
    /// `none`, and a calibration that names no model.
    #[default]
    None = 0,
    /// `poly3`.
    Poly3 = 1,
    /// `poly5`.
    Poly5 = 2,
    /// `ptlens`.
    PtLens = 3,
}

/// A transverse chromatic aberration model, `lfTCAModel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TcaModel {
    /// `none`, and a calibration that names no model.
    #[default]
    None = 0,
    /// `linear`.
    Linear = 1,
    /// `poly3`.
    Poly3 = 2,
}

/// A vignetting model, `lfVignettingModel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VignettingModel {
    /// `none`, and a calibration that names no model.
    #[default]
    None = 0,
    /// `pa`: Pablo d'Angelo's.
    Pa = 1,
}

/// A crop's shape, `lfCropMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CropMode {
    /// `no_crop`, and a crop that names no mode.
    #[default]
    NoCrop = 0,
    /// `crop_rectangle`.
    Rectangle = 1,
    /// `crop_circle`.
    Circle = 2,
}

/// `<distortion>`, `lfLensCalibDistortion`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalibDistortion {
    /// `model`.
    pub model: DistortionModel,
    /// `focal`: the focal length it was measured at, in mm.
    pub focal: f32,
    /// `a` or `k1`, `b` or `k2`, and `c`.
    pub terms: [f32; 3],
}

/// `<tca>`, `lfLensCalibTCA`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalibTca {
    /// `model`.
    pub model: TcaModel,
    /// `focal`, in mm.
    pub focal: f32,
    /// `kr` or `vr`, `kb` or `vb`, `cr`, `cb`, `br` and `bb`; the reader makes the first two
    /// 1 where they are missing.
    pub terms: [f32; 6],
}

/// `<vignetting>`, `lfLensCalibVignetting`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalibVignetting {
    /// `model`.
    pub model: VignettingModel,
    /// `focal`, in mm.
    pub focal: f32,
    /// `aperture`, the f-number.
    pub aperture: f32,
    /// `distance`, in m.
    pub distance: f32,
    /// `k1`, `k2` and `k3`.
    pub terms: [f32; 3],
}

/// `<crop>`, `lfLensCalibCrop`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalibCrop {
    /// `focal`, in mm.
    pub focal: f32,
    /// `mode`.
    pub crop_mode: CropMode,
    /// `left`, `right`, `top` and `bottom`.
    pub crop: [f32; 4],
}

/// `<field_of_view>`, `lfLensCalibFov`, which lensfun reads with a warning that it is
/// deprecated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalibFov {
    /// `focal`, in mm.
    pub focal: f32,
    /// `fov`, in degrees.
    pub field_of_view: f32,
}

/// `<real-focal-length>`, `lfLensCalibRealFocal`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalibRealFocal {
    /// `focal`: the nominal focal length, in mm.
    pub focal: f32,
    /// `real-focal`: the real one, in mm.
    pub real_focal: f32,
}

/// A lens, as `<lens>` gives it, its focal and aperture range completed by
/// [`Lens::guess_parameters`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lens {
    /// `<maker>`, with its translations.
    pub maker: Option<MlStr>,
    /// `<model>`, with its translations.
    pub model: Option<MlStr>,
    /// The shortest focal length, in mm: `<focal min>` or `value`, else guessed.
    pub min_focal: f32,
    /// The longest focal length, in mm: `<focal max>` or `value`, else guessed.
    pub max_focal: f32,
    /// The smallest f-number: `<aperture min>` or `value`, else guessed.
    pub min_aperture: f32,
    /// The largest f-number: `<aperture max>` or `value`, else guessed.
    pub max_aperture: f32,
    /// `<mount>`, every one in the order read, repeats kept.
    pub mounts: Vec<String>,
    /// `<center x>`: the optical centre's offset from the image's.
    pub center_x: f32,
    /// `<center y>`.
    pub center_y: f32,
    /// `<cropfactor>`: the crop factor of the camera the lens was calibrated on.
    pub crop_factor: f32,
    /// `<aspect-ratio>`: the calibration's frame, long side over short, 1.5 where it is
    /// missing.
    pub aspect_ratio: f32,
    /// `<type>`, rectilinear where it is missing.
    pub lens_type: LensType,
    /// The distortion calibrations, one for each focal length.
    pub calib_distortion: Vec<CalibDistortion>,
    /// The TCA calibrations, one for each focal length.
    pub calib_tca: Vec<CalibTca>,
    /// The vignetting calibrations, one for each focal length, aperture and distance.
    pub calib_vignetting: Vec<CalibVignetting>,
    /// The crops, one for each focal length.
    pub calib_crop: Vec<CalibCrop>,
    /// The fields of view, one for each focal length.
    pub calib_fov: Vec<CalibFov>,
    /// The real focal lengths, one for each focal length.
    pub calib_real_focal: Vec<CalibRealFocal>,
}

/// `_lf_addobj(list, item, cmp)`: `item` in place of the first entry `same` finds, else at
/// the end.
fn add_or_replace<T>(list: &mut Vec<T>, item: T, same: impl Fn(&T, &T) -> bool) {
    match list.iter().position(|old| same(&item, old)) {
        Some(at) => list[at] = item,
        None => list.push(item),
    }
}

/// lensfun's stand-ins for no value yet, `float (INT_MAX)` and `float (INT_MIN)`.
const NONE_ABOVE: f32 = 2_147_483_648.0;
const NONE_BELOW: f32 = -2_147_483_648.0;

impl Lens {
    /// `lfLens::AddCalibDistortion`: a calibration at a focal length already calibrated
    /// replaces the earlier one, in its place.
    pub fn add_calib_distortion(&mut self, calibration: CalibDistortion) {
        add_or_replace(&mut self.calib_distortion, calibration, |a, b| {
            a.focal == b.focal
        });
    }

    /// `lfLens::AddCalibTCA`, the same by focal length.
    pub fn add_calib_tca(&mut self, calibration: CalibTca) {
        add_or_replace(&mut self.calib_tca, calibration, |a, b| a.focal == b.focal);
    }

    /// `lfLens::AddCalibVignetting`, the same by focal length, distance and aperture.
    pub fn add_calib_vignetting(&mut self, calibration: CalibVignetting) {
        add_or_replace(&mut self.calib_vignetting, calibration, |a, b| {
            a.focal == b.focal && a.distance == b.distance && a.aperture == b.aperture
        });
    }

    /// `lfLens::AddCalibCrop`, the same by focal length.
    pub fn add_calib_crop(&mut self, calibration: CalibCrop) {
        add_or_replace(&mut self.calib_crop, calibration, |a, b| a.focal == b.focal);
    }

    /// `lfLens::AddCalibFov`, the same by focal length.
    pub fn add_calib_fov(&mut self, calibration: CalibFov) {
        add_or_replace(&mut self.calib_fov, calibration, |a, b| a.focal == b.focal);
    }

    /// `lfLens::AddCalibRealFocal`, the same by focal length.
    pub fn add_calib_real_focal(&mut self, calibration: CalibRealFocal) {
        add_or_replace(&mut self.calib_real_focal, calibration, |a, b| {
            a.focal == b.focal
        });
    }

    /// `lfLens::GuessParameters`: where the minimum focal length or aperture is missing,
    /// they and the others missing are taken from the model's name, unless it names an
    /// adapter, a reducer, a booster, an extender or a converter, and from the focal lengths
    /// and apertures the calibrations were measured at. The maximum focal length is the
    /// minimum where it is still missing.
    pub fn guess_parameters(&mut self) {
        let mut minf = NONE_ABOVE;
        let mut maxf = NONE_BELOW;
        let mut mina = NONE_ABOVE;
        let mut maxa = NONE_BELOW;
        let missing = self.min_aperture == 0.0 || self.min_focal == 0.0;

        if let Some(model) = self.model.as_ref().map(MlStr::as_str)
            && missing
            && !["adapter", "reducer", "booster", "extender", "converter"]
                .iter()
                .any(|word| model.contains(word))
            && let Some(numbers) = parse_lens_name(model)
        {
            if let Some(value) = numbers.min_focal {
                minf = value;
            }
            if let Some(value) = numbers.max_focal {
                maxf = value;
            }
            if let Some(value) = numbers.min_aperture {
                mina = value;
            }
        }

        if missing {
            let mut focal = |f: f32| {
                if f < minf {
                    minf = f;
                }
                if f > maxf {
                    maxf = f;
                }
            };
            self.calib_distortion.iter().for_each(|c| focal(c.focal));
            self.calib_tca.iter().for_each(|c| focal(c.focal));
            for calibration in &self.calib_vignetting {
                focal(calibration.focal);
                let a = calibration.aperture;
                if a < mina {
                    mina = a;
                }
                if a > maxa {
                    maxa = a;
                }
            }
            self.calib_crop.iter().for_each(|c| focal(c.focal));
            self.calib_fov.iter().for_each(|c| focal(c.focal));
            self.calib_real_focal.iter().for_each(|c| focal(c.focal));
        }

        if minf != NONE_ABOVE && self.min_focal == 0.0 {
            self.min_focal = minf;
        }
        if maxf != NONE_BELOW && self.max_focal == 0.0 {
            self.max_focal = maxf;
        }
        if mina != NONE_ABOVE && self.min_aperture == 0.0 {
            self.min_aperture = mina;
        }
        if maxa != NONE_BELOW && self.max_aperture == 0.0 {
            self.max_aperture = maxa;
        }
        if self.max_focal == 0.0 {
            self.max_focal = self.min_focal;
        }
    }

    /// `lfLens::Check`: [`Lens::guess_parameters`] first, then a lens needs a model, a
    /// mount, a crop factor that is not 0 or below, a focal range in order, an aperture
    /// range in order where it has a maximum, and an aspect ratio that is not below 1.
    pub(crate) fn check(&mut self) -> bool {
        self.guess_parameters();
        let refused = self.model.is_none()
            || self.mounts.is_empty()
            || self.crop_factor <= 0.0
            || self.min_focal > self.max_focal
            || (self.max_aperture != 0.0 && self.min_aperture > self.max_aperture)
            || self.aspect_ratio < 1.0;
        !refused
    }
}

/// `_lf_lens_name_compare`: by maker, then model.
pub(crate) fn name_compare(a: &Lens, b: &Lens) -> i32 {
    let cmp = lf_strcmp(text(a.maker.as_ref()), text(b.maker.as_ref()));
    if cmp != 0 {
        return cmp;
    }
    lf_strcmp(text(a.model.as_ref()), text(b.model.as_ref()))
}

/// `_lf_lens_compare`: by maker and model, then by crop factor, as lensfun's
/// `int ((a - b) * 100)` truncates it, so crop factors closer than 0.01 compare equal.
pub(crate) fn compare(a: &Lens, b: &Lens) -> i32 {
    let cmp = name_compare(a, b);
    if cmp != 0 {
        return cmp;
    }
    ((a.crop_factor - b.crop_factor) * 100.0) as i32
}

#[cfg(test)]
mod tests;
