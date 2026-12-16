// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/rgblevels.c)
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

//! RGB levels, ported from darktable (`src/iop/rgblevels.c`): black, grey and
//! white points, linked or per channel, with every way of preserving colours. See
//! `docs/ports/rgblevels.md`.
//!
//! It is in `OPERATIONS` with `default_enabled` off: an unedited photo does not run
//! it, and the session plans it only while a tool's binding sets one of its
//! parameters (decision 28): Levels', as up to two instances (decision 150).

mod setup;

pub use apertrust_color::RgbNorm;
use apertrust_color::WorkingProfile;
use apertrust_plugin::{
    Domain, ImageContext, ImageDesc, Kernel, Kind, Manifest, NotPorted, Operation, Param,
    ParamValues, Provenance, Schema, Slot as PipelineSlot, Stage, Value,
};
pub use setup::*;

/// Generated from `slang/rgblevels.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "rgblevels",
    wgsl: include_str!("../generated/rgblevels.wgsl"),
    derivatives: true,
};

pub struct RgbLevels;

static MANIFEST: Manifest = Manifest {
    id: "rgblevels",
    version: 1,
    // darktable's v5.0 place: after RGB curve (42), before the tone mapper, on scene
    // light (decision 22, `docs/engine.md`, Order).
    slot: PipelineSlot {
        stage: Stage::WorkingSpace,
        order: 43.0,
    },
    domain: Domain::Scene,
    layers: true,
    differentiable: true,
    radius: 0,
    // Planned only while a tool sets one of its parameters (decision 28).
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: Some(Provenance {
        darktable_module: "rgblevels",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &[
            "src/iop/rgblevels.c",
            "src/common/rgb_norms.h",
            "src/common/iop_profile.h",
            "data/kernels/rgblevels.cl",
        ],
    }),
};

const fn level(name: &'static str, default: f32) -> Param {
    Param::float(name, default, 0.0, 1.0)
}

/// darktable `dt_iop_rgblevels_params_t` version 1, by its field names, with its
/// defaults (`init`). `levels[c]`, black, grey and white, becomes `levels_<c>_black`,
/// `_grey` and `_white`, from 0 to 1 as darktable's handles keep them.
static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        Param {
            name: "autoscale",
            kind: Kind::Choice {
                default: 0,
                choices: &["linked_channels", "independent_channels"],
            },
        },
        Param {
            name: "preserve_colors",
            kind: Kind::Choice {
                default: 1,
                choices: &[
                    "none",
                    "luminance",
                    "max_rgb",
                    "average_rgb",
                    "sum_rgb",
                    "norm_rgb",
                    "basic_power",
                ],
            },
        },
        level("levels_0_black", 0.0),
        level("levels_0_grey", 0.5),
        level("levels_0_white", 1.0),
        level("levels_1_black", 0.0),
        level("levels_1_grey", 0.5),
        level("levels_1_white", 1.0),
        level("levels_2_black", 0.0),
        level("levels_2_grey", 0.5),
        level("levels_2_white", 1.0),
    ],
};

/// The settings from resolved parameter values.
pub fn settings(params: &ParamValues) -> Settings {
    let levels = |c: usize| Levels {
        black: params.float(&format!("levels_{c}_black")),
        grey: params.float(&format!("levels_{c}_grey")),
        white: params.float(&format!("levels_{c}_white")),
    };
    Settings {
        mode: Mode::from_darktable(params.choice("autoscale") as i32)
            .expect("the schema's choices are darktable's"),
        preserve_colors: RgbNorm::from_darktable(params.choice("preserve_colors") as i32)
            .expect("the schema's choices are darktable's"),
        levels: [levels(0), levels(1), levels(2)],
    }
}

/// The parameter values for these settings: the inverse of [`settings`]. They still
/// need checking against the schema ([`Schema::resolve`]).
pub fn values(settings: &Settings) -> ParamValues {
    let mut values = ParamValues::new();
    values.set(
        "autoscale",
        Value::Choice(settings.mode.to_darktable() as u32),
    );
    values.set(
        "preserve_colors",
        Value::Choice(settings.preserve_colors.to_darktable() as u32),
    );
    for (c, levels) in settings.levels.iter().enumerate() {
        values.set(&format!("levels_{c}_black"), Value::Float(levels.black));
        values.set(&format!("levels_{c}_grey"), Value::Float(levels.grey));
        values.set(&format!("levels_{c}_white"), Value::Float(levels.white));
    }
    values
}

impl Operation for RgbLevels {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    fn prepare(
        &self,
        params: &ParamValues,
        _image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<apertrust_plugin::Prepared, NotPorted> {
        // Apertrust's working space is fixed: linear Rec2020.
        let prepared = prepare(&settings(params), &WorkingProfile::linear_rec2020())?;
        Ok(apertrust_plugin::Prepared::per_pixel(
            input,
            prepared.params(),
            Vec::new(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_defaults_are_darktables() {
        assert_eq!(settings(&SCHEMA.defaults()), Settings::default());
        assert_eq!(SCHEMA.params.len(), 2 + 9);
    }

    #[test]
    fn every_parameter_reaches_the_settings() {
        let base = settings(&SCHEMA.defaults());
        for param in SCHEMA.params {
            let moved = match param.kind {
                Kind::Float { default, .. } => {
                    Value::Float(if default < 0.5 { 0.25 } else { 0.75 })
                }
                Kind::Choice { default, .. } => Value::Choice(if default == 0 { 1 } else { 0 }),
                _ => unreachable!("{} has a kind the schema does not use", param.name),
            };
            let mut values = ParamValues::new();
            values.set(param.name, moved);
            let changed = settings(&SCHEMA.resolve(&values).unwrap());
            assert_ne!(changed, base, "{} reaches no field", param.name);
        }
    }

    #[test]
    fn values_are_the_settings_inverse() {
        let moved = Settings {
            mode: Mode::Independent,
            preserve_colors: RgbNorm::Power,
            levels: [
                Levels {
                    black: 0.1,
                    grey: 0.4,
                    white: 0.9,
                },
                Levels {
                    black: 0.05,
                    grey: 0.55,
                    white: 1.0,
                },
                Levels {
                    black: 0.0,
                    grey: 0.45,
                    white: 0.8,
                },
            ],
        };
        for settings_ in [Settings::default(), moved] {
            let params = SCHEMA.resolve(&values(&settings_)).unwrap();
            assert_eq!(settings(&params), settings_);
        }
    }

    #[test]
    fn prepare_gives_one_per_pixel_pass_without_tables() {
        let prepared = RgbLevels
            .prepare(
                &SCHEMA.defaults(),
                &ImageContext::full(1, 1),
                &ImageDesc::rgba(1, 1),
            )
            .unwrap();
        assert_eq!(prepared.passes.len(), 1);
        let pass = &prepared.passes[0];
        assert_eq!(pass.params.len(), PARAMS_SIZE);
        assert!(pass.tables.is_empty());
    }

    #[test]
    fn the_operation_is_differentiable() {
        // That its kernel agrees is the operations' own check.
        assert!(RgbLevels.manifest().differentiable);
    }

    #[test]
    fn white_at_black_is_not_ported() {
        let mut values = ParamValues::new();
        values.set("levels_0_black", Value::Float(0.6));
        values.set("levels_0_white", Value::Float(0.6));
        let params = SCHEMA.resolve(&values).unwrap();
        let (image, input) = (ImageContext::full(1, 1), ImageDesc::rgba(1, 1));
        assert!(RgbLevels.prepare(&params, &image, &input).is_err());
    }
}
