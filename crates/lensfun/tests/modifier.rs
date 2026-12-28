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

//! The modifier over the shipped database and `fixtures/synthetic.xml`, held to lensfun
//! 0.3.4's own: `fixtures/modifier.txt`, written by the development-only helper
//! `tools/lensfun-dump/` from the queries in `crates/lensfun/tests/fixtures/modifier.tsv`
//! (`docs/ports/lens-lensfun.md`, The modifier's coordinates, The models and The automatic
//! scale).
//!
//! What `Initialize` adds must be lensfun's exactly: the corrections done, each callback's
//! map and priority, in lensfun's order, and the image's size. The numbers must be within
//! tolerances of f32 arithmetic, since clang fuses multiply-adds on arm64 where the port
//! rounds each step as lensfun's source writes it.

mod common;

use apertrust_lensfun::{Lens, LensType, Modifier, Modify, Settings};
use common::{WITH_SYNTHETIC, float, lines, number};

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

/// lensfun's `lfLensType` by its value.
fn lens_type(value: &str) -> LensType {
    match value {
        "0" => LensType::Unknown,
        "1" => LensType::Rectilinear,
        "2" => LensType::Fisheye,
        "3" => LensType::Panoramic,
        "4" => LensType::Equirectangular,
        "5" => LensType::FisheyeOrthographic,
        "6" => LensType::FisheyeStereographic,
        "7" => LensType::FisheyeEquisolid,
        "8" => LensType::FisheyeThoby,
        other => panic!("not a lens type: {other}"),
    }
}

/// The constants, the real focal length and the callbacks' data are f32 arithmetic widened
/// or rounded at the end: a value a few roundings from its inputs, where fusing changes a
/// rounding each. 8 ε of the value; for vignetting's factors, 8 ε of the value times how
/// much its polynomial magnifies a rounding ([`conditioning`]).
const RELATIVE_EPSILONS: f64 = 8.0;

/// A pixel's position is the maps' result in the first coordinate system, `(u + CenterX) ·
/// NormUnScale`: f32 rounding of `u` and of the maps' intermediates, each about `ε · |u|`,
/// becomes `ε · (|u| + CenterX) · NormUnScale` pixels, which is `ε` times the image's size
/// in pixels. The projections' trigonometry in f32 (`tanf`, `atanf`, `cosf`) and the inverses'
/// Newton steps on f32 input add a few roundings more, and steep maps (a fisheye's edge)
/// multiply them: 64 ε of the image's longer side plus the point's distance from the image
/// and the position's own, so 0.05 px on a 6000-pixel image, and relative where a map sends
/// the point far outside.
const PIXEL_EPSILONS: f64 = 64.0;

/// The automatic scale is the largest of eight ratios of radii found by Newton's method on
/// f32 radii, stopped at a residual of 0.001 in the first coordinate system: lensfun's own
/// tolerance, `NEWTON_EPS · 100`, relative to radii of about 1, so its result moves by that
/// much where a rounding changes the step it stops at.
const AUTOSCALE_TOLERANCE: f64 = 1e-3;

/// `|ours − theirs|` against `tolerance`, NaN equal to NaN.
fn within(ours: f64, theirs: f64, tolerance: f64) -> bool {
    if ours.is_nan() || theirs.is_nan() {
        return ours.is_nan() && theirs.is_nan();
    }
    if ours.is_infinite() || theirs.is_infinite() {
        return ours == theirs;
    }
    (ours - theirs).abs() <= tolerance
}

/// The largest differences found: constants and data in ε of the value, pixels in px (of
/// positions within twice the image's size of it) and in ε of the image, factors in ε of
/// their conditioning, the automatic scale relative.
#[derive(Default, Debug)]
struct Worst {
    constants: f64,
    data: f64,
    real_focal: f64,
    pixel_px: f64,
    pixel_epsilons: f64,
    factor: f64,
    autoscale: f64,
}

fn relative(what: &str, line: &str, ours: f64, theirs: f64, worst: &mut f64) {
    let unit = f64::from(f32::EPSILON) * theirs.abs().max(f64::from(f32::MIN_POSITIVE));
    assert!(
        within(ours, theirs, RELATIVE_EPSILONS * unit),
        "{what} at {line}: {ours} where lensfun's is {theirs}"
    );
    if ours.is_finite() && theirs.is_finite() {
        *worst = worst.max((ours - theirs).abs() / unit);
    }
}

/// Where a map sends a point to one of lensfun's stand-ins for infinity (`1.6e16` in the
/// first coordinate system), its position in pixels is beyond this.
const AT_INFINITY: f64 = 1e12;

/// One channel's position against lensfun's, within [`PIXEL_EPSILONS`] of `size`.
///
/// A position at infinity is held to being at infinity along the same axis, that coordinate
/// relatively; its other coordinate is the stand-in times a coordinate that is 0 but for
/// rounding (a point on the centre line, say), so lensfun's rounding noise, which clang's
/// fused multiply-subtract in `x · NormScale − CenterX` decides, times 1.6e16. Either is a
/// point far outside the image, which a kernel clamps to the image's edge.
fn pixel(what: &str, ours: [f64; 2], theirs: [f64; 2], size: f64, worst: &mut Worst) {
    let far = |p: [f64; 2]| p.map(|v| v.abs() >= AT_INFINITY);
    if far(theirs).contains(&true) {
        let axis = usize::from(theirs[1].abs() > theirs[0].abs());
        assert!(
            far(ours)[axis] && ours[axis].signum() == theirs[axis].signum(),
            "{what}: {ours:?} where lensfun's is {theirs:?}, at infinity"
        );
        let tolerance = PIXEL_EPSILONS * f64::from(f32::EPSILON) * theirs[axis].abs();
        assert!(
            within(ours[axis], theirs[axis], tolerance),
            "{what}: {ours:?} where lensfun's is {theirs:?}"
        );
        return;
    }
    for (value, theirs) in ours.into_iter().zip(theirs) {
        let unit = f64::from(f32::EPSILON) * (size + theirs.abs());
        assert!(
            within(value, theirs, PIXEL_EPSILONS * unit),
            "{what}: {value} where lensfun's is {theirs}"
        );
        if value.is_finite() && theirs.is_finite() {
            if theirs.abs() <= 2.0 * size {
                worst.pixel_px = worst.pixel_px.max((value - theirs).abs());
            }
            worst.pixel_epsilons = worst.pixel_epsilons.max((value - theirs).abs() / unit);
        }
    }
}

/// How much vignetting's polynomial magnifies a rounding at a pixel: `(1 + Σ |kᵢ| r²ⁱ) /
/// |c|`, the size of its terms over its sum. The sum is f32 products added in f64, and a
/// rounding of `r²` (fused or not) moves each term by its own ε, so `c`, and the factor
/// `c` or `1 / c` with it, moves by ε times this, relative.
fn conditioning(modifier: &Modifier, x: f32, y: f32) -> f64 {
    let Some(callback) = modifier.colour_maps().first() else {
        return 1.0;
    };
    let map = callback.map;
    let to_diagonal = f64::from(map.to_diagonal);
    let u = (f64::from(x) * modifier.norm_scale - modifier.center_x) * to_diagonal;
    let v = (f64::from(y) * modifier.norm_scale - modifier.center_y) * to_diagonal;
    let r2 = u * u + v * v;
    let [k1, k2, k3] = map.terms.map(f64::from);
    let size = 1.0 + k1.abs() * r2 + k2.abs() * r2 * r2 + k3.abs() * r2 * r2 * r2;
    let c = 1.0 + k1 * r2 + k2 * r2 * r2 + k3 * r2 * r2 * r2;
    size / c.abs()
}

/// One modifier query and its answers.
fn check(lens: &Lens, query: &[&str], answers: &[Vec<&str>], worst: &mut Worst) {
    let line = format!(
        "{} {}",
        lens.model.as_ref().unwrap().as_str(),
        query[1..].join(" ")
    );
    let (width, height) = (query[2].parse().unwrap(), query[3].parse().unwrap());
    let mut modifier = Modifier::new(lens, float(query[1]), width, height);
    let settings = Settings {
        focal: float(query[4]),
        aperture: float(query[5]),
        distance: float(query[6]),
        scale: float(query[7]),
        target: lens_type(query[8]),
        flags: Modify::from_bits(query[9].parse::<i32>().unwrap() as u32),
        reverse: query[10] == "1",
    };
    let done = modifier.initialize(lens, &settings);

    let mut coord = modifier.coord_maps().iter();
    let mut subpixel = modifier.subpixel_maps().iter();
    let mut colour = modifier.colour_maps().iter();
    let size = f64::from(width.max(height));
    for fields in answers {
        match fields[0] {
            "constants" => {
                assert_eq!(
                    (modifier.width, modifier.height),
                    (fields[1].parse().unwrap(), fields[2].parse().unwrap()),
                    "{line}"
                );
                let ours = [
                    modifier.center_x,
                    modifier.center_y,
                    modifier.norm_scale,
                    modifier.norm_unscale,
                    modifier.normalized_in_millimeters,
                    modifier.aspect_ratio_correction,
                    modifier.max_x,
                    modifier.max_y,
                ];
                for (value, field) in ours.into_iter().zip(&fields[3..]) {
                    relative(
                        "a constant",
                        &line,
                        value,
                        number(field),
                        &mut worst.constants,
                    );
                }
            }
            "done" => {
                assert_eq!(
                    done.bits() as i32,
                    fields[1].parse::<i32>().unwrap(),
                    "{line}"
                );
                let real = modifier.real_focal_length(lens, settings.focal);
                relative(
                    "the real focal length",
                    &line,
                    f64::from(real),
                    number(fields[2]),
                    &mut worst.real_focal,
                );
            }
            "coord" | "subpixel" | "colour" => {
                let (priority, name, data) = match fields[0] {
                    "coord" => coord
                        .next()
                        .map(|c| (c.priority, c.map.name(), c.map.data())),
                    "subpixel" => subpixel
                        .next()
                        .map(|c| (c.priority, c.map.name(), c.map.data())),
                    _ => colour
                        .next()
                        .map(|c| (c.priority, c.map.name(), c.map.data())),
                }
                .unwrap_or_else(|| panic!("{line}: no {} callback for {fields:?}", fields[0]));
                assert_eq!(
                    (priority, name),
                    (fields[1].parse().unwrap(), fields[2]),
                    "{line}"
                );
                assert_eq!(data.len(), fields.len() - 3, "{line}");
                for (value, field) in data.into_iter().zip(&fields[3..]) {
                    relative(
                        "a callback's data",
                        &line,
                        f64::from(value),
                        number(field),
                        &mut worst.data,
                    );
                }
            }
            "autoscale" => {
                let ours = f64::from(modifier.auto_scale(settings.reverse));
                let theirs = number(fields[1]);
                assert!(
                    within(ours, theirs, AUTOSCALE_TOLERANCE * theirs.abs()),
                    "the automatic scale at {line}: {ours} where lensfun's is {theirs}"
                );
                worst.autoscale = worst.autoscale.max((ours - theirs).abs() / theirs.abs());
            }
            "pixel" => {
                let (x, y) = (float(fields[1]), float(fields[2]));
                let ours = modifier.apply_subpixel_geometry_distortion(x, y);
                assert_eq!(ours.is_some(), fields[3] != "-", "{line} at ({x}, {y})");
                if let Some(ours) = ours {
                    let theirs: Vec<f64> = fields[3..].iter().map(|f| number(f)).collect();
                    let away = f64::from((x.abs()).max(y.abs()));
                    for (channel, ours) in ours.iter().enumerate() {
                        let ours = ours.map(f64::from);
                        let theirs = [theirs[2 * channel], theirs[2 * channel + 1]];
                        let what = format!("{line} at ({x}, {y}), channel {channel}");
                        pixel(&what, ours, theirs, size + away, worst);
                    }
                }
            }
            "factor" => {
                let (x, y) = (float(fields[1]), float(fields[2]));
                let ours = modifier.apply_color_modification(x, y, [0.5; 3]);
                assert_eq!(ours.is_some(), fields[3] != "-", "{line} at ({x}, {y})");
                if let Some(ours) = ours {
                    let scale = conditioning(&modifier, x, y);
                    for (value, field) in ours.into_iter().zip(&fields[3..]) {
                        let (value, theirs) = (f64::from(value * 2.0), number(field));
                        let unit = f64::from(f32::EPSILON) * scale * theirs.abs();
                        assert!(
                            within(
                                value,
                                theirs,
                                RELATIVE_EPSILONS * unit.max(f64::MIN_POSITIVE)
                            ),
                            "a factor at {line} at ({x}, {y}): {value} where lensfun's is {theirs}"
                        );
                        if theirs != 0.0 {
                            worst.factor = worst.factor.max((value - theirs).abs() / unit);
                        }
                    }
                }
            }
            other => panic!("not an answer: {other}"),
        }
    }
    assert!(
        coord.next().is_none() && subpixel.next().is_none() && colour.next().is_none(),
        "{line}: a callback lensfun does not add"
    );
}

#[test]
fn every_modifier_answers_as_lensfun_s() {
    let fixture: Vec<Vec<&str>> = lines(include_str!("fixtures/modifier.txt")).collect();
    let mut worst = Worst::default();
    let mut lens_now = None;
    let mut queries = 0;
    let mut at = 0;
    while at < fixture.len() {
        let fields = &fixture[at];
        match fields[0] {
            "lens" => {
                lens_now = Some(lens(fields));
                at += 1;
            }
            "modifier" => {
                let end = fixture[at + 1..]
                    .iter()
                    .position(|f| f[0] == "lens" || f[0] == "modifier")
                    .map_or(fixture.len(), |n| at + 1 + n);
                check(lens_now.unwrap(), fields, &fixture[at + 1..end], &mut worst);
                queries += 1;
                at = end;
            }
            other => panic!("not a query: {other}"),
        }
    }
    eprintln!("{queries} modifiers; the largest differences: {worst:?}");
    assert_eq!(queries, 164);
}
