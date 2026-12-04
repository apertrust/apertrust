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
use apertrust_plugin::{Camera, Geometry, PassHeader, PassKind, Pattern, Resource};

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
            lens_correction: None,
            highlight_preservation: 0.0,
            orientation: 0,
            focal_length,
            crop_factor,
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
    .chain(extra.iter().copied())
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
    assert_eq!(pass.tables.len(), 1);
    assert!(
        pass.bindings
            .iter()
            .any(|b| b.resource == Resource::Table(0))
    );
    let bytes = &pass.params;
    assert_eq!(bytes.len(), 112);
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
    let fullwidth = extent[0] as f32 / (0.93 - 0.05);
    let fullheight = extent[1] as f32 / (0.97 - 0.04);
    assert_eq!(
        [float(12), float(13), float(14), float(15)],
        [0.5 * fullwidth * 0.05, 0.5 * fullheight * 0.04, 0.5, 0.5]
    );
    assert_eq!([word(16), word(17), word(18), word(19)], [120, 80, 90, 40]);
    assert_eq!([word(20), word(21), word(22), word(23)], [400, 320, 3, 0]);
    assert_eq!([word(24), word(25), word(26), word(27)], [0, 0, 1954, 1301]);
    // The table: four slots of three rows of four floats.
    assert_eq!(pass.tables[0].len(), 4 * 3 * 4 * 4);
    let table = &pass.tables[0];
    let entry = |i: usize| f32::from_le_bytes(table[4 * i..4 * i + 4].try_into().unwrap());
    let tangents = tangents(&committed.correction, SIZE);
    let rows = tangents.iter().flatten();
    for (index, row) in rows.enumerate() {
        let expected = [row[0], row[1], row[2], 0.0];
        let packed = [0, 1, 2, 3].map(|column| entry(4 * index + column));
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
