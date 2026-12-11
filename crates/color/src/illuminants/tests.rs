// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2024  darktable developers (ported from src/common/illuminants.h)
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

/// darktable's camera matrices for the cameras of its integration tests, rawspeed's
/// `cameras.xml` at the commit darktable pins, divided by 10000.
fn matrix(rows: [[f32; 3]; 3]) -> Mat3 {
    rows.map(|row| row.map(|v| v / 10000.0))
}

fn close(got: [f32; 2], want: [f32; 2], tolerance: f32) -> bool {
    (got[0] - want[0]).abs() < tolerance && (got[1] - want[1]).abs() < tolerance
}

/// The loci restated in `f64`, from the papers' coefficients darktable copies.
fn daylight_f64(t: f64) -> [f64; 2] {
    let x = if t <= 7000.0 {
        -4.6070e9 / t.powi(3) + 2.9678e6 / t.powi(2) + 0.09911e3 / t + 0.244063
    } else {
        -2.0064e9 / t.powi(3) + 1.9018e6 / t.powi(2) + 0.24748e3 / t + 0.237040
    };
    [x, -3.0 * x * x + 2.87 * x - 0.275]
}

fn planckian_f64(t: f64) -> [f64; 2] {
    let x = if t <= 4000.0 {
        -0.2661239e9 / t.powi(3) - 0.2343589e6 / t.powi(2) + 0.8776956e3 / t + 0.179910
    } else {
        -3.0258469e9 / t.powi(3) + 2.1070379e6 / t.powi(2) + 0.2226347e3 / t + 0.240390
    };
    let y = if t <= 2222.0 {
        -1.1063814 * x.powi(3) - 1.34811020 * x * x + 2.18555832 * x - 0.20219683
    } else if t <= 4000.0 {
        -0.9549476 * x.powi(3) - 1.37418593 * x * x + 2.09137015 * x - 0.16748867
    } else {
        3.0817580 * x.powi(3) - 5.87338670 * x * x + 3.75112997 * x - 0.37001483
    };
    [x, y]
}

#[test]
fn loci_match_their_restatement() {
    for t in [
        1667.0, 2000.0, 2222.0, 2500.0, 3927.06, 4000.0, 5003.0, 6500.0, 7000.0,
    ] {
        let [x, y] = planckian_f64(t);
        assert!(
            close(cct_to_xy_blackbody(t as f32), [x as f32, y as f32], 2e-6),
            "{t}"
        );
    }
    for t in [
        4000.0, 4422.0, 5003.0, 6500.0, 7000.0, 7001.0, 12000.0, 25000.0,
    ] {
        let [x, y] = daylight_f64(t);
        assert!(
            close(cct_to_xy_daylight(t as f32), [x as f32, y as f32], 2e-6),
            "{t}"
        );
    }
    // The spec's values: D at 5003 K, the Planckian at 3927 K.
    assert!(close(cct_to_xy_daylight(5003.0), [0.34565, 0.35860], 1e-5));
    assert!(close(cct_to_xy_blackbody(3927.0), [0.38382, 0.37878], 1e-5));
    // Outside their ranges, the markers darktable tests for.
    assert_eq!(cct_to_xy_daylight(3999.0), [0.0, -0.275]);
    assert_eq!(cct_to_xy_blackbody(1666.0), [0.0, 0.0]);
    assert_eq!(cct_to_xy_blackbody(25001.0), [0.0, 0.0]);
}

#[test]
fn standard_illuminants_fall_through_like_darktables_switch() {
    let camera = Some([0.3, 0.31]);
    let xy = |illuminant, t, camera| illuminant_to_xy(illuminant, t, 2, 4, camera);
    assert_eq!(xy(Illuminant::Pipe, 5000.0, None), Some(D50_XY));
    assert_eq!(xy(Illuminant::E, 5000.0, None), Some([1.0 / 3.0; 2]));
    assert_eq!(xy(Illuminant::A, 5000.0, None), Some(A_XY));
    assert_eq!(xy(Illuminant::F, 5000.0, None), Some(FLUORESCENT[2]));
    assert_eq!(xy(Illuminant::Led, 5000.0, None), Some(LED[4]));
    assert_eq!(
        illuminant_to_xy(Illuminant::F, 5000.0, 12, 0, None),
        None,
        "past the table"
    );
    // Daylight below 4000 K is the Planckian; the Planckian outside its range is the
    // camera's, then none.
    assert_eq!(
        xy(Illuminant::D, 3927.0, None),
        Some(cct_to_xy_blackbody(3927.0))
    );
    assert_eq!(
        xy(Illuminant::D, 6500.0, None),
        Some(cct_to_xy_daylight(6500.0))
    );
    assert_eq!(xy(Illuminant::BlackBody, 1500.0, camera), camera);
    assert_eq!(xy(Illuminant::D, 30000.0, camera), camera);
    assert_eq!(xy(Illuminant::BlackBody, 30000.0, None), None);
    assert_eq!(xy(Illuminant::Camera, 5000.0, camera), camera);
    assert_eq!(xy(Illuminant::Camera, 5000.0, None), None);
    for kept in [
        Illuminant::Custom,
        Illuminant::DetectSurfaces,
        Illuminant::DetectEdges,
    ] {
        assert_eq!(xy(kept, 5000.0, camera), None);
    }
    assert_eq!(FLUORESCENT[2], [0.40910, 0.39430]);
    assert_eq!(LED[8], [0.3781, 0.3775]);
    for illuminant in Illuminant::ALL {
        assert_eq!(
            Illuminant::from_darktable(illuminant.to_darktable()),
            Some(illuminant)
        );
    }
    assert_eq!(Illuminant::from_darktable(10), Some(Illuminant::Camera));
    assert_eq!(
        Illuminant::from_darktable(11),
        Some(Illuminant::FromWhiteBalance)
    );
    assert_eq!(Illuminant::from_darktable(12), None);
}

#[test]
fn the_pseudoinverse_of_a_square_matrix_is_its_inverse_transposed() {
    let m = matrix([
        [13426.0, -6334.0, -1177.0],
        [-4244.0, 12136.0, 2371.0],
        [-580.0, 1303.0, 5980.0],
    ]);
    let p = pseudoinverse(&m);
    // m⁻ᵀ: pᵀ m = I.
    let identity: Mat3 =
        std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| p[k][r] * m[k][c]).sum()));
    for (r, row) in identity.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            let want = if r == c { 1.0 } else { 0.0 };
            assert!((value - want).abs() < 1e-5, "{p:?}");
        }
    }
}

#[test]
fn camera_illuminants_are_darktables() {
    // darktable's own results, the x and y its defaults stored in the
    // integration tests' sidecars from these cameras' as-shot multipliers (the
    // temperature entries, at version 4's "as shot to reference", as shot with the
    // late correction): test 0174 on mire1.cr2, a
    // Canon EOS 40D, and test 0165 on mire1-xtrans.raf, a Fujifilm X-T4.
    let canon = matrix([
        [6071.0, -747.0, -856.0],
        [-7653.0, 15365.0, 2441.0],
        [-2025.0, 2553.0, 7315.0],
    ]);
    let xy = camera_illuminant_xy(&canon, [2.115234375, 1.0, 1.3984375]).unwrap();
    assert!(
        close(xy, [0.3819675147533417, 0.3699879050254822], 2e-7),
        "{xy:?}"
    );
    let fuji = matrix([
        [13426.0, -6334.0, -1177.0],
        [-4244.0, 12136.0, 2371.0],
        [-580.0, 1303.0, 5980.0],
    ]);
    let wb = [
        f32::from_le_bytes([0xea, 0xfa, 0xf4, 0x3f]),
        1.0,
        f32::from_le_bytes([0x58, 0x14, 0x0c, 0x40]),
    ];
    let xy = camera_illuminant_xy(&fuji, wb).unwrap();
    assert!(
        close(xy, [0.3892036974430084, 0.4166232645511627], 2e-7),
        "{xy:?}"
    );
    // The scale of the multipliers cancels.
    let scaled = camera_illuminant_xy(&fuji, wb.map(|v| v * 1024.0)).unwrap();
    assert!(close(scaled, xy, 1e-7));
    // No illuminant without normal multipliers.
    assert_eq!(camera_illuminant_xy(&fuji, [0.0, 1.0, 1.0]), None);
    assert_eq!(camera_illuminant_xy(&fuji, [f32::NAN, 1.0, 1.0]), None);
}

#[test]
fn only_lights_cat16_can_adapt_from_are_usable() {
    assert!(is_usable_illuminant_xy(D50_XY));
    assert!(is_usable_illuminant_xy(A_XY));
    // z negative, x negative, y zero, NaN.
    for xy in [[0.7, 0.4], [-0.01, 0.3], [0.3, 0.0], [f32::NAN, 0.3]] {
        assert!(!is_usable_illuminant_xy(xy), "{xy:?}");
    }
    // Inside x, y, z > 0 but past a CAT16 cone: deep red, its second cone negative.
    assert!(!is_usable_illuminant_xy([0.8, 0.15]));
}

#[test]
fn the_white_balance_light_follows_darktables_two_paths() {
    let fuji = matrix([
        [13426.0, -6334.0, -1177.0],
        [-4244.0, 12136.0, 2371.0],
        [-580.0, 1303.0, 5980.0],
    ]);
    let as_shot = [1.9139073, 1.0, 2.1887417];
    let d65 = crate::daylight_multipliers(&fuji);
    let d65_f32 = d65.map(|c| c as f32);
    let light = camera_illuminant_xy(&fuji, as_shot).unwrap();
    // Prepared, the applied coefficients' own light.
    let prepared = |coefficients| AppliedCoefficients {
        coefficients,
        d65,
        prepared: true,
    };
    let found = white_balance_illuminant_xy(&fuji, as_shot, &prepared(as_shot));
    assert_eq!(found, Some(light));
    // Unprepared at the camera's reference: the as-shot light, rescaled by 1.
    let unprepared = |coefficients| AppliedCoefficients {
        coefficients,
        d65,
        prepared: false,
    };
    let at_reference = white_balance_illuminant_xy(&fuji, as_shot, &unprepared(d65_f32));
    assert!(
        close(at_reference.unwrap(), light, 1e-6),
        "{at_reference:?}"
    );
    // Unprepared at the as-shot coefficients, which balanced the data already: the
    // reference's own light, D65 adapted to D50, near D50.
    let balanced = white_balance_illuminant_xy(&fuji, as_shot, &unprepared(as_shot));
    assert!(close(balanced.unwrap(), D50_XY, 2e-3), "{balanced:?}");
    // None to find from coefficients that are no numbers.
    let zero = white_balance_illuminant_xy(&fuji, as_shot, &unprepared([0.0, 1.0, 1.0]));
    assert_eq!(zero, None);
    assert_eq!(
        as_shot_illuminant_xy(&fuji, [f32::NAN, 1.0, 1.0], [1.0; 3]),
        None
    );
}

#[test]
fn temperatures_and_models_are_darktables() {
    // darktable's defaults on its integration tests' raws: the camera's
    // chromaticity, the temperature and illuminant `_check_if_close_to_daylight`
    // stored for it.
    for (xy, temperature, model) in [
        // Test 0174, mire1.cr2: below 4000 K the daylight model is the Planckian, a
        // tie that goes to daylight.
        (
            [0.3819675147533417, 0.3699879050254822],
            3927.0595703125,
            Illuminant::D,
        ),
        // Test 0146, xtransIV.raf: the daylight locus.
        (
            [0.36629632115364075, 0.3818664252758026],
            4421.984375,
            Illuminant::D,
        ),
        // Test 0095, hlrecovery.arw: the Planckian locus.
        (
            [0.3587544858455658, 0.35791802406311035],
            4555.39794921875,
            Illuminant::BlackBody,
        ),
        // Test 0165, mire1-xtrans.raf: too far from both.
        (
            [0.3892036974430084, 0.4166232645511627],
            4005.07470703125,
            Illuminant::Custom,
        ),
    ] {
        let (t, found) = closest_cct_model(xy[0], xy[1]);
        assert!((t - temperature).abs() < 0.01, "{xy:?}: {t}");
        assert_eq!(found, model, "{xy:?}");
    }
}

#[test]
fn the_reverse_lookup_finds_the_loci_temperatures() {
    for t in [1800.0, 2200.0, 2700.0, 2950.0] {
        let [x, y] = cct_to_xy_blackbody(t);
        let found = cct_reverse_lookup(x, y);
        assert!((found - t).abs() < 1.0, "{t}: {found}");
    }
    // Below 3000 K the fit is replaced by the lookup.
    let [x, y] = cct_to_xy_blackbody(2500.0);
    let (t, model) = closest_cct_model(x, y);
    assert!((t - 2500.0).abs() < 1.0, "{t}");
    assert_eq!(model, Illuminant::D, "a tie below 4000 K goes to daylight");
}

#[test]
fn darktables_uv_is_judds_scaled() {
    let [u, v] = xy_to_uv([0.3, 0.3]);
    let denominator = 12.0 * 0.3 - 1.882 * 0.3 + 2.9088;
    assert!((u - (5.5932 * 0.3 + 1.9116 * 0.3) / denominator).abs() < 1e-7);
    assert!((v - 7.8972 * 0.3 / denominator).abs() < 1e-7);
    assert_eq!(illuminant_xy_to_xyz([0.25, 0.5]), [0.5, 1.0, 0.5]);
}

/// darktable's `illuminant_xy_to_RGB`, restated in f64 with its D50 Rec709 matrix
/// (`xyz_to_srgb_transposed`): its largest channel 1, the others at least 0, D50 white,
/// incandescent light orange and a far green light's red taken to 0.
#[test]
fn an_illuminant_s_swatch_is_darktable_s() {
    const REC709: [[f64; 3]; 3] = [
        [3.1338561, -1.6168667, -0.4906146],
        [-0.9787684, 1.9161415, 0.0334540],
        [0.0719453, -0.2289914, 1.4052427],
    ];
    for xy in [D50_XY, A_XY, [0.3127, 0.329], [0.2, 0.6], [0.5, 0.3]] {
        let [x, y] = xy.map(f64::from);
        let xyz = [x / y, 1.0, (1.0 - x - y) / y];
        let rgb: [f64; 3] = std::array::from_fn(|r| (0..3).map(|c| REC709[r][c] * xyz[c]).sum());
        let largest = rgb[0].max(rgb[1]).max(rgb[2]);
        let want = rgb.map(|c| (c / largest).max(0.0));
        let got = illuminant_xy_to_rgb(xy);
        for (got, want) in got.iter().zip(want) {
            assert!(
                (f64::from(*got) - want).abs() < 1e-6,
                "{xy:?}: {got} {want}"
            );
        }
        assert_eq!(got.iter().fold(0.0_f32, |m, c| m.max(*c)), 1.0, "{xy:?}");
    }
    let white = illuminant_xy_to_rgb(D50_XY);
    assert!(white.iter().all(|c| (c - 1.0).abs() < 2e-3), "{white:?}");
    let [r, g, b] = illuminant_xy_to_rgb(A_XY);
    assert!(r == 1.0 && g < r && b < g, "{r} {g} {b}");
    assert_eq!(illuminant_xy_to_rgb([0.2, 0.6])[0], 0.0);
}
