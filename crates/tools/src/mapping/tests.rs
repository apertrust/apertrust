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

use apertrust_plugin::{ParamValues, Value};

use super::*;
use crate::testing::MAPPED;

fn values(controls: &[(&'static str, ControlValue)]) -> ToolValues {
    let mut values = ToolValues::new();
    for (control, value) in controls {
        values.set(control, value.clone());
    }
    values
}

/// An instance's stored values: its operation, its number and each parameter's value.
type Instance<'a> = (&'static str, u32, &'a [(&'a str, Value)]);

fn params(of: &[Instance]) -> Params {
    let mut params = Params::new();
    for &(operation, instance, values) in of {
        let mut stored = ParamValues::new();
        for &(param, value) in values {
            stored.set(param, value);
        }
        params.set(operation, instance, stored);
    }
    params
}

#[test]
fn bind_sets_each_row_s_parameter_of_its_instance_through_its_transfer() {
    let values = values(&[
        ("strength", ControlValue::Number(40.0)),
        ("bias", ControlValue::Number(50.0)),
        ("middle_grey", ControlValue::Bool(true)),
        ("shape", ControlValue::Choice(1)),
    ]);
    assert_eq!(
        bind(&MAPPED, &values),
        [
            Setting::new("grain", "strength", Value::Float(40.0)),
            Setting::new("grain", "midtones_bias", Value::Float(50.0)),
            Setting::new("rgbcurve", "compensate_middle_grey", Value::Bool(true)).at_instance(1),
            Setting::new("rgbcurve", "curve_type_0", Value::Choice(1)).at_instance(1),
        ]
    );
}

#[test]
fn bind_sets_nothing_for_a_control_the_values_lack() {
    let values = values(&[("shape", ControlValue::Choice(0))]);
    assert_eq!(
        bind(&MAPPED, &values),
        [Setting::new("rgbcurve", "curve_type_0", Value::Choice(0)).at_instance(1)]
    );
}

#[test]
fn unbind_gives_each_row_s_control_from_its_instance() {
    let params = params(&[
        (
            "grain",
            0,
            &[
                ("strength", Value::Float(40.0)),
                ("midtones_bias", Value::Float(50.0)),
            ],
        ),
        (
            "rgbcurve",
            1,
            &[
                ("compensate_middle_grey", Value::Bool(true)),
                ("curve_type_0", Value::Choice(1)),
            ],
        ),
    ]);
    let controls = unbind(&MAPPED, &params).unwrap();
    assert_eq!(controls.number("strength"), 40.0);
    assert_eq!(controls.number("bias"), 50.0);
    assert!(controls.flag("middle_grey"));
    assert_eq!(controls.choice("shape"), 1);
}

#[test]
fn unbind_leaves_a_row_whose_instance_is_missing_unset() {
    // Instance 0 of rgb curve is not the table's instance 1.
    let params = params(&[("rgbcurve", 0, &[("curve_type_0", Value::Choice(1))])]);
    assert!(unbind(&MAPPED, &params).unwrap().is_empty());
}

#[test]
fn unbind_refuses_a_value_no_control_holds() {
    let outside = params(&[("grain", 0, &[("midtones_bias", Value::Float(150.0))])]);
    assert_eq!(
        unbind(&MAPPED, &outside),
        Err(Unbound::Value {
            control: "bias",
            param: "midtones_bias",
        })
    );
    let no_option = params(&[("rgbcurve", 1, &[("curve_type_0", Value::Choice(3))])]);
    assert_eq!(
        unbind(&MAPPED, &no_option),
        Err(Unbound::Value {
            control: "shape",
            param: "curve_type_0",
        })
    );
}
