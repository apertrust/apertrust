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

use super::*;

/// darktable's test 0018-perspective-corr, generic model, on `mire1.cr2`'s developed size.
const TEST_0018: Correction<f32> = Correction {
    rotation: 1.14,
    lensshift_v: 0.087,
    lensshift_h: -0.111,
    shear: 0.06,
    f_length_kb: 28.0,
    orthocorr: 0.0,
    aspect: 1.0,
};
const SIZE: [u32; 2] = [3908, 2602];

/// darktable's `_homography` forward as its macOS arm64 build computes it (`libashift.so`,
/// `__homography`, disassembled), entry by entry on flat arrays: `ashift.c:755-960`'s
/// steps with the zero terms of its three buffers left out, each product the build fuses
/// a `mul_add`, and the constants it folds.
fn build_homography(c: &Correction<f32>, width: i32, height: i32) -> [f32; 9] {
    let u = width as f32;
    let v = height as f32;
    // deg2radf's π / 180, folded as π · (1 / 180).
    let phi = c.rotation * f32::from_bits(0x3c8e_fa36);
    let cosi = libm::cosf(phi);
    let sini = libm::sinf(phi);
    let ascale = libm::sqrtf(c.aspect);
    // 2 (1 − orthocorr / 100 − 1), folded as orthocorr · −0.02.
    let dependence = c.orthocorr * f32::from_bits(0xbca3_d70a);
    let factor = |e: f32, along: f32, across: f32| {
        let rad = (e - 1.0) * c.f_length_kb / ((along * 7.2 / across + 7.2) * (e + 1.0));
        let alpha = libm::atanf(rad);
        let half = if alpha > 1.5 {
            0.75
        } else if alpha < -1.5 {
            -0.75
        } else {
            alpha * 0.5
        };
        let rt = libm::sinf(half);
        f32::max((rt * rt).mul_add(dependence, 1.0), 0.1)
    };
    let exppa_v = libm::expf(c.lensshift_v);
    let r_v = factor(exppa_v, v, u);
    let exppa_h = libm::expf(c.lensshift_h);
    let r_h = factor(exppa_h, u, v);

    // Steps 1 to 3: the rotation's offsets, then the swapped rotation sheared.
    let row0_offset = (v * -0.5).mul_add(cosi, (u * 0.5).mul_add(sini, v * 0.5));
    let row1_offset = (v * -0.5).mul_add(sini, -(u * 0.5 * cosi)) + u * 0.5;
    let s = c.shear;
    let a = [
        cosi.mul_add(s, -sini),
        sini.mul_add(s, cosi),
        row1_offset.mul_add(s, row0_offset),
        (-sini).mul_add(s, cosi),
        cosi.mul_add(s, sini),
        row0_offset.mul_add(s, row1_offset),
    ];

    // Step 4: the vertical lens shift.
    let shifted = (exppa_v - 1.0) * u;
    let p = shifted * 0.5 / v;
    let q = exppa_v * 2.0 / (exppa_v + 1.0);
    let k = shifted * -0.5 / (exppa_v + 1.0);
    let d = (exppa_v - 1.0) / v;
    let b = [
        exppa_v * a[0],
        exppa_v * a[1],
        exppa_v * a[2],
        a[0].mul_add(p, a[3] * q),
        a[4].mul_add(q, a[1] * p),
        k + a[5].mul_add(q, a[2] * p),
        a[0] * d,
        a[1] * d,
        a[2].mul_add(d, 1.0),
    ];

    // Step 5, the horizontal compression, its middle row first for Step 6's swap.
    let k = (1.0 - r_v) * (u * 0.5);
    let g = [
        b[6].mul_add(k, b[3] * r_v),
        b[7].mul_add(k, b[4] * r_v),
        b[8].mul_add(k, b[5] * r_v),
        b[0],
        b[1],
        b[2],
        b[6],
        b[7],
        b[8],
    ];

    // Step 7: the horizontal lens shift.
    let shifted = (exppa_h - 1.0) * v;
    let p = shifted * 0.5 / u;
    let q = (exppa_h + exppa_h) / (exppa_h + 1.0);
    let k = shifted * -0.5 / (exppa_h + 1.0);
    let d = (exppa_h - 1.0) / u;
    let h = [
        g[0] * exppa_h,
        g[1] * exppa_h,
        g[2] * exppa_h,
        g[6].mul_add(k, g[0].mul_add(p, g[3] * q)),
        g[7].mul_add(k, g[4].mul_add(q, g[1] * p)),
        g[8].mul_add(k, g[5].mul_add(q, g[2] * p)),
        g[0].mul_add(d, g[6]),
        g[1].mul_add(d, g[7]),
        g[2].mul_add(d, g[8]),
    ];

    // Steps 8 and 9: the vertical compression and the aspect.
    let k = (1.0 - r_h) * (v * 0.5);
    let m = [
        h[0] * ascale,
        h[1] * ascale,
        h[2] * ascale,
        h[6].mul_add(k, h[3] * r_h) * (1.0 / ascale),
        h[7].mul_add(k, h[4] * r_h) * (1.0 / ascale),
        h[8].mul_add(k, h[5] * r_h) * (1.0 / ascale),
        h[6],
        h[7],
        h[8],
    ];

    // Step 10: the corners as the build's loop maps them.
    let (mut umin, mut vmin) = (f32::MAX, f32::MAX);
    let mut y = 0;
    while y < height {
        let mut x = 0;
        while x < width {
            let (xf, yf) = (x as f32, y as f32);
            let po: [f32; 3] = std::array::from_fn(|r| {
                m[3 * r].mul_add(xf, m[3 * r + 1].mul_add(yf, m[3 * r + 2]))
            });
            umin = if umin < po[0] / po[2] {
                umin
            } else {
                po[0] / po[2]
            };
            vmin = if vmin < po[1] / po[2] {
                vmin
            } else {
                po[1] / po[2]
            };
            x += width - 1;
        }
        y += height - 1;
    }
    [
        (-umin).mul_add(m[6], m[0]),
        (-umin).mul_add(m[7], m[1]),
        (-umin).mul_add(m[8], m[2]),
        (-vmin).mul_add(m[6], m[3]),
        (-vmin).mul_add(m[7], m[4]),
        (-vmin).mul_add(m[8], m[5]),
        m[6],
        m[7],
        m[8],
    ]
}

/// darktable's `mat3inv` as its macOS arm64 build computes it (`libdarktable.dylib`,
/// `mat3inv_float`, disassembled): each cofactor `x − y` an `fnmsub`, `x` fused, the
/// entry's sign folded into which product is `x`, and `1 / det` in f32.
fn build_mat3inv(src: &[f32; 9]) -> Option<[f32; 9]> {
    let a = |y: usize, x: usize| src[(y - 1) * 3 + (x - 1)];
    let fnmsub = |p: f32, q: f32, r: f32, s: f32| p.mul_add(q, -(r * s));
    let b11 = fnmsub(a(2, 2), a(3, 3), a(2, 3), a(3, 2));
    let b12 = fnmsub(a(1, 3), a(3, 2), a(1, 2), a(3, 3));
    let b13 = fnmsub(a(1, 2), a(2, 3), a(1, 3), a(2, 2));
    let det = b13.mul_add(a(3, 1), b11.mul_add(a(1, 1), b12 * a(2, 1)));
    if det.abs() < 1e-7 {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([
        b11 * inv_det,
        b12 * inv_det,
        b13 * inv_det,
        fnmsub(a(2, 3), a(3, 1), a(2, 1), a(3, 3)) * inv_det,
        fnmsub(a(1, 1), a(3, 3), a(1, 3), a(3, 1)) * inv_det,
        fnmsub(a(1, 3), a(2, 1), a(1, 1), a(2, 3)) * inv_det,
        fnmsub(a(2, 1), a(3, 2), a(2, 2), a(3, 1)) * inv_det,
        fnmsub(a(1, 2), a(3, 1), a(1, 1), a(3, 2)) * inv_det,
        fnmsub(a(1, 1), a(2, 2), a(1, 2), a(2, 1)) * inv_det,
    ])
}

fn flat(m: &Matrix<f32>) -> [f32; 9] {
    std::array::from_fn(|i| m[i / 3][i % 3])
}

/// The corrections the tests sweep: test 0018's, the specific model with a long lens,
/// a strong lens dependence and an aspect, large rotations that move Step 10's corner,
/// and the soft ends of the shifts.
fn corrections() -> Vec<Correction<f32>> {
    let mut all = vec![TEST_0018];
    for rotation in [-45.0, -10.0, 0.0, 30.0, 95.0, 180.0] {
        for (lensshift_v, lensshift_h) in [(0.0, 0.0), (1.0, -1.0), (-0.7, 0.4)] {
            for (orthocorr, f_length_kb, aspect) in
                [(0.0, 28.0, 1.0), (100.0, 150.0, 1.3), (60.0, 18.0, 0.7)]
            {
                all.push(Correction {
                    rotation,
                    lensshift_v,
                    lensshift_h,
                    shear: 0.1,
                    f_length_kb,
                    orthocorr,
                    aspect,
                });
            }
        }
    }
    all
}

#[test]
fn homography_matches_the_flat_restatement_of_darktables_build() {
    for c in corrections() {
        for [width, height] in [SIZE, [2602, 3908], [640, 480]] {
            let ours = homography(&c, width, height);
            let theirs = build_homography(&c, width as i32, height as i32);
            assert_eq!(flat(&ours), theirs, "{c:?} on {width}×{height}");
            let inverse = inverse_homography(&c, width, height);
            assert_eq!(
                Some(flat(&inverse)),
                build_mat3inv(&theirs),
                "{c:?} on {width}×{height}"
            );
        }
    }
}

/// A correction on an input stage, with the forward and inverse matrices darktable's
/// macOS arm64 build gives for it, as bits by rows.
struct Built {
    correction: Correction<f32>,
    size: [u32; 2],
    forward: [[u32; 3]; 3],
    inverse: [[u32; 3]; 3],
}

/// Corrections with the matrices darktable 5.6.2's macOS arm64 build gives for them, read from
/// its own `_homography` called in `libashift.so`: test 0018's generic correction, as its
/// sidecar stores it, on `mire1.cr2`'s stage and on `mire1-xtrans.raf`'s, the specific
/// model at 38.4 mm with full lens dependence and an aspect of 1.25, and −30° alone.
const BUILD: [Built; 4] = {
    let case = Correction {
        rotation: f32::from_bits(0x3f91_eb90),
        lensshift_v: f32::from_bits(0x3db2_2d10),
        lensshift_h: f32::from_bits(0xbde3_53f8),
        shear: f32::from_bits(0x3d75_c28c),
        f_length_kb: 28.0,
        orthocorr: 0.0,
        aspect: 1.0,
    };
    let specific = Correction {
        f_length_kb: f32::from_bits(0x4219_999a),
        orthocorr: 100.0,
        aspect: 1.25,
        ..case
    };
    let rotate = Correction {
        rotation: -30.0,
        lensshift_v: 0.0,
        lensshift_h: 0.0,
        shear: 0.0,
        ..case
    };
    [
        Built {
            correction: case,
            size: SIZE,
            forward: [
                [0x3f6e_b5b3, 0x3e0e_0260, 0x361b_ffb0],
                [0x3c01_c3c1, 0x3f83_376c, 0x35c7_9620],
                [0xb7df_dc63, 0x3801_9049, 0x3f80_88e4],
            ],
            inverse: [
                [0x3f89_6de2, 0xbe14_bba6, 0xb618_5c01],
                [0xbc07_e89d, 0x3f7a_0311, 0xb5bf_879d],
                [0x37f1_7e10, 0xb80e_3252, 0x3f7e_ef5c],
            ],
        },
        Built {
            correction: case,
            size: [6348, 4162],
            forward: [
                [0x3f6e_b908, 0x3e0f_0496, 0xb6ac_ca0c],
                [0x3c0a_590b, 0x3f83_3824, 0x365a_bee8],
                [0xb789_b55d, 0x37a2_2e49, 0x3f80_892f],
            ],
            inverse: [
                [0x3f89_6ef1, 0xbe15_ca6c, 0x36c8_aeb2],
                [0xbc10_e644, 0x3f7a_071f, 0xb657_cba5],
                [0x3794_ab52, 0xb7b1_cc05, 0x3f7e_eec7],
            ],
        },
        Built {
            correction: specific,
            size: SIZE,
            forward: [
                [0x3f84_3d0e, 0x3e1d_569a, 0x3605_2150],
                [0x3bef_4864, 0x3f69_1d70, 0xb615_0ab0],
                [0xb7dd_9e06, 0x3801_a742, 0x3f80_778a],
            ],
            inverse: [
                [0x3f78_1731, 0xbe27_7226, 0xb618_d4b6],
                [0xbbfe_a793, 0x3f8c_bbd1, 0x3624_4dcc],
                [0x37d7_ff53, 0xb820_164a, 0x3f7f_11c9],
            ],
        },
        Built {
            correction: rotate,
            size: SIZE,
            forward: [
                [0x3f5d_b3d7, 0xbf00_0001, 0x44a2_9001],
                [0x3f00_0001, 0x3f5d_b3d7, 0x0000_0000],
                [0x0000_0000, 0x0000_0000, 0x3f80_0000],
            ],
            inverse: [
                [0x3f5d_b3d7, 0x3f00_0001, 0xc48c_c884],
                [0xbf00_0001, 0x3f5d_b3d7, 0x4422_9002],
                [0x0000_0000, 0x8000_0000, 0x3f80_0000],
            ],
        },
    ]
};

#[test]
fn the_homographies_are_darktables_macos_builds() {
    for Built {
        correction: c,
        size: [width, height],
        forward,
        inverse,
    } in BUILD
    {
        // Compared as values, so a zero's sign, which no position sees, is left out.
        let expected = |bits: [[u32; 3]; 3]| bits.map(|row| row.map(f32::from_bits));
        assert_eq!(
            homography(&c, width, height),
            expected(forward),
            "{c:?} on {width}×{height}"
        );
        assert_eq!(
            inverse_homography(&c, width, height),
            expected(inverse),
            "{c:?} on {width}×{height}"
        );
    }
}

#[test]
fn the_inverse_takes_points_back() {
    let forward = homography(&TEST_0018, SIZE[0], SIZE[1]);
    let inverse = inverse_homography(&TEST_0018, SIZE[0], SIZE[1]);
    for point in [[0.0, 0.0], [3907.0, 0.0], [1954.5, 1301.0], [100.0, 2601.0]] {
        let back = project(&inverse, project(&forward, point));
        for axis in 0..2 {
            assert!(
                (back[axis] - point[axis]).abs() < 1e-2,
                "{point:?}: {back:?}"
            );
        }
    }
}

#[test]
fn neutral_values_give_the_identity() {
    for (orthocorr, f_length_kb) in [(0.0, 28.0), (100.0, 300.0)] {
        let c = Correction {
            rotation: 0.0,
            lensshift_v: 0.0,
            lensshift_h: 0.0,
            shear: 0.0,
            f_length_kb,
            orthocorr,
            aspect: 1.0,
        };
        assert_eq!(homography(&c, SIZE[0], SIZE[1]), identity());
        assert_eq!(inverse_homography(&c, SIZE[0], SIZE[1]), identity());
    }
}

#[test]
fn a_singular_matrix_has_no_inverse_and_the_homography_falls_back_to_the_identity() {
    let singular = [[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 0.0, 1.0]];
    assert_eq!(mat3inv(&singular), None);
    // Just inside the guard.
    let tiny = [[1e-3, 0.0, 0.0], [0.0, 1e-3, 0.0], [0.0, 0.0, 0.09]];
    assert_eq!(mat3inv(&tiny), None);
    let small = [[1e-3, 0.0, 0.0], [0.0, 1e-3, 0.0], [0.0, 0.0, 0.11]];
    assert!(mat3inv(&small).is_some());
    // A lens shift far past its range squeezes the plane to nearly nothing: Step 4's
    // determinant is 2 e² / (e + 1), e = exp(shift).
    let folded = Correction {
        lensshift_v: -20.0,
        ..TEST_0018
    };
    let forward = homography(&folded, SIZE[0], SIZE[1]);
    assert_eq!(build_mat3inv(&flat(&forward)), None);
    assert_eq!(inverse_homography(&folded, SIZE[0], SIZE[1]), identity());
}
