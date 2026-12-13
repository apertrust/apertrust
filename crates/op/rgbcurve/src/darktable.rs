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

//! darktable's rgb curve parameters into the schema's values (decision 51). darktable
//! stores one version, 1, the reference release's `dt_iop_rgbcurve_params_t`
//! (`rgbcurve.c:40-72`), with no `legacy_params`, so this reads version 1 alone.

use apertrust_color::curve::MAX_NODES;
use apertrust_plugin::darktable::{DarktableParams, DarktableParamsError};
use apertrust_plugin::{ParamValues, Value};

use crate::MANIFEST;

/// The struct's four-byte fields: `curve_nodes[3][20]`, each an x and a y, then
/// `curve_num_nodes[3]`, `curve_type[3]`, `curve_autoscale`, `compensate_middle_grey`
/// and `preserve_colors`.
const WORDS: usize = 3 * MAX_NODES * 2 + 9;

/// The schema's values of rgb curve's `params`, every field as darktable stores it, the
/// nodes past each curve's count among them, which no setup reads.
pub(crate) fn params(params: &DarktableParams) -> Result<ParamValues, DarktableParamsError> {
    if params.version != 1 {
        return Err(DarktableParamsError::Version {
            operation: MANIFEST.id,
            version: params.version,
        });
    }
    let words: [u32; WORDS] = params.words(MANIFEST.id)?;
    let mut values = ParamValues::new();
    for c in 0..3 {
        for k in 0..MAX_NODES {
            let at = 2 * (c * MAX_NODES + k);
            let [x, y] = [words[at], words[at + 1]].map(f32::from_bits);
            values.set(&format!("curve_nodes_{c}_{k}_x"), Value::Float(x));
            values.set(&format!("curve_nodes_{c}_{k}_y"), Value::Float(y));
        }
    }
    let rest = &words[3 * MAX_NODES * 2..];
    for c in 0..3 {
        // An `int` and an enum, each as darktable stores it.
        let count = i64::from(rest[c] as i32);
        values.set(&format!("curve_num_nodes_{c}"), Value::Int(count));
        values.set(&format!("curve_type_{c}"), Value::Choice(rest[3 + c]));
    }
    values.set("curve_autoscale", Value::Choice(rest[6]));
    values.set("compensate_middle_grey", Value::Bool(rest[7] != 0));
    values.set("preserve_colors", Value::Choice(rest[8]));
    Ok(values)
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::Operation;

    use super::*;
    use crate::{Mode, Norm, RgbCurve, SCHEMA, settings};
    use apertrust_color::curve::Interpolation;

    fn blob(version: u32, words: &[u32]) -> DarktableParams {
        DarktableParams {
            version,
            bytes: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        }
    }

    /// darktable's "contrast | compression" preset as `init_presets` stores it
    /// (`rgbcurve.c:148-193`): six red nodes, seven green and blue, cubic splines, linked,
    /// middle grey compensated, preserving colours by luminance.
    fn compression() -> Vec<u32> {
        let mut words = vec![0; WORDS];
        let red: [[f32; 2]; 6] = [
            [0.0, 0.0],
            [0.003862, 0.007782],
            [0.076613, 0.156182],
            [0.169355, 0.290352],
            [0.774194, 0.773852],
            [1.0, 1.0],
        ];
        let linear_ab = [0.0, 0.08, 0.3, 0.5, 0.7, 0.92, 1.0_f32];
        let mut node = |c: usize, k: usize, [x, y]: [f32; 2]| {
            let at = 2 * (c * MAX_NODES + k);
            words[at] = x.to_bits();
            words[at + 1] = y.to_bits();
        };
        for (k, xy) in red.into_iter().enumerate() {
            node(0, k, xy);
        }
        for (k, v) in linear_ab.into_iter().enumerate() {
            node(1, k, [v, v]);
            node(2, k, [v, v]);
        }
        let rest = 3 * MAX_NODES * 2;
        words[rest..].copy_from_slice(&[6, 7, 7, 0, 0, 0, 0, 1, 1]);
        words
    }

    #[test]
    fn version_1_reads_as_darktable_stores_it() {
        let values = RgbCurve.darktable_params(&blob(1, &compression())).unwrap();
        let resolved = SCHEMA.resolve(&values).unwrap();
        // Every parameter of the schema, each within its range.
        assert_eq!(resolved, values);
        let read = settings(&resolved);
        assert_eq!(read.mode, Mode::Linked);
        assert!(read.compensate_middle_grey);
        assert_eq!(read.preserve_colors, Norm::Luminance);
        let counts: Vec<usize> = read.curves.iter().map(|c| c.nodes.len()).collect();
        assert_eq!(counts, [6, 7, 7]);
        assert!(
            read.curves
                .iter()
                .all(|c| c.interpolation == Interpolation::CubicSpline)
        );
        assert_eq!(read.curves[0].nodes[1].x, 0.003862);
        assert_eq!(read.curves[0].nodes[4].y, 0.773852);
        assert_eq!(read.curves[2].nodes[5].y, 0.92);
    }

    #[test]
    fn each_field_lands_on_its_parameter() {
        // An independent curve set with a field of its own in each word.
        let mut words = compression();
        let rest = 3 * MAX_NODES * 2;
        words[rest..].copy_from_slice(&[2, 3, 20, 2, 1, 0, 1, 0, 6]);
        words[2 * (2 * MAX_NODES + 19) + 1] = 0.5_f32.to_bits();
        let values = RgbCurve.darktable_params(&blob(1, &words)).unwrap();
        assert_eq!(values.get("curve_num_nodes_2"), Some(Value::Int(20)));
        assert_eq!(values.get("curve_type_0"), Some(Value::Choice(2)));
        assert_eq!(values.get("curve_type_2"), Some(Value::Choice(0)));
        assert_eq!(values.get("curve_autoscale"), Some(Value::Choice(1)));
        assert_eq!(
            values.get("compensate_middle_grey"),
            Some(Value::Bool(false))
        );
        assert_eq!(values.get("preserve_colors"), Some(Value::Choice(6)));
        assert_eq!(values.get("curve_nodes_2_19_y"), Some(Value::Float(0.5)));
        assert_eq!(SCHEMA.resolve(&values), Ok(values));
    }

    #[test]
    fn a_version_darktable_does_not_store_is_refused() {
        for version in [0, 2] {
            assert_eq!(
                RgbCurve.darktable_params(&blob(version, &compression())),
                Err(DarktableParamsError::Version {
                    operation: "rgbcurve",
                    version
                })
            );
        }
    }

    #[test]
    fn a_blob_of_another_size_is_refused() {
        let mut params = blob(1, &compression());
        assert_eq!(params.bytes.len(), 516);
        for actual in [512, 515, 520] {
            params.bytes.resize(actual, 0);
            assert_eq!(
                RgbCurve.darktable_params(&params),
                Err(DarktableParamsError::Size {
                    operation: "rgbcurve",
                    version: 1,
                    expected: 516,
                    actual,
                })
            );
        }
    }
}
