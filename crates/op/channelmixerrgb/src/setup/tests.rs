// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c)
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

use super::*;
use apertrust_color::adaptation::{
    BRADFORD_LMS_TO_XYZ, CAT16_LMS_TO_XYZ, IDENTITY, XYZ_TO_BRADFORD_LMS, XYZ_TO_CAT16_LMS,
};
use apertrust_color::illuminants::{cct_to_xy_blackbody, cct_to_xy_daylight};

fn profile() -> WorkingProfile {
    WorkingProfile::linear_rec2020()
}

#[test]
fn an_overflowing_gamut_reciprocal_is_refused() {
    let settings = Settings {
        gamut: 1e-40,
        ..Settings::DEFAULT
    };
    assert!(prepare(&settings, &profile(), None).is_err());
}

fn prepared(settings: &Settings) -> Prepared {
    prepare(settings, &profile(), None).unwrap()
}

/// The Fujifilm X-T4 of test 0165: darktable's matrix and the as-shot multipliers.
fn x_t4(applied: [f32; 3]) -> CameraWhite {
    CameraWhite {
        xyz_to_camera: [
            [1.3426, -0.6334, -0.1177],
            [-0.4244, 1.2136, 0.2371],
            [-0.058, 0.1303, 0.598],
        ],
        as_shot: [1.9139073, 1.0, 2.1887417],
        applied,
    }
}

fn d65(camera: &CameraWhite) -> [f32; 3] {
    daylight_multipliers(&camera.xyz_to_camera).map(|v| v as f32)
}

#[test]
fn params_have_the_kernels_layout() {
    let p = prepared(&Settings::DEFAULT);
    let bytes = p.params();
    assert_eq!(bytes.len(), PARAMS_SIZE);
    let float = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
    let word = |i: usize| u32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
    // d50 is the 19th float4; x, y, compression and the clip floor follow the grey
    // weights, then the adaptation, grey and negative-distance flags.
    assert_eq!([float(72), float(73), float(74)], Adaptation::Cat16.d50());
    assert_eq!([float(88), float(89)], [p.x, p.y]);
    assert_eq!([float(90), float(91)], [1.0, 0.0]);
    assert_eq!([word(92), word(93), word(94)], [1, 0, 1]);
    let unclipped = Prepared { clip: false, ..p }.params();
    assert_eq!(
        f32::from_le_bytes(unclipped[364..368].try_into().unwrap()),
        -f32::MAX
    );
}

#[test]
fn illuminants_resolve_as_darktables_commit_params() {
    let with = |illuminant, temperature| Settings {
        illuminant,
        temperature,
        x: 0.31,
        y: 0.32,
        ..Settings::DEFAULT
    };
    let xy = |settings: &Settings| {
        let p = prepared(settings);
        [p.x, p.y]
    };
    assert_eq!(xy(&with(Illuminant::Pipe, 5000.0)), PIPE_XY);
    assert_eq!(xy(&with(Illuminant::D, 5003.0)), cct_to_xy_daylight(5003.0));
    // The spec's values: daylight at 5003 K, the Planckian at 3927 K, and daylight
    // below 4000 K is the Planckian.
    let d = xy(&with(Illuminant::D, 5003.0));
    assert!((d[0] - 0.34565).abs() < 1e-5 && (d[1] - 0.35860).abs() < 1e-5);
    let bb = xy(&with(Illuminant::BlackBody, 3927.0));
    assert!((bb[0] - 0.38382).abs() < 1e-5 && (bb[1] - 0.37878).abs() < 1e-5);
    assert_eq!(
        xy(&with(Illuminant::D, 3927.0)),
        cct_to_xy_blackbody(3927.0)
    );
    assert_eq!(xy(&with(Illuminant::Custom, 5000.0)), [0.31, 0.32]);
    // The camera's without a camera is the stored x and y, as in darktable.
    assert_eq!(xy(&with(Illuminant::Camera, 5000.0)), [0.31, 0.32]);
    let fluorescent = Settings {
        illuminant: Illuminant::F,
        illum_fluo: 11,
        ..Settings::DEFAULT
    };
    assert_eq!(xy(&fluorescent), FLUORESCENT[11]);
    let led = Settings {
        illuminant: Illuminant::Led,
        illum_led: 0,
        ..Settings::DEFAULT
    };
    assert_eq!(xy(&led), LED[0]);
}

#[test]
fn the_camera_illuminant_follows_the_image_description() {
    // At the camera's reference (As shot with the late correction after colorin's late
    // correction, or temperature at the D65 multipliers): the as-shot illuminant,
    // darktable's own result for test 0165.
    let reference = x_t4(d65(&x_t4([1.0; 3])));
    assert_eq!(reference.custom_wb(), [1.0; 3]);
    let [x, y] = reference.illuminant_xy().unwrap();
    assert!((x - 0.3892037).abs() < 2e-7 && (y - 0.41662326).abs() < 2e-7);
    // Balanced as shot without the correction: darktable's D65 over the applied
    // multipliers, which brings the illuminant to D50 as seen through the camera's
    // own balance.
    let as_shot = x_t4([1.9139073, 1.0, 2.1887417]);
    let custom = as_shot.custom_wb();
    let daylight = d65(&as_shot);
    for c in 0..3 {
        assert!((custom[c] - daylight[c] / as_shot.as_shot[c]).abs() < 1e-6);
    }
    let [x, y] = as_shot.illuminant_xy().unwrap();
    let pipe = PIPE_XY;
    assert!(
        (x - pipe[0]).abs() < 2e-3 && (y - pipe[1]).abs() < 2e-3,
        "{x} {y}"
    );
    // Without temperature (every multiplier 1): no correction, darktable's guard.
    assert_eq!(x_t4([1.0; 3]).custom_wb(), [1.0; 3]);
    // The camera forces CAT16, whatever the adaptation set.
    let settings = Settings {
        illuminant: Illuminant::Camera,
        adaptation: Adaptation::Xyz,
        ..Settings::DEFAULT
    };
    let p = prepare(&settings, &profile(), Some(&reference)).unwrap();
    assert_eq!(p.adaptation, Adaptation::Cat16);
    assert!((p.x - 0.3892037).abs() < 2e-7);
}

#[test]
fn the_matrices_follow_darktables_loop_switch() {
    let profile = profile();
    let rgb_to_xyz = profile.rgb_to_xyz_d50;
    let mixer = Settings {
        red: [0.9, 0.1, 0.0],
        green: [0.0, 1.2, -0.2],
        blue: [0.1, 0.0, 0.9],
        ..Settings::DEFAULT
    };
    let mix = [mixer.red, mixer.green, mixer.blue];
    let at = |adaptation| {
        prepared(&Settings {
            adaptation,
            ..mixer
        })
    };
    let cat16 = at(Adaptation::Cat16);
    assert_eq!(cat16.to_lms, mul(&XYZ_TO_CAT16_LMS, &rgb_to_xyz));
    assert_eq!(cat16.mix_to_xyz, mul(&CAT16_LMS_TO_XYZ, &mix));
    assert_eq!(
        (cat16.cone, cat16.to_space, cat16.from_space),
        (XYZ_TO_CAT16_LMS, XYZ_TO_CAT16_LMS, CAT16_LMS_TO_XYZ)
    );
    let linear = at(Adaptation::LinearBradford);
    assert_eq!(linear.to_lms, mul(&XYZ_TO_BRADFORD_LMS, &rgb_to_xyz));
    assert_eq!(linear.mix_to_xyz, mul(&BRADFORD_LMS_TO_XYZ, &mix));
    let full = at(Adaptation::FullBradford);
    assert_eq!(full.to_lms, rgb_to_xyz);
    assert_eq!(full.cone, XYZ_TO_BRADFORD_LMS);
    assert_eq!(full.from_space, BRADFORD_LMS_TO_XYZ);
    let xyz = at(Adaptation::Xyz);
    assert_eq!((xyz.to_lms, xyz.mix_to_xyz), (rgb_to_xyz, mix));
    assert_eq!((xyz.cone, xyz.to_space), (IDENTITY, IDENTITY));
    let none = at(Adaptation::Rgb);
    assert_eq!(none.to_lms, IDENTITY);
    assert_eq!(none.mix_to_xyz, mul(&rgb_to_xyz, &mix));
    assert_eq!(
        (none.to_space, none.from_space),
        (profile.xyz_d50_to_rgb, rgb_to_xyz)
    );
    assert_eq!(none.d50, [1.0; 3]);
    for p in [cat16, linear, full, xyz, none] {
        assert_eq!(p.to_rgb, profile.xyz_d50_to_rgb);
    }
}

#[test]
fn normalisation_follows_darktable_and_guards_a_zero_sum() {
    let settings = Settings {
        red: [-0.969, 0.476, 0.0],
        green: [0.5, -0.5, 0.0],
        blue: [0.0, 0.0, 2.0],
        saturation: [0.3, 0.6, 0.0],
        lightness: [0.3, 0.0, 0.0],
        normalize_r: true,
        normalize_g: true,
        normalize_b: true,
        normalize_sat: true,
        normalize_light: true,
        adaptation: Adaptation::Xyz,
        ..Settings::DEFAULT
    };
    let p = prepared(&settings);
    let red_sum = -0.969f32 + 0.476;
    assert_eq!(p.mix_to_xyz[0], [-0.969 / red_sum, 0.476 / red_sum, 0.0]);
    // A zero sum is left unnormalised, where darktable divides by zero.
    assert_eq!(p.mix_to_xyz[1], [0.5, -0.5, 0.0]);
    assert_eq!(p.mix_to_xyz[2], [0.0, 0.0, 1.0]);
    // Colourfulness changes sign; both lose their mean.
    assert_eq!(p.saturation, [-0.3 + 0.3, -0.6 + 0.3, 0.3]);
    assert_eq!(p.lightness, [0.3 - 0.1, -0.1, -0.1]);
}

#[test]
fn grey_output_and_its_normalisation() {
    assert!(!prepared(&Settings::DEFAULT).apply_grey);
    // darktable's "monochrome | ILFORD HP5+" preset.
    let hp5 = Settings {
        grey: [0.25304098, 0.25958747, 0.48737156],
        normalize_grey: true,
        illuminant: Illuminant::Pipe,
        adaptation: Adaptation::Xyz,
        gamut: 0.0,
        ..Settings::DEFAULT
    };
    let p = prepared(&hp5);
    assert!(p.apply_grey);
    let sum: f32 = hp5.grey.iter().sum();
    assert_eq!(p.grey, hp5.grey.map(|v| v / sum));
    assert_eq!(p.compression, 0.0);
    // Weights that sum to 0 are left as they are, as in darktable.
    let zero = Settings {
        grey: [0.5, -0.5, 0.0],
        ..hp5
    };
    let p = prepared(&zero);
    assert!(p.apply_grey);
    assert_eq!(p.grey, [0.5, -0.5, 0.0]);
}

#[test]
fn negative_distances_follow_powf() {
    let at = |gamut| {
        prepared(&Settings {
            gamut,
            ..Settings::DEFAULT
        })
    };
    assert_eq!(at(1.0).compression, 1.0);
    assert_eq!(at(1.0).negative_distance, NegativeDistance::Odd);
    assert_eq!(at(0.5).negative_distance, NegativeDistance::Even);
    assert_eq!(at(4.0).compression, 0.25);
    assert_eq!(at(4.0).negative_distance, NegativeDistance::Neutral);
}

#[test]
fn x_plus_y_stays_below_1() {
    let p = prepared(&Settings {
        illuminant: Illuminant::Custom,
        x: 0.6,
        y: 0.6,
        ..Settings::DEFAULT
    });
    assert!((p.x + p.y - MAX_XY_SUM).abs() < 1e-6 && (p.x - p.y).abs() < 1e-7);
}

#[test]
fn what_is_not_ported() {
    for version in [Version::V1, Version::V2] {
        let settings = Settings {
            version,
            ..Settings::DEFAULT
        };
        assert!(prepare(&settings, &profile(), None).is_err());
    }
    for illuminant in [Illuminant::DetectSurfaces, Illuminant::DetectEdges] {
        let settings = Settings {
            illuminant,
            ..Settings::DEFAULT
        };
        assert!(prepare(&settings, &profile(), None).is_err());
    }
}

#[test]
fn defaults_describe_the_cameras_light_as_darktable_does() {
    // darktable's own defaults for test 0165, the X-T4: the camera's light, too far
    // from both loci to snap, so custom.
    let camera = x_t4([1.0; 3]);
    let settings = image_defaults(DefaultsFor::ColourRaw(Some(&camera)));
    assert_eq!(settings.illuminant, Illuminant::Custom);
    assert_eq!(settings.adaptation, Adaptation::Cat16);
    assert!((settings.x - 0.3892037).abs() < 2e-7 && (settings.y - 0.41662326).abs() < 2e-7);
    assert!((settings.temperature - 4005.0747).abs() < 0.01);
    // And for test 0174, mire1.cr2's Canon EOS 40D (darktable's matrix and the
    // as-shot multipliers): the camera's light in x and y, snapped to daylight at
    // 3927.06 K, below 4000 K the Planckian, which the render reads.
    let canon = CameraWhite {
        xyz_to_camera: [
            [0.6071, -0.0747, -0.0856],
            [-0.7653, 1.5365, 0.2441],
            [-0.2025, 0.2553, 0.7315],
        ],
        as_shot: [2.115_234_4, 1.0, 1.398_437_5],
        applied: [1.0; 3],
    };
    let settings = image_defaults(DefaultsFor::ColourRaw(Some(&canon)));
    assert_eq!(
        (settings.illuminant, settings.adaptation),
        (Illuminant::D, Adaptation::Cat16)
    );
    assert!((settings.x - 0.381_967_5).abs() < 2e-7 && (settings.y - 0.3699879).abs() < 2e-7);
    assert!((settings.temperature - 3927.0596).abs() < 0.01);
    assert_eq!(
        illuminant_xy(&settings, None),
        cct_to_xy_blackbody(settings.temperature)
    );
    let monochrome = image_defaults(DefaultsFor::MonochromeRaw);
    assert_eq!(
        (monochrome.illuminant, monochrome.adaptation),
        (Illuminant::Pipe, Adaptation::Rgb)
    );
    assert_eq!(image_defaults(DefaultsFor::NotRaw), Settings::DEFAULT);
}

#[test]
fn a_raw_without_a_camera_illuminant_gets_darktables_defaults() {
    // darktable's reload_defaults runs _check_if_close_to_daylight on its stored
    // 0.333, 0.333 when the camera gives no illuminant, as on the camera's light: too
    // far from both loci, so custom, at its correlated colour temperature, under CAT16.
    let settings = image_defaults(DefaultsFor::ColourRaw(None));
    let (temperature, model) = illuminants::closest_cct_model(0.333, 0.333);
    assert_eq!(model, Illuminant::Custom);
    assert!((temperature - 5491.0).abs() < 1.0, "{temperature}");
    assert_eq!(
        (
            settings.illuminant,
            settings.adaptation,
            settings.x,
            settings.y
        ),
        (Illuminant::Custom, Adaptation::Cat16, 0.333, 0.333)
    );
    assert_eq!(settings.temperature, temperature);
    // Multipliers that are not normal give no camera illuminant either.
    let unrecorded = CameraWhite {
        as_shot: [0.0, 1.0, 1.0],
        ..x_t4([1.0; 3])
    };
    assert_eq!(
        image_defaults(DefaultsFor::ColourRaw(Some(&unrecorded))),
        settings
    );
}

#[test]
fn weights_summing_to_rounding_noise_stay_unnormalised() {
    // (1, -1, 1e-30) sums to 1e-30, which darktable divides by, giving gains of
    // 1e30; a sum within 1e-6 of the weights' sizes is left alone, as a zero sum.
    let settings = Settings {
        red: [1.0, -1.0, 1e-30],
        green: [2.0, -1.9999995, 0.0],
        blue: [0.5, -0.5, 1e-5],
        grey: [1.0, -1.0, 1e-30],
        normalize_r: true,
        normalize_g: true,
        normalize_b: true,
        normalize_grey: true,
        adaptation: Adaptation::Xyz,
        ..Settings::DEFAULT
    };
    let p = prepared(&settings);
    assert_eq!(p.mix_to_xyz[0], settings.red);
    assert_eq!(p.mix_to_xyz[1], settings.green);
    assert_eq!(p.grey, settings.grey);
    // 1e-5 of the sizes is a sum normalisation divides by.
    let sum = 0.5f32 + -0.5 + 1e-5;
    assert_eq!(p.mix_to_xyz[2], settings.blue.map(|v| v / sum));
}
