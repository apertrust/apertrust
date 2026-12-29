// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2015-2025  darktable developers (ported from src/iop/rawprepare.c)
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

//! Raw black and white points (darktable's rawprepare), ported from darktable
//! (`src/iop/rawprepare.c`): crops the sensor's 16-bit mosaic to the developed area
//! and scales it so black is 0 and the white point 1, with a black level for each
//! position of the 2×2 pattern of row and column parities on the sensor. The first
//! operation of the raw stage; `docs/ports/rawprepare.md` is its spec. A white point not
//! above the black levels follows darktable 5.8.0 (`56b0ca0081`): the full range, with a
//! note that the white point is invalid.
//!
//! Not ported yet: the embedded DNG gain maps of flat-field correction, which rawler
//! does not read, and raws that are not 16-bit mosaics, which the engine does not
//! upload.

use apertrust_plugin::{
    Domain, Format, ImageContext, ImageDesc, Kernel, Kind, Manifest, NotPorted, Note, NoteKind,
    Operation, Param, ParamValues, PrepareError, Prepared, Provenance, Schema, Slot, Stage, Strips,
    Value,
};

/// Generated from `slang/rawprepare.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "rawprepare",
    wgsl: include_str!("../generated/rawprepare.wgsl"),
    derivatives: false,
};

pub struct Rawprepare;

static MANIFEST: Manifest = Manifest {
    id: "rawprepare",
    version: 1,
    slot: Slot {
        stage: Stage::Raw,
        order: 1.0,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: true,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: Some(Provenance {
        darktable_module: "rawprepare",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &["src/iop/rawprepare.c", "data/kernels/basic.cl"],
    }),
    notes: &[INVALID_WHITE_POINT],
};

/// The note `prepare` gives while the white point is not above every black level, which
/// it replaces by the full range, darktable 5.8's "invalid white point" (decision 171).
pub const INVALID_WHITE_POINT: &str = "invalid_white_point";

const fn level(name: &'static str, default: i64) -> Param {
    Param {
        name,
        kind: Kind::Int {
            default,
            min: 0,
            max: u16::MAX as i64,
        },
    }
}

/// The black level parameters, by parity position: row parity × 2 + column parity on
/// the sensor, darktable's `raw_black_level_separate[0]` to `[3]`.
pub const BLACK: [&str; 4] = [
    "raw_black_level_separate_0",
    "raw_black_level_separate_1",
    "raw_black_level_separate_2",
    "raw_black_level_separate_3",
];

/// darktable `dt_iop_rawprepare_params_t`, with its ranges. Without a camera, the
/// defaults are darktable's passthrough preset, no crop and the full 16-bit range,
/// since its introspection defaults put the white point at 0; [`Rawprepare::defaults`]
/// gives a raw's own.
static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        level("left", 0),
        level("top", 0),
        level("right", 0),
        level("bottom", 0),
        level(BLACK[0], 0),
        level(BLACK[1], 0),
        level(BLACK[2], 0),
        level(BLACK[3], 0),
        level("raw_white_point", u16::MAX as i64),
        Param {
            name: "flat_field",
            kind: Kind::Choice {
                default: 0,
                choices: &["off", "embedded"],
            },
        },
    ],
};

/// The least a black level's divisor, the white point less it, may be: one level, what a
/// white point one above the black gives, the levels being whole numbers. Only a black at
/// 65535 comes below it, where darktable 5.8's full range still divides by 0.
const MIN_DIVISOR: f32 = 1.0;

/// The white point the operation uses and publishes, and whether the parameters' was
/// invalid: darktable 5.8's `commit_params` (`56b0ca0081`), where a white point at or
/// below the largest black level gives every position the full range, 65535, in place of
/// a divisor of 0 or less.
fn white_point(params: &ParamValues) -> (u32, bool) {
    let white = params.int("raw_white_point");
    let max_black = BLACK
        .iter()
        .map(|&name| params.int(name))
        .max()
        .unwrap_or(0);
    if white <= max_black {
        (u32::from(u16::MAX), true)
    } else {
        (white as u32, false)
    }
}

/// A level as darktable's parameters hold it: a whole number in 16 bits.
fn whole(value: f32) -> i64 {
    value.round().clamp(0.0, f32::from(u16::MAX)) as i64
}

impl Operation for Rawprepare {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// darktable's `reload_defaults`: the decoder's crop, black levels and white point.
    /// Gain maps are never on by default, since rawler does not read them.
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let mut values = SCHEMA.defaults();
        let Some(camera) = &image.camera else {
            return values;
        };
        let [x, y, width, height] = camera.crop;
        let margins = [
            ("left", x),
            ("top", y),
            ("right", camera.width.saturating_sub(x + width)),
            ("bottom", camera.height.saturating_sub(y + height)),
        ];
        for (name, margin) in margins {
            values.set(name, Value::Int(i64::from(margin)));
        }
        let black = &camera.black;
        if black.width > 0 && black.height > 0 && !black.values.is_empty() {
            for (position, name) in BLACK.iter().enumerate() {
                let (column, row) = (position as u32 & 1, position as u32 >> 1);
                let at = (row % black.height) * black.width + column % black.width;
                let value = black.values.get(at as usize).copied().unwrap_or(0.0);
                values.set(name, Value::Int(whole(value)));
            }
        }
        values.set("raw_white_point", Value::Int(whole(camera.white)));
        values
    }

    fn prepare(
        &self,
        params: &ParamValues,
        _image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let not_ported = |what| NotPorted {
            operation: "rawprepare",
            what,
        };
        if input.format != Format::Mosaic16 {
            return Err(not_ported("raws that are not 16-bit mosaics").into());
        }
        // The kernel reads the whole readout, as the engine uploads it.
        if input.sensor_origin != [0, 0] {
            return Err(not_ported("a mosaic that is not the whole readout").into());
        }
        if params.choice("flat_field") != 0 {
            return Err(not_ported("flat-field correction from embedded gain maps").into());
        }
        // Margins fit in 16 bits, so these sums cannot overflow.
        let margin = |name| params.int(name) as u32;
        let (left, top) = (margin("left"), margin("top"));
        // darktable `commit_params`: the black its later modules read, the four levels
        // averaged and rounded, and the white point (`dsc.rawprepare`, decision 87).
        let blacks: f32 = BLACK.iter().map(|&name| params.int(name) as f32).sum();
        let raw_black = (blacks / 4.0).round() as u32;
        let (raw_white, invalid) = white_point(params);
        // A crop that leaves nothing gives an empty output, which planning refuses.
        let output = ImageDesc {
            width: input.width.saturating_sub(left + margin("right")),
            height: input.height.saturating_sub(top + margin("bottom")),
            format: Format::Mosaic,
            sensor_origin: [left, top],
            // darktable sets the processed maximum to 1 here.
            maximum: [1.0; 3],
            raw_black,
            raw_white,
            ..*input
        };
        // darktable `commit_params`: subtract black, divide by white less black, the white
        // the full range where the parameters' is not above every black. A black at 65535
        // would still divide by 0, which darktable does; that divisor is kept at one
        // level, so the output is finite and anything else is darktable's bit for bit.
        let white = raw_white as f32;
        let sub = BLACK.map(|name| params.int(name) as f32);
        let div = sub.map(|black| (white - black).max(MIN_DIVISOR));
        // `RawprepareParams` in the kernel.
        let mut bytes = Vec::with_capacity(48);
        for word in [left, top, input.width, 0] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for value in sub.iter().chain(&div) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let mut prepared = Prepared::per_pixel(input, bytes, Vec::new());
        prepared.output = output;
        if invalid {
            prepared.notes.push(Note {
                id: INVALID_WHITE_POINT,
                kind: NoteKind::Warning,
                // darktable's words for its log, `commit_params`' trouble message.
                text: "white point not above black level, using maximum".to_owned(),
            });
        }
        // One photosite each, read where the crop puts it on the sensor (decision 14).
        prepared.passes[0].strips = Some(Strips::PER_PIXEL);
        Ok(prepared)
    }

    /// Only a white point not above every black level gives a note, the full range taking
    /// its place.
    fn can_note(&self, params: &ParamValues) -> bool {
        white_point(params).1
    }
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::{Camera, Pattern};

    use super::*;

    /// A 40×30 sensor whose developed area is 32×24 at (3, 2).
    fn raw(black: Pattern<f32>, white: f32) -> ImageContext {
        ImageContext {
            camera: Some(Camera {
                make: String::new(),
                model: String::new(),
                alias: String::new(),
                width: 40,
                height: 30,
                cfa: Some(Pattern {
                    width: 2,
                    height: 2,
                    values: vec![0, 1, 1, 2],
                }),
                black,
                white,
                white_balance: None,
                xyz_to_camera: None,
                embedded_matrix: false,
                crop: [3, 2, 32, 24],
                declared: [3, 2, 32, 24],
                exposure_bias: 0.0,
                iso: 0.0,
                linear_response_limit: 1.0,
                user_crop: None,
                lens_correction: None,
                highlight_preservation: 0.0,
                baseline_exposure: 0.0,
                focal_length: 0.0,
                crop_factor: 0.0,
                exif_lens: Default::default(),
                shading_compensation: false,
                white_balance_presets: [].into(),
                orientation: 0,
            }),
            ..ImageContext::full(32, 24)
        }
    }

    fn uniform(value: f32) -> Pattern<f32> {
        Pattern {
            width: 1,
            height: 1,
            values: vec![value],
        }
    }

    const SENSOR: ImageDesc = ImageDesc::new(40, 30, Format::Mosaic16);

    /// The kernel's parameters: the crop's corner and the sensor width, then black and
    /// white less black for each parity position.
    fn kernel_params(prepared: &Prepared) -> ([u32; 4], [f32; 4], [f32; 4]) {
        let bytes = &prepared.passes[0].params;
        let word = |at: usize| bytes[at..at + 4].try_into().unwrap();
        (
            [0, 4, 8, 12].map(|at| u32::from_le_bytes(word(at))),
            [16, 20, 24, 28].map(|at| f32::from_le_bytes(word(at))),
            [32, 36, 40, 44].map(|at| f32::from_le_bytes(word(at))),
        )
    }

    fn prepare(image: &ImageContext, values: &ParamValues) -> Result<Prepared, PrepareError> {
        let params = SCHEMA
            .resolve_over(&Rawprepare.defaults(image), values)
            .unwrap();
        Rawprepare.prepare(&params, image, &SENSOR)
    }

    #[test]
    fn defaults_crop_to_the_developed_area_with_the_camera_levels() {
        let image = raw(uniform(1023.4), 13600.0);
        let prepared = prepare(&image, &ParamValues::new()).unwrap();
        assert_eq!(
            prepared.output,
            ImageDesc {
                sensor_origin: [3, 2],
                raw_black: 1023,
                raw_white: 13600,
                // Its input's: the planner, not the operation, sets the bounds (decision 25).
                bounds: SENSOR.bounds,
                ..ImageDesc::new(32, 24, Format::Mosaic)
            }
        );
        let (corner, sub, div) = kernel_params(&prepared);
        assert_eq!(corner, [3, 2, 40, 0]);
        assert_eq!(sub, [1023.0; 4]);
        assert_eq!(div, [12577.0; 4]);
    }

    #[test]
    fn black_levels_follow_the_parity_positions() {
        // A pattern of the rows' parity, as darktable measures a 40D's.
        let black = Pattern {
            width: 2,
            height: 2,
            values: vec![1030.0, 1030.0, 1026.0, 1026.0],
        };
        let (_, sub, _) =
            kernel_params(&prepare(&raw(black.clone(), 13600.0), &ParamValues::new()).unwrap());
        assert_eq!(sub, [1030.0, 1030.0, 1026.0, 1026.0]);
        // Later operations read their mean, rounded, as darktable's `dsc.rawprepare`.
        let prepared = prepare(&raw(black, 13600.0), &ParamValues::new()).unwrap();
        assert_eq!(
            (prepared.output.raw_black, prepared.output.raw_white),
            (1028, 13600)
        );
        // A 1×2 pattern repeats across the columns.
        let columns = Pattern {
            width: 2,
            height: 1,
            values: vec![500.0, 510.0],
        };
        let (_, sub, _) =
            kernel_params(&prepare(&raw(columns.clone(), 4095.0), &ParamValues::new()).unwrap());
        assert_eq!(sub, [500.0, 510.0, 500.0, 510.0]);
        // 505, as darktable's `roundf` gives it.
        let prepared = prepare(&raw(columns, 4095.0), &ParamValues::new()).unwrap();
        assert_eq!(prepared.output.raw_black, 505);
    }

    #[test]
    fn without_a_camera_the_defaults_are_the_passthrough_preset() {
        let image = ImageContext::full(40, 30);
        let prepared = prepare(&image, &ParamValues::new()).unwrap();
        assert_eq!(prepared.output.width, 40);
        let (_, sub, div) = kernel_params(&prepared);
        assert_eq!(sub, [0.0; 4]);
        assert_eq!(div, [65535.0; 4]);
    }

    /// The output's published levels and the notes' ids.
    fn published(prepared: &Prepared) -> ((u32, u32), Vec<&'static str>) {
        let levels = (prepared.output.raw_black, prepared.output.raw_white);
        (levels, prepared.notes.iter().map(|note| note.id).collect())
    }

    /// darktable 5.8's rule: a white point at or below the largest black level, whether
    /// below one black, below all or equal to the largest, gives every position the full
    /// range, divides by 65535 less its black, publishes 65535 and notes the white point
    /// invalid, which `can_note` says it can.
    #[test]
    fn a_white_point_not_above_every_black_level_takes_the_full_range() {
        let black = Pattern {
            width: 2,
            height: 2,
            values: vec![1000.0, 1000.0, 2000.0, 2000.0],
        };
        let image = raw(black, 4095.0);
        // Below the two blacks at 2000 only, below all four, and at the largest.
        for white in [1500, 500, 0, 2000] {
            let mut values = ParamValues::new();
            values.set("raw_white_point", Value::Int(white));
            let prepared = prepare(&image, &values).unwrap();
            let (_, sub, div) = kernel_params(&prepared);
            assert_eq!(sub, [1000.0, 1000.0, 2000.0, 2000.0], "white {white}");
            assert_eq!(div, [64535.0, 64535.0, 63535.0, 63535.0], "white {white}");
            assert_eq!(
                published(&prepared),
                ((1500, 65535), vec![INVALID_WHITE_POINT]),
                "white {white}"
            );
            assert_eq!(prepared.notes[0].kind, NoteKind::Warning);
            let params = SCHEMA
                .resolve_over(&Rawprepare.defaults(&image), &values)
                .unwrap();
            assert!(Rawprepare.can_note(&params), "white {white}");
        }
        // One above the largest black is valid: darktable's divisor, no note.
        let mut values = ParamValues::new();
        values.set("raw_white_point", Value::Int(2001));
        let prepared = prepare(&image, &values).unwrap();
        let (_, _, div) = kernel_params(&prepared);
        assert_eq!(div, [1001.0, 1001.0, 1.0, 1.0]);
        assert_eq!(published(&prepared), ((1500, 2001), vec![]));
        let params = SCHEMA
            .resolve_over(&Rawprepare.defaults(&image), &values)
            .unwrap();
        assert!(!Rawprepare.can_note(&params));
    }

    /// The raw's own levels give no note, and `can_note` says they cannot.
    #[test]
    fn a_white_point_above_the_black_levels_gives_no_note() {
        let image = raw(uniform(1023.4), 13600.0);
        let prepared = prepare(&image, &ParamValues::new()).unwrap();
        assert!(prepared.notes.is_empty());
        let params = SCHEMA
            .resolve_over(&Rawprepare.defaults(&image), &ParamValues::new())
            .unwrap();
        assert!(!Rawprepare.can_note(&params));
    }

    /// A black at 65535 leaves no white above it, and darktable 5.8's full range divides
    /// by 0 there: that position's divisor is kept at one level, so every photosite scales
    /// to a finite value; the other positions take the full range.
    #[test]
    fn a_black_level_at_the_maximum_keeps_its_divisor_at_one_level() {
        let mut values = ParamValues::new();
        values.set(BLACK[3], Value::Int(65535));
        values.set("raw_white_point", Value::Int(65535));
        let prepared = prepare(&raw(uniform(1024.0), 4095.0), &values).unwrap();
        let (_, sub, div) = kernel_params(&prepared);
        assert_eq!(div, [64511.0, 64511.0, 64511.0, 1.0]);
        for raw in [0.0, 1024.0, 65535.0] {
            for (sub, div) in sub.iter().zip(div) {
                assert!(((raw - sub) / div).is_finite(), "raw {raw}");
            }
        }
        assert_eq!(published(&prepared).1, [INVALID_WHITE_POINT]);
    }

    #[test]
    fn a_crop_that_leaves_nothing_gives_an_empty_output() {
        let mut values = ParamValues::new();
        values.set("right", Value::Int(37));
        let prepared = prepare(&raw(uniform(0.0), 4095.0), &values).unwrap();
        assert_eq!(prepared.output.width, 0);
    }

    #[test]
    fn gain_maps_and_other_inputs_are_not_ported() {
        let image = raw(uniform(0.0), 4095.0);
        let mut values = ParamValues::new();
        values.set("flat_field", Value::Choice(1));
        assert!(prepare(&image, &values).is_err());
        let params = SCHEMA
            .resolve_over(&Rawprepare.defaults(&image), &ParamValues::new())
            .unwrap();
        let floats = ImageDesc {
            format: Format::Mosaic,
            ..SENSOR
        };
        assert!(Rawprepare.prepare(&params, &image, &floats).is_err());
    }

    #[test]
    fn levels_are_whole_16_bit_numbers() {
        assert_eq!(whole(28.9), 29);
        assert_eq!(whole(-3.0), 0);
        assert_eq!(whole(1e9), 65535);
    }
}
