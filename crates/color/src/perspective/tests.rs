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

/// darktable's `mat3mul` as its loops write it, on flat arrays.
fn dt_mat3mul(m1: &[f32; 9], m2: &[f32; 9]) -> [f32; 9] {
    let mut dest = [0.0; 9];
    for k in 0..3 {
        for i in 0..3 {
            let mut x = 0.0f32;
            for j in 0..3 {
                x += m1[3 * k + j] * m2[3 * j + i];
            }
            dest[3 * k + i] = x;
        }
    }
    dest
}

/// darktable's `mat3mulv` as its loops write it.
fn dt_mat3mulv(mat: &[f32; 9], v: &[f32; 3]) -> [f32; 3] {
    let mut dest = [0.0; 3];
    for k in 0..3 {
        let mut x = 0.0f32;
        for i in 0..3 {
            x += mat[3 * k + i] * v[i];
        }
        dest[k] = x;
    }
    dest
}

/// darktable's `_homography` forward, restated line by line from `ashift.c:755-960`
/// with its three buffers.
fn dt_homography(c: &Correction<f32>, width: i32, height: i32) -> [f32; 9] {
    let u = width as f32;
    let v = height as f32;
    let phi = c.rotation * std::f32::consts::PI / 180.0;
    let cosi = libm::cosf(phi);
    let sini = libm::sinf(phi);
    let ascale = libm::sqrtf(c.aspect);
    let f_global = c.f_length_kb;
    let horifac = 1.0 - c.orthocorr / 100.0;
    let exppa_v = libm::expf(c.lensshift_v);
    let fdb_v = f_global / (14.4 + (v / u - 1.0) * 7.2);
    let rad_v = fdb_v * (exppa_v - 1.0) / (exppa_v + 1.0);
    let alpha_v = libm::atanf(rad_v).clamp(-1.5, 1.5);
    let rt_v = libm::sinf(0.5 * alpha_v);
    let r_v = f32::max(0.1, 2.0 * (horifac - 1.0) * rt_v * rt_v + 1.0);
    let vertifac = 1.0 - c.orthocorr / 100.0;
    let exppa_h = libm::expf(c.lensshift_h);
    let fdb_h = f_global / (14.4 + (u / v - 1.0) * 7.2);
    let rad_h = fdb_h * (exppa_h - 1.0) / (exppa_h + 1.0);
    let alpha_h = libm::atanf(rad_h).clamp(-1.5, 1.5);
    let rt_h = libm::sinf(0.5 * alpha_h);
    let r_h = f32::max(0.1, 2.0 * (vertifac - 1.0) * rt_h * rt_h + 1.0);

    let mut minput = [0.0f32; 9];
    minput[1] = 1.0;
    minput[3] = 1.0;
    minput[8] = 1.0;
    let mut mwork = [0.0f32; 9];
    mwork[0] = cosi;
    mwork[1] = -sini;
    mwork[3] = sini;
    mwork[4] = cosi;
    mwork[2] = -0.5 * v * cosi + 0.5 * u * sini + 0.5 * v;
    mwork[5] = -0.5 * v * sini - 0.5 * u * cosi + 0.5 * u;
    mwork[8] = 1.0;
    let mut m = dt_mat3mul(&mwork, &minput);

    let mut mwork = [0.0f32; 9];
    mwork[0] = 1.0;
    mwork[1] = c.shear;
    mwork[4] = 1.0;
    mwork[3] = c.shear;
    mwork[8] = 1.0;
    m = dt_mat3mul(&mwork, &m);

    let mut mwork = [0.0f32; 9];
    mwork[0] = exppa_v;
    mwork[3] = 0.5 * ((exppa_v - 1.0) * u) / v;
    mwork[4] = 2.0 * exppa_v / (exppa_v + 1.0);
    mwork[5] = -0.5 * ((exppa_v - 1.0) * u) / (exppa_v + 1.0);
    mwork[6] = (exppa_v - 1.0) / v;
    mwork[8] = 1.0;
    m = dt_mat3mul(&mwork, &m);

    let mut mwork = [0.0f32; 9];
    mwork[0] = 1.0;
    mwork[4] = r_v;
    mwork[5] = 0.5 * u * (1.0 - r_v);
    mwork[8] = 1.0;
    m = dt_mat3mul(&mwork, &m);

    let mut mwork = [0.0f32; 9];
    mwork[1] = 1.0;
    mwork[3] = 1.0;
    mwork[8] = 1.0;
    m = dt_mat3mul(&mwork, &m);

    let mut mwork = [0.0f32; 9];
    mwork[0] = exppa_h;
    mwork[3] = 0.5 * ((exppa_h - 1.0) * v) / u;
    mwork[4] = 2.0 * exppa_h / (exppa_h + 1.0);
    mwork[5] = -0.5 * ((exppa_h - 1.0) * v) / (exppa_h + 1.0);
    mwork[6] = (exppa_h - 1.0) / u;
    mwork[8] = 1.0;
    m = dt_mat3mul(&mwork, &m);

    let mut mwork = [0.0f32; 9];
    mwork[0] = 1.0;
    mwork[4] = r_h;
    mwork[5] = 0.5 * v * (1.0 - r_h);
    mwork[8] = 1.0;
    m = dt_mat3mul(&mwork, &m);

    let mut mwork = [0.0f32; 9];
    mwork[0] = 1.0 * ascale;
    mwork[4] = 1.0 / ascale;
    mwork[8] = 1.0;
    m = dt_mat3mul(&mwork, &m);

    let (mut umin, mut vmin) = (f32::MAX, f32::MAX);
    let mut y = 0;
    while y < height {
        let mut x = 0;
        while x < width {
            let po = dt_mat3mulv(&m, &[x as f32, y as f32, 1.0]);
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
    let mut mwork = [0.0f32; 9];
    mwork[0] = 1.0;
    mwork[4] = 1.0;
    mwork[8] = 1.0;
    mwork[2] = -umin;
    mwork[5] = -vmin;
    dt_mat3mul(&mwork, &m)
}

/// darktable's `mat3inv` as `generate_mat3inv_body` writes it, `1.0 / det` in double.
fn dt_mat3inv(src: &[f32; 9]) -> Option<[f32; 9]> {
    let a = |y: usize, x: usize| src[(y - 1) * 3 + (x - 1)];
    let det = a(1, 1) * (a(3, 3) * a(2, 2) - a(3, 2) * a(2, 3))
        - a(2, 1) * (a(3, 3) * a(1, 2) - a(3, 2) * a(1, 3))
        + a(3, 1) * (a(2, 3) * a(1, 2) - a(2, 2) * a(1, 3));
    if f64::from(det).abs() < f64::from(1e-7f32) {
        return None;
    }
    let inv_det = (1.0f64 / f64::from(det)) as f32;
    Some([
        inv_det * (a(3, 3) * a(2, 2) - a(3, 2) * a(2, 3)),
        -inv_det * (a(3, 3) * a(1, 2) - a(3, 2) * a(1, 3)),
        inv_det * (a(2, 3) * a(1, 2) - a(2, 2) * a(1, 3)),
        -inv_det * (a(3, 3) * a(2, 1) - a(3, 1) * a(2, 3)),
        inv_det * (a(3, 3) * a(1, 1) - a(3, 1) * a(1, 3)),
        -inv_det * (a(2, 3) * a(1, 1) - a(2, 1) * a(1, 3)),
        inv_det * (a(3, 2) * a(2, 1) - a(3, 1) * a(2, 2)),
        -inv_det * (a(3, 2) * a(1, 1) - a(3, 1) * a(1, 2)),
        inv_det * (a(2, 2) * a(1, 1) - a(2, 1) * a(1, 2)),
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
fn homography_matches_darktable_step_by_step() {
    for c in corrections() {
        for [width, height] in [SIZE, [2602, 3908], [640, 480]] {
            let ours = homography(&c, width, height);
            let theirs = dt_homography(&c, width as i32, height as i32);
            assert_eq!(flat(&ours), theirs, "{c:?} on {width}×{height}");
            let inverse = inverse_homography(&c, width, height);
            assert_eq!(
                Some(flat(&inverse)),
                dt_mat3inv(&theirs),
                "{c:?} on {width}×{height}"
            );
        }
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
    assert_eq!(dt_mat3inv(&flat(&forward)), None);
    assert_eq!(inverse_homography(&folded, SIZE[0], SIZE[1]), identity());
}
