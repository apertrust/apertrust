// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (restated from src/iop/lens.cc)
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

use apertrust_plugin::Value;

use super::*;
use crate::testing::{
    X_T3_SIZE, dng_photo, dng_profiles, dng_vignette, every_profile, fine_tuned, fujifilm_photo,
    leica_q2, olympus_photo, olympus_profiles, om_1_mark_ii, panasonic_photo, panasonic_profiles,
    photo, pixel_4a, profiles, sony_photo, sony_profiles, x_t3,
};
use crate::{ALL, MODIFY_FLAGS, modify_flags_of};

/// darktable's `_interpolate_linear_spline`, restated from `lens.cc:2317-2338`.
fn dt_spline(xi: &[f32], yi: &[f32], ni: usize, x: f32) -> f32 {
    if x < xi[0] {
        return yi[0];
    }
    for i in 1..ni {
        if x >= xi[i - 1] && x <= xi[i] {
            let dx = x - xi[i - 1];
            let dy = yi[i] - yi[i - 1];
            let span = xi[i] - xi[i - 1];
            let dydx = dy / span;
            return dx.mul_add(dydx, yi[i - 1]);
        }
    }
    yi[ni - 1]
}

/// What `_init_coeffs_md_v2` fills for Fujifilm, restated line by line from
/// `lens.cc:2541-2821` in f32 over zeroed tables (the pipe data's `calloc`), with the
/// automatic scale it found.
struct Restated {
    knots_dist: [f32; 16],
    knots_vig: [f32; 16],
    cor_rgb: [[f32; 16]; 3],
    vig: [f32; 16],
    scale: f32,
}

fn dt_init_coeffs_md_v2(
    fuji: &FujifilmCorrection,
    [ft_d, ft_v, ft_r, ft_b]: [f32; 4],
    flags: u32,
    [p_width, p_height]: [u32; 2],
) -> Restated {
    let mut knots_dist = [0.0f32; 16];
    let mut knots_vig = [0.0f32; 16];
    let mut cor_rgb = [[0.0f32; 16]; 3];
    let mut vig = [0.0f32; 16];
    let mut knots_in = [0.0f32; 16];
    let mut cor_rgb_in = [0.0f32; 16];
    let mut cor_ca_r_in = [0.0f32; 16];
    let mut cor_ca_b_in = [0.0f32; 16];
    let mut j = 0;
    let mut ncin = 0;
    if fuji.knots[0] > 0.0 {
        knots_in[j] = 0.0;
        cor_rgb_in[j] = 1.0;
        cor_ca_r_in[j] = 0.0;
        cor_ca_b_in[j] = 0.0;
        knots_vig[j] = 0.0;
        vig[j] = 1.0;
        ncin += 1;
        j += 1;
    }
    for i in 0..fuji.nc as usize {
        knots_in[j] = fuji.cropf * fuji.knots[i];
        cor_rgb_in[j] = ft_d * fuji.distortion[i] / 100.0 + 1.0;
        cor_ca_r_in[j] = ft_r * fuji.ca_r[i];
        cor_ca_b_in[j] = ft_b * fuji.ca_b[i];
        knots_vig[j] = fuji.cropf * fuji.knots[i];
        vig[j] = if flags & VIGNETTING != 0 {
            1.0 - ft_v * (1.0 - fuji.vignetting[i] / 100.0)
        } else {
            1.0
        };
        ncin += 1;
        j += 1;
    }
    let nc = 16;
    for i in 0..nc {
        let rin = i as f32 / (nc - 1) as f32;
        let m = dt_spline(&knots_in, &cor_rgb_in, ncin, rin);
        knots_dist[i] = rin / m;
        if flags & DISTORTION != 0 {
            for row in &mut cor_rgb {
                row[i] = m;
            }
        } else {
            for row in &mut cor_rgb {
                row[i] = 1.0;
            }
        }
        if flags & TCA != 0 {
            let mcar = dt_spline(&knots_in, &cor_ca_r_in, ncin, rin);
            let mcab = dt_spline(&knots_in, &cor_ca_b_in, ncin, rin);
            cor_rgb[0][i] *= mcar + 1.0;
            cor_rgb[2][i] *= mcab + 1.0;
        }
    }
    let scale = dt_scale(&mut knots_dist, &mut cor_rgb, nc, [p_width, p_height]);
    Restated {
        knots_dist,
        knots_vig,
        cor_rgb,
        vig,
        scale,
    }
}

/// The end of `_init_coeffs_md_v2`, every type's, restated from `lens.cc:2783-2821`: the
/// automatic scale it finds and applies to `nc` knots.
fn dt_scale(
    knots_dist: &mut [f32; 16],
    cor_rgb: &mut [[f32; 16]; 3],
    nc: usize,
    [p_width, p_height]: [u32; 2],
) -> f32 {
    let iwd2 = 0.5 * p_width as f32;
    let iht2 = 0.5 * p_height as f32;
    // hypotf_refined, which returns hypotf.
    let r = iwd2.hypot(iht2);
    let sr = iwd2.min(iht2);
    let srr = sr / r;
    let tested = 200.0f32;
    let mut scale = 0.0f32;
    let mut i = 0.0f32;
    while i < tested {
        for row in cor_rgb.iter() {
            let x = srr + (1.0 - srr) * i / (tested - 1.0);
            let cur_scale = dt_spline(knots_dist, row, nc, x);
            scale = if scale > cur_scale { scale } else { cur_scale };
        }
        i += 1.0;
    }
    for i in 0..nc {
        knots_dist[i] *= scale;
        for row in cor_rgb.iter_mut() {
            row[i] /= scale;
        }
    }
    scale
}

/// What `_init_coeffs_md_v2` fills for Sony, restated line by line from
/// `lens.cc:2510-2540` and `2783-2821` in f32 over zeroed tables.
fn dt_init_coeffs_md_v2_sony(
    sony: &SonyCorrection,
    [ft_d, ft_v, ft_r, ft_b]: [f32; 4],
    flags: u32,
    size: [u32; 2],
) -> Restated {
    let mut knots_dist = [0.0f32; 16];
    let mut knots_vig = [0.0f32; 16];
    let mut cor_rgb = [[0.0f32; 16]; 3];
    let mut vig = [0.0f32; 16];
    let nc = sony.nc as usize;
    for i in 0..nc {
        let knot = (i as f64 + 0.5) as f32 / (nc as i32 - 1) as f32;
        knots_dist[i] = knot;
        knots_vig[i] = knot;
        let d = if flags & DISTORTION != 0 {
            ft_d * f32::from(sony.distortion[i]) * 2f32.powf(-14.0) + 1.0
        } else {
            1.0
        };
        for row in &mut cor_rgb {
            row[i] = d;
        }
        if flags & TCA != 0 {
            cor_rgb[0][i] *= ft_r * f32::from(sony.ca_r[i]) * 2f32.powf(-21.0) + 1.0;
            cor_rgb[2][i] *= ft_b * f32::from(sony.ca_b[i]) * 2f32.powf(-21.0) + 1.0;
        }
        vig[i] = if flags & VIGNETTING != 0 {
            2f32.powf(
                0.5 - 2f32.powf(ft_v * f32::from(sony.vignetting[i]) * 2f32.powf(-13.0) - 1.0),
            )
        } else {
            1.0
        };
    }
    let scale = dt_scale(&mut knots_dist, &mut cor_rgb, nc, size);
    Restated {
        knots_dist,
        knots_vig,
        cor_rgb,
        vig,
        scale,
    }
}

/// What `_init_coeffs_md_v2` fills for a DNG, restated line by line from
/// `lens.cc:2623-2662` and `2783-2821` in f32 over zeroed tables.
fn dt_init_coeffs_md_v2_dng(
    dng: &DngCorrection,
    [ft_d, ft_v, _, _]: [f32; 4],
    flags: u32,
    size: [u32; 2],
) -> Restated {
    let mut knots_dist = [0.0f32; 16];
    let mut knots_vig = [0.0f32; 16];
    let mut cor_rgb = [[0.0f32; 16]; 3];
    let mut vig = [0.0f32; 16];
    let nc = 16;
    for i in 0..nc {
        let r = i as f32 / (nc - 1) as f32;
        knots_dist[i] = r;
        knots_vig[i] = r;
        cor_rgb[0][i] = 1.0;
        cor_rgb[1][i] = 1.0;
        cor_rgb[2][i] = 1.0;
        vig[i] = 1.0;
        let pw2 = r.powf(2.0);
        let pw4 = r.powf(4.0);
        let pw6 = r.powf(6.0);
        if dng.has_warp && flags & (DISTORTION | TCA) != 0 {
            for (row, k) in cor_rgb.iter_mut().zip(&dng.cwarp).take(dng.planes as usize) {
                let r_cor = k[0] + k[1] * pw2 + k[2] * pw4 + k[3] * pw6;
                row[i] = ft_d * (r_cor - 1.0) + 1.0;
            }
            if dng.planes == 1 {
                cor_rgb[1][i] = cor_rgb[0][i];
                cor_rgb[2][i] = cor_rgb[0][i];
            }
        }
        if dng.has_vignette && flags & VIGNETTING != 0 {
            let dvig = dng.cvig[0] * pw2
                + dng.cvig[1] * pw4
                + dng.cvig[2] * pw6
                + dng.cvig[3] * r.powf(8.0)
                + dng.cvig[4] * r.powf(10.0);
            vig[i] = 1.0 / (1.0 + ft_v * dvig);
        }
    }
    let scale = dt_scale(&mut knots_dist, &mut cor_rgb, nc, size);
    Restated {
        knots_dist,
        knots_vig,
        cor_rgb,
        vig,
        scale,
    }
}

/// What `_init_coeffs_md_v2` fills for Olympus, restated line by line from
/// `lens.cc:2668-2733` and `2783-2821` in f32 over zeroed tables.
fn dt_init_coeffs_md_v2_olympus(
    olympus: &OlympusCorrection,
    [ft_d, _, ft_r, ft_b]: [f32; 4],
    flags: u32,
    size: [u32; 2],
) -> Restated {
    let (mut drs, mut dk2, mut dk4, mut dk6) = (1.0f32, 0.0f32, 0.0f32, 0.0f32);
    if olympus.has_dist {
        drs = olympus.dist[3];
        dk2 = olympus.dist[0];
        dk4 = olympus.dist[1];
        dk6 = olympus.dist[2];
    }
    let [mut car0, mut car2, mut car4, mut cab0, mut cab2, mut cab4] = [0.0f32; 6];
    if olympus.has_ca {
        car0 = olympus.ca[0];
        car2 = olympus.ca[1];
        car4 = olympus.ca[2];
        cab0 = olympus.ca[3];
        cab2 = olympus.ca[4];
        cab4 = olympus.ca[5];
    }
    let mut knots_dist = [0.0f32; 16];
    let mut knots_vig = [0.0f32; 16];
    let mut cor_rgb = [[0.0f32; 16]; 3];
    let mut vig = [0.0f32; 16];
    let nc = 16;
    for i in 0..nc {
        let r = i as f32 / (nc - 1) as f32;
        knots_dist[i] = r;
        knots_vig[i] = r;
        if flags & DISTORTION != 0 {
            let rs2 = (r * drs).powf(2.0);
            let r_cor = drs * (1.0 + rs2 * (dk2 + rs2 * (dk4 + rs2 * dk6)));
            for row in &mut cor_rgb {
                row[i] = ft_d * (r_cor - 1.0) + 1.0;
            }
        } else {
            for row in &mut cor_rgb {
                row[i] = 1.0;
            }
        }
        if flags & TCA != 0 {
            let rd = cor_rgb[1][i] * r;
            let rd2 = rd.powf(2.0);
            if r > 0.0 {
                cor_rgb[0][i] += ft_r * rd * (car0 + rd2 * (car2 + rd2 * car4)) / r;
                cor_rgb[2][i] += ft_b * rd * (cab0 + rd2 * (cab2 + rd2 * cab4)) / r;
            }
        }
        vig[i] = 1.0;
    }
    let scale = dt_scale(&mut knots_dist, &mut cor_rgb, nc, size);
    Restated {
        knots_dist,
        knots_vig,
        cor_rgb,
        vig,
        scale,
    }
}

/// What `_init_coeffs_md_v2` fills for Panasonic, restated line by line from
/// `lens.cc:2735-2781` and `2783-2821` in f32 over zeroed tables.
fn dt_init_coeffs_md_v2_panasonic(
    panasonic: &PanasonicCorrection,
    [ft_d, _, _, _]: [f32; 4],
    flags: u32,
    size: [u32; 2],
) -> Restated {
    let a = panasonic.a;
    let b = panasonic.b;
    let c = panasonic.c;
    let sc = panasonic.scale;
    let mut knots_dist = [0.0f32; 16];
    let mut knots_vig = [0.0f32; 16];
    let mut cor_rgb = [[0.0f32; 16]; 3];
    let mut vig = [0.0f32; 16];
    let nc = 16;
    for i in 0..nc {
        let r = i as f32 / (nc - 1) as f32;
        knots_dist[i] = r;
        knots_vig[i] = r;
        if flags & DISTORTION != 0 {
            let mut rd = r;
            for _k in 0..2 {
                let rd2 = rd * rd;
                let rd4 = rd2 * rd2;
                let rd6 = rd4 * rd2;
                let f = 1.0f32 + sc * (a * rd2 + b * rd4 + c * rd6);
                rd = if f > 1e-6f32 { r / f } else { r };
            }
            let dr = if r > 0.0f32 { rd / r } else { 1.0f32 };
            let fine = ft_d * (dr - 1.0f32) + 1.0f32;
            for row in &mut cor_rgb {
                row[i] = fine;
            }
        } else {
            for row in &mut cor_rgb {
                row[i] = 1.0;
            }
        }
        vig[i] = 1.0;
    }
    let scale = dt_scale(&mut knots_dist, &mut cor_rgb, nc, size);
    Restated {
        knots_dist,
        knots_vig,
        cor_rgb,
        vig,
        scale,
    }
}

/// The fine-tune sets the sweeps take: darktable's defaults, none, twice, test
/// `lens-fuji-finetune`'s, and each alone.
const FINE: [[f32; 4]; 7] = [
    [1.0; 4],
    [0.0; 4],
    [2.0; 4],
    [1.5, 0.5, 2.0, 0.5],
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 2.0, 0.0],
    [0.0, 1.3, 0.0, 0.7],
];

/// Developed sizes: the X-T3's, the X-T5's, a portrait one and a small one.
const SIZES: [[u32; 2]; 4] = [X_T3_SIZE, [7728, 5152], [4160, 6240], [600, 401]];

#[test]
fn fujifilms_tables_are_darktables_to_the_bit() {
    for (name, fuji) in profiles() {
        for size in SIZES {
            let image = fujifilm_photo(size, &fuji);
            for fine in FINE {
                for (flags, bits) in MODIFY_FLAG_BITS.iter().enumerate() {
                    let params = fine_tuned(fine, 1.0, flags as u32);
                    let committed = commit(&params, &image).unwrap();
                    let dt = dt_init_coeffs_md_v2(&fuji, fine, *bits, size);
                    let case = format!("{name}, {size:?}, {fine:?}, {}", MODIFY_FLAGS[flags]);
                    let s = &committed.splines;
                    assert_eq!(s.nc, 16, "{case}");
                    assert_eq!(s.knots_dist, dt.knots_dist, "{case}");
                    assert_eq!(s.cor_rgb, dt.cor_rgb, "{case}");
                    assert_eq!(s.knots_vig, dt.knots_vig, "{case}");
                    assert_eq!(s.vig, dt.vig, "{case}");
                    assert_eq!(committed.flags, *bits, "{case}");
                }
            }
        }
    }
}

#[test]
fn sonys_tables_are_darktables_to_the_bit() {
    for (name, sony) in sony_profiles() {
        for size in SIZES {
            let image = sony_photo(size, &sony);
            for fine in FINE {
                for (flags, bits) in MODIFY_FLAG_BITS.iter().enumerate() {
                    let params = fine_tuned(fine, 1.0, flags as u32);
                    let committed = commit(&params, &image).unwrap();
                    let dt = dt_init_coeffs_md_v2_sony(&sony, fine, *bits, size);
                    let case = format!("{name}, {size:?}, {fine:?}, {}", MODIFY_FLAGS[flags]);
                    let s = &committed.splines;
                    assert_eq!(s.nc, sony.nc as usize, "{case}");
                    assert_eq!(s.knots_dist, dt.knots_dist, "{case}");
                    assert_eq!(s.cor_rgb, dt.cor_rgb, "{case}");
                    assert_eq!(s.knots_vig, dt.knots_vig, "{case}");
                    assert_eq!(s.vig, dt.vig, "{case}");
                    assert_eq!(committed.flags, *bits, "{case}");
                }
            }
        }
    }
}

/// Every DNG profile the tables are swept over: the corpus's and the vignette's, the
/// Pixel 4a's identity, a FixVignetteRadial alone, and the Q2's planes with it.
fn every_dng() -> Vec<(&'static str, DngCorrection)> {
    let vignette_alone = DngCorrection {
        has_warp: false,
        ..dng_vignette()
    };
    let q2_vignette = DngCorrection {
        cvig: dng_vignette().cvig,
        has_vignette: true,
        ..leica_q2()
    };
    let mut every = dng_profiles().to_vec();
    every.extend([
        ("Pixel 4a", pixel_4a()),
        ("a FixVignetteRadial alone", vignette_alone),
        ("Leica Q2 with a vignette", q2_vignette),
    ]);
    every
}

#[test]
fn dngs_tables_are_darktables_to_the_bit() {
    for (name, dng) in every_dng() {
        for size in SIZES {
            let image = dng_photo(size, &dng);
            for fine in FINE {
                for (flags, bits) in MODIFY_FLAG_BITS.iter().enumerate() {
                    let params = fine_tuned(fine, 1.0, flags as u32);
                    let committed = commit(&params, &image).unwrap();
                    let dt = dt_init_coeffs_md_v2_dng(&dng, fine, *bits, size);
                    let case = format!("{name}, {size:?}, {fine:?}, {}", MODIFY_FLAGS[flags]);
                    let s = &committed.splines;
                    assert_eq!(s.nc, 16, "{case}");
                    assert_eq!(s.knots_dist, dt.knots_dist, "{case}");
                    assert_eq!(s.cor_rgb, dt.cor_rgb, "{case}");
                    assert_eq!(s.knots_vig, dt.knots_vig, "{case}");
                    assert_eq!(s.vig, dt.vig, "{case}");
                    assert_eq!(committed.flags, *bits, "{case}");
                }
            }
        }
    }
}

/// A DNG's tables at darktable's defaults, worked by hand: the Q2's green at the corner
/// kr0 + kr1 + kr2 + kr3 before the automatic scale, which is green's largest value, at
/// the shorter edge's midpoint; red and blue apart from it, its chromatic aberration,
/// whatever the TCA fine-tunes; and the vignette's brightness 1 / (1 + Σk) at the corner.
#[test]
fn dngs_tables_are_the_specs() {
    let q2 = leica_q2();
    let image = dng_photo(X_T3_SIZE, &q2);
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let dt = dt_init_coeffs_md_v2_dng(&q2, [1.0; 4], 7, X_T3_SIZE);
    let s = &committed.splines;
    let corner: f32 = q2.cwarp[1][..4].iter().sum();
    assert!((corner - 0.9088).abs() < 1e-4, "{corner}");
    assert!((s.cor_rgb[1][15] * dt.scale - corner).abs() < 1e-6);
    // Barrel distortion: the spline falls with the radius, so its largest value lies at
    // the shorter edge's midpoint, 0.555 of the half-diagonal on a 3:2 photo.
    let at_edge = 1.0 + q2.cwarp[1][1] * 0.555f32.powi(2) - 0.0985 * 0.555f32.powi(4);
    assert!(
        (dt.scale - at_edge).abs() < 2e-3,
        "{} against {at_edge}",
        dt.scale
    );
    // At the corner red's and blue's planes reach about 2e-4 further out than green's.
    for c in [0, 2] {
        let apart = s.cor_rgb[c][15] / s.cor_rgb[1][15] - 1.0;
        assert!(apart > 1e-4 && apart < 3e-4, "{c}: {apart}");
    }
    assert!(s.vig.iter().all(|&value| value == 1.0));
    // The TCA fine-tunes are not read.
    let tca_off = commit(&fine_tuned([1.0, 1.0, 0.0, 2.0], 1.0, ALL), &image).unwrap();
    assert_eq!(tca_off.splines, committed.splines);
    assert_eq!(
        committed.tangents[2],
        Splines {
            nc: 16,
            ..Splines::zero()
        }
    );
    assert_eq!(
        committed.tangents[3],
        Splines {
            nc: 16,
            ..Splines::zero()
        }
    );
    // TCA alone applies the whole warp, as distortion does.
    let tca = commit(&fine_tuned([1.0; 4], 1.0, modify_flags_of(TCA)), &image).unwrap();
    assert_eq!(tca.splines.cor_rgb, committed.splines.cor_rgb);
    assert_eq!(tca.corrections_done(), TCA);

    let vignette = dng_vignette();
    let image = dng_photo(X_T3_SIZE, &vignette);
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let s = &committed.splines;
    let gain: f32 = 1.0 + vignette.cvig.iter().sum::<f32>();
    assert!((1.0 / s.vig[15] - gain).abs() < 1e-5, "{}", 1.0 / s.vig[15]);
    assert_eq!(s.vig[0], 1.0);
    // One plane for all three.
    assert_eq!(s.cor_rgb[0], s.cor_rgb[1]);
    assert_eq!(s.cor_rgb[2], s.cor_rgb[1]);
    assert_eq!(committed.corrections_done(), DISTORTION | VIGNETTING);
}

/// The Pixel 4a's warp is the identity: every table 1 at the automatic scale 1, whatever
/// the fine-tunes and flags, so the render copies its input and the geometry is left out.
#[test]
fn the_pixel_4a_s_identity_corrects_nothing() {
    let image = dng_photo(X_T3_SIZE, &pixel_4a());
    for fine in FINE {
        for flags in 0..MODIFY_FLAGS.len() as u32 {
            let params = fine_tuned(fine, 1.0, flags);
            let committed = commit(&params, &image).unwrap();
            let case = format!("{fine:?}, {}", MODIFY_FLAGS[flags as usize]);
            assert!(
                committed
                    .splines
                    .cor_rgb
                    .iter()
                    .flatten()
                    .all(|&v| v == 1.0),
                "{case}"
            );
            assert!(committed.is_identity(), "{case}");
            assert_eq!(committed.corrections_done(), 0, "{case}");
            assert!(crate::geometry(&params, &image).is_none(), "{case}");
        }
    }
}

/// Every Olympus profile the tables are swept over: the corpus's two, and the OM-1 Mark
/// II's chromatic aberration alone, its distortion "0 0 0 1", and its distortion alone.
fn every_olympus() -> Vec<(&'static str, OlympusCorrection)> {
    let ca_alone = OlympusCorrection {
        has_dist: false,
        dist: [0.0, 0.0, 0.0, 1.0],
        ..om_1_mark_ii()
    };
    let dist_alone = OlympusCorrection {
        has_ca: false,
        ca: [0.0; 6],
        ..om_1_mark_ii()
    };
    let mut every = olympus_profiles().to_vec();
    every.extend([
        ("OM-1 Mark II's chromatic aberration alone", ca_alone),
        ("OM-1 Mark II's distortion alone", dist_alone),
    ]);
    every
}

#[test]
fn olympus_tables_are_darktables_to_the_bit() {
    for (name, olympus) in every_olympus() {
        for size in SIZES {
            let image = olympus_photo(size, &olympus);
            for fine in FINE {
                for (flags, bits) in MODIFY_FLAG_BITS.iter().enumerate() {
                    let params = fine_tuned(fine, 1.0, flags as u32);
                    let committed = commit(&params, &image).unwrap();
                    let dt = dt_init_coeffs_md_v2_olympus(&olympus, fine, *bits, size);
                    let case = format!("{name}, {size:?}, {fine:?}, {}", MODIFY_FLAGS[flags]);
                    let s = &committed.splines;
                    assert_eq!(s.nc, 16, "{case}");
                    assert_eq!(s.knots_dist, dt.knots_dist, "{case}");
                    assert_eq!(s.cor_rgb, dt.cor_rgb, "{case}");
                    assert_eq!(s.knots_vig, dt.knots_vig, "{case}");
                    assert_eq!(s.vig, dt.vig, "{case}");
                    assert_eq!(committed.flags, *bits, "{case}");
                }
            }
        }
    }
}

/// Olympus's tables at darktable's defaults, worked by hand: the OM-1 Mark II's green at
/// the corner 1 + dk2 + dk4 + dk6 before the automatic scale, its radius 1; red's input
/// radius at the corner `Rin · (1 + car0 + car2 Rin² + car4 Rin⁴)`, blue's likewise; no
/// vignetting, so its fine-tune changes nothing and its slot is 0; and the TCA fine-tunes
/// moving red and blue alone.
#[test]
fn olympus_tables_are_the_specs() {
    let om_1 = om_1_mark_ii();
    let image = olympus_photo(X_T3_SIZE, &om_1);
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let dt = dt_init_coeffs_md_v2_olympus(&om_1, [1.0; 4], 7, X_T3_SIZE);
    let s = &committed.splines;
    let [dk2, dk4, dk6, _] = om_1.dist;
    let corner = 1.0 + dk2 + dk4 + dk6;
    assert!((corner - 0.98799).abs() < 1e-5, "{corner}");
    assert!((s.cor_rgb[1][15] * dt.scale - corner).abs() < 1e-6);
    // Barrel distortion: the spline falls with the radius, so the automatic scale is its
    // value at the shorter edge's midpoint, 0.555 of the half-diagonal on a 3:2 photo.
    let at_edge = {
        let r2 = 0.555f32 * 0.555;
        1.0 + r2 * (dk2 + r2 * (dk4 + r2 * dk6))
    };
    assert!(
        (dt.scale - at_edge).abs() < 1e-3,
        "{} against {at_edge}",
        dt.scale
    );
    let [car0, car2, car4, cab0, cab2, cab4] = om_1.ca;
    for (c, [k0, k2, k4]) in [(0, [car0, car2, car4]), (2, [cab0, cab2, cab4])] {
        let rd = corner;
        let expected = rd * (1.0 + k0 + rd * rd * (k2 + rd * rd * k4));
        assert!(
            (s.cor_rgb[c][15] * dt.scale - expected).abs() < 1e-6,
            "{c}: {} against {expected}",
            s.cor_rgb[c][15] * dt.scale
        );
    }
    assert!(s.vig.iter().all(|&value| value == 1.0));
    assert_eq!(committed.corrections_done(), DISTORTION | TCA);
    // The vignetting's fine-tune is not read.
    let no_vignetting = commit(&fine_tuned([1.0, 0.0, 1.0, 1.0], 1.0, ALL), &image).unwrap();
    assert_eq!(no_vignetting.splines, committed.splines);
    assert_eq!(
        committed.tangents[1],
        Splines {
            nc: 16,
            ..Splines::zero()
        }
    );
    // Without the TCA fine-tunes the three channels' tables are equal, and the centre's
    // entry is the same in all three whatever they are, as darktable adds nothing at r = 0.
    let tca_off = commit(&fine_tuned([1.0, 1.0, 0.0, 0.0], 1.0, ALL), &image).unwrap();
    let t = &tca_off.splines;
    assert_eq!(t.cor_rgb[0], t.cor_rgb[1]);
    assert_eq!(t.cor_rgb[2], t.cor_rgb[1]);
    assert_eq!(tca_off.corrections_done(), DISTORTION);
    assert_eq!(s.cor_rgb[0][0], s.cor_rgb[1][0]);
    assert_eq!(s.cor_rgb[2][0], s.cor_rgb[1][0]);

    // The E-M1 Mark III's corner radius 0.98977 scales its whole table.
    let e_m1 = crate::testing::e_m1_mark_iii();
    let dt = dt_init_coeffs_md_v2_olympus(&e_m1, [1.0; 4], 7, X_T3_SIZE);
    let committed = commit(
        &fine_tuned([1.0; 4], 1.0, ALL),
        &olympus_photo(X_T3_SIZE, &e_m1),
    );
    let s = &committed.unwrap().splines;
    assert_eq!(s.cor_rgb[1][0] * dt.scale, e_m1.dist[3]);
}

#[test]
fn panasonic_tables_are_darktables_to_the_bit() {
    for (name, panasonic) in panasonic_profiles() {
        for size in SIZES {
            let image = panasonic_photo(size, &panasonic);
            for fine in FINE {
                for (flags, bits) in MODIFY_FLAG_BITS.iter().enumerate() {
                    let params = fine_tuned(fine, 1.0, flags as u32);
                    let committed = commit(&params, &image).unwrap();
                    let dt = dt_init_coeffs_md_v2_panasonic(&panasonic, fine, *bits, size);
                    let case = format!("{name}, {size:?}, {fine:?}, {}", MODIFY_FLAGS[flags]);
                    let s = &committed.splines;
                    assert_eq!(s.nc, 16, "{case}");
                    assert_eq!(s.knots_dist, dt.knots_dist, "{case}");
                    assert_eq!(s.cor_rgb, dt.cor_rgb, "{case}");
                    assert_eq!(s.knots_vig, dt.knots_vig, "{case}");
                    assert_eq!(s.vig, dt.vig, "{case}");
                    assert_eq!(committed.flags, *bits, "{case}");
                }
            }
        }
    }
}

/// Panasonic's tables at darktable's defaults, worked by hand: the GH6's input radius at
/// the corner solves `Rd · f(Rd) = 1` to within the two fixed-point steps' error, `f(Rd) =
/// 1 + scale (a Rd² + b Rd⁴ + c Rd⁶)`; barrel distortion, so the automatic scale is the
/// table's value at the shorter edge's midpoint, and the S5M2's pincushion its value at
/// the corner; the three channels' tables equal, no vignetting, and the vignetting's and
/// TCA's fine-tunes, whose slots are 0, changing nothing.
#[test]
fn panasonic_tables_are_the_specs() {
    let gh6 = crate::testing::dc_gh6();
    let image = panasonic_photo(X_T3_SIZE, &gh6);
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let dt = dt_init_coeffs_md_v2_panasonic(&gh6, [1.0; 4], 7, X_T3_SIZE);
    let s = &committed.splines;
    let f = |rd: f32| {
        let rd2 = rd * rd;
        1.0 + gh6.scale * (gh6.a * rd2 + gh6.b * rd2 * rd2 + gh6.c * rd2 * rd2 * rd2)
    };
    assert!((f(1.0) - 1.0153).abs() < 1e-4, "{}", f(1.0));
    let corner = s.cor_rgb[1][15] * dt.scale;
    assert!((corner * f(corner) - 1.0).abs() < 1e-5, "{corner}");
    assert!(corner < 1.0 / f(1.0) + 1e-3 && corner > 1.0 / f(1.0) - 1e-3);
    let at_edge = {
        let srr = 4160.0f32 / 6240.0f32.hypot(4160.0);
        dt_spline(
            &dt.knots_dist.map(|k| k / dt.scale),
            &s.cor_rgb[1].map(|v| v * dt.scale),
            16,
            srr,
        )
    };
    assert!(
        (dt.scale - at_edge).abs() < 1e-6,
        "{} against {at_edge}",
        dt.scale
    );
    assert_eq!(s.cor_rgb[0], s.cor_rgb[1]);
    assert_eq!(s.cor_rgb[2], s.cor_rgb[1]);
    assert!(s.vig.iter().all(|&value| value == 1.0));
    assert_eq!(committed.corrections_done(), DISTORTION);
    for fine in [[1.0, 0.0, 0.0, 0.0], [1.0, 2.0, 0.5, 2.0]] {
        let other = commit(&fine_tuned(fine, 1.0, ALL), &image).unwrap();
        assert_eq!(other.splines, committed.splines, "{fine:?}");
    }
    for slot in 1..SLOTS {
        assert_eq!(
            committed.tangents[slot],
            Splines {
                nc: 16,
                ..Splines::zero()
            },
            "{slot}"
        );
    }

    // The S5M2's pincushion: the table rises to the corner, where the automatic scale is
    // its value.
    let s5m2 = crate::testing::dc_s5m2();
    let dt = dt_init_coeffs_md_v2_panasonic(&s5m2, [1.0; 4], 7, X_T3_SIZE);
    let committed = commit(
        &fine_tuned([1.0; 4], 1.0, ALL),
        &panasonic_photo(X_T3_SIZE, &s5m2),
    )
    .unwrap();
    let corner = committed.splines.cor_rgb[1][15];
    assert!((corner - 1.0).abs() < 1e-6, "{corner}");
    assert!(dt.scale > 1.0, "{}", dt.scale);
}

/// Sony's tables at darktable's defaults, worked by hand: the ILCE-7RM5's last knot, 15.5
/// fifteenths of the half-diagonal, scaled by the automatic scale, its vignetting
/// 2^(0.5 − 2^(13312 / 8192 − 1)), and the ILCE-6400's distortion of 2156 · 2⁻¹⁴ at its
/// last knot, 10.5 tenths.
#[test]
fn sonys_tables_are_the_specs() {
    let image = sony_photo(X_T3_SIZE, &crate::testing::ilce_7rm5());
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let s = &committed.splines;
    assert_eq!(s.nc, 16);
    assert_eq!(s.knots_vig[0], 0.5 / 15.0);
    assert_eq!(s.knots_vig[15], 15.5 / 15.0);
    let brightness = 2f32.powf(0.5 - 2f32.powf(0.625));
    assert!((s.vig[15] - brightness).abs() < 1e-7, "{}", s.vig[15]);
    assert!((1.0 / s.vig[15] - 2.06).abs() < 5e-3, "{}", 1.0 / s.vig[15]);
    assert_eq!(s.vig[0], 2f32.powf(0.5 - 0.5));

    let image = sony_photo(X_T3_SIZE, &crate::testing::ilce_6400());
    let committed = commit(&fine_tuned([1.0, 1.0, 0.0, 0.0], 1.0, ALL), &image).unwrap();
    let s = &committed.splines;
    assert_eq!(s.nc, 11);
    // Green over its first entry is the distortion over the first knot's, whatever the
    // automatic scale.
    let ratio = s.cor_rgb[1][10] / s.cor_rgb[1][0];
    let expected = (2156.0 / 16384.0 + 1.0) / (29.0 / 16384.0 + 1.0);
    assert!(
        (ratio - expected).abs() < 1e-6,
        "{ratio} against {expected}"
    );
    // The automatic scale is the spline's largest value from the shorter edge's midpoint
    // to the corner, about 1.116 at the corner, where the distortion is strongest. Scaled
    // by it, the output's corner samples the input inside the corner.
    let dt = dt_init_coeffs_md_v2_sony(
        &crate::testing::ilce_6400(),
        [1.0, 1.0, 0.0, 0.0],
        6,
        X_T3_SIZE,
    );
    assert!((dt.scale - 1.116).abs() < 1e-3, "{}", dt.scale);
    let corner = s.distortion(1, 1.0);
    assert!(corner < 1.0 && corner > 0.95, "{corner}");
    // Past the knots the tables are darktable's zeros.
    assert!(s.cor_rgb.iter().all(|row| row[11..] == [0.0; 5]));
    assert_eq!(s.vig[11..], [0.0; 5]);
}

#[test]
fn sony_with_fewer_than_two_knots_corrects_nothing() {
    // darktable copies the image for none; for one its knot is 0.5 / 0, infinite, so its
    // splines give their first value everywhere. Both correct nothing here.
    for nc in [0, 1] {
        let mut sony = crate::testing::ilce_6400();
        sony.nc = nc;
        let image = sony_photo(X_T3_SIZE, &sony);
        let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
        assert_eq!(committed.splines.nc, 0, "{nc}");
        assert!(committed.is_identity(), "{nc}");
        assert_eq!(committed.corrections_done(), 0, "{nc}");
    }
}

#[test]
fn the_x_t3s_automatic_scale_is_the_specs() {
    // `docs/ports/lens.md`, The automatic scale: 0.96804, the output corner sampling
    // green at input radius 0.9528 and red and blue within 3e-4 of it, the vignetting
    // gain 1.93 at the input's corner.
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let dt = dt_init_coeffs_md_v2(&x_t3(), [1.0; 4], MODIFY_FLAG_BITS[ALL as usize], X_T3_SIZE);
    assert!((dt.scale - 0.96804).abs() < 5e-6, "{}", dt.scale);
    let s = &committed.splines;
    let green = s.distortion(1, 1.0);
    assert!((green - 0.9528).abs() < 5e-5, "{green}");
    for c in [0, 2] {
        assert!((s.distortion(c, 1.0) - green).abs() < 3e-4);
    }
    let gain = 1.0 / s.vignetting(1.0);
    assert!((gain - 1.93).abs() < 5e-3, "{gain}");
}

#[test]
fn fine_tunes_of_0_give_tables_of_1() {
    for (name, fuji) in profiles() {
        let image = fujifilm_photo(X_T3_SIZE, &fuji);
        let committed = commit(&fine_tuned([0.0; 4], 1.0, ALL), &image).unwrap();
        let s = &committed.splines;
        for row in &s.cor_rgb {
            assert!(row.iter().all(|&value| value == 1.0), "{name}");
        }
        // The vignetting's knots it has read 1; past them darktable's zeroed table.
        let knots = fuji.nc as usize + usize::from(fuji.knots[0] > 0.0);
        assert!(s.vig[..knots].iter().all(|&value| value == 1.0), "{name}");
        assert!(s.vig[knots..].iter().all(|&value| value == 0.0), "{name}");
        assert!(committed.keeps_positions(), "{name}");
        assert!(!committed.keeps_brightness(), "{name}");
    }
}

#[test]
fn sonys_dngs_olympus_and_panasonic_fine_tunes_of_0_give_tables_of_1() {
    let sony = sony_profiles()
        .into_iter()
        .map(|(name, sony)| (name, LensCorrection::Sony(sony)));
    let dng = every_dng()
        .into_iter()
        .map(|(name, dng)| (name, LensCorrection::Dng(dng)));
    let olympus = every_olympus()
        .into_iter()
        .map(|(name, olympus)| (name, LensCorrection::Olympus(olympus)));
    let panasonic = panasonic_profiles()
        .into_iter()
        .map(|(name, panasonic)| (name, LensCorrection::Panasonic(panasonic)));
    for (name, correction) in sony.chain(dng).chain(olympus).chain(panasonic) {
        let image = photo(X_T3_SIZE, Some(correction), false);
        let committed = commit(&fine_tuned([0.0; 4], 1.0, ALL), &image).unwrap();
        let s = &committed.splines;
        let nc = s.nc;
        for row in &s.cor_rgb {
            assert!(row[..nc].iter().all(|&value| value == 1.0), "{name}");
        }
        // 2^(0.5 − 2^−1) is 1, exactly, and so is 1 / (1 + 0 · dvig).
        assert!(s.vig[..nc].iter().all(|&value| value == 1.0), "{name}");
        assert!(committed.keeps_positions(), "{name}");
        assert!(committed.keeps_brightness(), "{name}");
        assert!(committed.is_identity(), "{name}");
    }
}

#[test]
fn a_monochrome_photo_clears_tca_from_the_data_but_not_the_tables() {
    let fuji = x_t3();
    let corrections = Some(LensCorrection::Fujifilm(fuji.clone()));
    let mono = photo(X_T3_SIZE, corrections, true);
    let colour = fujifilm_photo(X_T3_SIZE, &fuji);
    let params = fine_tuned([1.0; 4], 1.0, ALL);
    let mono = commit(&params, &mono).unwrap();
    let colour = commit(&params, &colour).unwrap();
    assert_eq!(mono.splines, colour.splines);
    assert_eq!(mono.flags, DISTORTION | VIGNETTING);
    assert_eq!(colour.flags, DISTORTION | TCA | VIGNETTING);
}

#[test]
fn the_image_scale_outside_its_range_is_1() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    for (scale_md, committed) in [(0.1, 0.1), (1.05, 1.05), (2.0, 2.0)] {
        let params = fine_tuned([1.0; 4], scale_md, ALL);
        assert_eq!(commit(&params, &image).unwrap().scale_md, committed);
    }
    // The schema keeps a value inside its range; darktable's check stands behind it.
    let mut params = fine_tuned([1.0; 4], 1.0, ALL);
    params.set("scale_md", Value::Float(5.0));
    assert_eq!(commit(&params, &image).unwrap().scale_md, 1.0);
}

/// Each table entry's derivative by a fine-tune against central differences of the f32
/// setup, at fine-tunes where no segment or maximum switches within the step.
#[test]
fn the_tangents_are_the_tables_derivatives() {
    let h = 1e-2f32;
    for (name, correction) in every_profile() {
        let image = photo(X_T3_SIZE, Some(correction), false);
        for fine in [[1.0; 4], [1.5, 0.5, 1.7, 0.5], [0.6, 1.2, 0.4, 1.4]] {
            let at = |fine: [f32; 4]| commit(&fine_tuned(fine, 1.0, ALL), &image).unwrap();
            let committed = at(fine);
            for slot in 0..SLOTS {
                let mut up = fine;
                let mut down = fine;
                up[slot] += h;
                down[slot] -= h;
                let (up, down) = (at(up).splines, at(down).splines);
                let tangent = &committed.tangents[slot];
                let rows = |s: &Splines| {
                    let mut rows = vec![s.knots_dist, s.knots_vig, s.vig];
                    rows.extend(s.cor_rgb);
                    rows
                };
                for (row, ((t, u), d)) in rows(tangent)
                    .iter()
                    .zip(rows(&up))
                    .zip(rows(&down))
                    .enumerate()
                {
                    for i in 0..KNOTS {
                        let difference = (u[i] - d[i]) / (2.0 * h);
                        assert!(
                            (t[i] - difference).abs() < 2e-4,
                            "{name}, {fine:?}, slot {slot}, row {row}, entry {i}: \
                             {} against {difference}",
                            t[i],
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_vignetting_tangent_is_its_brightness_loss() {
    // vig = 1 − ft_v (1 − V / 100): by ft_v, −(1 − V / 100), exactly; no other slot moves
    // it, and nothing moves its knots.
    let fuji = x_t3();
    let image = fujifilm_photo(X_T3_SIZE, &fuji);
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    for i in 0..9 {
        let expected = -(1.0 - fuji.vignetting[i] / 100.0);
        assert_eq!(committed.tangents[1].vig[i + 1], expected);
    }
    assert_eq!(committed.tangents[1].vig[0], 0.0);
    for slot in [0, 2, 3] {
        assert!(committed.tangents[slot].vig.iter().all(|&t| t == 0.0));
    }
    for tangent in &committed.tangents {
        assert!(tangent.knots_vig.iter().all(|&t| t == 0.0));
    }
}

#[test]
fn the_corrections_done_are_darktables_check() {
    let fuji = x_t3();
    let image = fujifilm_photo(X_T3_SIZE, &fuji);
    let mono = photo(X_T3_SIZE, Some(LensCorrection::Fujifilm(fuji)), true);
    let mut cases = Vec::new();
    // Every correction asked and made.
    for (flags, bits) in MODIFY_FLAG_BITS.iter().enumerate() {
        cases.push((MODIFY_FLAGS[flags], &image, [1.0; 4], flags as u32, *bits));
    }
    cases.extend([
        // No TCA where its fine-tunes are 0, the channels' tables then equal.
        (
            "no TCA",
            &image,
            [1.0, 1.0, 0.0, 0.0],
            ALL,
            DISTORTION | VIGNETTING,
        ),
        // Chromatic aberration alone moves red and blue, and green only by the automatic
        // scale, a constant: no distortion (5.8.0's rule).
        (
            "TCA alone",
            &image,
            [0.0, 0.0, 1.0, 1.0],
            crate::modify_flags_of(DISTORTION | TCA),
            TCA,
        ),
        (
            "TCA alone, all",
            &image,
            [0.0, 0.0, 1.0, 1.0],
            ALL,
            TCA | VIGNETTING,
        ),
        // Fine-tunes of 0: no distortion, but the vignetting reported from the zeroed
        // entries past Fujifilm's knots, which darktable's check reads too.
        ("none", &image, [0.0; 4], ALL, VIGNETTING),
        // A monochrome photo reports no TCA.
        ("monochrome", &mono, [1.0; 4], ALL, DISTORTION | VIGNETTING),
    ]);
    for (name, photo, fine, flags, expected) in cases {
        let committed = commit(&fine_tuned(fine, 1.0, flags), photo).unwrap();
        assert_eq!(committed.corrections_done(), expected, "{name}");
    }
}

/// darktable 5.8.0's distortion rule on tables made by hand: green that varies by 1e-7
/// or more from its first entry, whatever red and blue do.
#[test]
fn distortion_is_a_green_that_varies_with_the_radius() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let base = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let with_green = |green: [f32; KNOTS], red: f32| {
        let mut committed = base;
        committed.splines.cor_rgb = [[red; KNOTS], green, green];
        committed.corrections_done() & DISTORTION
    };
    let step = |at: usize, by: f32| {
        let mut green = [0.97; KNOTS];
        green[at] += by;
        green
    };
    for (name, green, red, expected) in [
        ("a constant green, a scaling", [0.97; KNOTS], 0.97, 0),
        ("a constant green, red apart", [0.97; KNOTS], 1.2, 0),
        ("a constant green of 1", [1.0; KNOTS], 1.0, 0),
        ("a step of 2e-7", step(9, 2e-7), 0.97, DISTORTION),
        ("a step at the last knot", step(15, 1e-3), 0.97, DISTORTION),
        ("a step below 1e-7", step(9, 5e-8), 0.97, 0),
    ] {
        assert_eq!(with_green(green, red), expected, "{name}");
    }
}

#[test]
fn the_uniforms_are_laid_out_as_the_kernel_reads_them() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let committed = commit(&fine_tuned([1.0; 4], 1.0, ALL), &image).unwrap();
    let [w2, h2, r] = Uniforms::centre(0.5, X_T3_SIZE);
    assert_eq!([w2, h2], [1560.0, 1040.0]);
    assert_eq!(r, 1.0 / 1560.0f32.hypot(1040.0));
    let uniforms = Uniforms {
        w2,
        h2,
        r,
        inv_scale_md: 1.0,
        output_origin: [1, 2],
        input_origin: [3, 4],
        input_size: [5, 6],
        nc: 16,
        flags: 7,
        bounds: [8, 9, 10, 11],
        interpolator: 1,
        strength: 0.75,
        tangents: committed.tangents,
    };
    let bytes = uniforms.bytes();
    assert_eq!(bytes.len(), 1360);
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!([float(0), float(4), float(8), float(12)], [w2, h2, r, 1.0]);
    assert_eq!(
        (16..80).step_by(4).map(word).collect::<Vec<_>>(),
        [
            1,
            2,
            3,
            4,
            5,
            6,
            16,
            7,
            8,
            9,
            10,
            11,
            1,
            0.75f32.to_bits(),
            0,
            0
        ]
    );
    // Slot 2's tangent, TCA red's: its red row is the second of its five.
    let red = 80 + 2 * 5 * 64 + 64;
    assert_eq!(float(red + 4 * 7), committed.tangents[2].cor_rgb[0][7]);
    let table = committed.splines.bytes();
    assert_eq!(table.len(), 384);
    let entry = |row: usize, i: usize| {
        let at = (row * 16 + i) * 4;
        f32::from_le_bytes(table[at..at + 4].try_into().unwrap())
    };
    assert_eq!(entry(0, 15), committed.splines.knots_dist[15]);
    assert_eq!(entry(3, 4), committed.splines.cor_rgb[2][4]);
    assert_eq!(entry(5, 9), committed.splines.vig[9]);
}

/// darktable's `_init_vignette_spline`, restated from `lens.cc:2243-2259`.
fn dt_init_vignette_spline(v_radius: f32, v_steepness: f32) -> [f32; 512] {
    let mut spline = [0.0; 512];
    for (i, entry) in spline.iter_mut().enumerate() {
        let radius = i as f64 / 511.0;
        let v = f64::from(v_steepness);
        let b = 1.0 + f64::from(v_radius) * 10.0;
        let mul = -v / b.tanh();
        *entry = (v + mul * (b * (1.0 - radius)).tanh()) as f32;
    }
    spline
}

/// darktable's `_calc_vignette_spline` and `_preprocess_vignette`'s gain, restated from
/// `lens.cc:2261-2310`.
fn dt_manual_gain(spline: &[f32; 512], v_strength: f32, radius: f32) -> f32 {
    let value = if radius >= 1.0 {
        spline[511]
    } else {
        let r = radius * 511.0;
        let frac = r - r.trunc();
        let i = r as usize;
        (spline[i + 1] - spline[i]).mul_add(frac, spline[i])
    };
    (2.0 * v_strength * value).max(0.0)
}

/// The settings the manual vignette's tests take: the case's, the schema's defaults, and
/// the ranges' ends.
const MANUAL_VIGNETTES: [[f32; 3]; 5] = [
    [0.5, 0.3, 0.7],
    [0.25, 0.5, 0.5],
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 0.0],
    [0.01, 1.0, 1.0],
];

#[test]
fn the_manual_vignettes_spline_is_darktables_to_the_bit() {
    for [strength, radius, steepness] in MANUAL_VIGNETTES {
        let vignette = ManualVignette {
            strength,
            radius,
            steepness,
        };
        let spline = vignette.spline();
        let dt = dt_init_vignette_spline(radius, steepness);
        assert_eq!(
            spline.map(f32::to_bits),
            dt.map(f32::to_bits),
            "{radius}, {steepness}"
        );
        // 0 at the centre, to f64's rounding, and the steepness at the corner, rising
        // between.
        assert!(spline[0].abs() < 1e-7, "{}", spline[0]);
        assert_eq!(spline[511], steepness);
        assert!(
            spline.windows(2).all(|pair| pair[0] <= pair[1]),
            "{radius}, {steepness}"
        );
        assert_eq!(vignette.factor(), 2.0 * strength);
        // Read at every radius from the centre past the corner, entries and between.
        for k in 0..=1200 {
            let at = k as f32 / 1100.0;
            assert_eq!(
                vignette.gain(&spline, at).to_bits(),
                dt_manual_gain(&dt, strength, at).to_bits(),
                "{radius}, {steepness} at {at}"
            );
        }
        assert_eq!(vignette.gain(&spline, 1.0), 2.0 * strength * steepness);
    }
}

#[test]
fn the_manual_vignette_is_on_above_strength_0_in_every_ported_method() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    for method in [crate::EMBEDDED_METADATA, crate::ONLY_VIGNETTE] {
        for (strength, on) in [(0.0, false), (1e-6, true), (0.5, true), (1.0, true)] {
            let mut params = fine_tuned([1.0; 4], 1.0, ALL);
            params.set("method", Value::Choice(method));
            params.set("v_strength", Value::Float(strength));
            params.set("v_radius", Value::Float(0.3));
            params.set("v_steepness", Value::Float(0.7));
            let committed = commit(&params, &image).unwrap();
            let expected = on.then_some(ManualVignette {
                strength,
                radius: 0.3,
                steepness: 0.7,
            });
            assert_eq!(committed.vignette, expected, "{method}, {strength}");
            assert_eq!(
                committed.is_identity(),
                !on && method == crate::ONLY_VIGNETTE
            );
            // The table carries the spline only with the gain on.
            let table = committed.table();
            assert_eq!(table.len(), if on { 384 + 2048 } else { 384 });
            if let Some(vignette) = expected {
                let entry = |i: usize| {
                    let at = 384 + 4 * i;
                    f32::from_le_bytes(table[at..at + 4].try_into().unwrap())
                };
                assert_eq!(entry(511), vignette.spline()[511]);
                assert_eq!(entry(100), vignette.spline()[100]);
            }
        }
    }
}
