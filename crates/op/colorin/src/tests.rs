// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/colorin.c)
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

use apertrust_color::daylight_multipliers;
use apertrust_plugin::{AppliedWhiteBalance, Camera, Pattern};

use super::*;

/// XYZ to linear sRGB, D65: a camera whose matrix is sRGB's.
const XYZ_TO_SRGB: [[f32; 3]; 3] = [
    [3.240_454, -1.537_138_5, -0.498_531_4],
    [-0.969_266, 1.876_010_8, 0.041_556],
    [0.055_643_4, -0.204_025_9, 1.057_225_2],
];

/// A camera whose matrix is sRGB's, white balanced at its as-shot coefficients, with
/// the late correction left to colorin or not.
fn raw(late_correction: bool) -> (ImageContext, ImageDesc) {
    let applied_white_balance = AppliedWhiteBalance {
        coefficients: [2.0, 1.0, 1.5],
        d65: daylight_multipliers(&XYZ_TO_SRGB),
        late_correction,
        camera_reference: false,
        ran: true,
    };
    let image = ImageContext {
        applied_white_balance,
        camera: Some(Camera {
            make: String::new(),
            model: String::new(),
            alias: String::new(),
            width: 8,
            height: 8,
            cfa: Some(Pattern {
                width: 2,
                height: 2,
                values: vec![0, 1, 1, 2],
            }),
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 1.0,
            white_balance: Some(vec![2.0, 1.0, 1.5]),
            xyz_to_camera: Some(XYZ_TO_SRGB),
            embedded_matrix: false,
            crop: [0, 0, 8, 8],
            declared: [0, 0, 8, 8],
            exposure_bias: 0.0,
            iso: 0.0,
            linear_response_limit: 1.0,
            user_crop: None,
            lens_correction: None,
            highlight_preservation: 0.0,
            baseline_exposure: 0.0,
            focal_length: 0.0,
            crop_factor: 0.0,
            exif_lens: Default::default(),
            shading_compensation: false,
            white_balance_presets: [].into(),
            orientation: 0,
        }),
        ..ImageContext::full(8, 8)
    };
    let input = ImageDesc {
        maximum: [2.0, 1.0, 1.5],
        white_balance: [2.0, 1.0, 1.5],
        ..ImageDesc::rgba(8, 8)
    };
    (image, input)
}

fn kernel(prepared: &Prepared) -> ([[f32; 3]; 3], [f32; 3]) {
    let uniforms = uniforms(prepared);
    (uniforms.rows, uniforms.correction)
}

/// `ColorinParams` as the kernel reads it.
struct Uniforms {
    rows: [[f32; 3]; 3],
    clipped: [[f32; 3]; 3],
    correction: [f32; 3],
    clipping: bool,
    blue_mapping: bool,
}

fn uniforms(prepared: &Prepared) -> Uniforms {
    let bytes = &prepared.passes[0].params;
    assert_eq!(bytes.len(), 128);
    let word = |at: usize| <[u8; 4]>::try_from(&bytes[at..at + 4]).unwrap();
    let float = |at: usize| f32::from_le_bytes(word(at));
    let flag = |at: usize| match u32::from_le_bytes(word(at)) {
        0 => false,
        1 => true,
        other => panic!("{other}"),
    };
    let matrix = |at: usize| [0, 1, 2].map(|r| [0, 1, 2].map(|c| float(at + 16 * r + 4 * c)));
    Uniforms {
        rows: matrix(0),
        clipped: matrix(48),
        correction: [96, 100, 104].map(float),
        clipping: flag(112),
        blue_mapping: flag(116),
    }
}

fn prepared(image: &ImageContext, input: &ImageDesc, set: &[(&str, Value)]) -> Prepared {
    let mut values = ParamValues::new();
    for (name, value) in set {
        values.set(name, value.clone());
    }
    let params = SCHEMA
        .resolve_over(&Colorin.defaults(image), &values)
        .unwrap();
    Colorin.prepare(&params, image, input).unwrap()
}

fn product(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

/// Gamut clipping splits the matrix in two at the clipping profile's linear RGB:
/// camera RGB to it, then on to the working space, the two together the matrix
/// without clipping. sRGB and linear Rec709 clip alike, darktable's sRGB curve being
/// left out, and linear Rec2020, the working space, goes on by the identity.
#[test]
fn gamut_clipping_goes_through_the_clipping_profile_s_linear_rgb() {
    let (image, input) = raw(false);
    let off = uniforms(&prepared(&image, &input, &[]));
    assert!(!off.clipping && !off.blue_mapping);
    assert_eq!(off.clipped, [[0.0; 3]; 3]);
    let mut by_name = Vec::new();
    for (index, name) in GAMUT_CLIPPING.iter().enumerate().skip(1) {
        let on = uniforms(&prepared(
            &image,
            &input,
            &[("normalize", Value::Choice(index as u32))],
        ));
        assert!(on.clipping && !on.blue_mapping, "{name}");
        let whole = product(&on.clipped, &on.rows);
        for (row, expected) in whole.iter().zip(&off.rows) {
            for (value, expected) in row.iter().zip(expected) {
                assert!((value - expected).abs() < 1e-5, "{name}: {whole:?}");
            }
        }
        by_name.push((*name, on.rows, on.clipped));
    }
    let find = |name| by_name.iter().find(|(n, ..)| *n == name).unwrap();
    assert_eq!(find("srgb").1, find("lin_rec709").1);
    assert_eq!(find("srgb").2, find("lin_rec709").2);
    assert_ne!(find("srgb").1, find("adobe_rgb").1);
    for (r, row) in find("lin_rec2020").2.iter().enumerate() {
        for (c, &value) in row.iter().enumerate() {
            let identity = if r == c { 1.0 } else { 0.0 };
            assert!((value - identity).abs() < 1e-6, "{row:?}");
        }
    }
}

/// darktable's `_apply_blue_mapping`, at values worked by hand.
#[test]
fn blue_mapping_moves_blue_to_green_where_blue_dominates() {
    // z = 0.8, bright: t = 0.6, 0.066 moved.
    let [r, g, b] = blue_mapping([0.1, 0.1, 0.8]);
    assert_eq!(r, 0.1);
    assert!(
        (g - 0.166).abs() < 1e-6 && (b - 0.734).abs() < 1e-6,
        "{g} {b}"
    );
    // z = 0.6 with a sum of 0.25, half of 0.5: t = 0.2 · 0.5, 0.011 moved.
    let [_, g, b] = blue_mapping([0.05, 0.05, 0.15]);
    assert!(
        (g - 0.061).abs() < 1e-6 && (b - 0.139).abs() < 1e-6,
        "{g} {b}"
    );
    // The sum moves nothing.
    let mapped = blue_mapping([0.2, 0.3, 1.5]);
    assert!((mapped.iter().sum::<f32>() - 2.0).abs() < 1e-6);
    // Blue at half the sum or less, a sum of zero or below: unchanged.
    for rgb in [
        [0.25, 0.25, 0.5],
        [0.5, 0.3, 0.2],
        [0.0; 3],
        [-0.5, 0.1, 0.3],
        [0.1, -0.2, -0.3],
    ] {
        assert_eq!(blue_mapping(rgb), rgb);
    }
}

/// darktable runs blue mapping only on a raw that is not monochrome, and its path
/// leaves the late correction out of the pixels while moving the saturation level and
/// the white balance as if it were in.
#[test]
fn blue_mapping_runs_on_a_colour_raw_without_the_late_correction() {
    let set = [("blue_mapping", Value::Bool(true))];
    let (image, input) = raw(true);
    let without = prepared(&image, &input, &[]);
    let with = prepared(&image, &input, &set);
    let on = uniforms(&with);
    assert!(on.blue_mapping && !on.clipping);
    assert_eq!(on.correction, [1.0; 3]);
    assert_eq!(on.rows, uniforms(&without).rows);
    assert_eq!(with.output, without.output);
    assert_ne!(uniforms(&without).correction, [1.0; 3]);
    // With gamut clipping too.
    let both = uniforms(&prepared(
        &image,
        &input,
        &[set[0].clone(), ("normalize", Value::Choice(1))],
    ));
    assert!(both.blue_mapping && both.clipping);
    // Not on a raw without colour filters, nor on an image that is not a raw: the
    // late correction is the pixels' again.
    let mut monochrome = image.clone();
    monochrome.camera.as_mut().unwrap().cfa = None;
    let not_raw = ImageContext::full(8, 8);
    let set = [
        ("blue_mapping", Value::Bool(true)),
        ("type", Value::Choice(profile("lin_rec2020"))),
    ];
    for image in [&monochrome, &not_raw] {
        let off = uniforms(&prepared(image, &raw(false).1, &set));
        assert!(!off.blue_mapping);
    }
    let monochrome = uniforms(&prepared(&monochrome, &input, &set));
    assert_eq!(monochrome.correction, uniforms(&without).correction);
}

#[test]
fn white_stays_white() {
    let (image, input) = raw(false);
    let params = SCHEMA
        .resolve_over(&Colorin.defaults(&image), &ParamValues::new())
        .unwrap();
    let prepared = Colorin.prepare(&params, &image, &input).unwrap();
    let (rows, correction) = kernel(&prepared);
    assert_eq!(correction, [1.0; 3]);
    // Camera white, D65 for darktable's camera profile, lands near Rec2020's white:
    // the two D65s differ in the fifth decimal.
    for row in rows {
        let sum: f32 = row.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "{rows:?}");
    }
}

#[test]
fn linear_rec2020_in_is_the_identity() {
    let (image, input) = raw(false);
    let mut values = ParamValues::new();
    values.set("type", Value::Choice(profile("lin_rec2020")));
    let params = SCHEMA
        .resolve_over(&Colorin.defaults(&image), &values)
        .unwrap();
    let (rows, _) = kernel(&Colorin.prepare(&params, &image, &input).unwrap());
    for (r, row) in rows.iter().enumerate() {
        for (c, &value) in row.iter().enumerate() {
            let identity = if r == c { 1.0 } else { 0.0 };
            assert!((value - identity).abs() < 1e-6, "{rows:?}");
        }
    }
}

#[test]
fn the_late_correction_moves_to_the_cameras_d65_reference() {
    let (image, input) = raw(true);
    let params = SCHEMA
        .resolve_over(&Colorin.defaults(&image), &ParamValues::new())
        .unwrap();
    let prepared = Colorin.prepare(&params, &image, &input).unwrap();
    let (_, correction) = kernel(&prepared);
    let daylight = daylight_multipliers(&XYZ_TO_SRGB);
    let expected = [daylight[0] / 2.0, 1.0, daylight[2] / 1.5].map(|v| v as f32);
    assert_eq!(correction, expected);
    let output = prepared.output;
    assert_eq!(output.white_balance, daylight.map(|v| v as f32));
    assert_eq!(
        output.maximum,
        [0, 1, 2].map(|c| input.maximum[c] * correction[c])
    );
}

/// darktable's master (decision 27): the late correction is D65 over the coefficients
/// temperature applied, whatever they are, and only where temperature ran over the
/// image (`dt_dev_wb_late_correction`).
#[test]
fn the_late_correction_is_d65_over_the_applied_coefficients_where_temperature_ran() {
    let (mut image, input) = raw(true);
    image.applied_white_balance.coefficients = [2.5, 1.0, 1.25];
    let params = SCHEMA
        .resolve_over(&Colorin.defaults(&image), &ParamValues::new())
        .unwrap();
    let (_, correction) = kernel(&Colorin.prepare(&params, &image, &input).unwrap());
    let daylight = daylight_multipliers(&XYZ_TO_SRGB);
    let expected = [daylight[0] / 2.5, 1.0, daylight[2] / 1.25].map(|v| v as f32);
    assert_eq!(correction, expected);
    image.applied_white_balance.ran = false;
    let prepared = Colorin.prepare(&params, &image, &input).unwrap();
    assert_eq!(kernel(&prepared).1, [1.0; 3]);
    assert_eq!(prepared.output, input);
}

/// darktable's default is a DNG's embedded matrix where it has one, and the standard
/// matrix on other raws; both are the matrix the image context holds, so they render
/// alike.
#[test]
fn a_dng_with_its_own_matrix_defaults_to_the_embedded_matrix() {
    let (mut image, input) = raw(false);
    let default = |image: &ImageContext| PROFILES[Colorin.defaults(image).choice("type") as usize];
    assert_eq!(default(&image), "standard_matrix");
    let standard = Colorin
        .prepare(
            &SCHEMA
                .resolve_over(&Colorin.defaults(&image), &ParamValues::new())
                .unwrap(),
            &image,
            &input,
        )
        .unwrap();
    image.camera.as_mut().unwrap().embedded_matrix = true;
    assert_eq!(default(&image), "embedded_matrix");
    let embedded = Colorin
        .prepare(
            &SCHEMA
                .resolve_over(&Colorin.defaults(&image), &ParamValues::new())
                .unwrap(),
            &image,
            &input,
        )
        .unwrap();
    assert_eq!(embedded.passes[0].params, standard.passes[0].params);
    // A linear DNG, with no colour filters, keeps its embedded matrix, as darktable's
    // `reload_defaults` checks for one before the raw's matrix.
    image.camera.as_mut().unwrap().cfa = None;
    assert_eq!(default(&image), "embedded_matrix");
    assert_eq!(default(&ImageContext::full(8, 8)), "lin_rec2020");
}

#[test]
fn other_profiles_and_options_are_not_ported() {
    let (image, input) = raw(false);
    for (name, value) in [
        ("type", Value::Choice(profile("srgb"))),
        // darktable's own tables' matrices, never the camera's under their names.
        ("type", Value::Choice(profile("enhanced_matrix"))),
        ("type", Value::Choice(profile("vendor_matrix"))),
        ("type", Value::Choice(profile("alternate_matrix"))),
        ("type_work", Value::Choice(profile("prophoto_rgb"))),
    ] {
        let mut values = ParamValues::new();
        values.set(name, value);
        let params = SCHEMA
            .resolve_over(&Colorin.defaults(&image), &values)
            .unwrap();
        assert!(Colorin.prepare(&params, &image, &input).is_err(), "{name}");
    }
}

/// The pipe's input profile is the matrix `prepare` reads camera RGB through, for each
/// profile ported, the working space's RGB to XYZ D50 times the kernel's matrix, and
/// stays so with gamut clipping, as darktable hands its `cmatrix` on either way; the
/// linear profiles' are their primaries and darktable's D65 adapted to D50 by Bradford,
/// restated here. None for a profile not ported and for the camera's matrix on a raw
/// with none.
#[test]
fn the_pipe_s_input_profile_is_the_matrix_prepare_reads_through() {
    let (image, input) = raw(false);
    let working = to_f32(profile_rgb_to_xyz_d50(PROFILE_D65, REC2020_PRIMARIES));
    let restated = [
        ("standard_matrix", None),
        ("embedded_matrix", None),
        (
            "lin_rec709",
            Some([
                [0.436_036_9, 0.385_123_7, 0.143_039_5],
                [0.222_481_8, 0.716_912_8, 0.060_605_5],
                [0.013_922_3, 0.097_078_2, 0.713_899_5],
            ]),
        ),
        (
            "lin_rec2020",
            Some([
                [0.673_474_8, 0.165_675_5, 0.125_049_7],
                [0.279_040_6, 0.675_347_3, 0.045_612_1],
                [-0.001_932_7, 0.029_981_4, 0.796_851_3],
            ]),
        ),
    ];
    let close = |a: &[[f32; 3]; 3], b: &[[f32; 3]; 3], within: f32| {
        a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(a, b)| (a - b).abs() < within)
    };
    for (name, restated) in restated {
        let set = [("type", Value::Choice(profile(name)))];
        let (rows, _) = kernel(&prepared(&image, &input, &set));
        let through = product(&working, &rows);
        let mut values = ParamValues::new();
        values.set("type", Value::Choice(profile(name)));
        let params = SCHEMA
            .resolve_over(&Colorin.defaults(&image), &values)
            .unwrap();
        let reported = Colorin.input_profile(&params, &image).unwrap();
        assert!(close(&reported, &through, 1e-5), "{name}: {reported:?}");
        if let Some(restated) = restated {
            assert!(close(&reported, &restated, 1e-5), "{name}: {reported:?}");
        }
        values.set("normalize", Value::Choice(1));
        let params = SCHEMA
            .resolve_over(&Colorin.defaults(&image), &values)
            .unwrap();
        assert_eq!(Colorin.input_profile(&params, &image), Some(reported));
    }
    let reported = |image: &ImageContext, name| {
        let mut values = ParamValues::new();
        values.set("type", Value::Choice(profile(name)));
        let params = SCHEMA
            .resolve_over(&Colorin.defaults(image), &values)
            .unwrap();
        Colorin.input_profile(&params, image)
    };
    assert_eq!(reported(&image, "srgb"), None);
    let mut matrixless = image.clone();
    matrixless.camera.as_mut().unwrap().xyz_to_camera = None;
    assert_eq!(reported(&matrixless, "standard_matrix"), None);
    assert!(reported(&matrixless, "lin_rec2020").is_some());
}
