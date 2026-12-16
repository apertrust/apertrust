// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/rgbcurve.c)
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

//! RGB curve, ported from darktable (`src/iop/rgbcurve.c`): linked or independent
//! channels, every interpolation, every way of preserving colours, middle grey
//! compensated or not. Curves' curves, up to three instances of it (`docs/tools/curves.md`;
//! decision 140). See `docs/ports/rgbcurve.md`.
//!
//! It is in `OPERATIONS` with `default_enabled` off: an unedited photo does not run
//! it, and the session plans it only while a tool's binding sets one of its
//! parameters, Curves' (decision 28).

mod darktable;
mod setup;

use apertrust_color::WorkingProfile;
pub use apertrust_color::curve::{Interpolation, Knot, MAX_NODES};
use apertrust_plugin::darktable::{DarktableParams, DarktableParamsError};
use apertrust_plugin::{
    Domain, ImageContext, ImageDesc, Kernel, Kind, Manifest, NotPorted, Operation, Param,
    ParamValues, Provenance, ReadoutDecl, ReadoutValue, Schema, Slot as PipelineSlot, Stage,
};
pub use setup::*;

/// Generated from `slang/rgbcurve.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "rgbcurve",
    wgsl: include_str!("../generated/rgbcurve.wgsl"),
    derivatives: true,
};

pub struct RgbCurve;

static MANIFEST: Manifest = Manifest {
    id: "rgbcurve",
    version: 1,
    // darktable's v5.0 place: after color balance rgb (41.5), before RGB levels (43) and
    // the tone mapper, on scene light (decision 22, `docs/engine.md`, Order).
    slot: PipelineSlot {
        stage: Stage::WorkingSpace,
        order: 42.0,
    },
    domain: Domain::Scene,
    layers: true,
    differentiable: true,
    radius: 0,
    // Planned only while a tool sets one of its parameters (decision 28).
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    // Its input's histograms and its output's, for Curves' graph (decision 19), of the
    // whole image.
    readouts: &[
        ReadoutDecl {
            id: INPUT_HISTOGRAM,
            places: 0,
        },
        ReadoutDecl {
            id: OUTPUT_HISTOGRAM,
            places: 0,
        },
    ],
    provenance: Some(Provenance {
        darktable_module: "rgbcurve",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &[
            "src/iop/rgbcurve.c",
            "src/common/curve_tools.c",
            "src/common/rgb_norms.h",
            "src/common/iop_profile.h",
            "src/develop/imageop_math.h",
            "src/gui/draw.h",
            "data/kernels/rgbcurve.cl",
        ],
    }),
};

const fn nodes(name: &'static str) -> Param {
    Param {
        name,
        kind: Kind::Int {
            default: 2,
            min: 2,
            max: MAX_NODES as i64,
        },
    }
}

const fn interpolation(name: &'static str) -> Param {
    Param {
        name,
        kind: Kind::Choice {
            default: 2,
            choices: &["cubic_spline", "catmull_rom", "monotone_hermite"],
        },
    }
}

/// The schema: every node of every curve, `curve_nodes_<curve>_<node>_x` and `_y`, from
/// `(curve, node, default)` triples, then the other fields.
macro_rules! schema_params {
    ($(($c:literal, $k:literal, $default:literal)),* ; $($rest:expr),* $(,)?) => {
        [
            $(
                Param::float(concat!("curve_nodes_", $c, "_", $k, "_x"), $default, 0.0, 1.0),
                Param::float(concat!("curve_nodes_", $c, "_", $k, "_y"), $default, 0.0, 1.0),
            )*
            $($rest),*
        ]
    };
}

/// darktable `dt_iop_rgbcurve_params_t` version 1, by its field names, with its
/// defaults: two nodes, (0, 0) and (1, 1), per curve (`init`). The node count runs from
/// 2, the fewest darktable can interpolate, to 20, its `MAX_ANCHORS`.
static SCHEMA: Schema = Schema {
    version: 1,
    params: &schema_params![
        (0, 0, 0.0), (0, 1, 1.0), (0, 2, 0.0), (0, 3, 0.0), (0, 4, 0.0),
        (0, 5, 0.0), (0, 6, 0.0), (0, 7, 0.0), (0, 8, 0.0), (0, 9, 0.0),
        (0, 10, 0.0), (0, 11, 0.0), (0, 12, 0.0), (0, 13, 0.0), (0, 14, 0.0),
        (0, 15, 0.0), (0, 16, 0.0), (0, 17, 0.0), (0, 18, 0.0), (0, 19, 0.0),
        (1, 0, 0.0), (1, 1, 1.0), (1, 2, 0.0), (1, 3, 0.0), (1, 4, 0.0),
        (1, 5, 0.0), (1, 6, 0.0), (1, 7, 0.0), (1, 8, 0.0), (1, 9, 0.0),
        (1, 10, 0.0), (1, 11, 0.0), (1, 12, 0.0), (1, 13, 0.0), (1, 14, 0.0),
        (1, 15, 0.0), (1, 16, 0.0), (1, 17, 0.0), (1, 18, 0.0), (1, 19, 0.0),
        (2, 0, 0.0), (2, 1, 1.0), (2, 2, 0.0), (2, 3, 0.0), (2, 4, 0.0),
        (2, 5, 0.0), (2, 6, 0.0), (2, 7, 0.0), (2, 8, 0.0), (2, 9, 0.0),
        (2, 10, 0.0), (2, 11, 0.0), (2, 12, 0.0), (2, 13, 0.0), (2, 14, 0.0),
        (2, 15, 0.0), (2, 16, 0.0), (2, 17, 0.0), (2, 18, 0.0), (2, 19, 0.0);
        nodes("curve_num_nodes_0"),
        nodes("curve_num_nodes_1"),
        nodes("curve_num_nodes_2"),
        interpolation("curve_type_0"),
        interpolation("curve_type_1"),
        interpolation("curve_type_2"),
        Param {
            name: "curve_autoscale",
            kind: Kind::Choice {
                default: 0,
                choices: &["linked_channels", "independent_channels"],
            },
        },
        Param::flag("compensate_middle_grey", false),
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
    ],
};

/// The settings from resolved parameter values.
pub fn settings(params: &ParamValues) -> Settings {
    let curve = |c: usize| {
        let count = params.int(&format!("curve_num_nodes_{c}")) as usize;
        let node = |k: usize| Node {
            x: params.float(&format!("curve_nodes_{c}_{k}_x")),
            y: params.float(&format!("curve_nodes_{c}_{k}_y")),
        };
        let kind = params.choice(&format!("curve_type_{c}")) as i32;
        Curve {
            nodes: (0..count).map(node).collect(),
            interpolation: Interpolation::from_darktable(kind)
                .expect("the schema's choices are darktable's"),
        }
    };
    Settings {
        curves: [curve(0), curve(1), curve(2)],
        mode: Mode::from_darktable(params.choice("curve_autoscale") as i32)
            .expect("the schema's choices are darktable's"),
        compensate_middle_grey: params.flag("compensate_middle_grey"),
        preserve_colors: Norm::from_darktable(params.choice("preserve_colors") as i32)
            .expect("the schema's choices are darktable's"),
    }
}

impl Operation for RgbCurve {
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
        Ok(apertrust_plugin::Prepared {
            readouts: prepared.readouts([input.width, input.height]),
            ..apertrust_plugin::Prepared::per_pixel(
                input,
                prepared.params(),
                vec![prepared.knots()],
            )
        })
    }

    fn readout(&self, id: &str, words: &[u32]) -> Option<ReadoutValue> {
        match id {
            INPUT_HISTOGRAM | OUTPUT_HISTOGRAM => histograms(words).map(ReadoutValue::Histogram),
            _ => None,
        }
    }

    /// darktable's parameters at version 1, the only one it stores.
    fn darktable_params(
        &self,
        params: &DarktableParams,
    ) -> Result<ParamValues, DarktableParamsError> {
        darktable::params(params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apertrust_plugin::Value;

    #[test]
    fn schema_defaults_are_darktables() {
        assert_eq!(settings(&SCHEMA.defaults()), Settings::default());
        assert_eq!(SCHEMA.params.len(), 3 * MAX_NODES * 2 + 9);
    }

    #[test]
    fn every_parameter_has_a_name_of_its_own() {
        let names: std::collections::HashSet<_> = SCHEMA.params.iter().map(|p| p.name).collect();
        assert_eq!(names.len(), SCHEMA.params.len(), "a name repeats");
        assert!(SCHEMA.param("curve_nodes_2_19_y").is_some());
    }

    #[test]
    fn every_parameter_reaches_the_settings() {
        // With all twenty nodes in use, moving any parameter off its default changes
        // the settings.
        let mut all_nodes = ParamValues::new();
        for c in 0..3 {
            all_nodes.set(&format!("curve_num_nodes_{c}"), Value::Int(20));
        }
        let base = settings(&SCHEMA.resolve(&all_nodes).unwrap());
        for param in SCHEMA.params {
            let moved = match param.kind {
                Kind::Float { default, .. } => Value::Float(if default < 0.5 { 0.5 } else { 0.25 }),
                Kind::Int { .. } => Value::Int(3),
                Kind::Choice { default, .. } => Value::Choice(if default == 0 { 1 } else { 0 }),
                Kind::Bool { default } => Value::Bool(!default),
            };
            let mut values = all_nodes.clone();
            values.set(param.name, moved);
            let changed = settings(&SCHEMA.resolve(&values).unwrap());
            assert_ne!(changed, base, "{} reaches no field", param.name);
        }
    }

    #[test]
    fn nodes_past_the_count_are_ignored() {
        let mut values = ParamValues::new();
        values.set("curve_nodes_0_2_x", Value::Float(0.7));
        assert_eq!(
            settings(&SCHEMA.resolve(&values).unwrap()),
            Settings::default()
        );
    }

    #[test]
    fn prepare_gives_one_per_pixel_pass_with_the_knot_table() {
        let prepared = RgbCurve
            .prepare(
                &SCHEMA.defaults(),
                &ImageContext::full(1, 1),
                &ImageDesc::rgba(1, 1),
            )
            .unwrap();
        assert_eq!(prepared.passes.len(), 1);
        let pass = &prepared.passes[0];
        assert_eq!(pass.params.len(), PARAMS_SIZE);
        assert_eq!(pass.tables.len(), 1);
        assert_eq!(pass.tables[0].len(), KNOTS_SIZE);
    }

    /// The readouts' passes count the input whole, 4 × 4 pixels an invocation, into four
    /// histograms, beside `main`, never among its passes: the output's binds the knots.
    #[test]
    fn prepare_gives_the_readouts_passes_beside_main() {
        let input = ImageDesc::rgba(150, 97);
        let image = ImageContext::full(150, 97);
        let prepared = RgbCurve
            .prepare(&SCHEMA.defaults(), &image, &input)
            .unwrap();
        assert_eq!(prepared.passes.len(), 1);
        let ids: Vec<_> = (prepared.readouts.iter())
            .map(|readout| (readout.id, readout.pass.entry_point))
            .collect();
        assert_eq!(
            ids,
            [
                (INPUT_HISTOGRAM, INPUT_HISTOGRAM),
                (OUTPUT_HISTOGRAM, OUTPUT_HISTOGRAM)
            ]
        );
        for readout in &prepared.readouts {
            assert_eq!(readout.words, (HISTOGRAMS * HISTOGRAM_BINS) as u32);
            assert_eq!(readout.pass.size, Some([38, 25]));
            assert_eq!(readout.pass.params.len(), PARAMS_SIZE);
            assert_eq!(MANIFEST.readout(readout.id).map(|r| r.places), Some(0));
        }
        assert_eq!(prepared.readouts[0].pass.tables.len(), 0);
        assert_eq!(
            prepared.readouts[1].pass.tables,
            [prepared.passes[0].tables[0].clone()]
        );
    }

    /// The input's readout's uniforms hold only what it reads: the curves leave them, and
    /// with them its key, while Middle grey in the centre and the input's size move them.
    /// The output's move with the curves, and count on the defaults' axes whatever Middle
    /// grey in the centre is.
    #[test]
    fn the_readouts_uniforms_move_only_with_what_they_read() {
        let uniforms = |set: &[(&str, Value)], size: u32| {
            let mut values = ParamValues::new();
            for &(name, value) in set {
                values.set(name, value);
            }
            let params = SCHEMA.resolve(&values).unwrap();
            let prepared = prepare(&settings(&params), &WorkingProfile::linear_rec2020());
            let readouts = prepared.unwrap().readouts([size, size]);
            [0, 1].map(|r| readouts[r].pass.params.clone())
        };
        let [input, output] = uniforms(&[], 8);
        let bent = [
            ("curve_num_nodes_0", Value::Int(3)),
            ("curve_nodes_0_1_x", Value::Float(0.4)),
            ("curve_nodes_0_1_y", Value::Float(0.6)),
            ("curve_nodes_0_2_x", Value::Float(1.0)),
            ("curve_nodes_0_2_y", Value::Float(1.0)),
        ];
        for unread in [
            &bent[..],
            &[("preserve_colors", Value::Choice(0))],
            &[("curve_autoscale", Value::Choice(1))],
        ] {
            let [moved_input, moved_output] = uniforms(unread, 8);
            assert_eq!(moved_input, input, "{unread:?}");
            assert_ne!(moved_output, output, "{unread:?}");
        }
        let compensated = uniforms(&[("compensate_middle_grey", Value::Bool(true))], 8);
        assert_ne!(compensated[0], input);
        // `compensate`, the third of the readouts' words after main's 128 bytes.
        let axes = |params: &[u8]| params[136..140].to_vec();
        assert_eq!(axes(&compensated[0]), 1u32.to_le_bytes());
        assert_eq!(axes(&compensated[1]), [0; 4]);
        assert_ne!(uniforms(&[], 9)[0], input);
    }

    /// The counts decode into four channels, red, green, blue and luminance, over the bins'
    /// centres, each pixel once in each; counts of another size decode to none.
    #[test]
    fn the_histograms_decode_into_four_channels() {
        let mut counts = vec![0; HISTOGRAMS * HISTOGRAM_BINS];
        for (h, bin) in [3, 100, 200, 255].into_iter().enumerate() {
            counts[h * HISTOGRAM_BINS + bin] = 5;
        }
        for id in [INPUT_HISTOGRAM, OUTPUT_HISTOGRAM] {
            let Some(ReadoutValue::Histogram(histogram)) = RgbCurve.readout(id, &counts) else {
                panic!("a histogram");
            };
            assert_eq!(histogram.channels.len(), HISTOGRAMS);
            assert_eq!(histogram.channels[1][100], 5);
            assert_eq!(histogram.channels[3][255], 5);
            assert_eq!(histogram.pixels, 5);
            assert_eq!(histogram.range, [0.5 / 256.0, 255.5 / 256.0]);
        }
        assert_eq!(
            RgbCurve.readout(INPUT_HISTOGRAM, &[0; HISTOGRAM_BINS]),
            None
        );
        assert_eq!(RgbCurve.readout("mask_histogram", &counts), None);
    }

    #[test]
    fn the_operation_is_differentiable() {
        // That its kernel agrees is the operations' own check.
        assert!(RgbCurve.manifest().differentiable);
    }

    #[test]
    fn nodes_out_of_order_are_not_ported() {
        // darktable cannot interpolate them and keeps whatever its table held before.
        let mut values = ParamValues::new();
        values.set("curve_num_nodes_0", Value::Int(3));
        values.set("curve_nodes_0_1_x", Value::Float(0.8));
        values.set("curve_nodes_0_2_x", Value::Float(0.4));
        let params = SCHEMA.resolve(&values).unwrap();
        let (image, input) = (ImageContext::full(1, 1), ImageDesc::rgba(1, 1));
        assert!(RgbCurve.prepare(&params, &image, &input).is_err());
    }
}
