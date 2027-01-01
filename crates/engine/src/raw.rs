// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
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

//! A decoded raw for the pipeline: its metadata as the operations' image context, and
//! its mosaic as the pipeline's input.

use apertrust_color::{DngCalibration, Mat3, dng_light_source, dng_xyz_to_camera};
use apertrust_plugin::{
    AppliedWhiteBalance, Camera, CatSource, DngCorrection, ExifLens, FujifilmCorrection,
    ImageContext, LensCorrection, OlympusCorrection, PanasonicCorrection, Pattern, PipeKind,
    SonyCorrection, WarpInterpolator, WhiteBalancePreset,
};
use apertrust_raw::{CfaColor, DngColor, Illuminant, Pixels, RawImage};

use crate::compute::{ComputeError, GpuImage};
use crate::gpu::GpuContext;

/// What operations know about a raw (decision 21). rawprepare keeps rawler's active
/// area, every valid photosite, and the developed image is the manufacturer's declared
/// size inside it, rawler's default crop, or the active area for a raw that declares
/// none (decision 23).
pub fn image_context(raw: &RawImage) -> ImageContext {
    let crop = raw.active_area;
    let declared = raw.developed_size();
    let embedded = raw.dng_color.as_ref().and_then(dng_matrix);
    let cfa = raw.cfa.as_ref().map(|cfa| Pattern {
        width: cfa.width,
        height: cfa.height,
        // Red, green and blue as 0, 1 and 2; other filters as 3, which no operation
        // supports yet.
        values: cfa
            .colors
            .iter()
            .map(|color| match color {
                CfaColor::Red => 0,
                CfaColor::Green => 1,
                CfaColor::Blue => 2,
                _ => 3,
            })
            .collect(),
    });
    ImageContext {
        width: declared.width,
        height: declared.height,
        scale: 1.0,
        region: [0, 0, declared.width, declared.height],
        pipe: PipeKind::Export,
        camera: Some(Camera {
            make: raw.camera.make.clone(),
            model: raw.camera.model.clone(),
            alias: raw.camera.alias.clone(),
            width: raw.width,
            height: raw.height,
            cfa,
            black: Pattern {
                width: raw.black_level.width,
                height: raw.black_level.height,
                values: raw.black_level.values.clone(),
            },
            white: raw
                .white_levels
                .first()
                .copied()
                .unwrap_or(u32::from(u16::MAX)) as f32,
            white_balance: raw.white_balance.clone(),
            xyz_to_camera: embedded.or_else(|| standard_matrix(raw)),
            embedded_matrix: embedded.is_some(),
            crop: [crop.x, crop.y, crop.width, crop.height],
            declared: [declared.x, declared.y, declared.width, declared.height],
            exposure_bias: raw.exposure_bias.unwrap_or(0.0),
            iso: raw.iso.unwrap_or(0.0),
            linear_response_limit: raw.linear_response_limit.unwrap_or(1.0),
            user_crop: raw.user_crop,
            lens_correction: raw.lens_correction.as_ref().map(lens_correction),
            highlight_preservation: raw.highlight_preservation,
            baseline_exposure: raw.baseline_exposure,
            orientation: flip_bits(raw.orientation),
            focal_length: raw.focal_length,
            crop_factor: raw.crop_factor,
            exif_lens: exif_lens(&raw.exif_lens),
            shading_compensation: raw.shading_compensation,
            white_balance_presets: raw
                .white_balance_presets
                .iter()
                .map(|preset| WhiteBalancePreset {
                    name: preset.name.clone(),
                    tuning: preset.tuning,
                    channels: preset.channels,
                })
                .collect(),
        }),
        // The planner's, from the plan's colorout (decision 26).
        output_profile: None,
        // The viewport planner's, for one operation's `prepare` (decision 15).
        full_resolution: None,
        raw_histogram: None,
        output_region: None,
        // The session's and the CLI's, from `processing.warp_interpolator` (decision 123);
        // the default until they set it.
        warp_interpolator: WarpInterpolator::default(),
        window: None,
        // The session's, in the viewport's plans alone (decision 124).
        photo_mode: None,
        view: None,
        // The session's, in the live frame's plans alone.
        marks_gamut: false,
        // The session's, in the viewport plan of a slow drag that freezes alone (decision
        // 176).
        drag_freeze: false,
        // The session's, in every plan the engine thread builds (decision 179).
        defer_setup: false,
        // A tool's alone, which the session sets for the tool that reads it.
        stage: None,
        // The planner's, from what the plan's temperature applies (decision 27).
        applied_white_balance: AppliedWhiteBalance::NEUTRAL,
        // The session's, for the tools alone (decision 27).
        cat_source: CatSource::None,
        // The detail's, in its rounds run area by area alone (decision 99).
        round_area: None,
    }
}

/// darktable's flip bits for an EXIF orientation, `dt_image_orientation_to_flip_bits`
/// (`src/common/image.h`): none where the raw records none or a value outside EXIF's.
fn flip_bits(orientation: apertrust_raw::Orientation) -> u8 {
    use apertrust_raw::Orientation;
    use apertrust_tools::processing::orientation::{FLIP_X, FLIP_Y, SWAP_XY};
    match orientation {
        Orientation::Normal | Orientation::Unknown => 0,
        Orientation::MirrorHorizontal => FLIP_X,
        Orientation::Rotate180 => FLIP_Y | FLIP_X,
        Orientation::MirrorVertical => FLIP_Y,
        Orientation::Transpose => SWAP_XY,
        // EXIF's 6, rotate 90° clockwise: darktable's ORIENTATION_ROTATE_CW_90_DEG.
        Orientation::Rotate90 => FLIP_Y | SWAP_XY,
        Orientation::Transverse => FLIP_Y | FLIP_X | SWAP_XY,
        // EXIF's 8: darktable's ORIENTATION_ROTATE_CCW_90_DEG.
        Orientation::Rotate270 => FLIP_X | SWAP_XY,
    }
}

/// What the EXIF says of the camera and the lens, value for value.
fn exif_lens(lens: &apertrust_raw::ExifLens) -> ExifLens {
    ExifLens {
        maker: lens.maker.clone(),
        model: lens.model.clone(),
        lens: lens.lens.clone(),
        aperture: lens.aperture,
        focus_distance: lens.focus_distance,
    }
}

/// The raw's lens corrections, value for value (decision 25).
fn lens_correction(correction: &apertrust_raw::LensCorrection) -> LensCorrection {
    use apertrust_raw::LensCorrection as Raw;
    match correction {
        Raw::Sony(c) => LensCorrection::Sony(SonyCorrection {
            nc: c.nc,
            distortion: c.distortion,
            ca_r: c.ca_r,
            ca_b: c.ca_b,
            vignetting: c.vignetting,
        }),
        Raw::Fujifilm(c) => LensCorrection::Fujifilm(FujifilmCorrection {
            nc: c.nc,
            cropf: c.cropf,
            knots: c.knots,
            distortion: c.distortion,
            ca_r: c.ca_r,
            ca_b: c.ca_b,
            vignetting: c.vignetting,
        }),
        Raw::Dng(c) => LensCorrection::Dng(DngCorrection {
            planes: c.planes,
            cwarp: c.cwarp,
            centre_warp: c.centre_warp,
            cvig: c.cvig,
            centre_vig: c.centre_vig,
            has_warp: c.has_warp,
            has_vignette: c.has_vignette,
        }),
        Raw::Olympus(c) => LensCorrection::Olympus(OlympusCorrection {
            has_dist: c.has_dist,
            dist: c.dist,
            has_ca: c.has_ca,
            ca: c.ca,
        }),
        Raw::Panasonic(c) => LensCorrection::Panasonic(PanasonicCorrection {
            a: c.a,
            b: c.b,
            c: c.c,
            scale: c.scale,
        }),
    }
}

/// The camera's XYZ to camera RGB matrix under D65, by rows, from the decoder's camera
/// table, as darktable falls back to its standard matrix where a raw has no embedded one:
/// rawler's D65 matrix, or its last.
fn standard_matrix(raw: &RawImage) -> Option<Mat3> {
    raw.color_matrices
        .iter()
        .find(|m| m.illuminant == Illuminant::D65)
        .or(raw.color_matrices.last())
        .filter(|m| m.xyz_to_camera.len() == 3)
        .map(|m| [m.xyz_to_camera[0], m.xyz_to_camera[1], m.xyz_to_camera[2]])
}

/// darktable's camera matrix for a DNG (`apertrust_color::dng_xyz_to_camera`): the
/// calibration nearest D65, its ColorMatrix times its CameraCalibration and the
/// AnalogBalance, adapted to D65; `None` when no calibration qualifies.
fn dng_matrix(dng: &DngColor) -> Option<Mat3> {
    // darktable reads matrices of nine values and a balance of three, nothing else.
    let mat3 = |values: &Option<Vec<f32>>| match values.as_deref() {
        Some(&[a, b, c, d, e, f, g, h, i]) => Some([[a, b, c], [d, e, f], [g, h, i]]),
        _ => None,
    };
    let calibrations: [DngCalibration; 3] = std::array::from_fn(|k| DngCalibration {
        illuminant: dng.calibration_illuminants[k].unwrap_or(0),
        color_matrix: mat3(&dng.color_matrices[k]),
        camera_calibration: mat3(&dng.camera_calibrations[k]),
    });
    let analog_balance = match dng.analog_balance.as_deref() {
        Some(&[r, g, b]) => Some([r, g, b]),
        _ => None,
    };
    let chosen = dng_xyz_to_camera(&calibrations, analog_balance)?;
    let n = chosen.calibration + 1;
    let mut applied = Vec::new();
    if calibrations[chosen.calibration]
        .camera_calibration
        .is_some()
    {
        applied.push(format!("CameraCalibration{n}"));
    }
    if analog_balance.is_some() {
        applied.push("AnalogBalance".to_owned());
    }
    let light = dng_light_source(chosen.illuminant);
    let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    tracing::debug!(
        target: "raw",
        "DNG matrix: ColorMatrix{n}, {} {} K{}{}",
        light.name,
        light.temperature,
        if light.to_d65 == identity {
            ""
        } else {
            ", adapted to D65"
        },
        if applied.is_empty() {
            String::new()
        } else {
            format!(", with: {}", applied.join(", "))
        },
    );
    Some(chosen.xyz_to_camera)
}

/// The raw's 16-bit mosaic, as the raw stage's input; `None` for a raw that is not a
/// one-value-per-photosite mosaic of integers.
pub fn upload(gpu: &GpuContext, raw: &RawImage) -> Option<Result<GpuImage, ComputeError>> {
    let Pixels::U16(values) = &raw.pixels else {
        return None;
    };
    (raw.components == 1 && raw.cfa.is_some())
        .then(|| GpuImage::upload_mosaic(gpu, raw.width, raw.height, values))
}

#[cfg(test)]
mod tests {
    use apertrust_color::mul;
    use apertrust_raw::{BlackLevel, Camera as RawCamera, ColorMatrix, Orientation, Rect};

    use super::*;

    // The Leica Q2's ColorMatrix1 and 2, for StandardLightA and D50, and a D65 matrix.
    const UNDER_A: Mat3 = [
        [1.2587, -0.5232, -0.1496],
        [-0.361, 1.0841, 0.0277],
        [-0.0911, 0.1674, 0.207],
    ];
    const UNDER_D50: Mat3 = [
        [0.8389, -0.3198, -0.1019],
        [-0.3834, 1.0222, 0.0661],
        [-0.1122, 0.19, 0.3415],
    ];
    const UNDER_D65: Mat3 = [
        [1.0626, -0.4466, -0.1116],
        [-0.4205, 1.2766, 0.1562],
        [-0.0739, 0.2132, 0.5474],
    ];
    const STANDARD_LIGHT_A: u16 = 17;
    const D65: u16 = 21;
    const D50: u16 = 23;

    pub(super) fn raw(
        color_matrices: &[(Illuminant, Mat3)],
        dng_color: Option<DngColor>,
    ) -> RawImage {
        RawImage {
            format: "DNG",
            camera: RawCamera {
                make: "Test".into(),
                model: "Camera".into(),
                alias: "Camera".into(),
            },
            width: 2,
            height: 2,
            components: 1,
            pixels: Pixels::U16(vec![0; 4]),
            active_area: Rect {
                x: 0,
                y: 0,
                width: 2,
                height: 2,
            },
            default_crop: None,
            masked_areas: Vec::new(),
            cfa: None,
            black_level: BlackLevel {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white_levels: vec![u32::from(u16::MAX)],
            white_balance: None,
            color_matrices: color_matrices
                .iter()
                .map(|&(illuminant, m)| ColorMatrix {
                    illuminant,
                    xyz_to_camera: m.to_vec(),
                })
                .collect(),
            dng_color,
            linear_response_limit: None,
            user_crop: None,
            orientation: Orientation::Normal,
            exposure_bias: None,
            iso: None,
            lens_correction: None,
            highlight_preservation: 0.0,
            baseline_exposure: 0.0,
            focal_length: 0.0,
            crop_factor: 0.0,
            exif_lens: Default::default(),
            shading_compensation: false,
            white_balance_presets: &[],
        }
    }

    fn xyz_to_camera(raw: &RawImage) -> Option<Mat3> {
        image_context(raw)
            .camera
            .and_then(|camera| camera.xyz_to_camera)
    }

    /// Whether the image context says its matrix is the DNG's own, darktable's embedded
    /// matrix.
    fn embedded(raw: &RawImage) -> bool {
        image_context(raw).camera.unwrap().embedded_matrix
    }

    fn values(m: Mat3) -> Option<Vec<f32>> {
        Some(m.as_flattened().to_vec())
    }

    /// darktable's `dt_image_orientation_to_flip_bits`, by the EXIF value of each.
    #[test]
    fn each_exif_orientation_has_darktable_s_flip_bits() {
        let darktable = [
            (Orientation::Normal, 0),
            (Orientation::MirrorHorizontal, 2),
            (Orientation::Rotate180, 3),
            (Orientation::MirrorVertical, 1),
            (Orientation::Transpose, 4),
            (Orientation::Rotate90, 5),
            (Orientation::Transverse, 7),
            (Orientation::Rotate270, 6),
            (Orientation::Unknown, 0),
        ];
        for (orientation, bits) in darktable {
            let mut raw = raw(&[], None);
            raw.orientation = orientation;
            let camera = image_context(&raw).camera.unwrap();
            assert_eq!(camera.orientation, bits, "{orientation:?}");
        }
    }

    #[test]
    fn the_lens_corrections_are_copied_value_for_value() {
        use apertrust_raw::{
            DngCorrection, FujifilmCorrection, LensCorrection, OlympusCorrection,
            PanasonicCorrection, SonyCorrection,
        };
        fn floats<const N: usize>(from: f32) -> [f32; N] {
            std::array::from_fn(|i| from + i as f32)
        }
        fn shorts<const N: usize>(from: i16) -> [i16; N] {
            std::array::from_fn(|i| from + i as i16)
        }
        // Every value its own. Both crates' types have the same names and fields, so the
        // copy prints as the raw's only when every value reached its own field.
        let corrections = [
            None,
            Some(LensCorrection::Sony(SonyCorrection {
                nc: 16,
                distortion: shorts(1),
                ca_r: shorts(20),
                ca_b: shorts(40),
                vignetting: shorts(60),
            })),
            Some(LensCorrection::Fujifilm(FujifilmCorrection {
                nc: 9,
                cropf: 1.25,
                knots: floats(1.0),
                distortion: floats(20.0),
                ca_r: floats(40.0),
                ca_b: floats(60.0),
                vignetting: floats(80.0),
            })),
            Some(LensCorrection::Dng(DngCorrection {
                planes: 3,
                cwarp: [floats(1.0), floats(10.0), floats(20.0)],
                centre_warp: [0.25, 0.75],
                cvig: floats(30.0),
                centre_vig: [0.5, 0.125],
                has_warp: true,
                has_vignette: false,
            })),
            Some(LensCorrection::Olympus(OlympusCorrection {
                has_dist: false,
                dist: floats(1.0),
                has_ca: true,
                ca: floats(10.0),
            })),
            Some(LensCorrection::Panasonic(PanasonicCorrection {
                a: 1.0,
                b: 2.0,
                c: 3.0,
                scale: 4.0,
            })),
        ];
        for correction in corrections {
            let mut raw = raw(&[], None);
            raw.lens_correction = correction.clone();
            let copied = image_context(&raw).camera.unwrap().lens_correction;
            assert_eq!(format!("{copied:?}"), format!("{correction:?}"));
        }
    }

    /// The camera's white balance presets reach the image context entry for entry, in
    /// their order; none where the decode found none.
    #[test]
    fn the_white_balance_presets_are_copied_in_order() {
        let entry = |name: &str, tuning, first| apertrust_raw::WhiteBalancePreset {
            name: name.to_owned(),
            tuning,
            channels: [first, 1.0, first + 0.5, 0.0],
        };
        let mut raw = raw(&[], None);
        let presets = |raw: &RawImage| image_context(raw).camera.unwrap().white_balance_presets;
        assert!(presets(&raw).is_empty());
        raw.white_balance_presets = Box::leak(Box::new([
            entry("daylight", -9, 1.5),
            entry("daylight", 0, 2.0),
            entry("cloudy", 0, 2.25),
        ]));
        let copied = presets(&raw);
        assert_eq!(
            format!("{copied:?}"),
            format!("{:?}", raw.white_balance_presets)
        );
    }

    #[test]
    fn a_raw_that_is_not_a_dng_keeps_rawler_s_matrix() {
        let both = raw(
            &[(Illuminant::A, UNDER_A), (Illuminant::D65, UNDER_D65)],
            None,
        );
        assert_eq!(xyz_to_camera(&both), Some(UNDER_D65));
        let without_d65 = raw(
            &[(Illuminant::A, UNDER_A), (Illuminant::D50, UNDER_D50)],
            None,
        );
        assert_eq!(xyz_to_camera(&without_d65), Some(UNDER_D50));
        assert_eq!(xyz_to_camera(&raw(&[], None)), None);
        assert!(!embedded(&both) && !embedded(&without_d65));
    }

    #[test]
    fn a_dng_gets_darktable_s_matrix() {
        // The Q2's calibrations: darktable adapts D50's matrix to D65, where rawler's
        // matrices alone would give it as it is.
        let q2 = DngColor {
            calibration_illuminants: [Some(STANDARD_LIGHT_A), Some(D50), None],
            color_matrices: [values(UNDER_A), values(UNDER_D50), None],
            ..Default::default()
        };
        let matrices = [(Illuminant::A, UNDER_A), (Illuminant::D50, UNDER_D50)];
        let dng = raw(&matrices, Some(q2));
        assert_eq!(
            xyz_to_camera(&dng),
            Some(mul(&dng_light_source(D50).to_d65, &UNDER_D50))
        );
        assert!(embedded(&dng));
    }

    #[test]
    fn a_dng_s_tags_count_only_with_darktable_s_sizes() {
        let calibration = [[1.034, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.9764]];
        let dng = |analog_balance: Vec<f32>| DngColor {
            calibration_illuminants: [Some(STANDARD_LIGHT_A), Some(D65), None],
            color_matrices: [values(UNDER_A), values(UNDER_D65), None],
            camera_calibrations: [None, values(calibration), None],
            analog_balance: Some(analog_balance),
        };
        let matrices = [(Illuminant::A, UNDER_A), (Illuminant::D65, UNDER_D65)];
        let calibrated = mul(&calibration, &UNDER_D65);
        assert_eq!(
            xyz_to_camera(&raw(&matrices, Some(dng(vec![1.0, 1.0, 1.0])))),
            Some(calibrated)
        );
        // A balance of four values is not read.
        assert_eq!(
            xyz_to_camera(&raw(&matrices, Some(dng(vec![2.0, 1.0, 1.0, 1.0])))),
            Some(calibrated)
        );
        let balanced = mul(
            &[[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            &calibrated,
        );
        assert_eq!(
            xyz_to_camera(&raw(&matrices, Some(dng(vec![2.0, 1.0, 1.0])))),
            Some(balanced)
        );
    }

    #[test]
    fn a_dng_without_a_qualifying_calibration_falls_back_to_rawler_s() {
        // A monochrome DNG has no calibration at all.
        assert_eq!(xyz_to_camera(&raw(&[], Some(DngColor::default()))), None);
        assert!(!embedded(&raw(&[], Some(DngColor::default()))));
        // A twelve-value ColorMatrix, a four-colour camera's, is not read.
        let four_colours = DngColor {
            calibration_illuminants: [Some(D65), None, None],
            color_matrices: [Some(vec![0.5; 12]), None, None],
            ..Default::default()
        };
        assert_eq!(xyz_to_camera(&raw(&[], Some(four_colours))), None);
        // Light source 5 is undefined, so darktable chooses nothing; rawler reads the
        // matrix as D65's.
        let undefined = DngColor {
            calibration_illuminants: [Some(5), None, None],
            color_matrices: [values(UNDER_D65), None, None],
            ..Default::default()
        };
        let matrices = [(Illuminant::D65, UNDER_D65)];
        let fallen_back = raw(&matrices, Some(undefined));
        assert_eq!(xyz_to_camera(&fallen_back), Some(UNDER_D65));
        // rawler's, darktable's standard matrix, not an embedded one.
        assert!(!embedded(&fallen_back));
    }
}

/// The lens's identity and the shading flag, which lensfun's method reads.
#[cfg(test)]
mod lens_identity_tests {
    use super::tests::raw;
    use super::*;

    #[test]
    fn the_lens_s_identity_and_the_shading_flag_are_copied_value_for_value() {
        let mut raw = raw(&[], None);
        raw.exif_lens = apertrust_raw::ExifLens {
            maker: "Panasonic".to_owned(),
            model: "DC-S5M2".to_owned(),
            lens: "SAMYANG 35-150mm F2-2.8".to_owned(),
            aperture: 5.6,
            focus_distance: 3.32,
        };
        for shading in [true, false] {
            raw.shading_compensation = shading;
            let camera = image_context(&raw).camera.unwrap();
            assert_eq!(
                camera.exif_lens,
                ExifLens {
                    maker: "Panasonic".to_owned(),
                    model: "DC-S5M2".to_owned(),
                    lens: "SAMYANG 35-150mm F2-2.8".to_owned(),
                    aperture: 5.6,
                    focus_distance: 3.32,
                }
            );
            assert_eq!(camera.shading_compensation, shading);
        }
    }
}
