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

use std::time::Instant;

use apertrust_lensfun::{Database, DistortionModel, TcaModel};
use apertrust_plugin::{ImageContext, Value};

use super::*;
use crate::DISTORT;
use crate::lensfun::setup::commit;
use crate::testing::{NEWTON_LENSES, lensfun_params};

fn database() -> &'static Database {
    crate::lensfun::database().expect("lensfun's database")
}

/// Every Newton inverse distort mode runs for a calibration of the database, by the
/// lens's model and focal length: the distortion's as `AddCoordCallbackDistortion` makes
/// it, and TCA poly3's on red and on blue.
fn database_inverses() -> Vec<(String, Inverse)> {
    let mut inverses = Vec::new();
    for lens in database().lenses() {
        let name = |focal: f32| {
            format!(
                "{} at {focal} mm",
                lens.model.as_ref().map_or("", |model| model.as_str())
            )
        };
        for calibration in &lens.calib_distortion {
            let [t0, t1, t2] = calibration.terms;
            let inverse = match calibration.model {
                DistortionModel::Poly3 if t0 != 0.0 => Inverse::Poly3 {
                    inv_k1: (1.0 / f64::from(t0)) as f32,
                },
                DistortionModel::Poly5 => Inverse::Poly5 { k1: t0, k2: t1 },
                DistortionModel::PtLens => Inverse::PtLens {
                    a: t0,
                    b: t1,
                    c: t2,
                },
                _ => continue,
            };
            inverses.push((name(calibration.focal), inverse));
        }
        for calibration in &lens.calib_tca {
            if calibration.model != TcaModel::Poly3 {
                continue;
            }
            let [vr, vb, cr, cb, br, bb] = calibration.terms;
            inverses.push((
                format!("{}, red", name(calibration.focal)),
                Inverse::Tca {
                    v: vr,
                    c: cr,
                    b: br,
                },
            ));
            inverses.push((
                format!("{}, blue", name(calibration.focal)),
                Inverse::Tca {
                    v: vb,
                    c: cb,
                    b: bb,
                },
            ));
        }
    }
    inverses
}

/// The inverses of the database the full search below takes: those of the M.Zuiko
/// 14-42mm at 14 mm, which leave a 6000 × 4000 frame's corners unsolved, of the Sigma 8mm
/// circular fisheye, of the RX100's lens at 15.3 mm, whose ptlens distortion changes its
/// decision most often below a radius of 4 (67 times), of the Fisheye-Nikkor 10.5mm, and
/// every 499th of the rest: a full search of every inverse in the database to a radius of
/// 4 takes 80 s in a release build on 16 threads, far more in a test's.
fn sample() -> Vec<(String, Inverse, f32)> {
    let named = [
        "M.Zuiko Digital ED 14-42mm f/3.5-5.6 at 14 mm",
        "Sigma 8mm f/3.5 EX DG Circular at 8 mm",
        "DSC-RX100 & compatibles (Standard) at 15.3 mm",
        "Fisheye-Nikkor 10.5mm f/2.8G ED at 10.5 mm",
    ];
    let sample: Vec<(String, Inverse, f32)> = database_inverses()
        .into_iter()
        .enumerate()
        .filter_map(|(at, (name, inverse))| {
            if named.iter().any(|named| name.contains(named)) {
                Some((name, inverse, 4.0))
            } else {
                (at % 499 == 0).then_some((name, inverse, 2.0))
            }
        })
        .collect();
    // A name the database no longer holds would leave its lens out unseen.
    for named in named {
        assert!(
            sample.iter().any(|(name, ..)| name.contains(named)),
            "the database holds no {named}"
        );
    }
    sample
}

/// Whether lensfun's map, `apertrust_lensfun`'s, moves the point (rd, 0), whose radius
/// it computes as rd: `Some(true)` where it does, `None` where the point it gives is the
/// same, which it is both where it leaves the point and where the radius it finds rounds
/// back to rd.
fn lensfun_moves(inverse: Inverse, rd: f32) -> Option<bool> {
    let point = [rd, 0.0];
    let moved = match inverse {
        Inverse::Poly3 { inv_k1 } => CoordMap::UnDistPoly3 { inv_k1 }.apply(point),
        Inverse::Poly5 { k1, k2 } => CoordMap::UnDistPoly5 { k1, k2 }.apply(point),
        Inverse::PtLens { a, b, c } => CoordMap::UnDistPtLens { a, b, c }.apply(point),
        Inverse::Tca { v, c, b } => SubpixelMap::UnTcaPoly3 {
            terms: [v, v, c, c, b, b],
        }
        .apply([point; 3])[0],
    };
    (moved != point).then_some(true)
}

/// Every change of `inverse`'s decision over every f32 radius from 2⁻²⁴ to `top`, each
/// tried, on every thread, and the decision at 2⁻²⁴.
fn full_search(inverse: Inverse, top: f32) -> (bool, Vec<u32>) {
    let (lo, hi) = (2.0f32.powi(-24).to_bits(), top.to_bits());
    let threads = std::thread::available_parallelism().map_or(1, usize::from) as u32;
    let chunk = (hi - lo).div_ceil(threads * 4);
    let pieces: Vec<(u32, u32)> = (0..threads * 4)
        .map(|i| (lo + i * chunk, (lo + (i + 1) * chunk - 1).min(hi)))
        .filter(|(a, b)| a <= b)
        .collect();
    let results: Vec<(bool, Vec<u32>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (pieces.iter())
            .map(|&(a, b)| scope.spawn(move || tried(inverse, a, b)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let first = results[0].0;
    let mut last = first;
    let mut changes = Vec::new();
    for ((a, _), (start, within)) in pieces.iter().zip(results) {
        if start != last {
            changes.push(*a);
        }
        last = if within.len() % 2 == 0 { start } else { !start };
        changes.extend(within);
    }
    (first, changes)
}

/// The search finds every change of lensfun's decision a full search of every f32 radius
/// finds, and no other, over a sample of the database's inverses ([`sample`]); below
/// 2⁻²⁴, where the search takes every point as moving, a point at every 4096th radius does.
#[test]
fn the_edges_are_every_change_a_full_search_finds() {
    let mut changes = 0;
    for (name, inverse, top) in sample() {
        let found = radii(inverse, top).unwrap_or_else(|| panic!("{name}: too many to try"));
        let (first, full) = full_search(inverse, top);
        assert!(first, "{name}: moves at 2⁻²⁴");
        assert_eq!(found, full, "{name} {inverse:?}");
        changes += found.len();
        for bits in (1..2.0f32.powi(-24).to_bits()).step_by(4096) {
            assert!(inverse.moves(f32::from_bits(bits)), "{name} at {bits:#x}");
        }
    }
    // The sample holds lenses whose decision changes, most of all the RX100's.
    assert!(changes > 67, "{changes}");
}

/// The decision is lensfun's, `apertrust_lensfun`'s maps': at three radii either side of
/// every change, where lensfun's radius lies far enough from rd to tell, a point moves
/// exactly where lensfun's map moves (rd, 0); and at 4,000 radii spread over each
/// inverse's range, wherever lensfun's map moves the point, it moves. Over the sample's
/// inverses.
#[test]
fn the_decision_is_lensfuns() {
    let mut near_changes = 0;
    for (name, inverse, top) in sample() {
        let changes = radii(inverse, top).unwrap();
        for bits in changes.iter().flat_map(|&bits| bits - 3..=bits + 3) {
            let rd = f32::from_bits(bits);
            assert_eq!(
                inverse.moves(rd),
                lensfun_moves(inverse, rd).is_some(),
                "{name} at {rd}"
            );
            near_changes += 1;
        }
        for i in 1..=4000 {
            let rd = top * i as f32 / 4000.0;
            if lensfun_moves(inverse, rd).is_some() {
                assert!(inverse.moves(rd), "{name} at {rd}");
            }
        }
    }
    assert!(near_changes > 0);
}

/// Each threshold is the least squared radius whose correctly rounded square root reaches
/// its run of radii, so `Edges::decides` at every squared radius around each, three f32
/// steps either way, and at the top, is the decision at its root; and nothing past the top
/// is decided.
#[test]
fn a_squared_radius_decides_as_its_root() {
    for (name, inverse, top) in sample() {
        let edges = edges(inverse, top).unwrap();
        assert!(edges.top.sqrt() <= top && edges.top.next_up().sqrt() > top);
        assert_eq!(edges.decides(edges.top.next_up()), None);
        let mut at: Vec<f32> = vec![edges.top];
        for &t in &edges.thresholds {
            let mut s = t;
            for _ in 0..3 {
                s = s.next_down();
            }
            for _ in 0..7 {
                at.push(s);
                s = s.next_up();
            }
        }
        for s in at {
            if s > 0.0 && s <= edges.top {
                let moves = inverse.moves(s.sqrt());
                assert_eq!(edges.decides(s), Some(moves), "{name} at s = {s}");
            }
        }
    }
}

/// The bound that spares the search never claims a point lensfun leaves: wherever it
/// holds over a range, in the binades from 2⁻⁶ to 4 of every 61st inverse in the
/// database, halved down to ranges of 2¹⁶ radii, each 64th radius of the range moves.
#[test]
fn the_bound_holds_only_where_every_point_moves() {
    let mut held = 0;
    for (name, inverse) in database_inverses().into_iter().step_by(61) {
        for e in -6..2 {
            let mut ranges = vec![(2.0f32.powi(e).to_bits(), 2.0f32.powi(e + 1).to_bits() - 1)];
            while let Some((lo, hi)) = ranges.pop() {
                if inverse.converges_over(f32::from_bits(lo), f32::from_bits(hi)) {
                    held += 1;
                    for bits in (lo..=hi).step_by(64).chain([hi]) {
                        assert!(inverse.moves(f32::from_bits(bits)), "{name} at {bits:#x}");
                    }
                } else if hi - lo > 1 << 16 {
                    let mid = lo + (hi - lo) / 2;
                    ranges.extend([(lo, mid), (mid + 1, hi)]);
                }
            }
        }
    }
    assert!(held > 0);
}

/// The RX100's lens at 15.3 mm, with most changes, finds them, and its search is kept: a
/// second asks for none.
#[test]
fn the_edges_are_kept() {
    let (_, inverse, _) = (sample().into_iter())
        .find(|(name, ..)| name.contains("DSC-RX100 & compatibles (Standard) at 15.3 mm"))
        .unwrap();
    let first = edges(inverse, 4.0).unwrap();
    assert_eq!(first.thresholds.len(), 67);
    let started = Instant::now();
    let again = edges(inverse, 4.0).unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    assert!(started.elapsed().as_millis() < 50);
}

/// `Rim::of`'s edges reach every point the kernel decides on the frame: the squared
/// radius `s` of each corner pixel, and of a pixel outside each, at most the distortion's
/// top, and that of every pixel of the frame's border and a grid inside it, through the
/// coordinate maps, at most TCA's on red and blue, each top within an eighth of a binade
/// and, for TCA, a sixteenth more of the largest radius. Over the M.Zuiko 14-42mm at 14 mm
/// in distort mode, poly3's distortion and TCA, on a 6000 × 4000 frame and at half its
/// size, with scales 1 and 1.2, and the Sigma 8mm's ptlens to rectilinear.
#[test]
fn the_rim_reaches_the_frame_s_corners() {
    let squared = |[x, y]: [f32; 2]| x * x + y * y;
    let mut cases = 0;
    for (lens, target_geom) in [(&NEWTON_LENSES[1], None), (&NEWTON_LENSES[0], Some(1))] {
        for scale in [1.0, 1.2] {
            for size in [[6000.0, 4000.0], [3000.0, 2000.0]] {
                let mut extra = vec![
                    ("inverse", Value::Choice(DISTORT)),
                    ("scale", Value::Float(scale)),
                ];
                extra.extend(target_geom.map(|geom| ("target_geom", Value::Choice(geom))));
                let params = lensfun_params(lens, &extra);
                let committed = commit(database(), &params, &ImageContext::full(6000, 4000));
                let (modifier, _) = committed.modifier(size, false).unwrap();
                let rim = Rim::of(&modifier);
                let name = format!("{} at scale {scale} on {size:?}", lens.name);
                let distortion = rim.edges[0].as_ref().unwrap_or_else(|| panic!("{name}"));
                let (w, h) = (f64::from(modifier.width), f64::from(modifier.height));
                // `width` and `height` are the image's less 1, so `w` and `h` are the
                // outer pixels' own coordinates.
                let corners = [
                    [0.0, 0.0],
                    [w, 0.0],
                    [0.0, h],
                    [w, h],
                    [-1.0, -1.0],
                    [w + 1.0, -1.0],
                    [-1.0, h + 1.0],
                    [w + 1.0, h + 1.0],
                ];
                let most = corners
                    .iter()
                    .map(|&[x, y]| squared(normalized(&modifier, x, y)))
                    .fold(0.0f32, f32::max);
                assert!(
                    most <= distortion.top,
                    "{name}: {most} > {}",
                    distortion.top
                );
                assert!(
                    distortion.top.sqrt() <= most.sqrt() * (1.0 + 1.0 / 8.0),
                    "{name}: {} past an eighth over {most}",
                    distortion.top
                );
                if lens.name.contains("M.Zuiko") {
                    let (Some(red), Some(blue)) = (&rim.edges[1], &rim.edges[2]) else {
                        panic!("{name}: TCA's edges");
                    };
                    let mut most = 0.0f32;
                    for [x, y] in border_and_grid(&modifier) {
                        let mut point = normalized(&modifier, x, y);
                        for callback in modifier.coord_maps() {
                            point = callback.map.apply(point);
                        }
                        most = most.max(squared(point));
                    }
                    for top in [red.top, blue.top] {
                        assert!(most <= top, "{name}: {most} > {top}");
                        assert!(
                            top.sqrt() <= most.sqrt() * (1.0 + 1.0 / 16.0) * (1.0 + 1.0 / 8.0),
                            "{name}: TCA's top {top} past {most}"
                        );
                    }
                }
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 8);
}
