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

use std::ops::{Add, Div, Mul, Neg, Sub};

use apertrust_color::perspective::{Real, inverse_homography};
use apertrust_plugin::{Camera, Geometry, PassHeader, PassKind, Pattern, PhotoModeView, Resource};

use super::*;
use crate::testing::{SIZE, TEST_0018};

/// A raw with its focal length and crop factor.
fn photo(focal_length: f32, crop_factor: f32) -> ImageContext {
    ImageContext {
        camera: Some(Camera {
            make: String::new(),
            model: String::new(),
            alias: String::new(),
            width: SIZE[0],
            height: SIZE[1],
            cfa: None,
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 1.0,
            white_balance: None,
            xyz_to_camera: None,
            embedded_matrix: false,
            crop: [0, 0, SIZE[0], SIZE[1]],
            declared: [0, 0, SIZE[0], SIZE[1]],
            exposure_bias: 0.0,
            iso: 0.0,
            linear_response_limit: 1.0,
            user_crop: None,
            lens_correction: None,
            highlight_preservation: 0.0,
            baseline_exposure: 0.0,
            orientation: 0,
            focal_length,
            crop_factor,
            exif_lens: Default::default(),
            shading_compensation: false,
            white_balance_presets: [].into(),
        }),
        ..ImageContext::full(SIZE[0], SIZE[1])
    }
}

/// Test 0018's parameters over `extra`.
fn params(extra: &[(&str, Value)]) -> ParamValues {
    let mut values = ParamValues::new();
    for (name, value) in [
        ("rotation", Value::Float(1.14)),
        ("lensshift_v", Value::Float(0.087)),
        ("lensshift_h", Value::Float(-0.111)),
        ("shear", Value::Float(0.06)),
        ("f_length", Value::Float(100.0)),
    ]
    .into_iter()
    .chain(extra.iter().cloned())
    {
        values.set(name, value);
    }
    SCHEMA.resolve(&values).unwrap()
}

#[test]
fn defaults_follow_the_camera() {
    let at = |focal: f32, crop: f32| {
        let values = defaults(&photo(focal, crop));
        (values.float("f_length"), values.float("crop_factor"))
    };
    assert_eq!(at(35.0, 1.53), (35.0, 1.53));
    // None recorded, or past darktable's checks: 28 and 1.
    assert_eq!(at(0.0, 0.0), (28.0, 1.0));
    assert_eq!(at(-5.0, 2000.0), (28.0, 1.0));
    // In darktable's checks but past the schema's range: held to it.
    assert_eq!(at(5000.0, 0.3), (2000.0, 0.5));
    assert_eq!(at(0.5, 20.0), (1.0, 10.0));
    // No raw: the schema's.
    let plain = defaults(&ImageContext::full(100, 100));
    assert_eq!(plain, SCHEMA.defaults());
    // Off on a new photo; the rest darktable's.
    assert!(!MANIFEST.default_enabled);
    assert_eq!(plain.choice("mode"), GENERIC);
    assert_eq!(plain.float("orthocorr"), 100.0);
    assert!(
        SCHEMA
            .resolve_over(&defaults(&photo(5000.0, 0.3)), &ParamValues::new())
            .is_ok()
    );
}

#[test]
fn commit_takes_the_model_and_the_margins() {
    let generic = commit(&params(&[("aspect", Value::Float(1.4))]));
    assert_eq!(generic.correction, TEST_0018);
    assert_eq!(generic.margins, Margins::FULL);
    let specific = commit(&params(&[
        ("mode", Value::Choice(SPECIFIC)),
        ("crop_factor", Value::Float(1.5)),
        ("orthocorr", Value::Float(60.0)),
        ("aspect", Value::Float(1.4)),
        ("cl", Value::Float(0.1)),
        ("cb", Value::Float(0.8)),
    ]));
    assert_eq!(specific.correction.f_length_kb, 150.0);
    assert_eq!(specific.correction.orthocorr, 60.0);
    assert_eq!(specific.correction.aspect, 1.4);
    assert_eq!(
        specific.margins,
        Margins {
            cl: 0.1,
            cb: 0.8,
            ..Margins::FULL
        }
    );
}

#[test]
fn neutral_is_no_geometry_and_no_pass() {
    let neutral = || {
        let mut values = SCHEMA.defaults();
        values.set("f_length", Value::Float(300.0));
        values
    };
    let image = photo(35.0, 1.5);
    let input = ImageDesc::rgba(SIZE[0], SIZE[1]);
    assert!(geometry(&neutral(), &image).is_none());
    let prepared = prepare(&neutral(), &image, &input).unwrap();
    assert!(prepared.passes.is_empty());
    assert_eq!(prepared.output, input);
    // Each threshold: within 1e-4 neutral, past it not.
    for (name, at) in [
        ("rotation", 0.0),
        ("lensshift_v", 0.0),
        ("lensshift_h", 0.0),
        ("shear", 0.0),
        ("cl", 0.0),
        ("cr", 1.0),
        ("ct", 0.0),
        ("cb", 1.0),
    ] {
        let step = if at == 1.0 { -1.0 } else { 1.0 };
        for (offset, neutral_there) in [(0.9e-4, true), (1.1e-4, false)] {
            let mut values = neutral();
            values.set(name, Value::Float(at + step * offset));
            assert_eq!(
                commit(&values).is_neutral(),
                neutral_there,
                "{name} at {offset}"
            );
        }
    }
    // The aspect counts only in the specific model.
    let mut values = neutral();
    values.set("aspect", Value::Float(1.5));
    assert!(commit(&values).is_neutral());
    values.set("mode", Value::Choice(SPECIFIC));
    assert!(!commit(&values).is_neutral());
}

/// Under Freehand rotation's `uncropped` view (decision 124), the viewport's context naming the
/// operation, the margins are full, the photo uncropped as darktable's focused module's;
/// with none, they crop. Margins alone are then the identity, which the planner leaves out.
/// Another operation's view, or another view of its own, leaves them.
#[test]
fn the_uncropped_view_takes_the_margins_full() {
    let margins = [
        ("cl", Value::Float(0.05)),
        ("cr", Value::Float(0.93)),
        ("ct", Value::Float(0.04)),
        ("cb", Value::Float(0.97)),
    ];
    let rotated = params(&[margins.as_slice(), &[("rotation", Value::Float(2.0))]].concat());
    let viewing = |operation: &str, view: Option<&str>| ImageContext {
        photo_mode: Some(PhotoModeView {
            operation: operation.to_owned(),
            view: view.map(str::to_owned),
        }),
        ..photo(0.0, 0.0)
    };
    let image = photo(0.0, 0.0);
    let shown = viewing(MANIFEST.id, Some(UNCROPPED));
    assert!(MANIFEST.photo_mode_views.contains(&UNCROPPED));
    let cropped = geometry(&rotated, &image).unwrap();
    let uncropped = geometry(&rotated, &shown).unwrap();
    assert_eq!(cropped.committed.margins, commit(&rotated).margins);
    assert_eq!(uncropped.committed.margins, Margins::FULL);
    let [cropped, uncropped] = [cropped, uncropped].map(|g| g.cropped_extent(SIZE).unwrap());
    assert!(uncropped[0] > cropped[0] && uncropped[1] > cropped[1]);

    let mut alone = SCHEMA.defaults();
    for (name, value) in margins {
        alone.set(name, value);
    }
    assert!(geometry(&alone, &image).is_some());
    assert!(geometry(&alone, &shown).is_none());
    for other in [
        viewing("crop", Some(UNCROPPED)),
        viewing(MANIFEST.id, None),
        viewing(MANIFEST.id, Some("uncorrected")),
    ] {
        assert!(geometry(&alone, &other).is_some(), "{other:?}");
    }
}

#[test]
fn insane_data_runs_no_pass() {
    let values = params(&[("cl", Value::Float(0.5)), ("cr", Value::Float(0.5005))]);
    let image = photo(0.0, 0.0);
    let input = ImageDesc::rgba(SIZE[0], SIZE[1]);
    let prepared = prepare(&values, &image, &input).unwrap();
    assert!(prepared.passes.is_empty());
    assert_eq!(prepared.output, input);
}

#[test]
fn prepare_uniforms() {
    let values = params(&[
        ("cl", Value::Float(0.05)),
        ("cr", Value::Float(0.93)),
        ("ct", Value::Float(0.04)),
        ("cb", Value::Float(0.97)),
    ]);
    let image = ImageContext {
        scale: 0.5,
        output_region: Some([120, 80, 300, 200]),
        warp_interpolator: WarpInterpolator::Lanczos3,
        ..photo(0.0, 0.0)
    };
    let input = ImageDesc {
        origin: [90, 40],
        bounds: [0, 0, 1954, 1301],
        extent: SIZE,
        ..ImageDesc::rgba(400, 320)
    };
    let prepared = prepare(&values, &image, &input).unwrap();
    assert_eq!([prepared.output.width, prepared.output.height], [300, 200]);
    let [pass] = prepared.passes.as_slice() else {
        panic!("one pass");
    };
    assert_eq!(pass.kind, PassKind::PerPixel);
    assert_eq!(pass.entry_point, "main");
    // No table: `main` reads none, and a pass binds only what its entry point uses.
    assert!(pass.tables.is_empty());
    assert!(
        !pass
            .bindings
            .iter()
            .any(|b| matches!(b.resource, Resource::Table(_)))
    );
    let bytes = &pass.params;
    assert_eq!(bytes.len(), 304);
    assert_eq!((PassHeader::SIZE + bytes.len()) % 16, 0);
    let float = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
    let word = |i: usize| u32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
    let committed = commit(&values);
    let inverse = inverse_homography(&committed.correction, SIZE[0], SIZE[1]);
    for (row, values) in inverse.iter().enumerate() {
        assert_eq!(
            [
                float(4 * row),
                float(4 * row + 1),
                float(4 * row + 2),
                float(4 * row + 3)
            ],
            [values[0], values[1], values[2], 0.0]
        );
    }
    let g = geometry(&values, &image).unwrap();
    let extent = g.extent(SIZE);
    // The clip offset in darktable's build's order, ((cl · s) · W_out) / (cr − cl).
    let cx = 0.05 * 0.5 * extent[0] as f32 / (0.93 - 0.05);
    let cy = 0.04 * 0.5 * extent[1] as f32 / (0.97 - 0.04);
    assert_eq!(
        [float(12), float(13), float(14), float(15)],
        [cx, cy, 0.5, 0.5]
    );
    assert_eq!([word(16), word(17), word(18), word(19)], [120, 80, 90, 40]);
    assert_eq!([word(20), word(21), word(22), word(23)], [400, 320, 3, 0]);
    assert_eq!([word(24), word(25), word(26), word(27)], [0, 0, 1954, 1301]);
    // The tangents: four slots of three rows of four floats, from word 28.
    let tangents = tangents(&committed.correction, SIZE);
    let rows = tangents.iter().flatten();
    for (index, row) in rows.enumerate() {
        let expected = [row[0], row[1], row[2], 0.0];
        let packed = [0, 1, 2, 3].map(|column| float(28 + 4 * index + column));
        assert_eq!(packed, expected, "row {index}");
    }
    // A change of interpolator moves the uniforms, and so the key.
    let bicubic = ImageContext {
        warp_interpolator: WarpInterpolator::Bicubic,
        ..image
    };
    let other = prepare(&values, &bicubic, &input).unwrap();
    assert_ne!(other.passes[0].params, pass.params);
}

/// f64, for central differences of the inverse homography.
#[derive(Debug, Clone, Copy, PartialEq)]
struct F64(f64);

impl Add for F64 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self(self.0 + o.0)
    }
}
impl Sub for F64 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self(self.0 - o.0)
    }
}
impl Mul for F64 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self(self.0 * o.0)
    }
}
impl Div for F64 {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        Self(self.0 / o.0)
    }
}
impl Neg for F64 {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}
impl Real for F64 {
    fn of(value: f32) -> Self {
        Self(f64::from(value))
    }
    fn value(self) -> f32 {
        self.0 as f32
    }
    fn mul_add(self, a: Self, b: Self) -> Self {
        Self(self.0.mul_add(a.0, b.0))
    }
    fn cos(self) -> Self {
        Self(self.0.cos())
    }
    fn sin(self) -> Self {
        Self(self.0.sin())
    }
    fn exp(self) -> Self {
        Self(self.0.exp())
    }
    fn atan(self) -> Self {
        Self(self.0.atan())
    }
    fn sqrt(self) -> Self {
        Self(self.0.sqrt())
    }
}

#[test]
fn tangents_match_finite_differences() {
    let specific = Correction {
        f_length_kb: 150.0,
        orthocorr: 100.0,
        aspect: 1.2,
        ..TEST_0018
    };
    for correction in [TEST_0018, specific] {
        let tangents = tangents(&correction, SIZE);
        let inverse = inverse_homography(&correction, SIZE[0], SIZE[1]);
        for (slot, tangent) in tangents.iter().enumerate() {
            let at = |delta: f64| {
                let mut c = correction.lift::<F64>();
                let field = match slot {
                    0 => &mut c.rotation,
                    1 => &mut c.lensshift_v,
                    2 => &mut c.lensshift_h,
                    _ => &mut c.shear,
                };
                *field = F64(field.0 + delta);
                inverse_homography(&c, SIZE[0], SIZE[1])
            };
            let h = 1e-4;
            let (up, down) = (at(h), at(-h));
            for row in 0..3 {
                for column in 0..3 {
                    let fd = (up[row][column].0 - down[row][column].0) / (2.0 * h);
                    let tangent = f64::from(tangent[row][column]);
                    // f32's rounding where the tangent is near 0: of the row's largest
                    // entry, in pixels for the translation column.
                    let largest = inverse[row]
                        .iter()
                        .fold(1.0f64, |m, e| m.max(f64::from(e.abs())));
                    let unit = if column == 2 { f64::from(SIZE[0]) } else { 1.0 };
                    let scale = largest * unit;
                    assert!(
                        (tangent - fd).abs() <= 0.01 * fd.abs() + 1e-6 * scale,
                        "slot {slot}, [{row}][{column}]: {tangent} against {fd}"
                    );
                }
            }
        }
    }
    // The dual numbers' values are the f32 inverse's, bit for bit.
    let lifted = TEST_0018.lift::<Dual>();
    let values = inverse_homography(&lifted, SIZE[0], SIZE[1]).map(|row| row.map(|e| e.value));
    assert_eq!(values, inverse_homography(&TEST_0018, SIZE[0], SIZE[1]));
}

/// darktable divides by the inverse homography's w unguarded (`process` 3555-3556). Over
/// the hard ranges' extremes, w does reach 0 inside the output, even at soft-range
/// values where the photo maps whole (rotation −10°, both shifts −1, shear −0.2): there
/// the output's box reaches beyond the horizon, whose pixels map outside the photo. Where
/// w is 0 the homogeneous x or y is more than 1 away from 0, so a w within the kernel's
/// floor, 1e-6, puts darktable's position more than a million pixels away, outside the
/// bounds, and its pixel is 0, as the kernel writes it without dividing (`docs/ports/ashift.md`, Precision and
/// special values).
#[test]
fn where_w_reaches_0_darktables_pixel_is_0() {
    let mut reached = 0;
    let mut nearest = f64::MAX;
    let angles = [-180.0, -90.0, -45.0, -10.0, 0.0, 10.0, 45.0, 90.0, 180.0];
    let shifts = [-2.0, -1.0, 0.0, 1.0, 2.0];
    let models = [(28.0, 0.0, 1.0), (1.0, 100.0, 0.5), (20000.0, 100.0, 2.0)];
    for size in [SIZE, [SIZE[1], SIZE[0]]] {
        for rotation in angles {
            for lensshift_v in shifts {
                for lensshift_h in shifts {
                    for shear in [-0.5, 0.0, 0.5] {
                        for (f_length_kb, orthocorr, aspect) in models {
                            let correction = Correction {
                                rotation,
                                lensshift_v,
                                lensshift_h,
                                shear,
                                f_length_kb,
                                orthocorr,
                                aspect,
                            };
                            let Some(m) = zero_line(&correction, size) else {
                                continue;
                            };
                            reached += 1;
                            nearest = nearest.min(m);
                        }
                    }
                }
            }
        }
    }
    let soft = Correction {
        rotation: -10.0,
        lensshift_v: -1.0,
        lensshift_h: -1.0,
        shear: -0.2,
        ..TEST_0018
    };
    assert!(zero_line(&soft, SIZE).is_some());
    assert!(reached > 0);
    // About 50 at the nearest.
    assert!(nearest > 1.0, "{nearest}");
}

/// Where the inverse's w is 0 inside the whole output, at the box's pixel edges at full
/// resolution, the least of max(|x|, |y|) of the homogeneous point there; `None` where w
/// keeps its sign, at the identity and with insane data.
fn zero_line(correction: &Correction<f32>, size: [u32; 2]) -> Option<f64> {
    let g = AshiftGeometry {
        committed: Committed {
            correction: *correction,
            margins: Margins::FULL,
        },
        interpolator: Interpolator::Bicubic,
    };
    let extent = g.cropped_extent(size)?;
    let inverse = g.inverse_matrix(size).map(|row| row.map(f64::from));
    let at =
        |row: usize, [x, y]: [f64; 2]| inverse[row][0] * x + inverse[row][1] * y + inverse[row][2];
    let [w, h] = extent.map(f64::from);
    let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    // Where w changes sign along each edge of the box.
    let mut ends = Vec::new();
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let (wa, wb) = (at(2, a), at(2, b));
        if wa == 0.0 || (wa < 0.0) != (wb < 0.0) {
            let t = wa / (wa - wb);
            ends.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    // Two ends, or more where the line passes through a corner.
    let (&from, &to) = (ends.first()?, ends.last()?);
    let samples = 1000;
    (0..=samples)
        .map(|i| {
            let t = f64::from(i) / f64::from(samples);
            let p = [
                from[0] + t * (to[0] - from[0]),
                from[1] + t * (to[1] - from[1]),
            ];
            at(0, p).abs().max(at(1, p).abs())
        })
        .reduce(f64::min)
}
