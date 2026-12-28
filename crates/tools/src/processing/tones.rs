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

//! Tones (`docs/tools/tones.md`): a tool of Apertrust's own over its operation `tones`
//! (decision 131), not one of darktable's: four sliders in one untitled tab, Highlights,
//! Shadows, Whites and Blacks, each a shift in EV at the tones it is named for, placed by
//! the photo's own range. It has no Auto, presets or actions of its own in version 1.
//!
//! Each control is the `tones` parameter of its name, unchanged. The tool is switched
//! (decision 32): off, it renders nothing; any write of a control turns it on, with 0 for
//! the others, the operation's own, until its reset turns it off. So the binding sets each
//! control only while it is off its default, and on at its defaults the session plans
//! `tones` with no parameter set, whose gain is exactly 1.

use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{Control, ProcessingDefinition, Row, Slider, Tab, ToolDefinition, Unit};
use crate::{Base, Owned, ProcessingTool, Setting, ToolValues};

pub struct Tones;

/// The operation it drives, Apertrust's own (decision 131).
const TONES: &str = "tones";

/// The controls, the operation's parameter names.
pub const HIGHLIGHTS: &str = "highlights";
pub const SHADOWS: &str = "shadows";
pub const WHITES: &str = "whites";
pub const BLACKS: &str = "blacks";

/// The operation's ranges are the controls', in EV, and their tracks span them, with no
/// soft range: Shadows −3 to +3 EV, the others −2 to +2 (decision 131). Each steps by
/// 0.01 EV and starts at 0, the operation's default, a shift of nothing.
static CONTROLS: [Control; 4] = [
    Control::number(HIGHLIGHTS, (-2.0, 2.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number(SHADOWS, (-3.0, 3.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number(WHITES, (-2.0, 2.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number(BLACKS, (-2.0, 2.0), 0.01, 0.0, Some(Unit::Ev)),
];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        TONES,
        &[Tab {
            id: None,
            // Two decimals each: "+0.50 EV".
            rows: &[
                Row::Slider(Slider::new(HIGHLIGHTS)),
                Row::Slider(Slider::new(SHADOWS)),
                Row::Slider(Slider::new(WHITES)),
                Row::Slider(Slider::new(BLACKS)),
            ],
        }],
    ),
    version: 1,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // Not one of darktable's, so its own, in darktable's words: one gain a pixel on linear,
    // scene-referred RGB, as Exposure's.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::LinearRgb,
        output: Line::LinearRgbSceneReferred,
    }),
    // No darktable flags to read: Copy Edit takes it, as its controls hold nothing of
    // one photo, each slider placed by the photo's own range; Create a Style… starts
    // with it unchecked, as with any tool darktable does not flag.
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `tones`, each with its control: none is fixed.
static OWNS: [Owned; 4] = [
    Owned::new(TONES, HIGHLIGHTS),
    Owned::new(TONES, SHADOWS),
    Owned::new(TONES, WHITES),
    Owned::new(TONES, BLACKS),
];

impl ProcessingTool for Tones {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Each control off its default sets its parameter, unchanged; one at its default
    /// leaves the operation's default, the same 0.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        CONTROLS
            .iter()
            .filter_map(|control| {
                let value = values.number(control.id)?;
                Some(Setting::new(TONES, control.id, Value::Float(value)))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use apertrust_operations::OPERATIONS;
    use apertrust_operations::tones::Tones as TonesOperation;
    use apertrust_plugin::{Kind, Operation};

    use super::*;
    use crate::check;
    use crate::definition::ControlKind;
    use crate::values::ControlValue;

    fn bind(set: &[(&str, f32)]) -> Vec<Setting> {
        let image = crate::testing::image();
        let mut values = ToolValues::new();
        for &(control, value) in set {
            values.set(control, ControlValue::Number(value));
        }
        let values = values.off_defaults(&Tones.defaults(&image, &Base::new(OPERATIONS, &image)));
        Tones.bind(&values, &image, &Base::new(OPERATIONS, &image))
    }

    #[test]
    fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
        DEFINITION.check().unwrap();
        let (accepted, rejected) = check::accept(&[&Tones], OPERATIONS);
        assert!(rejected.is_empty(), "{rejected:?}");
        assert_eq!(accepted.len(), 1);
        for image in [crate::testing::image(), ImageContext::full(8, 8)] {
            let problems = check::sweep(&Tones, OPERATIONS, &image);
            assert!(problems.is_empty(), "{problems:?}");
        }
    }

    /// Highlights, Shadows, Whites and Blacks, in that order, each a slider in EV with
    /// two decimals over its whole range, stepping by 0.01 EV from 0.
    #[test]
    fn its_controls_are_the_four_sliders_in_order() {
        let rows: Vec<&Slider> = DEFINITION
            .rows()
            .map(|row| match row {
                Row::Slider(slider) => slider,
                other => panic!("{other:?} is no slider"),
            })
            .collect();
        let shown: Vec<&str> = rows.iter().map(|slider| slider.control).collect();
        assert_eq!(shown, [HIGHLIGHTS, SHADOWS, WHITES, BLACKS]);
        for slider in rows {
            assert_eq!(slider.decimals, 2, "{}", slider.control);
            assert_eq!(slider.soft, None, "{}", slider.control);
        }
        let controls: Vec<&str> = CONTROLS.iter().map(|c| c.id).collect();
        assert_eq!(controls, shown);
        for control in &CONTROLS {
            assert_eq!(control.unit, Some(Unit::Ev), "{}", control.id);
            let ControlKind::Number { step, default, .. } = control.kind else {
                panic!("{} is a number", control.id);
            };
            assert_eq!((step, default), (0.01, 0.0), "{}", control.id);
        }
    }

    /// It owns the operation's four parameters, in the schema's order, each control's
    /// range and default the parameter's, and its defaults bind the operation's.
    #[test]
    fn it_owns_every_parameter_of_the_operation_each_with_one_control() {
        let schema = TonesOperation.schema();
        let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
        let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
        assert_eq!(owned, params);
        for control in &CONTROLS {
            let ControlKind::Number {
                min, max, default, ..
            } = control.kind
            else {
                panic!("{} is a number", control.id);
            };
            let Kind::Float {
                min: low,
                max: high,
                default: operation,
            } = schema.param(control.id).unwrap().kind
            else {
                panic!("{} is a float", control.id);
            };
            assert_eq!((min, max), (low, high), "{}", control.id);
            assert_eq!(default.to_bits(), operation.to_bits(), "{}", control.id);
        }
        assert!(Tones.fixed().is_empty());
        for image in [crate::testing::image(), ImageContext::full(8, 8)] {
            assert!(check::switched_defaults(&Tones, OPERATIONS, &image).is_empty());
        }
    }

    #[test]
    fn at_its_defaults_it_sets_nothing() {
        let image = crate::testing::image();
        let base = Base::new(OPERATIONS, &image);
        assert!(Tones.bind(&ToolValues::new(), &image, &base).is_empty());
        assert!(
            bind(&[
                (HIGHLIGHTS, 0.0),
                (SHADOWS, 0.0),
                (WHITES, 0.0),
                (BLACKS, 0.0)
            ])
            .is_empty()
        );
    }

    /// Each control binds its parameter of the same name, unchanged, alone and with the
    /// others.
    #[test]
    fn each_control_binds_its_parameter_unchanged() {
        for value in [-2.0, -0.37, 0.5, 2.0] {
            for control in [HIGHLIGHTS, SHADOWS, WHITES, BLACKS] {
                assert_eq!(
                    bind(&[(control, value)]),
                    [Setting::new(TONES, control, Value::Float(value))],
                    "{control} at {value}"
                );
            }
            let all = [HIGHLIGHTS, SHADOWS, WHITES, BLACKS].map(|control| (control, value));
            assert_eq!(
                bind(&all),
                all.map(|(control, value)| Setting::new(TONES, control, Value::Float(value)))
            );
        }
        // Shadows reaches −3 and +3 EV.
        for value in [-3.0, 3.0] {
            assert_eq!(
                bind(&[(SHADOWS, value)]),
                [Setting::new(TONES, SHADOWS, Value::Float(value))]
            );
        }
    }
}
