// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/sigmoid.c)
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

fn defaults() -> Settings {
    Settings::default()
}

#[test]
fn params_fill_the_kernel_struct() {
    let prepared = prepare(&defaults(), &RgbSpace::LINEAR_REC2020);
    assert_eq!(prepared.params().len(), PARAMS_SIZE);
}

#[test]
fn choices_round_trip_through_darktable_values() {
    for value in 0..5 {
        let base = BasePrimaries::from_darktable(value).unwrap();
        assert_eq!(base.to_darktable(), value);
    }
    assert_eq!(BasePrimaries::from_darktable(5), None);
    for value in 0..2 {
        let processing = ColorProcessing::from_darktable(value).unwrap();
        assert_eq!(processing.to_darktable(), value);
    }
    assert_eq!(ColorProcessing::from_darktable(2), None);
}

#[test]
fn the_curve_reads_the_contrast_the_balance_and_the_targets() {
    let settings = Settings {
        middle_grey_contrast: 2.2,
        contrast_skewness: 0.4,
        display_white_target: 92.0,
        display_black_target: 2.5,
        hue_preservation: 40.0,
        inset: [0.1; 3],
        ..defaults()
    };
    let read = CurveSettings {
        middle_grey_contrast: 2.2,
        contrast_skewness: 0.4,
        display_white_target: 92.0,
        display_black_target: 2.5,
    };
    assert_eq!(settings.curve(), read);
    let prepared = prepare(&settings, &RgbSpace::LINEAR_REC2020);
    assert_eq!(prepared.curve, Curve::new(&read));
}

#[test]
fn hue_preservation_is_a_clamped_fraction() {
    let at = |h| {
        prepare(
            &Settings {
                hue_preservation: h,
                ..defaults()
            },
            &RgbSpace::LINEAR_REC2020,
        )
        .hue_preservation
    };
    assert_eq!(at(100.0), 1.0);
    assert_eq!(at(50.0), 0.5);
    assert_eq!(at(0.0), 0.0);
    assert_eq!(at(150.0), 1.0);
}

fn identity(matrix: &Mat3d, tolerance: f64) -> bool {
    matrix.iter().enumerate().all(|(r, row)| {
        row.iter()
            .enumerate()
            .all(|(c, v)| (v - if r == c { 1.0 } else { 0.0 }).abs() < tolerance)
    })
}

fn round_trip(m: &Matrices) -> Mat3d {
    color::mul_d(
        &m.rendering_to_pipe,
        &color::mul_d(&m.base_to_rendering, &m.pipe_to_base),
    )
}

#[test]
fn the_working_profile_and_rec2020_need_no_conversion() {
    for base in [BasePrimaries::WorkingProfile, BasePrimaries::Rec2020] {
        let settings = Settings {
            base_primaries: base,
            ..defaults()
        };
        let m = Matrices::new(&settings, &RgbSpace::LINEAR_REC2020);
        assert_eq!(m.pipe_to_base, color::IDENTITY_D, "{base:?}");
        // Unmodified primaries cancel: the way out undoes the way in.
        assert!(identity(&round_trip(&m), 1e-9), "{base:?}: {m:?}");
    }
}

#[test]
fn full_purity_undoes_the_inset() {
    // With purity 1 the way out is the inverse of the way in, whatever the insets,
    // rotations and base primaries.
    for base in BasePrimaries::ALL {
        let settings = Settings {
            inset: [0.1, 0.2, 0.3],
            rotation: [0.05, -0.1, 0.2],
            purity: 1.0,
            base_primaries: base,
            ..defaults()
        };
        let m = Matrices::new(&settings, &RgbSpace::LINEAR_REC2020);
        assert!(identity(&round_trip(&m), 1e-9), "{base:?}: {m:?}");
        assert!(!identity(&m.base_to_rendering, 1e-3), "{base:?}: {m:?}");
    }
}

#[test]
fn matrices_keep_white() {
    // Every matrix is built around the same D50 white, so grey stays grey.
    for base in BasePrimaries::ALL {
        let settings = Settings {
            inset: [0.12, 0.08, 0.2],
            rotation: [0.035, -0.026, -0.061],
            purity: 0.4,
            base_primaries: base,
            ..defaults()
        };
        let m = Matrices::new(&settings, &RgbSpace::LINEAR_REC2020);
        for matrix in [m.pipe_to_base, m.base_to_rendering, m.rendering_to_pipe] {
            for row in matrix {
                assert!(
                    (row.iter().sum::<f64>() - 1.0).abs() < 1e-9,
                    "{base:?}: {m:?}"
                );
            }
        }
    }
}

#[test]
fn singular_outbound_matrices_render_black() {
    // Green and blue turned opposite each other across the white put the white on the
    // line through them, whatever the insets and purity: within the rotations' ±0.4
    // over Display P3 (∓0.3834) and sRGB (∓0.3389). Past that, an outbound primary
    // close to the white can sit on the line through the other two (sRGB, recover
    // purity 100% and red attenuation 99%). The outbound matrix is singular either way;
    // darktable's mat3SSEinv refuses it and leaves the outbound matrix uninitialised,
    // and the setup renders black, where the plain inverse has entries over 1e7, or
    // NaN. With purity 1 or no insets the way out inverts the way in, so the plain
    // inverse is `base_to_pipe · base_to_rendering^-1`. A slider's value nearby (21.9°,
    // 19.4°, 17.5°) is inverted as before.
    let largest = |m: &Mat3d| m.iter().flatten().map(|v| v.abs()).fold(0.0, f64::max);
    let finite = |m: &Mat3d| m.iter().flatten().all(|v| v.is_finite());
    let plain_inverse = |m: &Matrices| {
        color::mul_d(
            &color::inverse_d(&m.pipe_to_base),
            &color::inverse_d(&m.base_to_rendering),
        )
    };
    let turn = |green: f32, blue: f32| [0.0, -green, blue];
    let degrees = |d: f32| d.to_radians();
    for (base, purity, inset, singular, ordinary) in [
        (
            BasePrimaries::DisplayP3,
            0.0,
            [0.0; 3],
            turn(f32::from_bits(0x3ec4_4850), f32::from_bits(0x3ec4_4850)),
            turn(degrees(21.9), degrees(21.9)),
        ),
        (
            BasePrimaries::Srgb,
            0.0,
            [0.0; 3],
            turn(f32::from_bits(0x3ead_827c), f32::from_bits(0x3ead_827c)),
            turn(degrees(19.4), degrees(19.4)),
        ),
        (
            BasePrimaries::Srgb,
            1.0,
            [0.99, 0.0, 0.0],
            turn(0.4, f32::from_bits(0x3e9d_2465)),
            turn(0.4, degrees(17.5)),
        ),
    ] {
        let at = |rotation| Settings {
            base_primaries: base,
            purity,
            inset,
            rotation,
            ..defaults()
        };
        let m = Matrices::new(&at(singular), &RgbSpace::LINEAR_REC2020);
        let plain = plain_inverse(&m);
        assert!(!finite(&plain) || largest(&plain) > 1e7, "{plain:?}");
        assert_eq!(m.rendering_to_pipe, [[0.0; 3]; 3], "{m:?}");
        // The kernel's last step, `rendering_to_pipe` times finite values, is 0.
        let params = prepare(&at(singular), &RgbSpace::LINEAR_REC2020).params();
        assert!(
            params
                .chunks(4)
                .all(|v| f32::from_le_bytes(v.try_into().unwrap()).is_finite()),
            "{m:?}"
        );

        let m = Matrices::new(&at(ordinary), &RgbSpace::LINEAR_REC2020);
        assert_eq!(m.rendering_to_pipe, plain_inverse(&m), "{m:?}");
        assert!(finite(&m.rendering_to_pipe), "{m:?}");
        assert!(largest(&m.rendering_to_pipe) > 1.0, "{m:?}");
    }
}
