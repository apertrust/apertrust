// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2017-2026  darktable developers (ported from src/iop/filmicrgb.c,
// src/iop/gaussian_elimination.h, src/common/gamut_mapping.h and src/common/bspline.h)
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

fn profile() -> WorkingProfile {
    WorkingProfile::linear_rec2020()
}

fn geometry() -> Geometry {
    Geometry {
        size: 640,
        scale: 1.0,
    }
}

#[test]
fn gauss_solve_solves() {
    let mut a = [2.0, 1.0, -1.0, -3.0, -1.0, 2.0, -2.0, 1.0, 2.0];
    let mut b = [8.0, -11.0, -3.0];
    assert!(gauss_solve(&mut a, &mut b, 3));
    for (x, expected) in b.iter().zip([2.0, 3.0, -1.0]) {
        assert!((x - expected).abs() < 1e-12, "{b:?}");
    }
    let mut singular = [1.0, 2.0, 2.0, 4.0];
    let mut b = [1.0, 2.0];
    assert!(!gauss_solve(&mut singular, &mut b, 2));
}

/// The spline's value at `x`, as the kernel's `spline`.
fn evaluate(spline: &Spline<f64>, x: f64) -> f64 {
    let m = &spline.m;
    let piece = |part: usize, kind: CurveType, xi: f64, sign: f64| match kind {
        CurveType::Hard => {
            m[part][0] + x * (m[part][1] + x * (m[part][2] + x * (m[part][3] + x * m[part][4])))
        }
        CurveType::Soft => m[part][0] + x * (m[part][1] + x * (m[part][2] + x * m[part][3])),
        CurveType::Safe => {
            let rat = xi * (xi * m[part][1] + 1.0);
            m[part][3] + sign * m[part][0] * rat / (rat + m[part][2])
        }
    };
    if x < spline.latitude_min {
        piece(0, spline.toe, spline.latitude_min - x, -1.0)
    } else if x > spline.latitude_max {
        piece(1, spline.shoulder, x - spline.latitude_max, 1.0)
    } else {
        m[2][0] + x * m[2][1]
    }
}

#[test]
fn every_curve_meets_its_nodes_and_the_line() {
    for shadows in [CurveType::Hard, CurveType::Soft, CurveType::Safe] {
        for highlights in [CurveType::Hard, CurveType::Soft, CurveType::Safe] {
            let settings = Settings {
                shadows,
                highlights,
                latitude: 30.0,
                contrast: 1.2,
                ..Settings::default()
            };
            let spline = spline_of(&Floats::<f64>::of(&settings), &settings);
            let (x, y) = (spline.x, spline.y);
            for (node, expected) in x.iter().zip(&y) {
                let value = evaluate(&spline, *node);
                assert!(
                    (value - expected).abs() < 1e-6,
                    "{shadows:?}/{highlights:?}: {value} at {node}, not {expected}"
                );
            }
            // The pieces join the line with its slope.
            let slope = spline.m[2][1];
            for node in [x[1], x[3]] {
                let h = 1e-6;
                let left = (evaluate(&spline, node) - evaluate(&spline, node - h)) / h;
                let right = (evaluate(&spline, node + h) - evaluate(&spline, node)) / h;
                assert!((left - slope).abs() < 1e-3 * slope, "{left} {slope}");
                assert!((right - slope).abs() < 1e-3 * slope, "{right} {slope}");
            }
            // The safe curves rise from the black target to the white target. The
            // polynomials need not: darktable's hard toe dips below black near 0 here,
            // a curve its interface warns about.
            if (shadows, highlights) == (CurveType::Safe, CurveType::Safe) {
                let mut previous = evaluate(&spline, 0.0);
                for k in 1..=100 {
                    let value = evaluate(&spline, f64::from(k) / 100.0);
                    assert!(value >= previous - 1e-9, "safe at {k}");
                    previous = value;
                }
            }
        }
    }
}

#[test]
fn the_default_spline_maps_grey_to_its_display_value() {
    let settings = Settings::default();
    let spline = compute_spline(&settings);
    // Grey at |black| / range in the log encoding, 0.1845^(1/4) on the display.
    assert_eq!(spline.x[2], 8.0 / 12.0);
    assert_eq!(spline.y[2], Real::powf(0.1845f32, 0.25));
    assert!(!spline.clamped);
    let curve = curve(&settings);
    // Hardness 4 takes it back to 18.45 %.
    let grey = Real::powf(
        curve.m[2][0] + spline.x[2] * curve.m[2][1],
        curve.output_power,
    );
    assert!((grey - 0.1845).abs() < 1e-6, "{grey}");
    assert_eq!(curve.saturation, 0.0);
    assert!((curve.norm_min - 0.1845 / 256.0).abs() < 1e-9);
    assert!((curve.norm_max - 0.1845 * 16.0).abs() < 1e-6);
}

#[test]
fn the_saturation_coefficient_follows_the_colour_science() {
    let at = |version| {
        curve(&Settings {
            version,
            saturation: 10.0,
            ..Settings::default()
        })
        .saturation
    };
    assert_eq!(at(ColorScience::V7), 0.1);
    assert_eq!(at(ColorScience::V6), 0.1);
    assert_eq!(at(ColorScience::V5), 1.2);
    assert_eq!(at(ColorScience::V3), 1.2);
}

#[test]
fn a_grey_source_of_0_encodes_white_in_v3_to_v5_and_is_floored_in_v6_and_v7() {
    let input = ImageDesc::rgba(64, 48);
    for version in [
        ColorScience::V3,
        ColorScience::V4,
        ColorScience::V5,
        ColorScience::V6,
        ColorScience::V7,
    ] {
        let settings = Settings {
            version,
            custom_grey: true,
            grey_point_source: 0.0,
            ..Settings::default()
        };
        let white = version < ColorScience::V6;
        assert_eq!(encodes_to_white(&settings), white, "{version:?}");
        let prepared = prepare(&settings, &input, geometry(), &profile(), &profile()).unwrap();
        let main = &prepared.passes.last().unwrap().params;
        // flags.z, after six vectors' worth of words: image, wavelet, mask, balance,
        // modes, then flags.x and flags.y.
        let flag = u32::from_le_bytes(main[88..92].try_into().unwrap());
        assert_eq!(flag, u32::from(white), "{version:?}");
        let grey = curve(&settings).grey_source;
        assert_eq!(grey, if white { 1.0 } else { GREY_SOURCE_MIN });
    }
    // A grey source off 0 is darktable's in v3 to v5, below the floor included.
    let small = Settings {
        version: ColorScience::V5,
        custom_grey: true,
        grey_point_source: 1e-4,
        ..Settings::default()
    };
    assert!(!encodes_to_white(&small));
    assert_eq!(curve(&small).grey_source, 1e-6);
}

#[test]
fn spline_v1_and_v2_are_not_ported() {
    for spline_version in [SplineVersion::V1, SplineVersion::V2] {
        let settings = Settings {
            spline_version,
            ..Settings::default()
        };
        assert!(
            prepare(
                &settings,
                &ImageDesc::rgba(64, 48),
                geometry(),
                &profile(),
                &profile()
            )
            .is_err()
        );
    }
}

#[test]
fn darktables_scales_follow_the_image_and_the_pipe() {
    assert_eq!(scales(3908, 1.0), 8);
    assert_eq!(scales(5492, 1.0), 9);
    assert_eq!(scales(9504, 1.0), 9);
    assert_eq!(scales(3908, 0.5), 7);
    assert_eq!(scales(100, 1.0), 3);
    assert_eq!(scales(50, 1.0), 2);
    assert_eq!(scales(10, 1.0), 1);
    assert_eq!(scales(1, 1.0), 1);
    assert_eq!(scales(1 << 20, 1.0), 10);
}

#[test]
fn the_raw_defaults_are_darktables() {
    let raw = Settings::default().for_raw(0.0);
    assert_eq!(raw.black_point_source, -7.65);
    assert_eq!(raw.white_point_source, 4.56);
    // As tests 0148 and 0153 store it.
    assert_eq!(raw.output_power, 3.614_816_2);
    let biased = Settings::default().for_raw(1.0);
    assert_eq!(biased.black_point_source, -8.0 - 0.15);
    // Outside ±5 EV darktable reads no bias.
    assert_eq!(Settings::default().for_raw(6.0), raw);
}

#[test]
fn splitmix_and_xoshiro_are_darktables() {
    // splitmix32 of 1: (1 * 0x62a9d9ed799705f5), xored with itself >> 28, times
    // 0xcb24d0a5c88c35b3, the top 32 bits.
    let first = 0x62a9_d9ed_7997_05f5u64;
    let second = (first ^ (first >> 28)).wrapping_mul(0xcb24_d0a5_c88c_35b3);
    assert_eq!(splitmix32(1), (second >> 32) as u32);
    // A uniform draw is 24 bits.
    let mut state = noise_state(5, 7);
    for _ in 0..1000 {
        let u = xoshiro128plus(&mut state);
        assert!((0.0..1.0).contains(&u));
        assert_eq!(u * 16_777_216.0, (u * 16_777_216.0).floor());
    }
}

#[test]
fn darktables_pow_is_close_to_pow() {
    for k in 1..=1000 {
        let x = k as f32 / 1000.0;
        for p in [1.0, 2.5, 4.0, 6.0] {
            let exact = Real::powf(x, p);
            let approx = pow_dt(x, p);
            assert!(
                (approx - exact).abs() <= 2.5e-4 * exact.max(1e-30),
                "{x}^{p}: {approx} against {exact}"
            );
        }
    }
    assert_eq!(pow_dt(0.0, 4.0), 0.0);
    // At an integer, roundf's half away from zero leaves a fraction of 0 above zero
    // and 1 at and below it.
    assert_eq!(exp2_dt(1.0), 2.0 * 1.0000026);
    assert!((exp2_dt(0.0) - 1.0).abs() < 1e-5);
}

#[test]
fn the_directions_are_the_curves_derivatives() {
    let settings = Settings {
        latitude: 40.0,
        balance: 10.0,
        saturation: 20.0,
        shadows: CurveType::Safe,
        ..Settings::default()
    };
    let directions = directions(&settings);
    // Along the saturation, a fraction, only v7's coefficient moves, one for one.
    let saturation = directions[3];
    assert!((saturation[4][2] - 1.0).abs() < 1e-8);
    for (v, vector) in saturation.iter().enumerate() {
        for (k, value) in vector.iter().enumerate() {
            if (v, k) != (4, 2) {
                assert!(value.abs() < 1e-9, "{v} {k}: {value}");
            }
        }
    }
    // The hardness moves its own coefficient one for one.
    assert!((directions[1][4][1] - 1.0).abs() < 1e-8);
    // The contrast moves the line's slope.
    assert!(directions[0][2][3] > 0.0);
}

fn reconstruction() -> Settings {
    Settings {
        enable_highlight_reconstruction: true,
        ..Settings::default()
    }
}

#[test]
fn without_reconstruction_main_runs_alone() {
    let input = ImageDesc::rgba(64, 48);
    let prepared = prepare(
        &Settings::default(),
        &input,
        geometry(),
        &profile(),
        &profile(),
    )
    .unwrap();
    assert_eq!(prepared.passes.len(), 1);
    assert_eq!(prepared.passes[0].entry_point, "main");
    assert_eq!(prepared.scratch, vec![Scratch { bytes: 16 }; 2]);
    assert_eq!(prepared.output, input);
}

#[test]
fn the_reconstruction_has_four_passes_a_scale() {
    let input = ImageDesc::rgba(3908, 2602);
    let geometry = Geometry {
        size: 3908,
        scale: 1.0,
    };
    let prepared = prepare(&reconstruction(), &input, geometry, &profile(), &profile()).unwrap();
    let entry_points: Vec<&str> = prepared.passes.iter().map(|p| p.entry_point).collect();
    // 3 + (1 + 4 · 8) + (1 + 1 + 4 · 8 + 1) + 1.
    assert_eq!(entry_points.len(), 72);
    assert_eq!(
        entry_points[..4],
        ["hr_mask", "hr_count", "hr_inpaint", "hr_init"]
    );
    assert_eq!(
        entry_points[4..8],
        ["hr_blur_v", "hr_blur_h", "hr_blur_v", "hr_reconstruct"]
    );
    assert_eq!(entry_points[36], "hr_ratios");
    assert_eq!(entry_points[37], "hr_init");
    assert_eq!(entry_points[70], "hr_restore");
    assert_eq!(entry_points[71], "main");
    assert_eq!(prepared.passes[1].size, Some([16, 16]));
    assert_eq!(prepared.scratch.len(), 7);
    let total: u64 = prepared.scratch.iter().map(|s| s.bytes).sum();
    assert_eq!(total, 3908 * 2602 * 72 + (1 + 245 * 163) * 4);
    // No iteration, no norms.
    let none = Settings {
        high_quality_reconstruction: 0,
        ..reconstruction()
    };
    let prepared = prepare(&none, &input, geometry, &profile(), &profile()).unwrap();
    assert_eq!(prepared.passes.len(), 3 + 33 + 1);
    assert_eq!(prepared.scratch.len(), 6);
}

#[test]
fn the_scales_swap_their_buffers() {
    let prepared = prepare(
        &reconstruction(),
        &ImageDesc::rgba(640, 480),
        geometry(),
        &profile(),
        &profile(),
    )
    .unwrap();
    let bound = |pass: &Pass, binding: u32| {
        pass.bindings
            .iter()
            .find(|b| b.binding == binding)
            .map(|b| b.resource)
    };
    let blurs: Vec<&Pass> = prepared
        .passes
        .iter()
        .filter(|p| p.entry_point == "hr_blur_h")
        .collect();
    assert_eq!(bound(blurs[0], 12), Some(Resource::Scratch(BUFFER_A)));
    assert_eq!(bound(blurs[0], 13), Some(Resource::Scratch(BUFFER_B)));
    assert_eq!(bound(blurs[1], 12), Some(Resource::Scratch(BUFFER_B)));
    assert_eq!(bound(blurs[1], 13), Some(Resource::Scratch(BUFFER_A)));
}

#[test]
fn every_pass_binds_within_eight_storage_buffers() {
    let input = ImageDesc::rgba(640, 480);
    for settings in [Settings::default(), reconstruction()] {
        let prepared = prepare(&settings, &input, geometry(), &profile(), &profile()).unwrap();
        for pass in &prepared.passes {
            assert_eq!(pass.params.len(), PARAMS_SIZE);
            let storage = pass
                .bindings
                .iter()
                .filter(|b| b.resource != Resource::Uniforms)
                .count();
            assert!(storage <= 8, "{}", pass.entry_point);
            for binding in &pass.bindings {
                if let Resource::Scratch(index) = binding.resource {
                    assert!(index < prepared.scratch.len(), "{}", pass.entry_point);
                }
            }
            let writes_output = pass.bindings.iter().any(|b| b.resource == Resource::Output);
            assert_eq!(writes_output, pass.entry_point == "main");
            assert_eq!(
                pass.kind == PassKind::PerPixel,
                pass.entry_point == "main",
                "{}",
                pass.entry_point
            );
        }
        let main = prepared.passes.last().unwrap();
        let bound: Vec<u32> = main.bindings.iter().map(|b| b.binding).collect();
        assert_eq!(bound, [0, 1, 2, 11, 15]);
    }
}

#[test]
fn the_curve_reaches_only_main_and_the_reconstruction_only_its_passes() {
    let input = ImageDesc::rgba(320, 200);
    let at = |settings: &Settings| {
        prepare(settings, &input, geometry(), &profile(), &profile()).unwrap()
    };
    let base = at(&reconstruction());
    let look = at(&Settings {
        contrast: 1.4,
        saturation: 20.0,
        latitude: 30.0,
        ..reconstruction()
    });
    let threshold = at(&Settings {
        reconstruct_threshold: -1.0,
        reconstruct_bloom_vs_details: 20.0,
        noise_level: 1.0,
        ..reconstruction()
    });
    let split = |p: &Prepared| {
        (
            p.passes[..p.passes.len() - 1]
                .iter()
                .map(|pass| pass.params.clone())
                .collect::<Vec<_>>(),
            p.passes.last().unwrap().params.clone(),
        )
    };
    let (base_head, base_main) = split(&base);
    let (look_head, look_main) = split(&look);
    let (threshold_head, threshold_main) = split(&threshold);
    assert_eq!(base_head, look_head);
    assert_ne!(base_main, look_main);
    assert_ne!(base_head, threshold_head);
    assert_eq!(base_main, threshold_main);
}

#[test]
fn the_uniforms_are_laid_out_as_the_kernel_reads_them() {
    let uniforms = Uniforms {
        image: [1, 2, 3, 4],
        mask: [0.5, 0.25, 0.0, 0.0],
        luminance: [0.1, 0.2, 0.3],
        curve: [[7.0; 4]; 7],
        ..Uniforms::default()
    };
    let bytes = uniforms.to_bytes();
    assert_eq!(bytes.len(), PARAMS_SIZE);
    let word = |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
    let float = |offset: usize| f32::from_bits(word(offset));
    assert_eq!(word(12), 4);
    assert_eq!(float(32), 0.5);
    assert_eq!(float(96), 0.1);
    assert_eq!(float(108), 0.0);
    // The curve after six vectors, the luminance and four matrices.
    assert_eq!(float(16 * 19), 7.0);
}
