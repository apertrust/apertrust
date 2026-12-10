// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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

//! White balance (darktable's temperature), ported from darktable
//! (`src/iop/temperature.c`): multiplies each photosite of the mosaic by its filter
//! colour's coefficient, the camera's as-shot white balance by default.
//! `docs/ports/temperature.md` is its spec.
//!
//! What it applies goes to the operations after it through the image context, as
//! darktable's `pipe->wb` (decision 27, [`Temperature::applied_white_balance`]):
//! "as shot to reference", darktable's scene-referred default, has colorin complete the
//! late correction towards the camera's D65 reference. darktable's temperature and tint
//! controls, its colour picker and its camera presets belong to tools, not to this
//! operation, which keeps only that one was applied, `camera`.

use apertrust_plugin::{
    AppliedWhiteBalance, Camera, Domain, Format, ImageContext, ImageDesc, Kernel, Kind, Manifest,
    NotPorted, Operation, Param, ParamValues, Prepared, Provenance, Schema, Slot, Stage, Strips,
    Value,
};

/// Generated from `slang/temperature.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "temperature",
    wgsl: include_str!("../generated/temperature.wgsl"),
    derivatives: false,
};

pub struct Temperature;

static MANIFEST: Manifest = Manifest {
    id: "temperature",
    version: 1,
    slot: Slot {
        stage: Stage::Raw,
        order: 3.0,
    },
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: true,
    photo_mode_views: &[],
    provenance: Some(Provenance {
        darktable_module: "temperature",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &["src/iop/temperature.c", "data/kernels/basic.cl"],
    }),
};

const fn coefficient(name: &'static str) -> Param {
    Param::float(name, 1.0, 0.0, 8.0)
}

/// darktable's presets, in its order, then `camera`: one of the camera's white balance
/// presets, darktable's positions 6 on, which colorin treats as any but as shot to
/// reference, with no late correction.
pub const PRESETS: &[&str] = &["as_shot", "spot", "user", "d65", "d65_late", "camera"];
const AS_SHOT: u32 = 0;
const D65: u32 = 3;
const D65_LATE: u32 = 4;
#[cfg(test)]
const CAMERA: u32 = 5;

/// darktable `dt_iop_temperature_params_t`, with its ranges. Without a camera, the
/// defaults are darktable's for an image that is not a raw: every coefficient 1, as
/// shot; [`Temperature::defaults`] gives a raw's own.
static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        coefficient("red"),
        coefficient("green"),
        coefficient("blue"),
        // The fourth colour of a four-colour sensor, unused on red, green and blue ones.
        coefficient("various"),
        Param {
            name: "preset",
            kind: Kind::Choice {
                default: AS_SHOT,
                choices: PRESETS,
            },
        },
        // darktable's `piece->enabled`, which its `commit_params` reads: false only while
        // White balance is off (decision 115), when no pass runs but the late correction
        // the preset asks for is still left to colorin.
        Param::flag("enabled", true),
    ],
};

/// The largest colour pattern the kernel holds: X-Trans's 6×6.
const MAX_PATTERN: usize = 36;

/// darktable `_find_coeffs`, normalised: the as-shot multipliers, else daylight's from
/// the camera's matrix, else the camera's first white balance preset entry, else
/// darktable's last resort (`apertrust-color`).
fn as_shot(camera: &Camera) -> [f64; 4] {
    apertrust_color::as_shot_multipliers(
        camera.white_balance.as_deref(),
        camera.xyz_to_camera.as_ref(),
        camera
            .white_balance_presets
            .first()
            .map(|preset| &preset.channels),
    )
}

/// The camera's D65 coefficients, darktable's `D65coeffs`, as `reload_defaults` finds
/// them (`_calculate_bogus_daylight_wb`): daylight's from the camera's matrix on a colour
/// raw that has one, else 1. Its other source, a camera preset named Daylight, never
/// matches the names darktable's reader gives (`docs/ports/temperature.md`, Defaults).
fn d65(camera: &Camera) -> [f64; 3] {
    match (&camera.cfa, &camera.xyz_to_camera) {
        (Some(_), Some(matrix)) => apertrust_color::daylight_multipliers(matrix),
        _ => [1.0; 3],
    }
}

impl Operation for Temperature {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// darktable's scene-referred `reload_defaults`: a colour raw gets its as-shot
    /// coefficients; a monochrome raw and an image that is not a raw keep every
    /// coefficient at 1. With a colour matrix the preset is "as shot to reference", so
    /// colorin returns the image to the camera's D65 reference and color calibration
    /// white balances it (decision 27); without one it is "as shot".
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let mut values = SCHEMA.defaults();
        let Some(camera) = image.camera.as_ref().filter(|camera| camera.cfa.is_some()) else {
            return values;
        };
        let coefficients = as_shot(camera);
        for (name, coefficient) in ["red", "green", "blue", "various"].iter().zip(coefficients) {
            // Within the schema's range, so a strange camera cannot stop planning.
            let value = if coefficient.is_finite() {
                coefficient.clamp(0.0, 8.0)
            } else {
                1.0
            };
            values.set(name, Value::Float(value as f32));
        }
        let preset = if camera.xyz_to_camera.is_some() {
            D65_LATE
        } else {
            AS_SHOT
        };
        values.set("preset", Value::Choice(preset));
        values
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, NotPorted> {
        let not_ported = |what| NotPorted {
            operation: "temperature",
            what,
        };
        if input.format != Format::Mosaic {
            return Err(not_ported("images other than a prepared mosaic"));
        }
        // Disabled, as White balance off plans it (decision 115), it moves no pixel and
        // runs no pass: the planner leaves it out. The late correction its preset asks of
        // colorin goes there through the image context ([`Self::applied_white_balance`]).
        if !params.flag("enabled") {
            return Ok(Prepared {
                output: *input,
                passes: Vec::new(),
                scratch: Vec::new(),
            });
        }
        let cfa = image
            .camera
            .as_ref()
            .and_then(|camera| camera.cfa.as_ref())
            .ok_or(not_ported("monochrome raws"))?;
        let size = (cfa.width * cfa.height) as usize;
        if size == 0 || size > MAX_PATTERN || cfa.values.len() != size {
            return Err(not_ported("colour patterns larger than X-Trans's"));
        }
        let coefficients = [
            params.float("red"),
            params.float("green"),
            params.float("blue"),
        ];
        // `TemperatureParams` in the kernel: the pattern's size, the mosaic's corner on
        // the sensor, then a coefficient per position of the pattern.
        let mut bytes = Vec::with_capacity(16 + 4 * MAX_PATTERN);
        let [x, y] = input.sensor_origin;
        for word in [cfa.width, cfa.height, x, y] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for position in 0..MAX_PATTERN {
            let coefficient = match cfa.values.get(position) {
                Some(&color) => *coefficients
                    .get(color as usize)
                    .ok_or(not_ported("colour filters other than red, green and blue"))?,
                None => 0.0,
            };
            bytes.extend_from_slice(&coefficient.to_le_bytes());
        }
        let mut prepared = Prepared::per_pixel(input, bytes, Vec::new());
        prepared.passes[0].strips = Some(Strips::PER_PIXEL);
        // darktable `_update_pipe_dsc`: what later operations learn about the image.
        let output = &mut prepared.output;
        output.maximum = [0, 1, 2].map(|c| input.maximum[c] * coefficients[c]);
        output.white_balance = coefficients;
        Ok(prepared)
    }

    /// darktable's `_wb_from_params` (darktable's master at the commit decision 27
    /// names), what `commit_params` sets as `pipe->wb`: the coefficients applied, 1 where
    /// none are, on a raw with no colour filters or with the operation disabled; the
    /// camera's D65 coefficients; Camera reference; and the late correction, asked by
    /// "as shot to reference", never in Camera reference or where nothing is applied.
    /// Version 4's parameters apply their stored coefficients in every preset.
    ///
    /// Disabled, as White balance off plans it (decision 115), it still asks colorin to
    /// complete the late correction its preset asks over its stored coefficients, as
    /// darktable 5.6.2's disabled module does (`src/iop/temperature.c:707-725`), where
    /// the tools reach that preset only with the as-shot coefficients.
    fn applied_white_balance(
        &self,
        params: &ParamValues,
        image: &ImageContext,
    ) -> Option<AppliedWhiteBalance> {
        let camera = image.camera.as_ref()?;
        let stored = ["red", "green", "blue"].map(|name| params.float(name));
        let preset = params.choice("preset");
        let d65 = d65(camera);
        if !params.flag("enabled") {
            return Some(AppliedWhiteBalance {
                coefficients: stored,
                d65,
                late_correction: preset == D65_LATE,
                camera_reference: false,
                ran: preset == D65_LATE,
            });
        }
        // A raw with no colour filters is white balanced by nothing, whatever the
        // parameters say.
        let applied = camera.cfa.is_some();
        let camera_reference = applied && preset == D65;
        Some(AppliedWhiteBalance {
            coefficients: if applied { stored } else { [1.0; 3] },
            d65,
            late_correction: applied && !camera_reference && preset == D65_LATE,
            camera_reference,
            ran: applied,
        })
    }
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::{Pattern, WhiteBalancePreset};

    use super::*;

    fn camera(white_balance: Option<Vec<f32>>, matrix: Option<[[f32; 3]; 3]>) -> ImageContext {
        ImageContext {
            camera: Some(Camera {
                make: String::new(),
                model: String::new(),
                alias: String::new(),
                width: 12,
                height: 10,
                cfa: Some(Pattern {
                    width: 2,
                    height: 2,
                    values: vec![0, 1, 1, 2],
                }),
                black: Pattern {
                    width: 1,
                    height: 1,
                    values: vec![0.0],
                },
                white: 4095.0,
                white_balance,
                xyz_to_camera: matrix,
                embedded_matrix: false,
                crop: [1, 1, 10, 8],
                declared: [1, 1, 10, 8],
                exposure_bias: 0.0,
                iso: 0.0,
                linear_response_limit: 1.0,
                user_crop: None,
                lens_correction: None,
                highlight_preservation: 0.0,
                focal_length: 0.0,
                crop_factor: 0.0,
                white_balance_presets: [].into(),
                orientation: 0,
            }),
            ..ImageContext::full(10, 8)
        }
    }

    const MATRIX: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 0.5]];

    fn resolved(image: &ImageContext) -> ParamValues {
        SCHEMA
            .resolve_over(&Temperature.defaults(image), &ParamValues::new())
            .unwrap()
    }

    fn rgb(values: &ParamValues) -> [f32; 3] {
        [
            values.float("red"),
            values.float("green"),
            values.float("blue"),
        ]
    }

    #[test]
    fn defaults_are_the_as_shot_coefficients_normalised_to_green() {
        let image = camera(Some(vec![2048.0, 1024.0, 1536.0]), Some(MATRIX));
        let values = resolved(&image);
        assert_eq!(rgb(&values), [2.0, 1.0, 1.5]);
        // As shot to reference, for color calibration to white balance (decision 27).
        assert_eq!(values.choice("preset"), D65_LATE);
        // Without a matrix there is no reference to return to: as shot.
        let values = resolved(&camera(Some(vec![2048.0, 1024.0, 1536.0]), None));
        assert_eq!(rgb(&values), [2.0, 1.0, 1.5]);
        assert_eq!(values.choice("preset"), AS_SHOT);
    }

    #[test]
    fn without_as_shot_coefficients_daylight_comes_from_the_matrix() {
        let values = resolved(&camera(None, Some(MATRIX)));
        // One over each row of the matrix times sRGB's D65 white, then over green's.
        let white = [0.950456, 1.0, 1.088754];
        let mul = [
            1.0 / white[0],
            1.0 / (2.0 * white[1]),
            1.0 / (0.5 * white[2]),
        ];
        let expected = [mul[0] / mul[1], 1.0, mul[2] / mul[1]];
        for (got, want) in rgb(&values).iter().zip(expected) {
            assert!((f64::from(*got) - want).abs() < 1e-5, "{got} != {want}");
        }
        // Nothing at all: darktable's last resort.
        assert_eq!(rgb(&resolved(&camera(None, None))), [2.0, 1.0, 1.5]);
    }

    /// darktable's `_find_coeffs` without as-shot coefficients or a matrix: the camera's
    /// first preset entry, whatever its name and tuning, over green's; a matrix comes first.
    #[test]
    fn without_a_matrix_the_camera_s_first_preset_entry_comes_next() {
        let with_presets = |matrix| {
            let mut image = camera(None, matrix);
            let entry = |name: &str, tuning, channels| WhiteBalancePreset {
                name: name.to_owned(),
                tuning,
                channels,
            };
            image.camera.as_mut().unwrap().white_balance_presets = [
                entry("cloudy", -3, [2.5, 1.25, 2.0, 0.0]),
                entry("cloudy", 0, [1.5, 1.0, 1.25, 0.0]),
            ]
            .into();
            image
        };
        assert_eq!(rgb(&resolved(&with_presets(None))), [2.0, 1.0, 1.6]);
        assert_eq!(
            rgb(&resolved(&with_presets(Some(MATRIX)))),
            rgb(&resolved(&camera(None, Some(MATRIX))))
        );
    }

    #[test]
    fn an_image_that_is_not_a_raw_keeps_every_coefficient_at_one() {
        let values = resolved(&ImageContext::full(10, 8));
        assert_eq!(rgb(&values), [1.0; 3]);
        assert_eq!(values.choice("preset"), AS_SHOT);
    }

    /// Disabled, as White balance off plans it (decision 115), it runs no pass and leaves
    /// the image as it is, but asks colorin for the late correction where its preset
    /// does, over its stored coefficients, as darktable 5.6.2's disabled module does.
    /// Enabled at unit coefficients, it runs its pass, as any coefficients do, so it
    /// stays planned.
    #[test]
    fn disabled_it_runs_no_pass_and_keeps_the_late_correction() {
        let image = camera(Some(vec![2.0, 1.0, 1.5]), Some(MATRIX));
        let input = ImageDesc::new(10, 8, Format::Mosaic);
        let mut params = resolved(&image);
        params.set("enabled", Value::Bool(false));
        for (preset, late) in [(D65_LATE, true), (AS_SHOT, false), (CAMERA, false)] {
            params.set("preset", Value::Choice(preset));
            let prepared = Temperature.prepare(&params, &image, &input).unwrap();
            assert!(prepared.passes.is_empty() && prepared.scratch.is_empty());
            assert_eq!(prepared.output, input);
            let applied = Temperature.applied_white_balance(&params, &image).unwrap();
            assert_eq!(applied.coefficients, [2.0, 1.0, 1.5]);
            assert_eq!(applied.completes_late_correction(), late);
        }
        let mut unit = resolved(&image);
        for name in ["red", "green", "blue", "various"] {
            unit.set(name, Value::Float(1.0));
        }
        let prepared = Temperature.prepare(&unit, &image, &input).unwrap();
        assert_eq!(prepared.passes.len(), 1);
    }

    #[test]
    fn each_position_of_the_pattern_gets_its_colours_coefficient() {
        let image = camera(Some(vec![2.0, 1.0, 1.5]), Some(MATRIX));
        let input = ImageDesc {
            sensor_origin: [1, 1],
            ..ImageDesc::new(10, 8, Format::Mosaic)
        };
        let prepared = Temperature
            .prepare(&resolved(&image), &image, &input)
            .unwrap();
        assert_eq!(
            prepared.output,
            ImageDesc {
                maximum: [2.0, 1.0, 1.5],
                white_balance: [2.0, 1.0, 1.5],
                ..input
            }
        );
        let bytes = &prepared.passes[0].params;
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!([word(0), word(4), word(8), word(12)], [2, 2, 1, 1]);
        assert_eq!([16, 20, 24, 28].map(float), [2.0, 1.0, 1.0, 1.5]);
        assert_eq!(bytes.len(), 16 + 4 * MAX_PATTERN);
    }

    /// darktable's `_wb_from_params` at version 4: the stored coefficients and the
    /// camera's D65 ones; the late correction for "as shot to reference" alone, the
    /// default, never for "as shot" or Camera reference; Camera reference for its preset.
    #[test]
    fn what_it_applies_is_darktables_pipe_wb() {
        let image = camera(Some(vec![2.0, 1.0, 1.5]), Some(MATRIX));
        let d65 = apertrust_color::daylight_multipliers(&MATRIX);
        let mut params = resolved(&image);
        for (preset, late, reference) in [
            (D65_LATE, true, false),
            (AS_SHOT, false, false),
            (D65, false, true),
            (1, false, false),
            (2, false, false),
        ] {
            params.set("preset", Value::Choice(preset));
            params.set("red", Value::Float(2.5));
            let applied = Temperature.applied_white_balance(&params, &image).unwrap();
            assert_eq!(
                applied,
                AppliedWhiteBalance {
                    coefficients: [2.5, 1.0, 1.5],
                    d65,
                    late_correction: late,
                    camera_reference: reference,
                    ran: true,
                },
                "{}",
                PRESETS[preset as usize]
            );
        }
        // Without a matrix the D65 coefficients are 1; without colour filters nothing is
        // applied; an image that is not a raw has no white balance of its own.
        let unmatrixed = camera(Some(vec![2.0, 1.0, 1.5]), None);
        let applied = Temperature
            .applied_white_balance(&resolved(&unmatrixed), &unmatrixed)
            .unwrap();
        assert_eq!(applied.d65, [1.0; 3]);
        let mut monochrome = image.clone();
        monochrome.camera.as_mut().unwrap().cfa = None;
        let applied = Temperature
            .applied_white_balance(&resolved(&image), &monochrome)
            .unwrap();
        assert_eq!(
            (applied.coefficients, applied.d65, applied.ran),
            ([1.0; 3], [1.0; 3], false)
        );
        assert!(!applied.completes_late_correction());
        let jpeg = ImageContext::full(10, 8);
        assert_eq!(
            Temperature.applied_white_balance(&resolved(&jpeg), &jpeg),
            None
        );
    }

    /// At version 4, every preset at the as-shot coefficients leaves colorin and highlight
    /// reconstruction the correction darktable 5.6.2 gave, D65 over the as-shot
    /// coefficients for "as shot to reference" and none for the rest: exactly where the
    /// coefficients are f32 numbers, and to the f32 rounding of the coefficients
    /// otherwise, since master divides by those temperature applied.
    #[test]
    fn at_the_as_shot_coefficients_the_late_correction_is_5_6_s() {
        for recorded in [vec![2048.0, 1024.0, 1536.0], vec![2.1, 1.0, 1.7]] {
            let image = camera(Some(recorded.clone()), Some(MATRIX));
            let exact = recorded == [2048.0, 1024.0, 1536.0];
            let then = apertrust_color::late_correction(Some(&recorded), &MATRIX);
            let mut params = resolved(&image);
            for preset in 0..PRESETS.len() as u32 {
                params.set("preset", Value::Choice(preset));
                let now = Temperature
                    .applied_white_balance(&params, &image)
                    .unwrap()
                    .late_correction_ratios();
                if preset != D65_LATE {
                    assert_eq!(now, [1.0; 3]);
                } else if exact {
                    assert_eq!(now, then);
                } else {
                    for (now, then) in now.iter().zip(then) {
                        assert!((now / then - 1.0).abs() <= f32::EPSILON, "{now} {then}");
                    }
                }
            }
        }
    }

    #[test]
    fn other_inputs_and_filters_are_not_ported() {
        let image = camera(Some(vec![2.0, 1.0, 1.5]), None);
        let params = resolved(&image);
        let mosaic16 = ImageDesc::new(10, 8, Format::Mosaic16);
        assert!(Temperature.prepare(&params, &image, &mosaic16).is_err());
        let mut cmyg = image.clone();
        if let Some(camera) = cmyg.camera.as_mut() {
            camera.cfa.as_mut().unwrap().values = vec![3, 1, 1, 3];
        }
        let mosaic = ImageDesc::new(10, 8, Format::Mosaic);
        assert!(Temperature.prepare(&params, &cmyg, &mosaic).is_err());
    }
}
