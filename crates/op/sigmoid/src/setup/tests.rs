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

/// Test 0097's settings, as its sidecar stores them.
fn test_0097() -> Settings {
    Settings {
        middle_grey_contrast: f32::from_bits(0x3fe4_dd30),
        contrast_skewness: f32::from_bits(0x3eb8_51ec),
        hue_preservation: f32::from_bits(0x424a_7ae2),
        ..defaults()
    }
}

/// The corners of darktable's ranges for contrast, skew and the targets.
fn extremes() -> Vec<Settings> {
    let mut all = Vec::new();
    for contrast in [0.1, 10.0] {
        for skew in [-1.0, 1.0] {
            for white in [20.0, 1600.0] {
                for black in [0.0, 15.0] {
                    all.push(Settings {
                        middle_grey_contrast: contrast,
                        contrast_skewness: skew,
                        display_white_target: white,
                        display_black_target: black,
                        ..defaults()
                    });
                }
            }
        }
    }
    all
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
fn the_fits_constants_are_the_builds() {
    // As darktable's libsigmoid.so holds them (Apple's arm64 build).
    assert_eq!(GREY_ABOVE.to_bits(), 0x3e3c_edd4);
    assert_eq!(GREY_BELOW.to_bits(), 0x3e3c_ed4e);
    assert_eq!((GREY_ABOVE - MIDDLE_GREY).to_bits(), 0x3586_0000);
    assert_eq!((GREY_BELOW - MIDDLE_GREY).to_bits(), 0xb586_0000);
    assert_eq!(PERCENT_OVER_GREY.to_bits(), 0x3d5e_0164);
    // Not the correctly rounded quotient.
    assert_ne!(PERCENT_OVER_GREY, 0.01f32 / MIDDLE_GREY);
    assert_eq!((1.0 / MIDDLE_GREY - 1.0f32).to_bits(), 0x408d_7116);
}

/// Settings a photo would use: the defaults, test 0097's and darktable's presets
/// (`init_presets`), the primaries left out.
fn realistic() -> Vec<Settings> {
    let preset = |contrast, skew| Settings {
        middle_grey_contrast: contrast,
        contrast_skewness: skew,
        ..defaults()
    };
    let mut all = vec![defaults(), test_0097()];
    // Neutral grey, ACES 100-nit like, Reinhard and smooth.
    all.extend([
        preset(1.22, 0.65),
        preset(1.6, -0.2),
        preset(1.0, 0.0),
        preset(1.5, -0.2),
    ]);
    // Targets and contrasts off their defaults.
    all.push(Settings {
        middle_grey_contrast: 2.5,
        contrast_skewness: 0.4,
        display_white_target: 160.0,
        display_black_target: 0.5,
        ..defaults()
    });
    all.push(Settings {
        middle_grey_contrast: 0.8,
        contrast_skewness: -0.5,
        display_white_target: 60.0,
        display_black_target: 0.0,
        ..defaults()
    });
    all
}

#[test]
fn the_curve_meets_its_targets() {
    for settings in realistic() {
        let c = Curve::new(&settings);
        let near = |a: f32, b: f32, tolerance: f32| (a - b).abs() <= tolerance * b.abs().max(1e-3);
        assert!(near(c.eval(0.0), c.black_target, 1e-4), "{c:?}");
        assert!(near(c.eval(MIDDLE_GREY), MIDDLE_GREY, 1e-4), "{c:?}");
        // 2^40 over grey, far past any photo; low contrasts approach white slowly.
        assert!(near(c.eval(2e11), c.white_target, 1e-2), "{c:?}");
        // Rising, by steps f32 can tell apart below 0.99 of white.
        let mut previous = c.eval(0.0);
        for k in 1..=200 {
            let y = c.eval((k as f32 / 8.0 - 15.0).exp2());
            assert!(y > previous || y > 0.99 * c.white_target, "{k}: {c:?}");
            assert!(y >= previous, "{k}: {c:?}");
            previous = y;
        }
    }
}

#[test]
fn the_fit_follows_darktables_finite_differences() {
    // At test 0097's settings darktable's f32 central differences give a film power
    // 0.5% under the exact slopes' c (1 − g) / (q (1 − 1 / X)); a contrast one ulp
    // lower gives 2.7083333, 1.0% under.
    let settings = test_0097();
    let c = Curve::new(&settings);
    assert_eq!(c.film_power, 2.722_222_3);
    let g = f64::from(MIDDLE_GREY);
    let q = f64::from(c.paper_power);
    let x = (f64::from(c.white_target) / g).powf(1.0 / q);
    let exact = f64::from(settings.middle_grey_contrast) * (1.0 - g) / (q * (1.0 - 1.0 / x));
    let gap = f64::from(c.film_power) / exact - 1.0;
    assert!((-0.006..-0.004).contains(&gap), "{gap}");
    let lower = Curve::new(&Settings {
        middle_grey_contrast: settings.middle_grey_contrast.next_down(),
        ..settings
    });
    assert_eq!(lower.film_power, 2.708_333_3);
}

#[test]
fn the_log_domain_curve_is_darktables() {
    // At the ranges' corners the film power reaches 120, where f32's log2 of the film
    // response is only good to about 1e-4 in either form.
    for settings in realistic() {
        let c = Curve::new(&settings);
        for k in 0..=400 {
            // From 2^-30 to 2^20, and 0.
            let x = if k == 0 {
                0.0
            } else {
                (k as f32 / 8.0 - 30.0).exp2()
            };
            let (ours, theirs) = (c.eval(x), c.darktable(x));
            assert!(
                (ours - theirs).abs() <= 2e-5 * theirs.abs() + 1e-12,
                "{x}: {ours} != {theirs} for {c:?}"
            );
        }
    }
}

#[test]
fn the_kernels_coefficients_are_finite_over_darktables_ranges() {
    for settings in extremes() {
        let c = Curve::new(&settings);
        for value in [
            c.white_target,
            c.black_target,
            c.log2_paper_exposure,
            c.film_fog,
            c.film_power,
            c.paper_power,
        ] {
            assert!(value.is_finite(), "{c:?} for {settings:?}");
        }
        assert!(c.film_power > 0.0 && c.film_fog >= 0.0, "{c:?}");
        assert!(
            c.film_overflow.is_finite() && c.film_underflow >= 0.0,
            "{c:?}"
        );
    }
}

/// Inputs from 0 and 2^-30 to 2^30.
fn inputs() -> impl Iterator<Item = f32> {
    std::iter::once(0.0).chain((0..=480).map(|k| (k as f32 / 8.0 - 30.0).exp2()))
}

#[test]
fn darktables_breakdown_at_the_ranges_corner_is_all_white() {
    // The fog is 14 and the film power 99: the paper exposure overflows f32, and so
    // does the film response at every input, so darktable's NaN check makes every
    // pixel the target white. The kernel's curve does the same.
    let corner = Settings {
        middle_grey_contrast: 10.0,
        contrast_skewness: -1.0,
        display_white_target: 20.0,
        display_black_target: 15.0,
        ..defaults()
    };
    let c = Curve::new(&corner);
    assert_eq!(c.paper(), PaperExposure::Infinite);
    assert!(c.film_overflow <= c.film_fog, "{c:?}");
    for x in inputs() {
        assert_eq!(c.darktable(x), c.white_target, "{x}");
        assert_eq!(c.eval(x), c.white_target, "{x}");
    }
}

#[test]
fn darktables_other_breakdowns_are_followed() {
    // The paper exposure overflows but the film response does not, up to beyond
    // grey: black, and the target white where the film response overflows too.
    let infinite = Curve::new(&Settings {
        middle_grey_contrast: 9.0,
        contrast_skewness: 1.0,
        display_white_target: 1600.0,
        display_black_target: 15.0,
        ..defaults()
    });
    assert_eq!(infinite.paper(), PaperExposure::Infinite);
    assert_eq!(infinite.darktable(MIDDLE_GREY), 0.0);
    assert_eq!(infinite.darktable(1e30), infinite.white_target);
    // The paper exposure underflows to 0: the target white everywhere, black's 0 too.
    let zero = Curve::new(&Settings {
        middle_grey_contrast: 6.0,
        contrast_skewness: 1.0,
        display_white_target: 20.0,
        display_black_target: 0.0,
        ..defaults()
    });
    assert_eq!(zero.paper(), PaperExposure::Zero);
    assert_eq!(zero.film_fog, 0.0);
    for c in [infinite, zero] {
        for x in inputs() {
            assert_eq!(c.eval(x), c.darktable(x), "{x}: {c:?}");
        }
    }
}

#[test]
fn the_kernels_curve_is_darktables_at_the_ranges_corners() {
    // Where the paper exposure is finite, the film response's overflow to the target
    // white and its underflow to black are exact; the log domain between is only good
    // to about 1e-4 at film powers up to 120. Where darktable's film response is
    // subnormal it keeps fewer bits, and a build that flushes subnormals to 0 renders
    // black there: those inputs depend on the build, and are left out.
    for settings in extremes() {
        let c = Curve::new(&settings);
        let subnormal = |x: f32| {
            let response = powf(c.film_fog + x, c.film_power);
            response > 0.0 && response < f32::MIN_POSITIVE
        };
        for x in inputs().filter(|&x| !subnormal(x)) {
            let (ours, theirs) = (c.eval(x), c.darktable(x));
            assert!(
                (ours - theirs).abs() <= 2e-4 * theirs.abs() + 1e-9,
                "{x}: {ours} != {theirs} for {c:?}"
            );
        }
    }
}

#[test]
fn the_film_responses_limits_are_powfs() {
    for settings in extremes().into_iter().chain(realistic()) {
        let c = Curve::new(&settings);
        let response = |film: f32| powf(film, c.film_power);
        if c.film_overflow < f32::MAX {
            assert!(response(c.film_overflow).is_infinite(), "{c:?}");
            assert!(response(c.film_overflow.next_down()).is_finite(), "{c:?}");
        } else {
            assert!(response(f32::MAX).is_finite(), "{c:?}");
        }
        assert_eq!(response(c.film_underflow), 0.0, "{c:?}");
        assert!(response(c.film_underflow.next_up()) > 0.0, "{c:?}");
    }
    // At the defaults no photo comes near either: 4.1e25 and 9.7e-31.
    let c = Curve::new(&defaults());
    assert!(c.film_overflow > 1e25 && c.film_underflow < 1e-30, "{c:?}");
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
