// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

//! The interpolations over the shipped database and `fixtures/synthetic.xml`, held to
//! lensfun 0.3.4's own: `fixtures/interpolate.txt`, written by the development-only helper
//! `tools/lensfun-dump/` from the queries in `crates/lensfun/tests/fixtures/interpolate.tsv`
//! (`docs/ports/lens-lensfun.md`, Interpolation of the calibrations).
//!
//! Which calibrations an interpolation takes, its model and its focal length, aperture and
//! distance must be lensfun's exactly: a calibration taken as it is keeps its own, so they
//! tell the path. The terms must be lensfun's within a tolerance of f32 arithmetic: the port
//! computes what lensfun's source does, in the same types, but clang fuses multiply-adds
//! on arm64 (`-ffp-contract=on`), each fused one rounding once where the port rounds twice.

mod common;

use apertrust_lensfun::Lens;
use common::{WITH_SYNTHETIC, float, lines};

/// The lens a fixture's `lens` line names, by maker, model and crop factor.
fn lens(fields: &[&str]) -> &'static Lens {
    let crop = float(fields[3]);
    WITH_SYNTHETIC
        .lenses()
        .iter()
        .find(|lens| {
            lens.maker.as_ref().map(|m| m.as_str()) == Some(fields[1])
                && lens.model.as_ref().map(|m| m.as_str()) == Some(fields[2])
                && lens.crop_factor == crop
        })
        .unwrap_or_else(|| panic!("no lens {fields:?}"))
}

/// How far the port's terms may lie from lensfun's, in units of f32's epsilon times the
/// largest term that enters them. The Hermite sums four products of terms with basis
/// functions within 1.2, and vignetting's weighted mean sums each calibration's weighted
/// terms: fused or not, each multiply-add rounds once more or once less, by at most half
/// an ε of a value no larger than the terms. Four such roundings make 2 ε; 4 ε leaves room
/// for the basis functions' own roundings (1.5 ε is the largest seen on the M4).
const TERM_EPSILONS: f32 = 4.0;

/// The largest term `term` of a list of calibrations, each times its focal length divided by
/// `focal` where the interpolation scales it, so the magnitude of what the interpolation
/// combines.
fn largest(values: impl Iterator<Item = f32>) -> f32 {
    values.map(f32::abs).fold(0.0, f32::max)
}

/// Lensfun's terms against the port's, within [`TERM_EPSILONS`] of `scale`; returns the
/// largest difference in those units.
fn close(what: &str, line: &str, ours: &[f32], theirs: &[f32], scale: &[f32]) -> f32 {
    assert_eq!(ours.len(), theirs.len());
    let mut worst = 0.0_f32;
    for i in 0..ours.len() {
        let unit = f32::EPSILON * scale[i].max(f32::MIN_POSITIVE);
        let difference = (ours[i] - theirs[i]).abs() / unit;
        assert!(
            difference <= TERM_EPSILONS,
            "{what} at {line}: term {i} is {} where lensfun's is {} ({difference} ε)",
            ours[i],
            theirs[i]
        );
        worst = worst.max(difference);
    }
    worst
}

/// The largest differences found, by quantity, in units of ε times the terms' scale.
#[derive(Default)]
struct Worst {
    distortion: f32,
    tca: f32,
    vignetting: f32,
    real_focal: f32,
    fov: f32,
}

/// The fixture's answer to one interpolation by focal length: model, focal and terms, or
/// none.
fn answer(fields: &[&str]) -> Option<(i32, f32, Vec<f32>)> {
    (fields[1] != "-").then(|| {
        (
            fields[1].parse().unwrap(),
            float(fields[2]),
            fields[3..].iter().map(|f| float(f)).collect(),
        )
    })
}

fn check_focal(lens: &Lens, focal: f32, answers: &[Vec<&str>], worst: &mut Worst) {
    let line = format!("{} at {focal}", lens.model.as_ref().unwrap().as_str());
    let first_distortion = lens
        .calib_distortion
        .iter()
        .find(|c| c.model as i32 != 0)
        .map(|c| c.model);
    let first_tca = lens
        .calib_tca
        .iter()
        .find(|c| c.model as i32 != 0)
        .map(|c| c.model);
    for fields in answers {
        match fields[0] {
            "distortion" => {
                let ours = lens.interpolate_distortion(focal);
                let theirs = answer(fields);
                assert_eq!(ours.is_some(), theirs.is_some(), "distortion at {line}");
                if let (Some(ours), Some((model, f, terms))) = (ours, theirs) {
                    assert_eq!((ours.model as i32, ours.focal), (model, f), "{line}");
                    let scale: Vec<f32> = (0..3)
                        .map(|i| {
                            largest(
                                lens.calib_distortion
                                    .iter()
                                    .filter(|c| Some(c.model) == first_distortion)
                                    .map(|c| c.terms[i] * c.focal / focal),
                            )
                        })
                        .collect();
                    let d = close("distortion", &line, &ours.terms, &terms, &scale);
                    worst.distortion = worst.distortion.max(d);
                }
            }
            "tca" => {
                let ours = lens.interpolate_tca(focal);
                let theirs = answer(fields);
                assert_eq!(ours.is_some(), theirs.is_some(), "tca at {line}");
                if let (Some(ours), Some((model, f, terms))) = (ours, theirs) {
                    assert_eq!((ours.model as i32, ours.focal), (model, f), "{line}");
                    let scale: Vec<f32> = (0..6)
                        .map(|i| {
                            largest(
                                lens.calib_tca
                                    .iter()
                                    .filter(|c| Some(c.model) == first_tca)
                                    .map(|c| {
                                        if i < 2 {
                                            c.terms[i]
                                        } else {
                                            c.terms[i] * c.focal / focal
                                        }
                                    }),
                            )
                        })
                        .collect();
                    let d = close("tca", &line, &ours.terms, &terms, &scale);
                    worst.tca = worst.tca.max(d);
                }
            }
            "realfocal" => {
                let ours = lens.interpolate_real_focal(focal);
                assert_eq!(ours.is_some(), fields[1] != "-", "real focal at {line}");
                if let Some(ours) = ours {
                    assert_eq!(ours.focal, float(fields[1]), "{line}");
                    let scale = largest(lens.calib_real_focal.iter().map(|c| c.real_focal));
                    let d = close(
                        "real focal",
                        &line,
                        &[ours.real_focal],
                        &[float(fields[2])],
                        &[scale],
                    );
                    worst.real_focal = worst.real_focal.max(d);
                }
            }
            "fov" => {
                let ours = lens.interpolate_fov(focal);
                assert_eq!(ours.is_some(), fields[1] != "-", "fov at {line}");
                if let Some(ours) = ours {
                    assert_eq!(ours.focal, float(fields[1]), "{line}");
                    let scale = largest(lens.calib_fov.iter().map(|c| c.field_of_view));
                    let d = close(
                        "fov",
                        &line,
                        &[ours.field_of_view],
                        &[float(fields[2])],
                        &[scale],
                    );
                    worst.fov = worst.fov.max(d);
                }
            }
            other => panic!("not an answer: {other}"),
        }
    }
}

fn check_vignetting(lens: &Lens, query: &[&str], answer: &[&str], worst: &mut Worst) {
    let (focal, aperture, distance) = (float(query[1]), float(query[2]), float(query[3]));
    let line = format!(
        "{} at {focal}, f/{aperture}, {distance} m",
        lens.model.as_ref().unwrap().as_str()
    );
    let ours = lens.interpolate_vignetting(focal, aperture, distance);
    assert_eq!(ours.is_some(), answer[1] != "-", "vignetting at {line}");
    if let Some(ours) = ours {
        let settings = [answer[2], answer[3], answer[4]].map(float);
        assert_eq!(
            (
                ours.model as i32,
                [ours.focal, ours.aperture, ours.distance]
            ),
            (answer[1].parse().unwrap(), settings),
            "{line}"
        );
        let terms: Vec<f32> = answer[5..].iter().map(|f| float(f)).collect();
        let scale: Vec<f32> = (0..3)
            .map(|i| largest(lens.calib_vignetting.iter().map(|c| c.terms[i])))
            .collect();
        let d = close("vignetting", &line, &ours.terms, &terms, &scale);
        worst.vignetting = worst.vignetting.max(d);
    }
}

#[test]
fn every_interpolation_answers_as_lensfun_s() {
    let fixture: Vec<Vec<&str>> = lines(include_str!("fixtures/interpolate.txt")).collect();
    let mut worst = Worst::default();
    let mut lens_now = None;
    let (mut focals, mut vignettings) = (0, 0);
    let mut at = 0;
    while at < fixture.len() {
        let fields = &fixture[at];
        match fields[0] {
            "lens" => {
                lens_now = Some(lens(fields));
                at += 1;
            }
            "focal" => {
                check_focal(
                    lens_now.unwrap(),
                    float(fields[1]),
                    &fixture[at + 1..at + 5],
                    &mut worst,
                );
                focals += 1;
                at += 5;
            }
            "vignetting" => {
                check_vignetting(lens_now.unwrap(), fields, &fixture[at + 1], &mut worst);
                vignettings += 1;
                at += 2;
            }
            other => panic!("not a query: {other}"),
        }
    }
    eprintln!(
        "{focals} focal lengths, {vignettings} vignetting settings; the largest differences, \
         in ε of the terms: distortion {}, TCA {}, vignetting {}, real focal {}, fov {}",
        worst.distortion, worst.tca, worst.vignetting, worst.real_focal, worst.fov
    );
    assert_eq!((focals, vignettings), (282, 1_817));
}
