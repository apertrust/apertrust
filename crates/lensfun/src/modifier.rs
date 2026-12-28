// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/modifier.cpp,
// libs/lensfun/mod-coord.cpp, libs/lensfun/mod-subpix.cpp and libs/lensfun/mod-color.cpp)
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

//! lensfun's image modifier, `lfModifier`: its constants, the callbacks `Initialize` adds,
//! kept as data ([`CoordMap`], [`SubpixelMap`], [`ColourMap`]) in lensfun's order, a pixel
//! put through them, and the automatic scale, `GetAutoScale`.
//!
//! lensfun's coordinate systems (`modifier.cpp`): a pixel `(X, Y)` becomes
//! `(X · NormScale − CenterX, Y · NormScale − CenterY)`, in the first system, where 1 is
//! half the shorter side of the calibration's sensor; scale, projection, distortion and
//! TCA work there. Vignetting works in the second, where 1 is the half-diagonal, and the
//! projections in the third, where 1 is the focal length.

use std::f64::consts::PI;
use std::ops::{BitOr, BitOrAssign};

use crate::lens::{
    CalibDistortion, CalibTca, CalibVignetting, DistortionModel, Lens, LensType, TcaModel,
    VignettingModel,
};
use crate::maps::{ColourMap, CoordMap, NEWTON_EPS, Projection, SubpixelMap};
use crate::sorted::insert_sorted;

/// What a modifier corrects, lensfun's `LF_MODIFY_*` flags, combined with `|`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modify(u32);

impl Modify {
    /// Nothing.
    pub const NONE: Modify = Modify(0);
    /// `LF_MODIFY_TCA`.
    pub const TCA: Modify = Modify(0x01);
    /// `LF_MODIFY_VIGNETTING`.
    pub const VIGNETTING: Modify = Modify(0x02);
    /// `LF_MODIFY_DISTORTION`.
    pub const DISTORTION: Modify = Modify(0x08);
    /// `LF_MODIFY_GEOMETRY`: the projection's conversion.
    pub const GEOMETRY: Modify = Modify(0x10);
    /// `LF_MODIFY_SCALE`.
    pub const SCALE: Modify = Modify(0x20);
    /// `LF_MODIFY_ALL`, `~0`.
    pub const ALL: Modify = Modify(!0);

    /// The flags as lensfun's `int` holds them.
    pub fn from_bits(bits: u32) -> Modify {
        Modify(bits)
    }

    /// The bits.
    pub fn bits(self) -> u32 {
        self.0
    }

    /// Whether any flag of `other` is set, as lensfun's `flags & LF_MODIFY_…` tests it.
    pub fn intersects(self, other: Modify) -> bool {
        self.0 & other.0 != 0
    }
}

impl BitOr for Modify {
    type Output = Modify;

    fn bitor(self, other: Modify) -> Modify {
        Modify(self.0 | other.0)
    }
}

impl BitOrAssign for Modify {
    fn bitor_assign(&mut self, other: Modify) {
        self.0 |= other.0;
    }
}

/// One callback: its map and its priority, by which lensfun orders its list, lowest first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Callback<M> {
    /// The priority.
    pub priority: i32,
    /// The map and its data.
    pub map: M,
}

/// What `lfModifier::Initialize` is asked for, beside the lens: the photo's settings and
/// the corrections. Its pixel format is always `LF_PF_F32`, darktable's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// The focal length, in mm.
    pub focal: f32,
    /// The f-number.
    pub aperture: f32,
    /// The focus distance, in m.
    pub distance: f32,
    /// The scale; 1 adds no map, 0 asks for the automatic scale.
    pub scale: f32,
    /// The projection to convert to.
    pub target: LensType,
    /// The corrections asked for.
    pub flags: Modify,
    /// Distort mode: the lens's flaws added instead of removed.
    pub reverse: bool,
}

/// `lfModifier`: the constants for one image size, and the callbacks
/// [`Modifier::initialize`] adds.
#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    /// `Width`: the image's width less 1, at least 1, since lensfun measures it between
    /// the outer pixels' centres.
    pub width: i32,
    /// `Height`, the same.
    pub height: i32,
    /// `CenterX`: the lens's centre in the first coordinate system.
    pub center_x: f64,
    /// `CenterY`.
    pub center_y: f64,
    /// `NormScale`: one pixel in the first coordinate system.
    pub norm_scale: f64,
    /// `NormUnScale`: one unit of the first coordinate system in pixels.
    pub norm_unscale: f64,
    /// `NormalizedInMillimeters`: one unit of the first coordinate system in mm on the
    /// image's sensor.
    pub normalized_in_millimeters: f64,
    /// `AspectRatioCorrection`: `√(aspect² + 1)` of the calibration's frame.
    pub aspect_ratio_correction: f64,
    /// `MaxX`: half the width in the first coordinate system, for the automatic scale.
    pub max_x: f64,
    /// `MaxY`.
    pub max_y: f64,
    coord: Vec<Callback<CoordMap>>,
    subpixel: Vec<Callback<SubpixelMap>>,
    colour: Vec<Callback<ColourMap>>,
}

/// `_lf_coordcb_compare`: by priority.
fn by_priority<M>(a: &Callback<M>, b: &Callback<M>) -> i32 {
    match a.priority.cmp(&b.priority) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// `get_hugin_focal_correction(lens, focal)`: the factor Hugin's models put into the focal
/// length, `1 − k₁` for poly3, `1 − a − b − c` for ptlens and 1 otherwise, at the
/// distortion interpolated at `focal`.
pub fn hugin_focal_correction(lens: &Lens, focal: f32) -> f32 {
    match lens.interpolate_distortion(focal) {
        Some(CalibDistortion {
            model: DistortionModel::Poly3,
            terms,
            ..
        }) => 1.0 - terms[0],
        Some(CalibDistortion {
            model: DistortionModel::PtLens,
            terms,
            ..
        }) => 1.0 - terms[0] - terms[1] - terms[2],
        Some(_) | None => 1.0,
    }
}

impl Modifier {
    /// `lfModifier::lfModifier(lens, crop, width, height)`: the constants for an image of
    /// `width × height` pixels from a camera of crop factor `crop`, with no callback yet.
    /// Most are computed in f32 and widened, as lensfun computes them.
    pub fn new(lens: &Lens, crop: f32, width: i32, height: i32) -> Modifier {
        let width = if width >= 2 { width - 1 } else { 1 };
        let height = if height >= 2 { height - 1 } else { 1 };
        let size = width.min(height) as f32;
        let image_aspect_ratio = if width < height {
            height as f32 / width as f32
        } else {
            width as f32 / height as f32
        };

        let calibration_cropfactor = f64::from(lens.crop_factor);
        let aspect_ratio_correction =
            f64::from((lens.aspect_ratio * lens.aspect_ratio + 1.0).sqrt());
        let coordinate_correction = f64::from(
            (1.0 / f64::from((image_aspect_ratio * image_aspect_ratio + 1.0).sqrt())
                * calibration_cropfactor
                / f64::from(crop)
                * aspect_ratio_correction) as f32,
        );
        let normalized_in_millimeters = (36.0_f64 * 36.0 + 24.0 * 24.0).sqrt()
            / 2.0
            / aspect_ratio_correction
            / calibration_cropfactor;
        let size64 = f64::from(size);
        let norm_scale = 2.0 / size64 * coordinate_correction;
        let norm_unscale = size64 * 0.5 / coordinate_correction;
        let center_x =
            (f64::from(width as f32 / size) + f64::from(lens.center_x)) * coordinate_correction;
        let center_y =
            (f64::from(height as f32 / size) + f64::from(lens.center_y)) * coordinate_correction;

        Modifier {
            width,
            height,
            center_x,
            center_y,
            norm_scale,
            norm_unscale,
            normalized_in_millimeters,
            aspect_ratio_correction,
            max_x: f64::from(width) / 2.0 * norm_scale,
            max_y: f64::from(height) / 2.0 * norm_scale,
            coord: Vec::new(),
            subpixel: Vec::new(),
            colour: Vec::new(),
        }
    }

    /// The coordinate maps, in the order lensfun applies them.
    pub fn coord_maps(&self) -> &[Callback<CoordMap>] {
        &self.coord
    }

    /// The subpixel maps, TCA, in order.
    pub fn subpixel_maps(&self) -> &[Callback<SubpixelMap>] {
        &self.subpixel
    }

    /// The colour maps, vignetting, in order.
    pub fn colour_maps(&self) -> &[Callback<ColourMap>] {
        &self.colour
    }

    /// `lfModifier::Initialize(lens, LF_PF_F32, focal, aperture, distance, scale, targeom,
    /// flags, reverse)`: the callbacks for each correction asked for whose calibration
    /// interpolates, in lensfun's order: TCA, vignetting, distortion, the projection where
    /// the lens's type is not the target, and the scale where it is not 1. Returns the
    /// corrections it added.
    pub fn initialize(&mut self, lens: &Lens, settings: &Settings) -> Modify {
        let Settings {
            focal,
            aperture,
            distance,
            scale,
            target,
            flags,
            reverse,
        } = *settings;
        let mut done = Modify::NONE;

        if flags.intersects(Modify::TCA)
            && let Some(tca) = lens.interpolate_tca(focal)
            && self.add_subpixel_callback_tca(&tca, reverse)
        {
            done |= Modify::TCA;
        }

        if flags.intersects(Modify::VIGNETTING)
            && let Some(vignetting) = lens.interpolate_vignetting(focal, aperture, distance)
            && self.add_color_callback_vignetting(&vignetting, reverse)
        {
            done |= Modify::VIGNETTING;
        }

        if flags.intersects(Modify::DISTORTION)
            && let Some(distortion) = lens.interpolate_distortion(focal)
            && self.add_coord_callback_distortion(&distortion, reverse)
        {
            done |= Modify::DISTORTION;
        }

        if flags.intersects(Modify::GEOMETRY) && lens.lens_type != target {
            let real_focal_length =
                self.real_focal_length(lens, focal) / hugin_focal_correction(lens, focal);
            let added = if reverse {
                self.add_coord_callback_geometry(target, lens.lens_type, real_focal_length)
            } else {
                self.add_coord_callback_geometry(lens.lens_type, target, real_focal_length)
            };
            if added {
                done |= Modify::GEOMETRY;
            }
        }

        if flags.intersects(Modify::SCALE)
            && scale != 1.0
            && self.add_coord_callback_scale(scale, reverse)
        {
            done |= Modify::SCALE;
        }

        done
    }

    /// `lfModifier::GetRealFocalLength(lens, focal)`: the real focal length interpolated
    /// where the lens has one; otherwise the one its field of view gives for its
    /// projection, or `focal`, times [`hugin_focal_correction`].
    pub fn real_focal_length(&self, lens: &Lens, focal: f32) -> f32 {
        if let Some(real_focal) = lens.interpolate_real_focal(focal) {
            return real_focal.real_focal;
        }
        let mut result = focal;
        if let Some(fov_raw) = lens.interpolate_fov(focal) {
            let fov = f64::from((f64::from(fov_raw.field_of_view) * PI / 180.0) as f32);
            let half_width_in_millimeters =
                f64::from((self.normalized_in_millimeters * f64::from(lens.aspect_ratio)) as f32);
            // See also SrcPanoImage::calcFocalLength in Hugin.
            let real = match lens.lens_type {
                LensType::Unknown => None,
                LensType::Rectilinear => Some(half_width_in_millimeters / (fov / 2.0).tan()),
                LensType::Fisheye | LensType::Panoramic | LensType::Equirectangular => {
                    Some(half_width_in_millimeters / (fov / 2.0))
                }
                LensType::FisheyeOrthographic => {
                    Some(half_width_in_millimeters / (fov / 2.0).sin())
                }
                LensType::FisheyeStereographic => {
                    Some(half_width_in_millimeters / (2.0 * (fov / 4.0).tan()))
                }
                LensType::FisheyeEquisolid => {
                    Some(half_width_in_millimeters / (2.0 * (fov / 4.0).sin()))
                }
                LensType::FisheyeThoby => {
                    Some(half_width_in_millimeters / (1.47 * (0.713 * fov / 2.0).sin()))
                }
            };
            if let Some(real) = real {
                result = real as f32;
            }
        }
        result * hugin_focal_correction(lens, focal)
    }

    /// `AddSubpixelCallbackTCA(model, reverse)`, at priority 500. A linear inverse with a
    /// term of 0 is refused, and so is a model of none.
    fn add_subpixel_callback_tca(&mut self, model: &CalibTca, reverse: bool) -> bool {
        let map = match (model.model, reverse) {
            (TcaModel::None, _) => return false,
            (TcaModel::Linear, true) => {
                if model.terms[0] == 0.0 || model.terms[1] == 0.0 {
                    return false;
                }
                SubpixelMap::UnTcaLinear {
                    kr: (1.0 / f64::from(model.terms[0])) as f32,
                    kb: (1.0 / f64::from(model.terms[1])) as f32,
                }
            }
            (TcaModel::Poly3, true) => SubpixelMap::UnTcaPoly3 { terms: model.terms },
            (TcaModel::Linear, false) => SubpixelMap::TcaLinear {
                kr: model.terms[0],
                kb: model.terms[1],
            },
            (TcaModel::Poly3, false) => SubpixelMap::TcaPoly3 { terms: model.terms },
        };
        insert_sorted(
            &mut self.subpixel,
            Callback { priority: 500, map },
            by_priority,
        );
        true
    }

    /// `AddColorCallbackVignetting(model, LF_PF_F32, reverse)`: vignetting at priority 250
    /// in distort mode, devignetting at 750 in correct mode; a model other than pa is
    /// refused.
    fn add_color_callback_vignetting(&mut self, model: &CalibVignetting, reverse: bool) -> bool {
        if model.model != VignettingModel::Pa {
            return false;
        }
        let map = ColourMap {
            terms: model.terms,
            step: (self.norm_scale / self.aspect_ratio_correction) as f32,
            to_diagonal: (1.0 / self.aspect_ratio_correction) as f32,
            reverse,
        };
        let priority = if reverse { 250 } else { 750 };
        insert_sorted(&mut self.colour, Callback { priority, map }, by_priority);
        true
    }

    /// `AddCoordCallbackDistortion(model, reverse)`: the model's map at 750, or its inverse
    /// at 250 in distort mode. poly3's inverse is refused where `k1` is 0, and so is a
    /// model of none.
    fn add_coord_callback_distortion(&mut self, model: &CalibDistortion, reverse: bool) -> bool {
        let [t0, t1, t2] = model.terms;
        let map = match (model.model, reverse) {
            (DistortionModel::None, _) => return false,
            (DistortionModel::Poly3, true) => {
                if t0 == 0.0 {
                    return false;
                }
                CoordMap::UnDistPoly3 {
                    inv_k1: (1.0 / f64::from(t0)) as f32,
                }
            }
            (DistortionModel::Poly5, true) => CoordMap::UnDistPoly5 { k1: t0, k2: t1 },
            (DistortionModel::PtLens, true) => CoordMap::UnDistPtLens {
                a: t0,
                b: t1,
                c: t2,
            },
            (DistortionModel::Poly3, false) => CoordMap::DistPoly3 { k1: t0 },
            (DistortionModel::Poly5, false) => CoordMap::DistPoly5 { k1: t0, k2: t1 },
            (DistortionModel::PtLens, false) => CoordMap::DistPtLens {
                a: t0,
                b: t1,
                c: t2,
            },
        };
        let priority = if reverse { 250 } else { 750 };
        self.add_coord_callback(priority, map);
        true
    }

    fn add_coord_callback(&mut self, priority: i32, map: CoordMap) {
        insert_sorted(&mut self.coord, Callback { priority, map }, by_priority);
    }

    /// `AddCoordCallbackScale(scale, reverse)`: × `1 / scale` at priority 100, or × `scale`
    /// at 900 in distort mode. A scale of 0 is the automatic scale, of the callbacks added
    /// so far, and refused where that is 0.
    fn add_coord_callback_scale(&mut self, scale: f32, reverse: bool) -> bool {
        let mut scale = scale;
        if scale == 0.0 {
            scale = self.auto_scale(reverse);
            if scale == 0.0 {
                return false;
            }
        }
        let factor = if reverse {
            scale
        } else {
            (1.0 / f64::from(scale)) as f32
        };
        self.add_coord_callback(if reverse { 900 } else { 100 }, CoordMap::Scale { factor });
        true
    }

    /// `AddCoordCallbackGeometry(from, to, focal)`: the projection maps from `to`'s points
    /// to `from`'s, at priority 500. Rectilinear, fisheye, panoramic and equirectangular
    /// have direct maps among themselves; any other pair goes through equirectangular, `to`
    /// to equirectangular first, then equirectangular to `from`, so two callbacks of one
    /// priority, in that order. Nothing where the two are equal or either is unknown.
    fn add_coord_callback_geometry(&mut self, from: LensType, to: LensType, focal: f32) -> bool {
        let dist = (f64::from(focal) / self.normalized_in_millimeters) as f32;
        let inv_dist = (1.0 / f64::from(dist)) as f32;
        if from == to || from == LensType::Unknown || to == LensType::Unknown {
            return false;
        }
        let mut add = |projection| {
            self.add_coord_callback(
                500,
                CoordMap::Geometry {
                    projection,
                    dist,
                    inv_dist,
                },
            );
        };

        use LensType::{Equirectangular, Fisheye, Panoramic, Rectilinear};
        let direct = match (from, to) {
            (Rectilinear, Fisheye) => Some(Projection::FishEyeRect),
            (Rectilinear, Panoramic) => Some(Projection::PanoramicRect),
            (Rectilinear, Equirectangular) => Some(Projection::ERectRect),
            (Fisheye, Rectilinear) => Some(Projection::RectFishEye),
            (Fisheye, Panoramic) => Some(Projection::PanoramicFishEye),
            (Fisheye, Equirectangular) => Some(Projection::ERectFishEye),
            (Panoramic, Rectilinear) => Some(Projection::RectPanoramic),
            (Panoramic, Fisheye) => Some(Projection::FishEyePanoramic),
            (Panoramic, Equirectangular) => Some(Projection::ERectPanoramic),
            (Equirectangular, Rectilinear) => Some(Projection::RectERect),
            (Equirectangular, Fisheye) => Some(Projection::FishEyeERect),
            (Equirectangular, Panoramic) => Some(Projection::PanoramicERect),
            _ => None,
        };
        if let Some(projection) = direct {
            add(projection);
            return true;
        }

        if let Some(projection) = to_erect(to) {
            add(projection);
        }
        if let Some(projection) = from_erect(from) {
            add(projection);
        }
        true
    }

    /// `ApplySubpixelGeometryDistortion(x, y, 1, 1, res)` for one pixel: its position in
    /// the first coordinate system, every coordinate map on all three channels' positions
    /// in order, then TCA, then back to pixels. `None` where no map is set, as lensfun
    /// returns false.
    pub fn apply_subpixel_geometry_distortion(&self, x: f32, y: f32) -> Option<[[f32; 2]; 3]> {
        if self.subpixel.is_empty() && self.coord.is_empty() {
            return None;
        }
        let mut rgb = [self.normalized(x, y); 3];
        for callback in &self.coord {
            for point in &mut rgb {
                *point = callback.map.apply(*point);
            }
        }
        for callback in &self.subpixel {
            rgb = callback.map.apply(rgb);
        }
        Some(rgb.map(|[u, v]| {
            [
                ((f64::from(u) + self.center_x) * self.norm_unscale) as f32,
                ((f64::from(v) + self.center_y) * self.norm_unscale) as f32,
            ]
        }))
    }

    /// `ApplyColorModification(pixel, x, y, 1, 1, LF_CR_3(RED, GREEN, BLUE), stride)` for
    /// one f32 pixel: each colour map's multiplier at the pixel, each channel multiplied in
    /// f64 and clamped below at 0 (`clampd`), in order. `None` where no map is set.
    ///
    /// darktable 5.8.0 asks for pixels of 0.5 and doubles the result, which gives the
    /// multiplier itself.
    pub fn apply_color_modification(&self, x: f32, y: f32, rgb: [f32; 3]) -> Option<[f32; 3]> {
        if self.colour.is_empty() {
            return None;
        }
        let point = self.normalized(x, y);
        let mut rgb = rgb;
        for callback in &self.colour {
            let c = f64::from(callback.map.multiplier(point));
            for value in &mut rgb {
                let product = f64::from(*value) * c;
                *value = if product < 0.0 { 0.0 } else { product as f32 };
            }
        }
        Some(rgb)
    }

    /// A pixel in the first coordinate system, `X · NormScale − CenterX` in f64 rounded to
    /// f32.
    fn normalized(&self, x: f32, y: f32) -> [f32; 2] {
        [
            (f64::from(x) * self.norm_scale - self.center_x) as f32,
            (f64::from(y) * self.norm_scale - self.center_y) as f32,
        ]
    }

    /// The coordinate maps on one point, in order.
    fn coord_point(&self, point: [f32; 2]) -> [f32; 2] {
        self.coord
            .iter()
            .fold(point, |point, callback| callback.map.apply(point))
    }

    /// `AutoscaleResidualDistance(coord)`: how far a point lies outside the image's edges,
    /// in the first coordinate system, negative inside.
    fn autoscale_residual_distance(&self, coord: [f32; 2]) -> f64 {
        let (x, y) = (f64::from(coord[0]), f64::from(coord[1]));
        let mut result = x - self.max_x;
        for intermediate in [-self.max_x - x, y - self.max_y, -self.max_y - y] {
            if intermediate > result {
                result = intermediate;
            }
        }
        result
    }

    /// `GetTransformedDistance(point)`: the radius in the direction `angle` whose image
    /// through the coordinate maps lies on the image's edge, by Newton's method from
    /// `dist`, with a numerical derivative of step 0.0001, doubled while the residual
    /// barely moves; −1 where it does not converge in 50 steps.
    fn transformed_distance(&self, angle: f32, dist: f32) -> f32 {
        let sa = f64::from(angle.sin());
        let ca = f64::from(angle.cos());
        let at = |ru: f32| [(ca * f64::from(ru)) as f32, (sa * f64::from(ru)) as f32];
        let mut ru = dist;
        let mut dx = 0.0001_f32;
        let mut countdown = 50;
        loop {
            let rd = self.autoscale_residual_distance(self.coord_point(at(ru)));
            if rd > -NEWTON_EPS * 100.0 && rd < NEWTON_EPS * 100.0 {
                return ru;
            }
            if countdown == 0 {
                // For some ultrawide fisheyes the corners lie at infinity.
                return -1.0;
            }
            let rd1 = self.autoscale_residual_distance(self.coord_point(at(ru + dx)));
            if (rd1 - rd).abs() < 0.00001 {
                // Too small a step for f32's precision.
                dx *= 2.0;
            } else {
                let prime = (rd1 - rd) / f64::from(dx);
                ru = (f64::from(ru) - rd / prime) as f32;
            }
            countdown -= 1;
        }
    }

    /// `lfModifier::GetAutoScale(reverse)`: the smallest scale that leaves no point of the
    /// output outside the input, from the image's four corners and four edge midpoints;
    /// at least 0.01, with 0.1 % to spare, 0.1 % more where TCA is set, and inverted in
    /// distort mode. Without a coordinate map, 1.001 where TCA is set, else 1. The
    /// directions that do not converge give −1, whose negative ratio never wins.
    pub fn auto_scale(&self, reverse: bool) -> f32 {
        let subpixel_scale: f32 = if self.subpixel.is_empty() { 1.0 } else { 1.001 };
        if self.coord.is_empty() {
            return subpixel_scale;
        }

        // 3 2 1
        // 4   0
        // 5 6 7
        let corner = (self.height as f32).atan2(self.width as f32);
        let corner64 = f64::from(corner);
        let angles = [
            0.0,
            corner,
            (PI / 2.0) as f32,
            (PI - corner64) as f32,
            PI as f32,
            (PI + corner64) as f32,
            (PI * 3.0 / 2.0) as f32,
            (2.0 * PI - corner64) as f32,
        ];
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let diagonal = (f64::from(((w * w + h * h) as f32).sqrt()) * 0.5 * self.norm_scale) as f32;
        let half_width = (f64::from(self.width) * 0.5 * self.norm_scale) as f32;
        let half_height = (f64::from(self.height) * 0.5 * self.norm_scale) as f32;
        let dists = [
            half_width,
            diagonal,
            half_height,
            diagonal,
            half_width,
            diagonal,
            half_height,
            diagonal,
        ];

        let mut scale = 0.01_f32;
        for (angle, dist) in angles.into_iter().zip(dists) {
            let point_scale = dist / self.transformed_distance(angle, dist);
            if point_scale > scale {
                scale = point_scale;
            }
        }
        // 1 permille is lensfun's limit of accuracy, so no black border is left.
        scale = (f64::from(scale) * 1.001) as f32;
        scale *= subpixel_scale;

        if reverse {
            (1.0 / f64::from(scale)) as f32
        } else {
            scale
        }
    }
}

/// The map from `to`'s points to equirectangular ones, the first of a conversion through
/// equirectangular.
fn to_erect(to: LensType) -> Option<Projection> {
    match to {
        LensType::Rectilinear => Some(Projection::RectERect),
        LensType::Fisheye => Some(Projection::FishEyeERect),
        LensType::Panoramic => Some(Projection::PanoramicERect),
        LensType::FisheyeOrthographic => Some(Projection::OrthographicERect),
        LensType::FisheyeStereographic => Some(Projection::StereographicERect),
        LensType::FisheyeEquisolid => Some(Projection::EquisolidERect),
        LensType::FisheyeThoby => Some(Projection::ThobyERect),
        LensType::Equirectangular | LensType::Unknown => None,
    }
}

/// The map from equirectangular points to `from`'s, the second of a conversion through
/// equirectangular.
fn from_erect(from: LensType) -> Option<Projection> {
    match from {
        LensType::Rectilinear => Some(Projection::ERectRect),
        LensType::Fisheye => Some(Projection::ERectFishEye),
        LensType::Panoramic => Some(Projection::ERectPanoramic),
        LensType::FisheyeOrthographic => Some(Projection::ERectOrthographic),
        LensType::FisheyeStereographic => Some(Projection::ERectStereographic),
        LensType::FisheyeEquisolid => Some(Projection::ERectEquisolid),
        LensType::FisheyeThoby => Some(Projection::ERectThoby),
        LensType::Equirectangular | LensType::Unknown => None,
    }
}

#[cfg(test)]
mod tests;
